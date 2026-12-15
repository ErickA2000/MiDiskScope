//! Vista Resumen (DISENO.md §4.1).

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement as _, Styled, Subscription, Window,
};
use midiskscope_core::Category;
use midiskscope_scanner::{Drive, NodeId};

use super::scan_controls::{centered, rescan_button, scan_menu, start_scan, start_screen};
use super::View;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::{AppState, Scan, ScanStatus, StateEvent};
use crate::theme::DesignTokens as _;
use crate::ui_kit::{
    card, card_header, section_title, swatch, usage_color, view_layout, StackedBar, UsageBar,
};

const LARGEST: usize = 20;

pub struct SummaryView {
    state: Entity<AppState>,
    _observe: Subscription,
}

impl SummaryView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _observe: observe,
        }
    }

    fn navigate(&self, view: View, cx: &mut Context<Self>) {
        self.state
            .update(cx, |_, cx| cx.emit(StateEvent::Navigate(view)));
    }

    fn subtitle(&self, cx: &Context<Self>) -> Option<SharedString> {
        let state = self.state.read(cx);
        let scan = state.scan.as_ref()?;
        let root = scan.root.display().to_string();
        match &scan.status {
            ScanStatus::Running => Some(tr("scan-running", [("path", root.into())], cx)),
            ScanStatus::Failed(_) => None,
            status => {
                // Se lee del árbol y no del progreso para reflejar los borrados.
                let tree = scan.tree.read();
                let node = tree.node(NodeId::ROOT);
                let summary = tr(
                    "scan-summary",
                    [
                        ("path", root.into()),
                        ("size", format::size(node.size, cx).into()),
                        ("files", format::number(node.files.into(), cx).into()),
                    ],
                    cx,
                );
                let when = if *status == ScanStatus::Cancelled {
                    t("scan-cancelled", cx)
                } else {
                    let date = format::date_time(scan.finished_at?, cx).to_string();
                    tr("scan-last", [("date", date.into())], cx)
                };
                Some(format!("{when} · {summary}").into())
            }
        }
    }

    fn render_drives(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let drives = self.state.read(cx).drives.clone();
        let content = match drives {
            None => div()
                .text_color(cx.theme().muted_foreground)
                .child(t("drives-loading", cx)),
            Some(drives) if drives.is_empty() => div()
                .text_color(cx.theme().muted_foreground)
                .child(t("drives-none", cx)),
            Some(drives) => div().grid().grid_cols(3).gap(px(16.)).children(
                drives
                    .into_iter()
                    .enumerate()
                    .map(|(index, drive)| self.render_drive(index, drive, cx).into_any_element())
                    .collect::<Vec<_>>(),
            ),
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .child(section_title(t("drives-title", cx), cx))
            .child(content)
    }

    fn render_drive(&self, index: usize, drive: Drive, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let percent = drive.used_percent();
        let color = usage_color(percent, cx);
        let icon = if drive.removable {
            IconName::Usb
        } else {
            IconName::HardDrive
        };
        let mount_point = drive.mount_point.display().to_string();
        let name = if drive.name.is_empty() {
            mount_point.clone()
        } else {
            drive.name.clone()
        };
        let used = tr(
            "drive-used",
            [
                ("used", format::size(drive.used(), cx).into()),
                ("total", format::size(drive.total, cx).into()),
            ],
            cx,
        );
        let state = self.state.clone();
        let path = drive.mount_point.clone();
        card(cx)
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(16.))
            .py(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(32.))
                            .rounded(px(6.))
                            .bg(theme.accent_subtle())
                            .text_color(theme.accent_text())
                            .child(Icon::new(icon).size(px(16.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{mount_point} · {}", drive.file_system)),
                            ),
                    )
                    .child(
                        Button::new(("scan-drive", index))
                            .small()
                            .label(t("action-scan", cx))
                            .on_click(move |_, _, cx| start_scan(&state, path.clone(), cx)),
                    ),
            )
            .child(UsageBar::new(percent / 100., color).height(px(8.)))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(12.))
                    .child(used)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color)
                            .child(format::percent(percent / 100.)),
                    ),
            )
    }

    fn render_categories(&self, scan: &Scan, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tree = scan.tree.read();
        let total = tree.node(NodeId::ROOT).size;
        let mut categories = Category::ALL.map(|c| (c, tree.category(c).size));
        categories.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
        let segments = categories
            .iter()
            .filter(|(_, size)| *size > 0)
            .map(|(c, size)| (format::fraction(*size, total), theme.category(*c)))
            .collect();
        let legend = categories.map(|(category, size)| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(20.))
                .child(swatch(theme.category(category)))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(format::category(category, cx)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format::size(size, cx)),
                )
                .child(
                    div()
                        .w(px(36.))
                        .text_right()
                        .text_color(theme.muted_foreground)
                        .child(format::percent(format::fraction(size, total))),
                )
        });
        let trailing = div()
            .truncate()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(format::size(total, cx));
        card(cx)
            .col_span(3)
            .min_w_0()
            .child(card_header(
                t("summary-categories", cx),
                Some(trailing.into_any_element()),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(16.))
                    .child(StackedBar(segments))
                    .child(
                        div()
                            .grid()
                            .grid_cols(2)
                            .gap_x(px(32.))
                            .gap_y(px(4.))
                            .text_size(px(12.))
                            .children(legend),
                    ),
            )
    }

    fn render_reclaimable(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let clean = &state.clean;
        let system_size = clean.total_size().map(|size| format::size(size, cx));
        let docker_size = (state.docker.snapshot.as_ref())
            .filter(|_| state.docker.is_available())
            .map(|snapshot| format::size(snapshot.totals.reclaimable(), cx));
        let is_calculating = clean.analyzing.is_some();
        let is_docker_loading = state.docker.loading.is_some();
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

    fn render_largest(&self, scan: &Scan, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let home = &self.state.read(cx).home;
        let tree = scan.tree.read();
        let widths = [px(90.), px(130.), px(120.)];
        let header = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(32.))
            .px(px(16.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .child(div().flex_1().min_w_0().child(t("col-name", cx)))
            .child(div().flex_1().min_w_0().child(t("col-path", cx)))
            .child(div().w(widths[0]).text_right().child(t("col-size", cx)))
            .child(div().w(widths[1]).child(t("col-category", cx)))
            .child(div().w(widths[2]).child(t("col-modified", cx)));
        let rows: Vec<_> = scan
            .insights
            .largest
            .iter()
            .take(LARGEST)
            .enumerate()
            .map(|(index, id)| {
                let id = *id;
                let node = tree.node(id);
                let path = tree.path(id);
                let folder = path.parent().unwrap_or(&path);
                let (size, modified) = (node.size, node.modified);
                let hover = theme.surface_hover();
                let ring = theme.ring;
                let label: SharedString = tree.display_name(id).into();
                div()
                    .id(("largest", index))
                    .role(gpui_kit::Role::Link)
                    .aria_label(label.clone())
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(34.))
                    .px(px(16.))
                    .border_t_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .hover(|style| style.bg(hover))
                    .focus_visible(|style| style.border_color(ring))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.update(cx, |state, cx| state.select(id, cx));
                        this.navigate(View::Explore, cx);
                    }))
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .font_family(theme.mono_font_family.clone())
                            .text_color(theme.muted_foreground)
                            .child(format::path(folder, home)),
                    )
                    .child(
                        div()
                            .id("size")
                            .w(widths[0])
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .tooltip(super::tooltip(format::exact_size(size, cx)))
                            .child(format::size(size, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .w(widths[1])
                            .child(swatch(theme.category(node.category)))
                            .child(format::category(node.category, cx)),
                    )
                    .child(
                        div()
                            .id("modified")
                            .w(widths[2])
                            .text_color(theme.text_secondary())
                            .tooltip(super::tooltip(format::exact_date(modified, cx)))
                            .child(format::relative_date(modified, cx)),
                    )
            })
            .collect();
        let is_empty = rows.is_empty();
        let trailing = Button::new("see-explore")
            .ghost()
            .small()
            .label(t("action-see-explore", cx))
            .on_click(cx.listener(|this, _, _, cx| this.navigate(View::Explore, cx)));
        card(cx)
            .flex_none()
            .child(card_header(
                t("summary-largest", cx),
                Some(trailing.into_any_element()),
                cx,
            ))
            .map(|this| {
                if is_empty {
                    this.child(div().p(px(16.)).text_color(theme.muted_foreground).child(t(
                        if scan.is_running() {
                            "tab-waiting"
                        } else {
                            "summary-no-files"
                        },
                        cx,
                    )))
                } else {
                    this.child(header).children(rows)
                }
            })
    }
}

