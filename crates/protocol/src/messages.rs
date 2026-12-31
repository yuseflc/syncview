//! Mensajes en cada sentido.

use serde::{Deserialize, Serialize};

use crate::{Action, ChatText, FileInfo, Media, Name, RoomCode, RoomState, ServerTime};

/// Identificador de un miembro dentro de su sala.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MemberId(pub u32);

/// Secreto que permite recuperar el sitio en la sala tras un corte.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Token(pub [u64; 2]);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}

/// Quién puede pausar, saltar y cambiar de vídeo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    /// Cualquiera.
    Everyone,
    /// Solo el anfitrión.
    Host,
}

/// Primer mensaje de toda conexión.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Versión del protocolo que habla el cliente.
    pub version: u32,
    /// Nombre visible.
    pub name: Name,
    /// Sala a la que entrar. Sin ella se crea una.
    pub room: Option<RoomCode>,
    /// Sitio que se quiere recuperar tras un corte.
    pub resume: Option<Token>,
    /// Identidad de iroh del cliente. Quien transmite un archivo solo atiende a las de los
    /// miembros de la sala.
    pub peer: Option<[u8; 32]>,
}

/// En qué punto está el reproductor de un miembro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerStatus {
    /// Abriendo el vídeo o rellenando el búfer. La sala le espera.
    Loading,
    /// Puede reproducir.
    Loaded,
    /// Le falta el archivo, o ha cerrado el reproductor.
    Missing,
    /// No ha podido abrir el vídeo.
    Failed,
}

/// Resultado de comparar la copia de un miembro con el archivo de la sala.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum FileCheck {
    /// Se está calculando el hash.
    Checking {
        /// Porcentaje completado.
        percent: u8,
    },
    /// Es idéntica.
    Same,
    /// Es otro archivo.
    Different,
}

/// Lo que cada cliente cuenta de su reproductor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// Vídeo al que se refiere.
    pub media: u64,
    /// Estado del reproductor.
    pub player: PlayerStatus,
    /// Desvío respecto a la sala en milisegundos, si está reproduciendo.
    pub drift_ms: Option<i32>,
    /// Comparación de su copia del archivo.
    pub check: Option<FileCheck>,
    /// La conexión con quien transmite no da para este vídeo.
    pub slow_source: bool,
}

/// Mensajes del cliente al servidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Crear una sala o entrar en ella.
    Hello(Hello),
    /// Medida de latencia y desfase de reloj.
    Ping {
        /// Reloj local del cliente al enviar. El servidor lo devuelve intacto.
        client_time: f64,
    },
    /// El usuario ha pausado, reanudado o saltado.
    Action(Action),
    /// Poner un vídeo.
    SetMedia {
        /// Vídeo nuevo.
        media: Media,
    },
    /// Completar el hash del archivo que puso este mismo miembro.
    SetHash {
        /// Vídeo al que se refiere.
        media: u64,
        /// BLAKE3 del contenido.
        hash: [u8; 32],
    },
    /// Ofrecer a los demás el archivo que puso este mismo miembro, o dejar de hacerlo.
    SetSource {
        /// Vídeo al que se refiere.
        media: u64,
        /// Dirección desde la que se puede recibir.
        source: Option<String>,
    },
    /// Cambiar quién controla la sala. Solo el anfitrión.
    SetControl {
        /// Nuevo permiso.
        control: Control,
    },
    /// Esperar o no a quien está cargando. Solo el anfitrión.
    SetWait {
        /// `true` para esperar.
        wait: bool,
    },
    /// Marcarse como listo.
    SetReady {
        /// Nuevo valor.
        ready: bool,
    },
    /// Estado del reproductor.
    Status(Status),
    /// Mensaje de chat.
    Chat {
        /// Texto.
        text: ChatText,
    },
    /// Salir de la sala a propósito.
    Leave,
}

/// Miembro de la sala, tal y como lo ven los demás.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// Identificador.
    pub id: MemberId,
    /// Nombre visible.
    pub name: Name,
    /// `false` mientras se le guarda el sitio tras un corte.
    pub connected: bool,
    /// Se ha marcado como listo.
    pub ready: bool,
    /// Estado de su reproductor.
    pub player: PlayerStatus,
    /// Desvío en milisegundos.
    pub drift_ms: Option<i32>,
    /// Comparación de su copia.
    pub check: Option<FileCheck>,
    /// Recibe el archivo demasiado despacio.
    pub slow_source: bool,
    /// Identidad de iroh.
    pub peer: Option<[u8; 32]>,
}

/// Vídeo de la sala y quién lo puso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedMedia {
    /// Crece con cada vídeo nuevo.
    pub id: u64,
    /// Quién lo ha puesto.
    pub owner: MemberId,
    /// El vídeo.
    pub media: Media,
}

impl SharedMedia {
    /// Datos del archivo, si no es un enlace.
    #[must_use]
    pub fn file(&self) -> Option<&FileInfo> {
        match &self.media {
            Media::File(file) => Some(file),
            Media::Url { .. } => None,
        }
    }
}

/// Todo lo que se sabe de la sala. Se envía entero en cada cambio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Lo que deben hacer los reproductores.
    pub playback: RoomState,
    /// `true` si la gente quiere ver el vídeo, aunque ahora se esté esperando a alguien.
    pub wants_to_play: bool,
    /// Quién hizo la última pausa, reanudación o salto.
    pub last_action_by: Option<MemberId>,
    /// Vídeo actual.
    pub media: Option<SharedMedia>,
    /// Anfitrión.
    pub host: MemberId,
    /// Quién controla.
    pub control: Control,
    /// Se espera a quien está cargando.
    pub wait: bool,
    /// Miembros por orden de llegada.
    pub members: Vec<Member>,
}

