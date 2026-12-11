//! Qué está usando el sistema ahora mismo: archivos abiertos y aplicaciones en marcha.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::rules::AppCondition;

/// Archivos abiertos por los procesos visibles, con todas las carpetas que los contienen.
///
/// Solo en Linux, donde borrar un archivo abierto no falla. En Windows falla el borrado.
#[derive(Default)]
pub(crate) struct OpenFiles(HashSet<PathBuf>);

impl OpenFiles {
    #[cfg(target_os = "linux")]
    pub fn now() -> Self {
        let mut open = Self::default();
        for process in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let process = process.path();
            for link in ["cwd", "exe"] {
                if let Ok(path) = std::fs::read_link(process.join(link)) {
                    open.add(&path);
                }
            }
            let descriptors = std::fs::read_dir(process.join("fd"));
            for descriptor in descriptors.into_iter().flatten().flatten() {
                if let Ok(path) = std::fs::read_link(descriptor.path()) {
                    open.add(&path);
                }
            }
            // Bibliotecas y archivos proyectados en memoria: se pueden cerrar y seguir en uso.
            let maps = std::fs::read_to_string(process.join("maps")).unwrap_or_default();
            for line in maps.lines() {
                if let Some(start) = line.find('/') {
                    open.add(Path::new(&line[start..]));
                }
            }
        }
        open
    }

    #[cfg(not(target_os = "linux"))]
    pub fn now() -> Self {
        Self::default()
    }

    #[cfg(target_os = "linux")]
    fn add(&mut self, path: &Path) {
        for ancestor in path.ancestors().filter(|path| path.is_absolute()) {
            if !self.0.insert(ancestor.to_owned()) {
                break; // sus carpetas ya están
            }
        }
    }

    /// `true` si `path`, o algo dentro de ella, está abierto.
    pub fn contains(&self, path: &Path) -> bool {
        if self.0.contains(path) {
            return true;
        }
        // Los procesos muestran la ruta real, sin enlaces intermedios.
        let real = path.parent().and_then(|parent| parent.canonicalize().ok());
        match (real, path.file_name()) {
            (Some(parent), Some(name)) => self.0.contains(&parent.join(name)),
            _ => false,
        }
    }
}

/// Nombres de los procesos en marcha, en minúsculas.
pub(crate) struct Processes(HashSet<String>);

impl Processes {
    #[cfg(not(windows))]
    pub fn now() -> Self {
        let processes = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        Self(
            processes
                .filter_map(|process| std::fs::read_to_string(process.path().join("comm")).ok())
                .map(|name| name.trim().to_lowercase())
                .collect(),
        )
    }

    #[cfg(windows)]
    pub fn now() -> Self {
        use std::os::windows::process::CommandExt as _;
        let output = std::process::Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .creation_flags(crate::admin::CREATE_NO_WINDOW)
            .output();
        let text = output.map(|output| String::from_utf8_lossy(&output.stdout).to_lowercase());
        Self(
            text.unwrap_or_default()
                .lines()
                .filter_map(|line| line.trim_start_matches('"').split('"').next())
                .map(str::to_owned)
                .collect(),
        )
    }

    pub fn is_running(&self, app: &AppCondition) -> bool {
        app.processes.iter().any(|name| self.0.contains(name))
    }
}
