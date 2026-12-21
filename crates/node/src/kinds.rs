//! Qué carpetas de un proyecto son de compilación o de dependencias, cada una con una señal
//! fiable para no tomar por desechable una carpeta escrita a mano (MEJORAS E2).

use std::fs;
use std::path::Path;

use crate::model::Manager;

/// El tipo de la carpeta `name` de `dir`, si es de compilación o de dependencias. No cubre
/// `node_modules`, que se trata aparte (y siempre cuenta).
pub(crate) fn build_kind(dir: &Path, name: &str) -> Option<Manager> {
    let inside = dir.join(name);
    let kind = match name {
        "target" => Manager::Cargo,
        ".venv" => Manager::Venv { hidden: true },
        "venv" => Manager::Venv { hidden: false },
        "__pycache__" => Manager::PyCache,
        "build" => Manager::Gradle,
        ".next" => Manager::Next,
        "dist" => Manager::Dist,
        "vendor" if dir.join("composer.json").is_file() => Manager::Composer,
        "vendor" => Manager::GoVendor,
        _ => return None,
    };
    let file = |path: &str| inside.join(path).is_file();
    let beside = |path: &str| dir.join(path).is_file();
    let found = match kind {
        Manager::Cargo => beside("Cargo.toml") && file("CACHEDIR.TAG"),
        Manager::Venv { .. } => file("pyvenv.cfg"),
        Manager::PyCache => only_bytecode(&inside),
        Manager::Gradle => {
            (beside("build.gradle") || beside("build.gradle.kts"))
                && ["tmp", "intermediates", "classes"]
                    .iter()
                    .any(|sub| inside.join(sub).is_dir())
        }
        Manager::Next => {
            beside("package.json") && (file("BUILD_ID") || file("build-manifest.json"))
        }
        Manager::Dist => beside("package.json") && ignored(dir, "dist"),
        Manager::Composer => file("composer/installed.json"),
        Manager::GoVendor => beside("go.mod") && file("modules.txt"),
        _ => false,
    };
    found.then_some(kind)
}

/// `true` si `dir` tiene archivos y todos son `.pyc` (así lo deja Python).
fn only_bytecode(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut any = false;
    for entry in entries.flatten() {
        let is_pyc = entry.path().extension().is_some_and(|ext| ext == "pyc");
        if !is_pyc || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            return false;
        }
        any = true;
    }
    any
}

/// `true` si el `.gitignore` de `dir` ignora la carpeta `name` con una línea propia
/// (`dist`, `dist/`, `/dist` o `/dist/`): la genera una herramienta.
fn ignored(dir: &Path, name: &str) -> bool {
    let Ok(text) = fs::read_to_string(dir.join(".gitignore")) else {
        return false;
    };
    text.lines()
        .map(|line| line.trim().trim_start_matches('/').trim_end_matches('/'))
        .any(|line| line == name)
}
