//! Chips de filtro, notas informativas, el botón de borrar de los pies de tabla y la caja de un
//! comando para copiar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, ClipboardItem, Div, ElementId, InteractiveElement as _, IntoElement,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement as _, Styled,
};

use super::kbd;
use crate::i18n::t;
use crate::theme::DesignTokens as _;

/// Filtro que se activa y desactiva (`.chip` del diseño). Se anuncia como botón pulsado.
pub fn chip(id: impl Into<ElementId>, label: SharedString, on: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let (bg, fg, border) = if on {
        (
            theme.accent_subtle(),
            theme.accent_text(),
            theme.accent_text(),
        )
    } else {
        (theme.transparent, theme.text_secondary(), theme.border)
    };
    let hover = theme.surface_hover();
    let ring = theme.ring;
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .aria_toggled(on.into())
        .tab_index(0)
        .flex()
        .flex_none()
        .items_center()
        .h(px(26.))
        .px(px(10.))
        .rounded_full()
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .text_size(px(12.))
        .cursor_pointer()
        .when(!on, |this| this.hover(move |style| style.bg(hover)))
        .focus_visible(move |style| style.border_color(ring))
        .child(label)
}

/// Nota informativa con icono (`.note.info` del diseño).
pub fn info_note(text: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_start()
        .gap(px(8.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(6.))
        .bg(theme.accent_subtle())
        .text_size(px(12.))
        .line_height(px(18.))
        .child(
            div().flex_none().pt(px(2.)).child(
                Icon::new(IconName::Info)
                    .size(px(14.))
                    .text_color(theme.accent_text()),
            ),
        )
        .child(div().flex_1().min_w_0().child(text))
}

/// Botón normal con el texto en rojo y la tecla `Supr`, para borrar lo seleccionado.
pub fn delete_button(id: impl Into<ElementId>, label: SharedString, cx: &App) -> Button {
    let theme = cx.theme();
    let variant = ButtonCustomVariant::new(cx)
        .color(theme.secondary)
        .foreground(theme.error_text())
        .hover(theme.secondary_hover)
        .active(theme.secondary_active);
    Button::new(id)
        .small()
        .custom(variant)
        .icon(IconName::Trash)
        .label(label)
        .child(kbd(t("key-delete", cx), cx))
}

/// El comando en letra monoespaciada, con un botón para copiarlo.
pub fn command_box(id: SharedString, command: SharedString, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_h(px(36.))
        .py(px(4.))
        .pl(px(12.))
        .pr(px(6.))
        .border_1()
        .border_color(theme.border)
        .rounded(px(4.))
        .bg(theme.background)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme.mono_font_family.clone())
                .text_size(px(12.))
                .child(command.clone()),
        )
        .child(
            Button::new(id)
                .small()
                .icon(IconName::Copy)
                .label(t("action-copy", cx))
                .on_click(move |_, _, cx| {
                    let text = command.to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }),
        )
}
