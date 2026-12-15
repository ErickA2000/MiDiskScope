//! La tarjeta «Desde el último escaneo» solo existe cuando hay una comparación.

use std::fs;
use std::path::Path;

use gpui_kit::{px, AppContext as _, Entity, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use super::*;
use crate::state::AppState;

const MIB: usize = 1024 * 1024;

fn open<'a>(
    cx: &'a mut TestAppContext,
    history: &Path,
) -> (
    Entity<SummaryView>,
    Entity<AppState>,
    &'a mut VisualTestContext,
) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |state, _| state.history_dir = Some(history.to_owned()));
    let shared = state.clone();
    let (view, vcx) = cx.add_window_view(move |_, cx| SummaryView::new(shared, cx));
    vcx.simulate_resize(gpui_kit::size(px(1200.), px(900.)));
    (view, state, vcx)
}

fn scan(state: &Entity<AppState>, root: &Path, cx: &mut VisualTestContext, ready: bool) {
    let root = root.to_owned();
    state.update(cx, |state, cx| state.start_scan(root, cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        let done = state.read_with(cx, |s, _| {
            s.scan
                .as_ref()
                .is_some_and(|s| !s.is_running() && (!ready || s.history.is_some()))
        });
        if done {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

fn has_card(view: &Entity<SummaryView>, cx: &mut VisualTestContext) -> bool {
    view.update(cx, |view, cx| {
        let state = view.state.clone();
        let state = state.read(cx);
        let scan = state.scan.as_ref().expect("hay escaneo");
        view.render_history(scan, cx).is_some()
    })
}

fn folder() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("big")).unwrap();
    fs::write(dir.path().join("big/a.bin"), vec![b'x'; MIB * 3 / 2]).unwrap();
    dir
}

#[gpui_kit::test]
fn the_card_is_absent_after_the_first_scan_and_present_after_the_second(cx: &mut TestAppContext) {
    let (dir, history) = (folder(), TempDir::new().unwrap());
    let (view, state, cx) = open(cx, history.path());
    scan(&state, dir.path(), cx, false);
    assert!(!has_card(&view, cx));
    // Espera a que se guarde la primera instantánea antes de repetir el escaneo.
    for _ in 0..10_000 {
        cx.run_until_parked();
        if fs::read_dir(history.path()).is_ok_and(|d| d.count() == 1) {
            break;
        }
        std::thread::yield_now();
    }
    fs::write(dir.path().join("big/a.bin"), vec![b'x'; MIB * 5]).unwrap();
    scan(&state, dir.path(), cx, true);
    assert!(has_card(&view, cx));
    cx.simulate_resize(gpui_kit::size(px(1201.), px(900.)));
}

#[gpui_kit::test]
fn the_card_disappears_when_history_is_turned_off(cx: &mut TestAppContext) {
    let (dir, history) = (folder(), TempDir::new().unwrap());
    let (view, state, cx) = open(cx, history.path());
    scan(&state, dir.path(), cx, false);
    for _ in 0..10_000 {
        cx.run_until_parked();
        if fs::read_dir(history.path()).is_ok_and(|d| d.count() == 1) {
            break;
        }
        std::thread::yield_now();
    }
    scan(&state, dir.path(), cx, true);
    assert!(has_card(&view, cx));
    state.update(cx, |state, cx| state.set_keep_history(false, cx));
    assert!(!has_card(&view, cx));
}
