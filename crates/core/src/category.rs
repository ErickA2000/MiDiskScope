use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::protected::is_within;

/// Tipo de contenido de un archivo (DISENO.md §2.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Category {
    Video,
    Image,
    Audio,
    Document,
    Code,
    Archive,
    Binary,
    Cache,
    System,
    #[default]
    Other,
}

impl Category {
    pub const COUNT: usize = 10;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Video,
        Self::Image,
        Self::Audio,
        Self::Document,
        Self::Code,
        Self::Archive,
        Self::Binary,
        Self::Cache,
        Self::System,
        Self::Other,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Categoría según la extensión, sin distinguir mayúsculas.
    pub fn from_file_name(name: &OsStr) -> Self {
        let Some(extension) = Path::new(name).extension().and_then(OsStr::to_str) else {
            return Self::Other;
        };
        match extension.to_ascii_lowercase().as_str() {
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg"
            | "ogv" | "3gp" | "vob" | "m2ts" => Self::Video,
            "jpg" | "jpeg" | "png" | "gif" | "heic" | "heif" | "cr2" | "cr3" | "nef" | "arw"
            | "dng" | "orf" | "psd" | "xcf" | "webp" | "avif" | "bmp" | "tif" | "tiff" | "svg"
            | "ico" => Self::Image,
            "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff" | "mid" => {
                Self::Audio
            }
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "md" | "txt" | "rtf" | "epub" | "mobi" | "csv" | "tex" => Self::Document,
            "rs" | "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "py" | "json" | "c" | "h"
            | "cpp" | "cc" | "hpp" | "cs" | "go" | "java" | "kt" | "rb" | "php" | "swift"
            | "sh" | "ps1" | "html" | "css" | "scss" | "vue" | "svelte" | "sql" | "toml"
            | "yaml" | "yml" | "xml" | "lua" | "dart" | "map" | "ipynb" => Self::Code,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "iso" | "img"
            | "deb" | "rpm" | "cab" | "lz4" | "br" => Self::Archive,
            "exe" | "msi" | "appimage" | "so" | "dll" | "bin" | "sys" | "dylib" | "a" | "lib"
            | "o" | "rlib" | "rmeta" | "pdb" | "wasm" | "class" | "jar" | "apk" | "pyc"
            | "node" => Self::Binary,
            "tmp" | "temp" | "cache" => Self::Cache,
            _ => Self::Other,
        }
    }
}

/// Carpetas cuyo contenido pertenece entero a una categoría, sea cual sea su extensión.
#[derive(Clone, Debug, Default)]
pub struct CategoryRules {
    system: Vec<PathBuf>,
    cache: Vec<PathBuf>,
}

impl CategoryRules {
    pub fn new(system: Vec<PathBuf>, cache: Vec<PathBuf>) -> Self {
        Self { system, cache }
    }

    /// Rutas de sistema y de caché de esta máquina.
    pub fn for_this_system() -> Self {
        #[cfg(windows)]
        {
            let var = |name| std::env::var_os(name).map(PathBuf::from);
            let windows = var("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
            let mut cache = vec![windows.join("Temp"), windows.join("SoftwareDistribution")];
            cache.extend(var("TEMP"));
            Self::new(vec![windows], cache)
        }
        #[cfg(not(windows))]
        {
            let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect();
            Self::new(
                paths(&[
                    "/bin", "/boot", "/etc", "/lib", "/lib32", "/lib64", "/sbin", "/usr", "/var",
                ]),
                paths(&["/tmp", "/var/tmp", "/var/cache"]),
            )
        }
    }

    /// Categoría que fija la carpeta `path` para todo su contenido, si fija alguna.
    ///
    /// Solo mira la propia carpeta: el escáner hereda el valor al bajar.
    pub fn for_dir(&self, path: &Path) -> Option<Category> {
        let is = |list: &[PathBuf]| list.iter().any(|p| p == path);
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        let is_cache_name = [".cache", "cache", "caches", ".npm", "temp", ".tmp"]
            .iter()
            .any(|cache| name.eq_ignore_ascii_case(cache));
        if is_cache_name || is(&self.cache) {
            Some(Category::Cache)
        } else if is(&self.system) {
            Some(Category::System)
        } else {
            None
        }
    }

    /// Categoría que ya trae impuesta la raíz de un escaneo por estar dentro de otra carpeta.
    pub fn for_root(&self, root: &Path) -> Option<Category> {
        root.ancestors()
            .find_map(|path| self.for_dir(path))
            .or_else(|| {
                self.system
                    .iter()
                    .any(|system| is_within(root, system))
                    .then_some(Category::System)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_is_case_insensitive() {
        for (name, category) in [
            ("viaje.MKV", Category::Video),
            ("foto.JpG", Category::Image),
            ("App.AppImage", Category::Binary),
            ("copia.tar.gz", Category::Archive),
            ("sin_extension", Category::Other),
            (".gitignore", Category::Other),
        ] {
            assert_eq!(
                Category::from_file_name(OsStr::new(name)),
                category,
                "{name}"
            );
        }
    }

    #[test]
    fn index_matches_position_in_all() {
        for (index, category) in Category::ALL.into_iter().enumerate() {
            assert_eq!(category.index(), index);
        }
    }

    #[test]
    fn folders_impose_cache_and_system() {
        let rules = CategoryRules::new(vec!["/usr".into()], vec!["/tmp".into()]);
        let dir = |path: &str| rules.for_dir(Path::new(path));
        assert_eq!(dir("/home/ana/.cache"), Some(Category::Cache));
        assert_eq!(dir("/tmp"), Some(Category::Cache));
        assert_eq!(dir("/usr"), Some(Category::System));
        assert_eq!(dir("/home/ana"), None);
        assert_eq!(
            rules.for_root(Path::new("/usr/share")),
            Some(Category::System)
        );
        assert_eq!(rules.for_root(Path::new("/home/ana")), None);
    }
}
