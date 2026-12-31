//! Conexión con mpv por su named pipe: un objeto JSON por línea en cada sentido.

use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf, split};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::PlayerError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_RETRY: Duration = Duration::from_millis(20);
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// Avisos y respuestas que pueden esperar a ser atendidos. mpv envía muy pocos: si se
/// llena, el cliente ha dejado de leer y se da la conexión por perdida.
const QUEUE: usize = 256;

/// `ERROR_PIPE_BUSY`: el pipe existe, pero mpv aún no ha abierto otro hueco.
const PIPE_BUSY: i32 = 231;

/// Propiedades observadas. Los avisos se reconocen por el nombre: mpv exige un número, pero
/// lo omite en los avisos cuando vale cero.
const OBSERVED: [&str; 6] = [
    "pause",
    "speed",
    "eof-reached",
    "paused-for-cache",
    "duration",
    "media-title",
];

/// Lo que cuenta mpv.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// Ha cambiado la pausa.
    PauseChanged(bool),
    /// Ha cambiado la velocidad.
    SpeedChanged(f64),
    /// Ha llegado al final del vídeo, o ha dejado de estar en él.
    EofChanged(bool),
    /// Se ha quedado sin datos, o vuelve a tenerlos.
    StallChanged(bool),
    /// Duración del vídeo en segundos. Puede ir creciendo si es una emisión en directo.
    DurationChanged(f64),
    /// Título del vídeo. Lo decide la web o el archivo: no es de fiar.
    TitleChanged(String),
    /// Empieza a abrir el vídeo que se le ha ordenado cargar.
    LoadStarted,
    /// No ha podido abrir el vídeo.
    LoadFailed(String),
    /// Empieza un salto.
    SeekStarted,
    /// Vuelve a reproducir tras cargar un vídeo o tras un salto.
    PlaybackRestarted,
    /// Error que mpv o yt-dlp escriben en su registro. Ayuda a explicar `LoadFailed`.
    ErrorLogged(String),
}

/// Posición del vídeo y el instante en que se leyó.
#[derive(Debug, Clone, Copy)]
pub struct Position {
    /// Posición en segundos.
    pub seconds: f64,
    /// Punto medio entre la pregunta y la respuesta.
    pub read_at: Instant,
}

#[derive(Debug, Deserialize)]
struct Incoming {
    event: Option<String>,
    name: Option<String>,
    request_id: Option<i64>,
    error: Option<String>,
    reason: Option<String>,
    file_error: Option<String>,
    prefix: Option<String>,
    text: Option<String>,
    #[serde(default)]
    data: Value,
}

#[derive(Debug)]
struct Reply {
    request_id: i64,
    result: Result<Value, String>,
}

/// Conexión abierta con un mpv.
#[derive(Debug)]
pub struct Ipc {
    writer: WriteHalf<NamedPipeClient>,
    replies: mpsc::Receiver<Reply>,
    last_request: i64,
    reader: JoinHandle<()>,
}

impl Drop for Ipc {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

impl Ipc {
    /// Se conecta al pipe, esperando a que mpv lo cree, y observa las propiedades.
    ///
    /// El canal de avisos se cierra cuando mpv termina.
    ///
    /// # Errors
    ///
    /// [`PlayerError::ConnectTimeout`] si el pipe no aparece a tiempo, o cualquier error de
    /// las primeras órdenes.
    pub async fn connect(pipe: &str) -> Result<(Self, mpsc::Receiver<PlayerEvent>), PlayerError> {
        let client = timeout(CONNECT_TIMEOUT, open_when_ready(pipe))
            .await
            .map_err(|_| PlayerError::ConnectTimeout)??;
        let (reader, writer) = split(client);
        let (event_sender, events) = mpsc::channel(QUEUE);
        let (reply_sender, replies) = mpsc::channel(QUEUE);
        let mut ipc = Self {
            writer,
            replies,
            last_request: 0,
            reader: tokio::spawn(read_messages(reader, event_sender, reply_sender)),
        };
        for (id, property) in OBSERVED.iter().enumerate() {
            ipc.command(json!(["observe_property", id, property]))
                .await?;
        }
        ipc.command(json!(["request_log_messages", "error"]))
            .await?;
        Ok((ipc, events))
    }

    /// Ejecuta una orden y devuelve su resultado.
    ///
    /// # Errors
    ///
    /// [`PlayerError::Rejected`] si mpv la rechaza, [`PlayerError::Unresponsive`] si no
    /// contesta y [`PlayerError::Closed`] o [`PlayerError::Io`] si ya no está.
    pub async fn command(&mut self, command: Value) -> Result<Value, PlayerError> {
        self.last_request += 1;
        let request_id = self.last_request;
        let mut line = json!({ "command": command, "request_id": request_id }).to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;

        let reply = timeout(REPLY_TIMEOUT, async {
            loop {
                match self.replies.recv().await {
                    Some(reply) if reply.request_id == request_id => return Ok(reply.result),
                    // Respuesta tardía de una orden que ya se dio por perdida.
                    Some(_) => {}
                    None => return Err(PlayerError::Closed),
                }
            }
        })
        .await
        .map_err(|_| PlayerError::Unresponsive)??;
        reply.map_err(|error| PlayerError::Rejected { command, error })
    }

