//! Tarjetas de la caché de npm, el store de pnpm y los globales de cada uno.

use std::path::Path;

use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use midiskscope_node::{Tool, ToolKind};

use super::NodeView;
use crate::format;
use crate::i18n::{t, tr};
use crate::ui_kit::card;
use crate::views::confirm_node::confirm_node_cache;

/// Lo que muestra una tarjeta.
enum Value {
    /// Aún sin leer.
    Loading,
    Ready {
        value: SharedString,
        detail: SharedString,
        /// La ruta va en monoespaciada.
        is_path: bool,
    },
}

impl NodeView {
    /// Tarjetas de caché y globales de npm y pnpm. Una vez leídas las herramientas, solo las
    /// de las que están instaladas (MEJORAS C3); sin ninguna, `None`.
    pub(super) fn render_cards(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let state = self.state.read(cx);
        let home = state.home.clone();
        let tools = state.node.tools.clone();
        let is_loading = tools.is_none();
        let tool = |kind| tools.as_ref().and_then(|tools| tools.get(kind).cloned());
        let cards: Vec<_> = Self::CARDS
            .into_iter()
            .filter_map(|(kind, is_cache, key)| {
                let value = match tool(kind) {
                    _ if is_loading => Value::Loading,
                    None => return None,
                    Some(tool) if is_cache => cache_value(&tool, &home, cx),
                    Some(tool) => globals_value(&tool, cx),
                };
                let action = is_cache.then(|| self.clean_button(kind, cx));
                Some(stat_card(t(key, cx), value, action, cx))
            })
            .collect();
        (!cards.is_empty()).then(|| {
            div()
                .grid()
                .grid_cols(4)
                .gap(px(16.))
                .flex_none()
                .children(cards)
        })
    }

    /// Herramienta, si es la tarjeta de su caché, y clave del título.
    pub(super) const CARDS: [(ToolKind, bool, &str); 4] = [
        (ToolKind::Npm, true, "node-npm-cache"),
        (ToolKind::Pnpm, true, "node-pnpm-store"),
        (ToolKind::Npm, false, "node-npm-globals"),
        (ToolKind::Pnpm, false, "node-pnpm-globals"),
    ];

    /// Claves de las tarjetas que se pintan ahora.
    #[cfg(test)]
    pub(super) fn card_keys(&self, cx: &App) -> Vec<&'static str> {
        let tools = self.state.read(cx).node.tools.clone();
        Self::CARDS
            .into_iter()
            .filter(|(kind, _, _)| {
                tools
                    .as_ref()
                    .is_none_or(|tools| tools.get(*kind).is_some())
            })
            .map(|(_, _, key)| key)
            .collect()
    }

    /// «Limpiar» o «Prune»: pide confirmación antes de ejecutar el comando oficial.
    fn clean_button(&self, kind: ToolKind, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let node = &state.node;
        let has_cache = (node.tools.as_ref())
            .and_then(|tools| tools.get(kind)?.cache.as_ref())
            .is_some();
        let (id, key) = match kind {
            ToolKind::Npm => ("clean-npm-cache", "node-clean-npm"),
            ToolKind::Pnpm => ("prune-pnpm-store", "node-prune-pnpm"),
        };
        let can_clean = state.can_clean_node_cache();
        let is_cleaning = node.cleaning == Some(kind);
        let entity = self.state.clone();
        Button::new(id)
            .small()
            .label(t(key, cx))
            .loading(is_cleaning)
            .disabled(!has_cache || !can_clean)
            .on_click(move |_, window, cx| confirm_node_cache(entity.clone(), kind, window, cx))
            .into_any_element()
    }
}

fn cache_value(tool: &Tool, home: &Path, cx: &App) -> Value {
    match &tool.cache {
        Some(cache) => Value::Ready {
            value: format::size(cache.size, cx).into(),
            detail: format::path(&cache.path, home).into(),
            is_path: true,
        },
        None => Value::Ready {
            value: "—".into(),
            detail: t("node-cache-unknown", cx),
            is_path: false,
        },
    }
}

fn globals_value(tool: &Tool, cx: &App) -> Value {
    Value::Ready {
        value: tr("node-packages", [("n", tool.globals.len().into())], cx),
        detail: format::size(tool.globals_size(), cx).into(),
        is_path: false,
    }
}

fn stat_card(
    label: SharedString,
    value: Value,
    action: Option<AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let (value, detail, is_path) = match value {
        Value::Loading => (
            div()
                .flex()
                .items_center()
                .h(px(26.))
                .child(Spinner::new().small())
                .into_any_element(),
            None,
            false,
        ),
        Value::Ready {
            value,
            detail,
            is_path,
        } => (
            div()
                .text_size(px(20.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(value)
                .into_any_element(),
            Some(detail),
            is_path,
        ),
    };
    card(cx)
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(16.))
        .py(px(12.))
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(value)
                .when_some(detail, |this, detail| {
                    this.child(
                        div()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .map(|this| {
                                if is_path {
                                    this.font_family(theme.mono_font_family.clone())
                                        .text_size(px(11.))
                                } else {
                                    this.text_size(px(12.))
                                }
                            })
                            .child(detail),
                    )
                }),
        )
        .children(action)
}
