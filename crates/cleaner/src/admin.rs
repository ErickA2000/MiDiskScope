//! Limpiezas que necesitan permisos de administrador (DISENO.md §6.3).
//!
//! La aplicación nunca se ejecuta elevada: lanza `midiskscope-helper`, que solo acepta
//! nombres de [`AdminTask`] y nunca rutas. Su código de salida lleva un bit por cada
//! operación fallida, en el orden recibido.

use std::path::{Path, PathBuf};
use std::process::Command;

use midiskscope_core::ProtectedPaths;
use serde::Deserialize;

use crate::delete::remove_leaf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdminTask {
    AptCache,
    DnfCache,
    PacmanCache,
    Journal,
    CoreDumps,
    WindowsTemp,
    WindowsUpdate,
    WindowsDumps,
}

impl AdminTask {
    pub const ALL: [Self; 8] = [
        Self::AptCache,
        Self::DnfCache,
        Self::PacmanCache,
        Self::Journal,
        Self::CoreDumps,
        Self::WindowsTemp,
        Self::WindowsUpdate,
        Self::WindowsDumps,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::AptCache => "apt-cache",
            Self::DnfCache => "dnf-cache",
            Self::PacmanCache => "pacman-cache",
            Self::Journal => "journal",
            Self::CoreDumps => "core-dumps",
            Self::WindowsTemp => "windows-temp",
            Self::WindowsUpdate => "windows-update",
            Self::WindowsDumps => "windows-dumps",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|task| task.id() == id)
    }

    fn run(self) -> Result<(), String> {
        match self {
            Self::AptCache => run_command("/usr/bin/apt-get", &["clean"]),
            Self::DnfCache => run_command("/usr/bin/dnf", &["-y", "clean", "packages"]),
            Self::PacmanCache => run_command("/usr/bin/pacman", &["-Sc", "--noconfirm"]),
            Self::Journal => run_command("/usr/bin/journalctl", &["--vacuum-time=7d"]),
            Self::CoreDumps => {
                remove_files(Path::new("/var/lib/systemd/coredump"))?;
                remove_files(Path::new("/var/crash"))
            }
            Self::WindowsTemp => clear_windows_dir(&["Temp"]),
            Self::WindowsUpdate => clear_windows_dir(&["SoftwareDistribution", "Download"]),
            Self::WindowsDumps => clear_windows_dir(&["Minidump"]),
        }
    }
}

/// Ejecuta las operaciones y devuelve el código de salida. Solo la usa el auxiliar elevado.
pub fn run_tasks(tasks: &[AdminTask]) -> i32 {
    let mut code = 0;
    for (index, task) in tasks.iter().enumerate() {
        if let Err(error) = task.run() {
            eprintln!("{}: {error}", task.id());
            code |= 1 << index;
        }
    }
    code
}

fn run_command(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .env("LC_ALL", "C")
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

/// Borra los archivos que cuelgan directamente de `dir`, sin entrar en carpetas.
fn remove_files(dir: &Path) -> Result<(), String> {
    remove_children(
        dir,
        |path, is_dir| {
            if is_dir {
                Ok(())
            } else {
                remove_leaf(path)
            }
        },
    )
}

/// Vacía una carpeta de Windows. Lo que está en uso se queda.
fn clear_windows_dir(parts: &[&str]) -> Result<(), String> {
    let mut dir = windows_dir().ok_or("no se encuentra la carpeta de Windows")?;
    dir.extend(parts);
    remove_children(&dir, |path, is_dir| {
        if is_dir {
            std::fs::remove_dir_all(path)
        } else {
            remove_leaf(path)
        }
    })
}

fn remove_children(
    dir: &Path,
    remove: impl Fn(&Path, bool) -> std::io::Result<()>,
) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(format!("{} no es una carpeta", dir.display())),
        Err(_) => return Ok(()), // no existe: nada que limpiar
    }
    let protected = ProtectedPaths::for_this_system();
    let entries = std::fs::read_dir(dir).map_err(|error| error.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        if protected.is_protected(&path) {
            continue;
        }
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if let Err(error) = remove(&path, is_dir) {
            eprintln!("{}: {error}", path.display());
        }
    }
    Ok(())
}

