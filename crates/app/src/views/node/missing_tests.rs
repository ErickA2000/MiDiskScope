//! La vista cuando npm y pnpm no están en el `PATH` o solo hay uno de ellos.

use gpui_kit::{TestAppContext, VisualTestContext};
use midiskscope_node::Tools;

use super::tests::{open_with, wait, Env};
use super::*;
use crate::state::fake_tools;

fn subtitle(env: &Env, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| env.view.read(cx).subtitle(cx).map(|s| s.to_string()))
}

fn load(env: &Env, cx: &mut VisualTestContext) {
    env.state.update(cx, |s, cx| s.load_node(cx));
    wait(cx, &env.state, |s| !s.node.is_busy());
}

#[gpui_kit::test]
fn before_reading_there_is_no_subtitle(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, fake_tools());
    assert_eq!(subtitle(&env, cx), None);
}

#[gpui_kit::test]
fn while_reading_the_subtitle_says_so(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, fake_tools());
    env.state.update(cx, |s, cx| s.inspect_node(cx));
    let expected = cx.update(|_, cx| t("node-inspecting", cx).to_string());
    assert_eq!(subtitle(&env, cx), Some(expected));
}

#[gpui_kit::test]
fn without_any_tool_the_subtitle_says_they_are_not_in_the_path(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, Tools::default());
    load(&env, cx);
    let expected = cx.update(|_, cx| t("node-no-tools", cx).to_string());
    assert_eq!(subtitle(&env, cx), Some(expected));
    env.state.read_with(cx, |s, _| {
        assert_eq!(s.node.installed, Some(false));
        assert!(s.node.tools.as_ref().unwrap().npm.is_none());
    });
}

#[gpui_kit::test]
fn searching_projects_still_works_without_tools(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, Tools::default());
    load(&env, cx);
    env.state
        .read_with(cx, |s, _| assert_eq!(s.node.projects.len(), 3));
    // Sin herramientas no hay tarjetas, y las dos pestañas se pintan sin fallar.
    let keys = cx.update(|_, cx| env.view.read(cx).card_keys(cx));
    assert!(keys.is_empty());
    for tab in NodeTab::ALL {
        env.view.update(cx, |v, cx| {
            v.tab = tab;
            cx.notify();
        });
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn with_only_npm_the_subtitle_lists_only_what_exists(cx: &mut TestAppContext) {
    let mut tools = fake_tools();
    tools.pnpm = None;
    tools.node = None;
    let (env, cx) = open_with(cx, tools);
    load(&env, cx);
    assert_eq!(subtitle(&env, cx).as_deref(), Some("npm 10.9.2"));
    let keys = cx.update(|_, cx| env.view.read(cx).card_keys(cx));
    assert_eq!(keys, ["node-npm-cache", "node-npm-globals"]);
}

#[gpui_kit::test]
fn before_reading_all_four_cards_are_loading(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, fake_tools());
    let keys = cx.update(|_, cx| env.view.read(cx).card_keys(cx));
    assert_eq!(keys.len(), 4);
}

#[gpui_kit::test]
fn a_tool_without_a_known_cache_still_renders(cx: &mut TestAppContext) {
    let mut tools = fake_tools();
    tools.npm.as_mut().unwrap().cache = None;
    let (env, cx) = open_with(cx, tools);
    load(&env, cx);
    cx.run_until_parked();
    env.state.read_with(cx, |s, _| {
        assert!(s
            .node
            .tools
            .as_ref()
            .unwrap()
            .npm
            .as_ref()
            .unwrap()
            .cache
            .is_none());
        // Sin caché conocida solo cuentan los proyectos.
        assert_eq!(s.node.reclaimable(), Some(708));
    });
}