/// Motivos por los que el servidor no deja entrar.
///
/// Una app no entiende los que se añadan después de publicarla. Los nuevos van en otro campo de
/// [`ServerMessage::Refused`], junto a uno de estos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// La versión del cliente no sirve.
    Version,
    /// La sala no existe o ya se ha cerrado.
    NotFound,
    /// La sala está llena.
    Full,
    /// El servidor no admite más salas.
    Busy,
}

/// Límites que comparten todos los que se conectan desde la misma red.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkLimit {
    /// Conexiones simultáneas.
    Connections,
    /// Salas abiertas que se han creado desde ella.
    Rooms,
}

/// Mensajes del servidor al cliente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// El cliente ya está en la sala.
    Welcome {
        /// Código para invitar.
        code: RoomCode,
        /// Quién es este cliente.
        you: MemberId,
        /// Secreto para volver tras un corte.
        token: Token,
        /// Estado de la sala.
        room: Snapshot,
    },
    /// No se puede entrar. La conexión se cierra después.
    Refused {
        /// Motivo.
        reason: Refusal,
        /// Límite de su red que se ha alcanzado. Entonces el motivo es [`Refusal::Busy`], que es
        /// lo que leen las apps anteriores a este campo.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<NetworkLimit>,
    },
    /// Respuesta a `Ping`.
    Pong {
        /// El valor recibido en `Ping`.
        client_time: f64,
        /// Reloj del servidor al responder.
        server_time: ServerTime,
    },
    /// La sala ha cambiado, o se ha procesado una acción de este cliente.
    Room {
        /// Estado actual. Puede resumir varios cambios seguidos.
        room: Snapshot,
        /// Última acción de este cliente ya procesada; 0 si ninguna.
        ack: u64,
    },
    /// Alguien ha escrito en el chat.
    Chat {
        /// Autor.
        from: MemberId,
        /// Su nombre al escribir. El autor puede haberse ido cuando se muestre.
        name: Name,
        /// Texto.
        text: ChatText,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_stable() {
        let action = ClientMessage::Action(Action {
            id: 3,
            media: 2,
            playing: false,
            position: 1.5,
            at: ServerTime(9.0),
        });
        let json = r#"{"type":"action","id":3,"media":2,"playing":false,"position":1.5,"at":9.0}"#;
        assert_eq!(serde_json::to_string(&action).unwrap(), json);
        assert_eq!(serde_json::from_str::<ClientMessage>(json).unwrap(), action);
    }

    #[test]
    fn older_apps_and_servers_understand_a_refusal() {
        // Tal y como era este mensaje en la primera versión.
        #[derive(Debug, PartialEq, Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        enum First {
            Refused { reason: Refusal },
        }

        let reason = Refusal::Busy;
        let limited = ServerMessage::Refused {
            reason,
            limit: Some(NetworkLimit::Rooms),
        };
        let json = r#"{"type":"refused","reason":"busy","limit":"rooms"}"#;
        assert_eq!(serde_json::to_string(&limited).unwrap(), json);
        assert_eq!(
            serde_json::from_str::<ServerMessage>(json).unwrap(),
            limited
        );
        let first: First = serde_json::from_str(json).unwrap();
        assert_eq!(first, First::Refused { reason });

        let limit = None;
        let plain = ServerMessage::Refused { reason, limit };
        let json = r#"{"type":"refused","reason":"busy"}"#;
        assert_eq!(serde_json::to_string(&plain).unwrap(), json);
        assert_eq!(serde_json::from_str::<ServerMessage>(json).unwrap(), plain);
    }

    #[test]
    fn non_finite_numbers_are_rejected() {
        for bad in ["1e999", "NaN", "null"] {
            let json = format!(
                r#"{{"type":"action","id":1,"media":1,"playing":true,"position":{bad},"at":0.0}}"#
            );
            assert!(
                serde_json::from_str::<ClientMessage>(&json).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_full_room_fits_in_a_server_message() {
        let member = |id| Member {
            id: MemberId(id),
            name: "ñ".repeat(24).parse().unwrap(),
            connected: true,
            ready: true,
            player: PlayerStatus::Loading,
            drift_ms: Some(-100_000),
            check: Some(FileCheck::Checking { percent: 100 }),
            slow_source: true,
            peer: Some([255; 32]),
        };
        let file = FileInfo::new(
            "ñ".repeat(200),
            u64::MAX,
            Some([255; 32]),
            Some("x".repeat(3072)),
        );
        let message = ServerMessage::Room {
            room: Snapshot {
                playback: RoomState {
                    seq: u64::MAX,
                    playing: true,
                    position: 1.0 / 3.0,
                    at: ServerTime(1.0 / 3.0),
                },
                wants_to_play: true,
                last_action_by: Some(MemberId(1)),
                media: Some(SharedMedia {
                    id: u64::MAX,
                    owner: MemberId(1),
                    media: Media::File(file.unwrap()),
                }),
                host: MemberId(1),
                control: Control::Everyone,
                wait: true,
                members: (0..crate::MAX_MEMBERS as u32).map(member).collect(),
            },
            ack: u64::MAX,
        };
        let size = serde_json::to_string(&message).unwrap().len();
        assert!(size < crate::MAX_SERVER_MESSAGE_BYTES, "{size} bytes");
    }

    #[test]
    fn the_token_is_not_printed() {
        assert_eq!(format!("{:?}", Token([1, 2])), "Token(..)");
    }
}
