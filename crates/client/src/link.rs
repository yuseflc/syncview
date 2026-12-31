//! Conexión con el servidor. Se rehace sola tras un corte y recupera el sitio en la sala.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use protocol::{ClientMessage, Hello, MAX_SERVER_MESSAGE_BYTES, ServerMessage};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{MissedTickBehavior, interval, sleep, timeout, timeout_at};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{StatusCode, Uri};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, client_async_tls_with_config};

use crate::view::EndReason;

const QUEUE: usize = 64;
/// Un alojamiento gratuito duerme al servidor si nadie lo usa, y despertarlo lleva cerca de
/// un minuto.
const PATIENCE: Patience = Patience {
    attempt: Duration::from_secs(10),
    hint: Duration::from_secs(3),
    wake: Duration::from_secs(90),
};
/// El servidor contesta a cada ping, así que un silencio más largo es un corte.
const SILENCE: Duration = Duration::from_secs(8);
const PING: Duration = Duration::from_secs(2);
/// Al entrar se hacen varias medidas seguidas para tener pronto un reloj fiable.
const FIRST_PINGS: u32 = 8;
const FIRST_PING_GAP: Duration = Duration::from_millis(60);
const RETRY_MIN: Duration = Duration::from_millis(250);
const RETRY_MAX: Duration = Duration::from_secs(5);
/// Mientras el servidor despierta se insiste más, para entrar en cuanto esté listo.
const RETRY_MAX_WAKING: Duration = Duration::from_secs(2);
const LEAVE_TIMEOUT: Duration = Duration::from_secs(1);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Cuánto se espera al servidor.
#[derive(Debug, Clone, Copy)]
struct Patience {
    /// Lo que puede durar un intento de conexión.
    attempt: Duration,
    /// Lo que puede tardar en contestar antes de avisar de que está despertando.
    hint: Duration,
    /// Tiempo durante el que se repite la primera conexión si parece que está despertando.
    wake: Duration,
}

/// Lo que ocurre en la conexión.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "casi todos los sucesos son mensajes y la cola es corta"
)]
pub(crate) enum LinkEvent {
    /// Ha llegado un mensaje.
    Message {
        message: ServerMessage,
        received: Instant,
    },
    /// Aún no se ha entrado: el servidor existe, pero parece que está despertando.
    Waking,
    /// Se ha cortado y se está intentando volver.
    Lost,
    /// No se va a volver a intentar.
    Ended(EndReason),
}

/// Conexión en marcha. Al soltarla se corta.
#[derive(Debug)]
pub(crate) struct Link {
    outgoing: mpsc::Sender<ClientMessage>,
    events: mpsc::Receiver<LinkEvent>,
    task: JoinHandle<()>,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Link {
    /// Empieza a conectar. `started` es el origen del reloj local.
    pub(crate) fn open(url: String, hello: Hello, started: Instant) -> Self {
        Self::open_with(url, hello, started, PATIENCE)
    }

    fn open_with(url: String, hello: Hello, started: Instant, patience: Patience) -> Self {
        let (outgoing, to_send) = mpsc::channel(QUEUE);
        let (event_sender, events) = mpsc::channel(QUEUE);
        let worker = Worker {
            url,
            hello,
            started,
            patience,
            joined: false,
            outgoing: to_send,
            events: event_sender,
        };
        Self {
            outgoing,
            events,
            task: tokio::spawn(worker.run()),
        }
    }

    /// Envía un mensaje. Si no hay conexión se pierde: al volver, manda el servidor.
    pub(crate) async fn send(&self, message: ClientMessage) {
        // Solo falla cuando la conexión ha terminado, y eso ya se avisa con `Ended`.
        let _ = self.outgoing.send(message).await;
    }

    /// Siguiente suceso.
    pub(crate) async fn next(&mut self) -> LinkEvent {
        match self.events.recv().await {
            Some(event) => event,
            None => LinkEvent::Ended(EndReason::Unreachable),
        }
    }

    /// Avisa de que el usuario se va y espera a que se envíe.
    pub(crate) async fn leave(mut self) {
        self.send(ClientMessage::Leave).await;
        self.events.close();
        let _ = timeout(LEAVE_TIMEOUT, &mut self.task).await;
    }
}

struct Worker {
    url: String,
    hello: Hello,
    started: Instant,
    patience: Patience,
    joined: bool,
    outgoing: mpsc::Receiver<ClientMessage>,
    events: mpsc::Sender<LinkEvent>,
}

/// Cómo acaba una conexión.
enum Outcome {
    /// El usuario se ha ido, o la app ya no escucha.
    Left,
    Refused(EndReason),
    Lost {
        error: String,
        /// Puede que el servidor esté despertando.
        waking: bool,
    },
}

impl Worker {
    async fn run(mut self) {
        let mut retry = RETRY_MIN;
        let first_attempt = Instant::now();
        loop {
            let waking = (!self.joined).then_some(&self.events);
            let attempt = connect(&self.url, self.patience, waking);
            let outcome = match unless_left(&mut self.outgoing, attempt).await {
                None => return,
                Some(Ok(socket)) => self.converse(socket, &mut retry).await,
                Some(Err(error)) => Outcome::Lost {
                    waking: error.may_be_waking(),
                    error: error.to_string(),
                },
            };
            let ended = match outcome {
                Outcome::Left => return,
                Outcome::Refused(reason) => reason,
                Outcome::Lost { error, waking } => {
                    tracing::warn!(%error, "connection lost");
                    let event = if self.joined {
                        Some(LinkEvent::Lost)
                    } else if waking && first_attempt.elapsed() < self.patience.wake {
                        Some(LinkEvent::Waking)
                    } else {
                        None
                    };
                    if let Some(event) = event {
                        if self.events.send(event).await.is_err()
                            || unless_left(&mut self.outgoing, sleep(retry))
                                .await
                                .is_none()
                        {
                            return;
                        }
                        let longest = if self.joined {
                            RETRY_MAX
                        } else {
                            RETRY_MAX_WAKING
                        };
                        retry = (retry * 2).min(longest);
                        continue;
                    }
                    EndReason::Unreachable
                }
            };
            let _ = self.events.send(LinkEvent::Ended(ended)).await;
            return;
        }
    }

