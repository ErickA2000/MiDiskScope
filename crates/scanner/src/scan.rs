use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flume::Sender;
use jwalk::{DirEntry, Parallelism, WalkDirGeneric};
use midiskscope_core::{CancelToken, Category, CategoryRules};

use crate::insights::Insights;
use crate::metadata::{is_hidden, FileInfo};
use crate::ntfs;
use crate::tree::{Node, NodeId, NodeKind, SharedTree, Tree};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
/// Entradas que se insertan por cada bloqueo del árbol.
const BATCH: usize = 512;
const BATCH_INTERVAL: Duration = Duration::from_millis(50);

/// Sistemas de archivos virtuales de Linux: nunca se recorren.
const VIRTUAL_DIRS: [&str; 4] = ["/proc", "/sys", "/dev", "/run"];

#[derive(Clone, Debug, Default)]
pub struct ScanOptions {
    pub cross_file_systems: bool,
    pub excluded: Vec<PathBuf>,
    /// En Windows, leer la MFT si la raíz es una unidad NTFS entera (requiere administrador).
    /// Si no se puede, se hace el recorrido normal.
    pub fast_ntfs: bool,
    /// No recorrer archivos ni carpetas ocultos (nombre que empieza por `.` o, en Windows, el
    /// atributo de oculto). La raíz se recorre siempre.
    pub skip_hidden: bool,
}

/// Por qué un escaneo con `fast_ntfs` hizo el recorrido normal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FastFallback {
    /// La raíz no es una unidad entera (o no es Windows): no hay MFT que leer.
    NotWholeDrive,
    /// Abrir la unidad exige administrador.
    NoPermission,
    /// No es NTFS o la MFT no se entiende.
    Unsupported(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub files: u64,
    pub dirs: u64,
    pub size: u64,
    /// Elementos que no se pudieron leer.
    pub issues: u64,
    pub elapsed: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Cancelled,
    /// No se pudo leer la carpeta de inicio.
    Failed(String),
}

#[derive(Debug)]
pub enum ScanEvent {
    Progress(ScanProgress),
    /// Siempre es el último evento. Lo leído hasta entonces queda en el árbol.
    Finished {
        outcome: Outcome,
        progress: ScanProgress,
        insights: Insights,
        /// Solo si se pidió `fast_ntfs` y no se pudo usar.
        fast_fallback: Option<FastFallback>,
    },
}

/// Lo que los hilos de lectura calculan de cada entrada.
#[derive(Debug, Default)]
struct EntryData {
    info: Option<Result<FileInfo, String>>,
    /// Categoría que impone la carpeta que la contiene.
    inherited: Option<Category>,
}

type Walk = WalkDirGeneric<(Option<Category>, EntryData)>;
type Entry = DirEntry<(Option<Category>, EntryData)>;

/// Recorre en paralelo la raíz de `tree` y lo va llenando. Bloquea hasta terminar.
pub fn scan(
    tree: &SharedTree,
    options: &ScanOptions,
    cancel: &CancelToken,
    events: &Sender<ScanEvent>,
) {
    let mut scan = Scan {
        tree,
        started: Instant::now(),
        stack: vec![NodeId::ROOT],
        hard_links: HashSet::new(),
    };
    let mut fast_fallback = None;
    let outcome = match fast_ntfs(tree, options, cancel, events) {
        Ok(outcome) => outcome,
        Err(reason) => {
            fast_fallback = reason;
            scan.run(options, cancel, events)
        }
    };

    let mut tree = tree.write();
    tree.shrink_to_fit();
    tree.refresh_dir_categories();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64);
    let insights = Insights::new(&tree, now);
    let progress = scan.progress(&tree);
    drop(tree);
    tracing::info!(?outcome, ?progress, "escaneo terminado");
    // Si nadie escucha ya, no hay a quién avisar.
    let _ = events.send(ScanEvent::Finished {
        outcome,
        progress,
        insights,
        fast_fallback,
    });
}

/// El escaneo leyendo la MFT, si se pidió y se puede. `Err`: toca el recorrido normal, con el
/// motivo si se había pedido el rápido.
fn fast_ntfs(
    tree: &SharedTree,
    options: &ScanOptions,
    cancel: &CancelToken,
    events: &Sender<ScanEvent>,
) -> Result<Outcome, Option<FastFallback>> {
    if !options.fast_ntfs {
        return Err(None);
    }
    let Some(device) = ntfs::device_for(tree.read().root()) else {
        return Err(Some(FastFallback::NotWholeDrive));
    };
    match ntfs::scan(tree, &device, options, cancel, events) {
        Ok(outcome) => Ok(outcome),
        Err(ntfs::Failure::Cancelled) => Ok(Outcome::Cancelled),
        Err(ntfs::Failure::NoPermission) => {
            tracing::info!("sin permisos para la MFT: recorrido normal");
            Err(Some(FastFallback::NoPermission))
        }
        Err(ntfs::Failure::Unsupported(reason)) => {
            tracing::info!(%reason, "sin MFT: recorrido normal");
            Err(Some(FastFallback::Unsupported(reason)))
        }
    }
}

struct Scan<'a> {
    tree: &'a SharedTree,
    started: Instant,
    /// Carpeta abierta en cada nivel de profundidad.
    stack: Vec<NodeId>,
    hard_links: HashSet<(u64, u64)>,
}

