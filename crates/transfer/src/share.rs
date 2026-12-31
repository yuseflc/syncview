//! Lado de quien tiene el archivo.

use std::collections::HashSet;
use std::fs::File;
use std::io;
use std::os::windows::fs::FileExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use iroh::Endpoint;
use iroh::endpoint::{Incoming, RecvStream, RelayMode, SendStream, default_relay_mode};
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet, spawn_blocking};
use tokio::time::timeout;

use crate::wire::{Pass, Request, Source};
use crate::{CLOSE_TIMEOUT, Identity, PeerId, TransferError};

/// Tiempo para averiguar cómo llegar a este equipo desde Internet. Si no se consigue, solo se
/// podrá recibir desde la misma red.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(6);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Más que miembros caben en una sala, para admitir a quien vuelve tras un corte.
const MAX_CONNECTIONS: usize = 32;
/// Trozos a la vez por persona. mpv pide uno, y otro más mientras salta.
const MAX_REQUESTS: usize = 8;
const CHUNK: u64 = 256 * 1024;

/// Archivo que se está enviando a quien lo pida desde la sala.
///
/// Solo se puede leer ese archivo, y solo pueden hacerlo los miembros de la sala.
#[derive(Debug)]
pub struct Sharing {
    endpoint: Endpoint,
    pass: Pass,
    task: JoinHandle<()>,
}

struct Offer {
    file: File,
    size: u64,
    pass: Pass,
}

impl Sharing {
    /// Empieza a compartir un archivo con los miembros que haya en cada momento en `members`.
    ///
    /// # Errors
    ///
    /// Falla si no se puede leer el archivo o usar la red.
    pub async fn start(
        identity: &Identity,
        path: &Path,
        members: watch::Receiver<HashSet<PeerId>>,
    ) -> Result<Self, TransferError> {
        Self::with_relays(identity, path, members, default_relay_mode()).await
    }

    pub(crate) async fn with_relays(
        identity: &Identity,
        path: &Path,
        members: watch::Receiver<HashSet<PeerId>>,
        relays: RelayMode,
    ) -> Result<Self, TransferError> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let mut pass = Pass::default();
        getrandom::fill(&mut pass).map_err(io::Error::from)?;

        let local_only = matches!(relays, RelayMode::Disabled);
        let endpoint = identity.bind(relays).await?;
        if !local_only && timeout(ONLINE_TIMEOUT, endpoint.online()).await.is_err() {
            tracing::warn!("no relay server answers, sharing only with the local network");
        }
        let offer = Arc::new(Offer { file, size, pass });
        let task = tokio::spawn(serve(endpoint.clone(), offer, members));
        Ok(Self {
            endpoint,
            pass,
            task,
        })
    }

    /// Dirección que hay que publicar en la sala. Cambia si este equipo cambia de red.
    #[must_use]
    pub fn source(&self) -> String {
        let source = Source {
            address: self.endpoint.addr(),
            pass: self.pass,
        };
        // Una dirección vacía se rechaza al recibir, igual que cualquier otra que no valga.
        serde_json::to_string(&source).unwrap_or_default()
    }

    /// Deja de compartir y corta a quien estuviera recibiendo.
    pub async fn stop(self) {
        let _ = timeout(CLOSE_TIMEOUT, self.endpoint.close()).await;
    }
}

impl Drop for Sharing {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(endpoint: Endpoint, offer: Arc<Offer>, members: watch::Receiver<HashSet<PeerId>>) {
    // Al soltarlo se cortan todas las conexiones.
    let mut connections = JoinSet::new();
    while let Some(incoming) = endpoint.accept().await {
        while connections.try_join_next().is_some() {}
        if connections.len() >= MAX_CONNECTIONS {
            incoming.refuse();
            continue;
        }
        connections.spawn(attend(incoming, Arc::clone(&offer), members.clone()));
    }
}

/// Atiende a una persona hasta que se desconecta o sale de la sala.
async fn attend(
    incoming: Incoming,
    offer: Arc<Offer>,
    mut members: watch::Receiver<HashSet<PeerId>>,
) {
    let Ok(Ok(connection)) = timeout(HANDSHAKE_TIMEOUT, async { incoming.await }).await else {
        return;
    };
    let peer: PeerId = *connection.remote_id().as_bytes();
    let mut requests = JoinSet::new();
    loop {
        tokio::select! {
            // Lo primero, para no contestar a quien no está en la sala.
            biased;
            _ = members.wait_for(|members| !members.contains(&peer)) => {
                connection.close(1_u8.into(), b"not in the room");
                return;
            }
            Some(_) = requests.join_next() => {}
            stream = connection.accept_bi() => {
                let Ok((send, receive)) = stream else { return };
                if requests.len() < MAX_REQUESTS {
                    requests.spawn(answer(send, receive, Arc::clone(&offer)));
                }
            }
        }
    }
}

/// Envía un trozo. Ante cualquier problema cierra antes de tiempo, y el otro lado lo nota.
async fn answer(mut send: SendStream, mut receive: RecvStream, offer: Arc<Offer>) {
    let mut bytes = [0; Request::BYTES];
    if receive.read_exact(&mut bytes).await.is_err() {
        return;
    }
    let request = Request::from_bytes(bytes);
    let end = request.offset.checked_add(request.length);
    let Some(end) = end.filter(|end| request.pass == offer.pass && *end <= offer.size) else {
        tracing::warn!("a member asked for something that is not shared");
        return;
    };
    let mut offset = request.offset;
    while offset < end {
        let chunk = match read(&offer, offset, (end - offset).min(CHUNK)).await {
            Ok(chunk) => chunk,
            Err(error) => {
                tracing::warn!(%error, "could not read the shared file");
                return;
            }
        };
        offset += chunk.len() as u64;
        // Falla si el otro lado ya no quiere el trozo, por ejemplo porque ha saltado.
        if send.write_chunk(chunk).await.is_err() {
            return;
        }
    }
    let _ = send.finish();
}

async fn read(offer: &Arc<Offer>, offset: u64, length: u64) -> io::Result<Bytes> {
    let offer = Arc::clone(offer);
    let read = spawn_blocking(move || {
        let mut chunk = vec![0; length as usize];
        let read = offer.file.seek_read(&mut chunk, offset)?;
        chunk.truncate(read);
        if chunk.is_empty() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(Bytes::from(chunk))
    });
    read.await?
}