impl Render for SummaryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drives = self.render_drives(cx).into_any_element();
        let reclaimable = self.render_reclaimable(cx).into_any_element();
        let scan = self.state.read(cx).scan.as_ref();
        let scan = scan.filter(|scan| !matches!(scan.status, ScanStatus::Failed(_)));
        let (data, is_idle) = match scan {
            Some(scan) => (
                Some((
                    self.render_categories(scan, cx).into_any_element(),
                    self.render_largest(scan, cx).into_any_element(),
                )),
                !scan.is_running(),
            ),
            None => (None, false),
        };
        view_layout(t(View::Summary.title_key(), cx), cx)
            .subtitle(self.subtitle(cx))
            .when(is_idle, |this| {
                this.action(scan_menu(&self.state, cx))
                    .action(rescan_button(&self.state, cx))
            })
            .child(
                div()
                    .id("summary")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(16.))
                    .p(px(24.))
                    .overflow_y_scroll()
                    .child(drives)
                    .map(|this| match data {
                        None => {
                            this.child(centered(start_screen(&self.state, "empty-summary", cx)))
                        }
                        Some((categories, largest)) => this
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(5)
                                    .flex_none()
                                    .gap(px(16.))
                                    .child(categories)
                                    .child(reclaimable),
                            )
                            .child(largest),
                    }),
            )
    }
}
