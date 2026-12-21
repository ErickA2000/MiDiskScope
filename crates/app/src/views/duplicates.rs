//! Vista Duplicados (MEJORAS E1): archivos con el mismo contenido en el último escaneo, en
//! grupos, con lo que se libera dejando una copia. Nunca se pueden marcar todas las copias de
//! un grupo; el borrado pasa por el diálogo de confirmación y `midiskscope-cleaner`.

use std::ops::Range;
use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, AnyElement, App, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window,
};

use super::confirm_delete::confirm_delete;
use super::scan_controls::centered;
use super::View;
use crate::actions::{DeleteSelected, DUPLICATES_CONTEXT};
use crate::format;
use crate::i18n::{t, tr};
use crate::state::{AppState, StateEvent, MIN_DUPLICATE_SIZE};
use crate::theme::DesignTokens as _;
use crate::ui_kit::{card, delete_button, view_layout, EmptyState, Tone};

/// Una fila de la lista: la cabecera de un grupo o uno de sus archivos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Group(usize),
    File(usize, usize),
}

pub struct DuplicatesView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    _observe: Subscription,
}

impl DuplicatesView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            focus_handle: cx.focus_handle(),
            _observe: observe,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    /// Las filas de todos los grupos, cada uno con su cabecera.
    pub(crate) fn rows(&self, cx: &App) -> Vec<Row> {
        let groups = self.state.read(cx).duplicates.groups.clone();
        let groups = groups.iter().flat_map(|groups| groups.iter().enumerate());
        let rows = groups.flat_map(|(g, group)| {
            std::iter::once(Row::Group(g))
                .chain((0..group.files.len()).map(move |f| Row::File(g, f)))
        });
        rows.collect()
    }

    fn find(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.find_duplicates(cx));
    }

    pub(crate) fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if !state.can_delete() || state.duplicates.selected_count() == 0 {
            return;
        }
        let plan = state.duplicates_plan();
        confirm_delete(self.state.clone(), plan, window, cx);
    }

    /// «12 grupos · 3,4 GiB recuperables».
    pub(crate) fn subtitle(&self, cx: &App) -> Option<SharedString> {
        let duplicates = &self.state.read(cx).duplicates;
        let groups = duplicates.groups.as_ref()?;
        Some(tr(
            "duplicates-subtitle",
            [
                ("n", groups.len().into()),
                ("size", format::size(duplicates.reclaimable(), cx).into()),
            ],
            cx,
        ))
    }

    fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let duplicates = &state.duplicates;
        let min = format::size(MIN_DUPLICATE_SIZE, cx);
        if let Some(search) = &duplicates.search {
            let (done, total) = search.progress();
            let text = if total == 0 {
                t("duplicates-grouping", cx)
            } else {
                tr(
                    "duplicates-progress",
                    [("done", done.into()), ("total", total.into())],
                    cx,
                )
            };
            let spinner = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(Spinner::new().small())
                .child(text);
            return centered(spinner).into_any_element();
        }
        if state.scan.is_none() {
            let empty = EmptyState::new(
                View::Duplicates.icon(),
                t("duplicates-no-scan-title", cx),
                t("duplicates-no-scan", cx),
            )
            .tone(Tone::Neutral)
            .action(
                Button::new("duplicates-go-explore")
                    .small()
                    .icon(IconName::FolderTree)
                    .label(t("view-explore", cx))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |_, cx| {
                            cx.emit(StateEvent::Navigate(View::Explore));
                        });
                    })),
            );
            return centered(empty).into_any_element();
        }
        let Some(groups) = &duplicates.groups else {
            let empty = EmptyState::new(
                View::Duplicates.icon(),
                t("duplicates-start-title", cx),
                tr("duplicates-start", [("size", min.into())], cx),
            )
            .tone(Tone::Neutral)
            .action(self.find_button("duplicates-find-start", cx));
            return centered(empty).into_any_element();
        };
        if groups.is_empty() {
            let empty = EmptyState::new(
                View::Duplicates.icon(),
                t("duplicates-none-title", cx),
                tr("duplicates-none", [("size", min.into())], cx),
            )
            .tone(Tone::Neutral);
            return centered(empty).into_any_element();
        }
        let rows = self.rows(cx).len();
        let outdated = duplicates.revision != state.revision();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(12.))
            .p(px(24.))
            .pb(px(16.))
            .when(outdated, |this| {
                this.child(
                    div()
                        .text_color(cx.theme().text_secondary())
                        .child(t("duplicates-outdated", cx)),
                )
            })
            .child(
                card(cx)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(200.))
                    .overflow_hidden()
                    .child(
                        uniform_list("duplicate-rows", rows, cx.processor(Self::render_rows))
                            .flex_1()
                            .px(px(8.))
                            .py(px(4.)),
                    )
                    .child(self.render_footer(cx)),
            )
            .into_any_element()
    }

    fn find_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        let can_find = self.state.read(cx).can_find_duplicates();
        Button::new(id)
            .small()
            .icon(IconName::Search)
            .label(t("duplicates-find", cx))
            .disabled(!can_find)
            .on_click(cx.listener(|this, _, _, cx| this.find(cx)))
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rows = self.rows(cx);
        let state = self.state.read(cx);
        let Some(groups) = state.duplicates.groups.clone() else {
            return Vec::new();
        };
        let home = state.home.clone();
        let theme = cx.theme();
        let (muted, secondary, mono) = (
            theme.muted_foreground,
            theme.text_secondary(),
            theme.mono_font_family.clone(),
        );
        let mut elements = Vec::new();
        for (position, row) in range.filter_map(|i| Some((i, *rows.get(i)?))) {
            let element = match row {
                Row::Group(g) => {
                    let group = &groups[g];
                    let each = format::size(group.size, cx);
                    div()
                        .flex()
                        .items_end()
                        .gap(px(8.))
                        .h(px(34.))
                        .px(px(8.))
                        .pb(px(4.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(tr(
                            "duplicates-group",
                            [("n", group.files.len().into()), ("size", each.into())],
                            cx,
                        )))
                        .child(div().text_color(theme.accent_text()).child(tr(
                            "duplicates-group-frees",
                            [("size", format::size(group.reclaimable(), cx).into())],
                            cx,
                        )))
                        .into_any_element()
                }
                Row::File(g, f) => {
                    let file = &groups[g].files[f];
                    let state = self.state.read(cx);
                    let selected = state.duplicates.is_selected(&file.path);
                    let can_check = selected || state.duplicates.can_select(&file.path);
                    let name = file.path.file_name().unwrap_or_default().to_string_lossy();
                    let folder = file.path.parent().map(PathBuf::from).unwrap_or_default();
                    let path = file.path.clone();
                    let check = Checkbox::new(("duplicate-check", position))
                        .accessibility_label(tr(
                            "duplicates-select",
                            [("name", name.to_string().into())],
                            cx,
                        ))
                        .checked(selected)
                        .disabled(!can_check)
                        .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                            let (checked, path) = (*checked, path.clone());
                            this.state.update(cx, |state, cx| {
                                state.set_duplicate_selected(path, checked, cx)
                            });
                        }));
                    div()
                        .id(("duplicate-file", position))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .when(selected, |this| this.bg(theme.accent_subtle()))
                        .child(check)
                        .child(div().w(px(220.)).truncate().child(name.to_string()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(mono.clone())
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(format::path(&folder, &home)),
                        )
                        .child(
                            div()
                                .w(px(110.))
                                .text_color(secondary)
                                .child(format::relative_date(file.modified, cx)),
                        )
                        .into_any_element()
                }
            };
            elements.push(element);
        }
        elements
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let count = state.duplicates.selected_count();
        let size = state.duplicates.selected_size();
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
                Button::new("duplicates-select-copies")
                    .small()
                    .label(t("duplicates-select-copies", cx))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state
                            .update(cx, |state, cx| state.select_duplicate_copies(cx))
                    })),
            )
            .when(count > 0, |this| {
                this.child(
                    Button::new("duplicates-clear-selection")
                        .small()
                        .label(t("duplicates-clear-selection", cx))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state
                                .update(cx, |state, cx| state.clear_duplicate_selection(cx))
                        })),
                )
            })
            .child(
                delete_button("delete-duplicates", t("duplicates-delete", cx), cx)
                    .disabled(!can_delete)
                    .on_click(cx.listener(|this, _, window, cx| this.delete_selected(window, cx))),
            )
    }
}

impl Focusable for DuplicatesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DuplicatesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let searched = state.duplicates.groups.is_some();
        let mut layout =
            view_layout(t(View::Duplicates.title_key(), cx), cx).subtitle(self.subtitle(cx));
        // Con resultados, el botón de buscar está arriba; sin ellos, en el centro.
        if searched && state.duplicates.search.is_none() {
            layout = layout.action(self.find_button("duplicates-find", cx));
        }
        div()
            .id("duplicates")
            .key_context(DUPLICATES_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &DeleteSelected, window, cx| {
                    this.delete_selected(window, cx)
                }),
            )
            .size_full()
            .child(layout.child(self.render_body(cx)))
    }
}

#[cfg(test)]
mod tests;
