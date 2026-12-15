//! Pie de la tabla: lo seleccionado, por qué hay filas sin casilla y el botón de eliminar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::{
    div, px, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use midiskscope_docker::DockerPlan;

use super::table::Tab;
use super::DockerView;
use crate::format;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::kbd;
use crate::views::confirm_docker::plan_kind;

/// Texto del botón: el tipo si todo lo seleccionado es de uno; si no, genérico. Sin selección,
/// el de la pestaña.
pub fn delete_label_key(plan: &DockerPlan, tab: Tab) -> String {
    let kind = if plan.is_empty() {
        match tab {
            Tab::Images => Some("images"),
            Tab::Containers => Some("containers"),
            Tab::Volumes => Some("volumes"),
            Tab::BuildCache => None,
        }
    } else {
        plan_kind(plan)
    };
    match kind {
        Some(kind) => format!("docker-delete-{kind}"),
        None => "docker-delete".to_owned(),
    }
}

fn hint_key(tab: Tab) -> &'static str {
    match tab {
        Tab::Images => "docker-hint-images",
        Tab::Containers => "docker-hint-containers",
        Tab::Volumes => "docker-hint-volumes",
        Tab::BuildCache => "docker-hint-build-cache",
    }
}

impl DockerView {
    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let selected = state.docker.selected();
        let can_delete = state.can_remove_docker() && !selected.is_empty();
        let label = t(&delete_label_key(&selected, self.tab), cx);
        let theme = cx.theme();
        let strong = |text: SharedString| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(text)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(48.))
            .px(px(16.))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .child(t("docker-selected", cx))
                    .child(strong(selected.removals.len().to_string().into()))
                    .child("·")
                    .child(strong(format::size(selected.total_size(), cx).into())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(t(hint_key(self.tab), cx)),
            )
            .child(
                delete_button(label, cx)
                    .disabled(!can_delete)
                    .on_click(cx.listener(|this, _, window, cx| this.delete_selected(window, cx))),
            )
    }
}

/// Botón normal con el texto en rojo y la tecla del atajo.
fn delete_button(label: SharedString, cx: &App) -> Button {
    let theme = cx.theme();
    let variant = ButtonCustomVariant::new(cx)
        .color(theme.secondary)
        .foreground(theme.error_text())
        .hover(theme.secondary_hover)
        .active(theme.secondary_active);
    Button::new("delete-docker")
        .small()
        .custom(variant)
        .icon(IconName::Trash)
        .label(label)
        .child(kbd(t("key-delete", cx), cx))
}
