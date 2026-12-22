//! A reference to a state that survives renumbering.
//!
//! The engine numbers faces, edges and vertices by history, so two routes to
//! one state disagree on every id. This digest reads only the sheet's outline,
//! the creases with their letters, and the layer order by each face's centroid
//! on the sheet. It leaves out the view (turn-over and rotation), which a plan
//! step records separately.
//!
//! `oristudio-fold-wasm`'s `canonical_keys` is the engine's full form of this
//! (marks, view). The sequencer search will need that one shared rather than
//! copied; this digest is only what a plan's step reference needs today.

use oristudio_fold::{Crease, CreaseKind, Face, FaceId, Letter, State};
use oristudio_geometry::convex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::fold_input::hex;

type Point = [f64; 2];

/// What a plan step says about a state: enough to find it again and to see
/// at a glance that a step changed something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateRef {
    pub digest: String,
    pub mountains: usize,
    pub valleys: usize,
    pub faces: usize,
}

impl StateRef {
    pub fn of(state: &State) -> StateRef {
        let counts = state.crease_counts();
        StateRef {
            digest: digest(state),
            mountains: counts.mountain,
            valleys: counts.valley,
            faces: state.faces().len(),
        }
    }
}

pub fn digest(state: &State) -> String {
    let mut keys = keys(state);
    keys.sort();
    hex(&Sha256::digest(keys.join("\n").as_bytes()))
}

fn keys(state: &State) -> Vec<String> {
    let vertices = state.vertices();
    let mut keys = Vec::with_capacity(1 + state.creases().len() + state.order().len());
    keys.push(format!("s:{}", points(state.sheet().outline())));
    keys.extend(
        state
            .creases()
            .iter()
            .map(|crease| crease_key(vertices, crease)),
    );

    let witnesses = witnesses(vertices, state.faces());
    let witness = |id: FaceId| -> Option<&String> {
        let at = state.faces().binary_search_by_key(&id, |f| f.id).ok()?;
        witnesses.get(at)
    };
    for (pair, _) in state.order().pairs() {
        let [lo, hi] = pair.faces();
        let (Some(wl), Some(wh)) = (witness(lo), witness(hi)) else {
            continue;
        };
        let ((f, wf), (g, wg)) = if wl <= wh {
            ((lo, wl), (hi, wh))
        } else {
            ((hi, wh), (lo, wl))
        };
        let sign = match (state.above(f, g), state.front_up(g)) {
            (Some(above), Some(front_up)) if above == front_up => "+",
            (Some(_), Some(_)) => "-",
            _ => "?",
        };
        keys.push(format!("o:{wf}|{wg}:{sign}"));
    }
    keys
}

fn crease_key(vertices: &[Point], crease: &Crease) -> String {
    let [a, b] = crease.vertices.map(|v| point(vertices[v.0 as usize]));
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let kind = match crease.kind {
        CreaseKind::Border => "B",
        CreaseKind::Folded(Letter::Mountain) => "M",
        CreaseKind::Folded(Letter::Valley) => "V",
        CreaseKind::Flat(Letter::Mountain) => "Fm",
        CreaseKind::Flat(Letter::Valley) => "Fv",
    };
    format!("c:{a};{b}:{kind}")
}

fn witnesses(vertices: &[Point], faces: &[Face]) -> Vec<String> {
    faces
        .iter()
        .map(|face| {
            let polygon: Vec<Point> = face.ring.iter().map(|v| vertices[v.0 as usize]).collect();
            point(convex::centroid(&polygon).unwrap_or_else(|| average(&polygon)))
        })
        .collect()
}

fn nanos(x: f64) -> i64 {
    (x * 1e9).round() as i64
}

fn point(p: Point) -> String {
    format!("{},{}", nanos(p[0]), nanos(p[1]))
}

fn points(ps: &[Point]) -> String {
    ps.iter().map(|&p| point(p)).collect::<Vec<_>>().join(";")
}

fn average(ps: &[Point]) -> Point {
    let n = ps.len().max(1) as f64;
    let (x, y) = ps.iter().fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    [x / n, y / n]
}
