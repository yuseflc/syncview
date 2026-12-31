//! Bucle principal: recibe sucesos de la interfaz, del servidor y de mpv, y actúa.

mod transfers;

use std::collections::HashSet;
use std::ffi::OsString;
use std::future::pending;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use player::{Language, Mpv, PlayerError, PlayerEvent, Scene, Theme, Tools};
use protocol::{
    ChatText, ClientMessage, Control, FileCheck, FileInfo, Hello, InvalidMedia, Media, MediaUrl,
    MemberId, Name, PROTOCOL_VERSION, PlayerStatus, RoomCode, ServerMessage, Snapshot, Status,
    is_private_ip,
};
use sync_core::{Command, Input, LocalTime, Sample, Synchronizer};
use tokio::net::lookup_host;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{MissedTickBehavior, interval, timeout};
use transfer::{Identity, PeerId};

use self::transfers::{Prepared, TRANSFER_CHECK, Transfer, stop};
use crate::address::ServerAddress;
use crate::files::{self, HashEvent, LocalFile};
use crate::link::{Link, LinkEvent};
use crate::notices;
use crate::scene;
use crate::view::{
    ChatLine, EndReason, LinkState, PlaybackClock, PlayerState, PlayerView, RoomView, TransferView,
    View,
};

const TICK: Duration = Duration::from_millis(250);
const QUEUE: usize = 32;
/// Un salto normal dura menos: avisar antes pararía la sala en cada corrección.
const BUSY_GRACE: Duration = Duration::from_millis(400);
/// Cada cuánto se comunica el avance del hash, y que empieza o deja de haber desvío.
const PROGRESS_REPORT: Duration = Duration::from_secs(1);
/// Cada cuánto se comunica el desvío, que cambia sin parar. Es lo que más tráfico genera: el
/// servidor contesta a cada aviso enviando la sala entera a todos.
const DRIFT_REPORT: Duration = Duration::from_secs(10);
/// Lo que se deja al reproductor para ajustarse al empezar o saltar. El desvío de ese rato dura
/// un instante, pero los demás lo verían hasta el siguiente aviso.
const SETTLING: Duration = Duration::from_secs(2);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(4);
const DNS_TIMEOUT: Duration = Duration::from_secs(5);
/// Margen al final del vídeo en el que reproducir significa volver a empezar.
const END_MARGIN: f64 = 0.5;
const MAX_DETAIL_CHARS: usize = 300;
const YT_DLP_ERROR: &str = "ytdl_hook: ERROR: ";

/// Datos para entrar en una sala.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Servidor.
    pub server: ServerAddress,
    /// Nombre visible.
    pub name: Name,
    /// Programas que acompañan a la app.
    pub tools: Tools,
    /// Colores de la ventana del vídeo.
    pub theme: Theme,
    /// Idioma de la ventana del vídeo.
    pub language: Language,
    /// Opciones adicionales de mpv. Nunca deben contener datos de la red.
    pub mpv_args: Vec<OsString>,
    /// Abre también enlaces cuyo dominio lleva a la red local. Solo para las medidas, que
    /// sirven el vídeo desde este equipo.
    pub allow_local_links: bool,
}

/// Lo que pide el usuario.
#[derive(Debug)]
enum Order {
    OpenUrl(MediaUrl),
    ShareFile(PathBuf, FileInfo),
    UseFile(LocalFile, mpsc::Receiver<HashEvent>),
    SetSending(bool),
    Receive,
    SetPlaying(bool),
    SeekTo(f64),
    SeekBy(f64),
    SetControl(Control),
    SetWait(bool),
    SetReady(bool),
    Chat(ChatText),
    SetTheme(Theme),
    SetLanguage(Language),
    OpenPlayer,
}

/// Sesión en marcha. Al soltarla se sale de la sala y se cierra mpv.
#[derive(Debug)]
pub struct Session {
    orders: mpsc::Sender<Order>,
    view: watch::Receiver<View>,
    task: JoinHandle<()>,
}

