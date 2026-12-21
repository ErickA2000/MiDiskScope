//! Acceso a todo lo de Node detrás de un trait, para poder probar la interfaz sin tocar el
//! equipo.

use std::path::Path;

use midiskscope_core::CancelToken;

use crate::command::Programs;
use crate::find::{find_projects, SearchEvent};
use crate::model::{ToolKind, Tools};
use crate::tools::{clean_cache, global_roots, inspect, is_any_installed};

pub trait Toolchain: Send + Sync {
    /// `true` si node, npm o pnpm están instalados. Rápido.
    fn is_installed(&self) -> bool;
    /// Versiones, cachés y globales. Puede tardar.
    fn inspect(&self, cancel: &CancelToken) -> Tools;
    /// Busca proyectos con `node_modules` bajo `root`. `false` si se canceló.
    fn search(
        &self,
        root: &Path,
        cancel: &CancelToken,
        on_event: &mut dyn FnMut(SearchEvent),
    ) -> bool;
    /// Limpia la caché de la herramienta con su comando oficial.
    fn clean_cache(&self, kind: ToolKind) -> Result<(), String>;
}

/// Las herramientas y el disco de este equipo.
#[derive(Clone, Debug, Default)]
pub struct SystemToolchain {
    programs: Programs,
}

impl SystemToolchain {
    /// Con npm y pnpm donde diga `programs`.
    pub fn new(programs: Programs) -> Self {
        Self { programs }
    }
}

impl Toolchain for SystemToolchain {
    fn is_installed(&self) -> bool {
        is_any_installed(&self.programs)
    }

    fn inspect(&self, cancel: &CancelToken) -> Tools {
        inspect(&self.programs, cancel)
    }

    fn search(
        &self,
        root: &Path,
        cancel: &CancelToken,
        on_event: &mut dyn FnMut(SearchEvent),
    ) -> bool {
        find_projects(root, &global_roots(&self.programs), cancel, on_event)
    }

    fn clean_cache(&self, kind: ToolKind) -> Result<(), String> {
        clean_cache(&self.programs, kind)
    }
}
