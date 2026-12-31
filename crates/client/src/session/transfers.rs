//! Envío del archivo de la sala entre dos equipos.

use std::mem;
use std::time::{Duration, Instant};

use protocol::{ClientMessage, FileInfo};
use transfer::{Progress, Receiving, Sharing, TransferError};

use super::{Actor, chain};
use crate::view::TransferView;

/// Cada cuánto se comprueba si un archivo de otro equipo llega a tiempo.
pub(super) const TRANSFER_CHECK: Duration = Duration::from_secs(5);
/// Con menos espera que esta en cada comprobación, el vídeo no depende de la conexión.
const TRANSFER_WAIT: Duration = Duration::from_secs(1);

/// Envío del archivo actual entre dos equipos.
pub(super) enum Transfer {
    Off,
    Starting,
    Sending(Sharing),
    Receiving {
        from: Receiving,
        slow: bool,
        checked: Instant,
    },
    Failed(String),
}

impl Transfer {
    pub(super) async fn stop(self) {
        match self {
            Self::Sending(sharing) => sharing.stop().await,
            Self::Receiving { from, .. } => from.stop().await,
            Self::Off | Self::Starting | Self::Failed(_) => {}
        }
    }

    pub(super) fn view(&self) -> TransferView {
        match self {
            Self::Off => TransferView::Off,
            Self::Starting => TransferView::Starting,
            Self::Sending(_) => TransferView::Sending,
            Self::Receiving { slow, .. } => TransferView::Receiving { slow: *slow },
            Self::Failed(detail) => TransferView::Failed {
                detail: detail.clone(),
            },
        }
    }
}

/// Un envío que se estaba preparando, con el vídeo al que corresponde.
pub(super) struct Prepared {
    media: u64,
    result: Result<Transfer, TransferError>,
}

impl Actor {
    pub(super) fn prepare_sending(&mut self) {
        let Some(current) = &mut self.current else {
            return;
        };
        let Some(path) = current.file.as_ref().map(|file| file.path.clone()) else {
            return;
        };
        let (identity, peers) = (self.identity.clone(), self.peers.subscribe());
        let sharing = async move { Sharing::start(&identity, &path, peers).await };
        self.prepare(async { sharing.await.map(Transfer::Sending) });
    }

    pub(super) fn prepare_receiving(&mut self) {
        let Some(room) = &self.room else { return };
        let Some(media) = &room.media else { return };
        let owner = room.members.iter().find(|member| member.id == media.owner);
        let (Some(file), Some(owner)) = (media.file(), owner.and_then(|owner| owner.peer)) else {
            return;
        };
        let Some(source) = file.source().map(str::to_owned) else {
            return;
        };
        let (identity, size) = (self.identity.clone(), file.size());
        self.prepare(async move {
            let from = Receiving::start(&identity, &source, owner, size).await?;
            Ok(Transfer::Receiving {
                from,
                slow: false,
                checked: Instant::now(),
            })
        });
    }

    /// Prepara un envío sin parar lo demás. El resultado llega a [`Self::on_prepared`].
    fn prepare(
        &mut self,
        work: impl Future<Output = Result<Transfer, TransferError>> + Send + 'static,
    ) {
        let Some(current) = &mut self.current else {
            return;
        };
        if matches!(current.transfer, Transfer::Starting) {
            return;
        }
        stop(&mut current.transfer);
        current.transfer = Transfer::Starting;
        let (media, sender) = (current.id, self.transfer_sender.clone());
        tokio::spawn(async move {
            let result = work.await;
            let _ = sender.send(Prepared { media, result }).await;
        });
    }

