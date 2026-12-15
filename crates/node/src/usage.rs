//! Lo que ocupa una carpeta y lo que se liberaría al borrarla, con los enlaces duros.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::path::Path;

use midiskscope_core::CancelToken;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Espacio en disco, cada archivo una sola vez aunque tenga varios nombres dentro.
    pub size: u64,
    /// Lo que se libera al borrar la carpeta: un archivo con nombres fuera de ella (el store de
    /// pnpm) sigue ocupando espacio.
    pub freeable: u64,
}

/// Un archivo con más de un nombre: cuántos hay en total y cuántos se han visto dentro.
struct Linked {
    disk: u64,
    links: u64,
    seen: u64,
}

/// Mide `path` sin seguir enlaces simbólicos. Lo que no se puede leer no cuenta.
pub fn measure(path: &Path, cancel: &CancelToken) -> Usage {
    let mut usage = Usage::default();
    let mut linked: HashMap<(u64, u64), Linked> = HashMap::new();
    let mut pending = vec![path.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if cancel.is_cancelled() {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                pending.push(entry.path());
            }
            let file = FileUsage::new(&entry.path(), &metadata);
            match file.link {
                Some((id, links)) => {
                    let entry = linked.entry(id).or_insert(Linked {
                        disk: file.disk,
                        links,
                        seen: 0,
                    });
                    entry.seen += 1;
                }
                None => {
                    usage.size += file.disk;
                    usage.freeable += file.disk;
                }
            }
        }
    }
    for file in linked.values() {
        usage.size += file.disk;
        if file.seen >= file.links {
            usage.freeable += file.disk;
        }
    }
    usage
}

/// Espacio en disco de una entrada y, si tiene varios nombres, su identidad y cuántos son.
struct FileUsage {
    disk: u64,
    link: Option<((u64, u64), u64)>,
}

impl FileUsage {
    #[cfg(unix)]
    fn new(_: &Path, metadata: &Metadata) -> Self {
        use std::os::unix::fs::MetadataExt as _;
        let link = (!metadata.is_dir() && metadata.nlink() > 1)
            .then(|| ((metadata.dev(), metadata.ino()), metadata.nlink()));
        Self {
            disk: metadata.blocks() * 512,
            link,
        }
    }

    #[cfg(windows)]
    fn new(path: &Path, metadata: &Metadata) -> Self {
        if !metadata.is_file() || metadata.len() == 0 {
            return Self {
                disk: 0,
                link: None,
            };
        }
        let disk = filesize::file_real_size(path).unwrap_or(metadata.len());
        // En Windows no hay otra forma estable de conocer los enlaces duros que abrir el archivo.
        let link = winapi_util::Handle::from_path_any(path)
            .and_then(|handle| winapi_util::file::information(&handle))
            .ok()
            .filter(|info| info.number_of_links() > 1)
            .map(|info| {
                (
                    (info.volume_serial_number(), info.file_index()),
                    info.number_of_links(),
                )
            });
        Self { disk, link }
    }

    #[cfg(not(any(unix, windows)))]
    fn new(_: &Path, metadata: &Metadata) -> Self {
        Self {
            disk: if metadata.is_dir() { 0 } else { metadata.len() },
            link: None,
        }
    }
}
