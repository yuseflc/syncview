//! Servidor web de un solo archivo, con peticiones por rangos y bloqueo por persona.

use std::io::SeekFrom;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::header::{
    ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, LOCATION, RANGE, USER_AGENT,
};
use axum::http::{HeaderMap, Response, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use futures_util::stream;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;
use tokio::sync::watch;

const CHUNK: usize = 256 * 1024;

struct Shared {
    path: PathBuf,
    /// A quien tenga este agente de usuario no le llegan datos.
    blocked: watch::Receiver<Option<&'static str>>,
}

/// Sirve `path` hasta que termina el proceso.
pub async fn serve(
    path: PathBuf,
    blocked: watch::Receiver<Option<&'static str>>,
) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let shared = Arc::new(Shared { path, blocked });
    let router = Router::new()
        .route("/video.mkv", get(video))
        .with_state(shared);
    tokio::spawn(async { axum::serve(listener, router).await });
    Ok(address)
}

/// Sirve textos con el nombre de cada uno. `i.mp4` redirige a lo que diga su texto, y
/// `ok.ts` es un vídeo de verdad.
pub async fn serve_texts(texts: Vec<(&str, String)>, good: Vec<u8>) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let mut router = Router::new().route("/ok.ts", get(async move || good));
    for (name, text) in texts {
        let redirects = name == "i.mp4";
        let answer = async move || {
            if redirects {
                (StatusCode::FOUND, [(LOCATION, text)], String::new()).into_response()
            } else {
                text.into_response()
            }
        };
        router = router.route(&format!("/{name}"), get(answer));
    }
    tokio::spawn(async { axum::serve(listener, router).await });
    Ok(address)
}

async fn video(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
) -> Result<Response<Body>, StatusCode> {
    let failed = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let start = text(RANGE)
        .and_then(|range| {
            range
                .strip_prefix("bytes=")?
                .split_once('-')?
                .0
                .parse()
                .ok()
        })
        .unwrap_or(0);
    let agent = text(USER_AGENT).unwrap_or_default().to_owned();

    let mut file = File::open(&shared.path).await.map_err(failed)?;
    let size = file.metadata().await.map_err(failed)?.len();
    file.seek(SeekFrom::Start(start)).await.map_err(failed)?;
    let blocked = shared.blocked.clone();
    let body = stream::unfold((file, blocked), move |(mut file, mut blocked)| {
        let agent = agent.clone();
        async move {
            let free = blocked.wait_for(|blocked| blocked.is_none_or(|name| name != agent));
            free.await.ok()?;
            let mut chunk = vec![0; CHUNK];
            match file.read(&mut chunk).await {
                Ok(0) => None,
                Ok(read) => {
                    chunk.truncate(read);
                    Some((Ok(Bytes::from(chunk)), (file, blocked)))
                }
                Err(error) => Some((Err(error), (file, blocked))),
            }
        }
    });
    Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(ACCEPT_RANGES, "bytes")
        .header(CONTENT_LENGTH, size.saturating_sub(start))
        .header(CONTENT_RANGE, format!("bytes {start}-{}/{size}", size - 1))
        .body(Body::from_stream(body))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
