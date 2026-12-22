//! Spec 6.6: the final proof. A plan is replayed from a blank sheet by the
//! engine, each step's landing checked against the state the plan says it
//! reaches, and the last against the finished form. Any failure makes the
//! plan invalid.
//!
//! A step's landing is compared as the search compared it (flat creases and
//! the view ignored), because the search's states do not carry the plan's
//! precreases. The last state is compared with [`Mode::Replay`]: only the
//! view is ignored. The flat creases and crease marks allowed beside the
//! finished form's are those the plan's own precrease steps made, found by
//! the step that made them, and the crease pattern's own flat lines (FOLD
//! `F`), which are no target of the finished form (plan decision 18) but
//! say the design has those creases: a move that opens a crease leaves it
//! flat, and a plan may leave one only where the pattern has one.

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{CreaseKind, State};

use crate::equality::{FormDifference, Mode, same_form};
use crate::plan_op::{OpRefusal, PlanOp};

/// One operation of the plan, and the state it should reach, when the plan
/// knows one.
#[derive(Debug, Clone, Copy)]
pub struct ProofStep<'a> {
    pub op: &'a PlanOp,
    pub lands: Option<&'a State>,
}

/// A passed replay: the blank sheet and every state after it, and what the
/// comparison with the finished form allowed: the precreases, then the
/// pattern's flat lines.
#[derive(Debug, Clone)]
pub struct Replayed {
    pub states: Vec<State>,
    pub allowed: Vec<SheetSegment>,
}

/// Why a plan is invalid, with the index of the step where it failed: past
/// the last step for a replay that ends on another form.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProofFailure {
    #[error("step {step}: {refusal}")]
    Refused { step: usize, refusal: OpRefusal },
    #[error("step {step} lands another form than the plan says: {difference}")]
    Landed {
        step: usize,
        difference: FormDifference,
    },
    #[error("the replay ends on another form than the finished one: {difference}")]
    Finished {
        step: usize,
        difference: FormDifference,
    },
}

impl ProofFailure {
    pub fn step(&self) -> usize {
        match self {
            ProofFailure::Refused { step, .. }
            | ProofFailure::Landed { step, .. }
            | ProofFailure::Finished { step, .. } => *step,
        }
    }
}

/// Replay `steps` from `blank` and require `finished` at the end, allowing
/// beside its creases the plan's precreases and the pattern's `flat` lines.
pub fn final_proof(
    blank: &State,
    steps: &[ProofStep<'_>],
    finished: &State,
    flat: &[SheetSegment],
) -> Result<Replayed, ProofFailure> {
    let mut states = vec![blank.clone()];
    let mut allowed = Vec::new();
    for (step, proof_step) in steps.iter().enumerate() {
        let Some(last) = states.last() else {
            break;
        };
        let next = proof_step
            .op
            .apply(last)
            .map_err(|refusal| ProofFailure::Refused { step, refusal })?;
        if let Some(lands) = proof_step.lands {
            same_form(&next, lands, Mode::Search)
                .map_err(|difference| ProofFailure::Landed { step, difference })?;
        }
        if matches!(proof_step.op, PlanOp::Precrease { .. }) {
            allowed.extend(made_by(&next, next.step()));
        }
        states.push(next);
    }
    let last = states.last().unwrap_or(blank);
    allowed.extend_from_slice(flat);
    same_form(last, finished, Mode::Replay { allowed: &allowed }).map_err(|difference| {
        ProofFailure::Finished {
            step: steps.len(),
            difference,
        }
    })?;
    Ok(Replayed { states, allowed })
}

/// The flat creases and crease marks of `state` made at `step`, read when
/// it is made: a later collapse re-imports the paper and dates every mark
/// it carries to itself.
fn made_by(state: &State, step: u32) -> Vec<SheetSegment> {
    let vertices = state.vertices();
    let creases = state
        .creases()
        .iter()
        .filter(|c| matches!(c.kind, CreaseKind::Flat(_)) && c.made_at == step)
        .map(|c| {
            let [a, b] = c.vertices.map(|v| vertices[v.0 as usize]);
            SheetSegment::new(a, b)
        });
    let marks = state
        .crease_marks()
        .iter()
        .filter(|m| m.made_at == step)
        .map(|m| m.segment());
    creases.chain(marks).collect()
}
