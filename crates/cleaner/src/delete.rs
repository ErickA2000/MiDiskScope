//! Borrado de elementos elegidos a mano: vista previa, rutas protegidas y ejecución.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use midiskscope_core::{CancelToken, ProtectedPaths};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteMode {
    ToTrash,
    /// No se puede deshacer.
    Permanent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanItem {
    pub path: PathBuf,
    pub size: u64,
}

/// Qué se borrará y qué queda fuera por estar protegido.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanPlan {
    pub items: Vec<CleanItem>,
    pub excluded: Vec<CleanItem>,
}

impl CleanPlan {
    pub fn total_size(&self) -> u64 {
        self.items.iter().map(|item| item.size).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureReason {
    Protected,
    Cancelled,
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanFailure {
    pub item: CleanItem,
    pub reason: FailureReason,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanReport {
    pub done: Vec<CleanItem>,
    pub failed: Vec<CleanFailure>,
}

impl CleanReport {
    pub fn done_size(&self) -> u64 {
        self.done.iter().map(|item| item.size).sum()
    }
}

/// Separa lo que se puede borrar de lo protegido. No toca el disco.
pub fn preview(items: Vec<CleanItem>, protected: &ProtectedPaths) -> CleanPlan {
    let (excluded, items) = items
        .into_iter()
        .partition(|item| protected.is_protected(&item.path));
    CleanPlan { items, excluded }
}

/// Ejecuta el plan y sigue con el resto si un elemento falla.
///
/// Vuelve a comprobar `protected` justo antes de cada borrado: el plan pudo quedar anticuado.
pub fn execute(
    plan: CleanPlan,
    mode: DeleteMode,
    protected: &ProtectedPaths,
    cancel: &CancelToken,
) -> CleanReport {
    let mut report = CleanReport::default();
    for item in plan.items {
        let result = if cancel.is_cancelled() {
            Err(FailureReason::Cancelled)
        } else if protected.is_protected(&item.path) {
            Err(FailureReason::Protected)
        } else {
            match mode {
                DeleteMode::ToTrash => trash::delete(&item.path).map_err(|e| e.to_string()),
                DeleteMode::Permanent => delete(&item.path).map_err(|e| e.to_string()),
            }
            .map_err(FailureReason::Error)
        };
        tracing::info!(
            path = %item.path.display(),
            size = item.size,
            ?mode,
            ?result,
            "borrado"
        );
        match result {
            Ok(()) => report.done.push(item),
            Err(reason) => report.failed.push(CleanFailure { item, reason }),
        }
    }
    report
}

/// Borra un archivo, una carpeta o un enlace, sin seguir nunca enlaces simbólicos.
fn delete(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        remove_leaf(path)
    }
}

/// Borra un archivo o un enlace.
pub(crate) fn remove_leaf(path: &Path) -> io::Result<()> {
    if cfg!(windows) && fs::symlink_metadata(path)?.is_symlink() {
        // Un enlace a carpeta en Windows se borra como carpeta.
        fs::remove_file(path).or_else(|_| fs::remove_dir(path))
    } else {
        fs::remove_file(path)
    }
}
