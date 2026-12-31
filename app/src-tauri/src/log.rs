//! Registro de errores en un archivo, para poder ayudar a quien tenga un problema.

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::sync::Mutex;

use tracing_subscriber::EnvFilter;

/// Empieza un registro nuevo y conserva el del uso anterior.
///
/// Si no se puede escribir, la app funciona igual sin registro.
pub fn start(folder: &Path) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let subscriber = tracing_subscriber::fmt().with_env_filter(filter);
    match create(folder) {
        Ok(file) => subscriber
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .init(),
        Err(_) => subscriber.with_writer(io::stderr).init(),
    }
    std::panic::set_hook(Box::new(
        |panic| tracing::error!(%panic, "the app has a bug"),
    ));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "started");
}

fn create(folder: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    let path = folder.join("syncview.log");
    if path.exists() {
        fs::rename(&path, folder.join("syncview.old.log"))?;
    }
    File::create(path)
}
