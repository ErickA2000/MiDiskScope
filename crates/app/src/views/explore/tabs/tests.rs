//! Pestañas de Explorar: la de «Filtrar» (E5) tiene etiqueta traducida y sus archivos salen
//! del resultado del filtro.

use std::collections::HashSet;

use gpui_kit::{AppContext as _, TestAppContext};
use midiskscope_scanner::{Filtered, NodeId};
use tempfile::TempDir;

use super::*;
use crate::state::AppState;

#[test]
fn filter_is_the_last_of_five_distinct_tabs() {
    assert_eq!(Tab::ALL.len(), 5);
    assert_eq!(Tab::ALL.last(), Some(&Tab::Filter));
    let keys: HashSet<_> = Tab::ALL.iter().map(|tab| tab.label_key()).collect();
    assert_eq!(keys.len(), Tab::ALL.len());
}

#[gpui_kit::test]
fn every_tab_label_is_translated(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for tab in Tab::ALL {
        let key = tab.label_key();
        let text = cx.update(|cx| t(key, cx));
        assert_ne!(text.as_ref(), key, "falta la clave {key}");
    }
}

#[gpui_kit::test]
fn the_filter_tab_lists_the_filter_result_and_nothing_before_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("a.bin"), [0u8; 10]).unwrap();
    let state = cx.new(AppState::new);
    let host = state.clone();
    let (view, cx) = cx.add_window_view(|window, cx| ExploreView::new(host, window, cx));
    let root = dir.path().to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| !s.is_scanning()) {
            break;
        }
        std::thread::yield_now();
    }
    let files = vec![NodeId::ROOT];
    view.update(cx, |view, cx| {
        view.tab = Tab::Filter;
        let state = view.state.clone();
        let scan = state.read(cx).scan.as_ref().unwrap();
        assert!(view.tab_files(scan).is_empty());
        view.filter.result = Some(Filtered {
            files: files.clone(),
            count: 1,
            size: 1,
        });
        assert_eq!(view.tab_files(scan), files.as_slice());
    });
}
