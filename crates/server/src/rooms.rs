//! Salas abiertas.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use protocol::{
    Hello, NetworkLimit, PROTOCOL_VERSION, Refusal, RoomCode, ServerMessage, ServerTime, Token,
};
use sync_core::{Connection, Room};
use tokio::sync::{broadcast, watch};

use crate::networks::{CONNECTIONS_PER_NETWORK, Permit, ROOMS_PER_NETWORK, Tally};

/// Tope de salas, para que nadie agote la memoria creándolas.
const MAX_ROOMS: usize = 1000;

/// Mensajes de chat que puede acumular una conexión lenta antes de perder los más viejos.
const CHAT_QUEUE: usize = 32;

/// Sala y canales con los que avisa a sus conexiones.
#[derive(Debug)]
pub(crate) struct LiveRoom {
    /// Cada conexión lee siempre el último estado. Una lenta se salta los intermedios en
    /// vez de acumularlos.
    pub(crate) state: watch::Sender<Room>,
    pub(crate) chat: broadcast::Sender<ServerMessage>,
    /// Lo que ocupa en la cuenta de la red que la creó, hasta que se cierra.
    _permit: Permit,
}

/// Sitio conseguido en una sala.
#[derive(Debug)]
pub(crate) struct Entry {
    pub(crate) code: RoomCode,
    pub(crate) room: Arc<LiveRoom>,
    pub(crate) connection: Connection,
    pub(crate) token: Token,
}

/// Motivo por el que no se ha podido entrar.
#[derive(Debug, thiserror::Error)]
pub(crate) enum EnterError {
    /// Hay que explicárselo al cliente.
    #[error("refused: {0:?}")]
    Refused(Refusal),
    /// Lo mismo, porque su red ya tiene demasiado abierto.
    #[error("too many {0:?} from the same network")]
    Limited(NetworkLimit),
    /// El sistema no da números aleatorios.
    #[error("no randomness available")]
    Random(#[from] getrandom::Error),
}

#[derive(Debug)]
pub(crate) struct Rooms {
    started: Instant,
    rooms: Mutex<HashMap<RoomCode, Arc<LiveRoom>>>,
    /// Salas abiertas que ha creado cada red.
    created: Arc<Tally>,
}

impl Default for Rooms {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            rooms: Mutex::default(),
            created: Arc::default(),
        }
    }
}

impl Rooms {
    pub(crate) fn now(&self) -> ServerTime {
        ServerTime(self.started.elapsed().as_secs_f64())
    }

    /// Crea la sala, entra en ella o recupera el sitio que se tenía.
    pub(crate) fn enter(&self, hello: Hello, permit: &Permit) -> Result<Entry, EnterError> {
        if hello.version != PROTOCOL_VERSION {
            return Err(EnterError::Refused(Refusal::Version));
        }
        // Se mantiene el cerrojo hasta el final: así la limpieza no puede cerrar la sala
        // justo mientras alguien entra.
        let mut rooms = self.lock();
        let existing = match hello.room {
            Some(code) => {
                let room = rooms.get(&code).map(Arc::clone);
                Some((code, room.ok_or(EnterError::Refused(Refusal::NotFound))?))
            }
            None => None,
        };
        if let (Some((code, room)), Some(token)) = (&existing, hello.resume) {
            let now = self.now();
            let mut resumed = None;
            room.state.send_if_modified(|state| {
                resumed = state.resume(token, now);
                resumed.is_some()
            });
            if let Some(connection) = resumed {
                return Ok(Entry {
                    code: code.clone(),
                    room: Arc::clone(room),
                    connection,
                    token,
                });
            }
        }
        // Va después de recuperar el sitio: a quien ya estaba dentro no se le echa.
        if permit.exceeds(CONNECTIONS_PER_NETWORK) {
            return Err(EnterError::Limited(NetworkLimit::Connections));
        }
        let (code, room) = match existing {
            Some(existing) => existing,
            None => self.create(&mut rooms, permit)?,
        };

        let token = Token([getrandom::u64()?, getrandom::u64()?]);
        let mut joined = None;
        room.state.send_if_modified(|state| {
            joined = state.join(hello.name, hello.peer, token).ok();
            joined.is_some()
        });
        let connection = joined.ok_or(EnterError::Refused(Refusal::Full))?;
        Ok(Entry {
            code,
            room,
            connection,
            token,
        })
    }

    /// Libera los sitios caducados y cierra las salas vacías.
    pub(crate) fn sweep(&self) {
        let now = self.now();
        self.lock().retain(|_, room| {
            room.state.send_if_modified(|state| state.expire(now));
            !room.state.borrow().is_empty()
        });
    }

    fn create(
        &self,
        rooms: &mut HashMap<RoomCode, Arc<LiveRoom>>,
        connection: &Permit,
    ) -> Result<(RoomCode, Arc<LiveRoom>), EnterError> {
        if rooms.len() >= MAX_ROOMS {
            return Err(EnterError::Refused(Refusal::Busy));
        }
        let permit = self
            .created
            .admit(connection.address(), ROOMS_PER_NETWORK)
            .ok_or(EnterError::Limited(NetworkLimit::Rooms))?;
        let mut code = RoomCode::from_random(getrandom::u64()?);
        while rooms.contains_key(&code) {
            code = RoomCode::from_random(getrandom::u64()?);
        }
        let room = Arc::new(LiveRoom {
            state: watch::Sender::new(Room::new(self.now())),
            chat: broadcast::Sender::new(CHAT_QUEUE),
            _permit: permit,
        });
        rooms.insert(code.clone(), Arc::clone(&room));
        Ok((code, room))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<RoomCode, Arc<LiveRoom>>> {
        // Ninguna operación deja el mapa a medias, así que sigue sirviendo tras un pánico.
        self.rooms.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
