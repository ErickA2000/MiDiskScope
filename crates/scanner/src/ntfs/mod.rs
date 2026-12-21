//! Escaneo rápido de un volumen NTFS leyendo su MFT (PLANIFICACION.md, Fase 7).
//!
//! En vez de abrir cada carpeta, lee de una vez la tabla de archivos del volumen. Solo sirve
//! para escanear una unidad entera (`C:\`) y necesita permisos de administrador para abrirla;
//! si no se puede, [`crate::scan`] hace el recorrido normal. El lector es independiente del
//! sistema: los tests lo prueban con una imagen NTFS fabricada.

mod build;
mod record;
mod volume;

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flume::Sender;
use midiskscope_core::CancelToken;

use crate::scan::{Outcome, ScanEvent, ScanOptions, ScanProgress};
use crate::tree::SharedTree;

/// Por qué no se pudo leer la MFT.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    /// Abrir el volumen exige ser administrador: toca el recorrido normal.
    NoPermission,
    /// No es NTFS o la MFT no se entiende: toca el recorrido normal.
    Unsupported(String),
}

/// El dispositivo del volumen si `root` es la raíz de una unidad (`C:\` → `\\.\C:`).
#[cfg(windows)]
pub fn device_for(root: &Path) -> Option<PathBuf> {
    use std::path::{Component, Prefix};
    let mut components = root.components();
    let letter = match components.next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
            _ => return None,
        },
        _ => return None,
    };
    let is_root = components.next() == Some(Component::RootDir) && components.next().is_none();
    is_root.then(|| PathBuf::from(format!(r"\\.\{}:", char::from(letter))))
}

/// Fuera de Windows no hay MFT que leer.
#[cfg(not(windows))]
pub fn device_for(_: &Path) -> Option<PathBuf> {
    None
}

/// Escanea leyendo la MFT de `device`. `tree` no se toca hasta tener la MFT entera, así que
/// tras un `Err` se puede hacer el recorrido normal.
pub(crate) fn scan(
    tree: &SharedTree,
    device: &Path,
    options: &ScanOptions,
    cancel: &CancelToken,
    events: &Sender<ScanEvent>,
) -> Result<Outcome, Failure> {
    let started = Instant::now();
    let mut file = File::open(device).map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied => Failure::NoPermission,
        _ => Failure::Unsupported(e.to_string()),
    })?;
    let mut progress = |records| {
        let progress = ScanProgress {
            files: records,
            elapsed: started.elapsed(),
            ..ScanProgress::default()
        };
        let _ = events.send(ScanEvent::Progress(progress));
    };
    let table = match volume::read_mft(&mut file, cancel, &mut progress) {
        Ok(table) => table,
        Err(Failure::Cancelled) => return Ok(Outcome::Cancelled),
        Err(failure) => return Err(failure),
    };
    let complete = build::build(&mut tree.write(), &table, options, cancel);
    tracing::info!(records = table.entries.len(), ?started, "MFT leída");
    Ok(if complete {
        Outcome::Completed
    } else {
        Outcome::Cancelled
    })
}

#[cfg(test)]
mod image;
#[cfg(test)]
mod tests;
