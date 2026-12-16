//! `ScanReport` (E7): JSON y CSV de un escaneo.

mod common;

use common::{run, write};
use midiskscope_scanner::{Insights, ScanReport};
use tempfile::TempDir;

fn report(top: usize) -> (TempDir, ScanReport) {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("big.bin"), 300);
    write(dir.path().join("sub/mid, \"x\".bin"), 200);
    write(dir.path().join("sub/small.bin"), 100);
    let scanned = run(dir.path());
    let (_, progress) = scanned.finished();
    let tree = scanned.tree.read();
    let insights = Insights::new(&tree, 0);
    let report = ScanReport::new(&tree, progress, &insights, top);
    (dir, report)
}

#[test]
fn report_lists_children_and_largest_files_biggest_first() {
    let (dir, report) = report(10);
    assert_eq!(report.size, 600);
    assert_eq!(report.root, dir.path());
    let children: Vec<_> = report.children.iter().map(|e| (e.size, e.dir)).collect();
    assert_eq!(children, vec![(300, false), (300, true)]);
    let largest: Vec<_> = report.largest.iter().map(|e| e.size).collect();
    assert_eq!(largest, vec![300, 200, 100]);
    assert!(report.largest.iter().all(|e| !e.dir));
}

#[test]
fn report_respects_the_top_limit() {
    let (_dir, report) = report(1);
    assert_eq!(report.children.len(), 1);
    assert_eq!(report.largest.len(), 1);
}

#[test]
fn json_has_the_documented_keys_and_values() {
    let (_dir, report) = report(10);
    let json = report.json();
    assert_eq!(json["size"], 600);
    assert_eq!(json["files"], 3);
    assert_eq!(json["dirs"], 1);
    assert_eq!(json["issues"], 0);
    assert!(json["seconds"].is_number());
    assert_eq!(json["children"].as_array().unwrap().len(), 2);
    assert_eq!(json["largest_files"][0]["size"], 300);
    assert!(json["largest_files"][0].get("dir").is_none());
    assert!(json["children"][0].get("dir").is_some());
}

#[test]
fn csv_has_header_total_children_and_largest_rows_with_quoting() {
    let (dir, report) = report(10);
    let csv = report.csv();
    let lines: Vec<_> = csv.split("\r\n").collect();
    assert_eq!(lines[0], "section,path,size,dir,files");
    assert_eq!(
        lines[1],
        format!("total,{},600,true,3", dir.path().display())
    );
    assert_eq!(lines.iter().filter(|l| l.starts_with("child,")).count(), 2);
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("largest,")).count(),
        3
    );
    // La ruta con coma y comillas va entre comillas, con las comillas duplicadas.
    assert!(csv.contains(",\"/"));
    assert!(csv.contains("mid, \"\"x\"\".bin\",200"));
    assert!(csv.ends_with("\r\n"));
}
