//! Ejecución de npm, pnpm y node con tiempo límite.

use std::ffi::OsStr;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Lo que puede tardar como mucho una consulta (`npm ls -g` puede ser lenta).
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(60);
/// Lo que puede tardar como mucho una limpieza.
pub const CLEAN_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Dónde están npm y pnpm si el usuario lo eligió (DISENO §4.7). Los que no, se buscan en el
/// `PATH`, igual que node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Programs {
    pub npm: Option<PathBuf>,
    pub pnpm: Option<PathBuf>,
}

impl Programs {
    /// Ruta del programa: la elegida si existe (si no existe, ninguna) o la del `PATH`.
    pub fn find(&self, program: &str) -> Option<PathBuf> {
        let chosen = match program {
            "npm" => self.npm.as_ref(),
            "pnpm" => self.pnpm.as_ref(),
            _ => None,
        };
        match chosen {
            Some(path) => path.is_file().then(|| path.clone()),
            None => find(program),
        }
    }

    /// Ejecuta `program` y devuelve su salida si termina bien a tiempo.
    pub fn run(&self, program: &str, args: &[&str], timeout: Duration) -> Result<String, String> {
        let (success, stdout, stderr) = self.execute(program, args, timeout)?;
        if success {
            return Ok(stdout);
        }
        let message = stderr.trim();
        let message = if message.is_empty() {
            stdout.trim()
        } else {
            message
        };
        Err(format!("{program} {}: {message}", args.join(" ")))
    }

    /// Como [`Programs::run`], pero acepta la salida aunque el programa termine con error:
    /// `npm ls` avisa así de dependencias con problemas y aun así lista los paquetes.
    pub fn run_lenient(
        &self,
        program: &str,
        args: &[&str],
        timeout: Duration,
    ) -> Result<String, String> {
        let (_, stdout, stderr) = self.execute(program, args, timeout)?;
        if stdout.trim().is_empty() {
            Err(format!("{program} {}: {}", args.join(" "), stderr.trim()))
        } else {
            Ok(stdout)
        }
    }

    fn execute(
        &self,
        program: &str,
        args: &[&str],
        timeout: Duration,
    ) -> Result<(bool, String, String), String> {
        let path = self
            .find(program)
            .ok_or_else(|| format!("{program}: no está en el PATH"))?;
        execute(&path, program, args, timeout)
    }
}

/// Ruta del programa si está en el `PATH`.
pub fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    find_in(program, &path)
}

pub(crate) fn find_in(program: &str, path: &OsStr) -> Option<PathBuf> {
    // En Windows npm y pnpm son scripts `.cmd`.
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd"]
            .iter()
            .map(|ext| format!("{program}.{ext}"))
            .collect()
    } else {
        vec![program.to_owned()]
    };
    std::env::split_paths(path)
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

/// Lanza el programa y espera a que termine: si fue bien, su salida y sus errores.
fn execute(
    path: &Path,
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<(bool, String, String), String> {
    let mut command = Command::new(path);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    // Se lee en otros hilos para que un búfer lleno no bloquee al proceso.
    let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_string(&mut text);
            }
            text
        })
    };
    let stdout = read(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = read(child.stderr.take().map(|p| Box::new(p) as _));
    let started = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} {}: tiempo agotado", args.join(" ")));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    tracing::debug!(program, ?args, ?status, "comando");
    Ok((status.success(), stdout, stderr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_program_only_in_the_given_path() {
        let dir = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "npm.cmd" } else { "npm" };
        std::fs::write(dir.path().join(name), "").unwrap();
        let path = std::env::join_paths([dir.path()]).unwrap();
        assert_eq!(find_in("npm", &path), Some(dir.path().join(name)));
        assert_eq!(find_in("pnpm", &path), None);
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let error = Programs::default()
            .run("midiskscope-no-such-tool", &[], QUERY_TIMEOUT)
            .unwrap_err();
        assert!(error.contains("PATH"), "{error}");
    }

    #[test]
    fn a_chosen_path_replaces_the_search_in_path() {
        let dir = tempfile::tempdir().unwrap();
        let npm = dir.path().join("my-npm");
        std::fs::write(&npm, "").unwrap();
        let programs = Programs {
            npm: Some(npm.clone()),
            pnpm: Some(dir.path().join("missing-pnpm")),
        };
        assert_eq!(programs.find("npm"), Some(npm));
        // Una ruta elegida que no existe no cae al `PATH`: la herramienta no está.
        assert_eq!(programs.find("pnpm"), None);
        assert_eq!(programs.find("node"), find("node"));
    }
}
