//! Reglas de limpieza declarativas (`rules/*.toml`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::admin::{windows_dir, AdminTask};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Risk {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    #[default]
    Files,
    /// La papelera del usuario.
    Trash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Select {
    /// Cada hijo directo de la carpeta, entero o nada.
    #[default]
    Entries,
    /// Cada archivo, a cualquier profundidad.
    Files,
}

/// Aplicación que debe estar cerrada para aplicar la regla.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppCondition {
    pub name: String,
    pub(crate) processes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) struct Target {
    pub path: String,
    #[serde(default)]
    pub select: Select,
    #[serde(default)]
    min_age_hours: u64,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
}

impl Target {
    pub fn min_age(&self) -> Duration {
        Duration::from_secs(self.min_age_hours * 3600)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub risk: Risk,
    /// Marcada por defecto.
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub(crate) kind: Kind,
    /// Operación del auxiliar elevado que la ejecuta.
    pub admin: Option<AdminTask>,
    pub app: Option<AppCondition>,
    #[serde(default, rename = "target")]
    pub(crate) targets: Vec<Target>,
}

impl Rule {
    /// Reglas de un archivo TOML.
    pub fn parse(source: &str) -> Result<Vec<Self>, toml::de::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            rule: Vec<Rule>,
        }
        Ok(toml::from_str::<File>(source)?.rule)
    }

    /// No puede pasar por la papelera: es la propia papelera o la ejecuta el sistema.
    pub fn is_permanent_only(&self) -> bool {
        self.admin.is_some() || self.kind == Kind::Trash
    }
}

// Los .toml van embebidos: un fallo aquí es de programación y lo detectan los tests.

pub fn linux_rules() -> Vec<Rule> {
    Rule::parse(include_str!("../rules/linux.toml")).expect("linux.toml no válido")
}

pub fn windows_rules() -> Vec<Rule> {
    Rule::parse(include_str!("../rules/windows.toml")).expect("windows.toml no válido")
}

pub fn rules_for_this_system() -> Vec<Rule> {
    if cfg!(windows) {
        windows_rules()
    } else {
        linux_rules()
    }
}

/// Carpetas que sustituyen a `{nombre}` en las rutas de las reglas.
#[derive(Clone, Debug, Default)]
pub struct Places(HashMap<&'static str, PathBuf>);

impl Places {
    pub fn for_this_system() -> Self {
        let mut places = std::env::home_dir()
            .filter(|home| home.is_absolute() && home.parent().is_some())
            .map(|home| Self::for_home(&home))
            .unwrap_or_default();
        if cfg!(windows) {
            // Un %TEMP% que apunte a otra cosa (`C:\`, el home…) no es una carpeta de temporales.
            let temp = std::env::temp_dir();
            let is_temp = temp.file_name().is_some_and(|name| {
                name.eq_ignore_ascii_case("temp") || name.eq_ignore_ascii_case("tmp")
            });
            if is_temp {
                places.0.insert("temp", temp);
            }
            if let Some(windows) = windows_dir() {
                places.0.insert("windows", windows);
            }
        }
        places
    }

    /// Carpetas habituales dentro de `home`. No se mira `$XDG_CACHE_HOME` ni similares: un
    /// valor equivocado convertiría en «caché» cualquier carpeta.
    pub fn for_home(home: &Path) -> Self {
        Self(HashMap::from([
            ("home", home.to_owned()),
            ("cache", home.join(".cache")),
            ("config", home.join(".config")),
            ("data", home.join(".local").join("share")),
            ("app_data", home.join("AppData").join("Roaming")),
            ("local_app_data", home.join("AppData").join("Local")),
        ]))
    }

    /// Carpetas que existen y encajan con `pattern`. Nunca pasa a través de enlaces.
    pub(crate) fn resolve(&self, pattern: &str) -> Vec<PathBuf> {
        let (mut found, rest) = match pattern.strip_prefix('{').and_then(|p| p.split_once('}')) {
            Some((name, rest)) => match self.0.get(name) {
                Some(place) => (vec![place.clone()], rest),
                None => return Vec::new(),
            },
            None => (vec![PathBuf::from("/")], pattern),
        };
        for part in rest.split('/').filter(|part| !part.is_empty()) {
            found = found
                .iter()
                .flat_map(|dir| {
                    if part == "*" {
                        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
                        let mut children: Vec<_> = entries.map(|entry| entry.path()).collect();
                        children.sort();
                        children
                    } else {
                        vec![dir.join(part)]
                    }
                })
                .filter(|path| is_real_dir(path))
                .collect();
        }
        found.retain(|path| is_real_dir(path));
        found
    }
}

fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}
