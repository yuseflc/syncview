//! Mensajes que intercambian el cliente y el servidor, en JSON sobre WebSocket.
//!
//! Los tipos con reglas ([`RoomCode`], [`MediaUrl`], [`Name`]…) se validan al leerlos del
//! JSON: un mensaje que se ha podido interpretar ya cumple todos los límites.

mod media;
mod messages;
mod playback;
mod text;

pub use media::{FileInfo, InvalidMedia, Media, MediaUrl, is_private_ip};
pub use messages::{
    ClientMessage, Control, FileCheck, Hello, Member, MemberId, NetworkLimit, PlayerStatus,
    Refusal, ServerMessage, SharedMedia, Snapshot, Status, Token,
};
pub use playback::{Action, RoomState, ServerTime};
pub use text::{ChatText, InvalidText, Name, RoomCode};

/// Versión del protocolo. El servidor rechaza a los clientes con otra distinta.
pub const PROTOCOL_VERSION: u32 = 1;

/// Tamaño máximo de un mensaje del cliente, en bytes.
pub const MAX_CLIENT_MESSAGE_BYTES: usize = 8 * 1024;

/// Tamaño máximo de un mensaje del servidor, en bytes. Incluye a todos los miembros.
pub const MAX_SERVER_MESSAGE_BYTES: usize = 64 * 1024;

/// Personas que caben en una sala.
pub const MAX_MEMBERS: usize = 10;
