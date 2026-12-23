//! The backwards search (spec 6.2, "Search direction" and "Search control").
//!
//! It starts at the finished form, asks every enabled family for its proven
//! last moves, and takes each move's parent as a new state, best first: the
//! fewest folded creases, then the simplest family, then a symmetric group
//! (the same move on mirror-image or rotated flaps, one search step), then
//! the outermost flaps. A visited set keyed by [`FormKey`] and confirmed by
//! [`same_form`] keeps each form once, and once for all its images under the
//! symmetries of the sheet that map the finished form to itself: a state and
//! its image have images of each other's subtrees, and the moves that undo
//! either explain the same number of the finished form's creases. A flat
//! sheet ends the search; a known base is a stop that is not searched past;
//! the state and time limits end it otherwise. Which state the plan is built from is the sequencer's choice
//! (spec 6.3).
//!
//! Everything is in a fixed order, and the clock only stops the search, so
//! the same input and state limit give the same result.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use oristudio_fold::State;
use oristudio_fold::anchor::SheetSegment;
use oristudio_geometry::TOL;

use crate::bases::{BaseMatch, KnownBases};
use crate::equality::{FormKey, Mode, same_form};
use crate::family::{Candidate, Family, same_segments};
use crate::plan::StopReason;
use crate::sequencer::{Clock, Limits};
use crate::symmetry::{Symmetry, Variant, transformed};

type Point = [f64; 2];

/// One searched or reached state.
#[derive(Debug, Clone)]
pub struct Node {
    pub state: State,
    /// The search step from this state toward the finished form; none for
    /// the finished form itself.
    pub link: Option<Link>,
    /// Proven moves from this state to the finished form.
    pub moves: usize,
    pub folded: usize,
    pub base: Option<BaseMatch>,
    pub searched: Searched,
}

impl Node {
    pub fn is_flat(&self) -> bool {
        self.folded == 0
    }
}

/// One search step: a move, or a symmetric group of copies of one move.
#[derive(Debug, Clone)]
pub struct Link {
    /// The node it leads to, one step nearer the finished form.
    pub toward: usize,
    /// The moves in the order they are folded: the first applies to this
    /// node's state, each later one to the state the one before lands. More
    /// than one only for a symmetric group, each copy proven on its own.
    pub moves: Vec<Candidate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Searched {
    /// The limits ended the search before this state, or it is a stop.
    NotYet,
    /// No enabled family proposes a proven last move here.
    NoMove,
    /// Every proven last move leads to a state already reached.
    AllVisited,
    Expanded,
}

#[derive(Debug)]
pub struct SearchResult {
    pub nodes: Vec<Node>,
    pub stop_reason: StopReason,
    /// Calls to the families: one per state searched, and one per copy a
    /// symmetric group proves.
    pub states: u64,
}

/// Best first, ascending.
type Priority = (usize, usize, u8, usize, usize);

/// Search backwards from `finished` until a flat sheet, the limits, or no
/// state is left: [`Search`] in one slice with no deadline.
pub fn search(
    finished: &State,
    flat: &[SheetSegment],
    bases: Option<&KnownBases>,
    limits: &Limits,
    clock: &dyn Clock,
) -> SearchResult {
    let mut search = Search::start(finished, flat, bases, clock);
    search.advance(limits, clock, f64::INFINITY);
    search.finish()
}

/// The backwards search, run in slices: each [`Search::advance`] searches
/// until a deadline, and the states it expands, in their order, do not
/// depend on where the slices fall.
pub struct Search<'a> {
    run: Run<'a>,
    started_ms: f64,
    /// Why the search is over, once it is.
    over: Option<StopReason>,
}

impl<'a> Search<'a> {
    /// Reach the finished form; a flat one is already the end.
    pub fn start(
        finished: &State,
        flat: &[SheetSegment],
        bases: Option<&'a KnownBases>,
        clock: &dyn Clock,
    ) -> Search<'a> {
        let started_ms = clock.now_ms();
        let mut run = Run {
            nodes: Vec::new(),
            visited: BTreeMap::new(),
            frontier: BinaryHeap::new(),
            bases,
            flat: flat.to_vec(),
            symmetries: symmetries_of(finished),
            states: 0,
        };
        let root = run.reach(finished.clone(), None, (0, 0, 0, 0));
        let over = run.nodes[root].is_flat().then_some(StopReason::Complete);
        Search {
            run,
            started_ms,
            over,
        }
    }

    /// Search until `until_ms` on `clock`, a limit, or the end. `Some` once
    /// the search is over, with why.
    pub fn advance(
        &mut self,
        limits: &Limits,
        clock: &dyn Clock,
        until_ms: f64,
    ) -> Option<StopReason> {
        if self.over.is_none() {
            self.over = self.run_until(limits, clock, until_ms);
        }
        self.over
    }

    /// The owner stopped the search: it is over, unless it already was.
    pub fn stop(&mut self) {
        self.over.get_or_insert(StopReason::Stopped);
    }

    /// Calls to the families so far ([`SearchResult::states`]).
    pub fn states(&self) -> u64 {
        self.run.states
    }

    /// What the search found. One finished while it was still running was
    /// stopped by its owner.
    pub fn finish(self) -> SearchResult {
        self.run.finish(self.over.unwrap_or(StopReason::Stopped))
    }

    /// The best state is taken off the frontier only to be expanded, so a
    /// slice that ends leaves it for the next.
    fn run_until(
        &mut self,
        limits: &Limits,
        clock: &dyn Clock,
        until_ms: f64,
    ) -> Option<StopReason> {
        let budget_ms = limits.time_budget.as_secs_f64() * 1000.0;
        while let Some(&Reverse((_, id))) = self.run.frontier.peek() {
            if self.run.states >= limits.max_states {
                return Some(StopReason::StateLimit);
            }
            let now = clock.now_ms();
            if now - self.started_ms >= budget_ms {
                return Some(StopReason::TimeLimit);
            }
            if now >= until_ms {
                return None;
            }
            self.run.frontier.pop();
            if self.run.expand(id, limits) {
                return Some(StopReason::Complete);
            }
        }
        Some(StopReason::Exhausted)
    }
}