impl Session {
    /// Empieza a conectar. Sin `room` se crea una sala.
    ///
    /// Debe llamarse dentro de un entorno de Tokio.
    #[must_use]
    pub fn start(settings: Settings, room: Option<RoomCode>) -> (Self, mpsc::Receiver<ChatLine>) {
        let (orders, order_receiver) = mpsc::channel(QUEUE);
        let (chat, chat_receiver) = mpsc::channel(QUEUE);
        let started = Instant::now();
        let identity = Identity::generate();
        let hello = Hello {
            version: PROTOCOL_VERSION,
            name: settings.name.clone(),
            room,
            resume: None,
            peer: Some(identity.peer()),
        };
        let (transfer_sender, transfers) = mpsc::channel(QUEUE);
        let actor = Actor {
            identity,
            peers: watch::Sender::default(),
            transfer_sender,
            transfers,
            link: Link::open(settings.server.websocket(), hello, started),
            settings,
            started,
            sync: Synchronizer::new(),
            link_state: LinkState::Connecting,
            place: None,
            room: None,
            can_control: true,
            player: None,
            current: None,
            shared: None,
            published: started,
            drift_ms: None,
            steady: None,
            busy_since: None,
            reported: None,
            chat,
        };
        let (view_sender, view) = watch::channel(actor.view(None));
        let task = tokio::spawn(actor.run(order_receiver, view_sender));
        let session = Self { orders, view, task };
        (session, chat_receiver)
    }

    /// Permite seguir los cambios de estado.
    #[must_use]
    pub fn view(&self) -> watch::Receiver<View> {
        self.view.clone()
    }

    /// Pone un enlace en la sala.
    pub async fn open_url(&self, url: MediaUrl) {
        self.send(Order::OpenUrl(url)).await;
    }

    /// Pone en la sala un archivo de este equipo.
    ///
    /// # Errors
    ///
    /// Falla si no se puede leer o no es un archivo normal.
    pub async fn share_file(&self, path: PathBuf) -> io::Result<()> {
        let info = files::describe(&path, None)?;
        self.send(Order::ShareFile(path, info)).await;
        Ok(())
    }

    /// Indica dónde está en este equipo la copia del archivo de la sala.
    ///
    /// # Errors
    ///
    /// Falla si no se puede leer.
    pub async fn use_file(&self, path: PathBuf) -> io::Result<()> {
        let (file, events) = LocalFile::open(path)?;
        self.send(Order::UseFile(file, events)).await;
        Ok(())
    }

    /// Envía el archivo que ha puesto este usuario a quien no lo tenga, o deja de hacerlo.
    pub async fn set_sending(&self, sending: bool) {
        self.send(Order::SetSending(sending)).await;
    }

    /// Ve el archivo de la sala desde el equipo de quien lo ha puesto.
    pub async fn receive(&self) {
        self.send(Order::Receive).await;
    }

    /// Reproduce o pausa para todos.
    pub async fn set_playing(&self, playing: bool) {
        self.send(Order::SetPlaying(playing)).await;
    }

    /// Salta a una posición, en segundos.
    pub async fn seek_to(&self, position: f64) {
        self.send(Order::SeekTo(position)).await;
    }

    /// Avanza o retrocede, en segundos.
    pub async fn seek_by(&self, seconds: f64) {
        self.send(Order::SeekBy(seconds)).await;
    }

    /// Cambia quién controla la sala.
    pub async fn set_control(&self, control: Control) {
        self.send(Order::SetControl(control)).await;
    }

    /// Cambia si la sala espera a quien está cargando.
    pub async fn set_wait(&self, wait: bool) {
        self.send(Order::SetWait(wait)).await;
    }

    /// Marca a este usuario como listo, o deja de hacerlo.
    pub async fn set_ready(&self, ready: bool) {
        self.send(Order::SetReady(ready)).await;
    }

    /// Escribe en el chat.
    pub async fn chat(&self, text: ChatText) {
        self.send(Order::Chat(text)).await;
    }

    /// Cambia los colores de la ventana del vídeo.
    pub async fn set_theme(&self, theme: Theme) {
        self.send(Order::SetTheme(theme)).await;
    }

    /// Cambia el idioma de la ventana del vídeo.
    pub async fn set_language(&self, language: Language) {
        self.send(Order::SetLanguage(language)).await;
    }

    /// Abre el reproductor si se había cerrado, o vuelve a intentar abrir el vídeo.
    pub async fn open_player(&self) {
        self.send(Order::OpenPlayer).await;
    }

    /// Sale de la sala y espera a que mpv se cierre.
    pub async fn leave(self) {
        drop(self.orders);
        let _ = timeout(CLOSE_TIMEOUT, self.task).await;
    }

    async fn send(&self, order: Order) {
        // Solo falla si la sesión ha terminado, y eso ya lo cuenta `View::ended`.
        let _ = self.orders.send(order).await;
    }
}

