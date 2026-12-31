//! Lado de quien ve el archivo sin tenerlo.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};
use std::{fmt, io};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, Response, StatusCode};
use axum::routing::get;
use futures_util::stream;
use iroh::endpoint::{Connection, RecvStream, RelayMode, default_relay_mode};
use iroh::{Endpoint, EndpointAddr, TransportAddr};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::wire::{self, Pass, Request, Source};
use crate::{CLOSE_TIMEOUT, Identity, PeerId, TransferError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(1);
const CHUNK: usize = 256 * 1024;

/// Archivo de otro miembro que se está recibiendo.
#[derive(Debug)]
pub struct Receiving {
    endpoint: Endpoint,
    url: String,
    local: Arc<Local>,
    relays: RelayMode,
    server: JoinHandle<()>,
}

/// Lo recibido desde la última consulta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Bytes que han llegado.
    pub bytes: u64,
    /// Tiempo que el reproductor ha estado esperándolos. Si tiene reserva de sobra deja de
    /// pedir, y ese tiempo no cuenta.
    pub waited: Duration,
}

#[derive(Debug, Default)]
struct Meter {
    bytes: AtomicU64,
    waited_micros: AtomicU64,
}

/// Camino hasta quien envía. Se rehace solo si se corta.
#[derive(Debug)]
struct Link {
    endpoint: Endpoint,
    address: std::sync::Mutex<EndpointAddr>,
    pass: Pass,
    connection: Mutex<Option<Connection>>,
}

#[derive(Debug)]
struct Local {
    token: String,
    size: u64,
    link: Link,
    meter: Meter,
}

impl Receiving {
    /// Se prepara para recibir un archivo de `size` bytes. Todavía no conecta: los fallos de
    /// red se notan como un vídeo que tarda en cargar.
    ///
    /// `source` es lo que ha publicado en la sala `owner`, y no es de fiar.
    ///
    /// # Errors
    ///
    /// [`TransferError::Source`] si la dirección no vale; el resto, si este equipo no permite
    /// abrir conexiones.
    pub async fn start(
        identity: &Identity,
        source: &str,
        owner: PeerId,
        size: u64,
    ) -> Result<Self, TransferError> {
        Self::with_relays(identity, source, owner, size, default_relay_mode()).await
    }

    pub(crate) async fn with_relays(
        identity: &Identity,
        source: &str,
        owner: PeerId,
        size: u64,
        relays: RelayMode,
    ) -> Result<Self, TransferError> {
        let source: Source = serde_json::from_str(source).map_err(|_| TransferError::Source)?;
        if *source.address.id.as_bytes() != owner {
            return Err(TransferError::Source);
        }
        let address = usable(source.address, &relays);

        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(io::Error::from)?;
        let token = format!("{:032x}", u128::from_le_bytes(random));
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/{token}", listener.local_addr()?);

        let endpoint = identity.bind(relays.clone()).await?;
        let local = Arc::new(Local {
            token,
            size,
            link: Link {
                endpoint: endpoint.clone(),
                address: std::sync::Mutex::new(address),
                pass: source.pass,
                connection: Mutex::new(None),
            },
            meter: Meter::default(),
        });
        let router = Router::new()
            .route("/{token}", get(serve))
            .with_state(Arc::clone(&local));
        let server = tokio::spawn(async move {
            if let Err(error) = axum::serve(listener, router).await {
                tracing::error!(%error, "the local video server has stopped");
            }
        });
        Ok(Self {
            endpoint,
            url,
            local,
            relays,
            server,
        })
    }

    /// Dirección que hay que abrir en el reproductor. Solo funciona en este equipo.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Adopta la dirección que publica ahora quien envía. Devuelve `false` si ya no ofrece
    /// este archivo.
    pub fn follow(&self, source: &str) -> bool {
        let link = &self.local.link;
        let mut address = link.address.lock().unwrap_or_else(PoisonError::into_inner);
        match serde_json::from_str::<Source>(source) {
            Ok(source) if source.pass == link.pass && source.address.id == address.id => {
                *address = usable(source.address, &self.relays);
                true
            }
            _ => false,
        }
    }

    /// Cuánto ha llegado desde la llamada anterior.
    #[must_use]
    pub fn progress(&self) -> Progress {
        let meter = &self.local.meter;
        let waited = meter.waited_micros.swap(0, Ordering::Relaxed);
        Progress {
            bytes: meter.bytes.swap(0, Ordering::Relaxed),
            waited: Duration::from_micros(waited),
        }
    }

