//! The sixteen ways one form of a square can stand for another (spec 6.3,
//! "allowing rotation, reflection, turn-over and swapping every mountain and
//! valley"): the eight symmetries of the square, each with or without the
//! paper's two sides exchanged.
//!
//! A turn-over is not among them: it changes only the view, which no form
//! comparison reads. Exchanging the sides is what swaps every letter, since
//! letters are front-relative.

use oristudio_fold::{CreaseKind, FoldRefusal, Isometry, Letter, State, StateParts};
use serde::{Deserialize, Serialize};

type Point = [f64; 2];

const CENTRE: Point = [0.5, 0.5];

/// A symmetry of the unit square about its centre: the mirror image
/// `x ↦ 1 − x` when `mirrored`, then `quarter_turns` counter-clockwise
/// quarter turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Symmetry {
    pub quarter_turns: u8,
    pub mirrored: bool,
}

impl Symmetry {
    pub const IDENTITY: Symmetry = Symmetry {
        quarter_turns: 0,
        mirrored: false,
    };

    pub fn all() -> impl Iterator<Item = Symmetry> {
        [false, true].into_iter().flat_map(|mirrored| {
            (0..4).map(move |quarter_turns| Symmetry {
                quarter_turns,
                mirrored,
            })
        })
    }

    /// The image of a sheet vector.
    pub fn vector(&self, v: [f64; 2]) -> [f64; 2] {
        let mut v = if self.mirrored { [-v[0], v[1]] } else { v };
        for _ in 0..self.quarter_turns % 4 {
            v = [-v[1], v[0]];
        }
        v
    }

    /// The image of a sheet point.
    pub fn point(&self, p: Point) -> Point {
        let v = self.vector([p[0] - CENTRE[0], p[1] - CENTRE[1]]);
        [CENTRE[0] + v[0], CENTRE[1] + v[1]]
    }
}

/// A symmetry, and whether the paper's sides are exchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Variant {
    pub symmetry: Symmetry,
    pub swapped: bool,
}

impl Variant {
    pub const IDENTITY: Variant = Variant {
        symmetry: Symmetry::IDENTITY,
        swapped: false,
    };

    /// All sixteen, the identity first.
    pub fn all() -> impl Iterator<Item = Variant> {
        [false, true]
            .into_iter()
            .flat_map(|swapped| Symmetry::all().map(move |symmetry| Variant { symmetry, swapped }))
    }

    pub fn point(&self, p: Point) -> Point {
        self.symmetry.point(p)
    }
}

/// `state` moved by `v`, built from its parts and not by any fold: every
/// sheet point mapped (face rings reversed by a mirror image, to stay
/// counter-clockwise), the root's isometry composed so that every face keeps
/// its side up under a symmetry and turns it under a swap, letters swapped
/// with the sides, and the layer order kept. The engine validates the
/// result as it validates any state.
pub fn transformed(state: &State, v: Variant) -> Result<State, FoldRefusal> {
    let parts = state.parts();
    let s = v.symmetry;
    let [l1, l2, t] = [
        s.vector([1.0, 0.0]),
        s.vector([0.0, 1.0]),
        s.point([0.0, 0.0]),
    ];
    let sigma = Isometry([l1[0], l2[0], t[0], l1[1], l2[1], t[1]]);
    let mut root_isometry = parts.root_isometry.after(&sigma.inverse());
    if s.mirrored {
        root_isometry = Isometry::MIRROR_X.after(&root_isometry);
    }
    if v.swapped {
        root_isometry = Isometry::MIRROR_X.after(&root_isometry);
    }
    let letter = |l: Letter| match (l, v.swapped) {
        (Letter::Mountain, true) => Letter::Valley,
        (Letter::Valley, true) => Letter::Mountain,
        (l, false) => l,
    };
    let mut faces = parts.faces.clone();
    if s.mirrored {
        for face in &mut faces {
            face.ring.reverse();
        }
    }
    let mut creases = parts.creases.clone();
    for crease in &mut creases {
        crease.kind = match crease.kind {
            CreaseKind::Folded(l) => CreaseKind::Folded(letter(l)),
            CreaseKind::Flat(l) => CreaseKind::Flat(letter(l)),
            CreaseKind::Border => CreaseKind::Border,
        };
    }
    let mut marks = parts.marks.clone();
    for mark in &mut marks {
        (mark.a, mark.b, mark.letter) = (s.point(mark.a), s.point(mark.b), letter(mark.letter));
    }
    State::make(StateParts {
        sheet: parts.sheet.clone(),
        vertices: parts.vertices.iter().map(|&p| s.point(p)).collect(),
        creases,
        faces,
        root: parts.root,
        root_isometry,
        order: parts.order.clone(),
        view: parts.view,
        step: parts.step,
        marks,
    })
}
