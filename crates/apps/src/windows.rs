//! Aplicaciones de Windows: claves `Uninstall` del registro (64 y 32 bits, equipo y usuario).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use midiskscope_core::CancelToken;
use winreg::enums::{KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
use winreg::{RegKey, HKCU, HKLM};

use crate::model::{App, Source, Uninstall};
use crate::parse::parse_windows_date;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

pub fn load(cancel: &CancelToken) -> Vec<App> {
    let roots: [(&RegKey, u32); 3] = [(HKLM, KEY_WOW64_64KEY), (HKLM, KEY_WOW64_32KEY), (HKCU, 0)];
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for (root, view) in roots {
        let Ok(uninstall) = root.open_subkey_with_flags(UNINSTALL, KEY_READ | view) else {
            continue;
        };
        for name in uninstall.enum_keys().flatten() {
            if cancel.is_cancelled() {
                return apps;
            }
            let Ok(key) = uninstall.open_subkey_with_flags(&name, KEY_READ | view) else {
                continue;
            };
            let Some(app) = read(&key, &name, cancel) else {
                continue;
            };
            // La misma aplicación puede estar en las vistas de 32 y 64 bits.
            if seen.insert((app.name.clone(), app.version.clone())) {
                apps.push(app);
            }
        }
    }
    apps
}

fn read(key: &RegKey, name: &str, cancel: &CancelToken) -> Option<App> {
    let text = |value: &str| -> Option<String> {
        let text: String = key.get_value(value).ok()?;
        let text = text.trim().trim_matches('"').trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let number = |value: &str| key.get_value::<u32, _>(value).ok();
    let display_name = text("DisplayName")?;
    // Componentes del sistema, actualizaciones y partes de otro programa no son aplicaciones.
    let is_update =
        text("ReleaseType").is_some_and(|kind| kind.contains("Update") || kind.contains("Hotfix"));
    if number("SystemComponent") == Some(1) || text("ParentKeyName").is_some() || is_update {
        return None;
    }
    let location = text("InstallLocation").map(PathBuf::from);
    let size = number("EstimatedSize")
        .filter(|&kib| kib > 0)
        .map(|kib| u64::from(kib) * 1024)
        .or_else(|| location.as_deref().and_then(|dir| folder_size(dir, cancel)));
    let uninstall = text("UninstallString")
        .map(Uninstall::Program)
        .unwrap_or(Uninstall::Unknown);
    Some(App {
        name: display_name,
        version: text("DisplayVersion").unwrap_or_default(),
        publisher: text("Publisher"),
        size,
        source: Source::Windows,
        installed: text("InstallDate").and_then(|date| parse_windows_date(&date)),
        package: name.to_owned(),
        uninstall,
    })
}

/// Tamaño de una carpeta sin seguir enlaces. `None` si no existe o está vacía.
fn folder_size(dir: &Path, cancel: &CancelToken) -> Option<u64> {
    let mut total = 0;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if cancel.is_cancelled() {
            return None;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                total += entry.metadata().map_or(0, |m| m.len());
            }
        }
    }
    (total > 0).then_some(total)
}

/// Lanza el desinstalador. Es el programa de la propia aplicación: él pide confirmación.
pub fn open_uninstaller(command: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    tracing::info!(command, "abriendo desinstalador");
    // `cmd /C "…"` quita las comillas exteriores y ejecuta la línea tal cual la guardó Windows.
    std::process::Command::new("cmd")
        .raw_arg(format!("/C \"{command}\""))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}
