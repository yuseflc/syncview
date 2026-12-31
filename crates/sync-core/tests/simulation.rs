//! Dos clientes y un servidor completos sobre una red y unos reproductores simulados.
//!
//! El tiempo avanza de milisegundo en milisegundo, así que los casos son deterministas.

#![allow(missing_docs, clippy::unwrap_used)]

use std::collections::VecDeque;

use protocol::{Action, Media, MemberId, PlayerStatus, RoomState, ServerTime, Status, Token};
use sync_core::{Command, Input, LocalTime, Room, Sample, Synchronizer};

const STEP: f64 = 0.001;
const DURATION: f64 = 7200.0;

/// Reproductor con los mismos avisos que mpv 0.42.
struct FakeMpv {
    position: f64,
    paused: bool,
    speed: f64,
    /// Error del reloj de audio: 1.0001 adelanta 0,1 ms cada segundo.
    rate: f64,
    seek_cost: f64,
    seek: Option<(f64, f64)>,
    stalled_until: f64,
    seeks: usize,
    events: VecDeque<Input>,
}

impl FakeMpv {
    fn new(rate: f64, seek_cost: f64) -> Self {
        Self {
            position: 0.0,
            paused: true,
            speed: 1.0,
            rate,
            seek_cost,
            seek: None,
            stalled_until: 0.0,
            seeks: 0,
            events: VecDeque::from([Input::PauseChanged(true), Input::PlaybackRestarted]),
        }
    }

    fn set_pause(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            self.events.push_back(Input::PauseChanged(paused));
        }
    }

    fn start_seek(&mut self, now: f64, position: f64) {
        self.seeks += 1;
        self.seek = Some((now + self.seek_cost, position.min(DURATION)));
        self.events.push_back(Input::SeekStarted);
    }

    fn step(&mut self, now: f64) {
        if let Some((done, target)) = self.seek {
            if now >= done {
                self.position = target;
                self.seek = None;
                self.events.push_back(Input::PlaybackRestarted);
            }
        } else if !self.paused && now >= self.stalled_until {
            self.position += STEP * self.speed * self.rate;
        }
    }
}

struct Client {
    id: MemberId,
    sync: Synchronizer,
    mpv: FakeMpv,
    clock_offset: f64,
    connected: bool,
    acked: u64,
    /// Lo que viaja en cada sentido, con su hora de entrega.
    to_server: VecDeque<(f64, ToServer)>,
    to_client: VecDeque<(f64, Input)>,
}

enum ToServer {
    Ping(LocalTime),
    Action(Action),
}

struct World {
    now: f64,
    latency: f64,
    jitter: f64,
    random: u64,
    room: Room,
    /// Número de secuencia de la sala antes de que nadie haga nada.
    first_seq: u64,
    clients: [Client; 2],
}

impl World {
    fn new(latency: f64, jitter: f64, seek_cost: f64) -> Self {
        let mut room = Room::new(ServerTime(0.0));
        let mut client = |clock_offset, rate| Client {
            id: enter(&mut room),
            sync: Synchronizer::new(),
            mpv: FakeMpv::new(rate, seek_cost),
            clock_offset,
            connected: false,
            acked: 0,
            to_server: VecDeque::new(),
            to_client: VecDeque::new(),
        };
        let clients = [client(-300.0, 1.0001), client(9000.0, 0.9999)];
        put_video(&mut room, &clients);
        let mut world = Self {
            now: 0.0,
            latency,
            jitter,
            random: 42,
            first_seq: room.snapshot().playback.seq,
            room,
            clients,
        };
        for i in 0..2 {
            let local = LocalTime(world.clients[i].clock_offset);
            world.clients[i]
                .sync
                .handle(Input::MediaChanged(1), None, local);
            world.connect(i);
        }
        world.run(3.0);
        world
    }

    /// Entrega tras la latencia más un extra aleatorio, sin adelantar a lo ya enviado.
    fn delivery<T>(&mut self, queue: fn(&Client) -> &VecDeque<(f64, T)>, i: usize) -> f64 {
        self.random = self
            .random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let extra = (self.random >> 40) as f64 / (1_u64 << 24) as f64 * self.jitter;
        let previous = queue(&self.clients[i]).back().map_or(0.0, |(at, _)| *at);
        (self.now + self.latency + extra).max(previous)
    }

    fn send_to_client(&mut self, i: usize, input: Input) {
        let at = self.delivery(|c| &c.to_client, i);
        self.clients[i].to_client.push_back((at, input));
    }

