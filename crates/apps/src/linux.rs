//! Aplicaciones de Linux: los gestores que estén instalados y los AppImages de
//! `~/Applications`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use midiskscope_core::CancelToken;

use crate::model::{App, Source, Uninstall};
use crate::parse::{
    parse_dpkg, parse_flatpak, parse_pacman_desc, parse_rpm, parse_snap, shell_quote, DPKG_FORMAT,
    FLATPAK_COLUMNS, RPM_FORMAT,
};

/// Base de datos local de pacman.
const PACMAN_LOCAL: &str = "/var/lib/pacman/local";
/// Archivos de cada paquete de dpkg; su fecha es la de instalación.
const DPKG_INFO: &str = "/var/lib/dpkg/info";
const SNAPS: &str = "/var/lib/snapd/snaps";

/// Ruta del programa si está en el `PATH`.
pub(crate) fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

/// Salida del programa en el idioma C, o `None` si no está o falla.
fn output(program: &str, args: &[&str]) -> Option<String> {
    let path = find(program)?;
    let result = Command::new(path)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match result {
        Ok(output) if output.status.success() => {
            Some(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(output) => {
            tracing::warn!(program, ?args, status = ?output.status, "el gestor falló");
            None
        }
        Err(error) => {
            tracing::warn!(program, %error, "no se pudo ejecutar el gestor");
            None
        }
    }
}

fn modified(path: &Path) -> Option<i64> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// Todo lo que se encuentre, gestor a gestor. Lo que falla se omite.
pub fn load(cancel: &CancelToken) -> Vec<App> {
    let mut apps = Vec::new();
    let loaders: [fn() -> Vec<App>; 6] = [dpkg, rpm, pacman, flatpak, snap, app_images];
    for loader in loaders {
        if cancel.is_cancelled() {
            break;
        }
        apps.extend(loader());
    }
    apps
}

fn dpkg() -> Vec<App> {
    let Some(text) = output("dpkg-query", &["-W", "-f", DPKG_FORMAT]) else {
        return Vec::new();
    };
    let mut apps = parse_dpkg(&text);
    for app in &mut apps {
        let info = Path::new(DPKG_INFO);
        let name = app.package.split(':').next().unwrap_or(&app.package);
        app.installed = modified(&info.join(format!("{}.list", app.package)))
            .or_else(|| modified(&info.join(format!("{name}.list"))));
    }
    apps
}

fn rpm() -> Vec<App> {
    let Some(text) = output("rpm", &["-qa", "--queryformat", RPM_FORMAT]) else {
        return Vec::new();
    };
    let mut apps = parse_rpm(&text);
    // Sin dnf (openSUSE, por ejemplo) se sugiere rpm directamente.
    if find("dnf").is_none() {
        for app in &mut apps {
            let command = format!("sudo rpm -e {}", shell_quote(&app.package));
            app.uninstall = Uninstall::Command(command);
        }
    }
    apps
}

/// Se lee la base de datos directamente: `pacman -Qi` escribe la fecha según el idioma.
fn pacman() -> Vec<App> {
    if find("pacman").is_none() {
        return Vec::new();
    }
    pacman_from(Path::new(PACMAN_LOCAL))
}

pub(crate) fn pacman_from(local: &Path) -> Vec<App> {
    let Ok(entries) = fs::read_dir(local) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| fs::read_to_string(entry.path().join("desc")).ok())
        .filter_map(|text| parse_pacman_desc(&text))
        .collect()
}

fn flatpak() -> Vec<App> {
    let columns = format!("--columns={FLATPAK_COLUMNS}");
    let Some(text) = output("flatpak", &["list", "--app", &columns]) else {
        return Vec::new();
    };
    let home = std::env::home_dir().unwrap_or_default();
    let mut apps = parse_flatpak(&text);
    for app in &mut apps {
        let system = Path::new("/var/lib/flatpak/app").join(&app.package);
        let user = home.join(".local/share/flatpak/app").join(&app.package);
        app.installed = modified(&user).or_else(|| modified(&system));
    }
    apps
}

fn snap() -> Vec<App> {
    let Some(text) = output("snap", &["list"]) else {
        return Vec::new();
    };
    parse_snap(&text)
        .into_iter()
        .map(|(mut app, revision)| {
            let file = Path::new(SNAPS).join(format!("{}_{revision}.snap", app.package));
            app.size = fs::metadata(&file).ok().map(|m| m.len());
            app.installed = modified(&file);
            app
        })
        .collect()
}

fn app_images() -> Vec<App> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    app_images_in(&home.join("Applications"))
}

