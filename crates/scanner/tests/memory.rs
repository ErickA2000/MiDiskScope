use std::ffi::OsStr;

use midiskscope_scanner::{Node, NodeId, NodeKind, Tree};

fn file(size: u64) -> Node {
    let mut node = Node::new(NodeKind::File);
    node.size = size;
    node
}

#[test]
fn memory_bytes_grows_with_every_node() {
    let mut tree = Tree::new("/r");
    let empty = tree.memory_bytes();
    for index in 0..1000 {
        tree.push(NodeId::ROOT, OsStr::new(&format!("f{index}")), file(1));
    }
    assert!(tree.memory_bytes() > empty + 1000 * std::mem::size_of::<Node>() / 2);
}

#[test]
fn memory_bytes_grows_with_longer_names() {
    let mut short = Tree::new("/r");
    let mut long = Tree::new("/r");
    for index in 0..500 {
        short.push(NodeId::ROOT, OsStr::new(&format!("{index}")), file(1));
        let name = format!("{index}-{}", "n".repeat(200));
        long.push(NodeId::ROOT, OsStr::new(&name), file(1));
    }
    short.shrink_to_fit();
    long.shrink_to_fit();
    assert!(long.memory_bytes() >= short.memory_bytes() + 500 * 190);
}

#[test]
fn memory_bytes_counts_stored_issues() {
    let mut tree = Tree::new("/r");
    let before = tree.memory_bytes();
    tree.add_issue("/r/denied".into(), "permission denied".into());
    assert!(tree.memory_bytes() >= before + "/r/denied".len() + "permission denied".len());
}

#[test]
fn memory_per_node_stays_small_in_a_large_tree() {
    const NODES: usize = 200_000;
    let mut tree = Tree::new("/r");
    let mut parent = NodeId::ROOT;
    for index in 0..NODES {
        let name = format!("file-{index}.dat");
        if index % 50 == 0 {
            parent = tree
                .push(NodeId::ROOT, OsStr::new(&format!("dir{index}")), {
                    Node::new(NodeKind::Dir)
                })
                .unwrap();
        }
        tree.push(parent, OsStr::new(&name), file(1)).unwrap();
    }
    tree.shrink_to_fit();
    let per_node = tree.memory_bytes() / NODES;
    assert!(per_node < 100, "{per_node} bytes por nodo");
}