/// Carpeta de Windows, solo si lo es de verdad.
pub(crate) fn windows_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("SystemRoot")?);
    dir.join("System32")
        .join("ntoskrnl.exe")
        .exists()
        .then_some(dir)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Elevation {
    /// El usuario no concedió los permisos.
    Denied,
    NoHelper,
    Error(String),
    Done {
        failed: Vec<AdminTask>,
    },
}

/// Ejecuta las operaciones con permisos de administrador, que se piden una sola vez.
pub fn elevate(tasks: &[AdminTask]) -> Elevation {
    let name = format!("midiskscope-helper{}", std::env::consts::EXE_SUFFIX);
    let helper = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(name)))
        .filter(|helper| helper.is_file());
    let Some(helper) = helper else {
        return Elevation::NoHelper;
    };
    match elevated_command(&helper, tasks).status() {
        Ok(status) => from_exit_code(status.code(), tasks),
        Err(error) => Elevation::Error(error.to_string()),
    }
}

fn from_exit_code(code: Option<i32>, tasks: &[AdminTask]) -> Elevation {
    let denied: &[i32] = if cfg!(windows) {
        &[DENIED]
    } else {
        &[126, 127]
    };
    match code {
        Some(code) if denied.contains(&code) => Elevation::Denied,
        Some(code) if (0..1 << tasks.len()).contains(&code) => Elevation::Done {
            failed: tasks
                .iter()
                .enumerate()
                .filter(|(index, _)| code & (1 << index) != 0)
                .map(|(_, task)| *task)
                .collect(),
        },
        code => Elevation::Error(format!("midiskscope-helper: {code:?}")),
    }
}

/// Código con el que el script de Windows avisa de que se rechazó el aviso de UAC.
const DENIED: i32 = 250;

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(not(windows))]
fn elevated_command(helper: &Path, tasks: &[AdminTask]) -> Command {
    let mut command = Command::new("pkexec");
    command.arg(helper).args(tasks.iter().map(|task| task.id()));
    command
}

#[cfg(windows)]
fn elevated_command(helper: &Path, tasks: &[AdminTask]) -> Command {
    use std::os::windows::process::CommandExt as _;
    let args: Vec<_> = tasks.iter().map(|t| format!("'{}'", t.id())).collect();
    let script = format!(
        "try {{ $p = Start-Process -FilePath '{}' -ArgumentList {} -Verb RunAs \
         -WindowStyle Hidden -Wait -PassThru -ErrorAction Stop }} catch {{ exit {DENIED} }}; \
         exit $p.ExitCode",
        helper.display().to_string().replace('\'', "''"),
        args.join(","),
    );
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_match_the_toml_names() {
        for task in AdminTask::ALL {
            assert_eq!(AdminTask::from_id(task.id()), Some(task));
        }
        assert_eq!(AdminTask::from_id("/etc/passwd"), None);
    }

    #[test]
    fn exit_code_tells_which_tasks_failed() {
        let tasks = [AdminTask::AptCache, AdminTask::Journal];
        let done = |failed: &[AdminTask]| Elevation::Done {
            failed: failed.to_vec(),
        };
        assert_eq!(from_exit_code(Some(0), &tasks), done(&[]));
        assert_eq!(from_exit_code(Some(2), &tasks), done(&[AdminTask::Journal]));
        assert!(matches!(
            from_exit_code(Some(64), &tasks),
            Elevation::Error(_)
        ));
        assert!(matches!(from_exit_code(None, &tasks), Elevation::Error(_)));
        let denied = if cfg!(windows) { 250 } else { 126 };
        assert_eq!(from_exit_code(Some(denied), &tasks), Elevation::Denied);
    }
}
