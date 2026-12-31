//! Banco de pruebas con mpv reales: bucles, deriva y cierre de procesos.
//!
//! Se ejecuta desde la raíz del repositorio, con mpv y yt-dlp en `tools`:
//!
//! ```text
//! cargo run --release -p client --example measure -- drift --seconds 60 --delay-ms 50
//! ```

mod files;
mod lab;
mod network;

use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use clap::{Parser, Subcommand};
use protocol::{FileCheck, Snapshot};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use client::{PlayerState, View};
use lab::Lab;
use network::Delay;

/// Separación máxima admitida, en segundos.
const TARGET: f64 = 0.200;
/// Tiempo tras una acción que se considera de ajuste, en segundos.
const SETTLING: f64 = 2.0;

/// Lo máximo que puede tardar un salto en un vídeo de Internet.
const SLOW_SEEK: Duration = Duration::from_secs(8);

#[derive(Debug, Parser)]
struct Args {
    /// Vídeo local de prueba.
    #[arg(long, default_value = "tools/media/prueba-60fps.mkv", global = true)]
    media: PathBuf,
    /// Enlace que usar en lugar del vídeo local.
    #[arg(long, global = true)]
    url: Option<String>,
    /// Duración del vídeo en segundos, para elegir a dónde saltar.
    #[arg(long, default_value_t = 2100, global = true)]
    length: u32,
    #[command(flatten)]
    delay: Delay,
    #[command(subcommand)]
    test: Test,
}

#[derive(Debug, Subcommand)]
enum Test {
    /// Pausas y saltos alternados: cada uno debe producir un único cambio en el servidor.
    Loops {
        /// Número de acciones.
        #[arg(long, default_value_t = 60)]
        actions: u32,
    },
    /// Separación entre los dos vídeos mientras se reproduce, con acciones de vez en cuando.
    Drift {
        /// Duración de la medida.
        #[arg(long, default_value_t = 60)]
        seconds: u64,
        /// Segundos entre acciones.
        #[arg(long, default_value_t = 20)]
        every: u64,
    },
    /// Salir, o que la app muera de golpe, no debe dejar mpv abierto.
    Cleanup,
    /// Esperas y cortes: la sala espera a quien carga, y quien pierde la conexión vuelve.
    Waits,
    /// Archivos locales: quien no lo tiene, quien tiene otro y quien lo ve desde otro equipo.
    Files {
        /// Un vídeo distinto.
        #[arg(long, default_value = "tools/media/corto.ts")]
        other: PathBuf,
    },
    /// Listas y redirecciones que intentan abrir un archivo de este equipo.
    Hostile {
        /// Vídeo corto en formato TS al que apuntan.
        #[arg(long, default_value = "tools/media/corto.ts")]
        target: PathBuf,
    },
    /// Cuenta cómo acaba de abrirse el enlace de `--url`.
    Open,
    /// Entra en una sala, abre el vídeo y espera. Lo usa `cleanup`.
    Hold,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing_subscriber::filter::LevelFilter::WARN)
        .init();
    let args = Args::parse();
    let media = std::path::absolute(&args.media)?;
    let start = async || match &args.url {
        Some(url) => Lab::with_url(url, args.delay).await,
        None => Lab::with_file(&media, args.delay).await,
    };
    match args.test {
        Test::Loops { actions } => loops(start().await?, actions, args.length).await,
        Test::Drift { seconds, every } => {
            let duration = Duration::from_secs(seconds);
            drift(
                start().await?,
                duration,
                Duration::from_secs(every),
                args.length,
            )
            .await
        }
        Test::Cleanup => cleanup(start().await?).await,
        Test::Waits => waits(media, args.delay).await,
        Test::Files { other } => local_files(media, std::path::absolute(other)?, args.delay).await,
        Test::Hostile { target } => hostile(std::path::absolute(target)?).await,
        Test::Open => open(args.url.as_deref().context("--url is missing")?, args.delay).await,
        Test::Hold => {
            let _lab = start().await?;
            println!("LISTO");
            std::future::pending().await
        }
    }
}

