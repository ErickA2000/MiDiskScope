//! Ayudas de la tarjeta «Evolución»: el rango del eje y las etiquetas únicas.

use super::*;

fn point(size: u64) -> HistoryPoint {
    HistoryPoint {
        taken_at: 0,
        size,
        files: 0,
    }
}

fn range(sizes: &[u64]) -> (f64, f64) {
    let points: Vec<_> = sizes.iter().map(|&size| point(size)).collect();
    y_range(&points)
}

fn label(text: &str) -> (SharedString, SharedString, SharedString) {
    (text.to_owned().into(), "tip".into(), "value".into())
}

fn axis(labels: &[(SharedString, SharedString, SharedString)]) -> Vec<String> {
    labels.iter().map(|l| l.0.to_string()).collect()
}

#[test]
fn the_range_leaves_a_margin_of_a_fifth_of_the_spread() {
    assert_eq!(range(&[100, 200]), (80.0, 220.0));
}

#[test]
fn the_range_does_not_depend_on_the_order_of_the_points() {
    assert_eq!(range(&[200, 100, 150]), range(&[100, 150, 200]));
}

#[test]
fn equal_sizes_still_give_a_range_that_contains_them() {
    let (min, max) = range(&[1_000, 1_000]);
    assert_eq!((min, max), (990.0, 1_010.0));
}

#[test]
fn the_range_never_goes_below_zero() {
    let (min, max) = range(&[5, 1_000]);
    assert_eq!(min, 0.0);
    assert!(max > 1_000.0);
}

#[test]
fn empty_folders_get_a_non_empty_range() {
    let (min, max) = range(&[0, 0]);
    assert!(max > min, "{min}..{max}");
}

#[test]
fn every_point_fits_inside_the_range() {
    let sizes = [3_000_000_000, 3_100_000_000, 2_900_000_000];
    let (min, max) = range(&sizes);
    assert!(sizes.iter().all(|&s| min < s as f64 && (s as f64) < max));
}

#[test]
fn different_labels_are_left_alone() {
    let mut labels = vec![label("01/03"), label("02/03"), label("03/03")];
    unique_labels(&mut labels);
    assert_eq!(axis(&labels), ["01/03", "02/03", "03/03"]);
}

#[test]
fn repeated_labels_get_invisible_suffixes_that_keep_them_apart() {
    let mut labels = vec![label("10:00"), label("10:00"), label("10:00")];
    unique_labels(&mut labels);
    assert_eq!(
        axis(&labels),
        ["10:00", "10:00\u{200B}", "10:00\u{200B}\u{200B}"]
    );
    let distinct: std::collections::HashSet<_> = axis(&labels).into_iter().collect();
    assert_eq!(distinct.len(), 3);
}

#[test]
fn only_the_repeats_change_and_tooltips_are_untouched() {
    let mut labels = vec![label("a"), label("b"), label("a"), label("b")];
    unique_labels(&mut labels);
    assert_eq!(axis(&labels), ["a", "b", "a\u{200B}", "b\u{200B}"]);
    assert!(labels.iter().all(|l| l.1 == "tip" && l.2 == "value"));
}

#[test]
fn no_labels_or_a_single_label_are_fine() {
    let mut none: Vec<(SharedString, SharedString, SharedString)> = Vec::new();
    unique_labels(&mut none);
    assert!(none.is_empty());
    let mut one = vec![label("x")];
    unique_labels(&mut one);
    assert_eq!(axis(&one), ["x"]);
}
