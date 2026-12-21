//! Reescaneo de una sola carpeta del árbol (MEJORAS D3).

use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use flume::Sender;
use midiskscope_core::CancelToken;

use crate::insights::Insights;
use crate::scan::{scan, Outcome, ScanEvent, ScanOptions, ScanProgress};
use crate::tree::{NodeId, SharedTree, Tree};

/// Vuelve a recorrer la carpeta `folder` y, si termina, sustituye lo que había de ella en
/// `tree`. Mientras tanto el árbol no cambia, así que puede leerse con normalidad; si se cancela
/// o falla, queda como estaba.
///
/// Envía los mismos eventos que [`scan`]: el progreso es el de la carpeta y el `Finished`, con
/// los totales y los agregados de todo el árbol. No usa la MFT: un subárbol nunca es una unidad
/// entera.
///
/// Un archivo con enlaces duros cuenta una vez en lo recorrido, pero si otro nombre está fuera
/// de la carpeta se cuenta también allí; el siguiente escaneo completo lo corrige.
pub fn rescan(
    tree: &SharedTree,
    folder: NodeId,
    options: &ScanOptions,
    cancel: &CancelToken,
    events: &Sender<ScanEvent>,
) {
    let started = Instant::now();
    let path = {
        let tree = tree.read();
        (!tree.is_removed(folder) && tree.node(folder).is_dir()).then(|| tree.path(folder))
    };
    let Some(path) = path else {
        let outcome = Outcome::Failed("the folder is no longer in the tree".into());
        return finish(tree, outcome, started, events);
    };
    let sub = SharedTree::new(Tree::new(path));
    let options = ScanOptions {
        fast_ntfs: false,
        ..options.clone()
    };
    let (sub_events, received) = flume::unbounded();
    let outcome = thread::scope(|scope| {
        scope.spawn(|| scan(&sub, &options, cancel, &sub_events));
        loop {
            match received.recv() {
                Ok(ScanEvent::Progress(progress)) => {
                    // Si nadie escucha, el escaneo termina igual.
                    let _ = events.send(ScanEvent::Progress(progress));
                }
                Ok(ScanEvent::Finished { outcome, .. }) => break outcome,
                Err(_) => break Outcome::Cancelled,
            }
        }
    });
    let outcome = match outcome {
        Outcome::Completed if tree.write().replace_contents(folder, &sub.read()) => {
            tree.write().refresh_dir_categories();
            Outcome::Completed
        }
        Outcome::Completed => Outcome::Failed("the folder is no longer in the tree".into()),
        other => other,
    };
    finish(tree, outcome, started, events);
}

fn finish(tree: &SharedTree, outcome: Outcome, started: Instant, events: &Sender<ScanEvent>) {
    let tree = tree.read();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64);
    let root = tree.node(NodeId::ROOT);
    let progress = ScanProgress {
        files: u64::from(root.files),
        dirs: tree.dir_count(),
        size: root.size,
        issues: tree.issue_count(),
        elapsed: started.elapsed(),
    };
    let _ = events.send(ScanEvent::Finished {
        outcome,
        progress,
        insights: Insights::new(&tree, now),
        fast_fallback: None,
    });
}