struct Player {
    mpv: Mpv,
    events: mpsc::Receiver<PlayerEvent>,
    /// Lo último que se le ha dicho de la sala.
    scene: Option<Scene>,
}

/// Vídeo actual, visto desde este equipo.
struct Current {
    id: u64,
    file: Option<LocalFile>,
    hashing: Option<mpsc::Receiver<HashEvent>>,
    /// mpv aún no ha empezado a abrirlo: sus avisos todavía son del vídeo anterior.
    starting: bool,
    transfer: Transfer,
    failure: Option<String>,
    last_error: Option<String>,
    title: Option<String>,
    duration: Option<f64>,
}

impl Current {
    fn new(id: u64) -> Self {
        Self {
            id,
            file: None,
            hashing: None,
            starting: false,
            transfer: Transfer::Off,
            failure: None,
            last_error: None,
            title: None,
            duration: None,
        }
    }
}

struct Actor {
    settings: Settings,
    identity: Identity,
    /// Quién puede recibir un archivo de este equipo.
    peers: watch::Sender<HashSet<PeerId>>,
    transfer_sender: mpsc::Sender<Prepared>,
    transfers: mpsc::Receiver<Prepared>,
    started: Instant,
    sync: Synchronizer,
    link: Link,
    link_state: LinkState,
    place: Option<(RoomCode, MemberId)>,
    room: Option<Snapshot>,
    can_control: bool,
    player: Option<Player>,
    current: Option<Current>,
    /// Archivo que este usuario ha puesto y que la sala aún no ha confirmado.
    shared: Option<(PathBuf, FileInfo)>,
    /// Última vez que se repasó lo que la sala sabe de ese archivo.
    published: Instant,
    drift_ms: Option<i32>,
    /// Cambio de la sala que se está reproduciendo y desde cuándo, sin saltos ni parones.
    steady: Option<(u64, Instant)>,
    busy_since: Option<Instant>,
    reported: Option<(Status, Instant)>,
    chat: mpsc::Sender<ChatLine>,
}

