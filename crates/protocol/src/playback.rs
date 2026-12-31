//! Estado de reproducción y acciones sobre él.

use serde::{Deserialize, Serialize};

/// Instante en el reloj del servidor, en segundos desde que arrancó.
///
/// Es un tipo propio para que no se pueda confundir con el reloj local.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ServerTime(pub f64);

/// Estado de reproducción de la sala. Siempre es una foto completa, no un cambio.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RoomState {
    /// Crece en uno con cada cambio.
    pub seq: u64,
    /// `true` si los reproductores deben avanzar. Es `false` también mientras se espera a
    /// alguien que está cargando.
    pub playing: bool,
    /// Posición del vídeo en segundos en el instante `at`.
    pub position: f64,
    /// Instante al que corresponde `position`.
    pub at: ServerTime,
}

impl RoomState {
    /// Posición que debería mostrar todo el mundo en el instante `now`.
    #[must_use]
    pub fn position_at(&self, now: ServerTime) -> f64 {
        if self.playing {
            (self.position + now.0 - self.at.0).max(0.0)
        } else {
            self.position
        }
    }
}

/// Pausa, reanudación o salto hecho por un usuario.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Action {
    /// Contador propio de cada cliente. El servidor lo devuelve en `ack`.
    pub id: u64,
    /// Vídeo al que se refiere. Si la sala ya ha pasado a otro, la acción se ignora.
    pub media: u64,
    /// Estado de reproducción tras la acción.
    pub playing: bool,
    /// Posición del reproductor del usuario en el instante `at`.
    pub position: f64,
    /// Instante de la acción según la estimación del cliente.
    pub at: ServerTime,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_advances_only_while_playing() {
        let mut state = RoomState {
            seq: 1,
            playing: true,
            position: 10.0,
            at: ServerTime(100.0),
        };
        assert_eq!(state.position_at(ServerTime(102.5)), 12.5);
        state.playing = false;
        assert_eq!(state.position_at(ServerTime(102.5)), 10.0);
    }
}
