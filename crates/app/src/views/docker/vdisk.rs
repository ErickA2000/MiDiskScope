//! «Disco virtual» (MEJORAS E6): lo que ocupan los discos de Docker Desktop y WSL en Windows,
//! que no se reducen solos, y cómo compactarlos. Solo se muestra; nunca se ejecuta nada.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{div, px, Anchor, App, FontWeight, IntoElement, ParentElement, Styled};
use midiskscope_docker::{VirtualDisk, VirtualDiskKind};

use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::command_box;

/// Botón con los discos y cómo compactarlos. `None` si no hay ninguno.
pub(super) fn vdisk_button(disks: &[VirtualDisk], cx: &App) -> Option<impl IntoElement> {
    if disks.is_empty() {
        return None;
    }
    let total: u64 = disks.iter().map(|disk| disk.size).sum();
    let label = tr(
        "docker-vdisk",
        [("size", format::size(total, cx).into())],
        cx,
    );
    let disks = disks.to_vec();
    let popover = Popover::new("docker-vdisk")
        .anchor(Anchor::TopRight)
        .trigger(
            Button::new("docker-vdisk-button")
                .small()
                .icon(IconName::HardDrive)
                .label(label),
        )
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let (muted, secondary) = (theme.muted_foreground, theme.text_secondary());
            let mono = theme.mono_font_family.clone();
            let rows = disks.iter().enumerate().map(|(index, disk)| {
                let kind = match disk.kind {
                    VirtualDiskKind::DockerDesktop => "docker-vdisk-docker",
                    VirtualDiskKind::Wsl => "docker-vdisk-wsl",
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(t(kind, cx)))
                            .child(div().text_color(muted).child(format::size(disk.size, cx))),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_family(mono.clone())
                            .text_color(secondary)
                            .child(disk.path.display().to_string()),
                    )
                    .child(command_box(
                        format!("docker-vdisk-copy-{index}").into(),
                        disk.compact_command().into(),
                        cx,
                    ))
            });
            div()
                .w(px(520.))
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
                                .child(t("docker-vdisk-title", cx)),
                        )
                        .child(
                            Button::new("docker-vdisk-close")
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
                        .child(t("docker-vdisk-note", cx)),
                )
                .children(rows.collect::<Vec<_>>())
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .line_height(px(17.))
                        .child(t("docker-vdisk-home", cx)),
                )
        });
    Some(popover)
}

#[cfg(test)]
mod tests;