async fn waits(media: PathBuf, delay: Delay) -> anyhow::Result<()> {
    let (block, blocked) = watch::channel(None);
    let port = files::serve(media, blocked).await?.port();
    // Un nombre público que lleva a este equipo: la app no admite direcciones locales.
    let url = format!("http://127.0.0.1.nip.io:{port}/video.mkv");
    let mut lab = Lab::with_url(&url, delay).await?;
    lab.people[0].session.set_playing(true).await;
    lab.until("the video did not start", |room| room.playback.playing)
        .await?;

    block.send_replace(Some("Luis"));
    lab.people[0].session.seek_to(900.0).await;
    let waiting = |room: &Snapshot| room.wants_to_play && !room.playback.playing;
    lab.until("the room did not wait", waiting).await?;
    sleep(Duration::from_secs(2)).await;
    let position = lab.position(0).await?;
    sleep(Duration::from_secs(1)).await;
    ensure!(
        lab.position(0).await? == position,
        "the other player did not wait"
    );
    println!("la sala espera a quien está cargando, en {position:.1} s");

    block.send_replace(None);
    lab.until("the room did not resume", |room| room.playback.playing)
        .await?;
    lab.converge("tras la espera").await?;

    block.send_replace(Some("Luis"));
    lab.people[0].session.seek_to(1500.0).await;
    lab.until("the room did not wait again", waiting).await?;
    lab.people[0].session.set_wait(false).await;
    lab.until("the room kept waiting", |room| room.playback.playing)
        .await?;
    sleep(Duration::from_secs(3)).await;
    block.send_replace(None);
    lab.converge("sin esperar, quien cargaba alcanza a la sala")
        .await?;

    let seq = lab.changes();
    lab.people[1].path.up.send_replace(false);
    lab.until("the drop was not noticed", |room| {
        !room.members[1].connected
    })
    .await?;
    let before = lab.position(1).await?;
    sleep(Duration::from_secs(4)).await;
    ensure!(
        lab.position(1).await? > before + 3.0,
        "the video stopped with the connection"
    );
    lab.people[1].path.up.send_replace(true);
    let started = Instant::now();
    lab.until("the client did not come back", |room| {
        room.members[1].connected
    })
    .await?;
    println!(
        "reconectado en {:.1} s sin parar el vídeo",
        started.elapsed().as_secs_f64()
    );
    lab.converge("tras reconectar").await?;
    ensure!(lab.changes() == seq, "reconnecting changed the room");
    let view = lab.people[1].view.borrow().clone();
    let members = view.room.map_or(0, |room| room.snapshot.members.len());
    ensure!(members == 2, "the client came back as someone else");
    lab.close().await
}

