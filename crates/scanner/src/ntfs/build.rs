//! Árbol de carpetas a partir de la tabla de registros.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::PathBuf;

use midiskscope_core::{CancelToken, Category, CategoryRules};

use super::volume::Table;
use crate::scan::ScanOptions;
use crate::tree::{Node, NodeId, NodeKind, Tree};

/// Registro de la carpeta raíz del volumen.
pub const ROOT: u64 = 5;
/// Los primeros registros son metadatos de NTFS (`$MFT`, `$Bitmap`, `$Extend`…): el explorador
/// de archivos no los muestra y el recorrido normal tampoco.
const FIRST_USER_RECORD: u64 = 16;

/// Llena `tree` con lo que cuelga de la raíz. Devuelve `false` si se canceló.
pub fn build(tree: &mut Tree, table: &Table, options: &ScanOptions, cancel: &CancelToken) -> bool {
    // (carpeta, nombre, archivo): un archivo con enlaces duros aparece una vez por nombre.
    let mut links: Vec<(u64, &str, u64)> = Vec::new();
    for (number, entry) in (0u64..).zip(&table.entries) {
        if !entry.in_use || number < FIRST_USER_RECORD {
            continue;
        }
        for name in &entry.names {
            links.push((name.parent, &name.name, number));
        }
    }
    links.sort_unstable();
    links.dedup();

    let rules = CategoryRules::for_this_system();
    let root = tree.root().to_path_buf();
    if let Some(entry) = table.get(ROOT) {
        tree.root_node_mut().modified = entry.modified;
    }
    let mut counted = HashSet::new();
    let mut expanded = HashSet::from([ROOT]);
    let mut pending = vec![(ROOT, NodeId::ROOT, root.clone(), rules.for_root(&root))];
    while let Some((dir, id, path, inherited)) = pending.pop() {
        if cancel.is_cancelled() {
            return false;
        }
        let first = links.partition_point(|link| link.0 < dir);
        for &(_, name, number) in links[first..].iter().take_while(|link| link.0 == dir) {
            let Some(entry) = table.get(number) else {
                continue;
            };
            if options.skip_hidden && (entry.is_hidden || name.starts_with('.')) {
                continue;
            }
            let child = path.join(name);
            let kind = if entry.is_reparse_point {
                NodeKind::Special
            } else if entry.is_dir {
                NodeKind::Dir
            } else {
                NodeKind::File
            };
            if kind == NodeKind::Dir && options.excluded.contains(&child) {
                continue;
            }
            let mut node = Node::new(kind);
            node.modified = entry.modified;
            if kind != NodeKind::Dir {
                node.category =
                    inherited.unwrap_or_else(|| Category::from_file_name(name.as_ref()));
                // Un archivo con varios nombres ocupa una vez, como en el recorrido normal.
                if counted.insert(number) {
                    node.size = entry.size;
                    node.disk = entry.disk;
                }
            }
            let Some(child_id) = tree.push(id, OsStr::new(name), node) else {
                continue;
            };
            // Una carpeta solo se recorre una vez aunque una MFT dañada forme un ciclo.
            if kind == NodeKind::Dir && expanded.insert(number) {
                let inherited = inherited.or_else(|| rules.for_dir(&child));
                pending.push((number, child_id, PathBuf::from(&child), inherited));
            }
        }
    }
    true
}
