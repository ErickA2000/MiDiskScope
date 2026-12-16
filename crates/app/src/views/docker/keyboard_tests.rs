//! Atajos de las tablas de Docker: ↑ ↓ y `Espacio` (DISENO.md §7).

use gpui_kit::{TestAppContext, VisualTestContext};
use midiskscope_docker::Target;

use super::table::target;
use super::tests::{open_loaded, Env};

fn focus(env: &Env, cx: &mut VisualTestContext) {
    cx.update(|window, cx| env.view.update(cx, |v, cx| v.focus(window, cx)));
}

fn selected(env: &Env, cx: &mut VisualTestContext) -> Vec<Target> {
    env.state.read_with(cx, |s, _| {
        s.docker
            .selected()
            .removals
            .into_iter()
            .map(|r| r.target)
            .collect()
    })
}

/// Posición en la tabla de la primera fila que se puede marcar, y de la primera que no.
fn positions(env: &Env, cx: &mut VisualTestContext) -> (usize, usize) {
    cx.update(|_, cx| {
        let view = env.view.read(cx);
        let snapshot = env.state.read(cx).docker.snapshot.clone().unwrap();
        let can = |position: usize| {
            matches!(
                target(&snapshot, view.tab, view.rows[position], cx),
                Some((_, None))
            )
        };
        let all: Vec<usize> = (0..view.rows.len()).collect();
        (
            *all.iter().find(|&&p| can(p)).unwrap(),
            *all.iter().find(|&&p| !can(p)).unwrap(),
        )
    })
}

fn press_down(times: usize, cx: &mut VisualTestContext) {
    for _ in 0..times {
        cx.simulate_keystrokes("down");
    }
}

#[gpui_kit::test]
fn space_marks_and_unmarks_the_active_image(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    cx.run_until_parked();
    focus(&env, cx);
    let (free, _) = positions(&env, cx);
    press_down(free + 1, cx);
    cx.simulate_keystrokes("space");
    assert_eq!(selected(&env, cx).len(), 1);
    cx.simulate_keystrokes("space");
    assert!(selected(&env, cx).is_empty());
}

#[gpui_kit::test]
fn space_does_not_mark_an_image_in_use(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    cx.run_until_parked();
    focus(&env, cx);
    let (_, in_use) = positions(&env, cx);
    press_down(in_use + 1, cx);
    cx.simulate_keystrokes("space");
    assert!(selected(&env, cx).is_empty());
}

#[gpui_kit::test]
fn arrows_start_at_either_end_and_stop_there(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    cx.run_until_parked();
    focus(&env, cx);
    cx.simulate_keystrokes("up");
    let last = env.view.read_with(cx, |v, _| v.rows.len() - 1);
    assert_eq!(env.view.read_with(cx, |v, _| v.cursor), Some(last));
    press_down(3, cx);
    assert_eq!(env.view.read_with(cx, |v, _| v.cursor), Some(last));
    env.view.update(cx, |v, _| v.cursor = None);
    cx.simulate_keystrokes("down");
    assert_eq!(env.view.read_with(cx, |v, _| v.cursor), Some(0));
}
