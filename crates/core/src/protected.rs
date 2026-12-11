use std::path::{Component, Path, PathBuf};

/// Rutas que la aplicación nunca borra (PLANIFICACION.md §7).
///
/// Una ruta está protegida si cae dentro de un árbol del sistema, si es una carpeta
/// protegida exacta (el home, un punto de montaje…) o si contiene cualquiera de ellas.
#[derive(Clone, Debug, Default)]
pub struct ProtectedPaths {
    /// Protegidas con todo su contenido.
    trees: Vec<PathBuf>,
    /// Protegidas ellas, pero no su contenido.
    exact: Vec<PathBuf>,
    /// Carpetas cuyos hijos directos se protegen: los homes de los usuarios.
    parents: Vec<PathBuf>,
    /// Excepciones dentro de `trees`: los medios extraíbles se montan en `/run/media`.
    allowed: Vec<PathBuf>,
}

impl ProtectedPaths {
    /// Rutas protegidas de esta máquina, incluidos los puntos de montaje actuales.
    pub fn for_this_system() -> Self {
        let mut paths = Self::platform();
        paths.exact.extend(std::env::home_dir());
        paths.exact.extend(mount_points());
        paths
    }

    #[cfg(not(windows))]
    fn platform() -> Self {
        let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect();
        Self {
            trees: paths(&[
                "/bin", "/boot", "/dev", "/etc", "/lib", "/lib32", "/lib64", "/opt", "/proc",
                "/root", "/run", "/sbin", "/snap", "/sys", "/usr", "/var",
            ]),
            exact: paths(&["/", "/home", "/media", "/mnt", "/srv", "/tmp", "/run/media"]),
            parents: paths(&["/home"]),
            allowed: paths(&["/run/media"]),
        }
    }

    #[cfg(windows)]
    fn platform() -> Self {
        let var = |name: &str, default: &str| {
            std::env::var_os(name).map_or_else(|| PathBuf::from(default), PathBuf::from)
        };
        let drive = var("SystemDrive", "C:").join("\\");
        let users = drive.join("Users");
        Self {
            trees: vec![
                var("SystemRoot", r"C:\Windows"),
                var("ProgramFiles", r"C:\Program Files"),
                var("ProgramFiles(x86)", r"C:\Program Files (x86)"),
                var("ProgramW6432", r"C:\Program Files"),
                var("ProgramData", r"C:\ProgramData"),
                drive.join("Boot"),
                drive.join("EFI"),
                drive.join("Recovery"),
                drive.join("$Recycle.Bin"),
                drive.join("System Volume Information"),
                drive.join("pagefile.sys"),
                drive.join("hiberfil.sys"),
                drive.join("swapfile.sys"),
                drive.join("bootmgr"),
            ],
            exact: vec![users.clone()],
            parents: vec![users],
            allowed: Vec::new(),
        }
    }

    /// `true` si `path` no se puede borrar. Ante la duda (ruta relativa o con `..`), también.
    pub fn is_protected(&self, path: &Path) -> bool {
        let unsafe_form = !path.is_absolute()
            || path.file_name().is_none()
            || path.components().any(|c| matches!(c, Component::ParentDir));
        if unsafe_form {
            return true;
        }
        // Una carpeta intermedia puede ser un enlace hacia el sistema: se comprueba también
        // la ruta real. El último componente no se resuelve, porque se borra el enlace.
        self.matches(path) || resolve_parent(path).is_some_and(|real| self.matches(&real))
    }

    fn matches(&self, path: &Path) -> bool {
        let in_tree = self.trees.iter().any(|tree| is_within(path, tree))
            && !self
                .allowed
                .iter()
                .any(|allowed| is_within(path, allowed) && !is_within(allowed, path));
        let is_child = |parent: &PathBuf| {
            path.parent()
                .is_some_and(|p| is_within(p, parent) && is_within(parent, p))
        };
        in_tree
            || self.parents.iter().any(is_child)
            || self
                .exact
                .iter()
                .chain(&self.trees)
                .any(|protected| is_within(protected, path))
    }
}

