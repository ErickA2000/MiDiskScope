//! Búsqueda de carpetas `node_modules`, `target` de Rust y otras de compilación bajo una ruta.

use std::fs::{self, DirEntry};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use midiskscope_core::CancelToken;

use crate::kinds::build_kind;
use crate::model::{Manager, Project};
use crate::usage::measure;

/// Cada cuánto se avisa de la carpeta que se está mirando.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchEvent {
    /// Carpeta por la que va la búsqueda.
    Visiting(PathBuf),
    Found(Project),
}

/// Carpetas del sistema que no tiene sentido recorrer.
const SKIPPED: &[&str] = &["/proc", "/sys", "/dev", "/run"];

/// Busca proyectos con `node_modules` (o con otra carpeta de compilación: `target` de Rust,
/// `.venv`, `build` de Gradle…) bajo `root` y avisa de cada una al encontrarla.
///
/// No entra en esas carpetas, en las ocultas ni en enlaces simbólicos. Cada tipo solo cuenta
/// con su señal (ver `kinds.rs`): `target`, por ejemplo, si tiene `CACHEDIR.TAG` y está junto
/// a un `Cargo.toml`. Las carpetas `node_modules` de `excluded` (las de los paquetes globales) no se
/// devuelven: borrarlas desinstalaría esos paquetes. Devuelve `false` si se canceló.
pub fn find_projects(
    root: &Path,
    excluded: &[PathBuf],
    cancel: &CancelToken,
    on_event: &mut dyn FnMut(SearchEvent),
) -> bool {
    let mut last = None::<Instant>;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if cancel.is_cancelled() {
            return false;
        }
        if last.is_none_or(|last| last.elapsed() >= PROGRESS_INTERVAL) {
            last = Some(Instant::now());
            on_event(SearchEvent::Visiting(dir.clone()));
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut children = Vec::new();
        for entry in entries.flatten() {
            if !is_real_dir(&entry) {
                continue;
            }
            let path = entry.path();
            if entry.file_name() == "node_modules" {
                if excluded.iter().any(|e| same_path(e, &path)) {
                    continue;
                }
                let project = project(&dir, manager(&dir), cancel);
                if cancel.is_cancelled() {
                    return false;
                }
                on_event(SearchEvent::Found(project));
            } else if let Some(kind) = build_kind(&dir, &entry.file_name().to_string_lossy()) {
                let project = project(&dir, kind, cancel);
                if cancel.is_cancelled() {
                    return false;
                }
                on_event(SearchEvent::Found(project));
            } else if !is_hidden(&entry) && !SKIPPED.iter().any(|s| path == Path::new(s)) {
                children.push(path);
            }
        }
        // En orden alfabético: la pila los saca al revés.
        children.sort_unstable_by(|a, b| b.cmp(a));
        pending.extend(children);
    }
    true
}

fn same_path(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Una carpeta que no es un enlace.
fn is_real_dir(entry: &DirEntry) -> bool {
    entry.file_type().is_ok_and(|kind| kind.is_dir())
}

fn is_hidden(entry: &DirEntry) -> bool {
    entry.file_name().to_string_lossy().starts_with('.') || has_hidden_attribute(entry)
}

#[cfg(windows)]
fn has_hidden_attribute(entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    entry
        .metadata()
        .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

#[cfg(not(windows))]
fn has_hidden_attribute(_: &DirEntry) -> bool {
    false
}

/// Lee un proyecto y mide su carpeta de dependencias o de compilación.
pub(crate) fn project(dir: &Path, manager: Manager, cancel: &CancelToken) -> Project {
    let usage = measure(&dir.join(manager.build_dir()), cancel);
    let name = match manager {
        Manager::Cargo => crate_name(dir),
        Manager::Npm
        | Manager::Pnpm
        | Manager::Yarn
        | Manager::Unknown
        | Manager::Next
        | Manager::Dist => package_name(dir),
        _ => None,
    };
    Project {
        name: name.unwrap_or_else(|| {
            dir.file_name().map_or_else(
                || dir.display().to_string(),
                |name| name.to_string_lossy().into(),
            )
        }),
        path: dir.to_path_buf(),
        size: usage.size,
        freeable: usage.freeable,
        manager,
        last_activity: last_activity(dir, manager.build_dir()),
    }
}

fn package_name(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("package.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let name = value.get("name")?.as_str()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// El `name` de la sección `[package]` de `Cargo.toml`. Un workspace no tiene.
fn crate_name(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("Cargo.toml")).ok()?;
    let mut in_package = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package {
            let value = line.strip_prefix("name").map(str::trim_start);
            if let Some(value) = value.and_then(|value| value.strip_prefix('=')) {
                let name = value.trim().trim_matches(|c| c == '"' || c == '\'').trim();
                return (!name.is_empty()).then(|| name.to_owned());
            }
        }
    }
    None
}

/// El gestor por el archivo de bloqueo o, si no hay, por cómo está hecho `node_modules`.
pub(crate) fn manager(dir: &Path) -> Manager {
    let has = |name: &str| dir.join(name).exists();
    if has("pnpm-lock.yaml") || has("node_modules/.pnpm") {
        Manager::Pnpm
    } else if has("yarn.lock") || has("node_modules/.yarn-integrity") {
        Manager::Yarn
    } else if has("package-lock.json") || has("node_modules/.package-lock.json") {
        Manager::Npm
    } else {
        Manager::Unknown
    }
}

/// Fecha más reciente de la carpeta y de lo que tiene dentro, sin contar `build_dir`.
pub(crate) fn last_activity(dir: &Path, build_dir: &str) -> i64 {
    let seconds = |path: &Path| {
        fs::symlink_metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |elapsed| elapsed.as_secs() as i64)
    };
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name() != build_dir)
        .map(|entry| seconds(&entry.path()))
        .chain([seconds(dir)])
        .max()
        .unwrap_or(0)
}
