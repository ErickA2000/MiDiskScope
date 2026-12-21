use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, point, px, quad, size, transparent_black, App, BorderStyle, Bounds, ContentMask,
    Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Pixels, Point, SharedString, Size,
    StatefulInteractiveElement as _, Styled, TextAlign, TextRun, Window,
};
use midiskscope_scanner::NodeId;

use super::ExploreView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::{text_on, DesignTokens as _};
use crate::widgets::treemap::{self, Cell, CellKind, Rect, HEADER_HEIGHT};

/// Celdas con su texto ya preparado, para no recalcular en cada pintado.
#[derive(Default)]
pub struct TreemapState {
    key: Option<(u64, NodeId, Size<Pixels>)>,
    cells: Rc<Vec<(Cell, Label)>>,
    bounds: Bounds<Pixels>,
    /// Celda bajo el puntero y dónde entró este.
    hovered: Option<(usize, Point<Pixels>)>,
}

#[derive(Clone, Default)]
struct Label {
    name: SharedString,
    size: SharedString,
}

/// Solo se rotula lo que mide más que esto.
const MIN_LABEL: (f32, f32) = (60., 24.);

impl ExploreView {
    /// Recalcula las celdas si cambian los datos, la carpeta o el tamaño.
    fn layout_treemap(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.treemap.bounds = bounds;
        let state = self.state.read(cx);
        let Some(scan) = &state.scan else { return };
        let key = (state.revision(), scan.current, bounds.size);
        if self.treemap.key == Some(key) {
            return;
        }
        let area = Rect::new(
            0.,
            0.,
            bounds.size.width.as_f32(),
            bounds.size.height.as_f32(),
        );
        let tree = scan.tree.read();
        let cells = treemap::layout(&tree, scan.current, area)
            .into_iter()
            .map(|cell| {
                let min_height = match cell.kind {
                    CellKind::Folder => HEADER_HEIGHT - 1.,
                    _ => MIN_LABEL.1,
                };
                if cell.rect.width <= MIN_LABEL.0 || cell.rect.height <= min_height {
                    return (cell, Label::default());
                }
                let name = match (cell.kind, cell.id) {
                    (CellKind::Others(count), _) => {
                        let count = format::number(count as u64, cx);
                        tr("explore-others", [("n", count.into())], cx)
                    }
                    (_, Some(id)) => tree.display_name(id).into(),
                    (_, None) => SharedString::default(),
                };
                // Un nombre de archivo puede llevar saltos de línea.
                let name = name.replace(['\n', '\r'], " ").into();
                let size = format::size(cell.size, cx).into();
                (cell, Label { name, size })
            })
            .collect();
        self.treemap.key = Some(key);
        self.treemap.cells = Rc::new(cells);
        self.treemap.hovered = None;
    }

    fn cell_at(&self, position: Point<Pixels>) -> Option<usize> {
        let local = position - self.treemap.bounds.origin;
        let (x, y) = (local.x.as_f32(), local.y.as_f32());
        self.treemap
            .cells
            .iter()
            .rposition(|(cell, _)| cell.rect.contains(x, y))
    }

