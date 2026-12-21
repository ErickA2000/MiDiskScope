//! Panel con el resultado de la última limpieza.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{
    div, px, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement as _, Styled,
};
use midiskscope_cleaner::{DeleteMode, Incident, Reason};

use super::rules::rule_name;
use super::CleanView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::{badge, card};

impl CleanView {
    pub(super) fn render_result(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let result = self.state.read(cx).clean.result.as_ref()?;
        let outcome = &result.outcome;
        let theme = cx.theme();
        let size_key = match result.mode {
            DeleteMode::ToTrash => "clean-trashed",
            DeleteMode::Permanent => "clean-freed",
        };
        let (skipped, errors) = (outcome.count(false), outcome.count(true));
        let stats = [
            (size_key, format::size(outcome.size, cx), theme.success),
            (
                "clean-skipped",
                format::number(skipped as u64, cx),
                theme.warning,
            ),
            (
                "clean-errors",
                format::number(errors as u64, cx),
                theme.error_text(),
            ),
        ]
        .map(|(key, value, color)| stat(t(key, cx), value, color, theme.muted_foreground));
        let incidents: Vec<_> = outcome
            .incidents
            .iter()
            .map(|incident| self.render_incident(incident, cx).into_any_element())
            .collect();
        let (success, border) = (theme.success, theme.border);

        let header = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(44.))
            .px(px(16.))
            .border_b_1()
            .border_color(border)
            .child(Icon::new(IconName::Check).size(px(16.)).text_color(success))
            .child(
                div()
                    .flex_1()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("clean-done", cx)),
            )
            .child(
                Button::new("close-result")
                    .small()
                    .label(t("action-close", cx))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state
                            .update(cx, |state, cx| state.dismiss_clean_result(cx));
                    })),
            );
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(16.))
            .child(div().grid().grid_cols(3).gap(px(16.)).children(stats));
        if !incidents.is_empty() {
            body = body.child(
                div()
                    .id("incidents")
                    .max_h(px(170.))
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(border)
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .children(incidents),
            );
        }
        Some(card(cx).flex_none().child(header).child(body))
    }

    fn render_incident(&self, incident: &Incident, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (key, color) = if incident.reason.is_error() {
            ("clean-badge-error", theme.error_text())
        } else {
            ("clean-badge-skipped", theme.warning)
        };
        let name = rule_name(&incident.rule, cx);
        let label: SharedString = match &incident.path {
            Some(path) => {
                let path = format::path(path, &self.state.read(cx).home);
                format!("{name} · {path}").into()
            }
            None => name,
        };
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(34.))
            .px(px(12.))
            .border_b_1()
            .border_color(theme.border)
            .child(badge(t(key, cx), color))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                div()
                    .flex_none()
                    .max_w(px(320.))
                    .truncate()
                    .text_color(theme.text_secondary())
                    .child(reason_text(incident, cx)),
            )
    }
}

fn reason_text(incident: &Incident, cx: &gpui_kit::App) -> SharedString {
    let n = [("n", incident.count.into())];
    match &incident.reason {
        Reason::InUse => tr("clean-reason-in-use", n, cx),
        Reason::PermissionDenied if incident.path.is_none() => t("clean-reason-denied", cx),
        Reason::PermissionDenied => tr("clean-reason-denied-files", n, cx),
        Reason::Cancelled => t("clean-reason-cancelled", cx),
        Reason::AppOpen(app) => tr("clean-close-app", [("app", app.clone().into())], cx),
        Reason::Protected => t("explore-protected", cx),
        Reason::NoHelper => t("clean-reason-no-helper", cx),
        Reason::Error(message) if message.is_empty() => t("clean-reason-failed", cx),
        Reason::Error(message) if incident.count > 1 => {
            format!("{} × {message}", incident.count).into()
        }
        Reason::Error(message) => message.clone().into(),
    }
}

fn stat(label: SharedString, value: String, color: Hsla, muted: Hsla) -> impl IntoElement {
    div()
        .child(div().text_size(px(12.)).text_color(muted).child(label))
        .child(
            div()
                .text_size(px(28.))
                .line_height(px(36.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(value),
        )
}

#[cfg(test)]
mod tests;
