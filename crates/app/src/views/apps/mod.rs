//! Vista Aplicaciones (DISENO.md §4.4): qué aplicaciones instaladas ocupan más.
//! Solo muestra; para desinstalar sugiere el comando o abre el desinstalador del sistema.

mod maintenance;
mod table;
mod uninstall;

use std::collections::BTreeMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::{
    div, px, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Window,
};
use midiskscope_apps::{App as InstalledApp, Source};

use super::scan_controls::centered;
use super::View;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::ui_kit::{card, chip, kbd, view_layout, EmptyState, Tone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppColumn {
    Name,
    Size,
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppSort {
    pub column: AppColumn,
    pub descending: bool,
}

impl Default for AppSort {
    fn default() -> Self {
        Self {
            column: AppColumn::Size,
            descending: true,
        }
    }
}

/// Índices de `apps` que pasan el filtro, en el orden pedido. Lo que no tiene tamaño o fecha
/// va siempre al final, en cualquier sentido.
pub fn visible(
    apps: &[InstalledApp],
    source: Option<Source>,
    query: &str,
    sort: AppSort,
) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut rows: Vec<usize> = (0..apps.len())
        .filter(|&i| source.is_none_or(|source| apps[i].source == source))
        .filter(|&i| query.is_empty() || apps[i].name.to_lowercase().contains(&query))
        .collect();
    rows.sort_by(|&a, &b| {
        let (a, b) = (&apps[a], &apps[b]);
        let by_name = || a.name.to_lowercase().cmp(&b.name.to_lowercase());
        let order = match sort.column {
            AppColumn::Name => by_name(),
            AppColumn::Size => last_if_unknown(a.size, b.size, sort.descending),
            AppColumn::Installed => last_if_unknown(a.installed, b.installed, sort.descending),
        };
        let order = match (sort.column, sort.descending) {
            (AppColumn::Name, true) => order.reverse(),
            _ => order,
        };
        order
            .then_with(by_name)
            .then_with(|| a.package.cmp(&b.package))
    });
    rows
}

/// Compara dos valores opcionales dejando los `None` al final.
fn last_if_unknown<T: Ord>(a: Option<T>, b: Option<T>, descending: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (Some(a), Some(b)) if descending => b.cmp(&a),
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Cuántas hay de cada origen, en el orden de [`Source::ALL`].
pub fn counts(apps: &[InstalledApp]) -> Vec<(Source, usize)> {
    let mut counts = BTreeMap::new();
    for app in apps {
        *counts.entry(app.source).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

pub struct AppsView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    search: Entity<InputState>,
    pub(crate) source: Option<Source>,
    pub(crate) sort: AppSort,
    /// Índices de las aplicaciones que se ven, ya ordenados; se calculan al pintar.
    pub(crate) rows: Vec<usize>,
    _subscriptions: [Subscription; 3],
}

impl AppsView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = t("apps-search", cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscriptions = [
            crate::i18n::localized_placeholder(&search, "apps-search", window, cx),
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            state,
            focus_handle: cx.focus_handle(),
            search,
            source: None,
            sort: AppSort::default(),
            rows: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.load_apps(cx));
    }

    pub(crate) fn query(&self, cx: &App) -> SharedString {
        self.search.read(cx).value()
    }

    /// Las que pasan el filtro y la búsqueda, en el orden pedido.
    pub(crate) fn visible(&self, cx: &App) -> Vec<usize> {
        let apps = self.state.read(cx).apps.apps.clone().unwrap_or_default();
        visible(&apps, self.source, &self.query(cx), self.sort)
    }

    pub(crate) fn set_source(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        self.source = source;
        cx.notify();
    }

    pub(crate) fn sort_by(&mut self, column: AppColumn, cx: &mut Context<Self>) {
        if self.sort.column == column {
            self.sort.descending = !self.sort.descending;
        } else {
            self.sort = AppSort {
                column,
                descending: column != AppColumn::Name,
            };
        }
        cx.notify();
    }

    /// «214 aplicaciones · 18,6 GiB · tamaño desconocido en 7».
    pub(crate) fn subtitle(&self, cx: &App) -> Option<SharedString> {
        let apps = self.state.read(cx).apps.apps.clone()?;
        let total: u64 = apps.iter().filter_map(|app| app.size).sum();
        let unknown = apps.iter().filter(|app| app.size.is_none()).count();
        let mut parts = vec![
            tr("apps-count", [("n", apps.len().into())], cx).to_string(),
            format::size(total, cx),
        ];
        if unknown > 0 {
            parts.push(tr("apps-unknown-size", [("n", unknown.into())], cx).to_string());
        }
        Some(parts.join(" · ").into())
    }

    fn render_chips(&self, apps: &[InstalledApp], cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let make = |id: SharedString, label: SharedString, count: usize, on: bool, cx: &App| {
            chip(id, label, on, cx).gap(px(6.)).child(
                div()
                    .text_color(muted)
                    .child(format::number(count as u64, cx)),
            )
        };
        let all = make(
            "apps-all".into(),
            t("apps-all", cx),
            apps.len(),
            self.source.is_none(),
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.set_source(None, cx)));
        let sources = counts(apps).into_iter().map(|(source, count)| {
            let on = self.source == Some(source);
            make(source.name().into(), source.name().into(), count, on, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.set_source(Some(source), cx)))
        });
        div()
            .id("apps-sources")
            .role(gpui_kit::Role::Group)
            .aria_label(t("apps-filter", cx))
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(px(8.))
            .child(all)
            .children(sources.collect::<Vec<_>>())
    }

    fn render_body(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let apps_state = &self.state.read(cx).apps;
        // Sin datos se está leyendo, o se leerá enseguida: se pide al entrar en la vista.
        let Some(apps) = apps_state.apps.clone() else {
            return loading(t("apps-loading", cx));
        };
        if apps.is_empty() {
            let empty = EmptyState::new(
                View::Apps.icon(),
                t("apps-none-title", cx),
                t("apps-none", cx),
            )
            .tone(Tone::Neutral);
            return centered(empty).into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(16.))
            .p(px(24.))
            .pb(px(16.))
            .child(self.render_chips(&apps, cx))
            .child(
                card(cx)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(200.))
                    .overflow_hidden()
                    .child(self.render_table(cx)),
            )
            .into_any_element()
    }
}

/// Pantalla de espera con su texto.
fn loading(label: SharedString) -> gpui_kit::AnyElement {
    let loading = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(Spinner::new().small())
        .child(label);
    centered(loading).into_any_element()
}

impl Focusable for AppsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_loading = self.state.read(cx).apps.loading.is_some();
        let apps = self.state.read(cx).apps.apps.clone().unwrap_or_default();
        let maintenance = maintenance::maintenance_button(&apps, cx);
        let search = Input::new(&self.search)
            .small()
            .cleanable(true)
            .prefix(Icon::new(IconName::Search).size(px(14.)))
            .suffix(kbd("Ctrl+F".into(), cx));
        let mut layout = view_layout(t(View::Apps.title_key(), cx), cx)
            .subtitle(self.subtitle(cx))
            .action(div().flex_none().w(px(260.)).child(search));
        if let Some(button) = maintenance {
            layout = layout.action(button);
        }
        let layout = layout
            .action(
                Button::new("reload-apps")
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(t("action-reload", cx))
                    .disabled(is_loading)
                    .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
            )
            .child(self.render_body(cx));
        div()
            .id("apps")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(layout)
    }
}

#[cfg(test)]
mod tests;
