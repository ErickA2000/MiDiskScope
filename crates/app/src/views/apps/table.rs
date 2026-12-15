//! Tabla de aplicaciones: virtualizada, ordenable por nombre, tamaño y fecha.

use std::ops::Range;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, AnyElement, Context, Div, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, Window,
};
use midiskscope_apps::{App as InstalledApp, Uninstall};

use super::{uninstall, AppColumn, AppsView};
use crate::format;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::badge;
use crate::views::tooltip;

/// Columnas: clave, ancho (`None` ocupa lo que sobre), por qué se ordena y si va a la derecha.
const COLUMNS: [(&str, Option<f32>, Option<AppColumn>, bool); 7] = [
    ("apps-col-name", None, Some(AppColumn::Name), false),
    ("apps-col-version", Some(110.), None, false),
    ("apps-col-publisher", Some(170.), None, false),
    ("apps-col-size", Some(90.), Some(AppColumn::Size), true),
    ("apps-col-source", Some(80.), None, false),
    (
        "apps-col-installed",
        Some(100.),
        Some(AppColumn::Installed),
        false,
    ),
    ("apps-col-action", Some(150.), None, false),
];

fn row_layout() -> Div {
    div()
        .w_full()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .text_size(px(12.))
}

fn sized<E: Styled>(element: E, width: Option<f32>, right: bool) -> E {
    let element = match width {
        Some(width) => element.flex_none().w(px(width)),
        None => element.flex_1().min_w_0(),
    };
    if right {
        element.flex().justify_end().text_right()
    } else {
        element
    }
}

impl AppsView {
    pub(super) fn render_table(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.rows = self.visible(cx);
        let body = if self.rows.is_empty() {
            div()
                .p(px(16.))
                .text_color(cx.theme().muted_foreground)
                .child(t("apps-none-filtered", cx))
                .into_any_element()
        } else {
            uniform_list(
                "apps-rows",
                self.rows.len(),
                cx.processor(Self::render_rows),
            )
            .flex_1()
            .px(px(4.))
            .py(px(4.))
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.render_header(cx))
            .child(body)
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (foreground, secondary) = (theme.foreground, theme.text_secondary());
        let cells = COLUMNS.map(|(key, width, by, right)| {
            let is_active = by == Some(self.sort.column);
            // La columna de la acción no tiene título.
            let label = if key == "apps-col-action" {
                SharedString::default()
            } else {
                t(key, cx)
            };
            let text: SharedString = match (is_active, self.sort.descending) {
                (true, true) => format!("{label} ↓").into(),
                (true, false) => format!("{label} ↑").into(),
                _ => label,
            };
            let cell = sized(div().id(key), width, right)
                .whitespace_nowrap()
                .when(is_active, |this| this.text_color(secondary))
                .child(text);
            match by {
                Some(by) => cell
                    .cursor_pointer()
                    .hover(|style| style.text_color(foreground))
                    .on_click(cx.listener(move |this, _, _, cx| this.sort_by(by, cx)))
                    .into_any_element(),
                None => cell.into_any_element(),
            }
        });
        row_layout()
            .h(px(36.))
            .mx(px(4.))
            .mt(px(2.))
            .border_b_1()
            .border_color(theme.border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .children(cells)
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(apps) = self.state.read(cx).apps.apps.clone() else {
            return Vec::new();
        };
        range
            .filter_map(|position| {
                let app = apps.get(*self.rows.get(position)?)?;
                Some(self.render_row(app, position, cx))
            })
            .collect()
    }

    fn render_row(
        &self,
        app: &InstalledApp,
        position: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, secondary, hover, border, surface) = (
            theme.muted_foreground,
            theme.text_secondary(),
            theme.surface_hover(),
            theme.border,
            theme.surface_hover(),
        );
        let widths = COLUMNS.map(|(_, width, _, _)| width);
        let cell = |i: usize, right| {
            sized(div().id(("apps-cell", position * 8 + i)), widths[i], right).truncate()
        };
        let initial: String = app.name.chars().take(1).collect();
        let name = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(22.))
                    .rounded(px(5.))
                    .bg(surface)
                    .border_1()
                    .border_color(border)
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(secondary)
                    .child(initial),
            )
            .child(div().min_w_0().truncate().child(app.name.clone()));
        let size = match app.size {
            Some(size) => cell(3, true)
                .font_weight(FontWeight::SEMIBOLD)
                .tooltip(tooltip(format::exact_size(size, cx)))
                .child(format::size(size, cx)),
            None => cell(3, true)
                .text_color(muted)
                .tooltip(tooltip(t("apps-size-unknown", cx)))
                .child("—"),
        };
        let installed = app.installed.unwrap_or(0);
        row_layout()
            .id(("apps-row", position))
            .h(px(40.))
            .rounded(px(4.))
            .hover(move |style| style.bg(hover))
            .child(cell(0, false).child(name))
            .child(
                cell(1, false)
                    .text_color(secondary)
                    .child(dash(&app.version)),
            )
            .child(
                cell(2, false)
                    .text_color(secondary)
                    .child(dash(app.publisher.as_deref().unwrap_or(""))),
            )
            .child(size)
            .child(cell(4, false).child(badge(app.source.name().into(), secondary)))
            .child(
                cell(5, false)
                    .text_color(secondary)
                    .tooltip(tooltip(format::exact_date(installed, cx)))
                    .child(format::date(installed, cx)),
            )
            .child(
                sized(div().flex(), widths[6], false).child(self.render_action(app, position, cx)),
            )
            .into_any_element()
    }

    /// «Ver comando» (Linux) o «Abrir desinstalador» (Windows). Nunca desinstala.
    fn render_action(
        &self,
        app: &InstalledApp,
        position: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &app.uninstall {
            Uninstall::Command(command) => {
                uninstall::command_popover(app, command, position, cx).into_any_element()
            }
            Uninstall::Program(_) => {
                let app = app.clone();
                Button::new(("apps-uninstall", position))
                    .xsmall()
                    .label(t("apps-open-uninstaller", cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let app = app.clone();
                        this.state
                            .update(cx, |state, cx| state.open_uninstaller(&app, cx));
                    }))
                    .into_any_element()
            }
            Uninstall::Unknown => div()
                .text_color(cx.theme().muted_foreground)
                .child("—")
                .into_any_element(),
        }
    }
}

fn dash(text: &str) -> SharedString {
    if text.is_empty() {
        "—".into()
    } else {
        text.to_owned().into()
    }
}