/// Archivos `.AppImage` de una carpeta (sin entrar en subcarpetas).
pub(crate) fn app_images_in(dir: &Path) -> Vec<App> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| {
            let path = entry.path();
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"))
                && entry.file_type().is_ok_and(|kind| kind.is_file())
        })
        .map(|entry| {
            let path = entry.path();
            let metadata = entry.metadata().ok();
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let shown = path.display().to_string();
            App {
                name: stem.into_owned(),
                version: String::new(),
                publisher: None,
                size: metadata.as_ref().map(|m| m.len()),
                source: Source::AppImage,
                installed: modified(&path),
                uninstall: Uninstall::Command(format!("rm {}", shell_quote(&shown))),
                package: shown,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_images_are_found_by_extension_only() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Obsidian-1.7.7.AppImage"), vec![0; 300]).unwrap();
        fs::write(dir.path().join("tool.appimage"), vec![0; 10]).unwrap();
        fs::write(dir.path().join("notes.txt"), "").unwrap();
        fs::create_dir(dir.path().join("folder.AppImage")).unwrap();
        let mut apps = app_images_in(dir.path());
        apps.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<_> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Obsidian-1.7.7", "tool"]);
        assert_eq!(apps[0].size, Some(300));
        assert_eq!(apps[0].source, Source::AppImage);
        assert!(apps[0].installed.is_some());
        let Uninstall::Command(command) = &apps[0].uninstall else {
            panic!("debe sugerir un comando");
        };
        assert!(command.starts_with("rm "), "{command}");
    }

    #[test]
    fn a_missing_folder_has_no_app_images() {
        assert!(app_images_in(Path::new("/no/such/folder")).is_empty());
    }

    #[test]
    fn the_pacman_database_is_read_package_by_package() {
        let dir = tempfile::tempdir().unwrap();
        let desc = "%NAME%\nacl\n\n%VERSION%\n2.4.0-1\n\n%SIZE%\n353496\n";
        fs::create_dir(dir.path().join("acl-2.4.0-1")).unwrap();
        fs::write(dir.path().join("acl-2.4.0-1/desc"), desc).unwrap();
        // Una carpeta sin `desc` (la base de datos a medio escribir) se omite.
        fs::create_dir(dir.path().join("broken-1")).unwrap();
        let apps = pacman_from(dir.path());
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "acl");
        assert_eq!(apps[0].size, Some(353_496));
    }

    #[test]
    fn app_images_do_not_come_from_subfolders() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested/deep.AppImage"), "x").unwrap();
        assert!(app_images_in(dir.path()).is_empty());
    }

    #[test]
    fn app_image_commands_quote_odd_paths() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("it's mine.AppImage"), "x").unwrap();
        let apps = app_images_in(dir.path());
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "it's mine");
        let Uninstall::Command(command) = &apps[0].uninstall else {
            panic!("debe sugerir un comando");
        };
        assert!(
            command.starts_with("rm '") && command.contains(r"'\''"),
            "{command}"
        );
    }

    #[test]
    fn pacman_skips_unreadable_or_nameless_entries_and_empty_databases() {
        let empty = tempfile::tempdir().unwrap();
        assert!(pacman_from(empty.path()).is_empty());
        assert!(pacman_from(Path::new("/no/such/pacman/db")).is_empty());
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("nameless-1")).unwrap();
        fs::write(dir.path().join("nameless-1/desc"), "%VERSION%\n1\n").unwrap();
        fs::write(dir.path().join("stray-file"), "x").unwrap();
        assert!(pacman_from(dir.path()).is_empty());
    }
}
