//! `completions` y `manpage`: el autocompletado de cada shell y la página de manual
//! (MEJORAS C8). `scripts/package.sh` los genera y los paquetes de Linux los instalan.

use std::io;
use std::path::{Path, PathBuf};

use clap::Args;
use clap_complete::Shell;

#[derive(Args, Debug)]
pub struct CompletionsArgs {
    /// bash, zsh, fish, powershell or elvish.
    pub shell: Shell,
}

/// El nombre con el que se instala el binario.
const NAME: &str = "midiskscope-cli";

pub fn completions(args: &CompletionsArgs) -> crate::Result {
    let mut command = crate::cli_command();
    clap_complete::generate(args.shell, &mut command, NAME, &mut io::stdout());
    Ok(())
}

#[derive(Args, Debug)]
pub struct ManpagesArgs {
    /// Folder for midiskscope-cli.1 and one page per subcommand.
    pub dir: PathBuf,
}

/// Las páginas de manual, en inglés como los comentarios de `Cli`: `midiskscope-cli.1` y una
/// por subcomando (`midiskscope-cli-scan.1`…).
pub fn manpages(args: &ManpagesArgs) -> crate::Result {
    write_manpages(&args.dir)?;
    Ok(())
}

fn write_manpages(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    clap_mangen::generate_to(crate::cli_command(), dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completion(shell: Shell) -> String {
        let mut command = crate::cli_command();
        let mut out = Vec::new();
        clap_complete::generate(shell, &mut command, NAME, &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn every_shell_completes_the_subcommands() {
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell] {
            let script = completion(shell);
            for word in ["scan", "projects", "older-than", "fast-ntfs"] {
                assert!(script.contains(word), "{shell}: falta {word}");
            }
        }
    }

    #[test]
    fn the_manpages_document_each_visible_command() {
        let dir = tempfile::tempdir().unwrap();
        write_manpages(dir.path()).unwrap();
        let page = std::fs::read_to_string(dir.path().join("midiskscope-cli.1")).unwrap();
        assert!(page.contains("midiskscope\\-cli"), "sin nombre");
        for name in ["scan", "projects", "clean-run", "completions"] {
            let file = dir.path().join(format!("midiskscope-cli-{name}.1"));
            assert!(file.exists(), "falta {name}");
        }
        let projects = dir.path().join("midiskscope-cli-projects.1");
        let projects = std::fs::read_to_string(projects).unwrap();
        assert!(projects.contains("older\\-than"), "{projects}");
        assert!(!dir.path().join("midiskscope-cli-manpages.1").exists());
    }
}
