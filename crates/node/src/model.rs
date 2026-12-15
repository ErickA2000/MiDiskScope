//! Datos de Node tal como los muestra la aplicación (DISENO.md §2).

use std::path::PathBuf;

/// Gestor con el que se instaló un proyecto, según su archivo de bloqueo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Manager {
    Npm,
    Pnpm,
    Yarn,
    /// Un proyecto de Rust: su carpeta `target` (Fase 7).
    Cargo,
    /// Sin archivo de bloqueo conocido.
    Unknown,
}

impl Manager {
    pub fn name(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Yarn => "yarn",
            Self::Cargo => "cargo",
            Self::Unknown => "—",
        }
    }

    /// Carpeta del proyecto que se puede borrar: se vuelve a generar al compilar o instalar.
    pub fn build_dir(self) -> &'static str {
        match self {
            Self::Cargo => "target",
            _ => "node_modules",
        }
    }
}

/// Un proyecto con su carpeta `node_modules` o, en uno de Rust, `target`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// El `name` de `package.json` o, si no hay, el nombre de la carpeta.
    pub name: String,
    /// Carpeta del proyecto.
    pub path: PathBuf,
    /// Lo que ocupa esa carpeta en disco, cada archivo una sola vez.
    pub size: u64,
    /// Lo que se libera al borrarla: sin los enlaces duros a archivos de fuera (el store de
    /// pnpm), que siguen ocupando espacio.
    pub freeable: u64,
    pub manager: Manager,
    /// Último cambio en el proyecto, fuera de esa carpeta. Segundos desde 1970.
    pub last_activity: i64,
}

impl Project {
    /// La carpeta que se borra: `node_modules` o `target`.
    pub fn build_dir(&self) -> PathBuf {
        self.path.join(self.manager.build_dir())
    }

    /// `true` si lleva más de `days` días sin cambios.
    pub fn is_older_than(&self, days: u32, now: i64) -> bool {
        now - self.last_activity > i64::from(days) * 86_400
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolKind {
    Npm,
    Pnpm,
}

impl ToolKind {
    pub const ALL: [Self; 2] = [Self::Npm, Self::Pnpm];

    pub fn name(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
        }
    }

    /// Comando oficial que limpia su caché.
    pub fn clean_command(self) -> &'static str {
        match self {
            Self::Npm => "npm cache clean --force",
            Self::Pnpm => "pnpm store prune",
        }
    }
}

/// Una carpeta de caché: la de npm o el store de pnpm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalPackage {
    pub name: String,
    pub version: String,
    pub manager: ToolKind,
    pub size: u64,
}

/// npm o pnpm, si está en el `PATH`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub kind: ToolKind,
    pub version: Option<String>,
    /// `None` si no se pudo leer dónde está.
    pub cache: Option<Store>,
    pub globals: Vec<GlobalPackage>,
}

impl Tool {
    pub fn globals_size(&self) -> u64 {
        self.globals.iter().map(|package| package.size).sum()
    }
}

/// Lo que hay instalado. `None` en una herramienta: no está en el `PATH`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tools {
    /// Versión de Node, sin la `v`.
    pub node: Option<String>,
    pub npm: Option<Tool>,
    pub pnpm: Option<Tool>,
}

impl Tools {
    pub fn get(&self, kind: ToolKind) -> Option<&Tool> {
        match kind {
            ToolKind::Npm => self.npm.as_ref(),
            ToolKind::Pnpm => self.pnpm.as_ref(),
        }
    }

    /// Paquetes globales de npm y pnpm.
    pub fn globals(&self) -> impl Iterator<Item = &GlobalPackage> {
        self.npm
            .iter()
            .chain(&self.pnpm)
            .flat_map(|tool| &tool.globals)
    }
}
