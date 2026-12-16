//! Pestaña de proyectos con `node_modules`: tabla ordenable, selección y borrado.

use std::ops::Range;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, transparent_black, uniform_list, AnyElement, Context, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement as _, Styled, Window,
};
use midiskscope_node::{Manager, Project};

use super::{row_layout, sized, NodeView};
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::{badge, delete_button, info_note};
use crate::views::tooltip;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectColumn {
    Name,
    Size,
    Activity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectSort {
    pub column: ProjectColumn,
    pub descending: bool,
}

impl Default for ProjectSort {
    fn default() -> Self {
        Self {
            column: ProjectColumn::Size,
            descending: true,
        }
    }
}

/// Columnas: clave, ancho (`None` ocupa lo que sobre) y por qué se ordena.
const COLUMNS: [(&str, Option<f32>, Option<ProjectColumn>); 5] = [
    ("node-col-project", Some(160.), Some(ProjectColumn::Name)),
    ("node-col-path", None, None),
    ("node-col-size", Some(170.), Some(ProjectColumn::Size)),
    ("node-col-manager", Some(70.), None),
    (
        "node-col-activity",
        Some(130.),
        Some(ProjectColumn::Activity),
    ),
];

/// `indices` en el orden pedido. Con «actividad» descendente, primero lo más reciente.
pub fn sorted(projects: &[Project], mut indices: Vec<usize>, sort: ProjectSort) -> Vec<usize> {
    indices.sort_by(|&a, &b| {
        let (a, b) = (&projects[a], &projects[b]);
        let order = match sort.column {
            ProjectColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            ProjectColumn::Size => a.size.cmp(&b.size),
            ProjectColumn::Activity => a.last_activity.cmp(&b.last_activity),
        };
        let order = if sort.descending {
            order.reverse()
        } else {
            order
        };
        order.then_with(|| a.path.cmp(&b.path))
    });
    indices
}

impl NodeView {
    pub(super) fn sort_projects(&mut self, column: ProjectColumn, cx: &mut Context<Self>) {
        if self.sort.column == column {
            self.sort.descending = !self.sort.descending;
        } else {
            self.sort = ProjectSort {
                column,
                descending: column != ProjectColumn::Name,
            };
        }
        cx.notify();
    }

    pub(super) fn render_projects(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.rows = self.visible(cx);
        let node = &self.state.read(cx).node;
        let has_pnpm = node.projects.iter().any(|p| p.manager == Manager::Pnpm);
        let empty_key = if !node.projects.is_empty() {
            Some("node-none-filtered")
        } else if node.search.is_some() || !node.searched {
            Some("node-searching")
        } else {
            Some("node-none")
        };
        let muted = cx.theme().muted_foreground;
        let body = if self.rows.is_empty() {
            div()
                .p(px(16.))
                .text_color(muted)
                .when_some(empty_key, |this, key| this.child(t(key, cx)))
                .into_any_element()
        } else {
            uniform_list(
                "node-rows",
                self.rows.len(),
                cx.processor(Self::render_rows),
            )
            .flex_1()
            .px(px(4.))
            .py(px(4.))
            .into_any_element()
        };
        let note = has_pnpm.then(|| {
            info_note(t("node-pnpm-note", cx), cx)
                .mx(px(12.))
                .mt(px(10.))
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.render_toolbar(cx))
            .children(note)
            .child(self.render_header(cx))
            .child(body)
            .child(self.render_footer(cx))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let paths = self.visible_paths(cx);
        let node = &self.state.read(cx).node;
        let marked = paths.iter().filter(|p| node.is_selected(p)).count();
        let is_all = marked > 0 && marked == paths.len();
        let theme = cx.theme();
        let (foreground, secondary) = (theme.foreground, theme.text_secondary());
        let check = Checkbox::new("node-all")
            .accessibility_label(t("node-select-all", cx))
            .checked(is_all)
            .indeterminate(!is_all && marked > 0)
            .disabled(paths.is_empty())
            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                let (checked, paths) = (*checked, this.visible_paths(cx));
                this.state.update(cx, |state, cx| {
                    state.set_all_node_selected(paths, checked, cx)
                });
            }));
        let cells = COLUMNS.map(|(key, width, by)| {
            let label = t(key, cx);
            let is_active = by == Some(self.sort.column);
            let text: SharedString = match (is_active, self.sort.descending) {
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
                    .on_click(cx.listener(move |this, _, _, cx| this.sort_projects(by, cx)))
                    .into_any_element(),
                None => cell.into_any_element(),
            }
        });
        row_layout()
            .h(px(36.))
            .mx(px(4.))
            .mt(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .child(check)
            .children(cells)
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rows = self.rows.clone();
        range
            .filter_map(|position| {
                let index = *rows.get(position)?;
                let project = self.state.read(cx).node.projects.get(index)?.clone();
                Some(self.render_row(&project, position, cx))
            })
            .collect()
    }

    fn render_row(&self, project: &Project, position: usize, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let is_selected = state.node.is_selected(&project.build_dir());
        let home = state.home.clone();
        let is_cursor = self.cursor == Some(position);
        let theme = cx.theme();
        let ring = theme.ring;
        let (muted, secondary, hover, selected_bg, accent) = (
            theme.muted_foreground,
            theme.text_secondary(),
            theme.surface_hover(),
            theme.accent_subtle(),
            theme.accent_text(),
        );
        let mono = theme.mono_font_family.clone();
        let path = project.build_dir();
        let check = Checkbox::new(("node-check", position))
            .accessibility_label(tr(
                "node-select",
                [("name", project.name.clone().into())],
                cx,
            ))
            .checked(is_selected)
            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                let (checked, path) = (*checked, path.clone());
                this.state
                    .update(cx, |state, cx| state.set_node_selected(path, checked, cx));
            }));
        let [name_w, path_w, size_w, manager_w, activity_w] = COLUMNS.map(|(_, width, _)| width);
        let cell =
            |i: usize, width, right| sized(div().id(("node-cell", position * 8 + i)), width, right);
        let shares_store = project.freeable < project.size;
        let size = div()
            .flex()
            .gap(px(4.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format::size(project.size, cx)),
            )
            .when(shares_store, |this| {
                this.child(div().text_color(accent).child(tr(
                    "node-frees",
                    [("size", format::size(project.freeable, cx).into())],
                    cx,
                )))
            });
        let manager = match project.manager {
            Manager::Unknown => div().text_color(muted).child("—"),
            Manager::Pnpm => badge(project.manager.name().into(), accent),
            other => badge(other.name().into(), secondary),
        };
        row_layout()
            .id(("node-row", position))
            .h(px(36.))
            .rounded(px(4.))
            .when(is_selected, |this| this.bg(selected_bg))
            .border_1()
            .border_color(if is_cursor { ring } else { transparent_black() })
            .hover(move |style| style.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = Some(position);
                cx.notify();
            }))
            .child(check)
            .child(
                cell(0, name_w, false)
                    .truncate()
                    .child(project.name.clone()),
            )
            .child(
                cell(1, path_w, false)
                    .truncate()
                    .font_family(mono)
                    .text_color(muted)
                    .child(format::path(&project.build_dir(), &home)),
            )
            .child(cell(2, size_w, true).child(size))
            .child(cell(3, manager_w, false).child(manager))
            .child(
                cell(4, activity_w, false)
                    .text_color(secondary)
                    .tooltip(tooltip(format::exact_date(project.last_activity, cx)))
                    .child(format::relative_date(project.last_activity, cx)),
            )
            .into_any_element()
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let count = state.node.selected().len();
        let size = state.node.selected_size();
        let can_delete = state.can_delete() && count > 0;
        let theme = cx.theme();
        let strong = |text: String| {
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
                    .child(t("node-selected", cx))
                    .child(strong(count.to_string()))
                    .child(format!("· {}", t("node-will-free", cx)))
                    .child(strong(format::size(size, cx))),
            )
            .child(div().flex_1())
            .child(
                delete_button("delete-node-modules", t("node-delete", cx), cx)
                    .disabled(!can_delete)
                    .on_click(cx.listener(|this, _, window, cx| this.delete_selected(window, cx))),
            )
    }
}
