//! Vista Explorar (DISENO.md §4.2): árbol, treemap y detalle de un mismo escaneo.

mod detail;
mod filter;
mod tabs;
mod tree_panel;
mod treemap_panel;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AppContext as _, ClipboardItem, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement, Render, ScrollStrategy, SharedString, Styled, Subscription, Task,
    UniformListScrollHandle, Window,
};
use midiskscope_scanner::NodeId;

use self::tabs::Tab;
use self::tree_panel::{Row, Sort};
use self::treemap_panel::TreemapState;
use super::confirm_delete::confirm_delete;
use super::export::export_button;
use super::scan_controls::{centered, rescan_button, scan_menu, start_screen};
use super::View;
use crate::actions::*;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::{AppState, ScanStatus};
use crate::ui_kit::view_layout;

const MAX_CRUMBS: usize = 4;
const MAX_MATCHES: usize = 500;
const SEARCH_DELAY: Duration = Duration::from_millis(150);

pub struct ExploreView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    search: Entity<InputState>,
    /// Resultados de la búsqueda; `None` si no se busca nada.
    matches: Option<Vec<NodeId>>,
    search_task: Option<Task<()>>,
    rows: Rc<Vec<Row>>,
    sort: Sort,
    tree_scroll: UniformListScrollHandle,
    treemap: TreemapState,
    tab: Tab,
    filter: filter::FilterTab,
    /// Último estado visto, para saber qué ha cambiado.
    seen_revision: u64,
    seen_selection: Option<NodeId>,
    selected_protected: bool,
    _subscriptions: [Subscription; 3],
}

