//! Archivos duplicados (MEJORAS E1) sobre el árbol ya escaneado: se agrupan por tamaño y solo
//! de los candidatos se calcula el hash, primero de los primeros KiB y luego del archivo entero.
//!
//! No borra nada: el borrado pasa por `midiskscope-cleaner`, y la interfaz conserva siempre al
//! menos una copia de cada grupo. Los hard links no son duplicados (son el mismo archivo) y un
//! archivo que cambia durante el cálculo se descarta.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use midiskscope_core::CancelToken;
use sha2::{Digest, Sha256};

use crate::metadata::FileInfo;
use crate::tree::{NodeKind, Tree};

/// Lo que se lee de cada archivo en la primera pasada.
const PARTIAL: u64 = 64 * 1024;

/// Un archivo de un grupo de duplicados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateFile {
    pub path: PathBuf,
    /// Segundos desde 1970: la del escaneo y, en los grupos, la que se leyó al calcular.
    pub modified: i64,
}

/// Archivos con el mismo contenido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateGroup {
    /// De cada uno.
    pub size: u64,
    /// Ordenados por ruta. Siempre dos o más.
    pub files: Vec<DuplicateFile>,
}

impl DuplicateGroup {
    /// Lo que se libera dejando una sola copia.
    pub fn reclaimable(&self) -> u64 {
        self.size * (self.files.len() as u64).saturating_sub(1)
    }
}

/// Archivos del mismo tamaño, candidatos a ser iguales.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidates {
    pub size: u64,
    pub files: Vec<DuplicateFile>,
}

/// Progreso del cálculo: archivos leídos de los candidatos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuplicateProgress {
    pub done: usize,
    pub total: usize,
}

/// Grupos de archivos del mismo tamaño (de `min_size` bytes o más; nunca vacíos). Rápido: solo
/// mira el árbol. Los hard links ya contados tienen tamaño 0 en el árbol y no entran.
pub fn candidates(tree: &Tree, min_size: u64) -> Vec<Candidates> {
    let mut by_size = HashMap::<u64, Vec<DuplicateFile>>::new();
    for (id, node) in tree.iter() {
        if node.kind == NodeKind::File && node.size > 0 && node.size >= min_size {
            by_size.entry(node.size).or_default().push(DuplicateFile {
                path: tree.path(id),
                modified: node.modified,
            });
        }
    }
    let mut groups: Vec<_> = by_size
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(size, files)| Candidates { size, files })
        .collect();
    groups.sort_unstable_by_key(|group| std::cmp::Reverse(group.size));
    groups
}

/// Calcula qué candidatos son iguales de verdad. Lee los archivos: puede tardar mucho, hay que
/// llamarlo fuera de la interfaz. `None` si se canceló. Los grupos salen de mayor a menor
/// espacio recuperable.
pub fn find_duplicates(
    candidates: Vec<Candidates>,
    cancel: &CancelToken,
    on_progress: &mut dyn FnMut(DuplicateProgress),
) -> Option<Vec<DuplicateGroup>> {
    let mut progress = DuplicateProgress {
        done: 0,
        total: candidates.iter().map(|group| group.files.len()).sum(),
    };
    let mut groups = Vec::new();
    for Candidates { size, files } in candidates {
        let read = files.len();
        let mut partial = HashMap::<[u8; 32], Vec<DuplicateFile>>::new();
        let mut seen = HashSet::new();
        for mut file in files {
            if cancel.is_cancelled() {
                return None;
            }
            // La fecha de ahora, la del disco: con ella se ve si cambia mientras se lee.
            let Some((modified, identity)) = current(&file.path, size) else {
                continue;
            };
            file.modified = modified;
            // El mismo archivo con otro nombre (hard link) no es un duplicado.
            if identity.is_some_and(|identity| !seen.insert(identity)) {
                continue;
            }
            if let Ok(hash) = hash(&file.path, Some(PARTIAL)) {
                partial.entry(hash).or_default().push(file);
            }
        }
        for (_, same_start) in partial.into_iter().filter(|(_, f)| f.len() > 1) {
            let same = if size <= PARTIAL {
                vec![same_start]
            } else {
                full_groups(same_start, size, cancel)?
            };
            for mut files in same.into_iter().filter(|files| files.len() > 1) {
                files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
                groups.push(DuplicateGroup { size, files });
            }
        }
        progress.done += read;
        on_progress(progress);
    }
    groups.sort_unstable_by(|a, b| {
        (b.reclaimable().cmp(&a.reclaimable())).then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
    Some(groups)
}

/// Agrupa por el hash del archivo entero. Descarta los que cambiaron mientras se leían (otro
/// tamaño u otra fecha que en la primera pasada).
fn full_groups(
    files: Vec<DuplicateFile>,
    size: u64,
    cancel: &CancelToken,
) -> Option<Vec<Vec<DuplicateFile>>> {
    let mut full = HashMap::<[u8; 32], Vec<DuplicateFile>>::new();
    for file in files {
        if cancel.is_cancelled() {
            return None;
        }
        let Ok(hash) = hash(&file.path, None) else {
            continue;
        };
        let now = current(&file.path, size);
        if now.is_some_and(|(modified, _)| modified == file.modified) {
            full.entry(hash).or_default().push(file);
        }
    }
    Some(full.into_values().collect())
}

/// Fecha del archivo e identidad si tiene más de un nombre (hard link). `None` si ya no es un
/// archivo normal de `size` bytes.
fn current(path: &Path, size: u64) -> Option<(i64, Option<(u64, u64)>)> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let info = FileInfo::new(path, &metadata);
    (info.size == size).then_some((info.modified, info.hard_link))
}

/// SHA-256 de los primeros `limit` bytes, o de todo el archivo.
fn hash(path: &Path, limit: Option<u64>) -> io::Result<[u8; 32]> {
    let file = File::open(path)?;
    let mut reader: Box<dyn Read> = match limit {
        Some(limit) => Box::new(file.take(limit)),
        None => Box::new(file),
    };
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}
