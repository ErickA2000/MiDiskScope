//! Acceso a las aplicaciones instaladas detrás de un trait, para probar la interfaz sin tocar
//! el equipo.

use midiskscope_core::CancelToken;

use crate::model::App;
#[cfg(windows)]
use crate::model::Uninstall;

pub trait Inventory: Send + Sync {
    /// Todas las aplicaciones que se encuentren. Puede tardar.
    fn load(&self, cancel: &CancelToken) -> Vec<App>;
    /// Abre el desinstalador del sistema (solo Windows). Nunca desinstala por su cuenta.
    fn open_uninstaller(&self, app: &App) -> Result<(), String>;
}

/// Las aplicaciones de este equipo.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemInventory;

impl Inventory for SystemInventory {
    fn load(&self, cancel: &CancelToken) -> Vec<App> {
        #[cfg(windows)]
        let apps = crate::windows::load(cancel);
        #[cfg(not(windows))]
        let apps = crate::linux::load(cancel);
        tracing::info!(count = apps.len(), "aplicaciones leídas");
        apps
    }

    fn open_uninstaller(&self, app: &App) -> Result<(), String> {
        #[cfg(windows)]
        if let Uninstall::Program(command) = &app.uninstall {
            return crate::windows::open_uninstaller(command);
        }
        Err(format!("{}: no hay desinstalador que abrir", app.name))
    }
}