    /// Lee la posición actual, o `None` si no hay ningún vídeo cargado.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn position(&mut self) -> Result<Option<Position>, PlayerError> {
        let asked = Instant::now();
        let reply = self.command(json!(["get_property", "time-pos/full"])).await;
        let read_at = asked + asked.elapsed() / 2;
        match reply {
            Ok(value) => Ok(value.as_f64().map(|seconds| Position { seconds, read_at })),
            Err(PlayerError::Rejected { error, .. }) if error == "property unavailable" => Ok(None),
            Err(error) => Err(error),
        }
    }
}

async fn open_when_ready(pipe: &str) -> Result<NamedPipeClient, PlayerError> {
    loop {
        match ClientOptions::new().open(pipe) {
            Ok(client) => return Ok(client),
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(PIPE_BUSY) =>
            {
                sleep(CONNECT_RETRY).await;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// Reparte lo que envía mpv hasta que cierra el pipe.
///
/// Nunca espera a que haya hueco en los canales: quien ejecuta una orden no atiende los
/// avisos hasta recibir la respuesta, y esperar aquí bloquearía a los dos.
async fn read_messages(
    reader: ReadHalf<NamedPipeClient>,
    events: mpsc::Sender<PlayerEvent>,
    replies: mpsc::Sender<Reply>,
) {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let message: Incoming = match serde_json::from_slice(&line) {
            Ok(message) => message,
            Err(error) => {
                tracing::warn!(%error, "unreadable message from mpv");
                continue;
            }
        };
        let delivered = if message.event.is_some() {
            match player_event(&message) {
                Some(event) => events.try_send(event).is_ok(),
                None => true,
            }
        } else {
            reply(message).is_none_or(|reply| replies.try_send(reply).is_ok())
        };
        if !delivered {
            tracing::error!("mpv messages are not being read, closing the connection");
            return;
        }
    }
}

fn player_event(message: &Incoming) -> Option<PlayerEvent> {
    match message.event.as_deref()? {
        "seek" => Some(PlayerEvent::SeekStarted),
        "playback-restart" => Some(PlayerEvent::PlaybackRestarted),
        "property-change" => match message.name.as_deref()? {
            "pause" => message.data.as_bool().map(PlayerEvent::PauseChanged),
            "speed" => message.data.as_f64().map(PlayerEvent::SpeedChanged),
            "eof-reached" => message.data.as_bool().map(PlayerEvent::EofChanged),
            "paused-for-cache" => message.data.as_bool().map(PlayerEvent::StallChanged),
            "duration" => message.data.as_f64().map(PlayerEvent::DurationChanged),
            "media-title" => {
                let title = message.data.as_str()?;
                Some(PlayerEvent::TitleChanged(title.to_owned()))
            }
            _ => None,
        },
        "start-file" => Some(PlayerEvent::LoadStarted),
        "end-file" if message.reason.as_deref() == Some("error") => {
            let error = message.file_error.clone().unwrap_or_default();
            Some(PlayerEvent::LoadFailed(error))
        }
        "log-message" => {
            let prefix = message.prefix.as_deref().unwrap_or_default();
            let text = message.text.as_deref()?.trim();
            Some(PlayerEvent::ErrorLogged(format!("{prefix}: {text}")))
        }
        _ => None,
    }
}

fn reply(message: Incoming) -> Option<Reply> {
    let result = match message.error?.as_str() {
        "success" => Ok(message.data),
        error => Err(error.to_owned()),
    };
    Some(Reply {
        request_id: message.request_id?,
        result,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Incoming {
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn events_captured_from_mpv_are_understood() {
        let cases = [
            (
                r#"{"event":"property-change","name":"pause","data":true}"#,
                Some(PlayerEvent::PauseChanged(true)),
            ),
            (
                r#"{"event":"property-change","id":5,"name":"speed","data":1.05}"#,
                Some(PlayerEvent::SpeedChanged(1.05)),
            ),
            (r#"{"event":"seek"}"#, Some(PlayerEvent::SeekStarted)),
            (
                r#"{"event":"playback-restart"}"#,
                Some(PlayerEvent::PlaybackRestarted),
            ),
            // Al cerrarse, mpv avisa de propiedades que ya no tienen valor.
            (
                r#"{"event":"property-change","id":4,"name":"eof-reached"}"#,
                None,
            ),
            (
                r#"{"event":"property-change","id":2,"name":"seeking","data":true}"#,
                None,
            ),
            (r#"{"event":"audio-reconfig"}"#, None),
            (
                r#"{"event":"end-file","reason":"error","playlist_entry_id":1,"file_error":"loading failed"}"#,
                Some(PlayerEvent::LoadFailed("loading failed".to_owned())),
            ),
            (
                r#"{"event":"end-file","reason":"stop","playlist_entry_id":1}"#,
                None,
            ),
            (
                r#"{"event":"log-message","prefix":"ytdl_hook","level":"error","text":"ERROR: Video unavailable\n"}"#,
                Some(PlayerEvent::ErrorLogged(
                    "ytdl_hook: ERROR: Video unavailable".to_owned(),
                )),
            ),
        ];
        for (line, expected) in cases {
            assert_eq!(player_event(&parse(line)), expected, "{line}");
        }
    }

    #[test]
    fn replies_carry_their_request_and_result() {
        let ok = reply(parse(r#"{"data":1.5,"request_id":7,"error":"success"}"#)).unwrap();
        assert_eq!((ok.request_id, ok.result), (7, Ok(json!(1.5))));
        let failed = reply(parse(r#"{"request_id":8,"error":"property unavailable"}"#)).unwrap();
        assert_eq!(failed.result, Err("property unavailable".to_owned()));
    }
}
