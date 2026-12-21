//! Informe de un escaneo terminado: lo mismo que muestra `midiskscope-cli scan`, en JSON o CSV.
//! La app lo usa para exportar (MEJORAS E7) y la CLI para `--json`.

use std::path::PathBuf;

use midiskscope_core::csv;
use serde_json::{json, Value};

use crate::insights::Insights;
use crate::scan::ScanProgress;
use crate::tree::{NodeId, Tree};

/// Un elemento del informe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportEntry {
    pub path: PathBuf,
    pub size: u64,
    pub dir: bool,
}

/// Resumen de un escaneo: totales, lo que hay en la raíz y los archivos más grandes.
#[derive(Clone, Debug)]
pub struct ScanReport {
    pub root: PathBuf,
    pub size: u64,
    pub progress: ScanProgress,
    /// Hijos de la raíz, de mayor a menor.
    pub children: Vec<ReportEntry>,
    /// Archivos más grandes de todo el árbol.
    pub largest: Vec<ReportEntry>,
}

impl ScanReport {
    /// Con `top` elementos como máximo en cada lista.
    pub fn new(tree: &Tree, progress: &ScanProgress, insights: &Insights, top: usize) -> Self {
        let entry = |id: NodeId| ReportEntry {
            path: tree.path(id),
            size: tree.node(id).size,
            dir: tree.node(id).is_dir(),
        };
        Self {
            root: tree.root().to_path_buf(),
            size: tree.node(NodeId::ROOT).size,
            progress: *progress,
            children: (tree.children_by_size(NodeId::ROOT).into_iter().take(top))
                .map(entry)
                .collect(),
            largest: insights
                .largest
                .iter()
                .filter(|id| !tree.is_removed(**id))
                .take(top)
                .map(|&id| entry(id))
                .collect(),
        }
    }

    /// El JSON de `midiskscope-cli scan --json`.
    pub fn json(&self) -> Value {
        let p = &self.progress;
        json!({
            "path": self.root,
            "size": self.size,
            "files": p.files,
            "dirs": p.dirs,
            "issues": p.issues,
            "seconds": p.elapsed.as_secs_f64(),
            "children": self.children.iter().map(|e| json!({
                "path": e.path, "size": e.size, "dir": e.dir,
            })).collect::<Vec<_>>(),
            "largest_files": self.largest.iter().map(|e| json!({
                "path": e.path, "size": e.size,
            })).collect::<Vec<_>>(),
        })
    }

    /// Una fila por elemento: `section` es `total` (la carpeta escaneada), `child` (lo que
    /// cuelga de ella) o `largest` (los archivos más grandes). Tamaños en bytes.
    pub fn csv(&self) -> String {
        let mut text = csv::row(&["section", "path", "size", "dir", "files"]);
        let path = |path: &PathBuf| path.display().to_string();
        text.push_str(&csv::row(&[
            "total".to_owned(),
            path(&self.root),
            self.size.to_string(),
            "true".to_owned(),
            self.progress.files.to_string(),
        ]));
        for (section, entries) in [("child", &self.children), ("largest", &self.largest)] {
            for entry in entries {
                text.push_str(&csv::row(&[
                    section.to_owned(),
                    path(&entry.path),
                    entry.size.to_string(),
                    entry.dir.to_string(),
                    String::new(),
                ]));
            }
        }
        text
    }
}
