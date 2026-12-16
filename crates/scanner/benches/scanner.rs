//! Benchmark del escáner (MEJORAS D1). Se lanza a mano o desde el flujo semanal `bench.yml`,
//! nunca en la CI normal: `cargo bench -p midiskscope-scanner`.
//!
//! - `tree_1m_nodes`: construye un árbol sintético de un millón de nodos (sin disco) y comprueba
//!   el objetivo de memoria de DISENO §10 (menos de 300 MiB).
//! - `scan_disk`: escanea un árbol real generado en una carpeta temporal.
//! - `rescan_folder`: vuelve a recorrer una sola carpeta de ese árbol (D3).

use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion, Throughput};
use midiskscope_core::CancelToken;
use midiskscope_scanner::{
    rescan, scan, Node, NodeId, NodeKind, Outcome, ScanEvent, ScanOptions, SharedTree, Tree,
};

/// DISENO §10: memoria máxima del árbol de un millón de nodos.
const MEMORY_LIMIT: usize = 300 << 20;
const NODES: u64 = 1_000_000;

/// Árbol de `total` nodos: carpetas de 40 hijos, de las que cuelgan archivos de nombres típicos.
fn synthetic_tree(total: u64) -> Tree {
    let mut tree = Tree::new("/bench");
    let mut dirs = vec![NodeId::ROOT];
    let mut next_dir = 0;
    let mut name = String::new();
    for index in 0..total.saturating_sub(1) {
        let parent = dirs[next_dir];
        if index % 40 == 39 {
            next_dir = (next_dir + 1).min(dirs.len() - 1);
        }
        name.clear();
        let is_dir = index % 8 == 0;
        name.push_str(if is_dir { "carpeta-" } else { "archivo-" });
        name.push_str(&index.to_string());
        if !is_dir {
            name.push_str(".dat");
        }
        let kind = if is_dir {
            NodeKind::Dir
        } else {
            NodeKind::File
        };
        let mut node = Node::new(kind);
        if !is_dir {
            node.size = 1000 + index % 5000;
            node.disk = 4096;
        }
        if let Some(id) = tree.push(parent, OsStr::new(&name), node) {
            if is_dir {
                dirs.push(id);
            }
        }
    }
    tree.shrink_to_fit();
    tree
}

/// `dirs` carpetas con `files` archivos cada una, repartidas en dos niveles.
fn disk_tree(root: &Path, dirs: usize, files: usize) {
    for dir in 0..dirs {
        let folder = root.join(format!("a{}", dir % 10)).join(format!("b{dir}"));
        fs::create_dir_all(&folder).unwrap();
        for file in 0..files {
            fs::write(folder.join(format!("f{file}.txt")), [0u8; 64]).unwrap();
        }
    }
}

fn scan_tree(root: &Path) -> SharedTree {
    let tree = SharedTree::new(Tree::new(root));
    let (sender, receiver) = flume::unbounded();
    scan(&tree, &ScanOptions::default(), &CancelToken::new(), &sender);
    assert!(matches!(
        receiver.try_iter().last(),
        Some(ScanEvent::Finished {
            outcome: Outcome::Completed,
            ..
        })
    ));
    tree
}

fn tree_1m_nodes(c: &mut Criterion) {
    let tree = synthetic_tree(NODES);
    let bytes = tree.memory_bytes();
    println!(
        "árbol de {NODES} nodos: {:.1} MiB ({} bytes por nodo)",
        bytes as f64 / (1 << 20) as f64,
        bytes as u64 / NODES
    );
    assert!(
        bytes < MEMORY_LIMIT,
        "el árbol de un millón de nodos ocupa {bytes} bytes; el límite es {MEMORY_LIMIT}"
    );
    drop(tree);

    let mut group = c.benchmark_group("tree");
    group
        .sample_size(10)
        .throughput(Throughput::Elements(NODES));
    group.bench_function("build_1m_nodes", |b| b.iter(|| synthetic_tree(NODES)));
    group.finish();
}

fn scan_disk(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let (dirs, files) = (100, 100);
    disk_tree(dir.path(), dirs, files);
    let mut group = c.benchmark_group("scan");
    group
        .sample_size(10)
        .throughput(Throughput::Elements((dirs * files) as u64));
    group.bench_function("disk_10k_files", |b| b.iter(|| scan_tree(dir.path())));
    group.finish();
}

fn rescan_folder(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    disk_tree(dir.path(), 100, 100);
    let tree = scan_tree(dir.path());
    let folder = tree
        .read()
        .find(&dir.path().join("a0/b0"))
        .expect("la carpeta está en el árbol");
    let mut group = c.benchmark_group("rescan");
    group.sample_size(10).throughput(Throughput::Elements(100));
    group.bench_function("one_folder_of_10k_files", |b| {
        b.iter_batched(
            flume::unbounded,
            |(sender, receiver)| {
                rescan(
                    &tree,
                    folder,
                    &ScanOptions::default(),
                    &CancelToken::new(),
                    &sender,
                );
                receiver.try_iter().last()
            },
            BatchSize::PerIteration,
        )
    });
    group.finish();
}

criterion_group!(benches, tree_1m_nodes, scan_disk, rescan_folder);
criterion_main!(benches);
