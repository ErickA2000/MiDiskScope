use std::ffi::OsStr;
use std::fs::Metadata;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Datos de un archivo que dependen del sistema operativo.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileInfo {
    pub size: u64,
    pub disk: u64,
    pub modified: i64,
    /// Sistema de archivos; 0 si no se conoce.
    pub device: u64,
    /// Identidad del archivo si tiene más de un nombre.
    pub hard_link: Option<(u64, u64)>,
}

impl FileInfo {
    pub fn new(path: &Path, metadata: &Metadata) -> Self {
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |elapsed| elapsed.as_secs() as i64);
        let mut info = Self {
            size: if metadata.is_dir() { 0 } else { metadata.len() },
            modified,
            ..Self::default()
        };
        info.add_system_data(path, metadata);
        info
    }

    #[cfg(unix)]
    fn add_system_data(&mut self, _: &Path, metadata: &Metadata) {
        use std::os::unix::fs::MetadataExt as _;
        self.disk = metadata.blocks() * 512;
        self.device = metadata.dev();
        self.hard_link =
            (!metadata.is_dir() && metadata.nlink() > 1).then(|| (metadata.dev(), metadata.ino()));
    }

    #[cfg(windows)]
    fn add_system_data(&mut self, path: &Path, metadata: &Metadata) {
        if !metadata.is_file() || metadata.len() == 0 {
            return;
        }
        self.disk = filesize::file_real_size(path).unwrap_or(metadata.len());
        // En Windows no hay otra forma estable de conocer los hard links que abrir el archivo.
        let information = winapi_util::Handle::from_path_any(path)
            .and_then(|handle| winapi_util::file::information(&handle));
        self.hard_link = information
            .ok()
            .filter(|info| info.number_of_links() > 1)
            .map(|info| (info.volume_serial_number(), info.file_index()));
    }

    #[cfg(not(any(unix, windows)))]
    fn add_system_data(&mut self, _: &Path, _: &Metadata) {
        self.disk = self.size;
    }
}

/// Si un archivo está oculto: su nombre empieza por `.` o, en Windows, tiene el atributo de
/// oculto. Es lo mismo que salta la búsqueda de proyectos.
pub fn is_hidden(name: &OsStr, path: &Path) -> bool {
    name.as_encoded_bytes().starts_with(b".") || has_hidden_attribute(path)
}

#[cfg(windows)]
fn has_hidden_attribute(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

#[cfg(not(windows))]
fn has_hidden_attribute(_: &Path) -> bool {
    false
}
