//! Auxiliar que se ejecuta con permisos de administrador (DISENO.md §6.3).
//!
//! Solo acepta los nombres de [`AdminTask`]: ninguna ruta ni orden llega desde fuera.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use midiskscope_cleaner::{run_tasks, AdminTask};

/// Argumentos no válidos. Fuera del rango de los códigos de [`run_tasks`].
const USAGE: i32 = 64;

fn main() {
    let tasks: Option<Vec<_>> = std::env::args()
        .skip(1)
        .map(|id| AdminTask::from_id(&id))
        .collect();
    let code = match tasks {
        Some(tasks) if (1..=5).contains(&tasks.len()) => run_tasks(&tasks),
        _ => {
            eprintln!("uso: midiskscope-helper <operación>…");
            USAGE
        }
    };
    std::process::exit(code);
}
