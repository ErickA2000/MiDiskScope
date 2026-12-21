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
        GoToDuplicates,
        GoToSettings,
        ToggleSidebar,
        Rescan,
        CancelTask,
        Find,
        SelectPrevious,
        SelectNext,
        Collapse,
        Expand,
        Enter,
        GoUp,
        CopyPath,
        MoveToTrash,
        DeleteSelected,
        SelectAll,
        ToggleRow,
    ]
);

pub const CONTEXT: &str = "MiDiskScope";
/// Vista Explorar, dentro de [`CONTEXT`].
pub const EXPLORE_CONTEXT: &str = "Explore";
/// Vista Docker, dentro de [`CONTEXT`].
pub const DOCKER_CONTEXT: &str = "Docker";
/// Vista Node, dentro de [`CONTEXT`].
pub const NODE_CONTEXT: &str = "Node";
/// Vista Duplicados, dentro de [`CONTEXT`].
pub const DUPLICATES_CONTEXT: &str = "Duplicates";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("ctrl-1", GoToSummary, context),
        KeyBinding::new("ctrl-2", GoToExplore, context),
        KeyBinding::new("ctrl-3", GoToClean, context),
        KeyBinding::new("ctrl-4", GoToApps, context),
        KeyBinding::new("ctrl-5", GoToDocker, context),
        KeyBinding::new("ctrl-6", GoToNode, context),
        KeyBinding::new("ctrl-7", GoToDuplicates, context),
        KeyBinding::new("ctrl-,", GoToSettings, context),
        KeyBinding::new("ctrl-b", ToggleSidebar, context),
        KeyBinding::new("ctrl-r", Rescan, context),
        KeyBinding::new("f5", Rescan, context),
        KeyBinding::new("escape", CancelTask, context),
        KeyBinding::new("ctrl-f", Find, context),
    ]);

    let explore = Some(EXPLORE_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, explore),
        KeyBinding::new("down", SelectNext, explore),
        KeyBinding::new("left", Collapse, explore),
        KeyBinding::new("right", Expand, explore),
        KeyBinding::new("enter", Enter, explore),
        KeyBinding::new("backspace", GoUp, explore),
        KeyBinding::new("ctrl-c", CopyPath, explore),
        KeyBinding::new("delete", MoveToTrash, explore),
    ]);

    let docker = Some(DOCKER_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("delete", DeleteSelected, docker),
        KeyBinding::new("ctrl-a", SelectAll, docker),
        KeyBinding::new("up", SelectPrevious, docker),
        KeyBinding::new("down", SelectNext, docker),
        KeyBinding::new("space", ToggleRow, docker),
    ]);

    let node = Some(NODE_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("delete", DeleteSelected, node),
        KeyBinding::new("ctrl-a", SelectAll, node),
        KeyBinding::new("up", SelectPrevious, node),
        KeyBinding::new("down", SelectNext, node),
        KeyBinding::new("space", ToggleRow, node),
        KeyBinding::new("ctrl-c", CopyPath, node),
    ]);

    let duplicates = Some(DUPLICATES_CONTEXT);
    cx.bind_keys([KeyBinding::new("delete", DeleteSelected, duplicates)]);
}
