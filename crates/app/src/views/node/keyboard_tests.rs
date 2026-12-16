//! Atajos de la tabla de proyectos: ↑ ↓, `Espacio` y `Ctrl+C` (DISENO.md §7).

use gpui_kit::{TestAppContext, VisualTestContext};

use super::tests::{open_loaded, Env};

fn focus(env: &Env, cx: &mut VisualTestContext) {
    cx.update(|window, cx| env.view.update(cx, |v, cx| v.focus(window, cx)));
}

fn selected_names(env: &Env, cx: &mut VisualTestContext) -> Vec<String> {
    env.state.read_with(cx, |s, _| {
        let mut names: Vec<_> = s.node.selected().iter().map(|p| p.name.clone()).collect();
        names.sort();
        names
    })
}

fn cursor_name(env: &Env, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| {
        env.view
            .update(cx, |v, cx| v.cursor_project(cx).map(|p| p.name))
    })
}

#[gpui_kit::test]
fn arrows_move_the_active_row_within_the_table(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    assert_eq!(cursor_name(&env, cx), None);
    cx.simulate_keystrokes("down");
    // Ordenados por tamaño: mi-api 620, landing 410, nuevo 50.
    assert_eq!(cursor_name(&env, cx).as_deref(), Some("mi-api"));
    cx.simulate_keystrokes("down down down");
    assert_eq!(
        cursor_name(&env, cx).as_deref(),
        Some("nuevo"),
        "se queda en la última"
    );
    cx.simulate_keystrokes("up");
    assert_eq!(cursor_name(&env, cx).as_deref(), Some("landing"));
}

#[gpui_kit::test]
fn space_marks_and_unmarks_the_active_row(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("space");
    assert!(
        selected_names(&env, cx).is_empty(),
        "sin fila activa no hace nada"
    );
    cx.simulate_keystrokes("down down space");
    assert_eq!(selected_names(&env, cx), ["landing"]);
    cx.simulate_keystrokes("space");
    assert!(selected_names(&env, cx).is_empty());
}

#[gpui_kit::test]
fn ctrl_c_copies_the_path_of_the_active_project(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(cx.read_from_clipboard(), None);
    cx.simulate_keystrokes("down ctrl-c");
    let expected = env.state.read_with(cx, |s, _| {
        let project = s.node.projects.iter().find(|p| p.name == "mi-api").unwrap();
        project.path.display().to_string()
    });
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied, Some(expected));
}
