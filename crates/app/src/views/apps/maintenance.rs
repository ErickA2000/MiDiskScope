//! «Mantenimiento» (MEJORAS E4): comandos para quitar runtimes de Flatpak sin usar,
//! revisiones viejas de Snap y kernels antiguos. Solo se muestran para copiar, como los de
//! desinstalar: la aplicación nunca los ejecuta.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    div, px, Anchor, App, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use midiskscope_apps::{App as InstalledApp, Maintenance};

use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::command_box;

/// «2 kernels · 612 MiB», o nada si no se sabe cuántos hay.
pub fn summary(task: &Maintenance, cx: &App) -> Option<SharedString> {
    let count = task.count?;
    let mut text = tr("maintenance-kernels", [("n", count.into())], cx).to_string();
    if let Some(size) = task.size {
        text = format!("{text} · {}", format::size(size, cx));
    }
    Some(text.into())
}

/// Botón con las tareas que tienen sentido en este equipo. `None` si no hay ninguna: no se
/// muestra un botón que no haría nada.
pub(super) fn maintenance_button(apps: &[InstalledApp], cx: &App) -> Option<impl IntoElement> {
    let tasks = midiskscope_apps::maintenance(apps);
    if tasks.is_empty() {
        return None;
    }
    let label = t("maintenance", cx);
    let popover = Popover::new("apps-maintenance")
        .anchor(Anchor::TopRight)
        .trigger(
            Button::new("apps-maintenance-button")
                .small()
                .icon(IconName::Wrench)
                .label(label),
        )
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let (muted, secondary) = (theme.muted_foreground, theme.text_secondary());
            let rows = tasks.iter().map(|task| {
                let id = task.kind.id();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(&format!("maintenance-{id}"), cx)),
                            )
                            .children(
                                summary(task, cx).map(|text| div().text_color(muted).child(text)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(secondary)
                            .line_height(px(17.))
                            .child(t(&format!("maintenance-{id}-desc"), cx)),
                    )
                    .child(command_box(
                        format!("maintenance-copy-{id}").into(),
                        task.kind.command().into(),
                        cx,
                    ))
            });
            div()
                .w(px(460.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t("maintenance-title", cx)),
                        )
                        .child(
                            Button::new("apps-maintenance-close")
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
                        .child(t("maintenance-note", cx)),
                )
                .children(rows.collect::<Vec<_>>())
        });
    Some(popover)
}

#[cfg(test)]
mod tests;
