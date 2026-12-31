//! Versiones nuevas de la app.
//!
//! La dirección donde se publican y la clave que las firma están en `tauri.release.conf.json`, que
//! solo usa `app/release.mjs`. En las demás compilaciones no hay dirección y la app no busca nada.

use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};
use tokio::sync::Mutex;

use crate::commands::Problem;
use crate::room::CurrentRoom;

/// Versión nueva que se ha encontrado.
#[derive(Default)]
pub struct FoundUpdate(Mutex<Option<Update>>);

/// Busca una versión nueva y devuelve su número.
#[tauri::command]
pub async fn find_update(
    app: AppHandle,
    found: State<'_, FoundUpdate>,
) -> Result<Option<String>, Problem> {
    match find(&app).await {
        Ok(update) => {
            let version = update.as_ref().map(|update| update.version.clone());
            *found.0.lock().await = update;
            Ok(version)
        }
        Err(Error::EmptyEndpoints) => Ok(None),
        Err(error) => {
            // Sin conexión es lo normal, y no impide usar la app.
            tracing::warn!(%error, "could not look for a new version");
            Ok(None)
        }
    }
}

async fn find(app: &AppHandle) -> Result<Option<Update>, Error> {
    app.updater()?.check().await
}

/// Descarga la versión encontrada, comprueba su firma y la instala. La app se cierra sola.
#[tauri::command]
pub async fn install_update(
    room: State<'_, CurrentRoom>,
    found: State<'_, FoundUpdate>,
) -> Result<(), Problem> {
    // Se conserva para poder reintentarlo si falla.
    let Some(update) = found.0.lock().await.clone() else {
        return Ok(());
    };
    room.leave().await;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| {
            tracing::error!(%error, "could not install the new version");
            Problem::Update(error.to_string())
        })
}
