//! A folded state as an SVG picture.
//!
//! The painter reads [`FoldScene`], whose `subfaces` are the overlay cells
//! with the faces stacked on each, top first as the viewer sees it. Each cell
//! is filled by its top face's side (front or back of the paper), so no
//! painter's-algorithm ordering is needed. Edges are drawn where they belong
//! to a cell's top face, so a crease hidden under another layer is not drawn.
//!
//! The back picture is the front of `state.turn_over()`.

use std::fmt::Write;

use oristudio_fold::scene::{FoldScene, SceneEdgeKind, SceneSubface};
use oristudio_fold::{ScenePoint, State};

const SIZE: f64 = 480.0;
const MARGIN: f64 = 24.0;
const FRONT: &str = "#f4efe3";
const BACK: &str = "#5f8fb8";
const FOLD_EDGE: &str = "#1d1d1d";
const FLAT_EDGE: &str = "#9a9a9a";
const CELL_EDGE: &str = "#c9c2b2";
const NEAR: f64 = 1e-7;

pub fn front_svg(state: &State) -> String {
    scene_svg(&state.scene())
}

pub fn back_svg(state: &State) -> String {
    scene_svg(&state.turn_over().scene())
}

pub fn scene_svg(scene: &FoldScene) -> String {
    let bounds = Bounds::of(scene);
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.1} {h:.1}" width="{w:.0}" height="{h:.0}">"#,
        w = bounds.width(),
        h = bounds.height()
    );
    let _ = writeln!(
        out,
        r##"<rect width="100%" height="100%" fill="#ffffff"/>"##
    );

    for cell in &scene.subfaces {
        let Some(&top) = cell.faces_top_to_bottom.first() else {
            continue;
        };
        let fill = if scene.faces[top].front_up {
            FRONT
        } else {
            BACK
        };
        let _ = writeln!(
            out,
            r#"<polygon points="{}" fill="{fill}" stroke="{CELL_EDGE}" stroke-width="0.4"/>"#,
            points(&bounds, &cell.polygon)
        );
    }

    for cell in &scene.subfaces {
        let Some(&top) = cell.faces_top_to_bottom.first() else {
            continue;
        };
        for side in sides(cell) {
            let Some(kind) = edge_kind(scene, top, side) else {
                continue;
            };
            let (colour, width, dash) = match kind {
                SceneEdgeKind::Border | SceneEdgeKind::Fold => (FOLD_EDGE, 1.2, ""),
                SceneEdgeKind::Flat => (FLAT_EDGE, 0.6, r#" stroke-dasharray="3 2""#),
            };
            let (a, b) = (bounds.map(side[0]), bounds.map(side[1]));
            let _ = writeln!(
                out,
                r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="{colour}" stroke-width="{width}"{dash}/>"#,
                a[0], a[1], b[0], b[1]
            );
        }
    }
    out.push_str("</svg>\n");
    out
}

fn sides(cell: &SceneSubface) -> impl Iterator<Item = [ScenePoint; 2]> + '_ {
    let n = cell.polygon.len();
    (0..n).map(move |i| [cell.polygon[i], cell.polygon[(i + 1) % n]])
}

/// The kind of the top face's edge that the cell's side lies along, if any.
fn edge_kind(scene: &FoldScene, face: usize, side: [ScenePoint; 2]) -> Option<SceneEdgeKind> {
    scene.faces[face]
        .edges
        .iter()
        .find(|edge| {
            on_segment(side[0], edge.from, edge.to) && on_segment(side[1], edge.from, edge.to)
        })
        .map(|edge| edge.kind)
}

fn on_segment(p: ScenePoint, a: ScenePoint, b: ScenePoint) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return false;
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    let (qx, qy) = (a.x + t * dx, a.y + t * dy);
    ((p.x - qx).powi(2) + (p.y - qy).powi(2)).sqrt() <= NEAR
}

fn points(bounds: &Bounds, polygon: &[ScenePoint]) -> String {
    polygon
        .iter()
        .map(|&p| {
            let [x, y] = bounds.map(p);
            format!("{x:.3},{y:.3}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The scene's frame is y-up; SVG's is y-down.
struct Bounds {
    min: [f64; 2],
    max: [f64; 2],
    scale: f64,
}

impl Bounds {
    fn of(scene: &FoldScene) -> Bounds {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in scene.subfaces.iter().flat_map(|cell| &cell.polygon) {
            min = [min[0].min(p.x), min[1].min(p.y)];
            max = [max[0].max(p.x), max[1].max(p.y)];
        }
        if min[0] > max[0] {
            (min, max) = ([0.0; 2], [1.0; 2]);
        }
        let span = (max[0] - min[0]).max(max[1] - min[1]).max(f64::EPSILON);
        Bounds {
            min,
            max,
            scale: (SIZE - 2.0 * MARGIN) / span,
        }
    }

    fn width(&self) -> f64 {
        (self.max[0] - self.min[0]) * self.scale + 2.0 * MARGIN
    }

    fn height(&self) -> f64 {
        (self.max[1] - self.min[1]) * self.scale + 2.0 * MARGIN
    }

    fn map(&self, p: ScenePoint) -> [f64; 2] {
        [
            MARGIN + (p.x - self.min[0]) * self.scale,
            MARGIN + (self.max[1] - p.y) * self.scale,
        ]
    }
}
