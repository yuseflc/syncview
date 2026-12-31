//! Conversación con un cliente.

use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use axum::extract::ws::{Message, WebSocket};
use protocol::{ClientMessage, NetworkLimit, Refusal, ServerMessage};
use sync_core::{Room, RoomError};
use tokio::sync::broadcast::error::RecvError;
use tokio::time::timeout;

use crate::limits::RateLimit;
use crate::networks::Permit;
use crate::rooms::{EnterError, Entry, Rooms};

const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Los clientes envían un ping cada dos segundos: si no llega nada en este tiempo, la
/// conexión está muerta aunque TCP no lo sepa.
const IDLE_TIMEOUT: Duration = Duration::from_secs(12);

/// Tiempo máximo para entregar un mensaje a un cliente que no lee.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// Tiempo que se da a un cliente rechazado para que lea el motivo y cuelgue.
const REFUSED_TIMEOUT: Duration = Duration::from_secs(2);

/// Mensajes por segundo y ráfaga admitidos. Un uso intenso ronda los cinco por segundo.
const MESSAGES: (f64, f64) = (20.0, 60.0);
const CHAT: (f64, f64) = (1.0, 6.0);

/// Atiende a un cliente hasta que se va, falla o incumple el protocolo.
pub(crate) async fn attend(
    socket: &mut WebSocket,
    rooms: &Rooms,
    permit: &Permit,
) -> anyhow::Result<()> {
    let hello = match timeout(HELLO_TIMEOUT, receive(socket))
        .await
        .context("no hello in time")??
    {
        None => return Ok(()),
        Some(ClientMessage::Hello(hello)) => hello,
        Some(_) => bail!("the first message was not hello"),
    };
    let entry = match rooms.enter(hello, permit) {
        Ok(entry) => entry,
        Err(EnterError::Refused(reason)) => {
            return refuse(socket, reason, None).await;
        }
        Err(EnterError::Limited(limit)) => {
            tracing::info!(?limit, "a network reached its limit");
            return refuse(socket, Refusal::Busy, Some(limit)).await;
        }
        Err(error) => return Err(error.into()),
    };

    let result = converse(socket, rooms, &entry).await;
    // Si se ha ido a propósito ya no tiene sitio, y esto no hace nada.
    let now = rooms.now();
    entry
        .room
        .state
        .send_if_modified(|room| room.disconnect(entry.connection, now));
    result
}

/// Explica al cliente por qué no puede entrar y espera a que cuelgue.
///
/// Si se cortara con algo suyo sin leer, el sistema podría descartar el mensaje, y la app diría
/// que no se puede conectar.
async fn refuse(
    socket: &mut WebSocket,
    reason: Refusal,
    limit: Option<NetworkLimit>,
) -> anyhow::Result<()> {
    send(socket, &ServerMessage::Refused { reason, limit }).await?;
    let hung_up = async { while let Some(Ok(_)) = socket.recv().await {} };
    let _ = timeout(REFUSED_TIMEOUT, hung_up).await;
    Ok(())
}

