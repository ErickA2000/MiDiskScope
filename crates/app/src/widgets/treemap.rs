//! Geometría del treemap (PLANIFICACION.md §3.5). El pintado está en `views::explore`.

use midiskscope_core::Category;
use midiskscope_scanner::{NodeId, Tree};

/// Rectángulos como máximo por nivel mostrado.
const MAX_CELLS: usize = 2000;
/// Por debajo de esta área (px²) un elemento se agrupa en «Otros».
const MIN_AREA: f64 = 16.;
/// Una carpeta muestra su contenido a partir de este tamaño.
const MIN_FOLDER: (f32, f32) = (70., 48.);
pub const HEADER_HEIGHT: f32 = 20.;
const PADDING: f32 = 2.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn area(&self) -> f64 {
        f64::from(self.width) * f64::from(self.height)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// Reparte `area` en rectángulos proporcionales a `values` y lo más cuadrados posible
/// (Bruls, Huizing y van Wijk). `values` va de mayor a menor; desde el primero no positivo o no finito quedan vacíos.
pub fn squarify(values: &[f64], area: Rect) -> Vec<Rect> {
    let mut result = vec![Rect::default(); values.len()];
    let count = values
        .iter()
        .take_while(|value| value.is_finite() && **value > 0.)
        .count();
    let total: f64 = values[..count].iter().sum();
    if total <= 0. || area.width <= 0. || area.height <= 0. {
        return result;
    }
    let scale = area.area() / total;
    let (mut x, mut y) = (f64::from(area.x), f64::from(area.y));
    let (mut width, mut height) = (f64::from(area.width), f64::from(area.height));

    let mut start = 0;
    while start < count {
        let side = width.min(height);
        let largest = values[start] * scale;
        let mut end = start + 1;
        let mut sum = largest;
        let mut worst = aspect(largest, largest, sum, side);
        while end < count {
            let next = values[end] * scale;
            let candidate = aspect(largest, next, sum + next, side);
            if candidate > worst {
                break;
            }
            worst = candidate;
            sum += next;
            end += 1;
        }

        let is_column = width >= height;
        let thickness = if side > 0. { sum / side } else { 0. };
        let mut offset = 0.;
        for index in start..end {
            let length = if thickness > 0. {
                values[index] * scale / thickness
            } else {
                0.
            };
            let rect = if is_column {
                (x, y + offset, thickness, length)
            } else {
                (x + offset, y, length, thickness)
            };
            result[index] = Rect::new(rect.0 as f32, rect.1 as f32, rect.2 as f32, rect.3 as f32);
            offset += length;
        }
        if is_column {
            x += thickness;
            width = (width - thickness).max(0.);
        } else {
            y += thickness;
            height = (height - thickness).max(0.);
        }
        start = end;
    }
    result
}

/// Peor proporción de una fila con el mayor y el menor de sus elementos.
fn aspect(largest: f64, smallest: f64, sum: f64, side: f64) -> f64 {
    let (side, sum) = (side * side, sum * sum);
    (side * largest / sum).max(sum / (side * smallest))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// Carpeta con su contenido dibujado encima: solo se ve el título.
    Folder,
    Leaf(Category),
    /// Elementos demasiado pequeños, agrupados.
    Others(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub rect: Rect,
    pub kind: CellKind,
    /// `None` en «Otros».
    pub id: Option<NodeId>,
    pub size: u64,
}

/// Celdas de la carpeta `folder`: sus hijos y, si caben, los hijos de estos.
/// Las de dentro van después de la que las contiene.
pub fn layout(tree: &Tree, folder: NodeId, area: Rect) -> Vec<Cell> {
    let mut cells = Vec::new();
    for cell in level(tree, folder, area, MAX_CELLS / 4) {
        let inner = Rect::new(
            cell.rect.x + PADDING,
            cell.rect.y + HEADER_HEIGHT,
            cell.rect.width - 2. * PADDING,
            cell.rect.height - HEADER_HEIGHT - PADDING,
        );
        let fits = cell.rect.width >= MIN_FOLDER.0 && cell.rect.height >= MIN_FOLDER.1;
        let remaining = MAX_CELLS.saturating_sub(cells.len() + 1);
        let children = match cell.id {
            Some(id) if fits && remaining > 0 && tree.node(id).is_dir() => {
                level(tree, id, inner, remaining)
            }
            _ => Vec::new(),
        };
        let is_folder = !children.is_empty();
        cells.push(Cell {
            kind: if is_folder {
                CellKind::Folder
            } else {
                cell.kind
            },
            ..cell
        });
        cells.extend(children);
    }
    cells.truncate(MAX_CELLS);
    cells
}

fn level(tree: &Tree, folder: NodeId, area: Rect, max: usize) -> Vec<Cell> {
    let mut children = tree.children_by_size(folder);
    children.retain(|id| tree.node(*id).size > 0);
    let total: u64 = children.iter().map(|id| tree.node(*id).size).sum();
    if total == 0 || max == 0 || area.width <= 0. || area.height <= 0. {
        return Vec::new();
    }
    let pixels = |size: u64| size as f64 / total as f64 * area.area();
    let visible = children
        .iter()
        .take(max.saturating_sub(1).max(1))
        .take_while(|id| pixels(tree.node(**id).size) >= MIN_AREA)
        .count();

    let mut cells: Vec<_> = children[..visible]
        .iter()
        .map(|id| Cell {
            rect: Rect::default(),
            kind: CellKind::Leaf(tree.node(*id).category),
            id: Some(*id),
            size: tree.node(*id).size,
        })
        .collect();
    let hidden = &children[visible..];
    if !hidden.is_empty() {
        cells.push(Cell {
            rect: Rect::default(),
            kind: CellKind::Others(hidden.len()),
            id: None,
            size: hidden.iter().map(|id| tree.node(*id).size).sum(),
        });
        cells.sort_by_key(|cell| std::cmp::Reverse(cell.size));
    }
    let sizes: Vec<_> = cells.iter().map(|cell| cell.size as f64).collect();
    for (cell, rect) in cells.iter_mut().zip(squarify(&sizes, area)) {
        cell.rect = rect;
    }
    cells
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use midiskscope_scanner::{Node, NodeKind};

    use super::*;

    const EPSILON: f64 = 0.05;
    const AREA: Rect = Rect {
        x: 10.,
        y: 20.,
        width: 600.,
        height: 400.,
    };

    fn overlap(a: &Rect, b: &Rect) -> f64 {
        let width = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
        let height = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
        f64::from(width.max(0.)) * f64::from(height.max(0.))
    }

    fn inside(inner: &Rect, outer: &Rect) -> bool {
        let e = 0.01;
        inner.x >= outer.x - e
            && inner.y >= outer.y - e
            && inner.x + inner.width <= outer.x + outer.width + e
            && inner.y + inner.height <= outer.y + outer.height + e
    }

    fn assert_no_overlap(rects: &[Rect]) {
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(overlap(a, b) < 1., "solape entre {a:?} y {b:?}");
            }
        }
    }

    #[test]
    fn squarify_gives_each_value_an_area_proportional_to_it() {
        let values = [60., 60., 40., 30., 20., 20., 10.];
        let total: f64 = values.iter().sum();
        let rects = squarify(&values, AREA);
        assert_eq!(rects.len(), values.len());
        for (value, rect) in values.iter().zip(&rects) {
            let expected = value / total * AREA.area();
            assert!(
                (rect.area() - expected).abs() < expected * 0.001 + EPSILON,
                "{value}: {} vs {expected}",
                rect.area()
            );
        }
    }

    #[test]
    fn squarify_fills_the_area_without_overlaps_or_leaving_it() {
        let values = [500., 300., 120., 60., 11., 5., 3., 1.];
        let rects = squarify(&values, AREA);
        assert_no_overlap(&rects);
        assert!(rects.iter().all(|rect| inside(rect, &AREA)));
        let covered: f64 = rects.iter().map(Rect::area).sum();
        assert!((covered - AREA.area()).abs() < 1., "{covered}");
    }

    #[test]
    fn squarify_single_value_takes_the_whole_area() {
        let rects = squarify(&[42.], AREA);
        assert_eq!(rects.len(), 1);
        assert!(inside(&rects[0], &AREA) && inside(&AREA, &rects[0]));
    }

    #[test]
    fn squarify_of_nothing_is_empty() {
        assert!(squarify(&[], AREA).is_empty());
    }

    #[test]
    fn squarify_leaves_zero_and_negative_values_empty() {
        let rects = squarify(&[10., 5., 0., -3., 0.], AREA);
        assert_eq!(rects.len(), 5);
        assert!(rects[0].area() > 0. && rects[1].area() > 0.);
        for rect in &rects[2..] {
            assert_eq!(*rect, Rect::default());
        }
        assert_eq!(squarify(&[0., 0.], AREA), vec![Rect::default(); 2]);
        assert_eq!(squarify(&[-1., -2.], AREA), vec![Rect::default(); 2]);
    }

    #[test]
    fn squarify_into_a_degenerate_area_returns_empty_rects() {
        for area in [
            Rect::new(0., 0., 0., 100.),
            Rect::new(0., 0., 100., 0.),
            Rect::new(0., 0., -5., 100.),
        ] {
            assert_eq!(squarify(&[1., 1.], area), vec![Rect::default(); 2]);
        }
    }

    #[test]
    fn squarify_ignores_nan_values() {
        let rects = squarify(&[f64::NAN, 5.], AREA);
        assert_eq!(rects, vec![Rect::default(); 2]);
        let rects = squarify(&[10., f64::NAN, 5.], AREA);
        assert!(rects[0].area() > 0.);
        assert_eq!(rects[1], Rect::default());
        assert!(rects.iter().all(|r| r.x.is_finite() && r.width.is_finite()));
    }

    #[test]
    fn squarify_never_returns_non_finite_rects_for_infinite_values() {
        let rects = squarify(&[f64::INFINITY, 5.], AREA);
        for rect in rects {
            assert!(
                [rect.x, rect.y, rect.width, rect.height]
                    .iter()
                    .all(|v| v.is_finite()),
                "{rect:?}"
            );
        }
    }

    #[test]
    fn rect_contains_is_inclusive_at_the_origin_and_exclusive_at_the_far_edge() {
        let rect = Rect::new(10., 10., 20., 20.);
        assert!(rect.contains(10., 10.));
        assert!(rect.contains(29.9, 29.9));
        assert!(!rect.contains(30., 15.));
        assert!(!rect.contains(15., 30.));
        assert!(!rect.contains(9.9, 15.));
    }

    fn add(tree: &mut Tree, parent: NodeId, name: &str, kind: NodeKind, size: u64) -> NodeId {
        let mut node = Node::new(kind);
        node.size = size;
        tree.push(parent, OsStr::new(name), node).unwrap()
    }

    #[test]
    fn layout_of_an_empty_or_zero_sized_folder_has_no_cells() {
        let mut tree = Tree::new("/r");
        assert!(layout(&tree, NodeId::ROOT, AREA).is_empty());
        add(&mut tree, NodeId::ROOT, "vacio", NodeKind::File, 0);
        assert!(layout(&tree, NodeId::ROOT, AREA).is_empty());
    }

    #[test]
    fn layout_into_an_empty_area_has_no_cells() {
        let mut tree = Tree::new("/r");
        add(&mut tree, NodeId::ROOT, "a", NodeKind::File, 10);
        assert!(layout(&tree, NodeId::ROOT, Rect::new(0., 0., 0., 100.)).is_empty());
    }

    #[test]
    fn layout_top_level_cells_are_proportional_ordered_and_within_bounds() {
        let mut tree = Tree::new("/r");
        add(&mut tree, NodeId::ROOT, "small", NodeKind::File, 100);
        add(&mut tree, NodeId::ROOT, "big", NodeKind::File, 300);
        add(&mut tree, NodeId::ROOT, "mid", NodeKind::File, 200);
        let cells = layout(&tree, NodeId::ROOT, AREA);

        assert_eq!(cells.len(), 3);
        let sizes: Vec<_> = cells.iter().map(|c| c.size).collect();
        assert_eq!(sizes, [300, 200, 100]);
        let rects: Vec<_> = cells.iter().map(|c| c.rect).collect();
        assert_no_overlap(&rects);
        assert!(rects.iter().all(|r| inside(r, &AREA)));
        for cell in &cells {
            let expected = cell.size as f64 / 600. * AREA.area();
            assert!((cell.rect.area() - expected).abs() < 1., "{cell:?}");
            assert!(matches!(cell.kind, CellKind::Leaf(_)));
        }
    }

    #[test]
    fn layout_nests_a_big_folder_contents_inside_it_after_it() {
        let mut tree = Tree::new("/r");
        let dir = add(&mut tree, NodeId::ROOT, "dir", NodeKind::Dir, 0);
        add(&mut tree, dir, "x", NodeKind::File, 600);
        add(&mut tree, dir, "y", NodeKind::File, 400);
        let cells = layout(&tree, NodeId::ROOT, AREA);

        assert_eq!(cells.len(), 3);
        assert_eq!(cells[0].kind, CellKind::Folder);
        assert_eq!(cells[0].id, Some(dir));
        let outer = cells[0].rect;
        for inner in &cells[1..] {
            assert!(inside(&inner.rect, &outer), "{inner:?} fuera de {outer:?}");
            // El título de la carpeta queda libre.
            assert!(inner.rect.y >= outer.y + HEADER_HEIGHT - 0.01);
        }
        assert_no_overlap(&[cells[1].rect, cells[2].rect]);
    }

    #[test]
    fn layout_small_folder_is_a_leaf_without_nested_cells() {
        let mut tree = Tree::new("/r");
        let big = add(&mut tree, NodeId::ROOT, "big", NodeKind::File, 100_000);
        let dir = add(&mut tree, NodeId::ROOT, "dir", NodeKind::Dir, 0);
        add(&mut tree, dir, "x", NodeKind::File, 3000);
        let cells = layout(&tree, NodeId::ROOT, Rect::new(0., 0., 300., 200.));
        let folder = cells.iter().find(|c| c.id == Some(dir)).unwrap();
        assert!(folder.rect.width < MIN_FOLDER.0 || folder.rect.height < MIN_FOLDER.1);
        assert!(matches!(folder.kind, CellKind::Leaf(_)));
        assert!(cells.iter().any(|c| c.id == Some(big)));
        assert_eq!(cells.len(), 2);
    }

    #[test]
    fn layout_groups_tiny_items_into_others_keeping_the_total() {
        let mut tree = Tree::new("/r");
        add(&mut tree, NodeId::ROOT, "big", NodeKind::File, 1_000_000);
        for index in 0..50 {
            add(
                &mut tree,
                NodeId::ROOT,
                &format!("t{index}"),
                NodeKind::File,
                1,
            );
        }
        let cells = layout(&tree, NodeId::ROOT, Rect::new(0., 0., 100., 100.));
        let others = cells
            .iter()
            .find(|c| matches!(c.kind, CellKind::Others(_)))
            .expect("falta la celda «Otros»");
        assert_eq!(others.kind, CellKind::Others(50));
        assert_eq!(others.id, None);
        assert_eq!(others.size, 50);
        assert_eq!(cells.iter().map(|c| c.size).sum::<u64>(), 1_000_050);
    }

    #[test]
    fn layout_never_exceeds_the_cell_limit() {
        let mut tree = Tree::new("/r");
        for index in 0..3000 {
            add(
                &mut tree,
                NodeId::ROOT,
                &format!("f{index}"),
                NodeKind::File,
                1000,
            );
        }
        let cells = layout(&tree, NodeId::ROOT, Rect::new(0., 0., 4000., 4000.));
        assert!(cells.len() <= MAX_CELLS);
        assert!(!cells.is_empty());
    }

    /// Árbol de una carpeta con `files` archivos de tamaños desiguales repartidos en subcarpetas.
    fn busy_tree(folders: usize, files: usize) -> Tree {
        let mut tree = Tree::new("/t");
        for folder in 0..folders {
            let dir = tree
                .push(
                    NodeId::ROOT,
                    OsStr::new(&format!("carpeta-{folder}")),
                    Node::new(NodeKind::Dir),
                )
                .unwrap();
            for file in 0..files {
                let mut node = Node::new(NodeKind::File);
                node.size = 1 + ((folder * 7919 + file * 104_729) % 100_000) as u64;
                tree.push(dir, OsStr::new(&format!("archivo-{file}")), node);
            }
        }
        tree
    }

    /// El treemap se calcula una vez por cambio de datos (no por fotograma) y a lo sumo cuatro
    /// veces por segundo durante un escaneo. Con el máximo de rectángulos tiene que caber con
    /// holgura en un cuarto de segundo, también en una compilación de depuración; los números
    /// reales de una compilación optimizada están en `docs/RENDIMIENTO.md`.
    #[test]
    fn layout_of_the_maximum_number_of_cells_is_cheap() {
        let tree = busy_tree(60, 400);
        let area = Rect::new(0., 0., 1600., 1000.);
        let started = std::time::Instant::now();
        let cells = layout(&tree, NodeId::ROOT, area);
        let elapsed = started.elapsed();
        eprintln!("layout de {} rectángulos: {elapsed:?}", cells.len());
        assert_eq!(cells.len(), MAX_CELLS);
        assert!(
            elapsed < std::time::Duration::from_millis(250),
            "{elapsed:?}"
        );
    }
}