    async fn converse(&mut self, socket: Socket, retry: &mut Duration) -> Outcome {
        match self.exchange(socket, retry).await {
            Ok(outcome) => outcome,
            // Si ha llegado a abrir la conexión, ya estaba despierto.
            Err(error) => Outcome::Lost {
                error: error.to_string(),
                waking: false,
            },
        }
    }

    async fn exchange(
        &mut self,
        mut socket: Socket,
        retry: &mut Duration,
    ) -> Result<Outcome, LinkError> {
        send(&mut socket, &ClientMessage::Hello(self.hello.clone())).await?;
        let mut ping = interval(FIRST_PING_GAP);
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut pings = 0;
        loop {
            tokio::select! {
                message = timeout(SILENCE, receive(&mut socket)) => {
                    let message = message.map_err(|_| LinkError::Silent)??;
                    match &message {
                        ServerMessage::Refused { reason, limit } => {
                            return Ok(Outcome::Refused(match *limit {
                                Some(limit) => EndReason::Limited { limit },
                                None => EndReason::Refused { reason: *reason },
                            }));
                        }
                        ServerMessage::Welcome { code, token, .. } => {
                            self.hello.room = Some(code.clone());
                            self.hello.resume = Some(*token);
                            self.joined = true;
                            *retry = RETRY_MIN;
                            // Lo que se pidió durante el corte ya no tiene sentido.
                            while let Ok(message) = self.outgoing.try_recv() {
                                if message == ClientMessage::Leave {
                                    send(&mut socket, &message).await?;
                                    return Ok(Outcome::Left);
                                }
                            }
                        }
                        _ => {}
                    }
                    let event = LinkEvent::Message { message, received: Instant::now() };
                    if self.events.send(event).await.is_err() {
                        return Ok(Outcome::Left);
                    }
                }
                message = self.outgoing.recv() => {
                    let Some(message) = message else { return Ok(Outcome::Left) };
                    send(&mut socket, &message).await?;
                    if message == ClientMessage::Leave {
                        let _ = socket.close(None).await;
                        return Ok(Outcome::Left);
                    }
                }
                _ = ping.tick() => {
                    pings += 1;
                    if pings == FIRST_PINGS {
                        ping = interval(PING);
                        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
                    }
                    let client_time = self.started.elapsed().as_secs_f64();
                    send(&mut socket, &ClientMessage::Ping { client_time }).await?;
                }
            }
        }
    }
}

/// Hace algo mientras no hay conexión. Devuelve `None` si mientras tanto el usuario se va; lo
/// demás que pida se pierde.
async fn unless_left<T>(
    outgoing: &mut mpsc::Receiver<ClientMessage>,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::pin!(work);
    loop {
        tokio::select! {
            result = &mut work => return Some(result),
            message = outgoing.recv() => {
                if matches!(message, None | Some(ClientMessage::Leave)) {
                    return None;
                }
            }
        }
    }
}

/// Por qué no se ha abierto la conexión.
#[derive(Debug, thiserror::Error)]
enum ConnectError {
    #[error("nothing answers at that address")]
    Unreachable,
    #[error("the server did not answer in time")]
    Unanswered,
    #[error(transparent)]
    Socket(#[from] tungstenite::Error),
}

impl ConnectError {
    /// Indica si puede deberse a que el servidor está despertando.
    ///
    /// Mientras lo hace, quien lo aloja acepta la conexión y la deja esperando o contesta que
    /// aún no está. Una dirección mal escrita falla de otra forma: no existe el dominio, nadie
    /// escucha, el certificado es de otro o la página no se encuentra.
    fn may_be_waking(&self) -> bool {
        match self {
            Self::Unanswered => true,
            Self::Socket(tungstenite::Error::Http(response)) => matches!(
                response.status(),
                StatusCode::TOO_MANY_REQUESTS
                    | StatusCode::BAD_GATEWAY
                    | StatusCode::SERVICE_UNAVAILABLE
                    | StatusCode::GATEWAY_TIMEOUT
            ),
            Self::Unreachable | Self::Socket(_) => false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum LinkError {
    #[error("the server went silent")]
    Silent,
    #[error("the server closed the connection")]
    Closed,
    #[error("unreadable message: {0}")]
    Format(#[from] serde_json::Error),
    #[error(transparent)]
    Socket(#[from] tungstenite::Error),
}

/// Intenta conectar una vez. Si el servidor acepta la conexión pero tarda en contestar, avisa
/// por `waking`.
async fn connect(
    url: &str,
    patience: Patience,
    waking: Option<&mpsc::Sender<LinkEvent>>,
) -> Result<Socket, ConnectError> {
    let deadline = tokio::time::Instant::now() + patience.attempt;
    let request = url.into_client_request()?;
    let stream = timeout_at(deadline, reach(request.uri()))
        .await
        .map_err(|_| ConnectError::Unreachable)??;

    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_SERVER_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_SERVER_MESSAGE_BYTES));
    let handshake = client_async_tls_with_config(request, stream, Some(config), None);
    let handshake = timeout_at(deadline, handshake);
    tokio::pin!(handshake);
    let answer = match timeout(patience.hint, &mut handshake).await {
        Ok(answer) => answer,
        Err(_) => {
            if let Some(events) = waking {
                // Si la app ya no escucha, se nota al terminar el intento.
                let _ = events.send(LinkEvent::Waking).await;
            }
            handshake.await
        }
    };
    let (socket, _) = answer.map_err(|_| ConnectError::Unanswered)??;
    Ok(socket)
}

/// Abre la conexión TCP.
async fn reach(uri: &Uri) -> Result<TcpStream, tungstenite::Error> {
    let port = match uri.port_u16() {
        Some(port) => port,
        None if uri.scheme_str() == Some("wss") => 443,
        None => 80,
    };
    let host = uri.host().unwrap_or_default();
    let stream = TcpStream::connect(format!("{host}:{port}")).await?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

async fn send(socket: &mut Socket, message: &ClientMessage) -> Result<(), LinkError> {
    let text = serde_json::to_string(message)?;
    timeout(SILENCE, socket.send(Message::Text(text.into())))
        .await
        .map_err(|_| LinkError::Silent)??;
    Ok(())
}

async fn receive(socket: &mut Socket) -> Result<ServerMessage, LinkError> {
    loop {
        match socket.next().await.ok_or(LinkError::Closed)?? {
            Message::Text(text) => return Ok(serde_json::from_str(&text)?),
            Message::Close(_) => return Err(LinkError::Closed),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use protocol::PROTOCOL_VERSION;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    const QUICK: Patience = Patience {
        attempt: Duration::from_millis(600),
        hint: Duration::from_millis(100),
        wake: Duration::from_millis(1500),
    };
    const WAIT: Duration = Duration::from_secs(10);

    fn open(address: &str, patience: Patience) -> Link {
        let hello = Hello {
            version: PROTOCOL_VERSION,
            name: "Ana".parse().unwrap(),
            room: None,
            resume: None,
            peer: None,
        };
        let url = format!("ws://{address}/ws");
        Link::open_with(url, hello, Instant::now(), patience)
    }

    async fn listen() -> (TcpListener, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        (listener, address)
    }

    /// Contesta a una petición con un código HTTP.
    async fn answer(listener: &TcpListener, status: &str) {
        let (mut stream, _) = listener.accept().await.unwrap();
        let _ = stream.read(&mut [0; 1024]).await;
        let response = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n");
        let _ = stream.write_all(response.as_bytes()).await;
    }

    async fn next(link: &mut Link) -> LinkEvent {
        timeout(WAIT, link.next()).await.unwrap()
    }

    #[tokio::test]
    async fn the_first_connection_waits_for_a_sleeping_server() {
        let (listener, address) = listen().await;
        let mut link = open(&address, QUICK);
        tokio::spawn(async move {
            // Primero acepta la conexión sin contestar y luego dice que aún no está.
            let silent = listener.accept().await.unwrap();
            answer(&listener, "502 Bad Gateway").await;
            answer(&listener, "503 Service Unavailable").await;
            server::serve(listener, server::Config::default()).await?;
            drop(silent);
            std::io::Result::Ok(())
        });
        let started = Instant::now();
        assert!(matches!(next(&mut link).await, LinkEvent::Waking));
        let hinted = started.elapsed();
        assert!(
            hinted < QUICK.attempt,
            "avisa antes de rendirse: {hinted:?}"
        );
        let welcome = loop {
            match next(&mut link).await {
                LinkEvent::Waking => {}
                LinkEvent::Message { message, .. } => break message,
                other => panic!("{other:?}"),
            }
        };
        assert!(matches!(welcome, ServerMessage::Welcome { .. }));
    }

    #[tokio::test]
    async fn a_server_that_never_wakes_up_is_given_up() {
        let (listener, address) = listen().await;
        let mut link = open(&address, QUICK);
        tokio::spawn(async move {
            loop {
                answer(&listener, "503 Service Unavailable").await;
            }
        });
        let started = Instant::now();
        let reason = loop {
            match next(&mut link).await {
                LinkEvent::Waking => {}
                LinkEvent::Ended(reason) => break reason,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(reason, EndReason::Unreachable);
        assert!(started.elapsed() >= QUICK.wake);
    }

    #[tokio::test]
    async fn a_network_with_too_many_rooms_is_told_so() {
        let (listener, address) = listen().await;
        tokio::spawn(server::serve(listener, server::Config::default()));
        let mut rooms = Vec::new();
        for _ in 0..server::ROOMS_PER_NETWORK {
            let mut link = open(&address, PATIENCE);
            assert!(matches!(next(&mut link).await, LinkEvent::Message { .. }));
            rooms.push(link);
        }
        let LinkEvent::Ended(reason) = next(&mut open(&address, PATIENCE)).await else {
            panic!("ha podido crear otra");
        };
        let limit = protocol::NetworkLimit::Rooms;
        assert_eq!(reason, EndReason::Limited { limit });
        let json = r#"{"kind":"limited","limit":"rooms"}"#;
        assert_eq!(serde_json::to_string(&reason).unwrap(), json);
    }

    #[tokio::test]
    async fn a_wrong_address_fails_at_the_first_attempt() {
        let (listener, address) = listen().await;
        let mut link = open(&address, PATIENCE);
        // Otra web: contesta, pero ahí no hay ningún servidor de SyncView.
        answer(&listener, "404 Not Found").await;
        let ended = next(&mut link).await;
        assert!(matches!(ended, LinkEvent::Ended(EndReason::Unreachable)));

        // Nadie escucha.
        drop(listener);
        let mut link = open(&address, PATIENCE);
        let ended = next(&mut link).await;
        assert!(matches!(ended, LinkEvent::Ended(EndReason::Unreachable)));

        // Ese equipo no contesta ni siquiera a la conexión TCP.
        assert!(!ConnectError::Unreachable.may_be_waking());
    }

    #[tokio::test]
    async fn leaving_does_not_wait_for_the_server() {
        let (listener, address) = listen().await;
        // En pleno intento, con el servidor callado.
        let mut link = open(&address, PATIENCE);
        let silent = listener.accept().await.unwrap();
        let started = Instant::now();
        link.leave().await;
        assert!(started.elapsed() < LEAVE_TIMEOUT / 2);
        drop(silent);

        // Entre un intento y el siguiente.
        link = open(&address, PATIENCE);
        answer(&listener, "503 Service Unavailable").await;
        assert!(matches!(next(&mut link).await, LinkEvent::Waking));
        let started = Instant::now();
        link.leave().await;
        assert!(started.elapsed() < LEAVE_TIMEOUT / 2);
        let another = timeout(RETRY_MIN * 2, listener.accept()).await;
        assert!(another.is_err(), "no debe volver a intentarlo");
    }
}
