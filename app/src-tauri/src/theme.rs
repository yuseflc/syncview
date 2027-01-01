//! Modo claro u oscuro de la ventana y del reproductor.

use serde::{Deserialize, Serialize};
use tauri::window::Color;
use tauri::{AppHandle, Manager, Theme, WebviewWindow};

use crate::room::CurrentRoom;

/// Gris del fondo de la app en cada modo: `--page` en app/src/app.css.
const LIGHT_PAGE: u8 = 0xED;
const DARK_PAGE: u8 = 0x16;

/// Lo que elige el usuario.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Siempre claro.
    Light,
    /// Siempre oscuro.
    Dark,
    /// El que tenga Windows.
    #[default]
    System,
}

/// Cambia al modo elegido y devuelve el que hay que recordar: si es el que tiene Windows, se vuelve
/// a seguir a Windows.
pub fn choose(window: &WebviewWindow, choice: ThemeChoice) -> ThemeChoice {
    // Con un modo impuesto, tanto la ventana como su WebView dicen ese y no el de Windows: solo se
    // sabe al soltarlo. No parpadea, porque si Windows tiene el otro es el que ya se veía.
    let released = window.set_theme(None).and_then(|()| window.theme());
    let choice = match (choice, released) {
        (ThemeChoice::Light, Ok(Theme::Light)) | (ThemeChoice::Dark, Ok(Theme::Dark)) => {
            ThemeChoice::System
        }
        _ => choice,
    };
    apply(window, choice);
    choice
}

/// Aplica lo elegido a la ventana y al reproductor.
pub fn apply(window: &WebviewWindow, choice: ThemeChoice) {
    let theme = match choice {
        ThemeChoice::Light => Some(Theme::Light),
        ThemeChoice::Dark => Some(Theme::Dark),
        ThemeChoice::System => None,
    };
    if let Err(error) = window.set_theme(theme) {
        tracing::warn!(%error, "could not change the theme");
    }
    if let Ok(theme) = window.theme() {
        repaint(window.app_handle(), theme);
    }
}

/// Pone el color que Windows no cambia solo, y avisa al reproductor.
pub fn repaint(app: &AppHandle, theme: Theme) {
    if let Some(window) = app.get_webview_window("main") {
        let level = if theme == Theme::Dark {
            DARK_PAGE
        } else {
            LIGHT_PAGE
        };
        let _ = window.set_background_color(Some(Color(level, level, level, u8::MAX)));
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let room = app.state::<CurrentRoom>();
        room.with(async |session| session.set_theme(for_player(theme)).await)
            .await;
    });
}

/// Los mismos colores, para la ventana del vídeo.
pub fn for_player(theme: Theme) -> player::Theme {
    match theme {
        Theme::Dark => player::Theme::Dark,
        _ => player::Theme::Light,
    }
}
