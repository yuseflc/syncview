//! Red simulada: un intermediario TCP que retrasa lo que pasa por él.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::time::sleep_until;

/// Latencia que se añade en cada sentido.
#[derive(Debug, Clone, Copy, Default, clap::Args)]
pub struct Delay {
    /// Latencia fija por sentido, en milisegundos.
    #[arg(long, default_value_t = 0, global = true)]
    pub delay_ms: u32,
    /// Latencia adicional aleatoria por sentido, en milisegundos.
    #[arg(long, default_value_t = 0, global = true)]
    pub jitter_ms: u32,
}

impl Delay {
    fn next(self) -> Duration {
        // Si el sistema no da números aleatorios basta con la latencia fija.
        let random = f64::from(getrandom::u32().unwrap_or(0)) / f64::from(u32::MAX);
        let millis = f64::from(self.delay_ms) + random * f64::from(self.jitter_ms);
        Duration::from_secs_f64(millis / 1000.0)
    }
}

/// Camino hacia un servidor, con latencia y cortes.
#[derive(Debug)]
pub struct Path {
    pub address: SocketAddr,
    /// Con `false` se cortan las conexiones y no se admiten nuevas.
    pub up: watch::Sender<bool>,
}

/// Abre un puerto que lleva a `target` con la latencia pedida.
pub async fn path(target: SocketAddr, delay: Delay) -> std::io::Result<Path> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let up = watch::Sender::new(true);
    let state = up.subscribe();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            if !*state.borrow() {
                continue;
            }
            let Ok(server) = TcpStream::connect(target).await else {
                return;
            };
            let _ = (client.set_nodelay(true), server.set_nodelay(true));
            let (client_read, client_write) = client.into_split();
            let (server_read, server_write) = server.into_split();
            tokio::spawn(copy(client_read, server_write, delay, state.clone()));
            tokio::spawn(copy(server_read, client_write, delay, state.clone()));
        }
    });
    Ok(Path { address, up })
}

/// Copia conservando el orden: como en TCP, un trozo retrasado retrasa a los siguientes.
async fn copy(
    mut from: impl AsyncReadExt + Unpin,
    mut to: impl AsyncWriteExt + Unpin + Send + 'static,
    delay: Delay,
    mut up: watch::Receiver<bool>,
) {
    let (sender, mut chunks) = mpsc::channel::<(Instant, Vec<u8>)>(256);
    tokio::spawn(async move {
        while let Some((due, chunk)) = chunks.recv().await {
            sleep_until(due.into()).await;
            if to.write_all(&chunk).await.is_err() {
                return;
            }
        }
        let _ = to.shutdown().await;
    });
    let mut buffer = vec![0; 16 * 1024];
    loop {
        let read = tokio::select! {
            read = from.read(&mut buffer) => read.unwrap_or(0),
            _ = up.wait_for(|up| !*up) => 0,
        };
        if read == 0 {
            return;
        }
        let chunk = buffer[..read].to_vec();
        if sender
            .send((Instant::now() + delay.next(), chunk))
            .await
            .is_err()
        {
            return;
        }
    }
}
