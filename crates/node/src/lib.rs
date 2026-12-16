//! Espacio del ecosistema Node (PLANIFICACION.md §4.3): carpetas `node_modules`, caché de npm,
//! store de pnpm y paquetes globales.
//!
//! No depende de GPUI. Todo es síncrono y puede tardar: hay que llamarlo fuera del hilo de la
//! interfaz. Lo único que borra es la limpieza de cachés con la herramienta oficial
//! (`npm cache clean --force`, `pnpm store prune`); las carpetas `node_modules` se borran con
//! `midiskscope-cleaner`.

mod command;
mod find;
mod kinds;
mod model;
mod parse;
mod toolchain;
mod tools;
mod usage;

pub use command::Programs;
pub use find::{find_projects, SearchEvent};
pub use model::{GlobalPackage, Manager, Project, Store, Tool, ToolKind, Tools};
pub use toolchain::{SystemToolchain, Toolchain};
pub use tools::{clean_cache, global_roots, inspect, is_any_installed};
pub use usage::{measure, Usage};
