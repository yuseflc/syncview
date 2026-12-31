//! Ejecutable del servidor de sincronización.
//!
//! Se configura con variables de entorno:
//!
//! - `SYNCVIEW_ADDRESS`: dirección y puerto. Por defecto `127.0.0.1:8080`.
//! - `SYNCVIEW_DOWNLOAD_URL`: página de descarga de la app, para las invitaciones.
//! - `SYNCVIEW_IP_HEADER`: cabecera en la que el proxy de delante escribe la IP del cliente. En
//!   Render no hace falta. Sin proxy no hay que ponerla: cualquiera podría inventarse su IP.
//! - `RUST_LOG`: nivel de registro. Por defecto `info`.

use anyhow::{Context, ensure};
use axum::http::HeaderName;
use server::Config;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
use url::Url;

const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

/// Todo lo que llega a un servicio de Render pasa por Cloudflare, que escribe aquí la IP del
/// cliente y rechaza las peticiones que ya traen la cabecera puesta. `X-Forwarded-For` no sirve:
/// conserva lo que haya escrito el cliente.
const RENDER_IP_HEADER: HeaderName = HeaderName::from_static("cf-connecting-ip");

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // Con el máximo detalle, axum escribe la IP de cada conexión.
    let filter = filter.add_directive("axum::serve=off".parse()?);
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let address = std::env::var("SYNCVIEW_ADDRESS").unwrap_or_else(|_| DEFAULT_ADDRESS.to_owned());
    let config = Config {
        download: download_url()?,
        ip_header: ip_header()?,
    };
    let listener = TcpListener::bind(&address)
        .await
        .with_context(|| format!("could not listen on {address}"))?;
    tracing::info!(%address, "listening");
    tokio::select! {
        result = server::serve(listener, config) => result?,
        result = tokio::signal::ctrl_c() => result?,
    }
    Ok(())
}

fn ip_header() -> anyhow::Result<Option<HeaderName>> {
    match std::env::var("SYNCVIEW_IP_HEADER") {
        Ok(name) => {
            let name = name
                .parse()
                .context("SYNCVIEW_IP_HEADER is not a valid header name")?;
            Ok(Some(name))
        }
        // Render define esta variable en todos sus servicios.
        Err(_) if std::env::var_os("RENDER").is_some() => Ok(Some(RENDER_IP_HEADER)),
        Err(_) => Ok(None),
    }
}

fn download_url() -> anyhow::Result<Option<Url>> {
    let Ok(text) = std::env::var("SYNCVIEW_DOWNLOAD_URL") else {
        return Ok(None);
    };
    let url = Url::parse(&text).context("SYNCVIEW_DOWNLOAD_URL is not a valid address")?;
    ensure!(
        url.scheme() == "https",
        "SYNCVIEW_DOWNLOAD_URL must use https"
    );
    Ok(Some(url))
}
