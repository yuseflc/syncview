//! Lógica de sincronización sin entrada ni salida: ni red, ni mpv, ni reloj del sistema.
//!
//! - [`Room`] es el estado que manda, y vive en el servidor.
//! - [`Synchronizer`] decide en cada cliente qué órdenes dar al reproductor.
//! - [`ServerClock`] traduce el reloj local al del servidor.
//!
//! La forma de distinguir los cambios del usuario y de ignorar estados viejos parte de
//! ideas de Syncplay (<https://github.com/Syncplay/syncplay>). No contiene código suyo.

mod clock;
mod room;
mod synchronizer;

pub use clock::{LocalTime, ServerClock};
pub use room::{Connection, Room, RoomError};
pub use synchronizer::{Command, Input, Sample, Synchronizer};
