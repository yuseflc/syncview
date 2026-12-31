//! Ventana de SyncView. Aquí solo se conectan la interfaz y el crate `client`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod downloader;
mod log;
mod preferences;
mod room;
mod theme;
mod updates;

use std::error::Error;

use client::Invitation;
use tauri::path::BaseDirectory;
use tauri::{App, AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

use crate::commands::PendingInvitation;
use crate::downloader::Downloader;
use crate::preferences::Preferences;
use crate::room::CurrentRoom;
use crate::updates::FoundUpdate;

fn main() {
    let app = tauri::Builder::default()
        // Tiene que ser el primero: si la app ya está abierta, le pasa el enlace y termina.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| focus(app)))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::start_state,
            commands::set_server,
            commands::set_theme,
            commands::set_language,
            commands::read_invitation,
            commands::enter,
            commands::leave,
            commands::open_url,
            commands::share_file,
            commands::use_file,
            commands::act,
            commands::update_downloader,
            commands::open_log,
            updates::find_update,
            updates::install_update,
        ])
        .setup(setup)
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(on_event),
        Err(error) => tracing::error!(%error, "could not start"),
    }
}

fn setup(app: &mut App) -> Result<(), Box<dyn Error>> {
    log::start(&app.path().app_log_dir()?);
    app.manage(CurrentRoom::default());
    app.manage(PendingInvitation::default());
    app.manage(FoundUpdate::default());
    app.manage(Downloader::new(
        app.path()
            .resolve("yt-dlp/yt-dlp.exe", BaseDirectory::Resource)?,
        app.path().app_local_data_dir()?.join("yt-dlp"),
    ));
    // La ventana nace oculta para que no se vea cambiar de color.
    if let Some(window) = app.get_webview_window("main") {
        let preferences = Preferences::load(&app.path().app_config_dir()?);
        theme::apply(&window, preferences.theme);
        window.show()?;
    }
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        handle.state::<Downloader>().update_if_due().await;
    });

    if let Some(urls) = app.deep_link().get_current()? {
        urls.iter()
            .for_each(|url| invite(app.handle(), url.as_str()));
    }
    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        for url in event.urls() {
            invite(&handle, url.as_str());
        }
        focus(&handle);
    });
    Ok(())
}

/// Guarda la invitación hasta que la interfaz la recoja.
fn invite(app: &AppHandle, link: &str) {
    // El enlace puede venir de cualquier página web.
    if link.parse::<Invitation>().is_err() {
        tracing::warn!("ignored a malformed invitation");
        return;
    }
    app.state::<PendingInvitation>().put(link);
    let _ = app.emit("invitation", link);
}

fn focus(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = (window.unminimize(), window.set_focus());
    }
}

fn on_event(app: &AppHandle, event: RunEvent) {
    let RunEvent::WindowEvent { event, .. } = event else {
        return;
    };
    match event {
        // Antes de terminar se avisa a la sala y se cierra mpv. Mientras, la ventana no se ve.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                app.state::<CurrentRoom>().leave().await;
                app.exit(0);
            });
        }
        // Solo llega cuando se sigue el modo de Windows.
        WindowEvent::ThemeChanged(theme) => theme::repaint(app, theme),
        _ => {}
    }
}