impl Actor {
    async fn run(mut self, mut orders: mpsc::Receiver<Order>, view: watch::Sender<View>) {
        let mut tick = interval(TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut ended = None;
        while ended.is_none() {
            let player = self.player.as_mut().map(|player| &mut player.events);
            let hashing = self
                .current
                .as_mut()
                .and_then(|current| current.hashing.as_mut());
            tokio::select! {
                order = orders.recv() => match order {
                    Some(order) => self.obey(order).await,
                    None => break,
                },
                event = self.link.next() => ended = self.on_link(event).await,
                event = receive(player) => self.on_player(event).await,
                event = receive(hashing) => self.on_hash(event).await,
                Some(prepared) = self.transfers.recv() => self.on_prepared(prepared).await,
                _ = tick.tick() => self.on_tick().await,
            }
            self.report().await;
            self.draw_scene().await;
            let next = self.view(ended);
            view.send_if_modified(|view| {
                let changed = *view != next;
                *view = next;
                changed
            });
        }
        if let Some(current) = self.current.take() {
            current.transfer.stop().await;
        }
        if let Some(player) = self.player.take()
            && let Err(error) = player.mpv.quit().await
        {
            tracing::warn!(%error, "could not close mpv");
        }
        if ended.is_none() {
            self.link.leave().await;
        }
    }

    fn local(&self, instant: Instant) -> LocalTime {
        LocalTime(instant.duration_since(self.started).as_secs_f64())
    }

    async fn obey(&mut self, order: Order) {
        let message = match order {
            Order::OpenUrl(url) => ClientMessage::SetMedia {
                media: Media::Url { url },
            },
            Order::ShareFile(path, info) => {
                self.shared = Some((path, info.clone()));
                ClientMessage::SetMedia {
                    media: Media::File(info),
                }
            }
            Order::UseFile(file, events) => {
                // Con el diálogo abierto pueden haber puesto un enlace.
                let media = self.room.as_ref().and_then(|room| room.media.as_ref());
                if media.is_some_and(|media| media.file().is_some())
                    && let Some(current) = &mut self.current
                {
                    stop(&mut current.transfer);
                    current.file = Some(file);
                    current.hashing = Some(events);
                    self.open().await;
                }
                return;
            }
            Order::SetSending(true) => return self.prepare_sending(),
            Order::SetSending(false) => {
                let Some(current) = &mut self.current else {
                    return;
                };
                stop(&mut current.transfer);
                ClientMessage::SetSource {
                    media: current.id,
                    source: None,
                }
            }
            Order::Receive => return self.prepare_receiving(),
            Order::SetPlaying(playing) => return self.request_playing(playing).await,
            Order::SeekTo(position) => return self.request_seek(position).await,
            Order::SeekBy(seconds) => {
                if let Some(position) = self.room_position() {
                    self.request_seek(position + seconds).await;
                }
                return;
            }
            Order::SetTheme(theme) => {
                self.settings.theme = theme;
                return;
            }
            Order::SetLanguage(language) => {
                self.settings.language = language;
                return;
            }
            Order::OpenPlayer => return self.open().await,
            Order::SetControl(control) => ClientMessage::SetControl { control },
            Order::SetWait(wait) => ClientMessage::SetWait { wait },
            Order::SetReady(ready) => ClientMessage::SetReady { ready },
            Order::Chat(text) => ClientMessage::Chat { text },
        };
        self.link.send(message).await;
    }

    async fn request_playing(&mut self, playing: bool) {
        // El reloj de la sala sigue tras el final del vídeo: ahí la posición no vale.
        let position = match (self.room_position(), self.duration()) {
            (Some(position), Some(duration)) if position > duration - END_MARGIN => {
                Some(if playing { 0.0 } else { duration })
            }
            _ => None,
        };
        self.apply(Input::Request { playing, position }).await;
    }

    async fn request_seek(&mut self, position: f64) {
        let end = self.duration().unwrap_or(f64::MAX);
        let input = Input::Request {
            playing: self.room.as_ref().is_some_and(|room| room.wants_to_play),
            position: Some(position.min(end).max(0.0)),
        };
        self.apply(input).await;
    }

    fn room_position(&self) -> Option<f64> {
        self.sync.room_position(self.local(Instant::now()))
    }

    fn duration(&self) -> Option<f64> {
        self.current.as_ref()?.duration
    }

    async fn on_link(&mut self, event: LinkEvent) -> Option<EndReason> {
        let (message, received) = match event {
            LinkEvent::Message { message, received } => (message, received),
            LinkEvent::Waking => {
                self.link_state = LinkState::Waking;
                return None;
            }
            LinkEvent::Lost => {
                self.link_state = LinkState::Reconnecting;
                return None;
            }
            LinkEvent::Ended(reason) => return Some(reason),
        };
        match message {
            ServerMessage::Welcome {
                code, you, room, ..
            } => {
                self.link_state = LinkState::Online;
                self.place = Some((code, you));
                self.reported = None;
                let input = Input::Joined {
                    state: room.playback,
                    wants_to_play: room.wants_to_play,
                };
                self.enter(room, you, input).await;
                self.publish_file().await;
            }
            ServerMessage::Room { room, ack } => {
                if let Some((_, you)) = self.place {
                    let input = Input::State {
                        state: room.playback,
                        wants_to_play: room.wants_to_play,
                        ack,
                    };
                    self.enter(room, you, input).await;
                }
            }
            ServerMessage::Pong {
                client_time,
                server_time,
            } => {
                let input = Input::Pong {
                    sent: LocalTime(client_time),
                    server: server_time,
                    received: self.local(received),
                };
                self.apply(input).await;
            }
            ServerMessage::Chat { from, name, text } => {
                if self.place.as_ref().is_some_and(|(_, you)| *you != from)
                    && let Some(player) = &mut self.player
                {
                    let result = player.mpv.show_chat(name.as_ref(), text.as_ref()).await;
                    self.settle(result);
                }
                if self.chat.try_send(ChatLine { from, name, text }).is_err() {
                    tracing::warn!("the interface is not reading the chat");
                }
            }
            // La conexión lo convierte en `Ended`.
            ServerMessage::Refused { .. } => {}
        }
        None
    }

    /// Adopta el nuevo estado de la sala.
    async fn enter(&mut self, room: Snapshot, you: MemberId, input: Input) {
        let language = self.settings.language;
        let notice = self
            .room
            .as_ref()
            .and_then(|before| notices::describe(before, &room, you, language));
        let media = room.media.clone();
        let can_control = room.control == Control::Everyone || room.host == you;
        let peers = room.members.iter().filter_map(|member| member.peer);
        self.peers.send_replace(peers.collect());
        self.room = Some(room);

        if let Some(media) = media
            && self
                .current
                .as_ref()
                .is_none_or(|current| current.id != media.id)
        {
            let mut current = Current::new(media.id);
            if media.owner == you
                && let Some((path, info)) = &self.shared
                && media.file() == Some(info)
            {
                match LocalFile::open(path.clone()) {
                    Ok((file, events)) => {
                        current.file = Some(file);
                        current.hashing = Some(events);
                    }
                    Err(error) => tracing::warn!(%error, "the shared file is gone"),
                }
                self.shared = None;
            }
            if let Some(before) = self.current.replace(current) {
                tokio::spawn(before.transfer.stop());
            }
            self.open().await;
        }
        self.drop_lost_source().await;
        if self.can_control != can_control {
            self.can_control = can_control;
            self.apply(Input::ControlChanged(can_control)).await;
        }
        self.apply(input).await;
        if let (Some(notice), Some(player)) = (notice, &mut self.player) {
            let result = player.mpv.show_notice(&notice).await;
            self.settle(result);
        }
    }

    /// Abre el vídeo actual, y mpv si hace falta.
    async fn open(&mut self) {
        let (Some(current), Some(media)) = (
            &mut self.current,
            self.room.as_ref().and_then(|room| room.media.clone()),
        ) else {
            return;
        };
        current.failure = None;
        current.last_error = None;
        current.starting = true;
        let id = current.id;
        let path = current.file.as_ref().map(|file| file.path.clone());
        let stream = match &current.transfer {
            Transfer::Receiving { from, .. } => Some(from.url().to_owned()),
            _ => None,
        };

        let playable =
            path.is_some() || stream.is_some() || matches!(media.media, Media::Url { .. });
        if playable && self.player.is_none() {
            match Mpv::launch(&self.settings.tools, &self.settings.mpv_args).await {
                Ok((mpv, events)) => {
                    self.player = Some(Player {
                        mpv,
                        events,
                        scene: None,
                    });
                }
                Err(error) => {
                    tracing::error!(error = %chain(&error), "could not open mpv");
                    if let Some(current) = &mut self.current {
                        current.failure = Some(chain(&error));
                    }
                    return;
                }
            }
        }
        self.apply(Input::MediaChanged(id)).await;
        let refusal = match &media.media {
            Media::Url { url } if !self.settings.allow_local_links => {
                check_destination(url).await.err()
            }
            _ => None,
        };
        let Some(player) = &mut self.player else {
            return;
        };
        let result = match (&path, &stream, &media.media) {
            _ if refusal.is_some() => player.mpv.stop().await,
            (Some(path), _, _) => player.mpv.load_file(path).await,
            (None, Some(stream), _) => player.mpv.load_local_stream(stream).await,
            (None, None, Media::Url { url }) => player.mpv.load_url(url).await,
            (None, None, Media::File(_)) => player.mpv.stop().await,
        };
        self.settle(result);
        if let (Some(current), Some(refusal)) = (&mut self.current, refusal) {
            tracing::warn!(%refusal, "the link was not opened");
            current.failure = Some(refusal);
        }
    }

    async fn on_player(&mut self, event: Option<PlayerEvent>) {
        let Some(event) = event else {
            self.player = None;
            return;
        };
        let Some(current) = &mut self.current else {
            return;
        };
        let input = match event {
            PlayerEvent::PauseChanged(paused) => Input::PauseChanged(paused),
            PlayerEvent::SpeedChanged(speed) => Input::SpeedChanged(speed),
            PlayerEvent::LoadStarted => {
                current.starting = false;
                return;
            }
            // Lo que sigue aún se refiere al vídeo anterior.
            _ if current.starting => return,
            PlayerEvent::EofChanged(eof) => Input::EofChanged(eof),
            PlayerEvent::StallChanged(stalled) => Input::StallChanged(stalled),
            PlayerEvent::SeekStarted => Input::SeekStarted,
            PlayerEvent::PlaybackRestarted => Input::PlaybackRestarted,
            PlayerEvent::DurationChanged(duration) => {
                current.duration = Some(duration);
                return;
            }
            PlayerEvent::TitleChanged(title) => {
                current.title = Some(title);
                return;
            }
            PlayerEvent::ErrorLogged(text) => {
                tracing::warn!(%text, "mpv reported an error");
                // mpv prueba primero a abrir el enlace tal cual, y ese error no explica nada.
                if current.last_error.is_none() || text.starts_with(YT_DLP_ERROR) {
                    current.last_error = Some(text);
                }
                return;
            }
            PlayerEvent::LoadFailed(reason) => {
                let detail = current.last_error.take().unwrap_or(reason);
                let detail = detail.trim_start_matches(YT_DLP_ERROR);
                current.failure = Some(detail.chars().take(MAX_DETAIL_CHARS).collect());
                return;
            }
        };
        self.apply(input).await;
    }

    async fn on_hash(&mut self, event: Option<HashEvent>) {
        let Some(current) = &mut self.current else {
            return;
        };
        let (Some(event), Some(file)) = (event, &mut current.file) else {
            current.hashing = None;
            return;
        };
        file.update(event);
        if matches!(event, HashEvent::Done(_)) {
            self.publish_file().await;
        }
    }

    async fn on_tick(&mut self) {
        self.check_transfer();
        if self.published.elapsed() >= TRANSFER_CHECK {
            self.published = Instant::now();
            self.publish_file().await;
        }
        self.apply(Input::Tick).await;
        self.measure_drift().await;
    }

    /// Mide cuánto se separa este reproductor de la sala, para contárselo a los demás.
    async fn measure_drift(&mut self) {
        let playback = self.room.as_ref().map(|room| room.playback);
        let playing = playback.filter(|playback| playback.playing);
        let Some(playback) = playing.filter(|_| self.player_state() == PlayerState::Ready) else {
            self.steady = None;
            self.drift_ms = None;
            return;
        };
        let since = match self.steady {
            Some((seq, since)) if seq == playback.seq => since,
            _ => Instant::now(),
        };
        self.steady = Some((playback.seq, since));
        // Mientras se ajusta vale lo último que se midió.
        if since.elapsed() >= SETTLING {
            let sample = self.sample().await;
            let drift = sample.and_then(|sample| self.sync.drift(sample));
            // Se redondea a 5 ms para no enviar cambios que nadie distingue.
            self.drift_ms = drift.map(|seconds| (seconds * 200.0).round() as i32 * 5);
        }
    }

    /// Pasa un suceso al sincronizador y ejecuta lo que decide.
    async fn apply(&mut self, input: Input) {
        let sample = self.sample().await;
        let now = self.local(Instant::now());
        for command in self.sync.handle(input, sample, now) {
            if let Command::Send(action) = command {
                self.link.send(ClientMessage::Action(action)).await;
                continue;
            }
            let Some(Player { mpv, .. }) = &mut self.player else {
                continue;
            };
            let result = match command {
                Command::SetPause(paused) => mpv.set_pause(paused).await,
                Command::Seek(position) => mpv.seek(position).await,
                Command::SetSpeed(speed) => mpv.set_speed(speed).await,
                Command::Send(_) => Ok(()),
            };
            self.settle(result);
        }
        self.busy_since = match self.busy_since {
            _ if !self.sync.is_busy() => None,
            None => Some(Instant::now()),
            since => since,
        };
        // Un salto corto puede empezar y terminar entre dos `TICK`.
        if self.busy_since.is_some() {
            self.steady = None;
        }
    }

    async fn sample(&mut self) -> Option<Sample> {
        if self.current.as_ref()?.starting {
            return None;
        }
        let result = self.player.as_mut()?.mpv.position().await;
        let position = self.settle(result)??;
        Some(Sample {
            position: position.seconds,
            at: self.local(position.read_at),
        })
    }

    /// Pone al día lo que se dibuja alrededor del vídeo, si ha cambiado.
    async fn draw_scene(&mut self) {
        let (Some((_, you)), Some(room)) = (&self.place, &self.room) else {
            return;
        };
        let scene = scene::describe(
            room,
            *you,
            self.can_control,
            &self.player_state(),
            self.settings.theme,
            self.settings.language,
        );
        if let Some(player) = &mut self.player
            && player.scene.as_ref() != Some(&scene)
        {
            let result = player.mpv.set_scene(&scene).await;
            player.scene = Some(scene);
            self.settle(result);
        }
    }

    /// Anota un fallo de mpv. Si ya no se puede controlar, se da por cerrado.
    fn settle<T>(&mut self, result: Result<T, PlayerError>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                tracing::warn!(error = %chain(&error), "mpv command failed");
                if !matches!(error, PlayerError::Rejected { .. }) {
                    self.player = None;
                }
                None
            }
        }
    }

    /// Cuenta al servidor cómo va este reproductor, si ha cambiado.
    async fn report(&mut self) {
        let Some(current) = &self.current else { return };
        if self.link_state != LinkState::Online {
            return;
        }
        let status = Status {
            media: current.id,
            player: match self.player_state() {
                PlayerState::Loading => PlayerStatus::Loading,
                PlayerState::Ready => PlayerStatus::Loaded,
                PlayerState::Failed { .. } => PlayerStatus::Failed,
                PlayerState::Idle | PlayerState::NeedsFile | PlayerState::Closed => {
                    PlayerStatus::Missing
                }
            },
            drift_ms: self.drift_ms,
            check: self.file_check(),
            slow_source: matches!(current.transfer, Transfer::Receiving { slow: true, .. }),
        };
        let now = Instant::now();
        if !is_due(self.reported, status, now) {
            return;
        }
        self.reported = Some((status, now));
        self.link.send(ClientMessage::Status(status)).await;
    }

    fn file_check(&self) -> Option<FileCheck> {
        let shared = self.room.as_ref()?.media.as_ref()?.file()?;
        Some(self.current.as_ref()?.file.as_ref()?.check(shared))
    }

    fn player_state(&self) -> PlayerState {
        let media = self.room.as_ref().and_then(|room| room.media.as_ref());
        let (Some(current), Some(media)) = (&self.current, media) else {
            return PlayerState::Idle;
        };
        if let Some(detail) = &current.failure {
            let detail = detail.clone();
            return PlayerState::Failed { detail };
        }
        let receiving = matches!(current.transfer, Transfer::Receiving { .. });
        if media.file().is_some() && current.file.is_none() && !receiving {
            return PlayerState::NeedsFile;
        }
        if self.player.is_none() {
            return PlayerState::Closed;
        }
        let stuck = self
            .busy_since
            .is_some_and(|since| since.elapsed() >= BUSY_GRACE);
        if stuck || !self.sync.is_loaded() {
            PlayerState::Loading
        } else {
            PlayerState::Ready
        }
    }

    fn view(&self, ended: Option<EndReason>) -> View {
        let room = self.place.as_ref().zip(self.room.as_ref());
        let current = self.current.as_ref();
        View {
            link: self.link_state,
            ended,
            room: room.map(|((code, you), snapshot)| RoomView {
                code: code.clone(),
                invitation: self.settings.server.invitation(code),
                you: *you,
                can_control: self.can_control,
                clock: self.clock(snapshot),
                snapshot: snapshot.clone(),
            }),
            player: PlayerView {
                state: self.player_state(),
                // Hasta que carga, el título que da mpv es un trozo del enlace.
                title: current
                    .filter(|_| self.sync.is_loaded())
                    .and_then(|current| current.title.clone()),
                duration: current.and_then(|current| current.duration),
                check: self.file_check(),
                transfer: current.map_or(TransferView::Off, |current| current.transfer.view()),
            },
        }
    }

    fn clock(&self, room: &Snapshot) -> PlaybackClock {
        let position = self.room_position().unwrap_or(room.playback.position);
        if !room.playback.playing {
            return PlaybackClock::Paused { position };
        }
        let since_1970 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let zero_at = since_1970.as_secs_f64() * 1000.0 - position * 1000.0;
        // Se redondea para que las pequeñas correcciones del reloj no cuenten como cambios.
        PlaybackClock::Playing {
            zero_at: (zero_at / 50.0).round() * 50.0,
        }
    }
}

