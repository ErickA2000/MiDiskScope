//! Filtros de Explorar (E5) sobre árboles fabricados: así la categoría y la fecha no dependen
//! del disco (un directorio temporal en `/tmp` hereda la categoría de caché).

use std::ffi::OsStr;

use midiskscope_core::Category;
use midiskscope_scanner::{FileFilter, Node, NodeId, NodeKind, Tree};

const DAY: i64 = 24 * 60 * 60;
const NOW: i64 = 1_800_000_000;

fn add(tree: &mut Tree, name: &str, size: u64, category: Category, modified: i64) -> NodeId {
    let mut node = Node::new(NodeKind::File);
    node.size = size;
    node.disk = size;
    node.category = category;
    node.modified = modified;
    tree.push(NodeId::ROOT, OsStr::new(name), node).unwrap()
}

fn names(tree: &Tree, ids: &[NodeId]) -> Vec<String> {
    ids.iter()
        .map(|id| tree.name(*id).to_string_lossy().into_owned())
        .collect()
}

#[test]
fn an_empty_filter_is_empty_and_matches_every_file_but_no_folder() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "a.txt", 10, Category::Document, NOW);
    let dir = tree
        .push(NodeId::ROOT, OsStr::new("sub"), Node::new(NodeKind::Dir))
        .unwrap();
    let mut node = Node::new(NodeKind::File);
    node.size = 20;
    tree.push(dir, OsStr::new("b.mp4"), node).unwrap();
    let filter = FileFilter::default();
    assert!(filter.is_empty());
    let result = filter.apply(&tree, NOW);
    assert_eq!((result.count, result.size), (2, 30));
    assert!(!filter.matches(&tree, NodeId::ROOT, NOW));
    assert!(!filter.matches(&tree, dir, NOW));
    let with_min = FileFilter {
        min_size: 1,
        ..FileFilter::default()
    };
    assert!(!with_min.is_empty());
}

#[test]
fn category_filter_keeps_only_that_category() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "a.txt", 10, Category::Document, NOW);
    add(&mut tree, "movie.mp4", 20, Category::Video, NOW);
    add(&mut tree, "photo.jpg", 30, Category::Image, NOW);
    let filter = FileFilter {
        category: Some(Category::Video),
        ..FileFilter::default()
    };
    let result = filter.apply(&tree, NOW);
    assert_eq!(names(&tree, &result.files), vec!["movie.mp4"]);
    assert_eq!((result.count, result.size), (1, 20));
}

#[test]
fn extension_filter_ignores_case_and_does_not_match_suffixes() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "a.LOG", 10, Category::Other, NOW);
    add(&mut tree, "b.log", 20, Category::Other, NOW);
    add(&mut tree, "c.logx", 30, Category::Other, NOW);
    add(&mut tree, "log", 40, Category::Other, NOW);
    let filter = FileFilter {
        extension: Some("log".into()),
        ..FileFilter::default()
    };
    let result = filter.apply(&tree, NOW);
    assert_eq!(names(&tree, &result.files), vec!["b.log", "a.LOG"]);
    assert_eq!(result.size, 30);
}

#[test]
fn min_size_includes_files_of_exactly_that_size() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "small", 99, Category::Other, NOW);
    add(&mut tree, "exact", 100, Category::Other, NOW);
    add(&mut tree, "big", 101, Category::Other, NOW);
    let filter = FileFilter {
        min_size: 100,
        ..FileFilter::default()
    };
    let result = filter.apply(&tree, NOW);
    assert_eq!(names(&tree, &result.files), vec!["big", "exact"]);
}

#[test]
fn age_filter_means_strictly_more_than_the_given_days() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "new.txt", 1, Category::Other, NOW - 5 * DAY);
    add(&mut tree, "old.txt", 2, Category::Other, NOW - 400 * DAY);
    add(&mut tree, "edge.txt", 3, Category::Other, NOW - 30 * DAY);
    add(
        &mut tree,
        "over.txt",
        4,
        Category::Other,
        NOW - 30 * DAY - 1,
    );
    let filter = FileFilter {
        older_than_days: Some(30),
        ..FileFilter::default()
    };
    let result = filter.apply(&tree, NOW);
    assert_eq!(names(&tree, &result.files), vec!["over.txt", "old.txt"]);
}

#[test]
fn files_without_a_date_are_excluded_by_the_age_filter() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "nodate.txt", 1, Category::Other, 0);
    let filter = FileFilter {
        older_than_days: Some(0),
        ..FileFilter::default()
    };
    assert_eq!(filter.apply(&tree, NOW).count, 0);
    // Sin el filtro de edad, el archivo sin fecha sí pasa.
    assert_eq!(FileFilter::default().apply(&tree, NOW).count, 1);
}

#[test]
fn filters_combine_with_and() {
    let mut tree = Tree::new("/r");
    let old = NOW - 400 * DAY;
    add(&mut tree, "a.mp4", 500, Category::Video, old);
    add(&mut tree, "b.mp4", 50, Category::Video, old);
    add(&mut tree, "c.mp4", 500, Category::Video, NOW - DAY);
    add(&mut tree, "d.txt", 500, Category::Document, old);
    add(&mut tree, "e.mkv", 500, Category::Video, old);
    let filter = FileFilter {
        category: Some(Category::Video),
        extension: Some("mp4".into()),
        older_than_days: Some(365),
        min_size: 100,
    };
    let result = filter.apply(&tree, NOW);
    assert_eq!(names(&tree, &result.files), vec!["a.mp4"]);
}

#[test]
fn count_and_size_are_totals_even_when_files_is_capped_at_200() {
    let mut tree = Tree::new("/r");
    for n in 1..=250u64 {
        add(&mut tree, &format!("f{n:03}.dat"), n, Category::Other, NOW);
    }
    let result = FileFilter::default().apply(&tree, NOW);
    assert_eq!(result.files.len(), 200);
    assert_eq!(result.count, 250);
    assert_eq!(result.size, (1..=250u64).sum::<u64>());
    assert_eq!(tree.node(result.files[0]).size, 250);
    assert_eq!(tree.node(result.files[199]).size, 51);
}

#[test]
fn nothing_matching_gives_an_empty_result() {
    let mut tree = Tree::new("/r");
    add(&mut tree, "a.txt", 10, Category::Document, NOW);
    let filter = FileFilter {
        category: Some(Category::Video),
        ..FileFilter::default()
    };
    let result = filter.apply(&tree, NOW);
    assert!(result.files.is_empty());
    assert_eq!((result.count, result.size), (0, 0));
}