    fn treemap_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let cell = self.cell_at(event.position);
        if cell != self.treemap.hovered.map(|(cell, _)| cell) {
            let local = event.position - self.treemap.bounds.origin;
            self.treemap.hovered = cell.map(|cell| (cell, local));
            cx.notify();
        }
    }

    fn treemap_pressed(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus(window, cx);
        let cell = self.cell_at(event.position);
        let Some(id) = cell.and_then(|cell| self.treemap.cells[cell].0.id) else {
            return;
        };
        if event.click_count >= 2 {
            self.enter(id, cx);
        } else {
            self.select(id, cx);
        }
    }

    /// Celda de lo seleccionado o, si es más profundo, la de su ancestro más cercano.
    fn selected_cell(&self, cx: &App) -> Option<usize> {
        let scan = self.state.read(cx).scan.as_ref()?;
        let tree = scan.tree.read();
        let selected = scan.selected;
        let path: Vec<_> = tree
            .ancestors(selected)
            .take_while(|id| *id != scan.current)
            .collect();
        path.iter().find_map(|id| {
            self.treemap
                .cells
                .iter()
                .position(|(cell, _)| cell.id == Some(*id))
        })
    }

    pub(super) fn render_treemap(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.state.read(cx).scan.as_ref().is_some_and(|scan| {
            let tree = scan.tree.read();
            tree.node(scan.current).size == 0 && !scan.is_running()
        });
        let muted = cx.theme().muted_foreground;
        let view = cx.entity();
        let paint_view = view.clone();
        let map = canvas(
            move |bounds, _, cx| view.update(cx, |this, cx| this.layout_treemap(bounds, cx)),
            move |bounds, (), window, cx| {
                let this = paint_view.read(cx);
                let cells = this.treemap.cells.clone();
                let hovered = this.treemap.hovered.map(|(cell, _)| cell);
                let selected = this.selected_cell(cx);
                paint(bounds, &cells, hovered, selected, window, cx);
            },
        )
        .size_full();

        div().size_full().p(px(10.)).child(
            div()
                .id("treemap")
                .role(gpui_kit::Role::Image)
                .aria_label(t("explore-treemap", cx))
                .relative()
                .size_full()
                .on_mouse_move(cx.listener(|this, event, _, cx| this.treemap_moved(event, cx)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event, window, cx| this.treemap_pressed(event, window, cx)),
                )
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if !hovered && this.treemap.hovered.take().is_some() {
                        cx.notify();
                    }
                }))
                .map(|this| {
                    if is_empty {
                        this.flex()
                            .items_center()
                            .justify_center()
                            .text_color(muted)
                            .child(t("explore-empty-folder", cx))
                    } else {
                        this.child(map)
                    }
                })
                .children(self.render_tooltip(cx)),
        )
    }

    fn render_tooltip(&self, cx: &App) -> Option<impl IntoElement> {
        let (index, position) = self.treemap.hovered?;
        let (cell, label) = self.treemap.cells.get(index)?;
        let scan = self.state.read(cx).scan.as_ref()?;
        let tree = scan.tree.read();
        let total = tree.node(NodeId::ROOT).size;
        let title = match cell.id {
            Some(id) => tree.path(id).display().to_string(),
            None => label.name.to_string(),
        };
        let parent_id = cell
            .id
            .and_then(|id| tree.node(id).parent())
            .unwrap_or(scan.current);
        let parent = tree.node(parent_id);
        let share = tr(
            "explore-share",
            [
                (
                    "parent",
                    format::percent(format::fraction(cell.size, parent.size)).into(),
                ),
                ("name", tree.display_name(parent_id).into()),
                (
                    "total",
                    format::percent(format::fraction(cell.size, total)).into(),
                ),
            ],
            cx,
        );
        let theme = cx.theme();
        let area = self.treemap.bounds.size;
        const WIDTH: f32 = 300.;
        const GAP: f32 = 14.;
        let x = position.x.min(area.width - px(WIDTH + GAP)).max(px(0.));
        let is_low = position.y > area.height * 0.6;
        Some(
            div()
                .absolute()
                .left(x + px(GAP))
                .map(|this| {
                    if is_low {
                        this.bottom(area.height - position.y + px(GAP))
                    } else {
                        this.top(position.y + px(GAP))
                    }
                })
                .max_w(px(WIDTH))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.window_border)
                .bg(theme.popover)
                .shadow_md()
                .text_size(px(12.))
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(11.))
                        .text_color(theme.text_secondary())
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(6.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format::size(cell.size, cx)),
                        )
                        .child(share),
                ),
        )
    }
}

fn paint(
    bounds: Bounds<Pixels>,
    cells: &[(Cell, Label)],
    hovered: Option<usize>,
    selected: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let cell_bounds = |cell: &Cell| Bounds {
        origin: bounds.origin + point(px(cell.rect.x), px(cell.rect.y)),
        size: size(px(cell.rect.width), px(cell.rect.height)),
    };
    let outline = |bounds, width: f32, color: Hsla| {
        quad(
            bounds,
            px(3.),
            transparent_black(),
            px(width),
            color,
            BorderStyle::Solid,
        )
    };
    let theme = cx.theme();
    let (surface, foreground, accent) = (theme.surface_hover(), theme.foreground, theme.ring);
    let colors: Vec<_> = cells
        .iter()
        .map(|(cell, _)| match cell.kind {
            CellKind::Folder => (surface, foreground),
            CellKind::Leaf(category) => {
                let color = theme.category(category);
                (color, text_on(color))
            }
            CellKind::Others(_) => (theme.track(), foreground),
        })
        .collect();

    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for ((cell, label), (background, text)) in cells.iter().zip(colors) {
            let mut area = cell_bounds(cell);
            // Separación entre celdas, sin hacer desaparecer las más pequeñas.
            area.size.width = (area.size.width - px(1.)).max(px(1.));
            area.size.height = (area.size.height - px(1.)).max(px(1.));
            window.paint_quad(quad(
                area,
                px(2.),
                background,
                px(0.),
                transparent_black(),
                BorderStyle::Solid,
            ));
            if !label.name.is_empty() {
                paint_label(area, cell, label, text, window, cx);
            }
        }
        if let Some((cell, _)) = hovered.and_then(|index| cells.get(index)) {
            window.paint_quad(outline(cell_bounds(cell), 1.5, accent));
        }
        if let Some((cell, _)) = selected.and_then(|index| cells.get(index)) {
            window.paint_quad(outline(cell_bounds(cell), 2., foreground));
        }
    });
}

fn paint_label(
    area: Bounds<Pixels>,
    cell: &Cell,
    label: &Label,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    const LINE: f32 = 14.;
    let mut line = |text: SharedString, weight, y: f32, window: &mut Window| {
        let mut font = window.text_style().font();
        font.weight = weight;
        let run = TextRun {
            len: text.len(),
            font,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window.text_system().shape_line(text, px(11.), &[run], None);
        let origin = area.origin + point(px(5.), px(y));
        // Sin texto la celda sigue siendo útil: un fallo al pintarlo no importa.
        let _ = shaped.paint(origin, px(LINE), TextAlign::Left, None, window, cx);
    };
    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
        if cell.kind == CellKind::Folder {
            let text = format!("{} · {}", label.name, label.size).into();
            line(text, FontWeight::SEMIBOLD, 3., window);
            return;
        }
        line(label.name.clone(), FontWeight::SEMIBOLD, 4., window);
        if area.size.height > px(4. + 2. * LINE) {
            line(label.size.clone(), FontWeight::NORMAL, 4. + LINE, window);
        }
    });
}
