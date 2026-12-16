//! `midiskscope-cli`: MiDiskScope desde la terminal (PLANIFICACION.md, Fase 7).
//!
//! Reutiliza los crates de dominio sin GPUI. Lo único que borra son los proyectos y la limpieza
//! por reglas, siempre con `midiskscope-cleaner` y tras confirmar (o con `--yes`). Nunca
//! desinstala aplicaciones ni borra nada de Docker.

mod apps;
mod clean;
mod docker;
mod output;
mod projects;
mod scan;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::OnceLock;

use clap::{Args, Parser, Subcommand};
use midiskscope_core::CancelToken;

#[derive(Parser, Debug)]
#[command(
    name = "midiskscope-cli",
    version,
    about = "Disk analysis and cleanup from the terminal"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Scan a folder and show what takes the most space.
    Scan(scan::ScanArgs),
    /// Cleanup rules: temporary files, caches, trash…
    #[command(subcommand)]
    Clean(clean::CleanCommand),
    /// Installed applications, largest first. Never uninstalls anything.
    Apps(apps::AppsArgs),
    /// Docker disk usage (read only).
    Docker(Common),
    /// Projects with node_modules or a Rust target folder.
    Projects(projects::ProjectsArgs),
}

/// Opciones que comparten todos los subcomandos que listan algo.
#[derive(Args, Debug, Default, Clone, Copy)]
pub struct Common {
    /// Print JSON instead of a table.
    #[arg(long)]
    json: bool,
}

/// Opciones de los subcomandos que borran.
#[derive(Args, Debug, Default, Clone, Copy)]
pub struct Deletion {
    /// Delete permanently instead of moving to the trash.
    #[arg(long)]
    permanent: bool,
    /// Do not ask for confirmation.
    #[arg(short, long)]
    yes: bool,
}

/// Un error que se muestra al usuario tal cual.
#[derive(Debug)]
pub struct Failure(String);

impl<T: std::fmt::Display> From<T> for Failure {
    fn from(error: T) -> Self {
        Self(error.to_string())
    }
}

pub type Result<T = ()> = std::result::Result<T, Failure>;

/// Mensaje de un comando que se paró con Ctrl+C; sale con el código 130.
const CANCELLED: &str = "cancelled: the results above are partial";

impl Failure {
    /// El comando se paró con Ctrl+C tras mostrar lo que alcanzó.
    pub fn cancelled() -> Self {
        Self(CANCELLED.into())
    }

    fn exit_code(&self) -> ExitCode {
        if self.0 == CANCELLED {
            ExitCode::from(130)
        } else {
            ExitCode::FAILURE
        }
    }
}

/// Token que cancela Ctrl+C (MEJORAS C5). La primera pulsación pide parar entre elementos;
/// la segunda sale en el acto.
fn interrupt() -> CancelToken {
    static TOKEN: OnceLock<CancelToken> = OnceLock::new();
    TOKEN
        .get_or_init(|| {
            let token = CancelToken::new();
            let handler = token.clone();
            let installed = ctrlc::set_handler(move || {
                if handler.is_cancelled() {
                    std::process::exit(130);
                }
                handler.cancel();
                eprintln!("\nStopping… press Ctrl+C again to quit now.");
            });
            if let Err(error) = installed {
                eprintln!("warning: Ctrl+C will stop the program at once: {error}");
            }
            token
        })
        .clone()
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Scan(args) => scan::run(&args, &interrupt()),
        Command::Clean(command) => clean::run(&command, &interrupt()),
        Command::Apps(args) => apps::run(&args),
        Command::Docker(common) => docker::run(common),
        Command::Projects(args) => projects::run(&args, &interrupt()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("error: {}", failure.0);
            failure.exit_code()
        }
    }
}

/// La carpeta personal, donde buscan por defecto `scan` y `projects`.
fn home() -> Result<PathBuf> {
    dirs::home_dir().ok_or_else(|| Failure("could not find the home folder".into()))
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_command_line_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn subcommands_parse_their_options() {
        let cli = Cli::try_parse_from(["midiskscope-cli", "scan", "/tmp", "--top", "3", "--json"])
            .unwrap();
        let Command::Scan(args) = cli.command else {
            panic!("{:?}", cli.command);
        };
        assert_eq!(args.path, Some(PathBuf::from("/tmp")));
        assert_eq!(args.top, 3);
        assert!(args.common.json);

        let cli = Cli::try_parse_from(["midiskscope-cli", "clean", "run", "a", "b", "-y"]).unwrap();
        let Command::Clean(clean::CleanCommand::Run(args)) = cli.command else {
            panic!("{:?}", cli.command);
        };
        assert_eq!(args.rules, ["a", "b"]);
        assert!(args.deletion.yes && !args.deletion.permanent);
    }

    #[test]
    fn only_a_cancellation_exits_with_130() {
        assert_eq!(Failure::cancelled().exit_code(), ExitCode::from(130));
        assert_eq!(Failure("boom".into()).exit_code(), ExitCode::FAILURE);
    }

    #[test]
    fn unknown_subcommands_are_rejected() {
        assert!(Cli::try_parse_from(["midiskscope-cli", "uninstall"]).is_err());
        assert!(Cli::try_parse_from(["midiskscope-cli", "docker", "--delete"]).is_err());
    }
}