    /// Deja de recibir.
    pub async fn stop(self) {
        let _ = timeout(CLOSE_TIMEOUT, self.endpoint.close()).await;
    }
}

impl Drop for Receiving {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// Descarta los servidores de paso desconocidos: no se usan los que diga otra persona.
fn usable(mut address: EndpointAddr, relays: &RelayMode) -> EndpointAddr {
    let known = relays.relay_map();
    address.addrs.retain(|address| match address {
        TransportAddr::Relay(url) => known.contains(url),
        TransportAddr::Ip(_) => true,
        _ => false,
    });
    address
}

impl Link {
    async fn request(&self, offset: u64, length: u64) -> Result<RecvStream, Broken> {
        let connection = self.connection().await?;
        let (mut send, receive) = connection.open_bi().await.map_err(Broken::new)?;
        let request = Request {
            pass: self.pass,
            offset,
            length,
        };
        let request = send.write_all(&request.to_bytes()).await;
        request.map_err(Broken::new)?;
        send.finish().map_err(Broken::new)?;
        Ok(receive)
    }

    async fn connection(&self) -> Result<Connection, Broken> {
        // El cerrojo se mantiene al conectar para que dos peticiones no conecten a la vez.
        let mut current = self.connection.lock().await;
        if let Some(connection) = current.as_ref()
            && connection.close_reason().is_none()
        {
            return Ok(connection.clone());
        }
        let address = self
            .address
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let connect = self.endpoint.connect(address, wire::ALPN);
        let connection = timeout(CONNECT_TIMEOUT, connect)
            .await
            .map_err(Broken::new)?
            .map_err(Broken::new)?;
        *current = Some(connection.clone());
        Ok(connection)
    }
}

/// Fallo pasajero: siempre se vuelve a intentar, así que solo sirve para el registro.
#[derive(Debug)]
struct Broken(String);

impl Broken {
    fn new(error: impl fmt::Display) -> Self {
        Self(error.to_string())
    }
}

async fn serve(
    State(local): State<Arc<Local>>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Result<Response<Body>, StatusCode> {
    if token != local.token {
        return Err(StatusCode::NOT_FOUND);
    }
    let size = local.size;
    let range = headers.get(RANGE).and_then(|range| range.to_str().ok());
    let range = range.and_then(parse_range);
    let (start, end) = match range {
        Some((start, end)) => (start, end.map_or(size, |end| end.min(size))),
        None => (0, size),
    };
    if range.is_some() && start >= end {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let mut response = Response::builder()
        .header(ACCEPT_RANGES, "bytes")
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, end - start);
    if range.is_some() {
        response = response
            .status(StatusCode::PARTIAL_CONTENT)
            .header(CONTENT_RANGE, format!("bytes {start}-{}/{size}", end - 1));
    }
    let piece = Piece {
        local,
        position: start,
        end,
        stream: None,
    };
    response
        .body(Body::from_stream(stream::unfold(piece, Piece::next)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Lee `bytes=inicio-` y `bytes=inicio-fin`. El final que devuelve no está incluido.
///
/// Las demás formas no las usa mpv, y es correcto responder con el archivo entero.
fn parse_range(range: &str) -> Option<(u64, Option<u64>)> {
    let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
    let start = start.parse().ok()?;
    let end = match end {
        "" => None,
        end => Some(end.parse::<u64>().ok()?.checked_add(1)?),
    };
    Some((start, end))
}

/// Respuesta a medio enviar al reproductor.
struct Piece {
    local: Arc<Local>,
    position: u64,
    end: u64,
    stream: Option<RecvStream>,
}

impl Piece {
    /// Siguiente trozo. Si se corta la conexión sigue intentándolo desde donde iba, y para el
    /// reproductor es solo una pausa en la descarga.
    async fn next(mut self) -> Option<(io::Result<Bytes>, Self)> {
        if self.position >= self.end {
            return None;
        }
        let started = Instant::now();
        let chunk = loop {
            match self.read().await {
                Ok(chunk) => break chunk,
                Err(_) if self.local.link.endpoint.is_closed() => {
                    return Some((Err(io::ErrorKind::ConnectionAborted.into()), self));
                }
                Err(Broken(error)) => {
                    tracing::warn!(error, "the sender does not answer, trying again");
                    self.stream = None;
                    sleep(RETRY).await;
                }
            }
        };
        self.position += chunk.len() as u64;
        let meter = &self.local.meter;
        let waited = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        meter.waited_micros.fetch_add(waited, Ordering::Relaxed);
        meter.bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        Some((Ok(chunk), self))
    }

    async fn read(&mut self) -> Result<Bytes, Broken> {
        let left = self.end - self.position;
        let stream = match &mut self.stream {
            Some(stream) => stream,
            none => none.insert(self.local.link.request(self.position, left).await?),
        };
        let limit = usize::try_from(left).map_or(CHUNK, |left| left.min(CHUNK));
        let chunk = stream.read_chunk(limit).await.map_err(Broken::new)?;
        chunk.ok_or_else(|| Broken::new("the sender stopped early"))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "un fallo aquí es un fallo de la prueba")]

    use std::collections::HashSet;
    use std::fs;
    use std::path::PathBuf;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use tokio::sync::watch;

    use super::*;
    use crate::Sharing;

    const SIZE: usize = 3_000_000;

    /// Archivo temporal con contenido distinto en cada posición.
    struct TestFile(PathBuf, Vec<u8>);

    impl TestFile {
        fn new(name: &str) -> Self {
            let name = format!("syncview-{name}-{}", std::process::id());
            let path = std::env::temp_dir().join(name);
            let content: Vec<u8> = (0..SIZE as u32 / 4).flat_map(u32::to_le_bytes).collect();
            fs::write(&path, &content).unwrap();
            Self(path, content)
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    struct Pair {
        file: TestFile,
        members: watch::Sender<HashSet<PeerId>>,
        owner: Identity,
        guest: Identity,
        sharing: Sharing,
    }

    async fn pair(name: &str) -> Pair {
        let file = TestFile::new(name);
        let (owner, guest) = (Identity::generate(), Identity::generate());
        let members = watch::Sender::new(HashSet::from([owner.peer(), guest.peer()]));
        let sharing =
            Sharing::with_relays(&owner, &file.0, members.subscribe(), RelayMode::Disabled)
                .await
                .unwrap();
        Pair {
            file,
            members,
            owner,
            guest,
            sharing,
        }
    }

    impl Pair {
        async fn receive(&self, who: &Identity) -> Result<Receiving, TransferError> {
            let (source, owner) = (self.sharing.source(), self.owner.peer());
            Receiving::with_relays(who, &source, owner, SIZE as u64, RelayMode::Disabled).await
        }
    }

    async fn ask(url: &str, range: Option<&str>) -> (u16, Vec<u8>) {
        let (host, path) = url
            .strip_prefix("http://")
            .unwrap()
            .split_once('/')
            .unwrap();
        let mut request = format!("GET /{path} HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n");
        if let Some(range) = range {
            request += &format!("range: {range}\r\n");
        }
        request += "\r\n";
        let mut stream = TcpStream::connect(host).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await.unwrap();
        let head = response
            .windows(4)
            .position(|end| end == b"\r\n\r\n")
            .unwrap();
        let body = response.split_off(head + 4);
        let head = String::from_utf8(response).unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, body)
    }

    #[tokio::test]
    async fn any_piece_of_the_file_arrives_intact() {
        let pair = pair("pieces").await;
        let receiving = pair.receive(&pair.guest).await.unwrap();
        let (url, content) = (receiving.url(), &pair.file.1);

        assert_eq!(ask(url, None).await, (200, content.clone()));
        assert!(receiving.progress().bytes >= SIZE as u64);
        assert_eq!(receiving.progress().bytes, 0);
        let middle = ask(url, Some("bytes=1000001-1999999")).await;
        assert_eq!(middle, (206, content[1_000_001..=1_999_999].to_vec()));
        let end = ask(url, Some("bytes=2999990-")).await;
        assert_eq!(end, (206, content[2_999_990..].to_vec()));
        assert_eq!(ask(url, Some("bytes=3000000-")).await.0, 416);
    }

    #[tokio::test]
    async fn only_the_player_knows_the_local_address() {
        let pair = pair("token").await;
        let receiving = pair.receive(&pair.guest).await.unwrap();
        let (base, _) = receiving.url().rsplit_once('/').unwrap();
        assert!(base.starts_with("http://127.0.0.1:"));
        assert_eq!(ask(&format!("{base}/otro"), None).await.0, 404);
    }

    #[tokio::test]
    async fn only_members_receive_the_file() {
        let pair = pair("members").await;
        let stranger = pair.receive(&Identity::generate()).await.unwrap();
        let wait = Duration::from_secs(3);
        assert!(timeout(wait, ask(stranger.url(), None)).await.is_err());

        // En cuanto entra en la sala, la misma petición funciona.
        let guest = pair.receive(&pair.guest).await.unwrap();
        pair.members
            .send_replace(HashSet::from([pair.owner.peer()]));
        assert!(timeout(wait, ask(guest.url(), None)).await.is_err());
        let both = HashSet::from([pair.owner.peer(), pair.guest.peer()]);
        pair.members.send_replace(both);
        assert_eq!(ask(guest.url(), None).await.1, pair.file.1);
    }

    #[tokio::test]
    async fn a_source_must_belong_to_who_shared_the_file() {
        let pair = pair("source").await;
        let source = pair.sharing.source();
        let someone = Identity::generate().peer();
        for (source, owner) in [(source.as_str(), someone), ("{}", pair.owner.peer())] {
            let result = Receiving::with_relays(
                &pair.guest,
                source,
                owner,
                SIZE as u64,
                RelayMode::Disabled,
            );
            assert!(matches!(result.await, Err(TransferError::Source)));
        }
    }

    #[tokio::test]
    async fn a_new_address_is_followed_and_another_offer_is_not() {
        let pair = pair("follow").await;
        let mut moved: Source = serde_json::from_str(&pair.sharing.source()).unwrap();
        let right = moved.address.clone();
        moved.address.addrs.clear();
        let lost = serde_json::to_string(&moved).unwrap();
        let owner = pair.owner.peer();
        let receiving =
            Receiving::with_relays(&pair.guest, &lost, owner, SIZE as u64, RelayMode::Disabled);
        let receiving = receiving.await.unwrap();
        moved.address = right;
        assert!(receiving.follow(&serde_json::to_string(&moved).unwrap()));
        assert_eq!(ask(receiving.url(), None).await.1, pair.file.1);
        moved.pass = [0; 16];
        assert!(!receiving.follow(&serde_json::to_string(&moved).unwrap()));
    }

    #[tokio::test]
    async fn requests_outside_the_offer_are_not_answered() {
        let pair = pair("outside").await;
        let source: Source = serde_json::from_str(&pair.sharing.source()).unwrap();
        let link = |pass| async move {
            Link {
                endpoint: pair.guest.bind(RelayMode::Disabled).await.unwrap(),
                address: std::sync::Mutex::new(source.address),
                pass,
                connection: Mutex::new(None),
            }
        };
        let link = link(source.pass).await;
        let size = SIZE as u64;
        for (offset, length) in [(0, size + 1), (size, 1), (u64::MAX, 2)] {
            let mut stream = link.request(offset, length).await.unwrap();
            assert_eq!(stream.read_chunk(1).await.unwrap(), None);
        }
        let other = Link {
            pass: [0; 16],
            ..link
        };
        let mut stream = other.request(0, 1).await.unwrap();
        assert_eq!(stream.read_chunk(1).await.unwrap(), None);
    }

    #[tokio::test]
    #[ignore = "usa los servidores de paso públicos de iroh"]
    async fn two_people_meet_through_a_relay() {
        let file = TestFile::new("relay");
        let (owner, guest) = (Identity::generate(), Identity::generate());
        let members = watch::Sender::new(HashSet::from([guest.peer()]));
        let sharing = Sharing::start(&owner, &file.0, members.subscribe())
            .await
            .unwrap();
        let mut source: Source = serde_json::from_str(&sharing.source()).unwrap();
        source.address.addrs.retain(TransportAddr::is_relay);
        assert!(!source.address.is_empty(), "no hay servidor de paso");
        let source = serde_json::to_string(&source).unwrap();
        let receiving = Receiving::start(&guest, &source, owner.peer(), SIZE as u64);
        let receiving = receiving.await.unwrap();
        assert_eq!(ask(receiving.url(), None).await.1, file.1);
    }

    #[test]
    fn ranges_are_understood() {
        assert_eq!(parse_range("bytes=5-"), Some((5, None)));
        assert_eq!(parse_range("bytes=5-9"), Some((5, Some(10))));
        for other in ["bytes=-5", "bytes=a-b", "items=1-2", "bytes=1-2,5-6"] {
            assert_eq!(parse_range(other), None, "{other}");
        }
    }
}
