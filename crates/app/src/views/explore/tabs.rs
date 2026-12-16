use std::ops::Range;

use gpui_kit::component::tab::{Tab as TabItem, TabBar};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, StatefulInteractiveElement as _, Styled, Window,
};
use midiskscope_core::Category;
use midiskscope_scanner::NodeId;

use super::ExploreView;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::Scan;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{swatch, UsageBar};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Types,
    Extensions,
    Largest,
    Old,
    /// Archivos por categoría, extensión, antigüedad y tamaño (E5).
    Filter,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Types,
        Self::Extensions,
        Self::Largest,
        Self::Old,
        Self::Filter,
    ];

    fn label_key(self) -> &'static str {
        match self {
            Self::Types => "tab-types",
            Self::Extensions => "tab-extensions",
            Self::Largest => "tab-largest",
            Self::Old => "tab-old",
            Self::Filter => "tab-filter",
        }
    }
}

impl ExploreView {
    fn tab_files<'a>(&'a self, scan: &'a Scan) -> &'a [NodeId] {
        match self.tab {
            Tab::Old => &scan.insights.old,
            Tab::Filter => self.filter.result.as_ref().map_or(&[], |r| &r.files),
            _ => &scan.insights.largest,
        }
    }

    pub(super) fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = Tab::ALL.iter().position(|tab| *tab == self.tab);
        let bar = TabBar::new("explore-tabs")
            .underline()
            .px(px(16.))
            .selected_index(selected.unwrap_or(0))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.tab = Tab::ALL[*index];
                if this.tab == Tab::Filter && this.filter.result.is_none() {
                    this.refresh_filter(cx);
                }
                cx.notify();
            }))
            .children(Tab::ALL.map(|tab| TabItem::new().label(t(tab.label_key(), cx))));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h(px(160.))
            .border_t_1()
            .border_color(cx.theme().border)
            .child(bar)
            .child(self.render_tab(cx))
    }

    fn render_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(scan) = &self.state.read(cx).scan else {
            return div().into_any_element();
        };
        let count = match self.tab {
            Tab::Types => return self.render_types(scan, cx).into_any_element(),
            Tab::Extensions => scan.insights.extensions.len(),
            Tab::Largest | Tab::Old | Tab::Filter => self.tab_files(scan).len(),
        };
        if self.tab == Tab::Filter && !scan.is_running() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .min_h_0()
                .child(self.render_filter_bar(cx))
                .child(self.render_list(count, "filter-none", cx))
                .into_any_element();
        }
        self.render_list(count, "tab-none", cx)
    }

    /// La lista de la pestaña o, si está vacía, `empty` (o que hay que esperar al escaneo).
    fn render_list(&self, count: usize, empty: &str, cx: &mut Context<Self>) -> AnyElement {
        let running = self
            .state
            .read(cx)
            .scan
            .as_ref()
            .is_some_and(|s| s.is_running());
        if count == 0 {
            let key = if running {
                "tab-waiting"
            } else if self.tab == Tab::Filter && self.filter.result.is_none() {
                "filter-working"
            } else {
                empty
            };
            return div()
                .p(px(16.))
                .text_color(cx.theme().muted_foreground)
                .child(t(key, cx))
                .into_any_element();
        }
        let list = match self.tab {
            Tab::Extensions => uniform_list(
                "tab-extension-rows",
                count,
                cx.processor(Self::render_extensions),
            ),
            _ => uniform_list("tab-file-rows", count, cx.processor(Self::render_files)),
        };
        list.flex_1()
            .w_full()
            .px(px(16.))
            .py(px(4.))
            .text_size(px(12.))
            .into_any_element()
    }

    fn render_types(&self, scan: &Scan, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tree = scan.tree.read();
        let mut categories = Category::ALL.map(|c| (c, tree.category(c).size));
        drop(tree);
        categories.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
        let largest = categories[0].1;
        div()
            .grid()
            .grid_cols(5)
            .gap_x(px(24.))
            .gap_y(px(12.))
            .px(px(16.))
            .py(px(14.))
            .text_size(px(12.))
            .children(categories.map(|(category, size)| {
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(swatch(theme.category(category)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(format::category(category, cx)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format::size(size, cx)),
                            ),
                    )
                    .child(
                        UsageBar::new(format::fraction(size, largest), theme.category(category))
                            .height(px(4.)),
                    )
            }))
    }

    fn render_extensions(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(scan) = &self.state.read(cx).scan else {
            return Vec::new();
        };
        let theme = cx.theme();
        let extensions = &scan.insights.extensions;
        let largest = extensions.first().map_or(0, |e| e.size);
        range
            .filter_map(|index| extensions.get(index))
            .map(|extension| {
                let color = theme.category(extension.category);
                let files = format::number(extension.files, cx);
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(26.))
                    .child(swatch(color))
                    .child(
                        div()
                            .w(px(140.))
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .child(format!(".{}", extension.extension)),
                    )
                    .child(
                        div().flex_1().child(
                            UsageBar::new(format::fraction(extension.size, largest), color)
                                .height(px(4.)),
                        ),
                    )
                    .child(
                        div()
                            .w(px(130.))
                            .text_right()
                            .text_color(theme.muted_foreground)
                            .child(tr("extension-files", [("n", files.into())], cx)),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format::size(extension.size, cx)),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn render_files(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let state = self.state.read(cx);
        let Some(scan) = &state.scan else {
            return Vec::new();
        };
        let theme = cx.theme();
        let (hover, accent) = (theme.surface_hover(), theme.accent_subtle());
        let tree = scan.tree.read();
        let files = self.tab_files(scan);
        range
            .filter_map(|index| Some((index, *files.get(index)?)))
            .map(|(index, id)| {
                let node = tree.node(id);
                let path = tree.path(id);
                let folder = path.parent().unwrap_or(&path);
                div()
                    .id(("file", index))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(26.))
                    .px(px(6.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .when(scan.selected == id, |this| this.bg(accent))
                    .hover(|style| style.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus(window, cx);
                        this.select(id, cx);
                    }))
                    .child(swatch(theme.category(node.category)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(tree.display_name(id)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .text_color(theme.muted_foreground)
                            .child(format::path(folder, &state.home)),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .text_color(theme.text_secondary())
                            .child(format::relative_date(node.modified, cx)),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format::size(node.size, cx)),
                    )
                    .into_any_element()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