struct Run<'a> {
    nodes: Vec<Node>,
    visited: BTreeMap<FormKey, Vec<usize>>,
    frontier: BinaryHeap<Reverse<(Priority, usize)>>,
    bases: Option<&'a KnownBases>,
    /// The pattern's `F` lines, along which an undo may crease.
    flat: Vec<SheetSegment>,
    /// The symmetries of the sheet, other than the identity, that map the
    /// finished form to itself.
    symmetries: Vec<Variant>,
    states: u64,
}

impl Run<'_> {
    fn finish(self, stop_reason: StopReason) -> SearchResult {
        SearchResult {
            nodes: self.nodes,
            stop_reason,
            states: self.states,
        }
    }

    /// Search one state. True when a flat sheet was reached.
    fn expand(&mut self, id: usize, limits: &Limits) -> bool {
        let state = self.nodes[id].state.clone();
        let mut found: Vec<(usize, Candidate)> = Vec::new();
        for (rank, family) in Family::ALL.iter().enumerate() {
            found.extend(
                family
                    .candidates(&state, &self.flat)
                    .into_iter()
                    .map(|c| (rank, c)),
            );
        }
        self.states += 1;
        if found.is_empty() {
            self.nodes[id].searched = Searched::NoMove;
            return false;
        }
        let mut new = 0;
        let groups = self.groups(&state, &found, limits);
        for (rank, moves) in groups {
            let outer = moves.last().map_or(0, |c| outer_depth(&state, c));
            if let Some(first) = moves.first() {
                let parent = first.parent.clone();
                let grouped = u8::from(moves.len() == 1);
                let before = self.nodes.len();
                let reached = self.reach(
                    parent,
                    Some(Link { toward: id, moves }),
                    (rank, grouped, outer, 0),
                );
                if reached >= before {
                    new += 1;
                    if self.nodes[reached].is_flat() {
                        self.nodes[id].searched = Searched::Expanded;
                        return true;
                    }
                }
            }
        }
        self.nodes[id].searched = if new == 0 {
            Searched::AllVisited
        } else {
            Searched::Expanded
        };
        false
    }

    /// Each candidate as a step of its own, and before them each symmetric
    /// group of copies of one move, the copies in folding order.
    fn groups(
        &mut self,
        state: &State,
        found: &[(usize, Candidate)],
        limits: &Limits,
    ) -> Vec<(usize, Vec<Candidate>)> {
        let mut out = Vec::new();
        let symmetries: Vec<Symmetry> = Symmetry::all()
            .filter(|&s| s != Symmetry::IDENTITY && maps_sheet(state, s))
            .collect();
        let mut grouped = vec![false; found.len()];
        for (i, (rank, first)) in found.iter().enumerate() {
            if grouped[i] {
                continue;
            }
            let partners: Vec<(usize, Symmetry)> = symmetries
                .iter()
                .filter_map(|&s| {
                    let image = mapped(&first.explains, s);
                    found
                        .iter()
                        .enumerate()
                        .find(|(j, (other, c))| {
                            *j != i
                                && !grouped[*j]
                                && other == rank
                                && same_segments(&c.explains, &image)
                                && same_letters(state, &first.explains, s)
                        })
                        .map(|(j, _)| (j, s))
                })
                .fold(Vec::new(), |mut kept, (j, s)| {
                    if !kept.iter().any(|&(k, _)| k == j) {
                        kept.push((j, s));
                    }
                    kept
                });
            if partners.is_empty() {
                continue;
            }
            let mut undone = vec![first.clone()];
            for &(_, s) in &partners {
                if self.states >= limits.max_states {
                    break;
                }
                let Some(last) = undone.last() else { break };
                let image = mapped(&first.explains, s);
                let family = Family::ALL[*rank];
                self.states += 1;
                let Some(copy) = family
                    .candidates_along(&last.parent, &image, &self.flat)
                    .into_iter()
                    .find(|c| same_segments(&c.explains, &image))
                else {
                    break;
                };
                undone.push(copy);
            }
            if undone.len() > 1 {
                grouped[i] = true;
                for &(j, _) in partners.iter().take(undone.len() - 1) {
                    grouped[j] = true;
                }
                undone.reverse();
                out.push((*rank, undone));
            }
        }
        out.extend(found.iter().map(|(rank, c)| (*rank, vec![c.clone()])));
        out
    }

    /// The node reached with `state`'s form or one of its images under
    /// [`Run::symmetries`].
    fn known(&self, state: &State, key: &FormKey) -> Option<usize> {
        let find = |s: &State, key: &FormKey| {
            self.visited
                .get(key)?
                .iter()
                .copied()
                .find(|&id| same_form(&self.nodes[id].state, s, Mode::Search).is_ok())
        };
        find(state, key).or_else(|| {
            self.symmetries.iter().find_map(|&v| {
                let key = FormKey::of_image(state, v);
                self.visited.contains_key(&key).then_some(())?;
                find(&transformed(state, v).ok()?, &key)
            })
        })
    }

    /// The node of `state`'s form: an existing one ([`Run::known`]), or a
    /// new one queued unless it is a stop.
    fn reach(
        &mut self,
        state: State,
        link: Option<Link>,
        rest: (usize, u8, usize, usize),
    ) -> usize {
        let key = FormKey::of(&state);
        if let Some(id) = self.known(&state, &key) {
            return id;
        }
        let counts = state.crease_counts();
        let folded = counts.mountain + counts.valley;
        let moves = link
            .as_ref()
            .map_or(0, |l| self.nodes[l.toward].moves + l.moves.len());
        let base = if folded == 0 {
            None
        } else {
            self.bases.and_then(|b| b.find(&state))
        };
        let id = self.nodes.len();
        let stop = base.is_some() || folded == 0;
        self.nodes.push(Node {
            state,
            link,
            moves,
            folded,
            base,
            searched: Searched::NotYet,
        });
        self.visited.entry(key).or_default().push(id);
        if !stop {
            let (rank, grouped, outer, _) = rest;
            self.frontier
                .push(Reverse(((folded, rank, grouped, outer, id), id)));
        }
        id
    }
}

