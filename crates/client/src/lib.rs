//! Sesión de un usuario en una sala: une el servidor, el reproductor y la sincronización.
//!
//! La interfaz da órdenes a una [`Session`] y dibuja el último [`View`]. No sabe nada de mpv
//! ni de la red.

mod address;
mod files;
mod link;
mod notices;
mod scene;
mod session;
mod texts;
mod view;

pub use address::{InvalidAddress, Invitation, ServerAddress};
pub use session::{Session, Settings};
pub use view::{
    ChatLine, EndReason, LinkState, PlaybackClock, PlayerState, PlayerView, RoomView, TransferView,
    View,
};
