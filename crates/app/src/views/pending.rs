use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, Window};

use super::View;
use crate::i18n::t;
use crate::ui_kit::{view_layout, EmptyState};

/// Vista vacía hasta que su fase la sustituya por la definitiva.
pub struct PendingView {
    view: View,
}

impl PendingView {
    pub fn new(view: View) -> Self {
        Self { view }
    }
}

impl Render for PendingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = t(self.view.title_key(), cx);
        let text = t(&format!("{}-empty", self.view.title_key()), cx);
        view_layout(title, cx)
            .items_center()
            .justify_center()
            .child(EmptyState::new(
                self.view.icon(),
                t("view-pending", cx),
                text,
            ))
    }
}
