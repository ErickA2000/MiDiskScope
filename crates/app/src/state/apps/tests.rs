//! Estado de Aplicaciones con un inventario falso: nunca se leen los paquetes del equipo.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use midiskscope_apps::{App, Inventory, Source};
use midiskscope_core::CancelToken;

use super::fake::{app, apps, FakeInventory};
use super::AppsState;
use crate::state::{AppState, StateEvent};

fn new_state(cx: &mut TestAppContext, inventory: Arc<dyn Inventory>) -> Entity<AppState> {
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |s, _| s.apps = AppsState::with_inventory(inventory));
    state
}

fn wait_loaded(cx: &mut TestAppContext, state: &Entity<AppState>) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| s.apps.loading.is_none()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la lectura no terminó");
}

#[gpui_kit::test]
fn nothing_is_read_until_asked(cx: &mut TestAppContext) {
    let inventory = Arc::new(FakeInventory::new(apps()));
    let state = new_state(cx, inventory.clone());
    cx.run_until_parked();
    assert!(state.read_with(cx, |s, _| s.apps.apps.is_none()));
    assert_eq!(*inventory.loads.lock().unwrap(), 0);
}

#[gpui_kit::test]
fn loading_keeps_every_app(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeInventory::new(apps())));
    state.update(cx, |s, cx| s.load_apps(cx));
    assert!(state.read_with(cx, |s, _| s.apps.loading.is_some()));
    wait_loaded(cx, &state);
    let count = state.read_with(cx, |s, _| s.apps.apps.as_ref().map(|a| a.len()));
    assert_eq!(count, Some(apps().len()));
}

/// Cancela su propia lectura, como si el usuario pulsara Esc mientras lee.
struct Cancelling;

impl Inventory for Cancelling {
    fn load(&self, cancel: &CancelToken) -> Vec<App> {
        cancel.cancel();
        apps()
    }

    fn open_uninstaller(&self, _: &App) -> Result<(), String> {
        Ok(())
    }
}

#[gpui_kit::test]
fn a_cancelled_load_keeps_what_there_was(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(Cancelling));
    state.update(cx, |s, cx| s.load_apps(cx));
    wait_loaded(cx, &state);
    assert!(state.read_with(cx, |s, _| s.apps.apps.is_none()));
}

#[gpui_kit::test]
fn reloading_replaces_the_list(cx: &mut TestAppContext) {
    let inventory = Arc::new(FakeInventory::new(apps()));
    let state = new_state(cx, inventory.clone());
    state.update(cx, |s, cx| s.load_apps(cx));
    wait_loaded(cx, &state);
    *inventory.apps.lock().unwrap() = vec![app("Only", Some(1), Source::Snap)];
    // Dos lecturas seguidas: la primera queda sustituida y no cuenta.
    state.update(cx, |s, cx| {
        s.load_apps(cx);
        s.load_apps(cx);
    });
    wait_loaded(cx, &state);
    let names: Vec<String> = state.read_with(cx, |s, _| {
        s.apps
            .apps
            .as_ref()
            .unwrap()
            .iter()
            .map(|a| a.name.clone())
            .collect()
    });
    assert_eq!(names, ["Only"]);
}

#[gpui_kit::test]
fn uninstallers_open_only_when_there_is_one(cx: &mut TestAppContext) {
    let inventory = Arc::new(FakeInventory::new(Vec::new()));
    let state = new_state(cx, inventory.clone());
    let failed = Rc::new(RefCell::new(Vec::new()));
    let sink = failed.clone();
    cx.update(|cx| {
        cx.subscribe(&state, move |_, event: &StateEvent, _| {
            if let StateEvent::UninstallerFailed(name, _) = event {
                sink.borrow_mut().push(name.clone());
            }
        })
        .detach();
    });
    let windows = app("Paint", Some(1), Source::Windows);
    let apt = app("LibreOffice", Some(1), Source::Apt);
    state.update(cx, |s, cx| {
        s.open_uninstaller(&windows, cx);
        s.open_uninstaller(&apt, cx);
    });
    cx.run_until_parked();
    assert_eq!(*inventory.opened.lock().unwrap(), ["Paint"]);
    assert_eq!(*failed.borrow(), ["LibreOffice"]);
}

#[gpui_kit::test]
fn cancel_task_stops_the_load(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeInventory::new(apps())));
    state.update(cx, |s, cx| {
        s.load_apps(cx);
        s.cancel_task();
    });
    wait_loaded(cx, &state);
    assert!(state.read_with(cx, |s, _| s.apps.apps.is_none()));
}
