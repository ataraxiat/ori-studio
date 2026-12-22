//! Locating creases (spec 6.5): how a crease is found by folding, and how
//! sure that is.
//!
//! Each crease belongs to the first of three groups that applies:
//!
//! 1. [`folded`]: made by a move on the folded model, with a clean reference
//!    ("fold the edge to the centre line").
//! 2. [`precrease`]: precreased on the flat sheet, exactly, by the References
//!    planner run on those lines only.
//! 3. A judgement fold: no exact construction was found, so the step shows the
//!    closest construction and its error, labelled "Approximate", or the target
//!    picture, labelled "By eye" ([`model::How`]).
//!
//! Which crease belongs to which group, and the rounds that settle it, are the
//! integration's. This module supplies the three locators, the types they
//! return and the wording check over what they say.

pub mod folded;
pub mod judge;
pub mod model;
pub mod precrease;
pub mod wording;

pub use folded::{FoldTarget, Located, Taint, find_reference, judge_on_folded, locate};
pub use model::{
    Accuracy, BuildError, Construction, ConstructionError, Counts, CreasingError, CreasingPlan,
    CreasingStep, Description, ExactPart, ExactRef, How, Lettering, Made, Mark, PaperSide, Part,
    PlanBuilder, PointLetter, Role, StepId, StepSpec,
};
pub use precrease::{PrecreaseError, PrecreaseOptions, Requested, plan_precreases};
pub use wording::{WordingError, check_description, check_instruction, check_label};
