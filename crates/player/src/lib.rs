//! Arranque y control de mpv en Windows.

mod ipc;
mod job;
mod scene;

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::io::BorrowedHandle;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use protocol::MediaUrl;
use serde_json::{Value, json};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;
use tokio::time::timeout;

pub use ipc::{Ipc, PlayerEvent, Position};
use job::KillOnCloseJob;
pub use scene::{Face, Language, Mood, Scene, Screen, Theme};

const QUIT_TIMEOUT: Duration = Duration::from_secs(2);

/// mpv llama a cada guion como a su archivo, sin la extensión.
const INTERFACE: &str = "syncview";

/// Se prefiere 1080p y evitar AV1, que muchos equipos decodifican sin ayuda de la tarjeta
/// gráfica: si uno no llega, toda la sala espera.
const YTDL_FORMAT: &str = "bestvideo[height<=?1080][vcodec!^=?av01]+bestaudio\
    /bestvideo[height<=?1080]+bestaudio/best[height<=?1080]/best";

/// Lo que se distribuye con la app, con su ruta absoluta.
#[derive(Debug, Clone)]
pub struct Tools {
    /// `mpv.exe`.
    pub mpv: PathBuf,
    /// Carpeta con `syncview.lua` y sus letras, en `fonts`.
    pub interface: PathBuf,
    /// `yt-dlp.exe`.
    pub yt_dlp: PathBuf,
    /// `qjs.exe`, que yt-dlp necesita para YouTube.
    pub js_runtime: PathBuf,
}

