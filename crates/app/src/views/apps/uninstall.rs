//! «Ver comando»: el comando para desinstalar, listo para copiar. La aplicación no lo ejecuta.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    div, px, Anchor, App, ClipboardItem, Context, FontWeight, IntoElement, ParentElement,
    SharedString, Styled,
};
use midiskscope_apps::App as InstalledApp;

use super::AppsView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;

/// «Origen: apt · paquete libreoffice-core · liberaría ≈ 1,1 GiB».
pub fn details(app: &InstalledApp, cx: &App) -> SharedString {
    let mut parts = vec![
        tr("apps-origin", [("source", app.source.name().into())], cx).to_string(),
        tr(
            "apps-package",
            [("package", app.package.clone().into())],
            cx,
        )
        .to_string(),
    ];
    if let Some(size) = app.size {
        let size = format::size(size, cx);
        parts.push(tr("apps-would-free", [("size", size.into())], cx).to_string());
    }
    parts.join(" · ").into()
}

pub(super) fn command_popover(
    app: &InstalledApp,
    command: &str,
    position: usize,
    cx: &mut Context<AppsView>,
) -> impl IntoElement {
    let title = tr(
        "apps-uninstall-title",
        [("name", app.name.clone().into())],
        cx,
    );
    let details = details(app, cx);
    let command: SharedString = command.to_owned().into();
    Popover::new(("apps-command", position))
        .anchor(Anchor::TopRight)
        .trigger(
            Button::new(("apps-see-command", position))
                .xsmall()
                .label(t("apps-see-command", cx)),
        )
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let (muted, secondary, border, background) = (
                theme.muted_foreground,
                theme.text_secondary(),
                theme.border,
                theme.background,
            );
            let mono = theme.mono_font_family.clone();
            let command = command.clone();
            div()
                .w(px(400.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title.clone()),
                        )
                        .child(
                            Button::new("apps-command-close")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip(t("action-close", cx))
                                .on_click(
                                    cx.listener(|state, _, window, cx| state.dismiss(window, cx)),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_color(secondary)
                        .line_height(px(18.))
                        .child(t("apps-no-uninstall", cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(36.))
                        .pl(px(12.))
                        .pr(px(6.))
                        .border_1()
                        .border_color(border)
                        .rounded(px(4.))
                        .bg(background)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(mono)
                                .text_size(px(12.))
                                .child(command.clone()),
                        )
                        .child(
                            Button::new("apps-copy-command")
                                .small()
                                .icon(IconName::Copy)
                                .label(t("action-copy", cx))
                                .on_click(move |_, _, cx| {
                                    let text = command.to_string();
                                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(details.clone()),
                )
        })
}