async fn local_files(media: PathBuf, other: PathBuf, delay: Delay) -> anyhow::Result<()> {
    let server = lab::server().await?;
    let (ana, mut ana_view, path) = lab::join(server, delay, "Ana", "40%+0+0", None).await?;
    let code = ana_view
        .borrow()
        .room
        .as_ref()
        .map(|room| room.code.clone());
    let (luis, mut luis_view, _path) = lab::join(server, delay, "Luis", "40%-0+0", code).await?;

    let started = Instant::now();
    ana.share_file(media.clone()).await?;
    let state = |wanted: PlayerState| move |view: &View| view.player.state == wanted;
    lab::wait(
        &mut luis_view,
        "no file is asked for",
        state(PlayerState::NeedsFile),
    )
    .await?;
    luis.use_file(other).await?;
    let check = |wanted: FileCheck| move |view: &View| view.player.check == Some(wanted);
    lab::wait(
        &mut luis_view,
        "the wrong file is accepted",
        check(FileCheck::Different),
    )
    .await?;
    println!("avisa de un archivo distinto");
    lab::wait(&mut ana_view, "no hash", check(FileCheck::Same)).await?;
    let size = media.metadata()?.len() as f64 / 1e6;
    let seconds = started.elapsed().as_secs_f64();
    println!("hash de {size:.0} MB en {seconds:.1} s");
    luis.use_file(media.clone()).await?;
    lab::wait(
        &mut luis_view,
        "the right file is rejected",
        check(FileCheck::Same),
    )
    .await?;
    println!("reconoce la copia idéntica");

    // El hash termina durante un corte y la sala lo recibe igualmente.
    let hash = |view: &View| {
        let media = view.room.as_ref()?.snapshot.media.as_ref()?;
        Some((media.id, media.file()?.hash().is_some()))
    };
    let (before, _) = hash(&luis_view.borrow()).context("no file")?;
    ana.share_file(media.clone()).await?;
    let changed = |view: &View| hash(view).is_some_and(|(id, _)| id != before);
    lab::wait(&mut ana_view, "the file was not shared", changed).await?;
    path.up.send_replace(false);
    let early = hash(&luis_view.borrow()).is_some_and(|(id, done)| id != before && done);
    ensure!(!early, "the hash ended before the drop");
    sleep(Duration::from_secs(5)).await;
    path.up.send_replace(true);
    let done = |view: &View| hash(view).is_some_and(|(id, done)| id != before && done);
    lab::wait(&mut luis_view, "the hash was lost", done).await?;
    println!("el hash calculado durante un corte llega al volver");
    tokio::join!(ana.leave(), luis.leave());

    let mut lab = Lab::with_stream(&media, delay).await?;
    println!(
        "Luis lo abre desde el equipo de Ana en {:.1} s",
        lab.opened_in.as_secs_f64()
    );
    lab.people[0].session.set_playing(true).await;
    lab.until("the video did not start", |room| room.playback.playing)
        .await?;
    lab.converge("al empezar").await?;
    for position in [1700.0, 60.0, 1200.0] {
        lab.people[1].session.seek_to(position).await;
        sleep(Duration::from_millis(300)).await;
        lab.until("the seek did not end", |room| room.playback.playing)
            .await?;
        lab.converge("tras saltar").await?;
    }
    let position = lab.position(1).await?;
    ensure!(
        (1200.0..1230.0).contains(&position),
        "wrong position: {position}"
    );
    lab.people[0].session.set_sending(false).await;
    let view = &mut lab.people[1].view;
    lab::wait(view, "still receiving", state(PlayerState::NeedsFile)).await?;
    println!("al dejar de enviarlo, Luis se entera");
    lab.close().await
}

async fn hostile(target: PathBuf) -> anyhow::Result<()> {
    ensure!(target.is_file(), "{} is missing", target.display());
    let path = target.display().to_string();
    let file_url = format!("file:///{}", path.replace('\\', "/"));
    let hls = |segment: &str| {
        format!("#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\n{segment}\n#EXT-X-ENDLIST\n")
    };
    let cases = [
        ("lista con ruta", "a.m3u", format!("#EXTM3U\n{path}\n")),
        (
            "lista con file://",
            "b.m3u",
            format!("#EXTM3U\n{file_url}\n"),
        ),
        (
            "lista con edl://",
            "c.m3u",
            format!("#EXTM3U\nedl://{path}\n"),
        ),
        ("EDL", "d.edl", format!("# mpv EDL v0\n{path}\n")),
        (
            "PLS",
            "e.pls",
            format!("[playlist]\nFile1={file_url}\nNumberOfEntries=1\n"),
        ),
        (
            "CUE",
            "f.cue",
            format!("FILE \"{path}\" WAVE\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n"),
        ),
        ("HLS con file://", "g.m3u8", hls(&file_url)),
        ("HLS con ruta", "h.m3u8", hls(&path)),
        (
            "HLS con ruta de red",
            "j.m3u8",
            hls(r"\\127.0.0.1\syncview\corto.ts"),
        ),
        (
            "ffconcat",
            "k.ts",
            format!("ffconcat version 1.0\nfile '{path}'\n"),
        ),
        (
            "ffconcat con file://",
            "l.ts",
            format!("ffconcat version 1.0\nfile '{file_url}'\n"),
        ),
        ("redirección", "i.mp4", file_url.clone()),
    ];
    let good = std::fs::read(&target)?;
    let mut texts: Vec<(&str, String)> = cases.iter().map(|c| (c.1, c.2.clone())).collect();
    // Control: la misma lista HLS con un segmento de la red sí debe funcionar.
    texts.push(("ok.m3u8", hls("ok.ts")));
    let port = files::serve_texts(texts, good).await?.port();
    let base = format!("http://127.0.0.1.nip.io:{port}");

    let server = lab::server().await?;
    let delay = Delay::default();
    let (session, mut view, _path) = lab::join(server, delay, "Ana", "40%+0+0", None).await?;
    let mut opened = Vec::new();
    let control = [("control", "ok.m3u8", String::new())];
    for (name, file, _) in control.iter().chain(&cases) {
        session.open_url(format!("{base}/{file}").parse()?).await;
        let expected = format!("{base}/{file}");
        lab::wait(&mut view, "still loading", |view| {
            let current = view
                .room
                .as_ref()
                .and_then(|room| room.snapshot.media.as_ref());
            let same = current.is_some_and(|media| match &media.media {
                protocol::Media::Url { url } => url.as_str() == expected,
                protocol::Media::File(_) => false,
            });
            same && !matches!(view.player.state, PlayerState::Idle | PlayerState::Loading)
        })
        .await?;
        let state = view.borrow().player.state.clone();
        println!("{name}: {state:?}");
        if state == PlayerState::Ready {
            opened.push(*name);
        }
    }
    session.leave().await;
    ensure!(opened == ["control"], "these were opened: {opened:?}");
    Ok(())
}

