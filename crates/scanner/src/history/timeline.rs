//! Evolución de una carpeta (MEJORAS E8): el total de cada escaneo completo, con un tope de
//! puntos. Solo hay puntos de escaneos que lanza el usuario: no se vigila nada en segundo plano
//! (DISENO.md §11). La comparación detallada sigue usando la última [`Snapshot`].
//!
//! [`Snapshot`]: super::Snapshot

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::root_hash;

/// Cambia si cambia el formato; los archivos de otra versión se ignoran.
const VERSION: u32 = 1;

/// El total de un escaneo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryPoint {
    /// Fin del escaneo, en segundos desde la época Unix.
    pub taken_at: i64,
    pub size: u64,
    pub files: u64,
}

/// Los totales de los escaneos de una carpeta, del más antiguo al más reciente.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeline {
    version: u32,
    pub root: String,
    pub points: Vec<HistoryPoint>,
}

impl Timeline {
    /// Puntos que se guardan como mucho: al pasar, se olvidan los más antiguos.
    pub const MAX_POINTS: usize = 100;

    pub fn new(root: &Path) -> Self {
        Self {
            version: VERSION,
            root: root.to_string_lossy().into_owned(),
            points: Vec::new(),
        }
    }

    /// La de `root` guardada en `dir`, o una vacía si no hay o es de otra versión.
    pub fn load(dir: &Path, root: &Path) -> io::Result<Self> {
        let file = match File::open(file_for(dir, root)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::new(root)),
            Err(error) => return Err(error),
        };
        let stored: Self = serde_json::from_reader(BufReader::new(file))?;
        if stored.version != VERSION || stored.root != root.to_string_lossy() {
            return Ok(Self::new(root));
        }
        Ok(stored)
    }

    /// Añade un punto en su sitio por fecha (sustituye al de la misma fecha) y respeta el tope.
    pub fn push(&mut self, point: HistoryPoint) {
        self.points.retain(|p| p.taken_at != point.taken_at);
        let at = self.points.partition_point(|p| p.taken_at < point.taken_at);
        self.points.insert(at, point);
        let extra = self.points.len().saturating_sub(Self::MAX_POINTS);
        self.points.drain(..extra);
    }

    /// Guarda en `dir`, sustituyendo la anterior de la misma carpeta.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = file_for(dir, Path::new(&self.root));
        let temporary = path.with_extension("tmp");
        let mut writer = BufWriter::new(File::create(&temporary)?);
        serde_json::to_writer(&mut writer, self)?;
        writer.flush()?;
        // Renombrar es atómico: nunca queda un archivo a medias.
        fs::rename(&temporary, &path)
    }
}

fn file_for(dir: &Path, root: &Path) -> PathBuf {
    dir.join(format!("{}.timeline.json", root_hash(root)))
}
