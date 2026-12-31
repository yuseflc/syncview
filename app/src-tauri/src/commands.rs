//! Lo que la interfaz puede pedir.

use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use client::{InvalidAddress, Invitation, ServerAddress, Session, Settings, View};
use player::{Language, Tools};
use protocol::{ChatText, Control, InvalidMedia, MediaUrl, Name, RoomCode};
use serde::{Deserialize, Serialize};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tokio::sync::oneshot;

use crate::downloader::Downloader;
use crate::preferences::Preferences;
use crate::room::CurrentRoom;
use crate::theme::{self, ThemeChoice};

const VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "m4v", "webm", "avi", "mov", "ts", "m2ts", "mpg", "mpeg", "wmv", "flv", "ogv",
];

/// Por qué no se ha podido hacer algo. La interfaz elige el texto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Problem {
    /// El nombre está vacío o es demasiado largo.
    Name,
    /// La dirección del servidor no vale.
    Server,
    /// Un servidor de Internet tiene que usar https.
    InsecureServer,
    /// No es un código ni un enlace de sala.
    Invitation,
    /// No es un enlace a un vídeo.
    Url,
    /// El enlace lleva a la red local.
    PrivateUrl,
    /// No se puede leer el archivo.
    File(String),
    /// Ya no se está en ninguna sala.
    NoRoom,
    /// No se ha podido actualizar la app o yt-dlp.
    Update(String),
    /// Falta algo de la instalación, o no se puede escribir en la carpeta del usuario.
    Installation(String),
}

impl From<InvalidAddress> for Problem {
    fn from(error: InvalidAddress) -> Self {
        match error {
            InvalidAddress::Insecure => Self::InsecureServer,
            _ => Self::Server,
        }
    }
}

impl From<InvalidMedia> for Problem {
    fn from(error: InvalidMedia) -> Self {
        match error {
            InvalidMedia::PrivateHost => Self::PrivateUrl,
            _ => Self::Url,
        }
    }
}

impl From<tauri::Error> for Problem {
    fn from(error: tauri::Error) -> Self {
        tracing::error!(%error, "the installation is not usable");
        Self::Installation(error.to_string())
    }
}

/// Invitación con la que se ha abierto la app, hasta que la interfaz la recoge.
#[derive(Default)]
pub struct PendingInvitation(Mutex<Option<String>>);

impl PendingInvitation {
    /// Guarda una invitación, en lugar de la que hubiera.
    pub fn put(&self, link: &str) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(link.to_owned());
    }

    fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Lo que necesita la interfaz para el primer dibujo.
#[derive(Serialize)]
pub struct StartState {
    name: Option<Name>,
    server: String,
    theme: ThemeChoice,
    language: Language,
    view: Option<View>,
    invitation: Option<String>,
}

/// Devuelve el estado inicial.
#[tauri::command]
pub async fn start_state(
    app: AppHandle,
    room: State<'_, CurrentRoom>,
    pending: State<'_, PendingInvitation>,
) -> Result<StartState, Problem> {
    let preferences = Preferences::load(&app.path().app_config_dir()?);
    Ok(StartState {
        server: preferences.server()?.to_string(),
        name: preferences.name,
        theme: preferences.theme,
        language: preferences.language,
        view: room.view().await,
        invitation: pending.take(),
    })
}

/// Cambia el servidor y devuelve su dirección completa.
#[tauri::command]
pub async fn set_server(app: AppHandle, server: String) -> Result<String, Problem> {
    let server: ServerAddress = server.parse()?;
    update_preferences(&app, |preferences| preferences.set_server(&server))?;
    Ok(server.to_string())
}

/// Cambia entre el modo claro y el oscuro. Devuelve lo que se recuerda, que puede ser seguir a
/// Windows.
#[tauri::command]
pub async fn set_theme(window: WebviewWindow, theme: ThemeChoice) -> Result<ThemeChoice, Problem> {
    let theme = theme::choose(&window, theme);
    update_preferences(window.app_handle(), |preferences| preferences.theme = theme)?;
    Ok(theme)
}