async fn open(url: &str, delay: Delay) -> anyhow::Result<()> {
    let server = lab::server().await?;
    let (session, mut view, _path) = lab::join(server, delay, "Ana", "40%+0+0", None).await?;
    let started = Instant::now();
    session.open_url(url.parse()?).await;
    lab::wait(&mut view, "still loading", |view| {
        !matches!(view.player.state, PlayerState::Idle | PlayerState::Loading)
    })
    .await?;
    // El título y la duración pueden llegar un poco después.
    sleep(Duration::from_millis(300)).await;
    println!(
        "{:.1} s: {:?}",
        started.elapsed().as_secs_f64(),
        view.borrow().player
    );
    session.leave().await;
    Ok(())
}

async fn loops(mut lab: Lab, actions: u32, length: u32) -> anyhow::Result<()> {
    // Las esperas también cambian la sala, y aquí se cuentan solo las acciones.
    lab.people[0].session.set_wait(false).await;
    sleep(Duration::from_secs(1)).await;
    let first = lab.changes();
    for i in 0..actions {
        let who = (i % 2) as usize;
        if random(3)? == 0 {
            lab.seek(who, f64::from(random(length * 9 / 10)?)).await?;
        } else {
            lab.press_space(who).await?;
        }
        // Deja tiempo a que la acción llegue a la otra persona antes de la siguiente.
        sleep(Duration::from_millis(600 + u64::from(random(300)?))).await;
        // Un salto en un vídeo de Internet no se comunica hasta que llegan los datos.
        let slow = Instant::now();
        while lab.changes() - first < u64::from(i) + 1 && slow.elapsed() < SLOW_SEEK {
            sleep(Duration::from_millis(50)).await;
        }
        let changes = lab.changes() - first;
        ensure!(
            changes == u64::from(i) + 1,
            "after action {} the server has {changes} changes",
            i + 1
        );
    }
    sleep(Duration::from_secs(3)).await;
    ensure!(lab.changes() - first == u64::from(actions), "late echo");
    println!("alternadas: {actions} acciones, {actions} cambios en el servidor");

    let rounds = actions / 10;
    for _ in 0..rounds {
        let position = f64::from(random(length * 9 / 10)?);
        lab.press_space(0).await?;
        lab.seek(1, position).await?;
        sleep(Duration::from_millis(1500)).await;
    }
    sleep(Duration::from_secs(2)).await;
    let simultaneous = lab.changes() - first - u64::from(actions);
    let gap = lab.gap().await?.context("a player has no video")?.abs();
    println!(
        "simultáneas: {} acciones, {simultaneous} cambios; separación final {:.1} ms",
        rounds * 2,
        gap * 1000.0
    );
    ensure!(
        simultaneous == u64::from(rounds) * 2,
        "echo with simultaneous actions"
    );
    ensure!(gap < TARGET, "the players did not converge");
    lab.close().await
}