/// Fallos al arrancar o controlar mpv.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PlayerError {
    /// No se ha podido lanzar el programa.
    #[error("could not start {path}")]
    Spawn {
        /// Programa que se intentaba lanzar.
        path: PathBuf,
        /// Motivo.
        source: io::Error,
    },
    /// No se ha podido garantizar que mpv se cierre con la app.
    #[error("could not tie mpv to this process")]
    Job(#[source] io::Error),
    /// No se ha podido generar el nombre aleatorio del pipe.
    #[error("could not generate a pipe name")]
    Random(#[from] getrandom::Error),
    /// mpv no ha abierto su pipe a tiempo.
    #[error("mpv did not open its control pipe in time")]
    ConnectTimeout,
    /// mpv sigue abierto pero no contesta.
    #[error("mpv is not responding")]
    Unresponsive,
    /// mpv se ha cerrado.
    #[error("mpv has been closed")]
    Closed,
    /// Ha fallado la comunicación con mpv.
    #[error("lost the connection to mpv")]
    Io(#[from] io::Error),
    /// mpv ha rechazado una orden.
    #[error("mpv rejected {command}: {error}")]
    Rejected {
        /// Orden enviada.
        command: Value,
        /// Respuesta de mpv.
        error: String,
    },
}

/// Un mpv lanzado por la app. Se cierra al soltarlo.
#[derive(Debug)]
pub struct Mpv {
    ipc: Ipc,
    pipe: String,
    child: Child,
    _job: KillOnCloseJob,
}

impl Mpv {
    /// Lanza mpv en pausa y sin vídeo, aislado de la configuración del usuario. También
    /// yt-dlp, que lo ejecuta mpv, ignora la suya.
    ///
    /// `extra_args` son opciones adicionales de mpv. Nunca deben contener datos de la red.
    /// El canal de avisos se cierra cuando mpv termina.
    ///
    /// # Errors
    ///
    /// Falla si mpv no arranca, no se puede atar a este proceso o no abre su pipe.
    pub async fn launch(
        tools: &Tools,
        extra_args: &[OsString],
    ) -> Result<(Self, mpsc::Receiver<PlayerEvent>), PlayerError> {
        let pipe = format!(
            r"\\.\pipe\syncview-{}-{:016x}{:016x}",
            std::process::id(),
            getrandom::u64()?,
            getrandom::u64()?
        );
        let job = KillOnCloseJob::new().map_err(PlayerError::Job)?;
        let child = Command::new(&tools.mpv)
            .args([
                "--no-config",
                "--load-scripts=no",
                "--no-terminal",
                "--idle=yes",
                "--force-window=yes",
                "--pause=yes",
                // Si un enlace resulta ser una lista, solo se ve el primer vídeo.
                "--keep-open=always",
                "--drag-and-drop=no",
                // mpv ya impide que una lista de Internet abra archivos de este equipo, pero
                // ffmpeg no lo hace si un HLS contiene una ruta de Windows. Con una ruta de
                // red, además, Windows enviaría las credenciales del usuario.
                "--demuxer-lavf-o-append=protocol_whitelist=http,https,tcp,tls,crypto,data,httpproxy",
                "--hwdec=auto",
                // Con menos margen, una conexión justa para a la sala cada segundo.
                "--cache-pause-wait=3",
                "--title=${?media-title:${media-title} - }SyncView",
                "--ytdl=yes",
                "--ytdl-raw-options-append=ignore-config=",
                "--ytdl-raw-options-append=no-plugin-dirs=",
                // Si no, el final del vídeo se confunde con una pausa del usuario.
                "--keep-open-pause=no",
                // Los controles y los avisos los dibuja la interfaz propia.
                "--osc=no",
                "--osd-bar=no",
                "--osd-level=0",
                "--title-bar=no",
                "--window-corners=round",
                // Sin barra de título, un vídeo grande taparía la app y parecería estar a pantalla
                // completa.
                "--autofit-larger=75%",
            ])
            .arg(option(
                "--script=",
                tools.interface.join(INTERFACE).with_extension("lua").as_os_str(),
            ))
            .arg(option(
                "--glsl-shaders-append=",
                tools.interface.join("glass.glsl").as_os_str(),
            ))
            .arg(option(
                "--osd-fonts-dir=",
                tools.interface.join("fonts").as_os_str(),
            ))
            .arg(format!("--input-ipc-server={pipe}"))
            .arg(format!("--ytdl-format={YTDL_FORMAT}"))
            .arg(option(
                "--script-opts-append=ytdl_hook-ytdl_path=",
                tools.yt_dlp.as_os_str(),
            ))
            .arg(option(
                "--ytdl-raw-options-append=js-runtimes=quickjs:",
                tools.js_runtime.as_os_str(),
            ))
            .args(extra_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|source| PlayerError::Spawn {
                path: tools.mpv.clone(),
                source,
            })?;
        // El vídeo se carga después, por el pipe, así que mpv todavía no ha podido lanzar
        // ningún proceso que quede fuera del grupo.
        let handle = child.raw_handle().ok_or(PlayerError::Closed)?;
        // SAFETY: `child` sigue vivo y mantiene abierto el identificador durante el préstamo.
        job.assign(unsafe { BorrowedHandle::borrow_raw(handle) })
            .map_err(PlayerError::Job)?;

        let (ipc, events) = Ipc::connect(&pipe).await?;
        let mpv = Self {
            ipc,
            pipe,
            child,
            _job: job,
        };
        Ok((mpv, events))
    }

    /// Nombre del pipe de control de este mpv.
    #[must_use]
    pub fn pipe(&self) -> &str {
        &self.pipe
    }

    /// Carga un archivo local elegido por el usuario de este equipo.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn load_file(&mut self, path: &Path) -> Result<(), PlayerError> {
        self.run(json!(["loadfile", path.to_string_lossy()])).await
    }

    /// Carga un enlace, directo o de una web compatible con yt-dlp.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn load_url(&mut self, url: &MediaUrl) -> Result<(), PlayerError> {
        self.run(json!(["loadfile", url.as_str()])).await
    }

    /// Carga un vídeo que sirve la propia app en este equipo.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn load_local_stream(&mut self, url: &str) -> Result<(), PlayerError> {
        self.run(json!(["loadfile", url])).await
    }

    /// Pausa o reanuda.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn set_pause(&mut self, paused: bool) -> Result<(), PlayerError> {
        self.run(json!(["set_property", "pause", paused])).await
    }

    /// Cambia la velocidad.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn set_speed(&mut self, speed: f64) -> Result<(), PlayerError> {
        self.run(json!(["set_property", "speed", speed])).await
    }

    /// Salta a una posición exacta, en segundos.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn seek(&mut self, position: f64) -> Result<(), PlayerError> {
        self.run(json!(["seek", position, "absolute+exact"])).await
    }

    /// Lee la posición actual, o `None` si no hay ningún vídeo cargado.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn position(&mut self) -> Result<Option<Position>, PlayerError> {
        self.ipc.position().await
    }

    /// Cierra mpv con normalidad y, si no obedece a tiempo, lo mata.
    ///
    /// # Errors
    ///
    /// [`PlayerError::Io`] si no se puede esperar al proceso o matarlo.
    pub async fn quit(mut self) -> Result<(), PlayerError> {
        // Si falla es porque ya se está cerrando; la espera de abajo lo comprueba.
        let _ = self.ipc.command(json!(["quit"])).await;
        if let Ok(status) = timeout(QUIT_TIMEOUT, self.child.wait()).await {
            status?;
        } else {
            self.child.kill().await?;
        }
        Ok(())
    }

    /// Cambia lo que se dibuja alrededor del vídeo.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn set_scene(&mut self, scene: &Scene) -> Result<(), PlayerError> {
        self.run(json!(["set_property", "user-data/syncview", scene]))
            .await
    }

    /// Muestra un aviso breve sobre el vídeo.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn show_notice(&mut self, text: &str) -> Result<(), PlayerError> {
        self.run(json!(["script-message-to", INTERFACE, "notice", text]))
            .await
    }

    /// Muestra un mensaje del chat sobre el vídeo.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn show_chat(&mut self, name: &str, text: &str) -> Result<(), PlayerError> {
        self.run(json!(["script-message-to", INTERFACE, "chat", name, text]))
            .await
    }

    /// Quita el vídeo y deja la ventana abierta.
    ///
    /// # Errors
    ///
    /// Los mismos que [`Ipc::command`].
    pub async fn stop(&mut self) -> Result<(), PlayerError> {
        self.run(json!(["stop"])).await
    }

    async fn run(&mut self, command: Value) -> Result<(), PlayerError> {
        self.ipc.command(command).await.map(drop)
    }
}

fn option(name: &str, value: &OsStr) -> OsString {
    let mut option = OsString::from(name);
    option.push(value);
    option
}
