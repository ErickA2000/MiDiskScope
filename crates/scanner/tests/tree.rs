use std::ffi::OsStr;
use std::path::PathBuf;

use midiskscope_core::Category;
use midiskscope_scanner::{Node, NodeId, NodeKind, Tree};

fn file(size: u64, category: Category) -> Node {
    let mut node = Node::new(NodeKind::File);
    node.size = size;
    node.disk = size * 2;
    node.category = category;
    node
}

struct Fixture {
    tree: Tree,
    a: NodeId,
    a1: NodeId,
    a2: NodeId,
    b: NodeId,
}

/// root(/r) -> a/{a1.mp4 100, a2.txt 50}, b.zip 30
fn fixture() -> Fixture {
    let mut tree = Tree::new("/r");
    let a = tree
        .push(NodeId::ROOT, OsStr::new("a"), Node::new(NodeKind::Dir))
        .unwrap();
    let a1 = tree
        .push(a, OsStr::new("a1.mp4"), file(100, Category::Video))
        .unwrap();
    let a2 = tree
        .push(a, OsStr::new("a2.txt"), file(50, Category::Document))
        .unwrap();
    let b = tree
        .push(
            NodeId::ROOT,
            OsStr::new("b.zip"),
            file(30, Category::Archive),
        )
        .unwrap();
    Fixture { tree, a, a1, a2, b }
}

#[test]
fn push_accumulates_totals_in_every_ancestor() {
    let f = fixture();
    let (root, a) = (f.tree.node(NodeId::ROOT), f.tree.node(f.a));
    assert_eq!((root.size, root.disk, root.files), (180, 360, 3));
    assert_eq!((a.size, a.disk, a.files), (150, 300, 2));
    assert_eq!(f.tree.dir_count(), 1);
    assert_eq!(f.tree.category(Category::Video).size, 100);
    assert_eq!(f.tree.category(Category::Archive).files, 1);
}

#[test]
fn names_and_display_names_come_from_the_pushed_name() {
    let f = fixture();
    assert_eq!(f.tree.name(f.a1), OsStr::new("a1.mp4"));
    assert_eq!(f.tree.display_name(f.b), "b.zip");
    assert_eq!(f.tree.display_name(NodeId::ROOT), "r");
    assert_eq!(f.tree.root(), PathBuf::from("/r"));
}

#[test]
fn root_directory_keeps_its_own_name() {
    let tree = Tree::new("/");
    assert_eq!(tree.display_name(NodeId::ROOT), "/");
}

#[test]
fn push_rejects_names_longer_than_64_kib() {
    let mut f = fixture();
    let long = "x".repeat(70_000);
    let pushed = f
        .tree
        .push(f.a, OsStr::new(&long), file(1, Category::Other));
    assert!(pushed.is_none());
    assert_eq!(f.tree.node(f.a).size, 150);
    assert_eq!(f.tree.children(f.a).count(), 2);
}

#[test]
fn path_and_find_round_trip_for_every_node() {
    let f = fixture();
    for (id, _) in f.tree.iter() {
        assert_eq!(f.tree.find(&f.tree.path(id)), Some(id));
    }
    assert_eq!(f.tree.path(f.a2), PathBuf::from("/r/a/a2.txt"));
    assert_eq!(f.tree.path(NodeId::ROOT), PathBuf::from("/r"));
}

#[test]
fn find_returns_none_outside_the_tree_or_for_missing_paths() {
    let f = fixture();
    assert_eq!(f.tree.find(&PathBuf::from("/otro/a")), None);
    assert_eq!(f.tree.find(&PathBuf::from("/r/a/nope")), None);
    assert_eq!(f.tree.find(&PathBuf::from("/r")), Some(NodeId::ROOT));
}

