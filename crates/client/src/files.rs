//! Comprobación de archivos locales.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use protocol::{FileCheck, FileInfo};
use tokio::sync::mpsc;

/// Suficiente para que el disco trabaje en secuencial sin gastar memoria.
const BUFFER: usize = 1024 * 1024;

/// Archivo de este equipo que corresponde al vídeo de la sala.
#[derive(Debug)]
pub(crate) struct LocalFile {
    pub(crate) path: PathBuf,
    size: u64,
    percent: u8,
    pub(crate) hash: Option<[u8; 32]>,
    cancelled: Arc<AtomicBool>,
}

/// Avance del cálculo de un hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HashEvent {
    Percent(u8),
    Done([u8; 32]),
}

impl Drop for LocalFile {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl LocalFile {
    /// Empieza a calcular el hash en segundo plano. El avance llega por `events`, que se
    /// cierra al terminar, también si falla la lectura.
    pub(crate) fn open(path: PathBuf) -> io::Result<(Self, mpsc::Receiver<HashEvent>)> {
        let file = File::open(&path)?;
        let size = file.metadata()?.len();
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, events) = mpsc::channel(8);
        let flag = Arc::clone(&cancelled);
        thread::Builder::new()
            .name("file hash".to_owned())
            .spawn(move || match hash(file, size, &flag, &sender) {
                Ok(Some(hash)) => {
                    let _ = sender.blocking_send(HashEvent::Done(hash));
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "could not read the whole file"),
            })?;
        let file = Self {
            path,
            size,
            percent: 0,
            hash: None,
            cancelled,
        };
        Ok((file, events))
    }

    pub(crate) fn update(&mut self, event: HashEvent) {
        match event {
            HashEvent::Percent(percent) => self.percent = percent,
            HashEvent::Done(hash) => {
                self.percent = 100;
                self.hash = Some(hash);
            }
        }
    }

    /// Compara esta copia con la de la sala.
    pub(crate) fn check(&self, shared: &FileInfo) -> FileCheck {
        if self.size != shared.size() {
            return FileCheck::Different;
        }
        match (&self.hash, shared.hash()) {
            (Some(mine), Some(theirs)) if mine == theirs => FileCheck::Same,
            (Some(_), Some(_)) => FileCheck::Different,
            _ => FileCheck::Checking {
                percent: self.percent,
            },
        }
    }
}

/// Describe un archivo para compartirlo. No incluye su ruta.
pub(crate) fn describe(path: &Path, source: Option<String>) -> io::Result<FileInfo> {
    let metadata = path.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    FileInfo::new(name.into_owned(), metadata.len(), None, source)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))
}

/// BLAKE3 del archivo, o `None` si se cancela.
fn hash(
    mut file: File,
    size: u64,
    cancelled: &AtomicBool,
    events: &mpsc::Sender<HashEvent>,
) -> io::Result<Option<[u8; 32]>> {
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0; BUFFER];
    let mut done: u64 = 0;
    let mut shown = 0;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let read = match file.read(&mut buffer) {
            Ok(0) => return Ok(Some(hasher.finalize().into())),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        hasher.update(&buffer[..read]);
        done += read as u64;
        // El 100 se reserva para cuando el hash está completo.
        let percent = (done.saturating_mul(100) / size.max(1)).min(99) as u8;
        if percent > shown {
            shown = percent;
            if events.blocking_send(HashEvent::Percent(percent)).is_err() {
                return Ok(None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, content: &[u8]) -> PathBuf {
        let name = format!("syncview-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    fn finish(path: &Path) -> LocalFile {
        let (mut file, mut events) = LocalFile::open(path.to_owned()).unwrap();
        while let Some(event) = events.blocking_recv() {
            file.update(event);
        }
        file
    }

    #[test]
    fn copies_are_compared_by_content() {
        let content = vec![7; 3 * BUFFER + 5];
        let mut changed = content.clone();
        changed[2 * BUFFER] ^= 1;
        let paths = [
            temp_file("a", &content),
            temp_file("b", &content),
            temp_file("c", &changed),
            temp_file("d", &content[1..]),
        ];
        let mut shared = describe(&paths[0], None).unwrap();
        let [owner, same, changed, shorter] = paths.each_ref().map(|path| finish(path));

        // Un tamaño distinto se detecta sin esperar a ningún hash.
        assert_eq!(shorter.check(&shared), FileCheck::Different);
        assert_eq!(same.check(&shared), FileCheck::Checking { percent: 100 });
        shared.set_hash(owner.hash.unwrap());
        assert_eq!(owner.check(&shared), FileCheck::Same);
        assert_eq!(same.check(&shared), FileCheck::Same);
        assert_eq!(changed.check(&shared), FileCheck::Different);
        assert_eq!(owner.hash.unwrap(), *blake3::hash(&content).as_bytes());

        for path in paths {
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn descriptions_never_include_the_folder() {
        let path = temp_file("privado.mkv", b"x");
        let info = describe(&path, None).unwrap();
        assert_eq!(info.name(), path.file_name().unwrap().to_str().unwrap());
        assert!(describe(&std::env::temp_dir(), None).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