impl Scan<'_> {
    fn run(
        &mut self,
        options: &ScanOptions,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Outcome {
        let root = self.tree.read().root().to_owned();
        let device = match fs::metadata(&root) {
            Ok(metadata) => {
                let info = FileInfo::new(&root, &metadata);
                let mut tree = self.tree.write();
                let node = tree.root_node_mut();
                node.modified = info.modified;
                node.disk = info.disk;
                info.device
            }
            Err(error) => return Outcome::Failed(error.to_string()),
        };

        let mut entries = walk(&root, device, options, cancel).into_iter();
        let mut batch = Vec::with_capacity(BATCH);
        let mut last_progress = Instant::now();
        let mut finished = false;
        while !finished {
            let batch_start = Instant::now();
            while batch.len() < BATCH && batch_start.elapsed() < BATCH_INTERVAL {
                match entries.next() {
                    Some(entry) => batch.push(entry),
                    None => {
                        finished = true;
                        break;
                    }
                }
            }
            if cancel.is_cancelled() {
                return Outcome::Cancelled;
            }

            let mut tree = self.tree.write();
            for entry in batch.drain(..) {
                if let Err(message) = self.insert(&mut tree, entry) {
                    return Outcome::Failed(message);
                }
            }
            if last_progress.elapsed() >= PROGRESS_INTERVAL {
                last_progress = Instant::now();
                tree.refresh_dir_categories();
                let progress = self.progress(&tree);
                drop(tree);
                if events.send(ScanEvent::Progress(progress)).is_err() {
                    return Outcome::Cancelled;
                }
            }
        }
        Outcome::Completed
    }

    /// `Err` solo si falla la propia raíz.
    fn insert(&mut self, tree: &mut Tree, entry: jwalk::Result<Entry>) -> Result<(), String> {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                let message = message(&error);
                if error.depth() == 0 && error.path().is_none_or(|path| path == tree.root()) {
                    return Err(message);
                }
                tree.add_issue(
                    error.path().map(Path::to_owned).unwrap_or_default(),
                    message,
                );
                return Ok(());
            }
        };
        if let Some(error) = entry.read_children.as_ref().and_then(|c| c.error()) {
            if entry.depth == 0 {
                return Err(message(error));
            }
            tree.add_issue(entry.path(), message(error));
        }
        if entry.depth == 0 {
            return Ok(()); // la raíz ya está en el árbol
        }

        let file_type = entry.file_type;
        let kind = if file_type.is_dir() {
            NodeKind::Dir
        } else if file_type.is_file() {
            NodeKind::File
        } else {
            NodeKind::Special
        };
        let mut node = Node::new(kind);
        if kind != NodeKind::Dir {
            node.category = entry
                .client_state
                .inherited
                .unwrap_or_else(|| Category::from_file_name(&entry.file_name));
        }
        match &entry.client_state.info {
            Some(Ok(info)) => {
                let counted = info.hard_link.is_some_and(|id| !self.hard_links.insert(id));
                if !counted {
                    node.size = info.size;
                    node.disk = info.disk;
                }
                node.modified = info.modified;
            }
            Some(Err(error)) => tree.add_issue(entry.path(), error.clone()),
            None => {}
        }

        self.stack.truncate(entry.depth);
        let Some(parent) = self.stack.last().copied() else {
            return Ok(());
        };
        if let Some(id) = tree.push(parent, &entry.file_name, node) {
            if kind == NodeKind::Dir {
                self.stack.push(id);
            }
        }
        Ok(())
    }

    fn progress(&self, tree: &Tree) -> ScanProgress {
        let root = tree.node(NodeId::ROOT);
        ScanProgress {
            files: u64::from(root.files),
            dirs: tree.dir_count(),
            size: root.size,
            issues: tree.issue_count(),
            elapsed: self.started.elapsed(),
        }
    }
}

fn walk(root: &Path, device: u64, options: &ScanOptions, cancel: &CancelToken) -> Walk {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rules = CategoryRules::for_this_system();
    let inherited = rules.for_root(root);
    let options = options.clone();
    let cancel = cancel.clone();
    Walk::new(root)
        .skip_hidden(false)
        .follow_links(false)
        .sort(false)
        .parallelism(Parallelism::RayonNewPool(threads.clamp(2, 16)))
        .root_read_dir_state(inherited)
        .process_read_dir(move |depth, path, inherited, children| {
            if depth.is_none() {
                return; // la propia raíz
            }
            if cancel.is_cancelled() {
                children.clear();
                return;
            }
            if inherited.is_none() {
                *inherited = rules.for_dir(path);
            }
            children.retain(|child| {
                let Ok(child) = child else { return true };
                if options.skip_hidden && is_hidden(&child.file_name, &child.path()) {
                    return false;
                }
                !child.file_type.is_dir()
                    || options.excluded.is_empty()
                    || !options.excluded.contains(&child.path())
            });
            for child in children.iter_mut().flatten() {
                let path = child.path();
                let info = fs::symlink_metadata(&path)
                    .map(|metadata| FileInfo::new(&path, &metadata))
                    .map_err(|error| error.to_string());
                let other_device = !options.cross_file_systems
                    && info.as_ref().is_ok_and(|info| info.device != device);
                if child.file_type.is_dir() && (other_device || is_virtual(&path)) {
                    child.read_children = None;
                }
                child.client_state = EntryData {
                    info: Some(info),
                    inherited: *inherited,
                };
            }
        })
}

fn is_virtual(path: &Path) -> bool {
    cfg!(target_os = "linux") && VIRTUAL_DIRS.iter().any(|dir| Path::new(dir) == path)
}

fn message(error: &jwalk::Error) -> String {
    error
        .io_error()
        .map_or_else(|| error.to_string(), ToString::to_string)
}

#[cfg(test)]
mod tests;
