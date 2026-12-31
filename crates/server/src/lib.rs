//! Servidor de sincronización. Solo mueve mensajes pequeños: el vídeo nunca pasa por aquí.

mod connection;
mod invitation;
mod limits;
mod networks;
mod rooms;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use axum::serve::ListenerExt;
use protocol::MAX_CLIENT_MESSAGE_BYTES;
use tokio::net::TcpListener;
use tokio::time::interval;
use url::Url;

use networks::Tally;
pub use networks::{CONNECTIONS_PER_NETWORK, ROOMS_PER_NETWORK, SPARE_CONNECTIONS_PER_NETWORK};
use rooms::Rooms;

const SWEEP: Duration = Duration::from_secs(1);

/// Opciones del servidor.
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Dónde descargar la app. Se muestra en la página de invitación.
    pub download: Option<Url>,
    /// Cabecera en la que el proxy de delante escribe la IP del cliente, y solo esa.
    ///
    /// El proxy tiene que impedir que el cliente la escriba por su cuenta. Sin proxy se deja
    /// vacía y vale la IP de la conexión.
    pub ip_header: Option<HeaderName>,
}

#[derive(Debug)]
struct App {
    rooms: Rooms,
    connections: Arc<Tally>,
    config: Config,
}

/// Atiende conexiones hasta que falle el puerto.
///
/// # Errors
///
/// Devuelve el error de `listener`.
pub async fn serve(listener: TcpListener, config: Config) -> std::io::Result<()> {
    let app = Arc::new(App {
        rooms: Rooms::default(),
        connections: Arc::default(),
        config,
    });
    // Sin esto, TCP agrupa los mensajes pequeños y añade decenas de milisegundos.
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::warn!(%error, "could not disable Nagle's algorithm");
        }
    });
    let router = Router::new()
        .route("/ws", any(upgrade))
        .route("/j/{code}", get(invitation::page))
        .route("/health", get(|| async { "ok" }))
        .with_state(Arc::clone(&app))
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::select! {
        result = axum::serve(listener, router) => result,
        () = sweep(&app.rooms) => Ok(()),
    }
}

async fn upgrade(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let address = client_address(&app.config, &headers, peer);
    let most = CONNECTIONS_PER_NETWORK + SPARE_CONNECTIONS_PER_NETWORK;
    let Some(permit) = app.connections.admit(address, most) else {
        // Con este código la app insiste un rato, así que entra en cuanto haya sitio.
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    ws.max_message_size(MAX_CLIENT_MESSAGE_BYTES)
        .max_frame_size(MAX_CLIENT_MESSAGE_BYTES)
        // El valor por defecto reserva 128 KB por conexión.
        .read_buffer_size(MAX_CLIENT_MESSAGE_BYTES)
        .on_upgrade(async move |mut socket| {
            if let Err(error) = connection::attend(&mut socket, &app.rooms, &permit).await {
                tracing::info!(error = format!("{error:#}"), "client dropped");
            }
        })
}

/// IP del cliente.
fn client_address(config: &Config, headers: &HeaderMap, peer: SocketAddr) -> IpAddr {
    let Some(name) = &config.ip_header else {
        return peer.ip();
    };
    let address = headers
        .get(name)
        .and_then(|value| value.to_str().ok()?.trim().parse().ok());
    address.unwrap_or_else(|| {
        tracing::warn!(header = %name, "the proxy did not send the client address");
        peer.ip()
    })
}

async fn sweep(rooms: &Rooms) {
    let mut timer = interval(SWEEP);
    loop {
        timer.tick().await;
        rooms.sweep();
    }
}
