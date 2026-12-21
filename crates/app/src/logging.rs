//! Registro en el directorio de datos de la aplicación (PLANIFICACION.md §4.1 y §7).

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::Mutex;

/// Por encima de este tamaño, el registro anterior se guarda como `.old`.
const MAX_LOG: u64 = 5 * 1024 * 1024;

pub fn log_file() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("midiskscope/midiskscope.log"))
}

/// Sin registro la aplicación funciona igual: un fallo solo se avisa por consola.
pub fn init() {
    let Some(path) = log_file() else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG) {
        let _ = fs::rename(&path, path.with_extension("log.old"));
    }
    match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .with_writer(Mutex::new(file))
            .init(),
        Err(error) => eprintln!("MiDiskScope no pudo abrir {}: {error}", path.display()),
    }
}