    pub(super) async fn on_prepared(&mut self, Prepared { media, result }: Prepared) {
        let current = self.current.as_mut().filter(|current| {
            // Mientras tanto pueden haber cambiado de vídeo, o haberse arrepentido.
            current.id == media && matches!(current.transfer, Transfer::Starting)
        });
        let Some(current) = current else {
            if let Ok(transfer) = result {
                tokio::spawn(transfer.stop());
            }
            return;
        };
        match result {
            Ok(transfer) => current.transfer = transfer,
            Err(error) => {
                tracing::error!(error = %chain(&error), "could not prepare the transfer");
                current.transfer = Transfer::Failed(chain(&error));
            }
        }
        match &current.transfer {
            Transfer::Sending(_) => self.publish_file().await,
            Transfer::Receiving { .. } => self.open().await,
            Transfer::Off | Transfer::Starting | Transfer::Failed(_) => {}
        }
    }

    /// Deja de recibir si quien enviaba el archivo ya no lo hace.
    pub(super) async fn drop_lost_source(&mut self) {
        let shared = self.room.as_ref().and_then(|room| room.media.as_ref());
        let offered = shared.and_then(|media| media.file()?.source());
        if let Some(current) = &mut self.current
            && let Transfer::Receiving { from, .. } = &current.transfer
            && !offered.is_some_and(|source| from.follow(source))
        {
            stop(&mut current.transfer);
            self.open().await;
        }
    }

    /// Completa lo que la sala no sepa del archivo que ha puesto este usuario.
    ///
    /// Se repite al volver de un corte, porque lo enviado entretanto se pierde, y de vez en
    /// cuando, porque la dirección cambia con la red.
    pub(super) async fn publish_file(&mut self) {
        let shared = self.room.as_ref().and_then(|room| room.media.as_ref());
        let (Some(current), Some(shared), Some((_, you))) =
            (&mut self.current, shared, &self.place)
        else {
            return;
        };
        let Some(info) = shared.file() else { return };
        if shared.owner != *you {
            // Tras un corte largo se vuelve como otro miembro, que ya no es quien lo puso.
            if matches!(current.transfer, Transfer::Sending(_)) {
                stop(&mut current.transfer);
            }
            return;
        }
        let media = current.id;
        if let Some(hash) = current.file.as_ref().and_then(|file| file.hash)
            && info.hash().is_none()
        {
            self.link.send(ClientMessage::SetHash { media, hash }).await;
        }
        if let Transfer::Sending(sharing) = &current.transfer {
            let source = Some(sharing.source());
            if info.source() != source.as_deref() {
                let message = ClientMessage::SetSource { media, source };
                self.link.send(message).await;
            }
        }
    }

    /// Compara la velocidad a la que llega el archivo con la que necesita el vídeo.
    pub(super) fn check_transfer(&mut self) {
        let shared = self.room.as_ref().and_then(|room| room.media.as_ref());
        let Some(size) = shared.and_then(|media| media.file()).map(FileInfo::size) else {
            return;
        };
        let Some(current) = &mut self.current else {
            return;
        };
        if let Transfer::Receiving {
            from,
            slow,
            checked,
        } = &mut current.transfer
            && checked.elapsed() >= TRANSFER_CHECK
            && let Some(duration) = current.duration
        {
            *checked = Instant::now();
            *slow = is_slow(from.progress(), size as f64 / duration);
        }
    }
}

/// Indica si un archivo llega más despacio que los bytes por segundo que necesita el vídeo.
fn is_slow(progress: Progress, needed: f64) -> bool {
    // Si el reproductor apenas espera es que tiene reserva de sobra.
    progress.waited >= TRANSFER_WAIT
        && progress.bytes as f64 / progress.waited.as_secs_f64() < needed
}

/// Corta un envío sin esperar a que termine de cerrarse.
pub(super) fn stop(transfer: &mut Transfer) {
    tokio::spawn(mem::replace(transfer, Transfer::Off).stop());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transfer_is_slow_only_if_the_player_has_to_wait_for_it() {
        let progress = |bytes, waited| Progress {
            bytes,
            waited: Duration::from_millis(waited),
        };
        let needed = 1_000_000.0;
        assert!(is_slow(progress(4_000_000, 5000), needed));
        assert!(is_slow(progress(0, 5000), needed));
        assert!(!is_slow(progress(6_000_000, 5000), needed));
        // Casi todo el tiempo la reserva estaba llena.
        assert!(!is_slow(progress(200_000, 300), needed));
    }
}
