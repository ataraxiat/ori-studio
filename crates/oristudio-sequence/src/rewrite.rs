//! Spec 6.2 steps 2 and 3: a parent derived from a child by changing the
//! letters of named creases, with the child's layer order carried.
//!
//! The engine's Collapse derives the pattern but re-completes the layer
//! order as an import would (research `cp-instructions-engine-map.md`,
//! surprise 1). So the child's order is carried here: every pair of the
//! child's faces is named by sheet points and found again among the derived
//! faces (Collapse keeps an opened crease as a flat one, so the faces are
//! the same). A pair is carried as a seed of the completion when the move
//! does not touch it: both faces still overlap, lie where they lay relative
//! to each other (the same motion took both from the child to the parent),
//! and are one rigid piece, joined through creases the rewrite leaves alone.
//! Any other pair is left to the completion, because the move changes it:
//! carrying every pair refuses the true parent of a mountain fold of the
//! bottom layers or a tuck, and the two halves of a reverse fold's tip turn
//! with the same motion but swap their order where the spine turned. A
//! parent that contradicts a carried pair is no parent.

use std::collections::HashMap;

use std::f64::consts::TAU;

use oristudio_fold::{
    BrokenWitness, CollapseCrease, CollapseError, CollapseNamed, CollapseTo, Collapsing,
    CompletionLimits, Crease, CreaseKind, FaceId, FixedKind, FixedPair, ImportRefusal, Isometry,
    Letter, State, VertexId, WitnessOrder,
};
use oristudio_geometry::{TOL, convex};

