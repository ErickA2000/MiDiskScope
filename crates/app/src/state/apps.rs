//! Aplicaciones instaladas. Solo se leen: nunca se desinstala desde aquí (DISENO.md §4.4).

use std::sync::Arc;

use gpui_kit::{AppContext as _, Context};
use midiskscope_apps::{App, Inventory, SystemInventory};
use midiskscope_core::CancelToken;

use super::{AppState, StateEvent};

pub struct AppsState {
    inventory: Arc<dyn Inventory>,
    /// `None` hasta la primera lectura.
    pub apps: Option<Arc<Vec<App>>>,
    pub loading: Option<CancelToken>,
    /// Número de la última lectura pedida.
    load_id: u64,
}

/// Para los tests: ninguna aplicación.
struct Missing;

impl Inventory for Missing {
    fn load(&self, _: &CancelToken) -> Vec<App> {
        Vec::new()
    }

    fn open_uninstaller(&self, app: &App) -> Result<(), String> {
        Err(format!("{}: sin desinstalador", app.name))
    }
}

impl Default for AppsState {
    fn default() -> Self {
        // Los tests no deben leer los paquetes del equipo.
        let inventory: Arc<dyn Inventory> = if cfg!(test) {
            Arc::new(Missing)
        } else {
            Arc::new(SystemInventory)
        };
        Self::with_inventory(inventory)
    }
}

impl AppsState {
    pub fn with_inventory(inventory: Arc<dyn Inventory>) -> Self {
        Self {
            inventory,
            apps: None,
            loading: None,
            load_id: 0,
        }
    }
}

impl AppState {
    /// Lee las aplicaciones en segundo plano, en lugar de la lectura anterior.
    pub fn load_apps(&mut self, cx: &mut Context<Self>) {
        if let Some(loading) = self.apps.loading.take() {
            loading.cancel();
        }
        let cancel = CancelToken::new();
        self.apps.loading = Some(cancel.clone());
        self.apps.load_id += 1;
        let id = self.apps.load_id;
        cx.notify();
        let inventory = self.apps.inventory.clone();
        let work = cx.background_spawn(async move {
            let apps = inventory.load(&cancel);
            (!cancel.is_cancelled()).then_some(apps)
        });
        cx.spawn(async move |this, cx| {
            let apps = work.await;
            let _ = this.update(cx, |this, cx| {
                // Si se pidió otra lectura entretanto, esta ya no cuenta.
                if this.apps.load_id != id {
                    return;
                }
                this.apps.loading = None;
                if let Some(apps) = apps {
                    this.apps.apps = Some(Arc::new(apps));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Abre el desinstalador del sistema (Windows). Si falla, lo avisa la ventana.
    pub fn open_uninstaller(&mut self, app: &App, cx: &mut Context<Self>) {
        if let Err(error) = self.apps.inventory.open_uninstaller(app) {
            tracing::warn!(app = app.name, %error, "no se pudo abrir el desinstalador");
            cx.emit(StateEvent::UninstallerFailed(app.name.clone(), error));
        }
    }
}

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
mod tests;
