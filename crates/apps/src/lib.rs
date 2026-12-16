//! Aplicaciones instaladas y lo que ocupan (PLANIFICACION.md §4.3).
//!
//! Linux: dpkg, rpm, pacman, flatpak, snap y AppImages de `~/Applications`, según lo que haya.
//! Windows: las claves `Uninstall` del registro. No depende de GPUI y **nunca desinstala**: solo
//! sugiere el comando (Linux) o abre el desinstalador del propio sistema (Windows).
//! Todo es síncrono y puede tardar: hay que llamarlo fuera del hilo de la interfaz.

mod inventory;
#[cfg(not(windows))]
mod linux;
mod maintenance;
mod model;
mod parse;
#[cfg(windows)]
mod windows;

pub use inventory::{Inventory, SystemInventory};
pub use maintenance::{maintenance, Maintenance, MaintenanceKind};
pub use model::{App, Source, Uninstall};
pub use parse::{
    days_from_civil, parse_dpkg, parse_flatpak, parse_human_size, parse_pacman_desc, parse_rpm,
    parse_snap, parse_windows_date, shell_quote, DPKG_FORMAT, FLATPAK_COLUMNS, RPM_FORMAT,
};