/// `true` si `path` es `base` o está dentro. En Windows no distingue mayúsculas.
pub(crate) fn is_within(path: &Path, base: &Path) -> bool {
    let mut components = path.components();
    base.components().all(|expected| {
        components.next().is_some_and(|actual| {
            if cfg!(windows) {
                actual
                    .as_os_str()
                    .eq_ignore_ascii_case(expected.as_os_str())
            } else {
                actual == expected
            }
        })
    })
}

fn resolve_parent(path: &Path) -> Option<PathBuf> {
    let real = path.parent()?.canonicalize().ok()?;
    // En Windows `canonicalize` devuelve rutas `\\?\C:\…`.
    let real = match real.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(simple) if cfg!(windows) && !simple.starts_with("UNC") => PathBuf::from(simple),
        _ => real,
    };
    Some(real.join(path.file_name()?))
}

#[cfg(target_os = "linux")]
fn mount_points() -> Vec<PathBuf> {
    std::fs::read_to_string("/proc/self/mounts")
        .map(|mounts| parse_mounts(&mounts))
        .unwrap_or_default()
}

#[cfg(not(target_os = "linux"))]
fn mount_points() -> Vec<PathBuf> {
    Vec::new()
}

/// Puntos de montaje de `/proc/self/mounts`, que escapa espacios y similares en octal.
#[cfg(any(target_os = "linux", test))]
fn parse_mounts(mounts: &str) -> Vec<PathBuf> {
    mounts
        .lines()
        .filter_map(|line| line.split(' ').nth(1))
        .map(|path| {
            let path = path
                .replace(r"\040", " ")
                .replace(r"\011", "\t")
                .replace(r"\012", "\n")
                .replace(r"\134", r"\");
            PathBuf::from(path)
        })
        .collect()
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    fn protected() -> ProtectedPaths {
        let mut paths = ProtectedPaths::platform();
        paths.exact.push("/home/ana".into());
        paths.exact.push("/home/ana/nas".into());
        paths
    }

    #[test]
    fn system_home_and_mount_points_are_protected() {
        for path in [
            "/",
            "/usr",
            "/usr/lib/x",
            "/etc/passwd",
            "/home",
            "/home/ana",
            "/home/otra",
            "/home/ana/nas",
            "/var/lib/dpkg/status-old",
            "/tmp",
            "/run/media",
            "/run/user/1000",
        ] {
            assert!(protected().is_protected(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn user_files_and_removable_media_are_not_protected() {
        for path in [
            "/home/ana/Videos",
            "/home/ana/nas2",
            "/home/ana/nas/copia.zip",
            "/tmp/algo",
            "/media/ana/USB/a.iso",
            "/run/media/ana/USB/a.iso",
            "/usrlocal/x",
        ] {
            assert!(!protected().is_protected(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn a_folder_that_contains_a_mount_point_is_protected() {
        let mut paths = protected();
        paths.exact.push("/home/ana/discos/backup".into());
        assert!(paths.is_protected(Path::new("/home/ana/discos")));
    }

    #[test]
    fn relative_and_unnormalized_paths_are_protected() {
        for path in ["Videos", "./Videos", "/home/ana/../../etc", ""] {
            assert!(protected().is_protected(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn a_symlinked_parent_cannot_reach_the_system() {
        let dir = std::env::temp_dir().join(format!("midiskscope-link-{}", std::process::id()));
        std::os::unix::fs::symlink("/usr", &dir).unwrap();
        let through_link = protected().is_protected(&dir.join("share"));
        let the_link = protected().is_protected(&dir);
        std::fs::remove_file(&dir).unwrap();
        assert!(through_link);
        assert!(!the_link, "borrar el propio enlace es seguro");
    }

    #[test]
    fn mounts_are_unescaped() {
        assert_eq!(
            parse_mounts("/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /media/ana/Mi\\040Disco vfat rw 0 0"),
            [PathBuf::from("/"), PathBuf::from("/media/ana/Mi Disco")]
        );
    }
}
