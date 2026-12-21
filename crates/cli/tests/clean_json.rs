//! `clean run --json` (E7): la salida estándar es solo el JSON. Como `cli.rs`, el hijo usa un
//! home falso, un `PATH` sin programas y no tiene terminal.
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::TempDir;

struct Env(TempDir);

impl Env {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        fs::create_dir_all(home.path().join(".cache")).unwrap();
        fs::create_dir_all(home.path().join("bin")).unwrap();
        Self(home)
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_midiskscope-cli"))
            .args(args)
            .env_clear()
            .env("MIDISKSCOPE_LANG", "en")
            .env("HOME", self.path())
            .env("XDG_CACHE_HOME", self.path().join(".cache"))
            .env("XDG_DATA_HOME", self.path().join(".local/share"))
            .env("XDG_CONFIG_HOME", self.path().join(".config"))
            .env("PATH", self.path().join("bin"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("JSON no válido ({e}): {}", stdout(output)))
}

#[test]
fn clean_run_json_prints_only_the_outcome_on_stdout() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    let output = env.run(&[
        "clean",
        "run",
        "pip-cache",
        "--yes",
        "--permanent",
        "--json",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let result = json(&output);
    assert_eq!(result["freed"], 100);
    assert_eq!(result["mode"], "permanent");
    assert_eq!(result["removed"], 1);
    assert_eq!(result["skipped"], 0);
    assert_eq!(result["errors"], 0);
    assert!(result["incidents"].as_array().unwrap().is_empty());
    assert!(!env.path().join(".cache/pip/http").exists());
    // Los mensajes van a stderr, no mezclados con el JSON.
    assert!(stderr(&output).contains("pip-cache"), "{}", stderr(&output));
}

#[test]
fn clean_run_json_with_nothing_to_clean_prints_an_empty_outcome() {
    let env = Env::new();
    let output = env.run(&["clean", "run", "--yes", "--permanent", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let result = json(&output);
    assert_eq!(result["freed"], 0);
    assert_eq!(result["removed"], 0);
    assert_eq!(result["mode"], "permanent");
    assert!(!stderr(&output).is_empty());
}

#[test]
fn clean_run_without_json_does_not_print_json() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    let output = env.run(&["clean", "run", "pip-cache", "--yes", "--permanent"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(serde_json::from_slice::<Value>(&output.stdout).is_err());
}

#[test]
fn clean_run_json_without_confirmation_deletes_nothing_and_prints_no_json() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    let output = env.run(&["clean", "run", "pip-cache", "--permanent", "--json"]);
    assert!(!output.status.success());
    assert!(env.path().join(".cache/pip/http/a").exists());
    assert!(stdout(&output).trim().is_empty(), "{}", stdout(&output));
}
