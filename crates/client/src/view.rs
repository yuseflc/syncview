//! Lo que ve la interfaz.

use protocol::{ChatText, FileCheck, MemberId, Name, NetworkLimit, Refusal, RoomCode, Snapshot};
use serde::Serialize;

/// Estado completo de la sesión. Se envía entero en cada cambio.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// Conexión con el servidor.
    pub link: LinkState,
    /// Presente cuando la sesión ha terminado sin que el usuario lo pidiera.
    pub ended: Option<EndReason>,
    /// Sala, una vez dentro.
    pub room: Option<RoomView>,
    /// Reproductor de este equipo.
    pub player: PlayerView,
}

/// Conexión con el servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    /// Primer intento.
    Connecting,
    /// Aún no se ha podido entrar: parece que el servidor estaba dormido y está arrancando.
    Waking,
    /// Conectado.
    Online,
    /// Se ha cortado. El vídeo sigue mientras se intenta volver.
    Reconnecting,
}

/// Por qué ha terminado la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EndReason {
    /// No se ha podido conectar.
    Unreachable,
    /// El servidor no deja entrar.
    Refused {
        /// Motivo.
        reason: Refusal,
    },
    /// Desde la red de este usuario ya hay demasiado abierto.
    Limited {
        /// Qué hay de más.
        limit: NetworkLimit,
    },
}

/// La sala y el papel de este usuario en ella.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoomView {
    /// Código para invitar.
    pub code: RoomCode,
    /// Enlace para invitar.
    pub invitation: String,
    /// Este usuario.
    pub you: MemberId,
    /// Este usuario puede pausar, saltar y cambiar de vídeo.
    pub can_control: bool,
    /// Posición de la sala.
    pub clock: PlaybackClock,
    /// Lo que envía el servidor.
    #[serde(flatten)]
    pub snapshot: Snapshot,
}

/// Permite a la interfaz calcular la posición en cada fotograma sin preguntar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PlaybackClock {
    /// Quieta en una posición, en segundos.
    Paused {
        /// Posición.
        position: f64,
    },
    /// Avanzando. La posición son los milisegundos transcurridos desde `zero_at`.
    Playing {
        /// Milisegundos desde 1970 en los que la posición fue cero.
        zero_at: f64,
    },
}

/// Reproductor de este equipo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerView {
    /// Situación.
    pub state: PlayerState,
    /// Título que da el vídeo, una vez cargado. No es de fiar.
    pub title: Option<String>,
    /// Duración en segundos, si se conoce.
    pub duration: Option<f64>,
    /// Comparación de la copia local con el archivo de la sala.
    pub check: Option<FileCheck>,
    /// Envío del archivo entre este equipo y otro.
    pub transfer: TransferView,
}

/// Envío de un archivo entre miembros de la sala.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransferView {
    /// No hay ninguno.
    Off,
    /// Preparando la conexión.
    Starting,
    /// Este equipo envía su archivo a quien lo pida.
    Sending,
    /// Este equipo ve el archivo de otro.
    Receiving {
        /// No llega lo bastante rápido para verlo sin parones.
        slow: bool,
    },
    /// No se ha podido preparar.
    Failed {
        /// Detalle técnico, en inglés.
        detail: String,
    },
}

/// Situación del reproductor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerState {
    /// No hay ningún vídeo puesto.
    Idle,
    /// El vídeo es un archivo y falta indicar dónde está la copia de este equipo.
    NeedsFile,
    /// El usuario ha cerrado la ventana de mpv.
    Closed,
    /// Abriendo el vídeo o esperando datos.
    Loading,
    /// Listo para reproducir.
    Ready,
    /// No se ha podido abrir.
    Failed {
        /// Detalle técnico, en inglés.
        detail: String,
    },
}

/// Línea del chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatLine {
    /// Autor.
    pub from: MemberId,
    /// Su nombre al escribir.
    pub name: Name,
    /// Texto.
    pub text: ChatText,
}
