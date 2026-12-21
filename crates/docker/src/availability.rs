//! Por qué no se puede hablar con Docker.

use std::error::Error as StdError;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::model::Availability;

/// Qué indica un error al conectar. `None` si no es un problema de disponibilidad.
pub fn classify(error: &(dyn StdError + 'static), installed: bool) -> Option<Availability> {
    let stopped = if installed {
        Availability::DaemonStopped
    } else {
        Availability::NotInstalled
    };
    let mut source = Some(error);
    while let Some(error) = source {
        if let Some(io) = error.downcast_ref::<std::io::Error>() {
            match io.kind() {
                ErrorKind::PermissionDenied => return Some(Availability::PermissionDenied),
                ErrorKind::NotFound
                | ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::TimedOut => return Some(stopped),
                _ => {}
            }
        }
        if let Some(bollard) = error.downcast_ref::<bollard::errors::Error>() {
            match bollard {
                bollard::errors::Error::SocketNotFoundError(_)
                | bollard::errors::Error::RequestTimeoutError => return Some(stopped),
                bollard::errors::Error::DockerResponseServerError { .. } => return None,
                _ => {}
            }
        }
        source = error.source();
    }
    // Algunos transportes pierden el `io::Error` original: queda el texto.
    let text = error.to_string().to_lowercase();
    if text.contains("permission denied") || text.contains("access is denied") {
        Some(Availability::PermissionDenied)
    } else if text.contains("connection refused")
        || text.contains("no such file")
        || text.contains("cannot find the file")
    {
        Some(stopped)
    } else {
        None
    }
}

/// Docker (o Podman) está instalado si su CLI está en el `PATH` o existe su socket o Docker
/// Desktop.
pub fn is_installed() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    in_path(&path) || default_locations().iter().any(|path| path.exists())
}

fn in_path(path: &std::ffi::OsStr) -> bool {
    let names: &[&str] = if cfg!(windows) {
        &["docker.exe", "podman.exe"]
    } else {
        &["docker", "podman"]
    };
    std::env::split_paths(path).any(|dir| names.iter().any(|name| dir.join(name).is_file()))
}

fn default_locations() -> Vec<PathBuf> {
    if cfg!(windows) {
        let program_files = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        vec![program_files.join(r"Docker\Docker\Docker Desktop.exe")]
    } else {
        let mut paths = vec![Path::new("/var/run/docker.sock").to_path_buf()];
        paths.extend(crate::engine::podman_sockets());
        paths
    }
}

#[cfg(test)]
mod tests {
    use std::fmt;

    use super::*;

    /// Error con otro dentro, como los de hyper.
    #[derive(Debug)]
    struct Wrapper(std::io::Error);

    impl fmt::Display for Wrapper {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "client error (Connect)")
        }
    }

    impl StdError for Wrapper {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            Some(&self.0)
        }
    }

    fn wrapped(kind: ErrorKind) -> Wrapper {
        Wrapper(std::io::Error::from(kind))
    }

    #[test]
    fn permission_denied_inside_the_chain_means_no_access() {
        let error = wrapped(ErrorKind::PermissionDenied);
        assert_eq!(classify(&error, true), Some(Availability::PermissionDenied));
    }

    #[test]
    fn a_refused_connection_means_stopped_or_not_installed() {
        let error = wrapped(ErrorKind::ConnectionRefused);
        assert_eq!(classify(&error, true), Some(Availability::DaemonStopped));
        assert_eq!(classify(&error, false), Some(Availability::NotInstalled));
    }

    #[test]
    fn a_missing_socket_means_stopped() {
        let error = bollard::errors::Error::SocketNotFoundError("/var/run/docker.sock".into());
        assert_eq!(classify(&error, true), Some(Availability::DaemonStopped));
    }

    #[test]
    fn errors_of_the_daemon_are_not_about_availability() {
        let error = bollard::errors::Error::DockerResponseServerError {
            status_code: 500,
            message: "permission denied while removing".into(),
        };
        assert_eq!(classify(&error, true), None);
    }

    #[test]
    fn the_text_is_used_when_the_cause_is_lost() {
        let error = std::io::Error::other("dial unix /var/run/docker.sock: permission denied");
        assert_eq!(classify(&error, true), Some(Availability::PermissionDenied));
    }

    #[test]
    fn the_cli_is_found_in_the_path() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().to_path_buf();
        let name = if cfg!(windows) {
            "docker.exe"
        } else {
            "docker"
        };
        std::fs::write(dir.join(name), b"").unwrap();
        let path = std::env::join_paths([dir.clone()]).unwrap();
        assert!(in_path(&path));
        let empty = std::env::join_paths([dir.join("missing")]).unwrap();
        assert!(!in_path(&empty));
    }
}