/// Cambia el idioma de la app y del reproductor.
#[tauri::command]
pub async fn set_language(
    app: AppHandle,
    room: State<'_, CurrentRoom>,
    language: Language,
) -> Result<(), Problem> {
    update_preferences(&app, |preferences| preferences.language = language)?;
    room.with(async |session| session.set_language(language).await)
        .await;
    Ok(())
}

/// Invitación ya revisada.
#[derive(Serialize)]
pub struct ReadInvitation {
    code: RoomCode,
    /// Presente si la sala está en un servidor distinto del configurado. La interfaz debe
    /// pedir permiso antes de usarlo.
    other_server: Option<String>,
}

/// Interpreta un código o un enlace de sala.
#[tauri::command]
pub async fn read_invitation(app: AppHandle, text: String) -> Result<ReadInvitation, Problem> {
    let invitation: Invitation = text.parse().map_err(|error| match error {
        InvalidAddress::Insecure => Problem::InsecureServer,
        _ => Problem::Invitation,
    })?;
    let usual = Preferences::load(&app.path().app_config_dir()?).server()?;
    Ok(ReadInvitation {
        code: invitation.code,
        other_server: invitation
            .server
            .filter(|server| *server != usual)
            .map(|server| server.to_string()),
    })
}

/// Entra en una sala, o crea una si no hay código.
///
/// `server` solo se usa en esta sala; el configurado no cambia.
#[tauri::command]
pub async fn enter(
    window: WebviewWindow,
    room: State<'_, CurrentRoom>,
    name: String,
    code: Option<RoomCode>,
    server: Option<String>,
) -> Result<(), Problem> {
    let app = window.app_handle();
    let name: Name = name.parse().map_err(|_| Problem::Name)?;
    let preferences = update_preferences(app, |preferences| {
        preferences.name = Some(name.clone());
    })?;
    let settings = Settings {
        server: match server {
            Some(server) => server.parse()?,
            None => preferences.server()?,
        },
        name,
        tools: tools(app)?,
        theme: theme::for_player(window.theme()?),
        language: preferences.language,
        mpv_args: Vec::new(),
        allow_local_links: false,
    };
    room.enter(app.clone(), settings, code).await;
    Ok(())
}

/// Sale de la sala.
#[tauri::command]
pub async fn leave(room: State<'_, CurrentRoom>) -> Result<(), Problem> {
    room.leave().await;
    Ok(())
}

/// Pone un enlace en la sala.
#[tauri::command]
pub async fn open_url(room: State<'_, CurrentRoom>, url: String) -> Result<(), Problem> {
    let url: MediaUrl = url.parse()?;
    let sent = room.with(async |session| session.open_url(url).await).await;
    sent.ok_or(Problem::NoRoom)
}

/// Pide un archivo al usuario y lo pone en la sala.
#[tauri::command]
pub async fn share_file(
    window: WebviewWindow,
    room: State<'_, CurrentRoom>,
) -> Result<(), Problem> {
    with_file(&window, &room, async |session, path| {
        session.share_file(path).await
    })
    .await
}

/// Pide al usuario su copia del archivo de la sala.
#[tauri::command]
pub async fn use_file(window: WebviewWindow, room: State<'_, CurrentRoom>) -> Result<(), Problem> {
    with_file(&window, &room, async |session, path| {
        session.use_file(path).await
    })
    .await
}

/// Órdenes sobre la sala que no pueden fallar en este equipo.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Enviar el archivo propio a quien no lo tenga, o dejar de hacerlo.
    SetSending { sending: bool },
    /// Ver el archivo de la sala desde el equipo de quien lo ha puesto.
    Receive,
    /// Reproducir o pausar.
    SetPlaying { playing: bool },
    /// Saltar a una posición, en segundos.
    SeekTo { position: f64 },
    /// Avanzar o retroceder, en segundos.
    SeekBy { seconds: f64 },
    /// Cambiar quién controla la sala.
    SetControl { control: Control },
    /// Cambiar si la sala espera a quien está cargando.
    SetWait { wait: bool },
    /// Decir a los demás si se está listo.
    SetReady { ready: bool },
    /// Escribir en el chat.
    Chat { text: ChatText },
    /// Abrir el reproductor, o volver a intentar abrir el vídeo.
    OpenPlayer,
}

