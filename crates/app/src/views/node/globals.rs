//! Pestaña de paquetes globales de npm y pnpm. Solo se muestran: no se borran desde aquí.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement as _, Styled,
};
use midiskscope_node::{GlobalPackage, ToolKind};

use super::{row_layout, sized, NodeView};
use crate::format;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::badge;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalColumn {
    Name,
    Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobalSort {
    pub column: GlobalColumn,
    pub descending: bool,
}

impl Default for GlobalSort {
    fn default() -> Self {
        Self {
            column: GlobalColumn::Size,
            descending: true,
        }
    }
}

const COLUMNS: [(&str, Option<f32>, Option<GlobalColumn>); 4] = [
    ("node-col-name", None, Some(GlobalColumn::Name)),
    ("node-col-version", Some(120.), None),
    ("node-col-manager", Some(80.), None),
    ("node-col-size", Some(110.), Some(GlobalColumn::Size)),
];

/// Los paquetes en el orden pedido.
pub fn sorted_globals<'a>(
    packages: impl Iterator<Item = &'a GlobalPackage>,
    sort: GlobalSort,
) -> Vec<&'a GlobalPackage> {
    let mut packages: Vec<_> = packages.collect();
    packages.sort_by(|a, b| {
        let order = match sort.column {
            GlobalColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            GlobalColumn::Size => a.size.cmp(&b.size),
        };
        let order = if sort.descending {
            order.reverse()
        } else {
            order
        };
        order.then_with(|| a.name.cmp(&b.name))
    });
    packages
}

impl NodeView {
    fn sort_globals(&mut self, column: GlobalColumn, cx: &mut Context<Self>) {
        if self.global_sort.column == column {
            self.global_sort.descending = !self.global_sort.descending;
        } else {
            self.global_sort = GlobalSort {
                column,
                descending: column == GlobalColumn::Size,
            };
        }
        cx.notify();
    }

    pub(super) fn render_globals(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let node = &self.state.read(cx).node;
        let tools = node.tools.clone();
        let is_loading = tools.is_none();
        let theme = cx.theme();
        let (muted, secondary, foreground, hover, accent) = (
            theme.muted_foreground,
            theme.text_secondary(),
            theme.foreground,
            theme.surface_hover(),
            theme.accent_text(),
        );
        let sort = self.global_sort;
        let header_cells = COLUMNS.map(|(key, width, by)| {
            let label = t(key, cx);
            let is_active = by == Some(sort.column);
            let text: SharedString = match (is_active, sort.descending) {
                (true, true) => format!("{label} ↓").into(),
                (true, false) => format!("{label} ↑").into(),
                _ => label,
            };
            let cell = sized(div().id(key), width, key == "node-col-size")
                .whitespace_nowrap()
                .when(is_active, |this| this.text_color(secondary))
                .child(text);
            match by {
                Some(by) => cell
                    .cursor_pointer()
                    .hover(|style| style.text_color(foreground))
                    .on_click(cx.listener(move |this, _, _, cx| this.sort_globals(by, cx)))
                    .into_any_element(),
                None => cell.into_any_element(),
            }
        });
        let header = row_layout()
            .h(px(36.))
            .mx(px(4.))
            .border_b_1()
            .border_color(theme.border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(muted)
            .children(header_cells);
        let packages = tools
            .as_ref()
            .map(|tools| sorted_globals(tools.globals(), sort))
            .unwrap_or_default();
        let [name_w, version_w, manager_w, size_w] = COLUMNS.map(|(_, width, _)| width);
        let rows: Vec<_> = packages
            .iter()
            .enumerate()
            .map(|(i, package)| {
                let color = match package.manager {
                    ToolKind::Pnpm => accent,
                    ToolKind::Npm => secondary,
                };
                row_layout()
                    .id(("node-global", i))
                    .h(px(36.))
                    .rounded(px(4.))
                    .hover(move |style| style.bg(hover))
                    .child(
                        sized(div(), name_w, false)
                            .truncate()
                            .child(package.name.clone()),
                    )
                    .child(
                        sized(div(), version_w, false)
                            .truncate()
                            .text_color(secondary)
                            .child(package.version.clone()),
                    )
                    .child(
                        sized(div(), manager_w, false)
                            .child(badge(package.manager.name().into(), color)),
                    )
                    .child(
                        sized(div(), size_w, true)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format::size(package.size, cx)),
                    )
            })
            .collect();
        let body = if rows.is_empty() {
            let key = if is_loading {
                "node-inspecting"
            } else {
                "node-no-globals"
            };
            div()
                .p(px(16.))
                .text_color(muted)
                .child(t(key, cx))
                .into_any_element()
        } else {
            div()
                .id("node-globals")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(4.))
                .py(px(4.))
                .children(rows)
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .mt(px(6.))
            .child(header)
            .child(body)
    }
}
