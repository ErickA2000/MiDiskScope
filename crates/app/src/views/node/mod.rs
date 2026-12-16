//! Vista Proyectos (antes «Node»; DISENO.md §4.6): `node_modules`, `target/` de Rust y las
//! cachés de npm y pnpm.

mod cards;
mod globals;
mod keyboard;
mod projects;
mod toolbar;

use std::collections::HashSet;
use std::path::PathBuf;

use chrono::Local;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::tab::{Tab as TabItem, TabBar};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::{
    div, px, App, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window,
};
use midiskscope_node::Project;

use super::confirm_delete::confirm_delete;
use super::View;
use crate::actions::{
    CopyPath, DeleteSelected, SelectAll, SelectNext, SelectPrevious, ToggleRow, NODE_CONTEXT,
};
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::ui_kit::{card, view_layout};

pub use globals::GlobalSort;
pub use projects::ProjectSort;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeTab {
    Projects,
    Globals,
}

impl NodeTab {
    pub const ALL: [Self; 2] = [Self::Projects, Self::Globals];

    fn index(self) -> usize {
        Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }
}

/// Filtro rápido por antigüedad de los proyectos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    All,
    Month,
    Quarter,
    Year,
}

impl Age {
    pub const ALL: [Self; 4] = [Self::All, Self::Month, Self::Quarter, Self::Year];

    /// Días sin cambios a partir de los que se muestra un proyecto.
    pub fn days(self) -> Option<u32> {
        match self {
            Self::All => None,
            Self::Month => Some(30),
            Self::Quarter => Some(90),
            Self::Year => Some(365),
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::All => "node-age-all",
            Self::Month => "node-age-30",
            Self::Quarter => "node-age-90",
            Self::Year => "node-age-365",
        }
    }

    pub fn matches(self, project: &Project, now: i64) -> bool {
        self.days()
            .is_none_or(|days| project.is_older_than(days, now))
    }
}

pub struct NodeView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    pub(crate) tab: NodeTab,
    pub(crate) age: Age,
    pub(crate) sort: ProjectSort,
    pub(crate) global_sort: GlobalSort,
    /// Índices de los proyectos que se ven, ya ordenados; se calculan al pintar.
    rows: Vec<usize>,
    /// Fila activa de la tabla de proyectos (posición en `rows`), para el teclado.
    pub(crate) cursor: Option<usize>,
    _observe: Subscription,
}

