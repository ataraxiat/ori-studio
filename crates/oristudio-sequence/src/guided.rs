//! Spec 6.4: the guided collapse, one numbered step from a creased flat
//! sheet to a folded state when no named move reaches it.
//!
//! Only its two ends are proven: the engine's collapse of the creased sheet,
//! with the order stored, lands the target's form. The working order is a
//! heuristic and says so. The step's proof is `guidance`, never `replayed`,
//! and the collapse is never a named move (spec R5).

use std::collections::BTreeMap;

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::witness::above_by_side;
use oristudio_fold::{
    CollapseCrease, CollapseError, CollapseNamed, CollapseTo, Collapsing, CompletionLimits,
    CreaseKind, CreasePatternInput, FaceId, ImportKind, ImportRefusal, ImportTarget,
    ImportedPattern, Isometry, Letter, StartSide, State, WitnessOrder,
};
use oristudio_geometry::TOL;
use serde::{Deserialize, Serialize};

use crate::equality::{FormDifference, Mode, Run, read_overlap, runs, same_form, side};
use crate::paint;
use crate::plan_op::{OpRefusal, PlanOp};
use crate::symmetry::Symmetry;

type Point = [f64; 2];

/// The sentence the working order must carry (spec 6.4).
pub const SUGGESTED_ORDER: &str =
    "Suggested order. The areas fold together, so expect to move between them.";

/// The creases to sharpen before collapsing, by their letter from the
/// sheet's front.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sharpen {
    pub mountains: Vec<SheetSegment>,
    pub valleys: Vec<SheetSegment>,
}

/// One area of the working order: a vertex where creases meet, and the
/// creases first reached there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub vertex: Point,
    /// The area that is this one's mirror image, in a reflection of the sheet
    /// that keeps every crease and its letter. The pair is side by side in
    /// the order, and each names the other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<usize>,
    /// How many creases away from the start, along creases; none for creases
    /// no path of creases joins to the start, which come last.
    pub reach: Option<usize>,
    pub creases: Vec<SheetSegment>,
}

/// The suggested working order (spec 6.4): the areas to work in, the first
/// the start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkingOrder {
    pub note: String,
    pub areas: Vec<Area>,
}

impl WorkingOrder {
    /// Whether the order says what spec 6.4 requires and its mirror pairs
    /// hold together: each names another area, which names it, beside it.
    pub fn check(&self) -> Result<(), String> {
        if self.note != SUGGESTED_ORDER {
            return Err(format!("the working order says {:?}", self.note));
        }
        for (i, area) in self.areas.iter().enumerate() {
            let Some(j) = area.mirror else { continue };
            let partner = self
                .areas
                .get(j)
                .ok_or_else(|| format!("area {i} is mirrored by area {j}, which is not there"))?;
            if partner.mirror != Some(i) || i.abs_diff(j) != 1 {
                return Err(format!(
                    "areas {i} and {j} are not a mirror pair side by side"
                ));
            }
        }
        Ok(())
    }
}

/// The step's content, and the states it is proven between.
#[derive(Debug, Clone)]
pub struct GuidedCollapse {
    /// The flat sheet with every mountain and valley the collapse folds and
    /// no other crease.
    pub creased: State,
    pub sharpen: Sharpen,
    pub order: WorkingOrder,
    /// The engine's collapse, replayable from `creased`.
    pub op: PlanOp,
    /// What `op` lands from `creased`: the target's form.
    pub landed: State,
}

