//! Utilidades compartidas por los tests de integración del escáner.
#![allow(dead_code)]

use std::fs;
use std::path::Path;

use midiskscope_core::CancelToken;
use midiskscope_scanner::{scan, Outcome, ScanEvent, ScanOptions, ScanProgress, SharedTree, Tree};

pub struct Scanned {
    pub tree: SharedTree,
    pub events: Vec<ScanEvent>,
}

impl Scanned {
    /// Resultado y progreso del evento final.
    pub fn finished(&self) -> (&Outcome, &ScanProgress) {
        match self.events.last() {
            Some(ScanEvent::Finished {
                outcome, progress, ..
            }) => (outcome, progress),
            other => panic!("el último evento debe ser Finished, fue {other:?}"),
        }
    }

    pub fn outcome(&self) -> &Outcome {
        self.finished().0
    }
}

pub fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

pub fn run(root: &Path) -> Scanned {
    run_with(root, &CancelToken::new())
}

pub fn run_with(root: &Path, cancel: &CancelToken) -> Scanned {
    let tree = SharedTree::new(Tree::new(root));
    let (sender, receiver) = flume::unbounded();
    scan(&tree, &ScanOptions::default(), cancel, &sender);
    drop(sender);
    Scanned {
        tree,
        events: receiver.try_iter().collect(),
    }
}

pub fn run_options(root: &Path, options: &ScanOptions) -> Scanned {
    let tree = SharedTree::new(Tree::new(root));
    let (sender, receiver) = flume::unbounded();
    scan(&tree, options, &CancelToken::new(), &sender);
    drop(sender);
    Scanned {
        tree,
        events: receiver.try_iter().collect(),
    }
}