/// How deep under the outside of its stack the move's paper lies in the
/// child: 0 for a flap on the top or bottom layer.
fn outer_depth(child: &State, candidate: &Candidate) -> usize {
    candidate
        .explains
        .iter()
        .flat_map(|s| {
            let middle = s.at(0.5);
            let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
            let length = dx.hypot(dy).max(TOL);
            let normal = [-dy / length * 1e-3, dx / length * 1e-3];
            [1.0, -1.0].map(|k| [middle[0] + k * normal[0], middle[1] + k * normal[1]])
        })
        .filter_map(|p| {
            let face = child.face_at(p)?;
            let stack = child.stack_at(child.image_of(p)?)?;
            let at = stack.iter().position(|&f| f == face)?;
            Some(at.min(stack.len() - 1 - at))
        })
        .min()
        .unwrap_or(0)
}

/// Whether the creases `segments` name have the letters of their images
/// under `s`: a mirror image or a turn keeps the paper's sides, so a copy
/// of a move folds the same letters. Whether the viewer calls it a valley
/// or a mountain depends on which side of it the root face lies.
fn same_letters(state: &State, segments: &[SheetSegment], s: Symmetry) -> bool {
    segments.iter().all(|seg| {
        let image = SheetSegment::new(s.point(seg.a), s.point(seg.b));
        let kind = |segment: &SheetSegment| state.crease_at(segment.at(0.5)).map(|c| c.kind);
        kind(seg).is_some() && kind(seg) == kind(&image)
    })
}

fn symmetries_of(finished: &State) -> Vec<Variant> {
    Symmetry::all()
        .filter(|&s| s != Symmetry::IDENTITY && maps_sheet(finished, s))
        .map(|symmetry| Variant {
            symmetry,
            swapped: false,
        })
        .filter(|&v| {
            transformed(finished, v)
                .is_ok_and(|image| same_form(&image, finished, Mode::Search).is_ok())
        })
        .collect()
}

fn maps_sheet(state: &State, s: Symmetry) -> bool {
    let outline = state.sheet().outline();
    outline
        .iter()
        .all(|&p| outline.iter().any(|&q| near(s.point(p), q)))
}

fn mapped(segments: &[SheetSegment], s: Symmetry) -> Vec<SheetSegment> {
    segments
        .iter()
        .map(|seg| SheetSegment::new(s.point(seg.a), s.point(seg.b)))
        .collect()
}

fn near(p: Point, q: Point) -> bool {
    (p[0] - q[0]).hypot(p[1] - q[1]) <= TOL
}
