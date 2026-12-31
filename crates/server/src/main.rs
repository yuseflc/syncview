//! Ejecutable del servidor de sincronización.
//!
//! Se configura con variables de entorno:
//!
//! - `SYNCVIEW_ADDRESS`: dirección y puerto. Por defecto `127.0.0.1:8080`.
//! - `SYNCVIEW_DOWNLOAD_URL`: página de descarga de la app, para las invitaciones.
//! - `RUST_LOG`: nivel de registro. Por defecto `info`.

use anyhow::{Context, ensure};
use server::Config;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
use url::Url;

const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let address = std::env::var("SYNCVIEW_ADDRESS").unwrap_or_else(|_| DEFAULT_ADDRESS.to_owned());
    let config = Config {
        download: download_url()?,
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
