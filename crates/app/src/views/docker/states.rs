//! Pantallas de Docker sin datos: comprobando, no disponible y error (DISENO.md §4.5).

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::{
    div, px, AnyElement, App, ClipboardItem, Context, FontWeight, IntoElement, ParentElement,
    SharedString, Styled,
};
use midiskscope_docker::Availability;

use super::DockerView;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::EmptyState;
use crate::views::scan_controls::centered;
use crate::views::View;

pub const INSTALL_URL: &str = "https://docs.docker.com/get-started/get-docker/";

/// Comando que añade al usuario al grupo con acceso al daemon.
pub fn group_command() -> &'static str {
    if cfg!(windows) {
        r#"net localgroup docker-users "%USERNAME%" /add"#
    } else {
        "sudo usermod -aG docker $USER"
    }
}

impl DockerView {
    pub(super) fn render_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let docker = &self.state.read(cx).docker;
        let is_loading = docker.loading.is_some();
        let availability = docker.availability;
        let error = docker.error.clone();
        let retry = Button::new("retry-docker")
            .small()
            .icon(IconName::RefreshCw)
            .label(t("action-retry", cx))
            .disabled(is_loading)
            .on_click(cx.listener(|this, _, _, cx| this.reload(cx)));

        let state = match availability {
            None => return loading(t("docker-checking", cx)),
            Some(_) if is_loading => return loading(t("docker-loading", cx)),
            Some(Availability::NotInstalled) => EmptyState::new(
                View::Docker.icon(),
                t("docker-not-installed-title", cx),
                t("docker-not-installed", cx),
            )
            .action(
                Button::new("install-docker")
                    .small()
                    .primary()
                    .icon(IconName::ExternalLink)
                    .label(t("docker-install", cx))
                    .on_click(|_, _, cx| cx.open_url(INSTALL_URL)),
            )
            .action(retry),
            Some(Availability::DaemonStopped) => EmptyState::new(
                View::Docker.icon(),
                t("docker-stopped-title", cx),
                t("docker-stopped", cx),
            )
            .action(retry.primary()),
            Some(Availability::PermissionDenied) => EmptyState::new(
                IconName::Lock,
                t("docker-denied-title", cx),
                t("docker-denied", cx),
            )
            .action(command_box(group_command().into(), cx))
            .action(retry),
            Some(Availability::Available) => match error {
                Some(error) => {
                    EmptyState::new(IconName::CircleX, t("docker-error-title", cx), error.into())
                        .error()
                        .action(retry)
                }
                // Disponible, pero aún sin leer.
                None => {
                    return centered(
                        EmptyState::new(
                            View::Docker.icon(),
                            t("docker-empty-title", cx),
                            t("view-docker-empty", cx),
                        )
                        .action(retry.primary().label(t("action-load", cx))),
                    )
                    .into_any_element()
                }
            },
        };
        centered(state).into_any_element()
    }
}

fn loading(label: SharedString) -> AnyElement {
    let loading = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(Spinner::new().small())
        .child(label);
    centered(loading).into_any_element()
}

/// Comando para copiar, con su botón.
fn command_box(command: SharedString, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(12.))
                .pr(px(4.))
                .py(px(4.))
                .border_1()
                .border_color(theme.border)
                .rounded(px(4.))
                .bg(theme.background)
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(12.))
                        .child(command.clone()),
                )
                .child(
                    Button::new("copy-command")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Copy)
                        .tooltip(t("action-copy", cx))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(command.to_string()));
                        }),
                ),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(t("docker-denied-hint", cx)),
        )
}

/// Aviso de que la última lectura falló; los datos son los anteriores.
pub fn error_banner(error: String, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let color = theme.error_text();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(6.))
        .bg(color.opacity(0.1))
        .text_size(px(12.))
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(px(14.))
                .text_color(color),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("docker-error-title", cx)),
        )
        .child(div().flex_1().min_w_0().truncate().child(error))
}