/// Three points not on one line: two isometries that agree on them agree.
const PROBES: [[f64; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];

/// The candidate parents of one rewrite.
#[derive(Debug, Clone)]
pub struct Rewritten {
    /// In the engine's enumeration order, at most the cap.
    pub parents: Vec<State>,
    /// More orders fit than the cap allowed.
    pub more: bool,
    /// The child's pairs fixed as seeds; those left out because their faces
    /// no longer overlap; and those left out because the move turned one
    /// face against the other or the rewrite cut them apart.
    pub carried: usize,
    pub apart: usize,
    pub moved: usize,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum NoParent {
    /// The crease changes do not fold flat, or name creases the child does
    /// not have.
    #[error(transparent)]
    Collapse(#[from] CollapseError),
    /// The changes leave a vertex that cannot fold flat, found before the
    /// Collapse, which refuses them for it ([`not_flat_at`]).
    #[error("the changes do not fold flat at {0:?}")]
    NotFlat([f64; 2]),
    #[error("the rewrite folds short of flat")]
    Spatial,
    #[error("a face of the child has no witness")]
    NoWitness,
    #[error("the child's layer order names no face of the derived pattern: {0}")]
    Unnamed(BrokenWitness),
    /// The carried pairs contradict each other or the new letters, or no
    /// order fits.
    #[error(transparent)]
    Order(ImportRefusal),
    #[error(transparent)]
    State(ImportRefusal),
}

/// The parents `child` has with `changes` made to its creases (sheet
/// stretches, each set open, mountain or valley), its layer order carried.
pub fn rewrite(
    child: &State,
    changes: &[CollapseCrease],
    cap: usize,
    limits: &CompletionLimits,
) -> Result<Rewritten, NoParent> {
    if let Some(at) = not_flat_at(child, changes) {
        return Err(NoParent::NotFlat(at));
    }
    let collapsing = Collapsing::new(child, &CollapseNamed::existing(changes))?;
    let pattern = collapsing.flat().ok_or(NoParent::Spatial)?;
    let unordered = pattern.unordered();
    let pairs = WitnessOrder::of_state(child)
        .ok_or(NoParent::NoWitness)?
        .resolve(
            |p| unordered.face_at(p),
            |f| unordered.isometry(f).map(|t| t.front_up()),
        )
        .map_err(NoParent::Unnamed)?;
    // The motion from the child's frame to the parent's of each derived
    // face, by the child's face under its witness.
    let motion = |f: FaceId| -> Option<Isometry> {
        let child_face = child.face_at(unordered.face_witness(f)?)?;
        Some(
            unordered
                .isometry(f)?
                .after(&child.isometry(child_face)?.inverse()),
        )
    };
    let pieces = Pieces::new(child, changes);
    let piece = |f: FaceId| pieces.of(child.face_at(unordered.face_witness(f)?)?);
    let (mut apart, mut moved) = (0, 0);
    let mut seeds = Vec::new();
    for [upper, lower] in pairs {
        if !unordered.problem().is_variable(upper, lower) {
            apart += 1;
            continue;
        }
        let together = match (motion(upper), motion(lower), piece(upper), piece(lower)) {
            (Some(a), Some(b), Some(p), Some(q)) => p == q && a.distance_on(&b, PROBES) <= TOL,
            _ => false,
        };
        if !together {
            moved += 1;
            continue;
        }
        seeds.push(FixedPair {
            upper,
            lower,
            kind: FixedKind::Seed,
        });
    }
    let completions = pattern
        .complete_with(&seeds, limits)
        .map_err(NoParent::Order)?;
    let (picks, more) = completions.picks(cap.max(1));
    let parents = picks
        .iter()
        .filter_map(|pick| completions.order(pick))
        .map(|order| pattern.state(order).map_err(NoParent::State))
        .collect::<Result<Vec<State>, NoParent>>()?;
    Ok(Rewritten {
        parents,
        more,
        carried: seeds.len(),
        apart,
        moved,
    })
}

/// The first inside vertex a change touches where the child's folded
/// creases, with the changes made, cannot fold flat: one of them ends there
/// alone, or they break Maekawa's or Kawasaki's theorem. These are the rules
/// the engine's Collapse checks at every vertex of the derived pattern
/// (`collapse_not_flat_at_vertex`), read here off the child without
/// deriving it, which costs far more. A vertex no change touches keeps the
/// child's creases, which fold flat. A fold left short of flat changes the
/// rules where it lies, so a change with an angle is not read.
pub fn not_flat_at(child: &State, changes: &[CollapseCrease]) -> Option<[f64; 2]> {
    if changes.iter().any(|c| c.angle.is_some()) {
        return None;
    }
    let vertices = child.vertices();
    let ends = |c: &Crease| c.vertices.map(|v| vertices[v.0 as usize]);
    let change = |c: &Crease| {
        let [a, b] = ends(c);
        changes
            .iter()
            .find(|ch| on_segment(a, ch.a, ch.b) && on_segment(b, ch.a, ch.b))
    };
    let letter = |c: &Crease| match change(c) {
        Some(ch) => match ch.to {
            CollapseTo::Open => None,
            CollapseTo::Mountain => Some(Letter::Mountain),
            CollapseTo::Valley => Some(Letter::Valley),
        },
        None => match c.kind {
            CreaseKind::Folded(l) => Some(l),
            CreaseKind::Flat(_) | CreaseKind::Border => None,
        },
    };
    let mut touched: Vec<VertexId> = child
        .creases()
        .iter()
        .filter(|c| change(c).is_some())
        .flat_map(|c| c.vertices)
        .collect();
    touched.sort_by_key(|v| v.0);
    touched.dedup();
    let outline = child.sheet().outline();
    for v in touched {
        let p = vertices[v.0 as usize];
        if !convex::contains_point(outline, p, TOL) {
            continue;
        }
        let mut rays: Vec<(f64, Letter)> = child
            .creases()
            .iter()
            .filter(|c| c.vertices.contains(&v))
            .filter_map(|c| {
                let l = letter(c)?;
                let [u, w] = c.vertices;
                let q = vertices[if u == v { w } else { u }.0 as usize];
                Some(((q[1] - p[1]).atan2(q[0] - p[0]), l))
            })
            .collect();
        if rays.is_empty() {
            continue;
        }
        let mountains = rays.iter().filter(|r| r.1 == Letter::Mountain).count();
        if rays.len() == 1 || mountains.abs_diff(rays.len() - mountains) != 2 {
            return Some(p);
        }
        rays.sort_by(|r, s| r.0.total_cmp(&s.0));
        let alternate: f64 = (0..rays.len())
            .map(|k| {
                let sector = (rays[(k + 1) % rays.len()].0 - rays[k].0).rem_euclid(TAU);
                if k % 2 == 0 { sector } else { -sector }
            })
            .sum();
        if alternate.abs() > ANGLE_TOL {
            return Some(p);
        }
    }
    None
}

/// The engine's Collapse allows this far from Kawasaki's sums, in radians.
const ANGLE_TOL: f64 = 1e-6;

/// The faces on each side of every crease, by its two vertices.
pub(crate) struct CreaseFaces(HashMap<[VertexId; 2], Vec<FaceId>>);

impl CreaseFaces {
    pub(crate) fn new(state: &State) -> CreaseFaces {
        let mut map: HashMap<[VertexId; 2], Vec<FaceId>> = HashMap::new();
        for face in state.faces() {
            let ring = &face.ring;
            for (k, &u) in ring.iter().enumerate() {
                let w = ring[(k + 1) % ring.len()];
                map.entry(key(u, w)).or_default().push(face.id);
            }
        }
        CreaseFaces(map)
    }

    pub(crate) fn of(&self, crease: &Crease) -> &[FaceId] {
        let [u, w] = crease.vertices;
        self.0.get(&key(u, w)).map_or(&[], Vec::as_slice)
    }
}

fn key(u: VertexId, w: VertexId) -> [VertexId; 2] {
    if u.0 <= w.0 { [u, w] } else { [w, u] }
}

/// The child's rigid pieces under a rewrite: its faces joined across every
/// crease that no change covers.
struct Pieces {
    index: HashMap<FaceId, usize>,
    root: Vec<usize>,
}

impl Pieces {
    fn new(child: &State, changes: &[CollapseCrease]) -> Pieces {
        let index: HashMap<FaceId, usize> = child
            .faces()
            .iter()
            .enumerate()
            .map(|(k, f)| (f.id, k))
            .collect();
        let mut root: Vec<usize> = (0..index.len()).collect();
        let faces = CreaseFaces::new(child);
        for crease in child.creases() {
            let ends = crease.vertices.map(|v| child.vertices()[v.0 as usize]);
            if changes
                .iter()
                .any(|c| ends.iter().all(|&p| on_segment(p, c.a, c.b)))
            {
                continue;
            }
            if let [f, g] = faces.of(crease) {
                let (a, b) = (find(&mut root, index[f]), find(&mut root, index[g]));
                root[a] = b;
            }
        }
        for k in 0..root.len() {
            root[k] = find(&mut root, k);
        }
        Pieces { index, root }
    }

    fn of(&self, face: FaceId) -> Option<usize> {
        self.index.get(&face).map(|&k| self.root[k])
    }
}

fn find(root: &mut [usize], mut k: usize) -> usize {
    while root[k] != k {
        root[k] = root[root[k]];
        k = root[k];
    }
    k
}

fn on_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= TOL {
        return (p[0] - a[0]).hypot(p[1] - a[1]) <= TOL;
    }
    let along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length;
    let off = ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / length;
    off <= TOL && (-TOL..=length + TOL).contains(&along)
}
