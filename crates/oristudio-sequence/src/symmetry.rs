//! The sixteen ways one form of a square can stand for another (spec 6.3,
//! "allowing rotation, reflection, turn-over and swapping every mountain and
//! valley"): the eight symmetries of the square, each with or without the
//! paper's two sides exchanged.
//!
//! A turn-over is not among them: it changes only the view, which no form
//! comparison reads. Exchanging the sides is what swaps every letter, since
//! letters are front-relative.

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