/// Comprueba que el dominio de un enlace no lleva a la red local de este equipo.
///
/// No cubre las redirecciones ni que el DNS responda otra cosa cuando mpv pregunte.
async fn check_destination(url: &MediaUrl) -> Result<(), String> {
    let Some(domain) = url.domain() else {
        return Ok(());
    };
    let mut addresses = timeout(DNS_TIMEOUT, lookup_host(domain))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    if addresses.any(|address| is_private_ip(address.ip())) {
        return Err(InvalidMedia::PrivateHost.to_string());
    }
    Ok(())
}

/// Indica si toca enviar `status`, según lo último que se envió y cuándo.
fn is_due(reported: Option<(Status, Instant)>, status: Status, now: Instant) -> bool {
    let Some((last, at)) = reported else {
        return true;
    };
    if status == last {
        return false;
    }
    let wait = if without_progress(status) != without_progress(last) {
        Duration::ZERO
    } else if status.check != last.check || status.drift_ms.is_some() != last.drift_ms.is_some() {
        PROGRESS_REPORT
    } else {
        DRIFT_REPORT
    };
    now.duration_since(at) >= wait
}

fn without_progress(status: Status) -> Status {
    Status {
        drift_ms: None,
        check: match status.check {
            Some(FileCheck::Checking { .. }) => Some(FileCheck::Checking { percent: 0 }),
            settled => settled,
        },
        ..status
    }
}