impl GuidedCollapse {
    /// The resulting flat state, front and back, as SVG.
    pub fn pictures(&self) -> [String; 2] {
        [
            paint::front_svg(&self.landed),
            paint::back_svg(&self.landed),
        ]
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum NoCollapse {
    #[error("the creased sheet does not import: {0}")]
    Sheet(ImportRefusal),
    #[error(transparent)]
    Collapse(#[from] CollapseError),
    #[error("the collapse folds short of flat")]
    Spatial,
    #[error("the collapse completes: {0}")]
    Order(ImportRefusal),
    /// None of the first `tried` orders of the collapse is the target.
    #[error("none of the first {tried} orders of the collapse is the target")]
    NotTheTarget { tried: usize },
    #[error("the stored collapse does not replay: {0}")]
    Replay(OpRefusal),
    #[error("the stored collapse replays to another form: {0}")]
    Replayed(FormDifference),
}

/// The guided collapse from a creased flat sheet to `target`. Its order is
/// the target's own when that decides the collapse, otherwise the first of
/// the collapse's first `cap` orders that is the target's form.
pub fn guided_collapse(
    target: &State,
    cap: usize,
    limits: &CompletionLimits,
) -> Result<GuidedCollapse, NoCollapse> {
    let creased = creased_sheet(target, limits)?;
    let flat = runs(&creased, |k| matches!(k, CreaseKind::Flat(_)));
    let named = CollapseNamed::existing(
        &flat
            .iter()
            .map(|r| CollapseCrease {
                a: r.a,
                b: r.b,
                to: match r.kind {
                    CreaseKind::Flat(Letter::Mountain) => CollapseTo::Mountain,
                    _ => CollapseTo::Valley,
                },
                angle: None,
            })
            .collect::<Vec<_>>(),
    );
    let order = match WitnessOrder::of_state(target) {
        Some(own) if lands(&creased, &named, &own, target) => own,
        _ => first_order_of(&creased, &named, target, cap, limits)?,
    };
    let op = PlanOp::Collapse {
        named,
        held_at: None,
        order,
    };
    let landed = op.apply(&creased).map_err(NoCollapse::Replay)?;
    same_form(&landed, target, Mode::Search).map_err(NoCollapse::Replayed)?;
    let sharpen = Sharpen {
        mountains: segments(&flat, Letter::Mountain),
        valleys: segments(&flat, Letter::Valley),
    };
    let order = working_order(&creased);
    Ok(GuidedCollapse {
        creased,
        sharpen,
        order,
        op,
        landed,
    })
}

/// The target's crease pattern on a blank sheet: each mountain and valley a
/// flat crease remembering its letter; borders kept; flat creases and marks
/// left out.
fn creased_sheet(target: &State, limits: &CompletionLimits) -> Result<State, NoCollapse> {
    let mut input = CreasePatternInput::of_state(target);
    input.segments.retain_mut(|s| match s.kind {
        ImportKind::Mountain => {
            s.kind = ImportKind::Unassigned {
                hint: Some(Letter::Mountain),
            };
            true
        }
        ImportKind::Valley => {
            s.kind = ImportKind::Unassigned {
                hint: Some(Letter::Valley),
            };
            true
        }
        ImportKind::Border => true,
        _ => false,
    });
    ImportedPattern::new(
        &input,
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .and_then(|pattern| pattern.decided_by(&[], limits))
    .map_err(NoCollapse::Sheet)
}

/// The collapse `op` from another sheet creased along the target's creases:
/// one with more flat creases, as a plan's precreases leave it. Its stored
/// order is kept when it still lands the target; otherwise the order is read
/// again on this sheet's own faces, because a witness pair of the target's
/// coarser faces can name two pieces of the paper that do not overlap here.
pub fn collapse_on(
    creased: &State,
    op: &PlanOp,
    target: &State,
    cap: usize,
    limits: &CompletionLimits,
) -> Result<PlanOp, NoCollapse> {
    let PlanOp::Collapse { named, order, .. } = op else {
        return Err(NoCollapse::Replay(OpRefusal::Unnamed("collapse")));
    };
    if lands(creased, named, order, target) {
        return Ok(op.clone());
    }
    let order = match target_order_on(creased, named, target) {
        Some(read) if lands(creased, named, &read, target) => read,
        _ => first_order_of(creased, named, target, cap, limits)?,
    };
    let op = PlanOp::Collapse {
        named: named.clone(),
        held_at: None,
        order,
    };
    let landed = op.apply(creased).map_err(NoCollapse::Replay)?;
    same_form(&landed, target, Mode::Search).map_err(NoCollapse::Replayed)?;
    Ok(op)
}

fn lands(creased: &State, named: &CollapseNamed, order: &WitnessOrder, target: &State) -> bool {
    let op = PlanOp::Collapse {
        named: named.clone(),
        held_at: None,
        order: order.clone(),
    };
    op.apply(creased)
        .is_ok_and(|landed| same_form(&landed, target, Mode::Search).is_ok())
}

/// The target's own order on this sheet's faces: each overlapping pair
/// ordered as the target orders its faces at a point of the pair's overlap.
/// Either sheet can have flat creases the other lacks: a plan's precreases
/// split the target's faces, and a target the search reached by undoing
/// moves keeps those moves' creases flat. A search over the split sheet's
/// orders can grow past any cap; the target already decides every pair.
fn target_order_on(creased: &State, named: &CollapseNamed, target: &State) -> Option<WitnessOrder> {
    let collapsing = Collapsing::new(creased, named).ok()?;
    let pattern = collapsing.flat()?.unordered();
    let parts = pattern.parts();
    let images: BTreeMap<FaceId, (Vec<Point>, Isometry)> = parts
        .faces
        .iter()
        .filter_map(|face| {
            let t = pattern.isometry(face.id)?;
            let mut ring: Vec<Point> = face
                .ring
                .iter()
                .map(|v| t.apply(parts.vertices[v.0 as usize]))
                .collect();
            if !t.front_up() {
                ring.reverse();
            }
            Some((face.id, (ring, t)))
        })
        .collect();
    let pairs = pattern
        .problem()
        .variables()
        .iter()
        .map(|pair| {
            let [lo, hi] = pair.faces();
            let ((lo_image, lo_t), (hi_image, hi_t)) = (images.get(&lo)?, images.get(&hi)?);
            let read = read_overlap([lo_image, hi_image], [*lo_t, *hi_t], target)?;
            let [f, g] = read.faces?;
            let lo_above = above_by_side(side(target, f, g)?, hi_t.front_up());
            Some(if lo_above { [lo, hi] } else { [hi, lo] })
        })
        .collect::<Option<Vec<_>>>()?;
    pattern.witness_order(&pairs)
}

fn first_order_of(
    creased: &State,
    named: &CollapseNamed,
    target: &State,
    cap: usize,
    limits: &CompletionLimits,
) -> Result<WitnessOrder, NoCollapse> {
    let collapsing = Collapsing::new(creased, named)?;
    let pattern = collapsing.flat().ok_or(NoCollapse::Spatial)?;
    let completions = pattern.complete(limits).map_err(NoCollapse::Order)?;
    let (picks, _) = completions.picks(cap.max(1));
    picks
        .iter()
        .filter_map(|pick| completions.order(pick))
        .filter_map(|order| pattern.state(order).ok())
        .find(|state| same_form(state, target, Mode::Search).is_ok())
        .and_then(|state| WitnessOrder::of_state(&state))
        .ok_or(NoCollapse::NotTheTarget { tried: picks.len() })
}

fn segments(runs: &[Run], letter: Letter) -> Vec<SheetSegment> {
    runs.iter()
        .filter(|r| r.kind == CreaseKind::Flat(letter))
        .map(|r| SheetSegment::new(r.a, r.b))
        .collect()
}

/// Spec 6.4's heuristic: start at the interior vertex with the most creases,
/// the nearest the centre among equals; then outwards along creases, each
/// vertex followed by its mirror image when the pattern has one.
fn working_order(creased: &State) -> WorkingOrder {
    let vertices = creased.vertices();
    let edges: Vec<[usize; 2]> = creased
        .creases()
        .iter()
        .filter(|c| matches!(c.kind, CreaseKind::Flat(_)))
        .map(|c| c.vertices.map(|v| v.0 as usize))
        .collect();
    let degree = |v: usize| edges.iter().filter(|e| e.contains(&v)).count();
    let outline = creased.sheet().outline();
    let centre = {
        let n = outline.len() as f64;
        let sum = outline
            .iter()
            .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
        [sum[0] / n, sum[1] / n]
    };
    let from_centre = |v: usize| (vertices[v][0] - centre[0]).hypot(vertices[v][1] - centre[1]);
    let creased_vertices: Vec<usize> = (0..vertices.len()).filter(|&v| degree(v) > 0).collect();
    let start = creased_vertices
        .iter()
        .copied()
        .filter(|&v| !on_outline(outline, vertices[v]))
        .min_by(|&a, &b| {
            degree(b)
                .cmp(&degree(a))
                .then(from_centre(a).total_cmp(&from_centre(b)))
        })
        .or_else(|| creased_vertices.first().copied());
    let Some(start) = start else {
        return WorkingOrder {
            note: SUGGESTED_ORDER.to_string(),
            areas: Vec::new(),
        };
    };

    let mut reach: Vec<Option<usize>> = vec![None; vertices.len()];
    reach[start] = Some(0);
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(v) = queue.pop_front() {
        for e in edges.iter().filter(|e| e.contains(&v)) {
            let w = if e[0] == v { e[1] } else { e[0] };
            if reach[w].is_none() {
                reach[w] = reach[v].map(|r| r + 1);
                queue.push_back(w);
            }
        }
    }

    let reflections: Vec<Symmetry> = pattern_symmetries(creased)
        .into_iter()
        .filter(|s| s.mirrored)
        .collect();
    let vertex_at = |p: Point| {
        creased_vertices
            .iter()
            .copied()
            .find(|&v| near(vertices[v], p))
    };
    let mut ranked = creased_vertices.clone();
    ranked.sort_by(|&a, &b| {
        let rank = |v: usize| reach[v].unwrap_or(usize::MAX);
        rank(a)
            .cmp(&rank(b))
            .then(from_centre(a).total_cmp(&from_centre(b)))
            .then(vertices[a][0].total_cmp(&vertices[b][0]))
            .then(vertices[a][1].total_cmp(&vertices[b][1]))
    });
    let mut taken = Taken {
        placed: vec![false; vertices.len()],
        listed: vec![false; edges.len()],
    };
    let mut areas: Vec<Area> = Vec::new();
    for v in ranked {
        if taken.placed[v] {
            continue;
        }
        let Some(first) = taken.area(v, vertices, &edges, reach[v]) else {
            continue;
        };
        let at = areas.len();
        let images: Vec<usize> = reflections
            .iter()
            .filter_map(|s| vertex_at(s.point(vertices[v])))
            .filter(|&w| w != v)
            .collect();
        let second = images.into_iter().find_map(|w| {
            if taken.placed[w] {
                return None;
            }
            taken.area(w, vertices, &edges, reach[w])
        });
        areas.push(Area {
            mirror: second.as_ref().map(|_| at + 1),
            ..first
        });
        if let Some(second) = second {
            areas.push(Area {
                mirror: Some(at),
                ..second
            });
        }
    }
    WorkingOrder {
        note: SUGGESTED_ORDER.to_string(),
        areas,
    }
}

/// Which vertices have an area, and which creases an area lists.
struct Taken {
    placed: Vec<bool>,
    listed: Vec<bool>,
}

impl Taken {
    /// The area at vertex `v`, with the creases there no earlier area listed;
    /// none when an earlier area listed them all.
    fn area(
        &mut self,
        v: usize,
        vertices: &[Point],
        edges: &[[usize; 2]],
        reach: Option<usize>,
    ) -> Option<Area> {
        self.placed[v] = true;
        let mut creases = Vec::new();
        for (i, e) in edges.iter().enumerate() {
            if e.contains(&v) && !self.listed[i] {
                self.listed[i] = true;
                creases.push(SheetSegment::new(vertices[e[0]], vertices[e[1]]));
            }
        }
        (!creases.is_empty()).then(|| Area {
            vertex: vertices[v],
            mirror: None,
            reach,
            creases,
        })
    }
}

/// The symmetries of the square, other than the identity, that map the
/// sheet and its creases, letters kept, onto themselves.
fn pattern_symmetries(creased: &State) -> Vec<Symmetry> {
    let outline = creased.sheet().outline();
    let flat = runs(creased, |k| matches!(k, CreaseKind::Flat(_)));
    Symmetry::all()
        .filter(|&s| s != Symmetry::IDENTITY)
        .filter(|s| {
            outline
                .iter()
                .all(|&p| outline.iter().any(|&q| near(s.point(p), q)))
        })
        .filter(|s| {
            flat.iter().all(|r| {
                let (a, b) = (s.point(r.a), s.point(r.b));
                flat.iter().any(|t| {
                    t.kind == r.kind
                        && ((near(a, t.a) && near(b, t.b)) || (near(a, t.b) && near(b, t.a)))
                })
            })
        })
        .collect()
}

fn on_outline(outline: &[Point], p: Point) -> bool {
    outline.iter().enumerate().any(|(i, &a)| {
        let b = outline[(i + 1) % outline.len()];
        let e = [b[0] - a[0], b[1] - a[1]];
        let length = e[0].hypot(e[1]);
        length > 0.0 && ((e[0] * (p[1] - a[1]) - e[1] * (p[0] - a[0])) / length).abs() <= TOL
    })
}

fn near(p: Point, q: Point) -> bool {
    (p[0] - q[0]).hypot(p[1] - q[1]) <= TOL
}