    fn send_to_server(&mut self, i: usize, message: ToServer) {
        if self.clients[i].connected {
            let at = self.delivery(|c| &c.to_server, i);
            self.clients[i].to_server.push_back((at, message));
        }
    }

    fn connect(&mut self, i: usize) {
        self.clients[i].connected = true;
        self.clients[i].acked = 0;
        let state = self.state();
        let joined = Input::Joined {
            state,
            wants_to_play: state.playing,
        };
        self.send_to_client(i, joined);
    }

    fn state(&self) -> RoomState {
        self.room.snapshot().playback
    }

    /// Cambios que ha sufrido la sala.
    fn changes(&self) -> u64 {
        self.state().seq - self.first_seq
    }

    fn disconnect(&mut self, i: usize) {
        self.clients[i].connected = false;
        self.clients[i].to_server.clear();
        self.clients[i].to_client.clear();
    }

    fn handle(&mut self, i: usize, input: Input) {
        let now = self.now;
        let client = &mut self.clients[i];
        let local = LocalTime(now + client.clock_offset);
        let sample = Sample {
            position: client.mpv.position,
            at: local,
        };
        for command in client.sync.handle(input, Some(sample), local) {
            let mpv = &mut self.clients[i].mpv;
            match command {
                Command::SetPause(paused) => mpv.set_pause(paused),
                Command::Seek(position) => mpv.start_seek(now, position),
                Command::SetSpeed(speed) => mpv.speed = speed,
                Command::Send(action) => self.send_to_server(i, ToServer::Action(action)),
            }
        }
    }

    fn step(&mut self) {
        self.now += STEP;
        let millis = (self.now / STEP).round() as u64;
        for i in 0..self.clients.len() {
            self.clients[i].mpv.step(self.now);
            if millis.is_multiple_of(1000) {
                let sent = LocalTime(self.now + self.clients[i].clock_offset);
                self.send_to_server(i, ToServer::Ping(sent));
            }
            while let Some((_, message)) = pop_due(&mut self.clients[i].to_server, self.now) {
                self.serve(i, message);
            }
            while let Some((_, input)) = pop_due(&mut self.clients[i].to_client, self.now) {
                let input = match input {
                    Input::Pong { sent, server, .. } => Input::Pong {
                        sent,
                        server,
                        received: LocalTime(self.now + self.clients[i].clock_offset),
                    },
                    other => other,
                };
                self.handle(i, input);
            }
            while let Some(event) = self.clients[i].mpv.events.pop_front() {
                self.handle(i, event);
            }
            if millis.is_multiple_of(250) {
                self.handle(i, Input::Tick);
            }
        }
    }

    fn serve(&mut self, i: usize, message: ToServer) {
        let server = ServerTime(self.now);
        match message {
            ToServer::Ping(sent) => self.send_to_client(
                i,
                Input::Pong {
                    sent,
                    server,
                    received: sent,
                },
            ),
            ToServer::Action(action) => {
                let id = self.clients[i].id;
                assert_eq!(self.room.act(id, &action, server), Ok(true));
                let state = self.state();
                self.clients[i].acked = action.id;
                for other in 0..self.clients.len() {
                    if self.clients[other].connected {
                        let update = Input::State {
                            state,
                            wants_to_play: state.playing,
                            ack: self.clients[other].acked,
                        };
                        self.send_to_client(other, update);
                    }
                }
            }
        }
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / STEP).round() as u64 {
            self.step();
        }
    }

    fn user_seek(&mut self, i: usize, position: f64) {
        self.clients[i].mpv.start_seek(self.now, position);
    }

    fn user_toggle(&mut self, i: usize) {
        let paused = self.clients[i].mpv.paused;
        self.clients[i].mpv.set_pause(!paused);
    }

    fn gap(&self) -> f64 {
        (self.clients[0].mpv.position - self.clients[1].mpv.position).abs()
    }

    fn assert_in_sync(&self, tolerance: f64) {
        let state = self.state();
        for (i, client) in self.clients.iter().enumerate() {
            assert_eq!(client.mpv.paused, !state.playing, "cliente {i}");
        }
        assert!(self.gap() < tolerance, "separación de {} s", self.gap());
    }

    fn total_seeks(&self) -> usize {
        self.clients.iter().map(|c| c.mpv.seeks).sum()
    }
}