#[test]
fn children_by_size_sorts_descending_then_by_name() {
    let mut f = fixture();
    let tie = f
        .tree
        .push(NodeId::ROOT, OsStr::new("a-tie"), file(30, Category::Other))
        .unwrap();
    // a (150), a-tie (30) y b.zip (30): el empate se resuelve por nombre.
    assert_eq!(f.tree.children_by_size(NodeId::ROOT), vec![f.a, tie, f.b]);
    assert_eq!(f.tree.children_by_size(f.a), vec![f.a1, f.a2]);
}

#[test]
fn ancestors_walk_from_the_node_to_the_root() {
    let f = fixture();
    let chain: Vec<_> = f.tree.ancestors(f.a1).collect();
    assert_eq!(chain, vec![f.a1, f.a, NodeId::ROOT]);
    assert_eq!(f.tree.ancestors(NodeId::ROOT).count(), 1);
}

#[test]
fn remove_subtracts_totals_from_ancestors_and_categories() {
    let mut f = fixture();
    assert!(f.tree.remove(f.a));
    let root = f.tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.disk, root.files), (30, 60, 1));
    assert_eq!(f.tree.dir_count(), 0);
    assert_eq!(f.tree.category(Category::Video).size, 0);
    assert_eq!(f.tree.category(Category::Document).files, 0);
    assert_eq!(f.tree.category(Category::Archive).size, 30);
    for id in [f.a, f.a1, f.a2] {
        assert!(f.tree.is_removed(id));
    }
    assert!(!f.tree.is_removed(f.b));
    assert_eq!(f.tree.find(&PathBuf::from("/r/a/a1.mp4")), None);
    assert_eq!(f.tree.iter().count(), 2);
}

#[test]
fn remove_works_for_a_nested_file_that_is_not_the_first_child() {
    let mut f = fixture();
    // a2 se añadió después que a1, así que `a1` queda al final de la lista de hermanos.
    assert!(f.tree.remove(f.a1));
    assert_eq!(f.tree.node(f.a).size, 50);
    assert_eq!(f.tree.node(NodeId::ROOT).size, 80);
    assert_eq!(f.tree.children(f.a).collect::<Vec<_>>(), vec![f.a2]);
    assert!(f.tree.remove(f.a2));
    assert_eq!(f.tree.children(f.a).count(), 0);
    assert_eq!(f.tree.node(f.a).files, 0);
}

#[test]
fn remove_twice_and_removing_the_root_are_rejected() {
    let mut f = fixture();
    assert!(f.tree.remove(f.b));
    assert!(!f.tree.remove(f.b));
    assert!(!f.tree.remove(NodeId::ROOT));
    assert_eq!(f.tree.node(NodeId::ROOT).size, 150);
}

#[test]
fn folder_category_is_the_one_of_its_heaviest_child() {
    let mut f = fixture();
    f.tree.refresh_dir_categories();
    assert_eq!(f.tree.node(f.a).category, Category::Video);
    // Entre `a` (150, vídeo) y `b.zip` (30) gana la carpeta.
    assert_eq!(f.tree.node(NodeId::ROOT).category, Category::Video);
}

#[test]
fn folder_category_ignores_removed_children() {
    let mut f = fixture();
    f.tree.remove(f.a1);
    f.tree.refresh_dir_categories();
    assert_eq!(f.tree.node(f.a).category, Category::Document);
}

#[test]
fn issues_keep_the_first_thousand_but_count_all() {
    let mut tree = Tree::new("/r");
    for index in 0..1005 {
        tree.add_issue(PathBuf::from(format!("/r/{index}")), "denegado".into());
    }
    assert_eq!(tree.issues().len(), 1000);
    assert_eq!(tree.issue_count(), 1005);
    assert_eq!(tree.issues()[0].path, PathBuf::from("/r/0"));
}

#[test]
fn node_parent_is_none_only_for_the_root() {
    let f = fixture();
    assert_eq!(f.tree.node(NodeId::ROOT).parent(), None);
    assert_eq!(f.tree.node(f.a1).parent(), Some(f.a));
}