async fn converse(socket: &mut WebSocket, rooms: &Rooms, entry: &Entry) -> anyhow::Result<()> {
    let me = entry.connection.id;
    let state = &entry.room.state;
    let mut chat = entry.room.chat.subscribe();
    let mut changes = state.subscribe();
    let room = changes.borrow_and_update().snapshot();
    let welcome = ServerMessage::Welcome {
        code: entry.code.clone(),
        you: me,
        token: entry.token,
        room,
    };
    send(socket, &welcome).await?;

    // Los errores de la sala no se comunican: la interfaz ya impide lo que no se permite,
    // así que solo los provoca un cliente manipulado o un permiso recién retirado.
    let modify = |change: &mut dyn FnMut(&mut Room) -> Result<(), RoomError>| {
        state.send_if_modified(|room| match change(room) {
            Ok(()) => true,
            Err(error) => {
                tracing::debug!(%error, "request ignored");
                false
            }
        });
    };

    let mut message_limit = RateLimit::new(MESSAGES.0, MESSAGES.1, Instant::now());
    let mut chat_limit = RateLimit::new(CHAT.0, CHAT.1, Instant::now());
    let mut ack = 0;
    loop {
        let message = tokio::select! {
            message = timeout(IDLE_TIMEOUT, receive(socket)) => {
                match message.context("the client went silent")?? {
                    Some(message) => message,
                    None => return Ok(()),
                }
            }
            changed = changes.changed() => {
                changed?;
                let room = {
                    let room = changes.borrow_and_update();
                    if !room.is_current(entry.connection) {
                        bail!("replaced by a newer connection");
                    }
                    room.snapshot()
                };
                send(socket, &ServerMessage::Room { room, ack }).await?;
                continue;
            }
            message = chat.recv() => {
                match message {
                    Ok(message) => send(socket, &message).await?,
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return Ok(()),
                }
                continue;
            }
        };
        if !message_limit.allow(Instant::now()) {
            bail!("too many messages");
        }

        let now = rooms.now();
        match message {
            ClientMessage::Hello(_) => bail!("repeated hello"),
            ClientMessage::Ping { client_time } => {
                let pong = ServerMessage::Pong {
                    client_time,
                    server_time: now,
                };
                send(socket, &pong).await?;
            }
            ClientMessage::Action(action) => {
                ack = action.id;
                let mut outcome = Ok(false);
                state.send_if_modified(|room| {
                    outcome = room.act(me, &action, now);
                    outcome == Ok(true)
                });
                match outcome {
                    // El aviso de cambio ya lleva la confirmación.
                    Ok(true) => {}
                    Ok(false) | Err(RoomError::Denied) => {
                        let room = state.borrow().snapshot();
                        send(socket, &ServerMessage::Room { room, ack }).await?;
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            ClientMessage::SetMedia { media } => {
                modify(&mut |room| room.set_media(me, media.clone(), now));
            }
            ClientMessage::SetHash { media, hash } => {
                modify(&mut |room| room.set_hash(me, media, hash));
            }
            ClientMessage::SetSource { media, source } => {
                modify(&mut |room| room.set_source(me, media, source.clone()));
            }
            ClientMessage::SetControl { control } => {
                modify(&mut |room| room.set_control(me, control));
            }
            ClientMessage::SetWait { wait } => modify(&mut |room| room.set_wait(me, wait, now)),
            ClientMessage::SetReady { ready } => {
                state.send_modify(|room| room.set_ready(me, ready))
            }
            ClientMessage::Status(status) => {
                state.send_modify(|room| room.set_status(me, &status, now));
            }
            ClientMessage::Chat { text } => {
                let name = state.borrow().name(me);
                if let Some(name) = name
                    && chat_limit.allow(Instant::now())
                {
                    // Solo falla si no hay nadie suscrito, y esta conexión lo está.
                    let _ = entry.room.chat.send(ServerMessage::Chat {
                        from: me,
                        name,
                        text,
                    });
                }
            }
            ClientMessage::Leave => {
                state.send_modify(|room| room.leave(me, now));
                return Ok(());
            }
        }
    }
}

/// Siguiente mensaje, o `None` si el cliente ha cerrado.
async fn receive(socket: &mut WebSocket) -> anyhow::Result<Option<ClientMessage>> {
    loop {
        match socket.recv().await {
            None | Some(Ok(Message::Close(_))) => return Ok(None),
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text)
                    .map(Some)
                    .context("invalid message");
            }
            Some(Ok(Message::Binary(_))) => bail!("unexpected binary message"),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            Some(Err(error)) => return Err(error).context("connection lost"),
        }
    }
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> anyhow::Result<()> {
    let text = serde_json::to_string(message)?;
    timeout(SEND_TIMEOUT, socket.send(Message::Text(text.into())))
        .await
        .context("the client is not reading")?
        .context("connection lost")
}
