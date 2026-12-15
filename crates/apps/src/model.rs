//! Aplicaciones tal como las muestra la interfaz (DISENO.md §2 y §4.4).

/// De dónde viene una aplicación.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    Apt,
    Dnf,
    Pacman,
    Flatpak,
    Snap,
    AppImage,
    Windows,
}

impl Source {
    pub const ALL: [Self; 7] = [
        Self::Apt,
        Self::Dnf,
        Self::Pacman,
        Self::Flatpak,
        Self::Snap,
        Self::AppImage,
        Self::Windows,
    ];

    /// Nombre corto, igual en todos los idiomas.
    pub fn name(self) -> &'static str {
        match self {
            Self::Apt => "apt",
            Self::Dnf => "dnf",
            Self::Pacman => "pacman",
            Self::Flatpak => "flatpak",
            Self::Snap => "snap",
            Self::AppImage => "AppImage",
            Self::Windows => "Windows",
        }
    }
}

/// Cómo se desinstala. La aplicación nunca lo hace por su cuenta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Uninstall {
    /// Comando sugerido para copiar y ejecutar en una terminal (Linux).
    Command(String),
    /// Desinstalador del sistema (`UninstallString` del registro de Windows).
    Program(String),
    /// No se sabe cómo.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub version: String,
    pub publisher: Option<String>,
    /// En bytes. `None` si no se conoce.
    pub size: Option<u64>,
    pub source: Source,
    /// Segundos desde 1970.
    pub installed: Option<i64>,
    /// Paquete, identificador de flatpak, ruta del AppImage o clave del registro.
    pub package: String,
    pub uninstall: Uninstall,
}
