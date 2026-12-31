//! Decide qué órdenes dar al reproductor para que siga a la sala.
//!
//! # Cómo se evita el eco
//!
//! mpv avisa de todos los cambios, también de los que provoca la propia app. Para saber
//! cuáles son del usuario se aprovechan dos hechos comprobados con mpv 0.42:
//!
//! - Fijar una propiedad al valor que ya tiene no genera evento. Basta con recordar el
//!   último valor conocido: un aviso con ese mismo valor es eco y uno distinto es del usuario.
//! - Cada salto genera `seek` y después `playback-restart`. Como solo se ordena un salto a
//!   la vez, el primer `seek` tras la orden es el propio y cualquier otro es del usuario.

use protocol::{Action, RoomState, ServerTime};

use crate::clock::{LocalTime, ServerClock};

/// Desvío a partir del cual se empieza a corregir con la velocidad, en segundos. Dos personas
/// desviadas en sentidos opuestos quedan como mucho al doble. Con menos, un vídeo de 24 fps
/// aceleraría y frenaría sin parar, porque su posición avanza de 42 en 42 ms.
const CORRECTION_START: f64 = 0.070;
/// Desvío por debajo del cual se vuelve a velocidad normal, en segundos.
const CORRECTION_STOP: f64 = 0.020;
/// Cuánto se acelera o se frena para corregir. Con esto no se nota.
const CORRECTION_RATE: f64 = 0.05;
/// Desvío a partir del cual se corrige más deprisa, en segundos. Pasa sobre todo después de un
/// salto, porque no se sabe cuánto tardará: entre 10 y 210 ms, medido con un archivo local.
const FAST_CORRECTION_START: f64 = 0.150;
/// Con [`CORRECTION_RATE`], bajar de 400 a 150 ms llevaría 5 s. Así lleva 1 s.
const FAST_CORRECTION_RATE: f64 = 0.25;
/// Desvío a partir del cual se salta en vez de corregir con la velocidad, en segundos. Con
/// este valor la corrección más larga dura 10 s; con 1,5 s duraba 30.
const JUMP: f64 = 0.5;
/// Desvío tolerado al aplicar un cambio de la sala. Ahí un salto no molesta, porque el
/// usuario ya espera un corte.
const JUMP_ON_CHANGE: f64 = 0.050;
/// Tiempo máximo que se espera a que mpv empiece un salto ordenado, en segundos.
const SEEK_START_TIMEOUT: f64 = 2.0;
/// Tope de la compensación por lo que tarda un salto, en segundos.
const MAX_SEEK_COST: f64 = 2.0;

/// Posición del reproductor leída en un instante concreto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Posición en segundos.
    pub position: f64,
    /// Instante de la lectura.
    pub at: LocalTime,
}

/// Lo que le ocurre al cliente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    /// Conexión o reconexión: el estado recibido manda sobre cualquiera anterior.
    Joined {
        /// Estado de la sala.
        state: RoomState,
        /// La gente quiere ver el vídeo, aunque ahora se esté esperando a alguien.
        wants_to_play: bool,
    },
    /// Llega el estado de la sala, haya cambiado o no.
    State {
        /// Estado de la sala.
        state: RoomState,
        /// La gente quiere ver el vídeo, aunque ahora se esté esperando a alguien.
        wants_to_play: bool,
        /// Última acción propia que el servidor ya ha procesado.
        ack: u64,
    },
    /// Hay otro vídeo. Hay que ejecutar las órdenes devueltas antes de cargarlo.
    MediaChanged(u64),
    /// El usuario gana o pierde el permiso para pausar y saltar.
    ControlChanged(bool),
    /// El usuario pide algo desde la app, no desde el reproductor.
    Request {
        /// Reproducir o pausar.
        playing: bool,
        /// Posición a la que saltar, o `None` para seguir en la de la sala.
        position: Option<f64>,
    },
    /// Respuesta a un ping.
    Pong {
        /// Cuándo se envió el ping.
        sent: LocalTime,
        /// Hora del servidor al responder.
        server: ServerTime,
        /// Cuándo llegó la respuesta.
        received: LocalTime,
    },
    /// mpv avisa de su estado de pausa.
    PauseChanged(bool),
    /// mpv avisa de su velocidad.
    SpeedChanged(f64),
    /// mpv ha llegado al final del vídeo, o ha dejado de estar en él.
    EofChanged(bool),
    /// mpv se ha quedado sin datos, o vuelve a tenerlos.
    StallChanged(bool),
    /// mpv ha empezado un salto.
    SeekStarted,
    /// mpv vuelve a reproducir tras cargar un vídeo o tras un salto.
    PlaybackRestarted,
    /// Revisión periódica.
    Tick,
}

