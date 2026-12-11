//! Lista de lo que el escaneo no pudo leer.

use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, uniform_list, App, Entity, IntoElement, ParentElement, Styled, Window};

use crate::i18n::{t, tr};
use crate::state::AppState;

pub fn show_issues(state: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let Some(scan) = &state.read(cx).scan else {
        return;
    };
    let (issues, total) = {
        let tree = scan.tree.read();
        (std::rc::Rc::new(tree.issues().to_vec()), tree.issue_count())
    };
    let title = t("issues-title", cx);
    window.open_dialog(cx, move |dialog, _, cx| {
        let shown = issues.len();
        let issues = issues.clone();
        let theme = cx.theme();
        let (muted, mono) = (theme.muted_foreground, theme.mono_font_family.clone());
        dialog
            .w(px(680.))
            .title(title.clone())
            .child(
                uniform_list("issues", shown, move |range, _, _| {
                    range
                        .map(|index| {
                            let issue = &issues[index];
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .h(px(28.))
                                .w_full()
                                .text_size(px(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(mono.clone())
                                        .child(issue.path.display().to_string()),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .max_w(px(240.))
                                        .truncate()
                                        .text_color(muted)
                                        .child(issue.message.clone()),
                                )
                                .into_any_element()
                        })
                        .collect()
                })
                .h(px((shown as f32 * 28.).clamp(28., 320.))),
            )
            .when(total > shown as u64, |dialog| {
                dialog.child(div().text_size(px(12.)).text_color(muted).child(tr(
                    "issues-more",
                    [("n", shown.into())],
                    cx,
                )))
            })
    });
}
