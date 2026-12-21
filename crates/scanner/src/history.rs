//! Historial: lo esencial de un escaneo, guardado comprimido para compararlo con el siguiente,
//! y la evolución del total de cada carpeta (ver [`Timeline`]).
//!
//! Solo se guardan las carpetas de al menos [`Snapshot::MIN_SIZE`] (hasta [`Snapshot::MAX_DIRS`]),
//! así el archivo ocupa poco aunque el árbol tenga millones de nodos. Una carpeta que no está en
//! la instantánea ocupaba menos de ese tamaño o no existía.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write as _};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};

use crate::{NodeId, Tree};

mod timeline;

pub use timeline::{HistoryPoint, Timeline};

/// Cambia si cambia el formato; las instantáneas de otra versión se ignoran.
const VERSION: u32 = 1;

/// Tamaños de las carpetas de un escaneo terminado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Carpeta escaneada, como texto.
    pub root: String,
    /// Fin del escaneo, en segundos desde la época Unix.
    pub taken_at: i64,
    pub size: u64,
    pub files: u64,
    /// Ruta relativa a la raíz con `/` (la raíz es `""`) → tamaño.
    dirs: HashMap<String, u64>,
}

/// Formato del archivo.
#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    root: String,
    taken_at: i64,
    size: u64,
    files: u64,
    dirs: Vec<(String, u64)>,
}

impl Snapshot {
    /// Tamaño mínimo de una carpeta para guardarla.
    pub const MIN_SIZE: u64 = 1024 * 1024;
    /// Máximo de carpetas guardadas: las más grandes.
    pub const MAX_DIRS: usize = 50_000;

    pub fn from_tree(tree: &Tree, taken_at: i64) -> Self {
        let mut dirs: Vec<_> = tree
            .iter()
            .filter(|(_, node)| node.is_dir() && node.size >= Self::MIN_SIZE)
            .map(|(id, node)| (id, node.size))
            .collect();
        // La raíz siempre, aunque ocupe poco.
        if !dirs.iter().any(|(id, _)| *id == NodeId::ROOT) {
            dirs.push((NodeId::ROOT, tree.node(NodeId::ROOT).size));
        }
        dirs.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        dirs.truncate(Self::MAX_DIRS);
        let root = tree.node(NodeId::ROOT);
        Self {
            root: tree.root().to_string_lossy().into_owned(),
            taken_at,
            size: root.size,
            files: root.files.into(),
            dirs: dirs
                .into_iter()
                .map(|(id, size)| (relative_path(tree, id), size))
                .collect(),
        }
    }

    /// Tamaño que tenía la carpeta `relative` (ver [`relative_path`]), si se guardó.
    pub fn size_of(&self, relative: &str) -> Option<u64> {
        self.dirs.get(relative).copied()
    }

    pub fn dir_count(&self) -> usize {
        self.dirs.len()
    }

    /// Guarda la instantánea en `dir`, sustituyendo la anterior de la misma carpeta.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = file_for(dir, Path::new(&self.root));
        let temporary = path.with_extension("tmp");
        let mut dirs: Vec<_> = self.dirs.iter().map(|(p, s)| (p.clone(), *s)).collect();
        dirs.sort_unstable();
        let stored = Stored {
            version: VERSION,
            root: self.root.clone(),
            taken_at: self.taken_at,
            size: self.size,
            files: self.files,
            dirs,
        };
        let mut encoder = GzEncoder::new(
            BufWriter::new(File::create(&temporary)?),
            Compression::default(),
        );
        serde_json::to_writer(&mut encoder, &stored)?;
        encoder.finish()?.flush()?;
        // Renombrar es atómico: nunca queda un archivo a medias.
        fs::rename(&temporary, &path)
    }

    /// Última instantánea guardada en `dir` para la carpeta `root`. `Ok(None)` si no hay
    /// ninguna o es de otra versión del formato.
    pub fn load(dir: &Path, root: &Path) -> io::Result<Option<Self>> {
        let file = match File::open(file_for(dir, root)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let stored: Stored = serde_json::from_reader(GzDecoder::new(BufReader::new(file)))?;
        if stored.version != VERSION || stored.root != root.to_string_lossy() {
            return Ok(None);
        }
        Ok(Some(Self {
            root: stored.root,
            taken_at: stored.taken_at,
            size: stored.size,
            files: stored.files,
            dirs: stored.dirs.into_iter().collect(),
        }))
    }
}

