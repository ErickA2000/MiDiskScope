//! Borrado seguro (PLANIFICACION.md §7) y limpieza de temporales por reglas (§4.3).

mod admin;
mod analyze;
mod clean;
mod delete;
mod in_use;
mod rules;

pub use admin::{elevate, run_tasks, AdminTask, Elevation};
pub use analyze::{analyze, RuleAnalysis, RuleGroup, Unit};
pub use clean::{clean, preview_rules, CleanOutcome, CleanProgress, Incident, Reason};
pub use delete::{
    execute, preview, CleanFailure, CleanItem, CleanPlan, CleanReport, DeleteMode, FailureReason,
};
pub use rules::{linux_rules, rules_for_this_system, windows_rules, Places, Risk, Rule};
