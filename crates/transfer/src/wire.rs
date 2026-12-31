//! Lo que se dicen los dos equipos.
//!
//! Por cada trozo se abre un canal: quien recibe escribe un [`Request`] y quien envía responde
//! con esos bytes y cierra. Si cierra antes de tiempo es que algo ha fallado.

use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};

pub(crate) const ALPN: &[u8] = b"syncview/file/1";

/// Secreto que identifica un archivo compartido. Impide pedir a ciegas a un miembro que
/// comparta otro archivo después.
pub(crate) type Pass = [u8; 16];

/// Dirección que se publica en la sala, en JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Source {
    pub(crate) address: EndpointAddr,
    pub(crate) pass: Pass,
}

/// Petición de un trozo del archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) pass: Pass,
    pub(crate) offset: u64,
    pub(crate) length: u64,
}

impl Request {
    pub(crate) const BYTES: usize = 32;

    pub(crate) fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        bytes[..16].copy_from_slice(&self.pass);
        bytes[16..24].copy_from_slice(&self.offset.to_le_bytes());
        bytes[24..].copy_from_slice(&self.length.to_le_bytes());
        bytes
    }

    pub(crate) fn from_bytes(bytes: [u8; Self::BYTES]) -> Self {
        let mut pass = [0; 16];
        let mut offset = [0; 8];
        let mut length = [0; 8];
        pass.copy_from_slice(&bytes[..16]);
        offset.copy_from_slice(&bytes[16..24]);
        length.copy_from_slice(&bytes[24..]);
        Self {
            pass,
            offset: u64::from_le_bytes(offset),
            length: u64::from_le_bytes(length),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_survive_the_trip() {
        let request = Request {
            pass: *b"0123456789abcdef",
            offset: 1 << 40,
            length: 77,
        };
        assert_eq!(Request::from_bytes(request.to_bytes()), request);
    }
}
