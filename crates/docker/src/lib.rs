//! Espacio que ocupa Docker y su limpieza (PLANIFICACION.md §4.3), con bollard.
//!
//! No depende de GPUI. Las llamadas son síncronas: cada una crea su propio runtime de tokio,
//! así que deben hacerse fuera del hilo de la interfaz.

mod availability;
mod engine;
mod model;
mod parse;
mod plan;

pub use engine::{normalize_host, DockerEngine, Engine, LoadError};
pub use model::{
    Availability, CacheEntry, Container, ContainerState, Daemon, Image, Snapshot, Totals, Usage,
    Volume,
};
pub use parse::human_size;
pub use plan::{execute, DockerPlan, DockerReport, QuickClean, Removal, Target};
