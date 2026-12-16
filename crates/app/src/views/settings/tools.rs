//! Ajustes de las herramientas externas (DISENO.md §4.7, MEJORAS C10): la dirección de Docker
//! y las rutas de npm y pnpm. Al cambiarlas se vuelve a comprobar cada herramienta.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    div, px, AppContext as _, Context, Div, Entity, ParentElement, SharedString, Styled,
    Subscription, Window,
};
use midiskscope_node::ToolKind;

use super::{row, SettingsView};
use crate::i18n::{localized_placeholder, t, tr};
use crate::settings::Settings;
use crate::views::scan_controls::pick_file;

const DOCKER_PLACEHOLDER: &str = "settings-docker-host-placeholder";

/// El campo de la dirección de Docker, con el valor guardado. Se guarda al pulsar Intro o al
/// salir del campo.
pub(super) fn docker_host_input(
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> (Entity<InputState>, [Subscription; 2]) {
    let saved = Settings::get(cx).docker_host.unwrap_or_default();
    let placeholder = t(DOCKER_PLACEHOLDER, cx);
    let input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(saved)
    });
    let subscriptions = [
        localized_placeholder(&input, DOCKER_PLACEHOLDER, window, cx),
        cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.save_docker_host(cx);
            }
        }),
    ];
    (input, subscriptions)
}

impl SettingsView {
    /// Guarda lo escrito en el campo de Docker (vacío: la dirección de la CLI).
    pub(crate) fn save_docker_host(&mut self, cx: &mut Context<Self>) {
        let host = self.docker_host.read(cx).value().to_string();
        self.state
            .update(cx, |state, cx| state.set_docker_host(Some(host), cx));
        cx.notify();
    }

    /// `None` vuelve a buscarlo en el `PATH`.
    pub(crate) fn set_tool_path(
        &mut self,
        kind: ToolKind,
        path: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.state
            .update(cx, |state, cx| state.set_tool_path(kind, path, cx));
        cx.notify();
    }

    /// Filas de Docker, npm y pnpm para la sección Avanzado.
    pub(super) fn render_tools(&self, settings: &Settings, cx: &mut Context<Self>) -> Vec<Div> {
        let docker = row(
            t("settings-docker-host", cx),
            Some(t("settings-docker-host-desc", cx)),
            div()
                .flex_none()
                .w(px(260.))
                .child(Input::new(&self.docker_host).small().cleanable(true)),
            cx,
        );
        let mut rows = vec![docker];
        for kind in [ToolKind::Npm, ToolKind::Pnpm] {
            rows.push(self.render_tool(kind, settings.tool_path(kind).cloned(), cx));
        }
        rows
    }

    fn render_tool(&self, kind: ToolKind, path: Option<PathBuf>, cx: &mut Context<Self>) -> Div {
        let (title, id) = match kind {
            ToolKind::Npm => ("settings-npm-path", "npm-path"),
            ToolKind::Pnpm => ("settings-pnpm-path", "pnpm-path"),
        };
        let theme = cx.theme();
        let (muted, warning) = (theme.muted_foreground, theme.warning);
        let description: SharedString = match &path {
            None => t("settings-tool-from-path", cx),
            Some(path) if path.is_file() => path.display().to_string().into(),
            Some(path) => tr(
                "settings-tool-missing",
                [("path", path.display().to_string().into())],
                cx,
            ),
        };
        let color = match &path {
            Some(path) if !path.is_file() => warning,
            _ => muted,
        };
        let reset = path.is_some().then(|| {
            let label = t("settings-tool-reset", cx);
            Button::new(SharedString::from(format!("{id}-reset")))
                .ghost()
                .small()
                .icon(IconName::Close)
                .tooltip(label.clone())
                .accessibility_label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.set_tool_path(kind, None, cx)))
        });
        let choose = Button::new(id)
            .small()
            .icon(IconName::FolderOpen)
            .label(t("settings-tool-choose", cx))
            .on_click(cx.listener(move |_, _, window, cx| {
                let view = cx.entity();
                pick_file(window, cx, move |path, cx| {
                    view.update(cx, |view, cx| view.set_tool_path(kind, Some(path), cx));
                });
            }));
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(56.))
            .px(px(16.))
            .py(px(8.))
            .child(
                div().flex_1().min_w_0().child(t(title, cx)).child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(color)
                        .child(description),
                ),
            )
            .child(div().flex().gap(px(4.)).children(reset).child(choose))
    }
}
