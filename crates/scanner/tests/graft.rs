use std::ffi::OsStr;
use std::path::PathBuf;

use midiskscope_core::Category;
use midiskscope_scanner::{Node, NodeId, NodeKind, Tree};

fn file(size: u64, category: Category) -> Node {
    let mut node = Node::new(NodeKind::File);
    node.size = size;
    node.disk = size;
    node.category = category;
    node
}

fn dir(tree: &mut Tree, parent: NodeId, name: &str) -> NodeId {
    tree.push(parent, OsStr::new(name), Node::new(NodeKind::Dir))
        .unwrap()
}

fn add(tree: &mut Tree, parent: NodeId, name: &str, size: u64, category: Category) -> NodeId {
    tree.push(parent, OsStr::new(name), file(size, category))
        .unwrap()
}

struct Fixture {
    tree: Tree,
    a: NodeId,
    old_file: NodeId,
    old_deep: NodeId,
    other: NodeId,
}

/// /r -> a/{old.mp4 100, deep/x.txt 50}, other/o.zip 30, top.bin 5
fn fixture() -> Fixture {
    let mut tree = Tree::new("/r");
    let a = dir(&mut tree, NodeId::ROOT, "a");
    let old_file = add(&mut tree, a, "old.mp4", 100, Category::Video);
    let deep = dir(&mut tree, a, "deep");
    let old_deep = add(&mut tree, deep, "x.txt", 50, Category::Document);
    let other_dir = dir(&mut tree, NodeId::ROOT, "other");
    let other = add(&mut tree, other_dir, "o.zip", 30, Category::Archive);
    add(&mut tree, NodeId::ROOT, "top.bin", 5, Category::Other);
    tree.add_issue(PathBuf::from("/r/a/deep/denied"), "denied".into());
    tree.add_issue(PathBuf::from("/r/other/denied"), "denied".into());
    Fixture {
        tree,
        a,
        old_file,
        old_deep,
        other,
    }
}

/// Árbol de /r/a con `new.mp4` (7) y `n/y.zip` (3).
fn sub_tree() -> Tree {
    let mut sub = Tree::new("/r/a");
    add(&mut sub, NodeId::ROOT, "new.mp4", 7, Category::Video);
    let n = dir(&mut sub, NodeId::ROOT, "n");
    add(&mut sub, n, "y.zip", 3, Category::Archive);
    sub
}

#[test]
fn replace_contents_recomputes_folder_and_ancestor_totals() {
    let mut f = fixture();
    assert!(f.tree.replace_contents(f.a, &sub_tree()));
    let a = f.tree.node(f.a);
    assert_eq!((a.size, a.files), (10, 2));
    let root = f.tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (10 + 30 + 5, 4));
}

#[test]
fn replace_contents_leaves_sibling_folders_untouched() {
    let mut f = fixture();
    f.tree.replace_contents(f.a, &sub_tree());
    let other = f.tree.find(&PathBuf::from("/r/other")).unwrap();
    assert_eq!(f.tree.node(other).size, 30);
    assert!(!f.tree.is_removed(f.other));
}

#[test]
fn replace_contents_marks_old_children_as_removed() {
    let mut f = fixture();
    f.tree.replace_contents(f.a, &sub_tree());
    assert!(f.tree.is_removed(f.old_file));
    assert!(f.tree.is_removed(f.old_deep));
    assert!(f.tree.find(&PathBuf::from("/r/a/old.mp4")).is_none());
}

#[test]
fn replace_contents_makes_new_nodes_findable_by_path() {
    let mut f = fixture();
    f.tree.replace_contents(f.a, &sub_tree());
    let new = f.tree.find(&PathBuf::from("/r/a/new.mp4")).unwrap();
    assert_eq!(f.tree.node(new).size, 7);
    let deep = f.tree.find(&PathBuf::from("/r/a/n/y.zip")).unwrap();
    assert_eq!(f.tree.node(deep).size, 3);
    assert_eq!(f.tree.path(deep), PathBuf::from("/r/a/n/y.zip"));
}