/// Lo que tiene que hacer el cliente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Pausar o reanudar mpv.
    SetPause(bool),
    /// Saltar a una posición exacta, en segundos.
    Seek(f64),
    /// Cambiar la velocidad de mpv.
    SetSpeed(f64),
    /// Enviar una acción del usuario al servidor.
    Send(Action),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum SeekState {
    Idle,
    /// Salto ordenado por la app. `started` indica si mpv ya lo ha empezado.
    Own {
        issued: LocalTime,
        started: bool,
    },
    User,
}

/// Mantiene el reproductor de un cliente pegado a la sala.
#[derive(Debug, Clone)]
pub struct Synchronizer {
    clock: ServerClock,
    room: Option<RoomState>,
    wants_to_play: bool,
    media: u64,
    can_control: bool,
    /// La sala ha cambiado y el reproductor todavía no se ha ajustado.
    room_changed: bool,
    last_action_id: u64,
    /// Acción propia que el servidor todavía no ha confirmado.
    unconfirmed: Option<Action>,
    loaded: bool,
    paused: bool,
    speed: f64,
    eof: bool,
    stalled: bool,
    seek: SeekState,
    /// Lo que tardó el último salto propio, en segundos.
    seek_cost: f64,
}

impl Default for Synchronizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Synchronizer {
    /// Crea un sincronizador para un reproductor recién arrancado, en pausa y sin vídeo.
    #[must_use]
    pub fn new() -> Self {
        Self {
            clock: ServerClock::default(),
            room: None,
            wants_to_play: false,
            media: 0,
            can_control: true,
            room_changed: false,
            last_action_id: 0,
            unconfirmed: None,
            loaded: false,
            paused: true,
            speed: 1.0,
            eof: false,
            stalled: false,
            seek: SeekState::Idle,
            seek_cost: 0.0,
        }
    }

    /// Estimación del reloj del servidor.
    #[must_use]
    pub fn clock(&self) -> &ServerClock {
        &self.clock
    }

    /// Desvío respecto a la sala en segundos. Positivo si el reproductor va adelantado.
    #[must_use]
    pub fn drift(&self, sample: Sample) -> Option<f64> {
        let now = self.clock.server_time(sample.at)?;
        Some(sample.position - self.room?.position_at(now))
    }

    /// Posición de la sala en segundos, si ya se conoce el reloj del servidor.
    #[must_use]
    pub fn room_position(&self, now: LocalTime) -> Option<f64> {
        Some(self.room?.position_at(self.clock.server_time(now)?))
    }