/// Borra todo el historial guardado en `dir`.
pub fn clear_history(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Ruta de `id` relativa a la raíz, con `/` como separador en todos los sistemas.
pub fn relative_path(tree: &Tree, id: NodeId) -> String {
    let mut names: Vec<_> = tree.ancestors(id).collect();
    names.pop(); // la raíz
    names
        .into_iter()
        .rev()
        .map(|id| tree.name(id).to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Archivo de la instantánea de `root`: un hash estable de la ruta.
fn file_for(dir: &Path, root: &Path) -> PathBuf {
    dir.join(format!("{}.json.gz", root_hash(root)))
}

/// Hash estable de la ruta, en hexadecimal: nombra los archivos de una carpeta.
fn root_hash(root: &Path) -> String {
    // FNV-1a: el hash de la biblioteca estándar puede cambiar entre versiones de Rust.
    let hash = root
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

/// Cambio de tamaño de una carpeta entre dos escaneos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Relativa a la raíz, con `/`.
    pub path: String,
    pub before: u64,
    pub after: u64,
}

impl Change {
    pub fn delta(&self) -> i64 {
        self.after as i64 - self.before as i64
    }
}

/// Diferencias entre el escaneo anterior y el actual de la misma carpeta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub previous_at: i64,
    pub before: u64,
    pub after: u64,
    /// Las carpetas que más cambiaron, de mayor a menor cambio, sin repetir el mismo cambio
    /// en una carpeta y en las que la contienen.
    pub changes: Vec<Change>,
}

impl Comparison {
    /// Por debajo de este cambio una carpeta no se lista (es el error posible de la
    /// instantánea, que no guarda las carpetas pequeñas).
    pub const MIN_CHANGE: u64 = Snapshot::MIN_SIZE;

    pub fn new(previous: &Snapshot, current: &Snapshot, limit: usize) -> Self {
        let paths = previous.dirs.keys().chain(current.dirs.keys());
        let mut changes: Vec<Change> = paths
            .filter(|path| !path.is_empty())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .map(|path| Change {
                path: path.clone(),
                before: previous.size_of(path).unwrap_or(0),
                after: current.size_of(path).unwrap_or(0),
            })
            .filter(|change| change.delta().unsigned_abs() >= Self::MIN_CHANGE)
            .collect();
        changes.sort_unstable_by(|a, b| {
            b.delta()
                .unsigned_abs()
                .cmp(&a.delta().unsigned_abs())
                .then_with(|| a.path.cmp(&b.path))
        });

        let mut picked: Vec<Change> = Vec::new();
        for change in changes {
            let related = picked
                .iter()
                .position(|p| is_inside(&change.path, &p.path) || is_inside(&p.path, &change.path));
            match related {
                // Si una subcarpeta explica casi todo el cambio, se muestra ella, que es más
                // precisa.
                Some(index)
                    if is_inside(&change.path, &picked[index].path)
                        && explains(&change, &picked[index]) =>
                {
                    picked[index] = change;
                }
                Some(_) => {}
                None if picked.len() < limit => picked.push(change),
                None => {}
            }
        }
        Self {
            previous_at: previous.taken_at,
            before: previous.size,
            after: current.size,
            changes: picked,
        }
    }

    pub fn delta(&self) -> i64 {
        self.after as i64 - self.before as i64
    }
}

/// `path` está dentro de `ancestor` (y no es la misma).
fn is_inside(path: &str, ancestor: &str) -> bool {
    path.strip_prefix(ancestor)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// El cambio de `inner` es del mismo signo y al menos el 80 % del de `outer`.
fn explains(inner: &Change, outer: &Change) -> bool {
    let (inner, outer) = (inner.delta(), outer.delta());
    inner.signum() == outer.signum() && inner.unsigned_abs() * 5 >= outer.unsigned_abs() * 4
}

#[cfg(test)]
mod tests;
