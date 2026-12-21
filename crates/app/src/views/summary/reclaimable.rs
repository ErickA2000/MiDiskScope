//! Tarjeta «Recuperable»: lo que se puede limpiar del sistema, Docker y Node.

use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    StatefulInteractiveElement as _, Styled,
};

use super::SummaryView;
use crate::format;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{card, card_header};
use crate::views::View;

impl SummaryView {
    pub(super) fn render_reclaimable(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let clean = &state.clean;
        let system_size = clean.total_size().map(|size| format::size(size, cx));
        let docker_size = (state.docker.snapshot.as_ref())
            .filter(|_| state.docker.is_available())
            .map(|snapshot| format::size(snapshot.totals.reclaimable(), cx));
        let is_calculating = clean.analyzing.is_some();
        let is_docker_loading = state.docker.loading.is_some();
        let node_size = (state.node.reclaimable()).map(|size| format::size(size, cx));
        let is_node_loading = state.node.is_busy() && node_size.is_none();
        let rows = [
            ("summary-reclaim-system", View::Clean),
            ("summary-reclaim-docker", View::Docker),
            ("summary-reclaim-node", View::Node),
        ]
        .map(|(key, view)| {
            let hover = cx.theme().surface_hover();
            let ring = cx.theme().ring;
            div()
                .id(key)
                .role(gpui_kit::Role::Link)
                .aria_label(t(key, cx))
                .tab_index(0)
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(34.))
                .px(px(8.))
                .rounded(px(4.))
                .border_1()
                .border_color(cx.theme().transparent)
                .cursor_pointer()
                .hover(|style| style.bg(hover))
                .focus_visible(|style| style.border_color(ring))
                .on_click(cx.listener(move |this, _, _, cx| this.navigate(view, cx)))
                .child(div().flex_1().truncate().child(t(key, cx)))
                .map(|this| {
                    let (is_loading, size) = match view {
                        View::Clean => (is_calculating, &system_size),
                        View::Docker => (is_docker_loading, &docker_size),
                        View::Node => (is_node_loading, &node_size),
                        _ => (false, &None),
                    };
                    match size {
                        _ if is_loading => this.child(Spinner::new().xsmall()),
                        Some(size) => {
                            this.child(div().font_weight(FontWeight::SEMIBOLD).child(size.clone()))
                        }
                        None => {
                            this.child(div().text_color(cx.theme().muted_foreground).child("—"))
                        }
                    }
                })
                .child(
                    Icon::new(IconName::ChevronRight)
                        .size(px(14.))
                        .text_color(cx.theme().muted_foreground),
                )
        });
        let hint = (system_size.is_none() && !is_calculating).then(|| {
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(t("summary-reclaim-hint", cx))
                .into_any_element()
        });
        card(cx)
            .col_span(2)
            .min_w_0()
            .child(card_header(t("summary-reclaimable", cx), hint, cx))
            .child(div().px(px(8.)).py(px(6.)).children(rows))
    }
}
