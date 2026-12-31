//! La sala abierta y el envío de sus cambios a la interfaz.

use client::{Session, Settings, View};
use protocol::RoomCode;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

/// Sala en la que está el usuario, si hay alguna.
#[derive(Default)]
pub struct CurrentRoom(Mutex<Option<Open>>);

struct Open {
    session: Session,
    forward: JoinHandle<()>,
}

impl CurrentRoom {
    /// Entra en una sala, o crea una, tras salir de la anterior.
    pub async fn enter(&self, app: AppHandle, settings: Settings, code: Option<RoomCode>) {
        let mut current = self.0.lock().await;
        close(current.take()).await;

        let (session, mut chat) = Session::start(settings, code);
        let mut view = session.view();
        view.mark_changed();
        let forward = tauri::async_runtime::spawn(async move {
            loop {
                tokio::select! {
                    changed = view.changed() => {
                        if changed.is_err() {
                            return;
                        }
                        let _ = app.emit("view", &*view.borrow_and_update());
                    }
                    Some(line) = chat.recv() => {
                        let _ = app.emit("chat", line);
                    }
                }
            }
        });
        *current = Some(Open { session, forward });
    }

    /// Sale de la sala y espera a que se cierre mpv.
    pub async fn leave(&self) {
        close(self.0.lock().await.take()).await;
    }

    /// Estado actual, para dibujar la interfaz al cargar.
    pub async fn view(&self) -> Option<View> {
        let current = self.0.lock().await;
        let view = current.as_ref()?.session.view();
        Some(view.borrow().clone())
    }

    /// Hace algo con la sesión. Devuelve `None` si no hay sala.
    pub async fn with<T>(&self, action: impl AsyncFnOnce(&Session) -> T) -> Option<T> {
        // El cerrojo se mantiene a propósito: así las órdenes llegan en el orden en que se dan.
        let current = self.0.lock().await;
        Some(action(&current.as_ref()?.session).await)
    }
}

async fn close(open: Option<Open>) {
    if let Some(Open { session, forward }) = open {
        session.leave().await;
        // Termina con la sesión. Se espera para que no llegue nada de la sala anterior.
        let _ = forward.await;
    }
}
