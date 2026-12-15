//! Menú «Limpieza rápida»: una entrada por tipo, con su descripción y lo que libera.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use midiskscope_docker::{DockerPlan, QuickClean};

use super::DockerView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::views::confirm_docker::confirm_docker;

pub fn quick_clean_key(clean: QuickClean) -> &'static str {
    match clean {
        QuickClean::DanglingImages => "docker-quick-dangling",
        QuickClean::UnusedImages => "docker-quick-unused-images",
        QuickClean::StoppedContainers => "docker-quick-stopped",
        QuickClean::BuildCache => "docker-quick-build-cache",
        QuickClean::UnusedVolumes => "docker-quick-volumes",
    }
}

/// Línea bajo el nombre de cada limpieza.
pub fn quick_clean_description(clean: QuickClean, plan: &DockerPlan, cx: &App) -> SharedString {
    let key = format!("{}-desc", quick_clean_key(clean));
    match clean {
        QuickClean::StoppedContainers => tr(&key, [("n", plan.removals.len().into())], cx),
        _ => t(&key, cx),
    }
}

impl DockerView {
    pub(super) fn render_quick_clean(
        &self,
        is_disabled: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let state = self.state.clone();
        Button::new("quick-clean")
            .small()
            .primary()
            .icon(IconName::Sparkles)
            .label(t("docker-quick-clean", cx))
            .dropdown_caret(true)
            .disabled(is_disabled)
            .dropdown_menu(move |mut menu, _, cx| {
                let Some(snapshot) = state.read(cx).docker.snapshot.clone() else {
                    return menu;
                };
                menu = menu.min_w(px(340.));
                for clean in QuickClean::ALL {
                    let plan = DockerPlan::quick(&snapshot, clean);
                    if clean == QuickClean::UnusedVolumes {
                        menu = menu.separator();
                    }
                    let entry = Entry {
                        title: t(quick_clean_key(clean), cx),
                        description: quick_clean_description(clean, &plan, cx),
                        size: format::size(plan.total_size(), cx).into(),
                        is_risky: clean == QuickClean::UnusedVolumes,
                    };
                    let state = state.clone();
                    let item = PopupMenuItem::element(move |_, cx| entry.render(cx))
                        .accessibility_label(t(quick_clean_key(clean), cx))
                        .disabled(plan.is_empty())
                        .on_click(move |_, window, cx| {
                            confirm_docker(state.clone(), plan.clone(), window, cx);
                        });
                    menu = menu.item(item);
                }
                menu
            })
    }
}

/// Contenido de una entrada: nombre y descripción a la izquierda, tamaño a la derecha.
struct Entry {
    title: SharedString,
    description: SharedString,
    size: SharedString,
    is_risky: bool,
}

impl Entry {
    fn render(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let danger = theme.error_text();
        let description = if self.is_risky {
            danger
        } else {
            theme.muted_foreground
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .py(px(4.))
            .when(self.is_risky, |this| {
                this.child(
                    Icon::new(IconName::TriangleAlert)
                        .size(px(16.))
                        .text_color(danger),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(self.title.clone())
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(description)
                            .child(self.description.clone()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(self.size.clone()),
            )
    }
}