    /// Indica si el reproductor ha terminado de abrir el vídeo.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Indica si el reproductor está abriendo el vídeo, saltando o sin datos.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        !self.loaded || self.stalled || self.seek != SeekState::Idle
    }

    /// Procesa un suceso y devuelve las órdenes que hay que ejecutar, en orden.
    ///
    /// `sample` es la posición del reproductor leída justo antes de llamar, o `None` si no
    /// tiene vídeo.
    pub fn handle(&mut self, input: Input, sample: Option<Sample>, now: LocalTime) -> Vec<Command> {
        let mut commands = Vec::new();
        match input {
            Input::Joined {
                state,
                wants_to_play,
            } => {
                self.room = Some(state);
                self.wants_to_play = wants_to_play;
                self.room_changed = true;
                self.unconfirmed = None;
            }
            Input::State {
                state,
                wants_to_play,
                ack,
            } => self.accept_state(state, wants_to_play, ack),
            Input::MediaChanged(media) => {
                self.media = media;
                self.loaded = false;
                self.eof = false;
                self.stalled = false;
                self.seek = SeekState::Idle;
                self.room_changed = true;
                // Así el vídeo nuevo no arranca solo antes de saber qué quiere la sala.
                self.set_pause(true, &mut commands);
                self.set_speed(1.0, &mut commands);
                return commands;
            }
            Input::ControlChanged(can_control) => self.can_control = can_control,
            Input::Request { playing, position } => {
                self.send_request(playing, position, now, &mut commands);
            }
            Input::Pong {
                sent,
                server,
                received,
            } => self.clock.record(sent, server, received),
            Input::PauseChanged(paused) => {
                if paused != self.paused {
                    self.paused = paused;
                    self.send_action(!paused, sample, &mut commands);
                }
            }
            Input::SpeedChanged(speed) => {
                // La velocidad es de la app: si el usuario la toca, se restaura.
                if speed != self.speed {
                    commands.push(Command::SetSpeed(self.speed));
                }
            }
            Input::EofChanged(eof) => self.eof = eof,
            Input::StallChanged(stalled) => self.stalled = stalled,
            Input::SeekStarted => {
                self.seek = match self.seek {
                    SeekState::Own {
                        issued,
                        started: false,
                    } => SeekState::Own {
                        issued,
                        started: true,
                    },
                    _ => SeekState::User,
                };
            }
            Input::PlaybackRestarted => self.finish_seek(sample, now, &mut commands),
            Input::Tick => {
                if let SeekState::Own {
                    issued,
                    started: false,
                } = self.seek
                    && now.0 - issued.0 > SEEK_START_TIMEOUT
                {
                    self.seek = SeekState::Idle;
                }
            }
        }
        if let Some(sample) = sample {
            self.follow_room(sample, now, &mut commands);
        }
        commands
    }

    fn accept_state(&mut self, state: RoomState, wants_to_play: bool, ack: u64) {
        let known = self.room.map_or(0, |room| room.seq);
        if state.seq < known {
            return;
        }
        // Mientras una acción propia va de camino, los estados que no la incluyen están a
        // punto de quedar anulados. Seguirlos daría un tirón de ida y vuelta.
        if self.unconfirmed.is_some_and(|action| ack < action.id) {
            return;
        }
        // Si procesar la acción no ha cambiado la sala, es que la ha rechazado, y el
        // reproductor tiene que volver a donde estaba.
        if state.seq == known && self.room.is_some() && self.unconfirmed.is_none() {
            return;
        }
        // Si la sala ha quedado como la dejó este usuario, su reproductor ya está en su sitio.
        let already_applied = self
            .unconfirmed
            .take()
            .is_some_and(|action| is_result_of(&state, &action));
        self.room = Some(state);
        self.wants_to_play = wants_to_play;
        self.room_changed = !already_applied;
    }

    fn finish_seek(&mut self, sample: Option<Sample>, now: LocalTime, commands: &mut Vec<Command>) {
        self.loaded = true;
        match self.seek {
            SeekState::Own {
                issued,
                started: true,
            } => {
                self.seek_cost = (now.0 - issued.0).clamp(0.0, MAX_SEEK_COST);
                self.seek = SeekState::Idle;
            }
            SeekState::User => {
                self.seek = SeekState::Idle;
                // Si la pausa se debe a que la sala espera a alguien, saltar no la convierte
                // en una pausa de verdad.
                let follows_room = self.room.is_some_and(|room| room.playing != self.paused);
                let playing = if follows_room {
                    self.wants_to_play
                } else {
                    !self.paused
                };
                self.send_action(playing, sample, commands);
            }
            // Carga del vídeo, o final de un salto anterior al que se acaba de ordenar.
            SeekState::Idle | SeekState::Own { started: false, .. } => {}
        }
    }

    /// Comunica lo que el usuario ya ha hecho en el reproductor. Sin permiso, sin sala o sin
    /// reloj no se envía nada, y el reproductor vuelve a donde diga la sala.
    fn send_action(&mut self, playing: bool, sample: Option<Sample>, commands: &mut Vec<Command>) {
        self.room_changed = true;
        let Some(sample) = sample else { return };
        if !self.can_control || !self.loaded {
            return;
        }
        let Some(at) = self.clock.server_time(sample.at) else {
            return;
        };
        if self.room.is_none() {
            return;
        }
        let action = self.next_action(playing, sample.position, at);
        self.unconfirmed = Some(action);
        commands.push(Command::Send(action));
    }

    /// Pide un cambio que el reproductor todavía no ha hecho. Lo hará al recibir el estado
    /// nuevo, igual que los de los demás.
    fn send_request(
        &mut self,
        playing: bool,
        position: Option<f64>,
        now: LocalTime,
        commands: &mut Vec<Command>,
    ) {
        let (Some(room), Some(at)) = (self.room, self.clock.server_time(now)) else {
            return;
        };
        if self.can_control {
            let position = position.unwrap_or_else(|| room.position_at(at));
            commands.push(Command::Send(self.next_action(playing, position, at)));
        }
    }

    fn next_action(&mut self, playing: bool, position: f64, at: ServerTime) -> Action {
        self.last_action_id += 1;
        Action {
            id: self.last_action_id,
            media: self.media,
            playing,
            position: position.max(0.0),
            at,
        }
    }

    fn follow_room(&mut self, sample: Sample, now: LocalTime, commands: &mut Vec<Command>) {
        if !self.loaded || self.unconfirmed.is_some() || self.seek != SeekState::Idle {
            return;
        }
        let (Some(room), Some(drift)) = (self.room, self.drift(sample)) else {
            return;
        };
        let changed = std::mem::take(&mut self.room_changed);

        if !room.playing {
            self.set_pause(true, commands);
            self.set_speed(1.0, commands);
            if drift.abs() > JUMP_ON_CHANGE && !self.stalled {
                self.seek_to(room.position, now, commands);
            }
            return;
        }
        // Sin datos no hay nada que corregir: el desvío es la propia espera.
        if self.stalled && !changed {
            return;
        }

        // Al final del vídeo el reloj de la sala sigue avanzando, pero no hay nada que alcanzar.
        let finished = self.eof && drift <= 0.0;
        let jump = if changed { JUMP_ON_CHANGE } else { JUMP };
        if finished {
            self.set_speed(1.0, commands);
        } else if drift.abs() > jump {
            self.set_speed(1.0, commands);
            // Mientras mpv salta la sala avanza, así que se apunta un poco por delante.
            self.seek_to(sample.position - drift + self.seek_cost, now, commands);
        } else {
            self.set_speed(self.corrected_speed(drift), commands);
        }
        self.set_pause(false, commands);
    }

    fn corrected_speed(&self, drift: f64) -> f64 {
        let correcting = self.speed != 1.0;
        let tolerance = if correcting {
            CORRECTION_STOP
        } else {
            CORRECTION_START
        };
        let rate = if drift.abs() > FAST_CORRECTION_START {
            FAST_CORRECTION_RATE
        } else {
            CORRECTION_RATE
        };
        if drift.abs() <= tolerance {
            1.0
        } else if drift > 0.0 {
            1.0 - rate
        } else {
            1.0 + rate
        }
    }

    fn set_pause(&mut self, paused: bool, commands: &mut Vec<Command>) {
        if self.paused != paused {
            self.paused = paused;
            commands.push(Command::SetPause(paused));
        }
    }

    fn set_speed(&mut self, speed: f64, commands: &mut Vec<Command>) {
        if self.speed != speed {
            self.speed = speed;
            commands.push(Command::SetSpeed(speed));
        }
    }

    fn seek_to(&mut self, position: f64, now: LocalTime, commands: &mut Vec<Command>) {
        self.seek = SeekState::Own {
            issued: now,
            started: false,
        };
        commands.push(Command::Seek(position.max(0.0)));
    }
}