/// Ejecuta una orden.
#[tauri::command]
pub async fn act(room: State<'_, CurrentRoom>, action: Action) -> Result<(), Problem> {
    let sent = room.with(async |session| match action {
        Action::SetSending { sending } => session.set_sending(sending).await,
        Action::Receive => session.receive().await,
        Action::SetPlaying { playing } => session.set_playing(playing).await,
        Action::SeekTo { position } => session.seek_to(position).await,
        Action::SeekBy { seconds } => session.seek_by(seconds).await,
        Action::SetControl { control } => session.set_control(control).await,
        Action::SetWait { wait } => session.set_wait(wait).await,
        Action::SetReady { ready } => session.set_ready(ready).await,
        Action::Chat { text } => session.chat(text).await,
        Action::OpenPlayer => session.open_player().await,
    });
    sent.await.ok_or(Problem::NoRoom)
}

/// Actualiza yt-dlp sin esperar a la próxima revisión.
#[tauri::command]
pub async fn update_downloader(downloader: State<'_, Downloader>) -> Result<(), Problem> {
    let result = downloader.update().await;
    result.map_err(|error| Problem::Update(error.to_string()))
}

/// Abre la carpeta del registro de errores.
#[tauri::command]
pub async fn open_log(app: AppHandle) -> Result<(), Problem> {
    let folder = app.path().app_log_dir()?;
    Command::new("explorer.exe")
        .arg(folder)
        .spawn()
        .map_err(|error| Problem::File(error.to_string()))?;
    Ok(())
}

/// Pide un archivo y hace algo con él. No hace nada si el usuario cancela.
async fn with_file(
    window: &WebviewWindow,
    room: &CurrentRoom,
    action: impl AsyncFnOnce(&Session, PathBuf) -> io::Result<()>,
) -> Result<(), Problem> {
    let folder = window.app_handle().path().app_config_dir()?;
    let (videos, all) = match Preferences::load(&folder).language {
        Language::English => ("Videos", "All files"),
        Language::Spanish => ("Vídeos", "Todos los archivos"),
    };
    let (sender, chosen) = oneshot::channel();
    window
        .dialog()
        .file()
        .set_parent(window)
        .add_filter(videos, VIDEO_EXTENSIONS)
        .add_filter(all, &["*"])
        .pick_file(|path| {
            let _ = sender.send(path);
        });
    let Some(path) = chosen.await.ok().flatten() else {
        return Ok(());
    };
    let path = FilePath::into_path(path).map_err(|error| Problem::File(error.to_string()))?;
    room.with(async |session| action(session, path).await)
        .await
        .ok_or(Problem::NoRoom)?
        .map_err(|error| Problem::File(error.to_string()))
}

fn update_preferences(
    app: &AppHandle,
    change: impl FnOnce(&mut Preferences),
) -> Result<Preferences, Problem> {
    let folder = app.path().app_config_dir()?;
    let before = Preferences::load(&folder);
    let mut preferences = before.clone();
    change(&mut preferences);
    if preferences != before
        && let Err(error) = preferences.save(&folder)
    {
        // No impide usar la app: solo habrá que volver a escribirlo la próxima vez.
        tracing::warn!(%error, "could not save the preferences");
    }
    Ok(preferences)
}

fn tools(app: &AppHandle) -> tauri::Result<Tools> {
    let resource = |path| app.path().resolve(path, BaseDirectory::Resource);
    Ok(Tools {
        mpv: resource("mpv/mpv.exe")?,
        interface: resource("player")?,
        yt_dlp: app.state::<Downloader>().program(),
        js_runtime: resource("yt-dlp/qjs.exe")?,
    })
}
