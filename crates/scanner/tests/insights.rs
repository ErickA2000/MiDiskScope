use std::ffi::OsStr;

use midiskscope_core::Category;
use midiskscope_scanner::{Insights, Node, NodeId, NodeKind, Tree};

const NOW: i64 = 2_000_000_000;
const YEAR: i64 = 365 * 24 * 60 * 60;

fn add(tree: &mut Tree, name: &str, size: u64, modified: i64) -> NodeId {
    let mut node = Node::new(NodeKind::File);
    node.size = size;
    node.modified = modified;
    node.category = Category::from_file_name(OsStr::new(name));
    tree.push(NodeId::ROOT, OsStr::new(name), node).unwrap()
}

fn names(tree: &Tree, ids: &[NodeId]) -> Vec<String> {
    ids.iter().map(|id| tree.display_name(*id)).collect()
}

#[test]
fn extensions_merge_case_variants_and_sort_by_size() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "A.JPG", 10, NOW);
    add(&mut tree, "b.jpg", 20, NOW);
    add(&mut tree, "c.Mp4", 100, NOW);
    add(&mut tree, "noext", 500, NOW);
    let insights = Insights::new(&tree, NOW);

    let summary: Vec<_> = insights
        .extensions
        .iter()
        .map(|e| (e.extension.as_str(), e.size, e.files, e.category))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("mp4", 100, 1, Category::Video),
            ("jpg", 30, 2, Category::Image),
        ]
    );
}

#[test]
fn largest_are_sorted_from_big_to_small_and_include_extensionless_files() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "small.txt", 1, NOW);
    add(&mut tree, "noext", 500, NOW);
    add(&mut tree, "mid.bin", 50, NOW);
    let dir = tree
        .push(NodeId::ROOT, OsStr::new("dir"), Node::new(NodeKind::Dir))
        .unwrap();
    let insights = Insights::new(&tree, NOW);
    assert_eq!(
        names(&tree, &insights.largest),
        ["noext", "mid.bin", "small.txt"]
    );
    assert!(!insights.largest.contains(&dir));
}

#[test]
fn largest_is_capped_at_200_keeping_the_biggest() {
    let mut tree = Tree::new("/r");
    for size in 1..=250u64 {
        add(&mut tree, &format!("f{size}.bin"), size, NOW);
    }
    let insights = Insights::new(&tree, NOW);
    assert_eq!(insights.largest.len(), 200);
    assert_eq!(tree.display_name(insights.largest[0]), "f250.bin");
    assert_eq!(tree.display_name(insights.largest[199]), "f51.bin");
}

#[test]
fn old_files_are_those_unmodified_for_more_than_a_year_before_now() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "ancient.log", 10, NOW - YEAR - 1);
    add(&mut tree, "exactly-a-year.log", 20, NOW - YEAR);
    add(&mut tree, "recent.log", 30, NOW - 10);
    add(&mut tree, "unknown-date.log", 40, 0);
    add(&mut tree, "older.log", 50, NOW - 3 * YEAR);
    let insights = Insights::new(&tree, NOW);
    assert_eq!(names(&tree, &insights.old), ["older.log", "ancient.log"]);
}

#[test]
fn old_depends_on_the_now_given() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "f.log", 10, NOW);
    assert!(Insights::new(&tree, NOW).old.is_empty());
    assert_eq!(Insights::new(&tree, NOW + YEAR + 1).old.len(), 1);
}

#[test]
fn removed_files_are_excluded() {
    let mut tree = Tree::new("/r");
    let gone = add(&mut tree, "gone.jpg", 999, NOW - 5 * YEAR);
    add(&mut tree, "kept.jpg", 1, NOW);
    tree.remove(gone);
    let insights = Insights::new(&tree, NOW);
    assert_eq!(names(&tree, &insights.largest), ["kept.jpg"]);
    assert!(insights.old.is_empty());
    assert_eq!(insights.extensions[0].size, 1);
    assert_eq!(insights.extensions[0].files, 1);
}

#[test]
fn empty_tree_has_no_insights() {
    let insights = Insights::new(&Tree::new("/r"), NOW);
    assert!(insights.extensions.is_empty());
    assert!(insights.largest.is_empty());
    assert!(insights.old.is_empty());
}
