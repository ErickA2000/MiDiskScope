//! Shell con Aplicaciones: carga al entrar con Ctrl+4, Ctrl+F a la búsqueda, Ctrl+R recarga y
//! aviso si no se abre un desinstalador. El inventario es siempre el falso.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_apps::Source;

use super::*;
use crate::state::{fake_app, fake_apps, AppsState, FakeInventory};

fn open(cx: &mut TestAppContext) -> (Entity<Shell>, Arc<FakeInventory>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let inventory = Arc::new(FakeInventory::new(fake_apps()));
    let slot = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    let fake = inventory.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        shell.read(cx).state.clone().update(cx, |state, _| {
            state.apps = AppsState::with_inventory(fake);
        });
        *sink.borrow_mut() = Some(shell.clone());
        Root::new(shell, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    let shell = slot.borrow_mut().take().unwrap();
    (shell, inventory, vcx)
}

fn state_of(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<AppState> {
    shell.read_with(cx, |s, _| s.state.clone())
}

fn wait_loaded(cx: &mut VisualTestContext, state: &Entity<AppState>) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| s.apps.loading.is_none() && s.apps.apps.is_some()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la lectura no terminó");
}

#[gpui_kit::test]
fn entering_apps_loads_them_once(cx: &mut TestAppContext) {
    let (shell, inventory, cx) = open(cx);
    let state = state_of(&shell, cx);
    cx.run_until_parked();
    assert_eq!(
        *inventory.loads.lock().unwrap(),
        0,
        "no se lee hasta entrar"
    );
    cx.simulate_keystrokes("ctrl-4");
    wait_loaded(cx, &state);
    cx.simulate_keystrokes("ctrl-1 ctrl-4");
    cx.run_until_parked();
    assert_eq!(*inventory.loads.lock().unwrap(), 1);
    cx.simulate_keystrokes("ctrl-r");
    wait_loaded(cx, &state);
    assert_eq!(*inventory.loads.lock().unwrap(), 2, "Ctrl+R vuelve a leer");
}

#[gpui_kit::test]
fn ctrl_f_types_into_the_search(cx: &mut TestAppContext) {
    let (shell, _, cx) = open(cx);
    let state = state_of(&shell, cx);
    cx.simulate_keystrokes("ctrl-4");
    wait_loaded(cx, &state);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("office");
    cx.run_until_parked();
    let apps = shell.read_with(cx, |s, _| s.apps.clone());
    let query = apps.read_with(cx, |apps, cx| apps.query(cx).to_string());
    assert_eq!(query, "office");
    let names: Vec<String> = apps.update(cx, |apps, cx| {
        let all = state.read(cx).apps.apps.clone().unwrap();
        apps.visible(cx)
            .into_iter()
            .map(|i| all[i].name.clone())
            .collect()
    });
    assert_eq!(names, ["LibreOffice"]);
}

#[gpui_kit::test]
fn a_failed_uninstaller_is_reported(cx: &mut TestAppContext) {
    let (shell, inventory, cx) = open(cx);
    let state = state_of(&shell, cx);
    let before = cx.update(|window, cx| window.notifications(cx).len());
    let apt = fake_app("LibreOffice", Some(1), Source::Apt);
    let windows = fake_app("Paint", Some(1), Source::Windows);
    state.update(cx, |state, cx| {
        state.open_uninstaller(&windows, cx);
        state.open_uninstaller(&apt, cx);
    });
    cx.run_until_parked();
    let after = cx.update(|window, cx| window.notifications(cx).len());
    assert_eq!(
        after,
        before + 1,
        "solo falla la que no tiene desinstalador"
    );
    assert_eq!(*inventory.opened.lock().unwrap(), ["Paint"]);
}
