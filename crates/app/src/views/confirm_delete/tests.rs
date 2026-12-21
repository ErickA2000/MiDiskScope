//! El diálogo de borrado empieza en el modo que indica el ajuste `delete_mode`.

use gpui_kit::TestAppContext;

use super::*;

fn opens_permanent(cx: &mut TestAppContext, mode: Option<DeletePreference>) -> bool {
    cx.update(crate::init);
    if let Some(mode) = mode {
        cx.update(|cx| Settings::update(cx, |s| s.delete_mode = mode));
    }
    let state = cx.new(AppState::new);
    let dialog = cx.update(|cx| {
        let focus = cx.focus_handle();
        cx.new(|cx| ConfirmDelete::new(state, CleanPlan::default(), focus, cx))
    });
    dialog.read_with(cx, |d, _| d.permanent)
}

#[gpui_kit::test]
fn the_delete_dialog_opens_in_trash_mode_by_default(cx: &mut TestAppContext) {
    assert!(!opens_permanent(cx, None));
}

#[gpui_kit::test]
fn the_delete_dialog_opens_in_trash_mode_when_the_setting_says_trash(cx: &mut TestAppContext) {
    assert!(!opens_permanent(cx, Some(DeletePreference::Trash)));
}

#[gpui_kit::test]
fn the_delete_dialog_opens_permanent_when_the_setting_says_permanent(cx: &mut TestAppContext) {
    assert!(opens_permanent(cx, Some(DeletePreference::Permanent)));
}
