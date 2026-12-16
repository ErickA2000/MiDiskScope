use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::Path;

use midiskscope_core::Category;

use crate::tree::{NodeId, NodeKind, Tree};

const MAX_FILES: usize = 200;
const MAX_EXTENSIONS: usize = 100;
const YEAR_SECONDS: i64 = 365 * 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionTotal {
    /// En minúsculas y sin punto.
    pub extension: String,
    pub category: Category,
    pub size: u64,
    pub files: u64,
}

/// Agregados de un escaneo, de mayor a menor tamaño.
#[derive(Clone, Debug, Default)]
pub struct Insights {
    pub extensions: Vec<ExtensionTotal>,
    pub largest: Vec<NodeId>,
    /// Archivos sin modificar desde hace más de un año.
    pub old: Vec<NodeId>,
}

impl Insights {
    /// `now`: segundos desde la época Unix.
    pub fn new(tree: &Tree, now: i64) -> Self {
        let mut extensions = HashMap::<&str, ExtensionTotal>::new();
        let mut files = Vec::new();
        for (id, node) in tree.iter().filter(|(_, n)| n.kind == NodeKind::File) {
            files.push((id, node.size, node.modified));
            let name = tree.name(id);
            let Some(extension) = Path::new(name).extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let total = extensions
                .entry(extension)
                .or_insert_with(|| ExtensionTotal {
                    extension: extension.to_lowercase(),
                    category: Category::from_file_name(name),
                    size: 0,
                    files: 0,
                });
            total.size += node.size;
            total.files += 1;
        }

        let is_old = |modified: i64| modified > 0 && now - modified > YEAR_SECONDS;
        let old = files
            .iter()
            .filter(|(_, _, modified)| is_old(*modified))
            .map(|(id, size, _)| (*id, *size))
            .collect();
        let largest = files.into_iter().map(|(id, size, _)| (id, size)).collect();
        Self {
            extensions: merge_case(extensions.into_values()),
            largest: top(largest),
            old: top(old),
        }
    }
}

/// Une las variantes en mayúsculas (`JPG` y `jpg`).
fn merge_case(totals: impl Iterator<Item = ExtensionTotal>) -> Vec<ExtensionTotal> {
    let mut merged = HashMap::<String, ExtensionTotal>::new();
    for total in totals {
        match merged.get_mut(&total.extension) {
            Some(existing) => {
                existing.size += total.size;
                existing.files += total.files;
            }
            None => {
                merged.insert(total.extension.clone(), total);
            }
        }
    }
    let mut merged: Vec<_> = merged.into_values().collect();
    merged.sort_unstable_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| a.extension.cmp(&b.extension))
    });
    merged.truncate(MAX_EXTENSIONS);
    merged
}

pub(crate) fn top(mut files: Vec<(NodeId, u64)>) -> Vec<NodeId> {
    let key = |(id, size): &(NodeId, u64)| (Reverse(*size), *id);
    if files.len() > MAX_FILES {
        files.select_nth_unstable_by_key(MAX_FILES, key);
        files.truncate(MAX_FILES);
    }
    files.sort_unstable_by_key(key);
    files.into_iter().map(|(id, _)| id).collect()
}
