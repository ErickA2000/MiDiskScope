//! `Programs`: npm y pnpm elegidos por el usuario. Se usan scripts de shell fabricados en un
//! directorio temporal; nada depende del npm o pnpm del equipo.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use midiskscope_node::{clean_cache, is_any_installed, Programs, ToolKind};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Un proceso que se lanza mientras otro hilo tiene abierto un script para escribirlo hereda ese
/// descriptor y el `exec` falla con «Text file busy». Los tests se turnan para evitarlo.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn only_npm(path: PathBuf) -> Programs {
    Programs {
        npm: Some(path),
        pnpm: None,
    }
}

#[test]
fn run_executes_the_chosen_path_and_returns_its_output() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let npm = script(dir.path(), "my-npm", "echo \"chosen:$1:$2\"");
    let output = only_npm(npm).run("npm", &["a", "b"], TIMEOUT).unwrap();
    assert_eq!(output.trim(), "chosen:a:b");
}

#[test]
fn run_reports_the_error_output_of_a_failing_program() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let npm = script(dir.path(), "my-npm", "echo boom >&2; exit 3");
    let error = only_npm(npm).run("npm", &["ls"], TIMEOUT).unwrap_err();
    assert!(
        error.contains("npm ls") && error.contains("boom"),
        "{error}"
    );
}

#[test]
fn run_lenient_keeps_the_output_of_a_failing_program_but_not_an_empty_one() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let with_output = script(dir.path(), "with-output", "echo listed; exit 1");
    let output = only_npm(with_output)
        .run_lenient("npm", &[], TIMEOUT)
        .unwrap();
    assert_eq!(output.trim(), "listed");

    let silent = script(dir.path(), "silent", "echo nope >&2; exit 1");
    let error = only_npm(silent)
        .run_lenient("npm", &[], TIMEOUT)
        .unwrap_err();
    assert!(error.contains("nope"), "{error}");
}

#[test]
fn a_chosen_path_that_does_not_exist_is_an_error_even_if_the_path_has_one() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let programs = only_npm(dir.path().join("missing-npm"));
    assert_eq!(programs.find("npm"), None);
    let error = programs.run("npm", &["--version"], TIMEOUT).unwrap_err();
    assert!(error.contains("PATH"), "{error}");
}

#[test]
fn a_chosen_path_makes_the_tools_count_as_installed() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let npm = script(dir.path(), "my-npm", "true");
    let programs = only_npm(npm.clone());
    assert_eq!(programs.find("npm"), Some(npm));
    assert!(is_any_installed(&programs));
}

#[test]
fn clean_cache_runs_the_chosen_program_with_the_official_command() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let log = dir.path().join("args.log");
    let body = format!("echo \"$@\" > '{}'", log.display());
    let programs = Programs {
        npm: Some(script(dir.path(), "my-npm", &body)),
        pnpm: Some(script(dir.path(), "my-pnpm", &body)),
    };
    clean_cache(&programs, ToolKind::Npm).unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap().trim(),
        "cache clean --force"
    );
    clean_cache(&programs, ToolKind::Pnpm).unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap().trim(), "store prune");
}

#[test]
fn clean_cache_fails_when_the_chosen_program_is_missing() {
    let _turn = one_at_a_time();
    let dir = TempDir::new().unwrap();
    let programs = only_npm(dir.path().join("missing"));
    assert!(clean_cache(&programs, ToolKind::Npm).is_err());
}
