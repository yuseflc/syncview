//! Servidor de sincronización. Solo mueve mensajes pequeños: el vídeo nunca pasa por aquí.

mod connection;
mod invitation;
mod limits;
mod rooms;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::response::Response;
use axum::routing::{any, get};
use axum::serve::ListenerExt;
use protocol::MAX_CLIENT_MESSAGE_BYTES;
use tokio::net::TcpListener;
use tokio::time::interval;
use url::Url;

use rooms::Rooms;

const SWEEP: Duration = Duration::from_secs(1);

/// Opciones del servidor.
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Dónde descargar la app. Se muestra en la página de invitación.
    pub download: Option<Url>,
}

#[derive(Debug)]
struct App {
    rooms: Rooms,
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
        .with_state(Arc::clone(&app));
    tokio::select! {
        result = axum::serve(listener, router) => result,
        () = sweep(&app.rooms) => Ok(()),
    }
}

async fn upgrade(State(app): State<Arc<App>>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(MAX_CLIENT_MESSAGE_BYTES)
        .max_frame_size(MAX_CLIENT_MESSAGE_BYTES)
        // El valor por defecto reserva 128 KB por conexión.
        .read_buffer_size(MAX_CLIENT_MESSAGE_BYTES)
        .on_upgrade(async move |mut socket| {
            if let Err(error) = connection::attend(&mut socket, &app.rooms).await {
                tracing::info!(error = format!("{error:#}"), "client dropped");
            }
        })
}

async fn sweep(rooms: &Rooms) {
    let mut timer = interval(SWEEP);
    loop {
        timer.tick().await;
        rooms.sweep();
    }
}
