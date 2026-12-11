//! Acciones y atajos globales (DISENO.md §7).

use gpui_kit::{actions, App, KeyBinding};

actions!(
    midiskscope,
    [
        GoToSummary,
        GoToExplore,
        GoToClean,
        GoToApps,
        GoToDocker,
        GoToNode,
        GoToSettings,
        ToggleSidebar,
    ]
);

pub const CONTEXT: &str = "MiDiskScope";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("ctrl-1", GoToSummary, context),
        KeyBinding::new("ctrl-2", GoToExplore, context),
        KeyBinding::new("ctrl-3", GoToClean, context),
        KeyBinding::new("ctrl-4", GoToApps, context),
        KeyBinding::new("ctrl-5", GoToDocker, context),
        KeyBinding::new("ctrl-6", GoToNode, context),
        KeyBinding::new("ctrl-,", GoToSettings, context),
        KeyBinding::new("ctrl-b", ToggleSidebar, context),
    ]);
}
