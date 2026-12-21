//! npm, pnpm y node instalados: versiones, cachés, globales y limpieza.

use std::path::{Path, PathBuf};

use midiskscope_core::CancelToken;

use crate::command::{Programs, CLEAN_TIMEOUT, QUERY_TIMEOUT};
use crate::model::{GlobalPackage, Store, Tool, ToolKind, Tools};
use crate::parse::{parse_npm_globals, parse_pnpm_globals, parse_version, Listed};
use crate::usage::measure;

/// `true` si node, npm o pnpm están en el `PATH`. Rápido: no ejecuta nada.
pub fn is_any_installed(programs: &Programs) -> bool {
    ["node", "npm", "pnpm"]
        .iter()
        .any(|program| programs.find(program).is_some())
}

/// Lee versiones, cachés y globales. Puede tardar: mide la caché de npm y el store de pnpm.
pub fn inspect(programs: &Programs, cancel: &CancelToken) -> Tools {
    let version = |program| {
        programs
            .run(program, &["--version"], QUERY_TIMEOUT)
            .ok()
            .and_then(|output| parse_version(&output))
    };
    let node = programs.find("node").and_then(|_| version("node"));
    let tool = |kind: ToolKind| {
        programs.find(kind.name())?;
        let (cache, globals) = match kind {
            ToolKind::Npm => (npm_cache(programs, cancel), npm_globals(programs, cancel)),
            ToolKind::Pnpm => (pnpm_store(programs, cancel), pnpm_globals(programs, cancel)),
        };
        Some(Tool {
            kind,
            version: version(kind.name()),
            cache,
            globals,
        })
    };
    Tools {
        node,
        npm: tool(ToolKind::Npm),
        pnpm: tool(ToolKind::Pnpm),
    }
}

/// Limpia la caché con la herramienta oficial: `npm cache clean --force` o `pnpm store prune`.
pub fn clean_cache(programs: &Programs, kind: ToolKind) -> Result<(), String> {
    let args: &[&str] = match kind {
        ToolKind::Npm => &["cache", "clean", "--force"],
        ToolKind::Pnpm => &["store", "prune"],
    };
    let result = programs.run(kind.name(), args, CLEAN_TIMEOUT).map(|_| ());
    tracing::info!(command = kind.clean_command(), ?result, "limpieza de caché");
    result
}

/// Carpetas `node_modules` de los paquetes globales de npm y pnpm que están instalados.
pub fn global_roots(programs: &Programs) -> Vec<PathBuf> {
    ["npm", "pnpm"]
        .into_iter()
        .filter(|program| programs.find(program).is_some())
        .filter_map(|program| programs.run(program, &["root", "-g"], QUERY_TIMEOUT).ok())
        .filter_map(|output| path_from(&output))
        .collect()
}

/// La primera línea de la salida como ruta.
fn path_from(output: &str) -> Option<PathBuf> {
    let line = output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    Some(PathBuf::from(line))
}

fn store(path: PathBuf, cancel: &CancelToken) -> Option<Store> {
    path.is_dir().then(|| Store {
        size: measure(&path, cancel).size,
        path,
    })
}

/// Los paquetes de npm están en `_cacache`, dentro de la carpeta que da `npm config get cache`.
fn npm_cache(programs: &Programs, cancel: &CancelToken) -> Option<Store> {
    let output = programs
        .run("npm", &["config", "get", "cache"], QUERY_TIMEOUT)
        .ok()?;
    let base = path_from(&output)?;
    let content = base.join("_cacache");
    store(if content.is_dir() { content } else { base }, cancel)
}

fn pnpm_store(programs: &Programs, cancel: &CancelToken) -> Option<Store> {
    let output = programs
        .run("pnpm", &["store", "path"], QUERY_TIMEOUT)
        .ok()?;
    store(path_from(&output)?, cancel)
}

fn npm_globals(programs: &Programs, cancel: &CancelToken) -> Vec<GlobalPackage> {
    let listed = || -> Result<Vec<Listed>, String> {
        let root = path_from(&programs.run("npm", &["root", "-g"], QUERY_TIMEOUT)?)
            .ok_or("npm root -g: sin salida")?;
        let json =
            programs.run_lenient("npm", &["ls", "-g", "--depth=0", "--json"], QUERY_TIMEOUT)?;
        parse_npm_globals(&json, &root)
    };
    globals(listed(), ToolKind::Npm, cancel)
}

fn pnpm_globals(programs: &Programs, cancel: &CancelToken) -> Vec<GlobalPackage> {
    let listed = programs
        .run_lenient("pnpm", &["ls", "-g", "--json"], QUERY_TIMEOUT)
        .and_then(|json| parse_pnpm_globals(&json));
    globals(listed, ToolKind::Pnpm, cancel)
}

fn globals(
    listed: Result<Vec<Listed>, String>,
    manager: ToolKind,
    cancel: &CancelToken,
) -> Vec<GlobalPackage> {
    let listed = listed.unwrap_or_else(|error| {
        tracing::warn!(%error, "no se pudieron leer los paquetes globales");
        Vec::new()
    });
    listed
        .into_iter()
        .map(|package| GlobalPackage {
            size: package_size(&package.path, cancel),
            name: package.name,
            version: package.version,
            manager,
        })
        .collect()
}

/// Un paquete global puede ser un enlace (`npm link`): se mide lo que hay detrás.
fn package_size(path: &Path, cancel: &CancelToken) -> u64 {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    measure(&path, cancel).size
}
