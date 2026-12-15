//! Inventario falso para los tests: nunca se leen los paquetes del equipo ni se abre nada.

use std::sync::Mutex;

use midiskscope_apps::{App, Inventory, Source, Uninstall};
use midiskscope_core::CancelToken;

/// Devuelve `apps` y apunta los desinstaladores que se piden.
pub struct FakeInventory {
    pub apps: Mutex<Vec<App>>,
    /// Nombres de las aplicaciones cuyo desinstalador se ha pedido.
    pub opened: Mutex<Vec<String>>,
    /// Veces que se han leído.
    pub loads: Mutex<usize>,
}

impl FakeInventory {
    pub fn new(apps: Vec<App>) -> Self {
        Self {
            apps: Mutex::new(apps),
            opened: Mutex::new(Vec::new()),
            loads: Mutex::new(0),
        }
    }
}

impl Inventory for FakeInventory {
    fn load(&self, _: &CancelToken) -> Vec<App> {
        *self.loads.lock().unwrap() += 1;
        self.apps.lock().unwrap().clone()
    }

    fn open_uninstaller(&self, app: &App) -> Result<(), String> {
        match &app.uninstall {
            Uninstall::Program(_) => {
                self.opened.lock().unwrap().push(app.name.clone());
                Ok(())
            }
            _ => Err(format!("{}: no hay desinstalador", app.name)),
        }
    }
}

const DAY: i64 = 86_400;

pub fn app(name: &str, size: Option<u64>, source: Source) -> App {
    let package = name.to_lowercase().replace(' ', "-");
    let uninstall = match source {
        Source::Windows => Uninstall::Program(format!(r"C:\Program Files\{name}\uninstall.exe")),
        Source::Flatpak => Uninstall::Command(format!("flatpak uninstall {package}")),
        Source::Snap => Uninstall::Command(format!("sudo snap remove {package}")),
        _ => Uninstall::Command(format!("sudo apt remove {package}")),
    };
    App {
        name: name.to_owned(),
        version: "1.0".to_owned(),
        publisher: Some(format!("{name} Inc.")),
        size,
        source,
        installed: Some(1_780_000_000 - DAY * size.unwrap_or(0) as i64 % 400),
        package,
        uninstall,
    }
}

/// Como en el diseño: varias fuentes y una aplicación de tamaño desconocido.
pub fn apps() -> Vec<App> {
    const MIB: u64 = 1024 * 1024;
    vec![
        app("Steam", Some(1946 * MIB), Source::Flatpak),
        app("fprintd", None, Source::Apt),
        app("LibreOffice", Some(1126 * MIB), Source::Apt),
        app("Android Studio", Some(3481 * MIB), Source::Flatpak),
        app("Blender", Some(389 * MIB), Source::Snap),
        app("Visual Studio Code", Some(412 * MIB), Source::Apt),
    ]
}
