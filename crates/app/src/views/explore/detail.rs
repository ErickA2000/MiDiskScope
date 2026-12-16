use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::{
    div, px, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement as _, Styled,
};
use midiskscope_scanner::{relative_path, NodeId, Snapshot};

use super::ExploreView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::swatch;
use crate::views::tooltip;

impl ExploreView {
    pub(super) fn render_detail(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let state = self.state.read(cx);
        let can_delete = state.can_delete();
        let scan = state.scan.as_ref()?;
        let id = scan.selected;
        let can_rescan = state.can_rescan_folder(id);
        let tree = scan.tree.read();
        let node = tree.node(id);
        let name: SharedString = tree.display_name(id).into();
        let path = tree.path(id).display().to_string();
        let parent_size = node.parent().map_or(node.size, |p| tree.node(p).size);
        let (size, disk, files) = (node.size, node.disk, node.files);
        let (modified, category) = (node.modified, node.category);
        // Antes: tamaño en el escaneo anterior, si se guardó esta carpeta.
        let history = scan
            .history
            .as_ref()
            .filter(|_| node.is_dir())
            .map(|history| {
                let relative = relative_path(&tree, id);
                (
                    history.previous.size_of(&relative),
                    history.previous.taken_at,
                )
            });
        drop(tree);

        let theme = cx.theme();
        let field = |key: &'static str, value: SharedString, hint: Option<SharedString>| {
            let value = div()
                .id(key)
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .child(value);
            div()
                .flex()
                .gap(px(12.))
                .child(div().text_color(theme.muted_foreground).child(t(key, cx)))
                .child(match hint {
                    Some(hint) => value.tooltip(tooltip(hint)),
                    None => value,
                })
        };
        let fields = [
            field(
                "col-size",
                format::size(size, cx).into(),
                Some(format::exact_size(size, cx)),
            )
            .font_weight(FontWeight::SEMIBOLD),
            field(
                "col-disk",
                format::size(disk, cx).into(),
                Some(format::exact_size(disk, cx)),
            ),
            field(
                "col-parent",
                format::percent(format::fraction(size, parent_size)).into(),
                None,
            ),
            field("col-files", format::number(files.into(), cx).into(), None),
            field(
                "col-modified",
                format::relative_date(modified, cx),
                Some(format::exact_date(modified, cx)),
            ),
            field("col-category", format::category(category, cx), None),
        ];
        let change = history.map(|(before, taken_at)| {
            let date = format::exact_date(taken_at, cx);
            match before {
                Some(before) => field(
                    "col-change",
                    format::size_delta(size as i64 - before as i64, cx).into(),
                    Some(tr(
                        "history-before",
                        [
                            ("size", format::size(before, cx).into()),
                            ("date", date.to_string().into()),
                        ],
                        cx,
                    )),
                ),
                None => field(
                    "col-change",
                    "—".into(),
                    Some(tr(
                        "history-before-small",
                        [
                            ("size", format::size(Snapshot::MIN_SIZE, cx).into()),
                            ("date", date.to_string().into()),
                        ],
                        cx,
                    )),
                ),
            }
        });
        let blocked = if id == NodeId::ROOT {
            Some("explore-root")
        } else if self.selected_protected {
            Some("explore-protected")
        } else if !can_delete {
            Some("explore-busy")
        } else {
            None
        };
        let is_dir = {
            let tree = scan.tree.read();
            tree.node(id).is_dir()
        };
        let rescan = is_dir.then(|| {
            let button = Button::new("rescan-folder")
                .small()
                .icon(IconName::RefreshCw)
                .label(t("action-rescan-folder", cx))
                .on_click(cx.listener(|this, _, _, cx| this.rescan_selected(cx)));
            if can_rescan {
                button
            } else {
                button
                    .disabled(true)
                    .tooltip(t("explore-rescan-blocked", cx))
            }
        });
        let trash = Button::new("trash")
            .small()
            .icon(IconName::Trash)
            .label(t("action-trash", cx))
            .on_click(cx.listener(|this, _, window, cx| this.move_to_trash(window, cx)));
        let trash = match blocked {
            Some(key) => trash.disabled(true).tooltip(t(key, cx)),
            None => trash.text_color(theme.error_text()),
        };

        Some(
            div()
                .id("detail")
                .aria_label(t("explore-detail", cx))
                .flex()
                .flex_col()
                .size_full()
                .gap(px(14.))
                .p(px(16.))
                .overflow_y_scroll()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(swatch(theme.category(category)))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name),
                        ),
                )
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(11.))
                        .text_color(theme.text_secondary())
                        .child(path),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .children(fields)
                        .children(change),
                )
                .child(div().flex_none().h(px(1.)).bg(theme.border))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            Button::new("reveal")
                                .small()
                                .icon(IconName::ExternalLink)
                                .label(t("action-reveal", cx))
                                .on_click(cx.listener(|this, _, _, cx| this.reveal(cx))),
                        )
                        .child(
                            Button::new("copy-path")
                                .small()
                                .icon(IconName::Copy)
                                .label(t("action-copy-path", cx))
                                .tooltip("Ctrl+C")
                                .on_click(cx.listener(|this, _, _, cx| this.copy_path(cx))),
                        )
                        .children(rescan)
                        .child(trash),
                ),
        )
    }
}
