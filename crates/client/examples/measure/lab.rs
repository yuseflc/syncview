//! Un servidor y dos sesiones reales, observadas desde fuera por el pipe de cada mpv.
//!
//! Las posiciones de los dos reproductores se leen con el mismo reloj. Así la medida no
//! depende de lo que calcule el código que se está probando.

use std::collections::HashSet;
use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::{Path, absolute};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use client::{Session, Settings, View};
use player::{Ipc, Language, Theme, Tools};
use protocol::{RoomCode, Snapshot};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::network::{self, Delay};

const START_TIMEOUT: Duration = Duration::from_secs(40);
/// Separación máxima entre dos personas sincronizadas, en segundos: a cada una se le permiten
/// 70 ms respecto a la sala.
const TOGETHER: f64 = 0.14;

/// Una sesión y una conexión propia con su mpv.
pub struct Observed {
    pub session: Session,
    pub view: watch::Receiver<View>,
    /// Lo que se haga por aquí equivale a tocar el teclado.
    pub mpv: Ipc,
    /// Camino de esta persona hasta el servidor.
    pub path: network::Path,
}

/// Servidor y dos sesiones en la misma sala.
pub struct Lab {
    pub people: [Observed; 2],
    /// Lo que han tardado los dos en tener el vídeo listo.
    pub opened_in: Duration,
}

/// Arranca un servidor que dura lo que el proceso.
pub async fn server() -> anyhow::Result<SocketAddr> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(server::serve(listener, server::Config::default()));
    Ok(address)
}

/// Programas de la carpeta `tools`.
pub fn tools() -> anyhow::Result<Tools> {
    Ok(Tools {
        mpv: absolute("tools/mpv/mpv.exe")?,
        interface: absolute("crates/player/interface")?,
        yt_dlp: absolute("tools/yt-dlp/yt-dlp.exe")?,
        js_runtime: absolute("tools/yt-dlp/qjs.exe")?,
    })
}

/// Entra en una sala a través de una red con latencia.
pub async fn join(
    server: SocketAddr,
    delay: Delay,
    name: &str,
    geometry: &str,
    room: Option<RoomCode>,
) -> anyhow::Result<(Session, watch::Receiver<View>, network::Path)> {
    let path = network::path(server, delay).await?;
    let settings = Settings {
        server: path.address.to_string().parse()?,
        name: name.parse()?,
        tools: tools()?,
        theme: Theme::Dark,
        language: Language::English,
        mpv_args: vec![
            OsString::from("--mute=yes"),
            OsString::from(format!("--geometry={geometry}")),
            OsString::from(format!("--user-agent={name}")),
        ],
        allow_local_links: true,
    };
    let (session, _) = Session::start(settings, room);
    let mut view = session.view();
    wait(&mut view, "could not join", |view| view.room.is_some()).await?;
    Ok((session, view, path))
}

/// Espera a que la vista cumpla una condición.
pub async fn wait(
    view: &mut watch::Receiver<View>,
    what: &str,
    condition: impl Fn(&View) -> bool,
) -> anyhow::Result<()> {
    let result = timeout(START_TIMEOUT, view.wait_for(|view| condition(view))).await;
    let failed = !matches!(result, Ok(Ok(_)));
    drop(result);
    if failed {
        bail!("{what}: {:?}", *view.borrow());
    }
    Ok(())
}

impl Lab {
    /// Dos personas con su propia copia del mismo archivo, ya cargada.
    pub async fn with_file(media: &Path, delay: Delay) -> anyhow::Result<Self> {
        Self::start(delay, async |[left, right], [left_view, right_view]| {
            left.share_file(media.to_owned()).await?;
            wait(right_view, "the file was not shared", has_media).await?;
            right.use_file(media.to_owned()).await?;
            wait(left_view, "the file was not shared", has_media).await
        })
        .await
    }

    /// Una persona con un archivo y otra que lo ve desde el equipo de la primera.
    pub async fn with_stream(media: &Path, delay: Delay) -> anyhow::Result<Self> {
        Self::start(delay, async |[left, right], [left_view, right_view]| {
            left.share_file(media.to_owned()).await?;
            wait(left_view, "the file was not shared", has_media).await?;
            wait(right_view, "the file was not shared", has_media).await?;
            left.set_sending(true).await;
            wait(right_view, "the file was not offered", |view| {
                let media = view
                    .room
                    .as_ref()
                    .and_then(|room| room.snapshot.media.as_ref());
                media.is_some_and(|media| media.file().is_some_and(|file| file.source().is_some()))
            })
            .await?;
            right.receive().await;
            Ok(())
        })
        .await
    }

    /// Dos personas con el mismo enlace, ya cargado.
    pub async fn with_url(url: &str, delay: Delay) -> anyhow::Result<Self> {
        let url = url.parse()?;
        Self::start(delay, async |[left, _], views| {
            left.open_url(url).await;
            for view in views {
                wait(view, "the link was not shared", has_media).await?;
            }
            Ok(())
        })
        .await
    }

