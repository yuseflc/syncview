//! Copia de yt-dlp de cada usuario. Las webs cambian a menudo, y esperar a una versión nueva
//! de la app dejaría los enlaces sin funcionar.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::fs;
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::timeout;

const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const UPDATE_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const VERSION_TIMEOUT: Duration = Duration::from_secs(60);
/// Evita que Windows abra una consola.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// yt-dlp del usuario, o el del instalador mientras no haya otro.
pub struct Downloader {
    bundled: PathBuf,
    folder: PathBuf,
    updating: Mutex<()>,
}

impl Downloader {
    /// `bundled` es el que viene con la app y `folder`, donde se guarda el del usuario.
    pub fn new(bundled: PathBuf, folder: PathBuf) -> Self {
        Self {
            bundled,
            folder,
            updating: Mutex::new(()),
        }
    }

    /// Programa que hay que usar ahora.
    pub fn program(&self) -> PathBuf {
        let own = self.own();
        if own.is_file() {
            own
        } else {
            self.bundled.clone()
        }
    }

    fn own(&self) -> PathBuf {
        self.folder.join("yt-dlp.exe")
    }

    fn stamp(&self) -> PathBuf {
        self.folder.join("last-check")
    }

    /// Actualiza si hace más de un día de la última vez.
    pub async fn update_if_due(&self) {
        let checked = fs::metadata(self.stamp()).await.and_then(|m| m.modified());
        let recent = checked.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < CHECK_EVERY));
        if !recent && let Err(error) = self.update().await {
            tracing::warn!(%error, "could not update yt-dlp");
        }
    }

    /// Busca una versión nueva y la instala.
    ///
    /// Se trabaja sobre una copia: la que está en uso solo se cambia si la nueva funciona.
    ///
    /// # Errors
    ///
    /// Falla si no hay conexión, si yt-dlp no puede verificar lo descargado o si no se puede
    /// escribir en la carpeta. La versión anterior sigue disponible.
    pub async fn update(&self) -> io::Result<()> {
        let _alone = self.updating.lock().await;
        fs::create_dir_all(&self.folder).await?;
        let current = self.program();
        let result = self.update_from(&current).await;
        // La copia del usuario puede estar dañada. La del instalador siempre está.
        if result.is_err() && current != self.bundled {
            return self.update_from(&self.bundled).await;
        }
        result
    }

    async fn update_from(&self, program: &Path) -> io::Result<()> {
        let new = self.folder.join("yt-dlp-new.exe");
        fs::copy(program, &new).await?;
        let result = async {
            // El propio yt-dlp comprueba el SHA-256 de lo que descarga.
            run(&new, "--update", UPDATE_TIMEOUT).await?;
            let version = run(&new, "--version", VERSION_TIMEOUT).await?;
            fs::rename(&new, self.own()).await?;
            tracing::info!(version = version.trim(), "yt-dlp is up to date");
            fs::write(self.stamp(), "").await
        };
        let result = result.await;
        if result.is_err() {
            let _ = fs::remove_file(&new).await;
        }
        result
    }
}

async fn run(program: &Path, option: &str, limit: Duration) -> io::Result<String> {
    let output = Command::new(program)
        .args(["--ignore-config", "--no-plugin-dirs", option])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .output();
    let output = timeout(limit, output).await??;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let error = String::from_utf8_lossy(&output.stderr);
    let error = error.lines().last().unwrap_or("yt-dlp failed");
    Err(io::Error::other(error.to_owned()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "un fallo aquí es un fallo de la prueba")]

    use super::*;

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("syncview-{name}-{}", std::process::id()))
    }

    #[tokio::test]
    async fn a_failed_update_keeps_the_previous_version() {
        let folder = folder("downloader");
        // Un programa que existe pero no entiende las opciones de yt-dlp.
        let bundled = PathBuf::from(r"C:\Windows\System32\where.exe");
        let downloader = Downloader::new(bundled.clone(), folder.clone());
        assert!(downloader.update().await.is_err());
        assert_eq!(downloader.program(), bundled);
        assert!(!folder.join("yt-dlp-new.exe").exists());
        assert!(!folder.join("last-check").exists());
        fs::remove_dir_all(folder).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "descarga de Internet y necesita tools/yt-dlp"]
    async fn the_user_gets_an_updated_copy() {
        let folder = folder("update");
        let bundled = std::path::absolute("../../tools/yt-dlp/yt-dlp.exe").unwrap();
        let downloader = Downloader::new(bundled, folder.clone());
        downloader.update().await.unwrap();
        assert_eq!(downloader.program(), folder.join("yt-dlp.exe"));
        assert!(folder.join("last-check").exists());

        // Una copia dañada se sustituye a partir de la del instalador.
        fs::write(folder.join("yt-dlp.exe"), "roto").await.unwrap();
        downloader.update().await.unwrap();
        assert!(downloader.program().metadata().unwrap().len() > 1_000_000);
        fs::remove_dir_all(folder).await.unwrap();
    }
}
