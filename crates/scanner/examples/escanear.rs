//! Escanea una carpeta y muestra totales: `cargo run --release -p midiskscope-scanner --example escanear -- /ruta`

use std::path::PathBuf;

use midiskscope_core::{ByteSize, CancelToken};
use midiskscope_scanner::{scan, NodeId, ScanEvent, ScanOptions, SharedTree, Tree};

fn main() {
    let root = std::env::args_os().nth(1).map_or(".".into(), PathBuf::from);
    let tree = SharedTree::new(Tree::new(root));
    let (events, received) = flume::unbounded();
    scan(&tree, &ScanOptions::default(), &CancelToken::new(), &events);
    if let Some(ScanEvent::Finished {
        outcome, progress, ..
    }) = received.drain().last()
    {
        println!("{outcome:?} {progress:#?}");
    }
    let tree = tree.read();
    println!("en disco: {} KiB", tree.node(NodeId::ROOT).disk / 1024);
    for id in tree.children_by_size(NodeId::ROOT).into_iter().take(10) {
        let node = tree.node(id);
        println!(
            "{:>10}  {}",
            ByteSize(node.size).format(','),
            tree.name(id).display()
        );
    }
}