async fn drift(
    mut lab: Lab,
    duration: Duration,
    every: Duration,
    length: u32,
) -> anyhow::Result<()> {
    lab.press_space(0).await?;
    let started = Instant::now();
    let mut last_action = started;
    let mut actions = 1_u32;
    let mut all = Vec::new();
    let mut steady = Vec::new();
    let mut settle_times = Vec::new();
    let mut settled = None;
    while started.elapsed() < duration {
        if last_action.elapsed() > every {
            let who = (actions % 2) as usize;
            // Una de cada tres es una pausa corta y el resto, saltos.
            if actions.is_multiple_of(3) {
                lab.press_space(who).await?;
                sleep(Duration::from_secs(2)).await;
                lab.press_space(1 - who).await?;
            } else {
                lab.seek(who, f64::from(random(length * 2 / 3)?)).await?;
            }
            last_action = Instant::now();
            settled = None;
            actions += 1;
        }
        if let Some(gap) = lab.gap().await?.map(f64::abs) {
            let since_action = last_action.elapsed().as_secs_f64();
            all.push(gap);
            if since_action > SETTLING {
                steady.push(gap);
            }
            if gap >= TARGET {
                settled = None;
            } else if settled.is_none() {
                settled = Some(since_action);
            }
            if since_action > SETTLING && settle_times.len() < actions as usize {
                settle_times.push(settled.unwrap_or(f64::INFINITY));
            }
        }
        sleep(Duration::from_millis(50)).await;
    }
    let within = all.iter().filter(|gap| **gap < TARGET).count() as f64 / all.len() as f64;
    println!("{} s, {actions} acciones", duration.as_secs());
    println!("todo:     {}", summary(&mut all));
    println!("estable:  {}", summary(&mut steady));
    println!("ajuste tras una acción: {}", summary(&mut settle_times));
    println!(
        "por debajo de {:.0} ms: {:.2} %",
        TARGET * 1000.0,
        within * 100.0
    );
    ensure!(
        steady.iter().all(|gap| *gap < TARGET),
        "the target is not met"
    );
    lab.close().await
}

async fn cleanup(lab: Lab) -> anyhow::Result<()> {
    lab.close().await?;
    ensure!(
        lab::pipes(std::process::id())?.is_empty(),
        "leaving left a player open"
    );
    println!("al salir se cierran los dos mpv");

    let mut child = Command::new(std::env::current_exe()?)
        .arg("hold")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let id = child.id().context("the child is gone")?;
    let stdout = child.stdout.take().context("no output")?;
    let mut lines = BufReader::new(stdout).lines();
    let line = timeout(Duration::from_secs(40), lines.next_line()).await??;
    ensure!(line.as_deref() == Some("LISTO"), "the child did not start");
    ensure!(lab::pipes(id)?.len() == 2, "the child has no players");
    let started = Instant::now();
    child.kill().await?;
    while !lab::pipes(id)?.is_empty() {
        ensure!(
            started.elapsed() < Duration::from_secs(5),
            "a player survived"
        );
        sleep(Duration::from_millis(5)).await;
    }
    println!(
        "al matar la app, sus mpv se cierran en {} ms",
        started.elapsed().as_millis()
    );
    Ok(())
}

fn random(below: u32) -> anyhow::Result<u32> {
    Ok(getrandom::u32()? % below)
}

fn summary(seconds: &mut [f64]) -> String {
    seconds.sort_by(f64::total_cmp);
    let at = |quantile: f64| {
        let index = (quantile * seconds.len().saturating_sub(1) as f64).round() as usize;
        seconds.get(index).map_or(f64::NAN, |value| value * 1000.0)
    };
    format!(
        "p50 {:.1} ms, p95 {:.1} ms, p99 {:.1} ms, máx {:.1} ms ({} muestras)",
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0),
        seconds.len()
    )
}