impl NodeView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            focus_handle: cx.focus_handle(),
            tab: NodeTab::Projects,
            age: Age::All,
            sort: ProjectSort::default(),
            global_sort: GlobalSort::default(),
            rows: Vec::new(),
            cursor: None,
            _observe: observe,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.load_node(cx));
    }

    /// Proyectos que pasan el filtro, en el orden pedido.
    pub(crate) fn visible(&self, cx: &App) -> Vec<usize> {
        let projects = &self.state.read(cx).node.projects;
        let now = Local::now().timestamp();
        let indices = (0..projects.len()).filter(|&i| self.age.matches(&projects[i], now));
        projects::sorted(projects, indices.collect(), self.sort)
    }

    pub(crate) fn set_age(&mut self, age: Age, cx: &mut Context<Self>) {
        self.age = age;
        // Lo que deja de verse se desmarca: el borrado solo afecta a lo que está a la vista.
        let visible: HashSet<PathBuf> = {
            let projects = &self.state.read(cx).node.projects;
            self.visible(cx)
                .into_iter()
                .map(|i| projects[i].build_dir())
                .collect()
        };
        self.state
            .update(cx, |state, cx| state.retain_node_selected(&visible, cx));
        cx.notify();
    }

    pub(crate) fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.tab != NodeTab::Projects {
            return;
        }
        let paths = self.visible_paths(cx);
        self.state
            .update(cx, |state, cx| state.set_all_node_selected(paths, true, cx));
    }

    fn visible_paths(&self, cx: &App) -> Vec<PathBuf> {
        let projects = &self.state.read(cx).node.projects;
        (self.visible(cx).into_iter())
            .map(|i| projects[i].build_dir())
            .collect()
    }

    pub(crate) fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if !state.can_delete() || state.node.selected().is_empty() {
            return;
        }
        let plan = state.node_plan();
        confirm_delete(self.state.clone(), plan, window, cx);
    }

    /// «npm 10.9.2 · pnpm 9.15.0 · Node 22.12.0».
    pub(crate) fn subtitle(&self, cx: &App) -> Option<SharedString> {
        let node = &self.state.read(cx).node;
        let Some(tools) = node.tools.as_ref() else {
            return node.inspecting.is_some().then(|| t("node-inspecting", cx));
        };
        let version = |name: &str, version: Option<&String>| {
            version.map(|version| format!("{name} {version}"))
        };
        let parts: Vec<String> = [
            version("npm", tools.npm.as_ref().and_then(|t| t.version.as_ref())),
            version("pnpm", tools.pnpm.as_ref().and_then(|t| t.version.as_ref())),
            version("Node", tools.node.as_ref()),
        ]
        .into_iter()
        .flatten()
        .collect();
        Some(if parts.is_empty() {
            t("node-no-tools", cx)
        } else {
            parts.join(" · ").into()
        })
    }

    fn render_tabs(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let node = &self.state.read(cx).node;
        let counts = [
            node.projects.len(),
            node.tools
                .as_ref()
                .map_or(0, |tools| tools.globals().count()),
        ];
        let muted = cx.theme().muted_foreground;
        let tabs = NodeTab::ALL.map(|tab| {
            let key = match tab {
                NodeTab::Projects => "node-tab-projects",
                NodeTab::Globals => "node-tab-globals",
            };
            TabItem::new().label(t(key, cx)).suffix(
                div()
                    .pr(px(8.))
                    .text_color(muted)
                    .child(counts[tab.index()].to_string()),
            )
        });
        let body = match self.tab {
            NodeTab::Projects => self.render_projects(cx).into_any_element(),
            NodeTab::Globals => self.render_globals(cx).into_any_element(),
        };
        card(cx)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(240.))
            .overflow_hidden()
            .child(
                TabBar::new("node-tabs")
                    .underline()
                    .px(px(12.))
                    .selected_index(self.tab.index())
                    .on_click(cx.listener(|this, index: &usize, _, cx| {
                        this.tab = NodeTab::ALL[*index];
                        this.cursor = None;
                        cx.notify();
                    }))
                    .children(tabs),
            )
            .child(body)
    }
}

impl Focusable for NodeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for NodeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_busy = self.state.read(cx).node.is_busy();
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(16.))
            .p(px(24.))
            .pb(px(16.))
            .children(self.render_cards(cx))
            .child(self.render_tabs(cx));
        let layout = view_layout(t(View::Node.title_key(), cx), cx)
            .title_note(t("node-title-note", cx))
            .subtitle(self.subtitle(cx))
            .action(
                Button::new("reload-node")
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(t("action-reload", cx))
                    .disabled(is_busy)
                    .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
            )
            .child(content);
        div()
            .id("node")
            .key_context(NODE_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &DeleteSelected, window, cx| {
                    this.delete_selected(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_cursor(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_cursor(1, cx)))
            .on_action(cx.listener(|this, _: &ToggleRow, _, cx| this.toggle_cursor(cx)))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| this.copy_cursor_path(cx)))
            .size_full()
            .child(layout)
    }
}

/// Fila de una tabla de la vista.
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

/// Ancho de la columna; sin ancho ocupa lo que sobre. Los tamaños van a la derecha.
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

/// «23 encontrados».
fn found_label(count: usize, cx: &App) -> SharedString {
    tr("node-found", [("n", count.into())], cx)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod sort_tests;

#[cfg(test)]
mod missing_tests;

#[cfg(test)]
mod keyboard_tests;