impl ExploreView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = t("explore-search", cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscriptions = [
            crate::i18n::localized_placeholder(&search, "explore-search", window, cx),
            cx.observe(&state, |this, _, cx| this.state_changed(cx)),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.start_search(cx);
                }
            }),
        ];
        Self {
            state,
            focus_handle: cx.focus_handle(),
            search,
            matches: None,
            search_task: None,
            rows: Rc::default(),
            sort: Sort::default(),
            tree_scroll: UniformListScrollHandle::new(),
            treemap: TreemapState::default(),
            tab: Tab::Types,
            filter: filter::FilterTab::default(),
            seen_revision: 0,
            seen_selection: None,
            selected_protected: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.read(cx).scan.is_some() {
            self.search
                .update(cx, |search, cx| search.focus(window, cx));
        }
    }

    fn state_changed(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let revision = state.revision();
        let selection = state.scan.as_ref().map(|scan| scan.selected);
        let data_changed = revision != self.seen_revision;
        if data_changed {
            self.seen_revision = revision;
            // Las celdas y resultados pueden ser de un árbol que ya no existe.
            self.treemap = TreemapState::default();
            if self.matches.is_some() {
                self.matches = Some(Vec::new());
                self.start_search(cx);
            }
            self.filter.result = None;
            if self.tab == Tab::Filter {
                self.refresh_filter(cx);
            }
        }
        self.rebuild_rows(cx);
        if selection != self.seen_selection {
            self.seen_selection = selection;
            self.scroll_to_selection(cx);
        }
        self.refresh_protected(cx);
        cx.notify();
    }

    fn refresh_protected(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        self.selected_protected = state.scan.as_ref().is_some_and(|scan| {
            let path = scan.tree.read().path(scan.selected);
            state.is_protected(&path)
        });
    }

    fn scroll_to_selection(&self, cx: &Context<Self>) {
        if let Some(index) = self.selected_row(cx) {
            self.tree_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }

    fn selected_row(&self, cx: &Context<Self>) -> Option<usize> {
        let selected = self.state.read(cx).scan.as_ref()?.selected;
        self.rows.iter().position(|row| row.id == selected)
    }

    /// Busca por nombre en segundo plano, con una pausa para no hacerlo en cada tecla.
    fn start_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let scan = self.state.read(cx).scan.as_ref();
        let Some(tree) = scan.map(|scan| scan.tree.clone()) else {
            return;
        };
        if query.is_empty() {
            self.search_task = None;
            self.matches = None;
            self.rebuild_rows(cx);
            cx.notify();
            return;
        }
        // Sustituir la tarea cancela la búsqueda anterior.
        self.search_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let revision = this.read_with(cx, |this, _| this.seen_revision);
            let matches = cx
                .background_spawn(async move {
                    let tree = tree.read();
                    let mut matches: Vec<_> = tree
                        .iter()
                        .filter(|(id, _)| {
                            *id != NodeId::ROOT
                                && tree
                                    .name(*id)
                                    .to_string_lossy()
                                    .to_lowercase()
                                    .contains(&query)
                        })
                        .map(|(id, node)| (std::cmp::Reverse(node.size), id))
                        .collect();
                    matches.sort_unstable();
                    matches.truncate(MAX_MATCHES);
                    matches.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // Si los datos cambiaron mientras tanto, ya hay otra búsqueda en marcha.
                if revision.is_ok_and(|revision| revision == this.seen_revision) {
                    this.matches = Some(matches);
                    this.rebuild_rows(cx);
                    cx.notify();
                }
            });
        }));
    }

    fn selected(&self, cx: &Context<Self>) -> Option<NodeId> {
        self.state.read(cx).scan.as_ref().map(|scan| scan.selected)
    }

    fn select(&mut self, id: NodeId, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.select(id, cx));
    }

    fn enter(&mut self, id: NodeId, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.enter(id, cx));
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let index = match self.selected_row(cx) {
            Some(index) => index.saturating_add_signed(step),
            None => 0,
        };
        if let Some(row) = self.rows.get(index.min(self.rows.len().saturating_sub(1))) {
            self.select(row.id, cx);
        }
    }

    fn collapse(&mut self, cx: &mut Context<Self>) {
        let Some((id, expanded, parent)) = self.state.read(cx).scan.as_ref().map(|scan| {
            let id = scan.selected;
            let parent = scan.tree.read().node(id).parent();
            (id, scan.expanded.contains(&id), parent)
        }) else {
            return;
        };
        if expanded {
            self.state
                .update(cx, |state, cx| state.set_expanded(id, false, cx));
        } else if let Some(parent) = parent {
            self.select(parent, cx);
        }
    }

    fn expand(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.selected_row(cx) else {
            return;
        };
        let row = self.rows[index];
        if row.has_children && !row.expanded {
            self.state
                .update(cx, |state, cx| state.set_expanded(row.id, true, cx));
        } else if row.expanded {
            self.move_selection(1, cx);
        }
    }

    fn selected_path(&self, cx: &Context<Self>) -> Option<std::path::PathBuf> {
        let scan = self.state.read(cx).scan.as_ref()?;
        Some(scan.tree.read().path(scan.selected))
    }

    fn copy_path(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.selected_path(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
        }
    }

    /// Vuelve a recorrer la carpeta seleccionada, sin tocar el resto del árbol.
    fn rescan_selected(&mut self, cx: &mut Context<Self>) {
        let selected = self.state.read(cx).scan.as_ref().map(|scan| scan.selected);
        if let Some(id) = selected {
            self.state
                .update(cx, |state, cx| state.rescan_folder(id, cx));
        }
    }

    fn reveal(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.selected_path(cx) {
            cx.reveal_path(&path);
        }
    }

    fn move_to_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let plan = state
            .scan
            .as_ref()
            .and_then(|scan| state.preview(scan.selected));
        // Una ruta protegida no llega ni a preguntarse: el botón ya explica por qué.
        if let Some(plan) = plan.filter(|plan| !plan.items.is_empty()) {
            confirm_delete(self.state.clone(), plan, window, cx);
        }
    }

    fn subtitle(&self, cx: &Context<Self>) -> Option<SharedString> {
        let scan = self.state.read(cx).scan.as_ref()?;
        if matches!(scan.status, ScanStatus::Failed(_)) {
            return None;
        }
        let tree = scan.tree.read();
        let root = tree.node(NodeId::ROOT);
        let summary = tr(
            "scan-summary-full",
            [
                ("size", format::size(root.size, cx).into()),
                ("files", format::number(root.files.into(), cx).into()),
                ("dirs", format::number(tree.dir_count(), cx).into()),
            ],
            cx,
        );
        Some(match scan.status {
            ScanStatus::Cancelled => format!("{} · {summary}", t("scan-cancelled", cx)).into(),
            _ => summary,
        })
    }

    fn render_breadcrumb(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut crumbs = Vec::new();
        let state = self.state.read(cx);
        if let Some(scan) = &state.scan {
            let home = &state.home;
            let tree = scan.tree.read();
            for id in tree.ancestors(scan.current) {
                let name = if id == NodeId::ROOT {
                    format::path(&scan.root, home)
                } else {
                    tree.display_name(id)
                };
                crumbs.push((id, name));
            }
            // Entre la raíz y las últimas carpetas, lo que no cabe se resume.
            if crumbs.len() > MAX_CRUMBS {
                let hidden = crumbs.len() - MAX_CRUMBS;
                let (id, _) = crumbs[MAX_CRUMBS - 1];
                crumbs.drain(MAX_CRUMBS - 1..MAX_CRUMBS - 1 + hidden);
                crumbs.insert(MAX_CRUMBS - 1, (id, "…".into()));
            }
            crumbs.reverse();
        }
        let theme = cx.theme();
        let (border, muted) = (theme.border, theme.muted_foreground);
        let mono = theme.mono_font_family.clone();
        let last = crumbs.len().saturating_sub(1);
        let crumbs = crumbs.into_iter().enumerate().map(|(index, (id, name))| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .font_family(mono.clone())
                .when(index > 0, |this| {
                    this.child(
                        Icon::new(IconName::ChevronRight)
                            .size(px(14.))
                            .text_color(muted),
                    )
                })
                .child(
                    Button::new(("crumb", index))
                        .ghost()
                        .small()
                        .max_w(px(180.))
                        .overflow_hidden()
                        .label(name)
                        .when(index != last, |button| button.text_color(muted))
                        .on_click(cx.listener(move |this, _, _, cx| this.enter(id, cx))),
                )
                .into_any_element()
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(px(40.))
            .px(px(16.))
            .border_b_1()
            .border_color(border)
            .child(
                Button::new("go-up")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowUp)
                    .tooltip(t("action-up", cx))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |state, cx| state.go_up(cx));
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .children(crumbs),
            )
            // La ayuda cede su sitio a las rutas largas.
            .when(last < 2, |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(t("explore-hint", cx)),
                )
            })
    }

    fn render_data(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width - px(220.);
        let tree = self.render_tree(cx).into_any_element();
        let treemap = self.render_treemap(cx).into_any_element();
        let detail = self.render_detail(cx).map(IntoElement::into_any_element);
        let tabs = self.render_tabs(cx).into_any_element();
        div()
            .id("explore")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .key_context(EXPLORE_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &Collapse, _, cx| this.collapse(cx)))
            .on_action(cx.listener(|this, _: &Expand, _, cx| this.expand(cx)))
            .on_action(cx.listener(|this, _: &Enter, _, cx| {
                if let Some(id) = this.selected(cx) {
                    this.enter(id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &GoUp, _, cx| {
                this.state.update(cx, |state, cx| state.go_up(cx));
            }))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| this.copy_path(cx)))
            .on_action(
                cx.listener(|this, _: &MoveToTrash, window, cx| this.move_to_trash(window, cx)),
            )
            .child(self.render_breadcrumb(cx))
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("explore-panels")
                        .child(resizable_panel().size(width * 0.33).child(tree))
                        .child(resizable_panel().child(treemap))
                        .child(resizable_panel().size(width * 0.2).children(detail)),
                ),
            )
            .child(tabs)
    }
}

impl Render for ExploreView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scan = self.state.read(cx).scan.as_ref();
        let has_data = scan.is_some_and(|scan| !matches!(scan.status, ScanStatus::Failed(_)));
        let is_idle = scan.is_some_and(|scan| !scan.is_running());
        let layout = view_layout(t(View::Explore.title_key(), cx), cx).subtitle(self.subtitle(cx));
        if !has_data {
            return layout.child(
                div()
                    .flex()
                    .flex_1()
                    .track_focus(&self.focus_handle)
                    .child(centered(start_screen(&self.state, "empty-explore", cx))),
            );
        }
        let search = Input::new(&self.search)
            .small()
            .cleanable(true)
            .prefix(Icon::new(IconName::Search).size(px(14.)));
        layout
            .action(div().flex_none().w(px(240.)).child(search))
            .when(is_idle, |this| {
                this.action(export_button(
                    "export-scan",
                    &self.state,
                    AppState::scan_export,
                    cx,
                ))
                .action(scan_menu(&self.state, cx))
                .action(rescan_button(&self.state, cx))
            })
            .child(self.render_data(window, cx))
    }
}

#[cfg(test)]
mod tests;
