//! Utilidades de los tests de reglas. Todo ocurre dentro de un `TempDir` que hace de home.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use midiskscope_cleaner::{analyze, Places, Rule, RuleAnalysis};
use midiskscope_core::CancelToken;
use tempfile::TempDir;

/// Una regla de un solo destino: `{cache}/app`, un hijo cada vez.
pub const APP_RULE: &str = r#"
[[rule]]
id = "app"
risk = "low"
selected = true

[[rule.target]]
path = "{cache}/app"
"#;

/// `APP_RULE` con más campos en su destino.
pub fn with_target(extra: &str) -> String {
    format!("{APP_RULE}{extra}\n")
}

pub fn rules(source: &str) -> Vec<Rule> {
    Rule::parse(source).expect("TOML de prueba válido")
}

/// Home vacío con `.cache` creada.
pub fn home() -> TempDir {
    let home = TempDir::new().unwrap();
    fs::create_dir_all(home.path().join(".cache")).unwrap();
    home
}

pub fn places(home: &TempDir) -> Places {
    Places::for_home(home.path())
}

pub fn cache(home: &TempDir) -> PathBuf {
    home.path().join(".cache/app")
}

/// Crea `path` con `bytes` bytes, y sus carpetas.
pub fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

pub fn analyze_now(source: &str, home: &TempDir) -> Vec<RuleAnalysis> {
    analyze(
        &rules(source),
        &places(home),
        SystemTime::now(),
        &CancelToken::new(),
    )
}

/// Rutas de las unidades, ordenadas.
pub fn unit_paths(analysis: &RuleAnalysis) -> Vec<PathBuf> {
    let mut paths: Vec<_> = analysis.units.iter().map(|u| u.path.clone()).collect();
    paths.sort();
    paths
}

/// Nombre del proceso actual, tal como lo ve la comprobación de aplicaciones abiertas.
#[cfg(target_os = "linux")]
pub fn own_process_name() -> String {
    fs::read_to_string("/proc/self/comm")
        .unwrap()
        .trim()
        .to_lowercase()
}

/// Con permisos de superusuario los permisos de carpeta no impiden nada.
#[cfg(unix)]
pub fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt as _;
    fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}
