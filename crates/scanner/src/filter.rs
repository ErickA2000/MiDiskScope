//! Filtros de archivos de Explorar (MEJORAS E5): categoría, extensión, antigüedad y tamaño
//! mínimo. «Archivos de más de 1 GiB sin tocar en un año», por ejemplo.

use std::path::Path;

use midiskscope_core::Category;

use crate::insights::top;
use crate::tree::{NodeId, NodeKind, Tree};

const DAY_SECONDS: i64 = 24 * 60 * 60;

/// Qué archivos se buscan. Vacío, todos.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileFilter {
    pub category: Option<Category>,
    /// En minúsculas y sin punto.
    pub extension: Option<String>,
    /// Sin modificar desde hace más de estos días. Los archivos sin fecha no cuentan.
    pub older_than_days: Option<u32>,
    /// En bytes; 0, sin mínimo.
    pub min_size: u64,
}

/// Lo que pasa el filtro.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filtered {
    /// Los más grandes, como mucho 200, de mayor a menor.
    pub files: Vec<NodeId>,
    /// Todos los que pasan, aunque no estén en `files`.
    pub count: u64,
    pub size: u64,
}

impl FileFilter {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// `true` si el archivo `id` pasa el filtro. `now`: segundos desde la época Unix.
    pub fn matches(&self, tree: &Tree, id: NodeId, now: i64) -> bool {
        let node = tree.node(id);
        if node.kind != NodeKind::File || node.size < self.min_size {
            return false;
        }
        if self
            .category
            .is_some_and(|category| node.category != category)
        {
            return false;
        }
        if let Some(days) = self.older_than_days {
            let limit = i64::from(days) * DAY_SECONDS;
            if node.modified <= 0 || now - node.modified <= limit {
                return false;
            }
        }
        match &self.extension {
            Some(wanted) => Path::new(tree.name(id))
                .extension()
                .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case(wanted)),
            None => true,
        }
    }

    /// Recorre el árbol entero: en uno grande puede tardar, mejor fuera de la interfaz.
    pub fn apply(&self, tree: &Tree, now: i64) -> Filtered {
        let mut count = 0;
        let mut size = 0;
        let mut files = Vec::new();
        for (id, node) in tree.iter() {
            if self.matches(tree, id, now) {
                count += 1;
                size += node.size;
                files.push((id, node.size));
            }
        }
        Filtered {
            files: top(files),
            count,
            size,
        }
    }
}
