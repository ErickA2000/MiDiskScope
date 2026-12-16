//! Pestaña «Filtrar» de Explorar (MEJORAS E5): archivos por categoría, extensión, antigüedad
//! y tamaño mínimo, sobre el árbol ya escaneado.

use chrono::Local;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    div, px, App, AppContext as _, Context, IntoElement, ParentElement, SharedString, Styled, Task,
    WeakEntity,
};
use midiskscope_core::Category;
use midiskscope_scanner::{FileFilter, Filtered};

use super::ExploreView;
use crate::format;
use crate::i18n::{t, tr};

const MIB: u64 = 1024 * 1024;
/// Antigüedades que se ofrecen, en días.
pub const AGES: [Option<u32>; 5] = [None, Some(30), Some(90), Some(365), Some(730)];
/// Tamaños mínimos que se ofrecen.
pub const SIZES: [u64; 5] = [0, 10 * MIB, 100 * MIB, 1024 * MIB, 10 * 1024 * MIB];
/// Extensiones que se ofrecen: las que más ocupan.
const MAX_EXTENSIONS: usize = 30;

#[derive(Default)]
pub struct FilterTab {
    pub filter: FileFilter,
    /// `None` mientras se calcula o si los datos cambiaron.
    pub result: Option<Filtered>,
    task: Option<Task<()>>,
}

/// «> 1 año», «> 30 días» o «cualquiera».
pub fn age_label(days: Option<u32>, cx: &App) -> SharedString {
    match days {
        None => t("filter-any", cx),
        Some(days) if days % 365 == 0 => tr("filter-years", [("n", (days / 365).into())], cx),
        Some(days) => tr("filter-days", [("n", days.into())], cx),
    }
}

pub fn size_label(bytes: u64, cx: &App) -> SharedString {
    if bytes == 0 {
        t("filter-any", cx)
    } else {
        format!("≥ {}", format::size(bytes, cx)).into()
    }
}

impl ExploreView {
    /// Vuelve a calcular los resultados en segundo plano.
    pub(super) fn refresh_filter(&mut self, cx: &mut Context<Self>) {
        self.filter.result = None;
        let Some(tree) = self.state.read(cx).scan.as_ref().map(|s| s.tree.clone()) else {
            self.filter.task = None;
            return;
        };
        let filter = self.filter.filter.clone();
        let revision = self.seen_revision;
        let work = cx.background_spawn({
            let filter = filter.clone();
            async move { filter.apply(&tree.read(), Local::now().timestamp()) }
        });
        self.filter.task = Some(cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                // Si cambió el filtro o los datos, ya hay otro cálculo en marcha.
                if this.seen_revision == revision && this.filter.filter == filter {
                    this.filter.result = Some(result);
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn change_filter(&mut self, change: impl FnOnce(&mut FileFilter), cx: &mut Context<Self>) {
        change(&mut self.filter.filter);
        self.refresh_filter(cx);
    }

    /// Los cuatro desplegables, «Quitar filtros» si hay alguno y el resumen.
    pub(super) fn render_filter_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let filter = &self.filter.filter;
        let this = cx.entity().downgrade();
        let item = move |label: SharedString, change: Box<dyn Fn(&mut FileFilter)>| {
            let this = this.clone();
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                let _ = this.update(cx, |this, cx| this.change_filter(&change, cx));
            })
        };
        let category = filter
            .category
            .map_or_else(|| t("filter-all", cx), |c| format::category(c, cx));
        let category = Button::new("filter-category")
            .xsmall()
            .outline()
            .label(tr(
                "filter-category",
                [("value", category.to_string().into())],
                cx,
            ))
            .dropdown_menu({
                let item = item.clone();
                move |mut menu, _, cx| {
                    menu = menu.item(item(t("filter-all", cx), Box::new(|f| f.category = None)));
                    for category in Category::ALL {
                        let label = format::category(category, cx);
                        menu =
                            menu.item(item(label, Box::new(move |f| f.category = Some(category))));
                    }
                    menu
                }
            });
        let extensions: Vec<String> = self
            .state
            .read(cx)
            .scan
            .as_ref()
            .map(|scan| scan.insights.extensions.iter().take(MAX_EXTENSIONS))
            .into_iter()
            .flatten()
            .map(|total| total.extension.clone())
            .collect();
        let extension = filter
            .extension
            .as_ref()
            .map_or_else(|| t("filter-all", cx), |e| format!(".{e}").into());
        let extension = Button::new("filter-extension")
            .xsmall()
            .outline()
            .label(tr(
                "filter-extension",
                [("value", extension.to_string().into())],
                cx,
            ))
            .dropdown_menu({
                let item = item.clone();
                move |mut menu, _, cx| {
                    menu = menu.item(item(t("filter-all", cx), Box::new(|f| f.extension = None)));
                    for extension in &extensions {
                        let (label, value) = (format!(".{extension}"), extension.clone());
                        let change = move |f: &mut FileFilter| f.extension = Some(value.clone());
                        menu = menu.item(item(label.into(), Box::new(change)));
                    }
                    menu
                }
            });
        let age = Button::new("filter-age")
            .xsmall()
            .outline()
            .label(tr(
                "filter-age",
                [(
                    "value",
                    age_label(filter.older_than_days, cx).to_string().into(),
                )],
                cx,
            ))
            .dropdown_menu({
                let item = item.clone();
                move |mut menu, _, cx| {
                    for days in AGES {
                        let change = move |f: &mut FileFilter| f.older_than_days = days;
                        menu = menu.item(item(age_label(days, cx), Box::new(change)));
                    }
                    menu
                }
            });
        let size = Button::new("filter-size")
            .xsmall()
            .outline()
            .label(tr(
                "filter-size",
                [("value", size_label(filter.min_size, cx).to_string().into())],
                cx,
            ))
            .dropdown_menu(move |mut menu, _, cx| {
                for bytes in SIZES {
                    let change = move |f: &mut FileFilter| f.min_size = bytes;
                    menu = menu.item(item(size_label(bytes, cx), Box::new(change)));
                }
                menu
            });
        let clear = (!filter.is_empty()).then(|| {
            Button::new("filter-clear")
                .xsmall()
                .ghost()
                .label(t("filter-clear", cx))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.change_filter(|f| *f = FileFilter::default(), cx)
                }))
        });
        let summary = self.filter.result.as_ref().map(|result| {
            tr(
                "filter-summary",
                [
                    ("n", format::number(result.count, cx).into()),
                    ("size", format::size(result.size, cx).into()),
                ],
                cx,
            )
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .px(px(16.))
            .pt(px(6.))
            .pb(px(2.))
            .text_size(px(12.))
            .child(category)
            .child(extension)
            .child(age)
            .child(size)
            .children(clear)
            .child(div().flex_1())
            .children(summary.map(|text| div().text_color(cx.theme().muted_foreground).child(text)))
    }
}

#[cfg(test)]
mod tests;
