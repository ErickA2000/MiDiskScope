//! Informes exportables: formatos, nombres de archivo y cuándo hay algo que exportar. Los
//! archivos escaneados viven en un `TempDir`.

use std::fs;
use std::path::Path;

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use midiskscope_cleaner::{CleanOutcome, DeleteMode};
use midiskscope_core::CancelToken;
use tempfile::TempDir;

use super::*;
use crate::i18n::t;
use crate::state::clean::CleanResult;

fn new_state(cx: &mut TestAppContext) -> Entity<AppState> {
    cx.update(crate::init);
    cx.executor().allow_parking();
    cx.new(AppState::new)
}

fn scan_and_wait(cx: &mut TestAppContext, state: &Entity<AppState>, root: &Path) {
    let root = root.to_owned();
    state.update(cx, |state, cx| state.start_scan(root, cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| s.scan.as_ref().is_some_and(|s| !s.is_running())) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("el escaneo no terminó");
}

/// root/{a/f.bin 40, d.txt 100}
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("a")).unwrap();
    fs::write(dir.path().join("a/f.bin"), vec![b'x'; 40]).unwrap();
    fs::write(dir.path().join("d.txt"), vec![b'x'; 100]).unwrap();
    dir
}

fn scan_export(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    format: ExportFormat,
) -> Option<Export> {
    state.read_with(cx, |s, _| s.scan_export(format))
}

fn clean_export(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    format: ExportFormat,
) -> Option<Export> {
    state.read_with(cx, |s, _| s.clean_export(format))
}

fn outcome(size: u64) -> CleanOutcome {
    CleanOutcome {
        size,
        ..CleanOutcome::default()
    }
}

#[test]
fn formats_have_distinct_extensions_and_every_format_is_listed() {
    assert_eq!(ExportFormat::Json.extension(), "json");
    assert_eq!(ExportFormat::Csv.extension(), "csv");
    assert_eq!(ExportFormat::ALL, [ExportFormat::Json, ExportFormat::Csv]);
}

#[gpui_kit::test]
fn every_format_label_is_translated(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for format in ExportFormat::ALL {
        let key = format.label_key();
        let text = cx.update(|cx| t(key, cx));
        assert_ne!(text.as_ref(), key, "falta la clave {key}");
    }
}

#[gpui_kit::test]
fn there_is_no_scan_report_before_scanning(cx: &mut TestAppContext) {
    let state = new_state(cx);
    for format in ExportFormat::ALL {
        assert_eq!(scan_export(cx, &state, format), None);
    }
}

#[gpui_kit::test]
fn there_is_no_scan_report_while_the_scan_runs(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    state.update(cx, |s, cx| s.start_scan(dir.path().into(), cx));
    assert!(state.read_with(cx, |s, _| s.is_scanning()));
    assert_eq!(scan_export(cx, &state, ExportFormat::Json), None);
    scan_and_wait(cx, &state, dir.path());
}

#[gpui_kit::test]
fn the_json_scan_report_has_the_totals_and_a_dated_name(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let export = scan_export(cx, &state, ExportFormat::Json).unwrap();
    assert!(
        export.name.starts_with("midiskscope-scan-"),
        "{}",
        export.name
    );
    assert!(export.name.ends_with(".json"), "{}", export.name);
    assert!(export.contents.ends_with('\n'));
    let json: serde_json::Value = serde_json::from_str(&export.contents).unwrap();
    assert_eq!(json["size"], 140);
    assert_eq!(json["files"], 2);
    assert_eq!(json["largest_files"][0]["size"], 100);
}

#[gpui_kit::test]
fn the_csv_scan_report_starts_with_a_header_and_the_total(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let export = scan_export(cx, &state, ExportFormat::Csv).unwrap();
    assert!(export.name.ends_with(".csv"), "{}", export.name);
    let mut lines = export.contents.lines();
    assert_eq!(lines.next(), Some("section,path,size,dir,files"));
    assert!(lines.next().unwrap().starts_with("total,"));
    assert!(export.contents.contains("largest,"));
}

#[gpui_kit::test]
fn a_cancelled_scan_can_still_be_exported(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    state.update(cx, |s, cx| {
        s.start_scan(dir.path().into(), cx);
        s.cancel_task();
    });
    for _ in 0..10_000 {
        cx.run_until_parked();
        if !state.read_with(cx, |s, _| s.is_scanning()) {
            break;
        }
        std::thread::yield_now();
    }
    assert!(scan_export(cx, &state, ExportFormat::Json).is_some());
}

#[gpui_kit::test]
fn there_is_no_cleanup_report_before_cleaning_or_analyzing(cx: &mut TestAppContext) {
    let state = new_state(cx);
    assert_eq!(clean_export(cx, &state, ExportFormat::Json), None);
}

#[gpui_kit::test]
fn an_analysis_exports_as_a_cleanup_analysis(cx: &mut TestAppContext) {
    let state = new_state(cx);
    state.update(cx, |s, _| s.clean.analysis = Some(Vec::new()));
    let json = clean_export(cx, &state, ExportFormat::Json).unwrap();
    assert!(json.name.starts_with("midiskscope-cleanup-analysis-"));
    assert_eq!(json.contents.trim(), "[]");
    let csv = clean_export(cx, &state, ExportFormat::Csv).unwrap();
    assert!(csv.name.ends_with(".csv"));
    assert!(csv.contents.starts_with("id,risk,"), "{}", csv.contents);
}

#[gpui_kit::test]
fn there_is_no_cleanup_report_while_analyzing(cx: &mut TestAppContext) {
    let state = new_state(cx);
    state.update(cx, |s, _| {
        s.clean.analysis = Some(Vec::new());
        s.clean.analyzing = Some(CancelToken::new());
    });
    assert_eq!(clean_export(cx, &state, ExportFormat::Json), None);
}

#[gpui_kit::test]
fn a_cleanup_result_wins_over_the_analysis(cx: &mut TestAppContext) {
    let state = new_state(cx);
    state.update(cx, |s, _| {
        s.clean.analysis = Some(Vec::new());
        s.clean.result = Some(CleanResult {
            outcome: outcome(30),
            mode: DeleteMode::Permanent,
        });
    });
    let json = clean_export(cx, &state, ExportFormat::Json).unwrap();
    assert!(json.name.starts_with("midiskscope-cleanup-"));
    assert!(!json.name.contains("analysis"), "{}", json.name);
    let value: serde_json::Value = serde_json::from_str(&json.contents).unwrap();
    assert_eq!(value["freed"], 30);
    let csv = clean_export(cx, &state, ExportFormat::Csv).unwrap();
    assert!(csv.contents.lines().nth(1).unwrap().starts_with("total,"));
}