fn enter(room: &mut Room) -> MemberId {
    let name = "persona".parse().unwrap();
    room.join(name, None, Token([0, 0])).unwrap().id
}

fn put_video(room: &mut Room, clients: &[Client]) {
    let url = "https://example.com/v.mp4".parse().unwrap();
    let now = ServerTime(0.0);
    room.set_media(clients[0].id, Media::Url { url }, now)
        .unwrap();
    for client in clients {
        let loaded = Status {
            media: 1,
            player: PlayerStatus::Loaded,
            drift_ms: None,
            check: None,
            slow_source: false,
        };
        room.set_status(client.id, &loaded, now);
    }
}

fn pop_due<T>(queue: &mut VecDeque<(f64, T)>, now: f64) -> Option<(f64, T)> {
    queue.pop_front_if(|(at, _)| *at <= now)
}

#[test]
fn every_user_action_changes_the_room_exactly_once() {
    for latency in [0.0, 0.05, 0.15] {
        let mut world = World::new(latency, latency / 3.0, 0.04);
        for i in 0..50 {
            let who = i % 2;
            if i % 3 == 0 {
                world.user_seek(who, f64::from(i as u32) * 60.0);
            } else {
                world.user_toggle(who);
            }
            world.run(1.0);
            assert_eq!(world.changes(), i as u64 + 1, "latencia {latency}");
        }
        world.run(5.0);
        assert_eq!(world.changes(), 50);
        world.assert_in_sync(0.1);
    }
}

#[test]
fn simultaneous_actions_converge_without_echo() {
    let mut world = World::new(0.15, 0.05, 0.04);
    for round in 1..=20_u32 {
        world.user_toggle(0);
        world.user_seek(1, f64::from(round) * 100.0);
        world.run(3.0);
        assert_eq!(world.changes(), u64::from(round) * 2);
        world.assert_in_sync(0.1);
    }
}

#[test]
fn playback_stays_together_for_half_an_hour() {
    let mut world = World::new(0.15, 0.05, 0.04);
    world.user_toggle(0);
    world.run(5.0);
    let mut worst: f64 = 0.0;
    for _ in 0..1800 {
        world.run(1.0);
        worst = worst.max(world.gap());
    }
    assert!(worst < 0.2, "separación máxima de {worst} s");
    assert_eq!(world.changes(), 1);
}

#[test]
fn joining_halfway_lands_on_the_room_position() {
    let mut world = World::new(0.05, 0.02, 0.04);
    world.disconnect(1);
    world.user_seek(0, 600.0);
    world.run(1.0);
    world.user_toggle(0);
    world.run(30.0);
    world.connect(1);
    world.run(1.0);
    world.assert_in_sync(0.1);
    assert_eq!(world.changes(), 2);
}

#[test]
fn an_action_lost_in_a_disconnection_is_undone_on_return() {
    let mut world = World::new(0.05, 0.02, 0.04);
    world.user_toggle(0);
    world.run(2.0);
    // La pausa de este cliente nunca llega al servidor.
    world.user_toggle(1);
    world.run(0.01);
    world.disconnect(1);
    world.run(10.0);
    assert!(world.clients[1].mpv.paused);
    world.connect(1);
    world.run(1.0);
    world.assert_in_sync(0.1);
    assert_eq!(world.changes(), 1);
}

#[test]
fn a_stall_is_recovered_without_moving_the_room() {
    for stall in [0.4, 1.0, 5.0] {
        let mut world = World::new(0.05, 0.02, 0.04);
        world.user_toggle(0);
        world.run(5.0);
        world.clients[1].mpv.stalled_until = world.now + stall;
        world.run(stall);
        let mut recovery = 0.0;
        while world.gap() > 0.1 {
            world.run(0.1);
            recovery += 0.1;
            assert!(recovery < 11.0, "un parón de {stall} s no se recupera");
        }
        println!("parón de {stall} s: recuperado en {recovery:.1} s");
        assert_eq!(world.changes(), 1);
    }
}

#[test]
fn slow_seeks_do_not_chain() {
    let mut world = World::new(0.05, 0.02, 1.8);
    world.user_toggle(0);
    world.run(5.0);
    let before = world.total_seeks();
    world.user_seek(0, 1000.0);
    world.run(60.0);
    world.assert_in_sync(0.1);
    // El del usuario, el del otro cliente y como mucho una corrección en cada uno.
    let seeks = world.total_seeks() - before;
    assert!(seeks <= 4, "{seeks} saltos");
}
