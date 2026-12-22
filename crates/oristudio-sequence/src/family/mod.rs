//! Move families (spec 6.2, "Move families, in build order"): each proposes
//! last moves of a child from its folded lines and layers, undoes them to
//! candidate parents, and keeps only the parents a forward move proves.

pub mod plain;

use oristudio_fold::State;
use oristudio_fold::anchor::SheetSegment;

use crate::plan::MoveFamily;
use crate::prove::Forward;

/// A proven last move.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub family: MoveFamily,
    pub parent: State,
    /// Lands on the child from `parent`, with the choices a replay needs.
    pub forward: Forward,
    /// The child's creases the move folds: folded in the child and not in
    /// the parent, by their sheet segments.
    pub explains: Vec<SheetSegment>,
}
