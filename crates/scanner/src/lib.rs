//! Recorrido del disco, árbol de tamaños y agregados. Sin dependencias de la interfaz.

mod drives;
mod insights;
mod metadata;
mod scan;
mod tree;

pub use drives::{list_drives, Drive};
pub use insights::{ExtensionTotal, Insights};
pub use scan::{scan, Outcome, ScanEvent, ScanOptions, ScanProgress};
pub use tree::{CategoryTotal, Node, NodeId, NodeKind, ScanIssue, SharedTree, Tree};
