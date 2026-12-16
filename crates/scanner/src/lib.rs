//! Recorrido del disco, árbol de tamaños y agregados. Sin dependencias de la interfaz.

mod drives;
mod duplicates;
mod filter;
mod history;
mod insights;
mod metadata;
mod ntfs;
mod report;
mod rescan;
mod scan;
mod tree;

pub use drives::{list_drives, Drive};
pub use duplicates::{
    candidates, find_duplicates, Candidates, DuplicateFile, DuplicateGroup, DuplicateProgress,
};
pub use filter::{FileFilter, Filtered};
pub use history::{
    clear_history, relative_path, Change, Comparison, HistoryPoint, Snapshot, Timeline,
};
pub use insights::{ExtensionTotal, Insights};
pub use report::{ReportEntry, ScanReport};
pub use rescan::rescan;
pub use scan::{scan, FastFallback, Outcome, ScanEvent, ScanOptions, ScanProgress};
pub use tree::{CategoryTotal, Node, NodeId, NodeKind, ScanIssue, SharedTree, Tree};
