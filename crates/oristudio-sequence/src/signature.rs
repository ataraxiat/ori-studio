//! Spec 6.2, "Derive move signatures from examples": how to undo a move is
//! read from what the engine's move did to the creases, not from a textbook.
//!
//! [`undo`] turns a step's `CreaseDiff` into the crease changes that take
//! the child back: a crease the move added is opened, a reversed one gets
//! its other letter back, an unfolded one folds again with the letter it
//! remembers, and a refolded one is opened. A flat crease whose remembered
//! letter changed is left alone: the search ignores flat creases.

use oristudio_fold::{CollapseCrease, CollapseTo, CreaseDiff, CreaseKind, EdgeId, Letter, State};

use crate::prove::{Forward, Unproven};

/// The crease changes that undo the step from `parent` to `child`, each a
/// stretch of the child's creases.
pub fn undo(parent: &State, child: &State) -> Vec<CollapseCrease> {
    undo_diff(child, &parent.crease_diff(child))
}

/// [`undo`] for a diff already read.
pub fn undo_diff(child: &State, diff: &CreaseDiff) -> Vec<CollapseCrease> {
    let change = |id: EdgeId, to: CollapseTo| {
        let crease = child.creases().iter().find(|c| c.id == id)?;
        let [a, b] = crease.vertices.map(|v| child.vertices()[v.0 as usize]);
        Some(CollapseCrease {
            a,
            b,
            to,
            angle: None,
        })
    };
    let letter = |l: Letter| match l {
        Letter::Mountain => CollapseTo::Mountain,
        Letter::Valley => CollapseTo::Valley,
    };
    let other = |l: Letter| match l {
        Letter::Mountain => CollapseTo::Valley,
        Letter::Valley => CollapseTo::Mountain,
    };
    let kind = |id: EdgeId| child.creases().iter().find(|c| c.id == id).map(|c| c.kind);
    let mut changes = Vec::new();
    changes.extend(
        diff.added
            .iter()
            .filter_map(|&id| change(id, CollapseTo::Open)),
    );
    changes.extend(diff.reversed.iter().filter_map(|&id| match kind(id)? {
        CreaseKind::Folded(now) => change(id, other(now)),
        CreaseKind::Flat(_) | CreaseKind::Border => None,
    }));
    changes.extend(diff.unfolded.iter().filter_map(|&id| match kind(id)? {
        CreaseKind::Flat(remembered) => change(id, letter(remembered)),
        CreaseKind::Folded(_) | CreaseKind::Border => None,
    }));
    changes.extend(
        diff.refolded
            .iter()
            .filter_map(|refold| change(refold.edge, CollapseTo::Open)),
    );
    changes
}

/// One forward move performed, and what it did to the creases.
#[derive(Debug, Clone)]
pub struct Example {
    pub forward: Forward,
    pub child: State,
    pub diff: CreaseDiff,
    pub undo: Vec<CollapseCrease>,
}

/// Perform `forward` on `parent` (every landing, at most `cap` per question)
/// and read each landing's signature.
pub fn examples(parent: &State, forward: &Forward, cap: usize) -> Result<Vec<Example>, Unproven> {
    Ok(forward
        .landings(parent, cap)?
        .into_iter()
        .map(|(forward, child)| {
            let diff = parent.crease_diff(&child);
            let undo = undo_diff(&child, &diff);
            Example {
                forward,
                child,
                diff,
                undo,
            }
        })
        .collect())
}
