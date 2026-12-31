//! Envío de un archivo de un miembro de la sala a los demás, sin pasar por el servidor.
//!
//! Quien tiene el archivo abre un [`Sharing`] y publica en la sala su dirección. Quien no lo
//! tiene abre un [`Receiving`], que da a mpv una dirección web de este mismo equipo y pide al
//! otro solo los trozos que mpv va leyendo. No se guarda nada en el disco.

mod receive;
mod share;
mod wire;

use std::io;
use std::time::Duration;

use iroh::endpoint::{BindError, RelayMode, presets};
use iroh::{Endpoint, SecretKey};

pub use receive::{Progress, Receiving};
pub use share::Sharing;

/// Identificador público de un miembro. Se demuestra al conectar.
pub type PeerId = [u8; 32];

/// Tiempo máximo para cerrar avisando al otro lado.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

/// No se puede enviar o recibir el archivo.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TransferError {
    /// No se puede abrir el archivo o el puerto local.
    #[error("could not open the file or the local port")]
    Io(#[from] io::Error),
    /// No se puede usar la red.
    #[error("could not open the peer-to-peer connection")]
    Bind(#[from] BindError),
    /// La dirección no se entiende, o no es de quien ha puesto el archivo.
    #[error("the sender's address is not valid")]
    Source,
}

/// Identidad de este usuario mientras dura la sesión.
#[derive(Debug, Clone)]
pub struct Identity(SecretKey);

impl Identity {
    /// Crea una identidad nueva, sin relación con las anteriores.
    #[must_use]
    pub fn generate() -> Self {
        Self(SecretKey::generate())
    }

    /// Lo que los demás necesitan saber para reconocer a este usuario.
    #[must_use]
    pub fn peer(&self) -> PeerId {
        *self.0.public().as_bytes()
    }

    async fn bind(&self, relays: RelayMode) -> Result<Endpoint, BindError> {
        Endpoint::builder(presets::N0)
            // La dirección se publica en la sala y en ningún otro sitio.
            .clear_address_lookup()
            .relay_mode(relays)
            .secret_key(self.0.clone())
            .alpns(vec![wire::ALPN.to_vec()])
            .bind()
            .await
    }
}