async fn receive<T>(channel: Option<&mut mpsc::Receiver<T>>) -> Option<T> {
    match channel {
        Some(channel) => channel.recv().await,
        None => pending().await,
    }
}

/// Texto de un error con todas sus causas.
fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text = format!("{text}: {cause}");
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "un fallo aquí es un fallo de la prueba")]

    use super::*;

    const PLAYING: Status = Status {
        media: 1,
        player: PlayerStatus::Loaded,
        drift_ms: Some(0),
        check: None,
        slow_source: false,
    };

    /// Segundos en los que se envía un aviso si el estado se mira en cada `TICK`.
    fn sent(seconds: u32, status: impl Fn(f64) -> Status) -> Vec<f64> {
        let start = Instant::now();
        let mut reported = None;
        let mut sent = Vec::new();
        for tick in 0..=seconds * 4 {
            let elapsed = TICK * tick;
            let (status, now) = (status(elapsed.as_secs_f64()), start + elapsed);
            if is_due(reported, status, now) {
                reported = Some((status, now));
                sent.push(elapsed.as_secs_f64());
            }
        }
        sent
    }

    /// Desvío distinto cada vez que se mira.
    fn drifting(at: f64) -> Option<i32> {
        Some((at * 20.0) as i32)
    }

    #[test]
    fn a_changing_drift_is_sent_every_ten_seconds() {
        let times = sent(35, |at| Status {
            drift_ms: drifting(at),
            ..PLAYING
        });
        assert_eq!(times, [0.0, 10.0, 20.0, 30.0]);
        assert_eq!(sent(35, |_| PLAYING), [0.0], "sin cambios no se envía nada");
    }

    #[test]
    fn a_change_of_state_does_not_wait() {
        let loading = PlayerStatus::Loading;
        let failed = PlayerStatus::Failed;
        let checked = Some(FileCheck::Same);
        #[rustfmt::skip]
        let changes = [
            Status { player: loading, drift_ms: None, ..PLAYING },
            Status { player: failed, drift_ms: None, ..PLAYING },
            Status { slow_source: true, ..PLAYING },
            Status { check: checked, ..PLAYING },
            Status { media: 2, ..PLAYING },
        ];
        for changed in changes {
            // Cambia en 12,25 s y vuelve en 12,5 s, lejos de cuando toca el desvío.
            let times = sent(24, |at| {
                let status = if at == 12.25 { changed } else { PLAYING };
                Status {
                    drift_ms: status.drift_ms.and_then(|_| drifting(at)),
                    ..status
                }
            });
            assert_eq!(times, [0.0, 10.0, 12.25, 12.5, 22.5], "{changed:?}");
        }
    }

    #[test]
    fn the_percentage_of_the_hash_is_still_sent_every_second() {
        let times = sent(3, |at| Status {
            drift_ms: drifting(at),
            check: Some(FileCheck::Checking {
                percent: (at * 10.0) as u8,
            }),
            ..PLAYING
        });
        assert_eq!(times, [0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn the_drift_appears_and_disappears_with_the_playback() {
        // Empieza en 3 s y se pausa en 6 s: un desvío viejo no se queda a la vista.
        let times = sent(20, |at| Status {
            drift_ms: drifting(at).filter(|_| (3.0..6.0).contains(&at)),
            ..PLAYING
        });
        assert_eq!(times, [0.0, 3.0, 6.0]);
    }

    #[tokio::test]
    #[ignore = "pregunta a un DNS de Internet"]
    async fn a_public_name_cannot_lead_to_the_local_network() {
        let check = async |url: &str| check_destination(&url.parse().unwrap()).await;
        let refused = Err(InvalidMedia::PrivateHost.to_string());
        assert_eq!(check("http://192.168.1.1.nip.io/").await, refused);
        assert_eq!(check("http://127.0.0.1.nip.io:8080/v.mkv").await, refused);
        assert_eq!(check("https://example.com/v.mkv").await, Ok(()));
        assert_eq!(check("http://93.184.215.14/v.mkv").await, Ok(()));
    }
}