fn is_result_of(state: &RoomState, action: &Action) -> bool {
    // El margen cubre el redondeo de pasar la posición por JSON.
    state.playing == action.playing && (state.position - action.position).abs() < 1e-6
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: LocalTime = LocalTime(50.0);

    fn sample(position: f64) -> Option<Sample> {
        Some(Sample { position, at: NOW })
    }

    fn room(seq: u64, playing: bool, position: f64) -> RoomState {
        RoomState {
            seq,
            playing,
            position,
            at: ServerTime(NOW.0),
        }
    }

    /// Cliente con el vídeo cargado, el reloj igual al del servidor y la sala en `state`.
    fn joined(state: RoomState) -> Synchronizer {
        let mut sync = Synchronizer::new();
        sync.handle(
            Input::Pong {
                sent: NOW,
                server: ServerTime(NOW.0),
                received: NOW,
            },
            None,
            NOW,
        );
        sync.handle(Input::MediaChanged(1), None, NOW);
        sync.handle(
            Input::Joined {
                state,
                wants_to_play: state.playing,
            },
            None,
            NOW,
        );
        sync.handle(Input::PlaybackRestarted, sample(state.position), NOW);
        sync
    }

    fn update(state: RoomState, ack: u64) -> Input {
        Input::State {
            state,
            wants_to_play: state.playing,
            ack,
        }
    }

    #[test]
    fn own_pause_is_not_reported_back() {
        let mut sync = joined(room(1, true, 10.0));
        let state = update(room(2, false, 10.0), 0);
        assert_eq!(
            sync.handle(state, sample(10.0), NOW),
            [Command::SetPause(true)]
        );
        assert_eq!(
            sync.handle(Input::PauseChanged(true), sample(10.0), NOW),
            []
        );
    }

    #[test]
    fn user_pause_is_sent_once() {
        let mut sync = joined(room(1, true, 10.0));
        let expected = Action {
            id: 1,
            media: 1,
            playing: false,
            position: 10.0,
            at: ServerTime(NOW.0),
        };
        let pause = Input::PauseChanged(true);
        assert_eq!(
            sync.handle(pause, sample(10.0), NOW),
            [Command::Send(expected)]
        );
        assert_eq!(sync.handle(pause, sample(10.0), NOW), []);
    }

    #[test]
    fn own_seek_is_not_reported_back_but_a_user_seek_is() {
        let mut sync = joined(room(1, false, 10.0));
        let state = update(room(2, false, 90.0), 0);
        assert_eq!(sync.handle(state, sample(10.0), NOW), [Command::Seek(90.0)]);
        assert_eq!(sync.handle(Input::SeekStarted, sample(10.0), NOW), []);
        assert_eq!(sync.handle(Input::PlaybackRestarted, sample(90.0), NOW), []);

        assert_eq!(sync.handle(Input::SeekStarted, sample(90.0), NOW), []);
        let commands = sync.handle(Input::PlaybackRestarted, sample(30.0), NOW);
        assert!(matches!(
            commands[..],
            [Command::Send(Action { position: 30.0, .. })]
        ));
    }

    #[test]
    fn a_user_seek_during_an_own_seek_wins() {
        let mut sync = joined(room(1, false, 10.0));
        let state = update(room(2, false, 90.0), 0);
        sync.handle(state, sample(10.0), NOW);
        sync.handle(Input::SeekStarted, sample(10.0), NOW);
        sync.handle(Input::SeekStarted, sample(90.0), NOW);
        let commands = sync.handle(Input::PlaybackRestarted, sample(30.0), NOW);
        assert!(matches!(
            commands[..],
            [Command::Send(Action { position: 30.0, .. })]
        ));
    }

    #[test]
    fn states_that_do_not_include_the_own_action_are_ignored() {
        let mut sync = joined(room(1, true, 10.0));
        sync.handle(Input::PauseChanged(true), sample(10.0), NOW);
        let stale = update(room(2, true, 500.0), 0);
        assert_eq!(sync.handle(stale, sample(10.0), NOW), []);
        let confirmed = update(room(3, false, 10.0), 1);
        assert_eq!(sync.handle(confirmed, sample(10.0), NOW), []);
    }

    #[test]
    fn duplicated_and_reordered_states_are_ignored() {
        let mut sync = joined(room(5, false, 10.0));
        for seq in [5, 4, 1] {
            let old = update(room(seq, true, 300.0), 0);
            assert_eq!(sync.handle(old, sample(10.0), NOW), [], "seq {seq}");
        }
    }

    #[test]
    fn a_reconnection_accepts_a_restarted_server() {
        let mut sync = joined(room(40, true, 10.0));
        sync.handle(Input::PauseChanged(true), sample(10.0), NOW);
        let restarted = Input::Joined {
            state: room(0, true, 10.0),
            wants_to_play: true,
        };
        let commands = sync.handle(restarted, sample(10.0), NOW);
        assert_eq!(commands, [Command::SetPause(false)]);
    }

    #[test]
    fn small_drift_is_corrected_with_speed_and_hysteresis() {
        let mut sync = joined(room(1, true, 10.0));
        let mut tick = |position| sync.handle(Input::Tick, sample(position), NOW);
        assert_eq!(tick(10.06), []);
        assert_eq!(tick(10.08), [Command::SetSpeed(0.95)]);
        assert_eq!(tick(10.05), []);
        assert_eq!(tick(10.01), [Command::SetSpeed(1.0)]);
        assert_eq!(tick(9.9), [Command::SetSpeed(1.05)]);
        assert_eq!(tick(9.8), [Command::SetSpeed(1.25)]);
        assert_eq!(tick(9.9), [Command::SetSpeed(1.05)]);
        assert_eq!(tick(9.99), [Command::SetSpeed(1.0)]);
    }

    #[test]
    fn a_speed_change_by_the_user_is_undone() {
        let mut sync = joined(room(1, true, 10.0));
        let commands = sync.handle(Input::SpeedChanged(1.5), sample(10.0), NOW);
        assert_eq!(commands, [Command::SetSpeed(1.0)]);
        assert_eq!(sync.handle(Input::SpeedChanged(1.0), sample(10.0), NOW), []);
    }

    #[test]
    fn a_finished_video_does_not_chase_the_room() {
        let mut sync = joined(room(1, true, 10.0));
        sync.handle(Input::EofChanged(true), sample(10.0), NOW);
        let late = LocalTime(NOW.0 + 60.0);
        let end = Some(Sample {
            position: 10.0,
            at: late,
        });
        assert_eq!(sync.handle(Input::Tick, end, late), []);
    }

    #[test]
    fn a_rejected_action_is_undone() {
        let mut sync = joined(room(1, true, 10.0));
        sync.handle(Input::PauseChanged(true), sample(10.0), NOW);
        // El servidor la ha procesado, pero la sala sigue igual.
        let commands = sync.handle(update(room(1, true, 10.0), 1), sample(10.0), NOW);
        assert_eq!(commands, [Command::SetPause(false)]);
    }

    #[test]
    fn without_permission_the_player_goes_back_without_asking() {
        let mut sync = joined(room(1, true, 10.0));
        sync.handle(Input::ControlChanged(false), sample(10.0), NOW);
        let commands = sync.handle(Input::PauseChanged(true), sample(10.0), NOW);
        assert_eq!(commands, [Command::SetPause(false)]);
        sync.handle(Input::SeekStarted, sample(10.0), NOW);
        let commands = sync.handle(Input::PlaybackRestarted, sample(300.0), NOW);
        assert_eq!(commands, [Command::Seek(10.0)]);
        let request = Input::Request {
            playing: false,
            position: None,
        };
        assert_eq!(sync.handle(request, None, NOW), []);
    }

    #[test]
    fn a_request_from_the_app_waits_for_the_room() {
        let mut sync = joined(room(1, true, 10.0));
        let request = Input::Request {
            playing: false,
            position: None,
        };
        let commands = sync.handle(request, sample(10.0), NOW);
        assert!(matches!(
            commands[..],
            [Command::Send(Action { playing: false, .. })]
        ));
        let commands = sync.handle(update(room(2, false, 10.0), 1), sample(10.0), NOW);
        assert_eq!(commands, [Command::SetPause(true)]);
    }

    #[test]
    fn seeking_while_the_room_waits_does_not_cancel_playback() {
        let mut sync = joined(room(1, true, 10.0));
        let waiting = Input::State {
            state: room(2, false, 10.0),
            wants_to_play: true,
            ack: 0,
        };
        assert_eq!(
            sync.handle(waiting, sample(10.0), NOW),
            [Command::SetPause(true)]
        );
        sync.handle(Input::SeekStarted, sample(10.0), NOW);
        let commands = sync.handle(Input::PlaybackRestarted, sample(300.0), NOW);
        assert!(matches!(
            commands[..],
            [Command::Send(Action { playing: true, .. })]
        ));
    }

    #[test]
    fn a_stalled_player_is_not_chased_but_still_obeys_a_pause() {
        let mut sync = joined(room(1, true, 10.0));
        sync.handle(Input::StallChanged(true), sample(10.0), NOW);
        assert!(sync.is_busy());
        assert_eq!(sync.handle(Input::Tick, sample(5.0), NOW), []);
        let commands = sync.handle(update(room(2, false, 10.0), 0), sample(5.0), NOW);
        assert_eq!(commands, [Command::SetPause(true)]);
        let commands = sync.handle(Input::StallChanged(false), sample(5.0), NOW);
        assert_eq!(commands, [Command::Seek(10.0)]);
    }

    #[test]
    fn a_new_video_starts_paused_and_waits_until_it_is_loaded() {
        let mut sync = joined(room(1, true, 10.0));
        let commands = sync.handle(Input::MediaChanged(2), sample(10.0), NOW);
        assert_eq!(commands, [Command::SetPause(true)]);
        assert!(sync.is_busy());
        assert_eq!(
            sync.handle(update(room(2, true, 0.0), 0), sample(0.0), NOW),
            []
        );
        let commands = sync.handle(Input::PlaybackRestarted, sample(0.0), NOW);
        assert_eq!(commands, [Command::SetPause(false)]);
    }
}