#[test]
fn replace_contents_updates_dir_count_and_category_totals() {
    let mut f = fixture();
    assert_eq!(f.tree.dir_count(), 3);
    f.tree.replace_contents(f.a, &sub_tree());
    // a, other y n; `deep` desapareció.
    assert_eq!(f.tree.dir_count(), 3);
    assert_eq!(f.tree.category(Category::Video).size, 7);
    assert_eq!(f.tree.category(Category::Document).size, 0);
    assert_eq!(f.tree.category(Category::Archive).size, 33);
    assert_eq!(f.tree.category(Category::Archive).files, 2);
}

#[test]
fn replace_contents_replaces_only_issues_under_the_folder() {
    let mut f = fixture();
    let mut sub = sub_tree();
    sub.add_issue(PathBuf::from("/r/a/new-problem"), "locked".into());
    f.tree.replace_contents(f.a, &sub);
    let paths: Vec<_> = f.tree.issues().iter().map(|i| i.path.clone()).collect();
    assert_eq!(paths.len(), 2);
    assert!(paths.contains(&PathBuf::from("/r/other/denied")));
    assert!(paths.contains(&PathBuf::from("/r/a/new-problem")));
    assert_eq!(f.tree.issue_count(), 2);
}

#[test]
fn replace_contents_keeps_issue_count_when_the_list_was_truncated() {
    let mut f = fixture();
    // Sin problemas en el subárbol: se pierden los 2 de /r/a/deep, no los de fuera.
    f.tree.replace_contents(f.a, &Tree::new("/r/a"));
    assert_eq!(f.tree.issue_count(), 1);
    assert_eq!(f.tree.issues().len(), 1);
}

#[test]
fn replace_contents_refuses_removed_nodes() {
    let mut f = fixture();
    let a = f.a;
    assert!(f.tree.remove(a));
    assert!(!f.tree.replace_contents(a, &sub_tree()));
    assert!(f.tree.is_removed(a));
    assert_eq!(f.tree.node(NodeId::ROOT).size, 35);
}

#[test]
fn replace_contents_refuses_files_without_changes() {
    let mut f = fixture();
    let before = f.tree.node(NodeId::ROOT).size;
    assert!(!f.tree.replace_contents(f.old_file, &sub_tree()));
    assert_eq!(f.tree.node(NodeId::ROOT).size, before);
    assert!(!f.tree.is_removed(f.old_file));
}

#[test]
fn replace_contents_with_an_empty_tree_empties_the_folder() {
    let mut f = fixture();
    assert!(f.tree.replace_contents(f.a, &Tree::new("/r/a")));
    assert_eq!(f.tree.children(f.a).count(), 0);
    assert_eq!(f.tree.node(f.a).size, 0);
    assert_eq!(f.tree.node(f.a).files, 0);
    assert_eq!(f.tree.node(NodeId::ROOT).size, 35);
}

#[test]
fn replace_contents_can_replace_the_root() {
    let mut f = fixture();
    let mut sub = Tree::new("/r");
    add(&mut sub, NodeId::ROOT, "only.bin", 9, Category::Other);
    assert!(f.tree.replace_contents(NodeId::ROOT, &sub));
    let root = f.tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (9, 1));
    assert_eq!(f.tree.dir_count(), 0);
    assert!(f.tree.is_removed(f.a));
    assert!(f.tree.find(&PathBuf::from("/r/only.bin")).is_some());
    assert_eq!(f.tree.issue_count(), 0);
}

#[test]
fn replace_contents_takes_the_modified_time_of_the_new_folder() {
    let mut f = fixture();
    let mut sub = sub_tree();
    sub.root_node_mut().modified = 1234;
    f.tree.replace_contents(f.a, &sub);
    assert_eq!(f.tree.node(f.a).modified, 1234);
}

#[test]
fn replace_contents_drops_the_directories_that_disappeared() {
    let mut f = fixture();
    f.tree.replace_contents(f.a, &Tree::new("/r/a"));
    // Solo quedan `a` y `other`.
    assert_eq!(f.tree.dir_count(), 2);
}
