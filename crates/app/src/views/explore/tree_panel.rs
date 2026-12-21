use std::cmp::Reverse;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, AnyElement, ClickEvent, Context, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, Window,
};
use midiskscope_scanner::{NodeId, Tree};

use super::ExploreView;
use crate::format;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::UsageBar;

/// Fila visible del árbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: NodeId,
    pub depth: usize,
    pub has_children: bool,
    pub expanded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    Name,
    Size,
    Files,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: SortColumn,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            column: SortColumn::Size,
            descending: true,
        }
    }
}

impl Sort {
    /// Orden al pulsar una cabecera: otra columna, o la misma al revés.
    fn toggled(self, column: SortColumn) -> Self {
        Self {
            column,
            descending: if self.column == column {
                !self.descending
            } else {
                column != SortColumn::Name
            },
        }
    }

    fn children(self, tree: &Tree, id: NodeId) -> Vec<NodeId> {
        let mut children = tree.children_by_size(id);
        match self.column {
            SortColumn::Size => {}
            SortColumn::Files => children.sort_by_key(|id| Reverse(tree.node(*id).files)),
            SortColumn::Name => children
                .sort_by_cached_key(|id| Reverse(tree.name(*id).to_string_lossy().to_lowercase())),
        }
        if !self.descending {
            children.reverse();
        }
        children
    }
}

const MAX_BAR_DEPTH: usize = 4;
const FILES_WIDTH: f32 = 66.;
const SIZE_WIDTH: f32 = 68.;
const BAR_WIDTH: f32 = 36.;

impl ExploreView {
    pub(super) fn rebuild_rows(&mut self, cx: &mut Context<Self>) {
        let Some(scan) = &self.state.read(cx).scan else {
            self.rows = Rc::default();
            return;
        };
        let tree = scan.tree.read();
        let mut rows = Vec::new();
        if let Some(matches) = &self.matches {
            rows.extend(matches.iter().map(|id| Row {
                id: *id,
                depth: 0,
                has_children: false,
                expanded: false,
            }));
        } else {
            let mut pending = vec![(NodeId::ROOT, 0)];
            while let Some((id, depth)) = pending.pop() {
                let has_children = tree.children(id).next().is_some();
                let expanded = has_children && scan.expanded.contains(&id);
                rows.push(Row {
                    id,
                    depth,
                    has_children,
                    expanded,
                });
                if expanded {
                    let children = self.sort.children(&tree, id);
                    pending.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
                }
            }
        }
        drop(tree);
        self.rows = Rc::new(rows);
    }

    fn sort_by(&mut self, column: SortColumn, cx: &mut Context<Self>) {
        self.sort = self.sort.toggled(column);
        self.rebuild_rows(cx);
        cx.notify();
    }

    fn render_column(
        &self,
        id: &'static str,
        column: SortColumn,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let label = t(id, cx);
        let is_active = self.sort.column == column;
        let text = match (is_active, self.sort.descending) {
            (true, true) => format!("{label} ↓").into(),
            (true, false) => format!("{label} ↑").into(),
            _ => label,
        };
        let foreground = cx.theme().foreground;
        div()
            .id(id)
            .cursor_pointer()
            .whitespace_nowrap()
            .when(is_active, |this| {
                this.text_color(cx.theme().text_secondary())
            })
            .hover(|style| style.text_color(foreground))
            .on_click(cx.listener(move |this, _, _, cx| this.sort_by(column, cx)))
            .child(text)
    }

    pub(super) fn render_tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let no_matches = self.matches.as_ref().is_some_and(Vec::is_empty);
        div()
            .id("tree")
            .role(gpui_kit::Role::Tree)
            .aria_label(t("explore-tree", cx))
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(border)
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(
                        self.render_column("col-name", SortColumn::Name, cx)
                            .flex_1(),
                    )
                    .child(
                        self.render_column("col-size", SortColumn::Size, cx)
                            .w(px(SIZE_WIDTH))
                            .text_right(),
                    )
                    .child(
                        self.render_column("col-files", SortColumn::Files, cx)
                            .w(px(FILES_WIDTH + 12.))
                            .text_right(),
                    ),
            )
            .map(|this| {
                if no_matches {
                    this.child(
                        div()
                            .p(px(16.))
                            .text_color(muted)
                            .child(t("explore-no-matches", cx)),
                    )
                } else {
                    this.child(
                        uniform_list(
                            "tree-rows",
                            self.rows.len(),
                            cx.processor(Self::render_rows),
                        )
                        .track_scroll(&self.tree_scroll)
                        .flex_1()
                        .p(px(4.)),
                    )
                }
            })
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rows = self.rows.clone();
        range
            .filter_map(|index| self.render_row(index, *rows.get(index)?, cx))
            .collect()
    }

    fn render_row(&self, index: usize, row: Row, cx: &mut Context<Self>) -> Option<AnyElement> {
        let scan = self.state.read(cx).scan.as_ref()?;
        let (id, is_selected) = (row.id, scan.selected == row.id);
        let tree = scan.tree.read();
        let node = tree.node(id);
        let name: SharedString = tree.display_name(id).into();
        let parent_size = node.parent().map_or(node.size, |p| tree.node(p).size);
        let (size, files) = (node.size, node.files);
        drop(tree);

        let theme = cx.theme();
        let hover = theme.surface_hover();
        let chevron = if row.expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        Some(
            div()
                .id(("tree-row", index))
                .role(gpui_kit::Role::TreeItem)
                .aria_label(name.clone())
                .relative()
                .flex()
                .items_center()
                .gap(px(6.))
                .w_full()
                .h(px(28.))
                .pl(px(8. + 10. * row.depth.min(16) as f32))
                .pr(px(8.))
                .rounded(px(4.))
                .text_size(px(12.))
                .whitespace_nowrap()
                .when(row.depth == 0 && self.matches.is_none(), |this| {
                    this.font_weight(FontWeight::SEMIBOLD)
                })
                .map(|this| {
                    if is_selected {
                        this.bg(theme.accent_subtle()).child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .h_full()
                                .w(px(2.))
                                .bg(theme.accent_text()),
                        )
                    } else {
                        this.hover(|style| style.bg(hover))
                    }
                })
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.focus(window, cx);
                    if event.click_count() >= 2 {
                        this.enter(id, cx);
                    } else {
                        this.select(id, cx);
                    }
                }))
                .child(div().id("chevron").flex_none().size(px(14.)).when(
                    row.has_children,
                    |this| {
                        this.child(
                            Icon::new(chevron)
                                .size(px(14.))
                                .text_color(theme.muted_foreground),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.state
                                .update(cx, |state, cx| state.set_expanded(id, !row.expanded, cx));
                        }))
                    },
                ))
                .child(div().flex_1().min_w_0().truncate().child(name))
                // En las filas profundas el nombre necesita el sitio de la barra.
                .when(row.depth <= MAX_BAR_DEPTH, |this| {
                    this.child(div().flex_none().w(px(BAR_WIDTH)).child(UsageBar::new(
                        format::fraction(size, parent_size),
                        theme.progress_bar,
                    )))
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(SIZE_WIDTH))
                        .text_right()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format::size(size, cx)),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(FILES_WIDTH))
                        .text_right()
                        .text_color(theme.muted_foreground)
                        .child(format::number(files.into(), cx)),
                )
                .into_any_element(),
        )
    }
}