    async fn start(
        delay: Delay,
        open: impl AsyncFnOnce([&Session; 2], &mut [watch::Receiver<View>; 2]) -> anyhow::Result<()>,
    ) -> anyhow::Result<Self> {
        let server = server().await?;
        let (left, left_view, left_path) = join(server, delay, "Ana", "40%+0+0", None).await?;
        let code = left_view
            .borrow()
            .room
            .as_ref()
            .map(|room| room.code.clone());
        let (right, right_view, right_path) = join(server, delay, "Luis", "40%-0+0", code).await?;
        let mut views = [left_view, right_view];

        let before = pipes(std::process::id())?;
        let started = Instant::now();
        open([&left, &right], &mut views).await?;
        // Cada mpv se reconoce por la ventana: la de Ana está a la izquierda.
        let mut found: Vec<Ipc> = Vec::new();
        timeout(START_TIMEOUT, async {
            while found.len() < 2 {
                sleep(Duration::from_millis(100)).await;
                found.clear();
                for pipe in pipes(std::process::id())?.difference(&before) {
                    let (ipc, mut events) = Ipc::connect(pipe).await?;
                    // La conexión se corta si nadie lee los avisos.
                    tokio::spawn(async move { while events.recv().await.is_some() {} });
                    found.push(ipc);
                }
            }
            anyhow::Ok(())
        })
        .await
        .context("the players did not start")??;
        let geometry = found[0]
            .command(json!(["get_property", "geometry"]))
            .await?;
        if geometry != "40%+0+0" {
            found.reverse();
        }
        for view in &mut views {
            wait(view, "the video did not load", |view| {
                view.room.as_ref().is_some_and(|room| {
                    let loaded = protocol::PlayerStatus::Loaded;
                    room.snapshot.members.iter().all(|m| m.player == loaded)
                })
            })
            .await?;
        }
        let paths = [left_path, right_path];
        let mut people = [left, right]
            .into_iter()
            .zip(views)
            .zip(found)
            .zip(paths)
            .map(|(((session, view), mpv), path)| Observed {
                session,
                view,
                mpv,
                path,
            });
        let (Some(left), Some(right)) = (people.next(), people.next()) else {
            bail!("a player is missing");
        };
        Ok(Self {
            people: [left, right],
            opened_in: started.elapsed(),
        })
    }

    /// Cambios de reproducción que ha aceptado el servidor.
    pub fn changes(&self) -> u64 {
        let view = self.people[0].view.borrow();
        view.room
            .as_ref()
            .map_or(0, |room| room.snapshot.playback.seq)
    }

    /// Pulsa la tecla de pausa en el mpv de una persona.
    pub async fn press_space(&mut self, who: usize) -> anyhow::Result<()> {
        let command = json!(["keypress", "SPACE"]);
        self.people[who].mpv.command(command).await?;
        Ok(())
    }

    /// Salta como al pulsar en la barra de progreso de mpv.
    pub async fn seek(&mut self, who: usize, position: f64) -> anyhow::Result<()> {
        let command = json!(["seek", position, "absolute+keyframes"]);
        self.people[who].mpv.command(command).await?;
        Ok(())
    }

    /// Separación real entre los dos vídeos, en segundos. Positiva si va por delante el
    /// primero. `None` mientras alguno no tiene posición.
    pub async fn gap(&mut self) -> anyhow::Result<Option<f64>> {
        let [a, b] = &mut self.people;
        let playing = a
            .view
            .borrow()
            .room
            .as_ref()
            .is_some_and(|room| room.snapshot.playback.playing);
        let (Some(first), Some(second)) = (a.mpv.position().await?, b.mpv.position().await?) else {
            return Ok(None);
        };
        let elapsed = if playing {
            second.read_at.duration_since(first.read_at).as_secs_f64()
        } else {
            0.0
        };
        Ok(Some(first.seconds + elapsed - second.seconds))
    }

    /// Espera a que la sala cumpla una condición.
    pub async fn until(
        &mut self,
        what: &str,
        condition: impl Fn(&Snapshot) -> bool,
    ) -> anyhow::Result<()> {
        wait(&mut self.people[0].view, what, |view| {
            view.room
                .as_ref()
                .is_some_and(|room| condition(&room.snapshot))
        })
        .await
    }

    /// Posición del vídeo de una persona, en segundos.
    pub async fn position(&mut self, who: usize) -> anyhow::Result<f64> {
        let position = self.people[who].mpv.position().await?;
        Ok(position.context("the player has no video")?.seconds)
    }

    /// Espera a que los dos vídeos vayan juntos durante un segundo.
    pub async fn converge(&mut self, when: &str) -> anyhow::Result<()> {
        let started = Instant::now();
        let mut together = Instant::now();
        while together.elapsed() < Duration::from_secs(1) {
            if self.gap().await?.is_none_or(|gap| gap.abs() > TOGETHER) {
                together = Instant::now();
            }
            if started.elapsed() > START_TIMEOUT {
                let gap = self.gap().await?;
                bail!("{when}: the players did not converge, {gap:?} apart");
            }
            sleep(Duration::from_millis(50)).await;
        }
        let seconds = started.elapsed().as_secs_f64() - 1.0;
        println!("{when}: juntos en {seconds:.1} s");
        Ok(())
    }

    /// Sale de la sala con los dos y comprueba que se cierran sus mpv.
    pub async fn close(self) -> anyhow::Result<()> {
        let [left, right] = self.people;
        drop((left.mpv, right.mpv));
        tokio::join!(left.session.leave(), right.session.leave());
        Ok(())
    }
}

fn has_media(view: &View) -> bool {
    view.room
        .as_ref()
        .is_some_and(|room| room.snapshot.media.is_some())
}

/// Pipes de control de los mpv que ha abierto un proceso.
pub fn pipes(process: u32) -> anyhow::Result<HashSet<String>> {
    let prefix = format!("syncview-{process}-");
    let mut found = HashSet::new();
    for entry in std::fs::read_dir(r"\\.\pipe\")?.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(&prefix) {
            found.insert(format!(r"\\.\pipe\{}", name.to_string_lossy()));
        }
    }
    Ok(found)
}
