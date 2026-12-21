//! Ajustes del usuario, guardados en `settings.json` de su carpeta de configuración
//! (DISENO.md §4.7).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui_kit::{App, Global};
use midiskscope_cleaner::DeleteMode;
use midiskscope_node::{Programs, ToolKind};
use midiskscope_scanner::ScanOptions;
use serde::{Deserialize, Serialize};

use crate::i18n::LanguagePreference;
use crate::theme::ThemePreference;
use crate::window_geometry::WindowGeometry;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: LanguagePreference,
    pub theme: ThemePreference,
    /// Carpetas que el escaneo no recorre.
    pub excluded: Vec<PathBuf>,
    /// Si el escaneo entra en otras unidades montadas dentro de la carpeta.
    pub cross_file_systems: bool,
    /// Guardar el último escaneo de cada carpeta para compararlo con el siguiente.
    pub keep_history: bool,
    /// Windows: leer la MFT al escanear una unidad NTFS entera (Fase 7). Solo funciona con la
    /// aplicación abierta como administrador; si no, se hace el escaneo normal.
    pub fast_ntfs: bool,
    /// Tamaño y posición de la ventana al salir (MEJORAS C1).
    pub window: Option<WindowGeometry>,
    /// Carpeta que escanea «Escanear» en la pantalla de inicio; `None`, la personal (C7).
    pub start_folder: Option<PathBuf>,
    /// Opción con la que empiezan los diálogos de borrado (C7).
    pub delete_mode: DeletePreference,
    /// Si se apaga, el escaneo salta los archivos y carpetas ocultos (C10).
    pub show_hidden: bool,
    /// Dirección del daemon de Docker; `None`, la de la CLI de docker (C10).
    pub docker_host: Option<String>,
    /// Ejecutables de npm y pnpm; `None`, los del `PATH` (C10).
    pub npm_path: Option<PathBuf>,
    pub pnpm_path: Option<PathBuf>,
}

/// Modo de borrado por defecto. Cada diálogo deja cambiarlo antes de confirmar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeletePreference {
    #[default]
    Trash,
    Permanent,
}

impl DeletePreference {
    pub const ALL: [Self; 2] = [Self::Trash, Self::Permanent];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Trash => "settings-delete-trash",
            Self::Permanent => "settings-delete-permanent",
        }
    }

    pub fn mode(self) -> DeleteMode {
        match self {
            Self::Trash => DeleteMode::ToTrash,
            Self::Permanent => DeleteMode::Permanent,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: LanguagePreference::System,
            theme: ThemePreference::System,
            excluded: Vec::new(),
            cross_file_systems: false,
            keep_history: true,
            fast_ntfs: false,
            window: None,
            start_folder: None,
            delete_mode: DeletePreference::Trash,
            show_hidden: true,
            docker_host: None,
            npm_path: None,
            pnpm_path: None,
        }
    }
}

/// Ajustes activos y el archivo donde se guardan (`None` en los tests).
struct Store {
    settings: Settings,
    file: Option<PathBuf>,
}

impl Global for Store {}

/// Archivo de ajustes del usuario. Los tests nunca leen ni escriben el del equipo.
pub fn settings_file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(dirs::config_dir()?.join("midiskscope/settings.json"))
}

pub fn init(cx: &mut App) {
    let file = settings_file();
    let settings = file.as_deref().map(Settings::load).unwrap_or_default();
    cx.set_global(Store { settings, file });
}

/// Usa `file` como archivo de ajustes, cargándolo si existe.
#[cfg(test)]
pub fn init_with_file(file: PathBuf, cx: &mut App) {
    let settings = Settings::load(&file);
    cx.set_global(Store {
        settings,
        file: Some(file),
    });
}

impl Settings {
    /// Ajustes activos; los predeterminados si aún no se han cargado.
    pub fn get(cx: &App) -> Settings {
        cx.try_global::<Store>()
            .map(|store| store.settings.clone())
            .unwrap_or_default()
    }

    /// Cambia los ajustes activos y los guarda. Un fallo al guardar no se pierde: queda en el
    /// registro, y el cambio se aplica igual en esta sesión.
    pub fn update(cx: &mut App, f: impl FnOnce(&mut Settings)) {
        if !cx.has_global::<Store>() {
            cx.set_global(Store {
                settings: Settings::default(),
                file: None,
            });
        }
        let store = cx.global_mut::<Store>();
        f(&mut store.settings);
        if let Some(file) = &store.file {
            if let Err(error) = store.settings.save(file) {
                tracing::warn!(
                    "no se pudieron guardar los ajustes en {}: {error}",
                    file.display()
                );
            }
        }
    }

    /// Lee `file`. Si no existe o no se puede leer, los predeterminados.
    pub fn load(file: &Path) -> Self {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                tracing::warn!(
                    "no se pudieron leer los ajustes de {}: {error}",
                    file.display()
                );
                return Self::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|error| {
            tracing::warn!("ajustes no válidos en {}: {error}", file.display());
            Self::default()
        })
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let temporary = file.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_string_pretty(self)?)?;
        // Renombrar es atómico: un cierre a medias nunca deja el archivo cortado.
        fs::rename(&temporary, file)
    }

    /// La carpeta de inicio del escaneo: la elegida o `home`.
    pub fn start_folder(&self, home: &Path) -> PathBuf {
        self.start_folder.clone().unwrap_or_else(|| home.to_owned())
    }

    pub fn scan_options(&self) -> ScanOptions {
        ScanOptions {
            cross_file_systems: self.cross_file_systems,
            excluded: self.excluded.clone(),
            fast_ntfs: self.fast_ntfs,
            skip_hidden: !self.show_hidden,
        }
    }

    /// Dónde buscar npm y pnpm.
    pub fn programs(&self) -> Programs {
        Programs {
            npm: self.npm_path.clone(),
            pnpm: self.pnpm_path.clone(),
        }
    }

    /// La ruta elegida para `kind`.
    pub fn tool_path(&self, kind: ToolKind) -> Option<&PathBuf> {
        match kind {
            ToolKind::Npm => self.npm_path.as_ref(),
            ToolKind::Pnpm => self.pnpm_path.as_ref(),
        }
    }

    /// Añade una carpeta excluida si no estaba. Devuelve si se añadió.
    pub fn exclude(&mut self, path: PathBuf) -> bool {
        if self.excluded.contains(&path) {
            return false;
        }
        self.excluded.push(path);
        self.excluded.sort();
        true
    }
}

#[cfg(test)]
mod tests;
