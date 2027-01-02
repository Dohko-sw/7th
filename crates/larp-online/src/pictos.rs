//! The line drawings of the character editor's tiles, one for each kind of piece, and what is read
//! from a piece's name: which drawing it gets and the colour it says it has.

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, vd};
use larp_ui::views::Painter;
use seventh_proto::look::{
    BAG, BEARD, BOTTOM, DRESS, GLASSES, GLOVES, HAIR, HAIR_COLOUR, HAT, JACKET, MASK, SHIRT, SHOES, TOP, UNDERWEAR, WATCH,
};

use Ink::*;
use Mark::*;

/// The lines of the piece, its details, and the body under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ink {
    Line,
    Blue,
    Body,
}

type Points = &'static [[f32; 2]];

/// What a drawing is made of, within 12 units around its middle, down positive.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Mark {
    /// Straight from point to point, or a curve through them; the second of each, with its mirror
    /// image on the other side.
    Path(Ink, Points),
    Paths(Ink, Points),
    Curve(Ink, Points),
    Curves(Ink, Points),
    /// Across, down and the radius.
    Ring(Ink, [f32; 3]),
    /// The rectangle, its corners rounded.
    Frame(Ink, [f32; 4], f32),
}

pub(crate) type Picto = &'static [Mark];

const FACE: Mark = Curves(Body, &[[-5.0, -1.5], [-4.7, 3.4], [-2.7, 7.2], [0.0, 8.6]]);

const ORIGIN: Picto = &[
    Ring(Line, [0.0, -5.4, 3.6]),
    Curves(Line, &[[0.0, 1.2], [-4.6, 2.2], [-7.0, 5.6], [-7.4, 9.8]]),
    Path(Line, &[[-7.4, 9.8], [7.4, 9.8]]),
    Curve(Blue, &[[-2.6, 5.6], [-0.8, 7.2], [2.8, 3.8]]),
];
const NOTHING: Picto = &[Ring(Line, [0.0, 0.0, 8.4]), Path(Blue, &[[-5.9, 5.9], [5.9, -5.9]])];

// What Jason and Lucia sell: a leaf, a wrapped brick, tablets.
pub(crate) const LEAF: Picto = &[
    Path(Line, &[[0.0, 9.0], [0.0, -8.6]]),
    Curves(Line, &[[0.0, -8.6], [-2.4, -4.0], [-1.8, 0.0], [0.0, 3.4]]),
    Curves(Line, &[[0.0, 3.4], [-3.4, 1.6], [-7.6, -3.6], [-8.4, -5.0]]),
    Curves(Line, &[[-8.4, -5.0], [-4.4, -4.4], [-1.9, -0.8]]),
    Curves(Blue, &[[0.0, 5.0], [-3.4, 3.2], [-7.4, 4.0], [-4.2, 6.2], [0.0, 5.0]]),
];
pub(crate) const BRICK: Picto = &[
    Frame(Line, [-8.4, -5.4, 16.8, 10.8], 1.6),
    Path(Blue, &[[0.0, -5.4], [0.0, 5.4]]),
    Path(Blue, &[[-8.4, 0.0], [8.4, 0.0]]),
];
pub(crate) const PILLS: Picto = &[
    Ring(Line, [-4.2, 3.4, 4.4]),
    Path(Blue, &[[-7.0, 3.4], [-1.4, 3.4]]),
    Ring(Line, [4.4, -3.6, 4.4]),
    Path(Blue, &[[4.4, -6.4], [4.4, -0.8]]),
];

// What a gun shop sells, the barrels to the right.
pub(crate) const ROUNDS: Picto = &[
    Path(Line, &[[-8.0, 8.4], [-8.0, -2.0]]),
    Path(Line, &[[-4.0, 8.4], [-4.0, -2.0]]),
    Curve(Line, &[[-8.0, -2.0], [-7.4, -5.8], [-6.0, -8.4], [-4.6, -5.8], [-4.0, -2.0]]),
    Path(Line, &[[-2.0, 8.4], [-2.0, -2.0]]),
    Path(Line, &[[2.0, 8.4], [2.0, -2.0]]),
    Curve(Line, &[[-2.0, -2.0], [-1.4, -5.8], [0.0, -8.4], [1.4, -5.8], [2.0, -2.0]]),
    Path(Line, &[[4.0, 8.4], [4.0, -2.0]]),
    Path(Line, &[[8.0, 8.4], [8.0, -2.0]]),
    Curve(Line, &[[4.0, -2.0], [4.6, -5.8], [6.0, -8.4], [7.4, -5.8], [8.0, -2.0]]),
    Path(Line, &[[-8.0, 8.4], [8.0, 8.4]]),
    Path(Blue, &[[-8.0, 4.6], [-4.0, 4.6]]),
    Path(Blue, &[[-2.0, 4.6], [2.0, 4.6]]),
    Path(Blue, &[[4.0, 4.6], [8.0, 4.6]]),
];
pub(crate) const BOTTLE: Picto = &[
    Path(Line, &[[-1.8, -10.0], [1.8, -10.0], [1.8, -5.0]]),
    Path(Line, &[[-1.8, -10.0], [-1.8, -5.0]]),
    Curves(Line, &[[1.8, -5.0], [3.8, -2.4], [4.2, 0.4], [4.2, 9.6]]),
    Path(Line, &[[-4.2, 9.6], [4.2, 9.6]]),
    Path(Line, &[[-1.8, -7.6], [1.8, -7.6]]),
    Frame(Blue, [-4.2, 1.4, 8.4, 4.6], 0.4),
];
pub(crate) const MEAL: Picto = &[
    Curve(Line, &[[-8.8, -1.4], [-6.6, -6.0], [0.0, -8.0], [6.6, -6.0], [8.8, -1.4]]),
    Path(Line, &[[-8.8, -1.4], [8.8, -1.4]]),
    Curve(Blue, &[[-9.4, 1.6], [-6.0, 3.0], [-3.0, 1.2], [0.0, 3.0], [3.0, 1.2], [6.0, 3.0], [9.4, 1.6]]),
    Path(Line, &[[-8.8, 5.0], [8.8, 5.0], [7.4, 8.0], [-7.4, 8.0], [-8.8, 5.0]]),
];
pub(crate) const HANDGUN: Picto = &[
    Path(Line, &[[-8.6, -6.4], [9.0, -6.4], [9.0, -1.8], [1.6, -1.8], [0.6, 2.4], [-3.2, 2.4], [-4.8, 8.6], [-9.4, 8.6], [-7.2, -0.6], [-8.6, -6.4]]),
    Path(Blue, &[[-6.4, -3.8], [6.4, -3.8]]),
    Path(Blue, &[[-1.6, -1.6], [-1.2, 0.6]]),
];
pub(crate) const SMG: Picto = &[
    Path(Line, &[[-10.6, -4.6], [6.4, -4.6], [6.4, 0.0], [-10.6, 0.0], [-10.6, -4.6]]),
    Path(Line, &[[6.4, -3.0], [10.6, -3.0]]),
    Path(Line, &[[1.0, 0.0], [2.4, 9.4], [5.2, 9.0], [4.2, 0.0]]),
    Path(Line, &[[-6.4, 0.0], [-7.6, 6.6], [-4.2, 6.6], [-3.0, 0.0]]),
    Path(Blue, &[[-7.8, -2.4], [3.4, -2.4]]),
];
pub(crate) const SHOTGUN: Picto = &[
    Path(Line, &[[-3.4, -2.4], [11.2, -2.4]]),
    Path(Line, &[[-3.4, 0.6], [9.4, 0.6]]),
    Path(Line, &[[-3.4, -2.4], [-11.2, 1.8], [-10.4, 5.8], [-5.2, 2.6], [-3.4, 0.6]]),
    Path(Blue, &[[2.0, 2.6], [7.4, 2.6]]),
    Curve(Blue, &[[-3.4, 1.0], [-2.4, 3.2], [-0.6, 1.0]]),
];
pub(crate) const RIFLE: Picto = &[
    Path(Line, &[[-11.2, -2.2], [-5.4, -3.4], [5.4, -3.4], [5.4, 0.2], [-5.4, 0.2], [-11.2, 3.2], [-11.2, -2.2]]),
    Path(Line, &[[5.4, -1.8], [11.4, -1.8]]),
    Path(Line, &[[9.2, -1.8], [9.2, -4.4]]),
    Curve(Line, &[[0.0, 0.2], [0.8, 4.2], [3.2, 7.4]]),
    Curve(Line, &[[3.0, 0.2], [3.6, 3.2], [5.6, 5.8]]),
    Path(Line, &[[3.2, 7.4], [5.6, 5.8]]),
    Path(Line, &[[-4.0, 0.2], [-5.0, 5.0], [-2.6, 5.0], [-1.8, 0.2]]),
    Path(Blue, &[[-3.4, -1.6], [3.4, -1.6]]),
];
pub(crate) const SNIPER: Picto = &[
    Path(Line, &[[-11.4, 0.4], [-4.0, -1.0], [3.4, -1.0], [3.4, 1.4], [-4.4, 1.6], [-11.4, 5.0], [-11.4, 0.4]]),
    Path(Line, &[[3.4, 0.0], [11.6, 0.0]]),
    Path(Line, &[[6.4, 0.4], [4.8, 6.0]]),
    Path(Line, &[[6.4, 0.4], [8.0, 6.0]]),
    Frame(Blue, [-4.6, -6.0, 8.4, 2.8], 1.2),
    Path(Blue, &[[-2.0, -3.0], [-2.0, -1.2]]),
    Path(Blue, &[[1.4, -3.0], [1.4, -1.2]]),
];
pub(crate) const CROWBAR: Picto = &[
    Curve(Line, &[[-2.0, -5.0], [1.0, -9.0], [5.4, -8.0], [6.4, -4.4]]),
    Path(Line, &[[-2.0, -5.0], [-2.0, 6.6], [-4.6, 9.4]]),
    Path(Blue, &[[-2.0, -1.0], [-2.0, 3.4]]),
];
pub(crate) const SNAP: Picto = &[
    Path(Line, &[[-8.0, -5.0], [5.0, -5.0], [5.0, -1.0], [-2.4, -1.0], [-4.4, 8.4], [-9.0, 8.4], [-7.0, -1.0], [-8.0, -5.0]]),
    Path(Blue, &[[5.0, -3.4], [10.6, -3.4], [11.8, -4.8]]),
    Curve(Line, &[[-2.0, 3.4], [0.8, 3.2], [1.2, -0.6]]),
];
pub(crate) const DRILL: Picto = &[
    Frame(Line, [-8.0, -6.6, 10.6, 6.4], 1.8),
    Path(Line, &[[-5.4, -0.2], [-7.0, 8.4], [-2.4, 8.4], [-1.0, -0.2]]),
    Path(Blue, &[[2.6, -3.4], [9.4, -3.4]]),
];
pub(crate) const CLONER: Picto = &[
    Frame(Line, [-7.0, -3.0, 10.0, 11.6], 2.0),
    Path(Blue, &[[-4.2, 0.4], [0.2, 0.4]]),
    Curve(Blue, &[[2.0, -6.2], [5.0, -5.6], [6.4, -2.6]]),
    Curve(Line, &[[2.4, -9.6], [7.4, -8.4], [9.8, -3.0]]),
];
pub(crate) const BLADE: Picto = &[
    Path(Line, &[[-2.8, 3.8], [8.4, -8.4], [9.0, -4.4], [0.4, 6.6], [-2.8, 3.8]]),
    Path(Line, &[[-4.6, 2.2], [1.8, 8.4]]),
    Path(Line, &[[-2.6, 5.0], [-7.6, 10.0]]),
    Path(Blue, &[[0.6, 3.4], [6.8, -4.0]]),
];

const HAIR_SHORT: Picto = &[
    FACE,
    Curve(Line, &[[-5.2, 0.6], [-6.6, -4.0], [-3.8, -8.6], [1.6, -9.6], [6.0, -6.4], [5.2, 0.6]]),
    Curve(Line, &[[-5.2, 0.6], [-3.6, -3.2], [0.8, -3.4], [4.0, -4.4], [5.2, 0.6]]),
    Curve(Blue, &[[-2.6, -6.4], [0.6, -7.0], [3.2, -6.4]]),
];
const HAIR_MIDDLE: Picto = &[
    FACE,
    Curves(Line, &[[0.0, -9.6], [-5.2, -8.0], [-7.6, -2.5], [-7.8, 4.6]]),
    Curves(Line, &[[0.0, -5.0], [-3.8, -3.6], [-4.9, 0.0], [-4.9, 4.6]]),
    Paths(Line, &[[-7.8, 4.6], [-4.9, 4.6]]),
    Curves(Blue, &[[-5.6, -4.4], [-6.3, -1.4], [-6.4, 2.0]]),
];
const HAIR_LONG: Picto = &[
    FACE,
    Curves(Line, &[[0.0, -9.8], [-5.2, -8.2], [-7.4, -3.0], [-7.6, 4.0], [-9.0, 10.6]]),
    Curves(Line, &[[0.0, -5.0], [-3.8, -3.4], [-5.0, 1.0], [-4.7, 6.0], [-4.2, 10.6]]),
    Paths(Line, &[[-9.0, 10.6], [-4.2, 10.6]]),
    Curves(Blue, &[[-6.0, -3.4], [-6.3, 2.6], [-6.8, 8.0]]),
];
const HAIR_BUN: Picto = &[
    FACE,
    Ring(Line, [0.0, -8.8, 3.1]),
    Curve(Line, &[[-5.2, 0.4], [-4.8, -4.0], [0.0, -5.7], [4.8, -4.0], [5.2, 0.4]]),
    Curve(Line, &[[-5.2, 0.4], [-2.8, -2.2], [2.8, -2.2], [5.2, 0.4]]),
    Curve(Blue, &[[-1.2, -8.4], [0.0, -9.8], [1.3, -8.6]]),
];
const HAIR_TAIL: Picto = &[
    FACE,
    Curve(Line, &[[-5.2, 0.4], [-5.6, -5.0], [0.0, -8.8], [5.4, -5.4], [5.2, 0.4]]),
    Curve(Line, &[[-5.2, 0.4], [-2.6, -3.6], [2.6, -3.6], [5.2, 0.4]]),
    Curve(Line, &[[4.6, -6.6], [9.0, -6.8], [10.8, -1.0], [8.8, 7.4], [7.6, 2.4], [5.6, -1.8]]),
    Curve(Blue, &[[7.4, -4.4], [8.7, -1.0], [8.6, 3.0]]),
];
const HAIR_BRAIDS: Picto = &[
    FACE,
    Curve(Line, &[[-5.4, 0.0], [-5.8, -5.0], [0.0, -9.2], [5.8, -5.0], [5.4, 0.0]]),
    Curve(Line, &[[-5.4, 0.0], [-2.6, -3.8], [2.6, -3.8], [5.4, 0.0]]),
    Curves(Line, &[[-5.4, 0.0], [-7.4, 1.6], [-5.8, 3.4], [-7.8, 5.2], [-6.2, 7.0], [-7.6, 9.8]]),
    Paths(Blue, &[[-2.6, -7.4], [-2.4, -4.8]]),
    Path(Blue, &[[0.0, -8.4], [0.0, -5.0]]),
];
const HAIR_ROUND: Picto = &[
    Curves(Body, &[[-4.2, 0.4], [-4.0, 4.0], [-2.4, 7.6], [0.0, 9.0]]),
    Ring(Line, [0.0, -2.0, 8.4]),
    Curve(Line, &[[-4.2, 0.4], [-2.4, -2.4], [2.4, -2.4], [4.2, 0.4]]),
    Curve(Blue, &[[-5.0, -3.6], [-4.0, -5.0], [-2.8, -4.0]]),
    Curve(Blue, &[[-1.2, -6.6], [0.0, -7.8], [1.2, -6.6]]),
    Curve(Blue, &[[2.8, -4.0], [4.0, -5.0], [5.0, -3.6]]),
];
const HAIR_SPIKES: Picto = &[
    FACE,
    Path(Line, &[[-5.2, 0.0], [-7.4, -5.6], [-4.0, -5.2], [-3.2, -10.0], [0.2, -6.4], [3.6, -10.4], [4.2, -5.2], [7.4, -5.6], [5.2, 0.0]]),
    Curve(Line, &[[-5.2, 0.0], [-2.6, -2.8], [2.6, -2.8], [5.2, 0.0]]),
];
const HAIR_SHAVED: Picto = &[
    FACE,
    Curve(Line, &[[-5.0, -1.5], [-4.8, -5.8], [0.0, -8.8], [4.8, -5.8], [5.0, -1.5]]),
    Paths(Blue, &[[-2.4, -5.4], [-2.2, -4.8]]),
    Path(Blue, &[[0.0, -6.8], [0.0, -6.2]]),
    Path(Blue, &[[0.0, -4.0], [0.0, -3.4]]),
];

const SKULL: Mark = Curve(Body, &[[-5.4, -1.5], [-5.0, -6.0], [0.0, -9.0], [5.0, -6.0], [5.4, -1.5]]);
const BEARD_FULL: Picto = &[
    SKULL,
    Curves(Line, &[[-5.4, -1.5], [-5.9, 4.0], [-3.6, 9.0], [0.0, 10.6]]),
    Curves(Line, &[[-5.4, -1.5], [-3.8, 1.6], [-1.6, 1.2], [0.0, 2.0]]),
    Path(Line, &[[-1.7, 4.4], [1.7, 4.4]]),
    Paths(Blue, &[[-3.4, 4.6], [-2.7, 7.2]]),
];
const BEARD_CHIN: Picto = &[
    SKULL,
    Curves(Body, &[[-5.4, -1.5], [-4.9, 3.4], [-2.9, 7.0]]),
    Curves(Line, &[[0.0, 2.6], [-2.6, 3.2], [-2.8, 6.4], [-1.8, 9.6], [0.0, 10.6]]),
    Path(Line, &[[-1.0, 5.2], [1.0, 5.2]]),
    Path(Blue, &[[0.0, 7.2], [0.0, 8.8]]),
];
const MOUSTACHE: Picto = &[
    Curves(Line, &[[0.0, -1.6], [-3.0, -3.2], [-6.4, -0.6], [-10.4, -2.2]]),
    Curves(Line, &[[-10.4, -2.2], [-8.0, 3.0], [-3.2, 3.2], [0.0, 0.8]]),
    Curves(Blue, &[[-2.4, -0.6], [-4.8, 1.0], [-7.4, 0.9]]),
];

const CAP: Picto = &[
    Curve(Line, &[[-8.4, 3.0], [-7.6, -3.2], [-1.4, -7.4], [4.6, -4.2], [5.8, 3.0]]),
    Path(Line, &[[-8.4, 3.0], [5.8, 3.0]]),
    Curve(Line, &[[5.8, 3.0], [9.8, 3.2], [11.6, 5.4], [6.4, 5.4], [0.8, 3.0]]),
    Curve(Blue, &[[-1.4, -7.0], [0.4, -2.0], [0.2, 2.6]]),
];
const HAT_BRIM: Picto = &[
    Curves(Line, &[[0.0, -6.0], [-2.8, -7.2], [-5.0, -5.6], [-6.0, 2.2]]),
    Curve(Line, &[[-6.0, 2.2], [-11.2, 3.4], [-8.0, 6.0], [0.0, 7.0], [8.0, 6.0], [11.2, 3.4], [6.0, 2.2]]),
    Curve(Blue, &[[-5.8, 0.8], [0.0, 2.4], [5.8, 0.8]]),
];
const HAT_COWBOY: Picto = &[
    Curves(Line, &[[0.0, -5.4], [-2.8, -7.4], [-4.8, -5.6], [-5.8, 2.4]]),
    Curve(Line, &[[-5.8, 2.4], [-9.0, 1.6], [-11.6, -2.4], [-10.2, 4.0], [0.0, 7.2], [10.2, 4.0], [11.6, -2.4], [9.0, 1.6], [5.8, 2.4]]),
    Curve(Blue, &[[-5.6, 1.0], [0.0, 2.6], [5.6, 1.0]]),
];
const HAT_BUCKET: Picto = &[
    Curves(Line, &[[0.0, -6.8], [-4.0, -6.6], [-5.6, -5.0], [-6.6, 1.0]]),
    Paths(Line, &[[-6.6, 1.0], [-10.6, 5.6]]),
    Curve(Line, &[[-10.6, 5.6], [0.0, 8.4], [10.6, 5.6]]),
    Curve(Blue, &[[-6.6, 1.0], [0.0, 2.8], [6.6, 1.0]]),
];
const BEANIE: Picto = &[
    Curves(Line, &[[0.0, -8.2], [-5.0, -6.8], [-7.4, -2.0], [-7.4, 2.0]]),
    Frame(Line, [-8.6, 2.0, 17.2, 5.4], 2.0),
    Paths(Blue, &[[-4.2, 3.9], [-4.2, 5.5]]),
    Path(Blue, &[[0.0, 3.9], [0.0, 5.5]]),
];
const VISOR: Picto = &[
    Curve(Line, &[[-8.2, -0.6], [0.0, -4.0], [8.2, -0.6]]),
    Curve(Line, &[[-8.2, 3.2], [0.0, 0.0], [8.2, 3.2]]),
    Paths(Line, &[[-8.2, -0.6], [-8.2, 3.2]]),
    Curve(Line, &[[-8.2, 3.2], [-6.0, 7.2], [0.0, 8.6], [6.0, 7.2], [8.2, 3.2]]),
    Curve(Blue, &[[-4.4, 4.8], [0.0, 3.4], [4.4, 4.8]]),
];

const ARMS_OF: Mark = Curves(Body, &[[-9.8, -1.0], [-11.0, -2.0], [-11.6, -3.4]]);
const GLASSES_ROUND: Picto = &[
    ARMS_OF,
    Ring(Line, [-5.4, 0.0, 4.3]),
    Ring(Line, [5.4, 0.0, 4.3]),
    Curve(Line, &[[-1.2, -0.6], [0.0, -1.6], [1.2, -0.6]]),
    Path(Blue, &[[-6.8, 0.8], [-5.0, -1.6]]),
    Path(Blue, &[[4.0, 0.8], [5.8, -1.6]]),
];
const GLASSES_SQUARE: Picto = &[
    ARMS_OF,
    Frame(Line, [-9.8, -3.6, 8.2, 7.2], 2.0),
    Frame(Line, [1.6, -3.6, 8.2, 7.2], 2.0),
    Curve(Line, &[[-1.6, -1.2], [0.0, -2.0], [1.6, -1.2]]),
    Path(Blue, &[[-7.0, 1.0], [-5.0, -1.4]]),
    Path(Blue, &[[4.4, 1.0], [6.4, -1.4]]),
];
const GLASSES_WRAP: Picto = &[
    Curve(Line, &[[-11.2, -2.8], [0.0, -4.2], [11.2, -2.8]]),
    Curves(Line, &[[-11.2, -2.8], [-10.0, 2.6], [-4.4, 3.6], [0.0, 0.4]]),
    Curve(Blue, &[[-8.4, 0.2], [-6.0, -1.6], [-2.8, -2.0]]),
    Curve(Blue, &[[3.6, 0.2], [5.8, -1.6], [8.6, -1.8]]),
];

const FACE_MASK: Picto = &[
    Curves(Line, &[[0.0, -8.6], [-5.8, -7.2], [-7.2, -1.0], [-4.8, 6.0], [0.0, 9.6]]),
    Curves(Blue, &[[-5.0, -1.6], [-3.2, -3.0], [-1.4, -1.4], [-3.2, -0.6], [-5.0, -1.6]]),
    Path(Line, &[[-1.8, 4.8], [1.8, 4.8]]),
];

const TEE: Picto = &[
    Paths(Line, &[[-2.8, -8.2], [-6.4, -7.2], [-11.0, -2.6], [-8.0, 0.4], [-5.8, -1.6], [-5.8, 8.8], [0.0, 8.8]]),
    Curve(Line, &[[-2.8, -8.2], [0.0, -5.8], [2.8, -8.2]]),
    Paths(Blue, &[[-9.4, -3.0], [-6.8, -0.6]]),
];
const TEE_PRINT: Picto = &[
    Paths(Line, &[[-2.8, -8.2], [-6.4, -7.2], [-11.0, -2.6], [-8.0, 0.4], [-5.8, -1.6], [-5.8, 8.8], [0.0, 8.8]]),
    Curve(Line, &[[-2.8, -8.2], [0.0, -5.8], [2.8, -8.2]]),
    Frame(Blue, [-3.0, -2.2, 6.0, 5.0], 1.4),
];
const POLO: Picto = &[
    Paths(Line, &[[-3.0, -8.4], [-6.4, -7.2], [-11.0, -2.6], [-8.0, 0.4], [-5.8, -1.6], [-5.8, 8.8], [0.0, 8.8]]),
    Paths(Line, &[[-3.0, -8.4], [-3.4, -5.0], [0.0, -5.6], [-3.0, -8.4]]),
    Path(Blue, &[[0.0, -5.0], [0.0, -0.6]]),
];
const TANK: Picto = &[
    Curves(Line, &[[-4.8, -8.8], [-5.0, -4.8], [-6.6, -2.2]]),
    Paths(Line, &[[-6.6, -2.2], [-6.6, 8.8], [0.0, 8.8]]),
    Paths(Line, &[[-4.8, -8.8], [-2.6, -8.8]]),
    Curve(Line, &[[-2.6, -8.8], [-1.8, -5.2], [0.0, -4.0], [1.8, -5.2], [2.6, -8.8]]),
    Path(Blue, &[[-4.4, 6.2], [4.4, 6.2]]),
];
const SLEEVES: Mark = Paths(Line, &[[-3.0, -8.4], [-6.4, -7.2], [-10.8, 5.4], [-7.8, 6.4], [-5.6, 0.0], [-5.6, 9.0], [0.0, 9.0]]);
const BUTTONED: Picto = &[
    SLEEVES,
    Paths(Line, &[[-3.0, -8.4], [-3.4, -4.6], [0.0, -5.6], [-3.0, -8.4]]),
    Path(Blue, &[[0.0, -4.4], [0.0, 8.0]]),
];
const SWEATER: Picto = &[
    SLEEVES,
    Curve(Line, &[[-3.0, -8.4], [0.0, -6.0], [3.0, -8.4]]),
    Path(Blue, &[[-4.0, 6.6], [4.0, 6.6]]),
    Paths(Blue, &[[-9.8, 3.4], [-7.4, 4.2]]),
];
const HOODIE: Picto = &[
    SLEEVES,
    Curves(Line, &[[0.0, -11.2], [-3.4, -10.2], [-4.2, -7.8]]),
    Curve(Line, &[[-3.0, -8.4], [0.0, -5.0], [3.0, -8.4]]),
    Paths(Blue, &[[-1.4, -5.4], [-1.6, -1.8]]),
    Paths(Line, &[[0.0, 2.8], [-2.6, 2.8], [-3.8, 6.4], [0.0, 6.4]]),
];
const COAT: Picto = &[
    SLEEVES,
    Paths(Line, &[[-3.0, -8.4], [-3.6, -4.4], [0.0, 0.2]]),
    Path(Line, &[[0.0, 0.2], [0.0, 9.0]]),
    Paths(Blue, &[[-4.0, 4.4], [-1.8, 4.4]]),
];
const GOWN: Picto = &[
    Curves(Line, &[[-4.2, -10.2], [-4.4, -5.8], [-2.8, -1.8]]),
    Curves(Line, &[[-2.8, -1.8], [-5.0, 4.0], [-7.8, 10.0]]),
    Curve(Line, &[[-7.8, 10.0], [0.0, 10.9], [7.8, 10.0]]),
    Curve(Line, &[[-4.2, -10.2], [-2.6, -7.4], [0.0, -6.4], [2.6, -7.4], [4.2, -10.2]]),
    Path(Blue, &[[-2.6, -1.8], [2.6, -1.8]]),
    Paths(Blue, &[[-1.2, 2.4], [-2.4, 7.4]]),
];

const TROUSERS: Picto = &[
    Paths(Line, &[[0.0, -9.8], [-5.2, -9.8], [-6.6, 10.0], [-1.8, 10.0], [0.0, -2.6]]),
    Path(Blue, &[[-5.0, -7.2], [5.0, -7.2]]),
];
const CARGO: Picto = &[
    Paths(Line, &[[0.0, -9.8], [-5.2, -9.8], [-6.6, 10.0], [-1.8, 10.0], [0.0, -2.6]]),
    Path(Line, &[[-5.0, -7.2], [5.0, -7.2]]),
    Frame(Blue, [-6.0, 0.0, 3.4, 4.0], 0.8),
    Frame(Blue, [2.6, 0.0, 3.4, 4.0], 0.8),
];
const SHORTS: Picto = &[
    Paths(Line, &[[0.0, -6.6], [-6.0, -6.6], [-8.2, 5.8], [-1.4, 6.6], [0.0, 0.4]]),
    Path(Blue, &[[-5.6, -4.0], [5.6, -4.0]]),
];
const SKIRT: Picto = &[
    Paths(Line, &[[0.0, -8.0], [-4.6, -8.0], [-7.4, 7.6]]),
    Curve(Line, &[[-7.4, 7.6], [0.0, 8.8], [7.4, 7.6]]),
    Path(Blue, &[[-4.8, -5.4], [4.8, -5.4]]),
    Paths(Blue, &[[-1.6, -1.6], [-2.6, 5.0]]),
];

const BRIEFS: Picto = &[
    Paths(Line, &[[0.0, -5.0], [-8.4, -5.0], [-8.0, -1.4]]),
    Curves(Line, &[[-8.0, -1.4], [-4.2, 0.6], [-1.8, 5.4]]),
    Path(Line, &[[-1.8, 5.4], [1.8, 5.4]]),
    Path(Blue, &[[-6.0, -2.6], [6.0, -2.6]]),
];
const BOXERS: Picto = &[
    Paths(Line, &[[0.0, -6.0], [-7.0, -6.0], [-7.8, 5.0], [-1.2, 5.8], [0.0, 1.4]]),
    Path(Blue, &[[-6.8, -3.4], [6.8, -3.4]]),
];
const BRA: Picto = &[
    Paths(Line, &[[-5.6, -9.0], [-6.0, -2.6]]),
    Curves(Line, &[[-10.0, -0.6], [-6.0, -2.6], [-2.4, -0.6], [0.0, 1.4]]),
    Curves(Line, &[[-10.0, -0.6], [-8.6, 4.0], [-4.0, 5.2], [0.0, 1.4]]),
    Curves(Blue, &[[-7.4, 2.0], [-5.4, 3.0], [-3.2, 2.2]]),
];

const SNEAKER: Picto = &[
    Curve(Line, &[[-9.8, -5.6], [-7.0, -4.6], [-4.0, -5.4]]),
    Curve(Line, &[[-9.8, -5.6], [-9.0, -1.4], [-10.0, 3.6]]),
    Curve(Line, &[[-4.0, -5.4], [-1.4, -1.8], [3.6, 0.0], [8.8, 1.0], [10.4, 3.6]]),
    Frame(Line, [-10.8, 3.6, 21.8, 3.4], 1.6),
    Path(Blue, &[[-3.6, -0.8], [-1.6, -2.4]]),
    Path(Blue, &[[-1.0, 0.6], [1.0, -1.0]]),
];
const BOOT: Picto = &[
    Path(Line, &[[-6.8, -9.8], [1.4, -9.8]]),
    Curve(Line, &[[-6.8, -9.8], [-6.2, -2.0], [-7.2, 5.0]]),
    Curve(Line, &[[1.4, -9.8], [1.2, -2.6], [5.0, 0.4], [9.0, 2.0], [9.8, 5.0]]),
    Frame(Line, [-8.0, 5.0, 18.6, 3.4], 1.2),
    Path(Blue, &[[-1.8, -6.4], [1.2, -6.4]]),
    Path(Blue, &[[-1.8, -3.4], [1.2, -3.4]]),
];

const GLOVE: Picto = &[
    Curve(Line, &[[-5.6, 1.0], [-5.8, -4.2], [-4.4, -5.6], [-3.0, -4.2], [-2.8, 0.0]]),
    Curve(Line, &[[-2.8, 0.0], [-2.9, -7.2], [-1.4, -8.8], [0.0, -7.2], [0.1, 0.0]]),
    Curve(Line, &[[0.1, 0.0], [0.2, -6.6], [1.6, -8.0], [3.0, -6.6], [2.9, 0.2]]),
    Curve(Line, &[[2.9, 0.2], [3.2, -3.6], [4.5, -4.8], [5.8, -3.6], [5.6, 2.0]]),
    Curve(Line, &[[-5.6, 1.0], [-7.8, -1.0], [-9.4, -0.4], [-8.4, 2.6], [-4.6, 6.8]]),
    Path(Line, &[[5.6, 2.0], [4.6, 6.8], [4.6, 10.0], [-4.6, 10.0], [-4.6, 6.8]]),
    Path(Blue, &[[-2.6, 7.4], [2.6, 7.4]]),
];
const WATCH_FACE: Picto = &[
    Ring(Line, [0.0, 0.0, 5.6]),
    Paths(Line, &[[-3.2, -4.8], [-2.6, -10.6], [0.0, -10.6]]),
    Paths(Line, &[[-3.2, 4.8], [-2.6, 10.6], [0.0, 10.6]]),
    Path(Blue, &[[0.0, -3.0], [0.0, 0.0], [2.2, 1.4]]),
];
const DUFFEL: Picto = &[
    Frame(Line, [-10.8, -2.4, 21.6, 10.2], 3.6),
    Curve(Line, &[[-5.0, -2.4], [-3.8, -7.0], [0.0, -8.0], [3.8, -7.0], [5.0, -2.4]]),
    Paths(Blue, &[[-5.0, -0.8], [-5.0, 6.2]]),
];
const BACKPACK: Picto = &[
    Frame(Line, [-7.0, -6.4, 14.0, 16.2], 3.6),
    Curve(Line, &[[-2.8, -6.4], [-2.0, -9.2], [2.0, -9.2], [2.8, -6.4]]),
    Path(Line, &[[-7.0, -0.4], [7.0, -0.4]]),
    Frame(Blue, [-3.8, 2.4, 7.6, 4.6], 1.4),
];
const TATTOOED: Picto = &[
    Curves(Line, &[[0.0, -4.6], [-2.6, -8.2], [-6.8, -7.4], [-7.6, -2.6], [-4.6, 2.0]]),
    Paths(Line, &[[-3.4, 6.0], [0.0, 9.4]]),
    Curve(Blue, &[[-10.4, 4.4], [-5.0, 2.0], [0.0, 4.4], [5.0, 5.6], [10.4, 2.6]]),
    Curve(Blue, &[[-9.6, 7.4], [-5.0, 5.0], [0.0, 7.0], [5.0, 8.4], [9.6, 5.4]]),
];

pub(crate) fn origin() -> Picto {
    ORIGIN
}

pub(crate) fn nothing() -> Picto {
    NOTHING
}

/// The drawing of a piece, from the slot it is for and its French name.
pub(crate) fn of(slot: u8, name: &str) -> Picto {
    let is = |word: &str| name.contains(word);
    match slot {
        HAIR | HAIR_COLOUR if is("rasée") => HAIR_SHAVED,
        HAIR if is("afro") => HAIR_ROUND,
        HAIR if is("nattes") || is("dreadlocks") => HAIR_BRAIDS,
        HAIR if is("chignon") => HAIR_BUN,
        HAIR if is("queue-de-cheval") || is("couettes") => HAIR_TAIL,
        HAIR if is("crête") || is("épis") || is("houppe") => HAIR_SPIKES,
        HAIR if is("mi-longue") || is("carré") => HAIR_MIDDLE,
        HAIR if is("longue") || is("mulet") => HAIR_LONG,
        HAIR | HAIR_COLOUR => HAIR_SHORT,
        BEARD if is("Moustache") => MOUSTACHE,
        BEARD if is("Bouc") => BEARD_CHIN,
        BEARD => BEARD_FULL,
        HAT if is("cow-boy") => HAT_COWBOY,
        HAT if is("Casquette") => CAP,
        HAT if is("Bob") => HAT_BUCKET,
        HAT if is("Bonnet") => BEANIE,
        HAT if is("Visière") => VISOR,
        HAT => HAT_BRIM,
        GLASSES if is("carrées") => GLASSES_SQUARE,
        GLASSES if is("enveloppantes") => GLASSES_WRAP,
        GLASSES => GLASSES_ROUND,
        MASK => FACE_MASK,
        TOP if is("Débardeur") => TANK,
        TOP if is("Polo") => POLO,
        TOP if is("logo") || is("imprimé") => TEE_PRINT,
        TOP => TEE,
        SHIRT if is("Sweat") => SWEATER,
        SHIRT => BUTTONED,
        JACKET if is("capuche") => HOODIE,
        JACKET => COAT,
        DRESS => GOWN,
        BOTTOM if is("Jupe") => SKIRT,
        BOTTOM if is("Short") => SHORTS,
        BOTTOM if is("cargo") => CARGO,
        BOTTOM => TROUSERS,
        UNDERWEAR if is("Soutien-gorge") || is("Haut") => BRA,
        UNDERWEAR if is("Caleçon") => BOXERS,
        UNDERWEAR => BRIEFS,
        SHOES if is("Bottes") => BOOT,
        SHOES => SNEAKER,
        GLOVES => GLOVE,
        WATCH => WATCH_FACE,
        BAG if is("dos") => BACKPACK,
        BAG => DUFFEL,
        _ => TATTOOED,
    }
}

/// A smooth line through `points` (Catmull-Rom), as short straight ones.
fn smooth(points: Points) -> Vec<[f32; 2]> {
    const EACH: usize = 5;
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = vec![points[0]];
    for i in 0..points.len() as isize - 1 {
        let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        for n in 1..=EACH {
            let t = n as f32 / EACH as f32;
            out.push(std::array::from_fn(|k| {
                let (a, b, c, d) = (a[k], b[k], c[k], d[k]);
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t)
            }));
        }
    }
    out
}

/// Draws one around `c`, `unit` big, `alpha` strong.
pub(crate) fn draw(p: &mut Painter, picto: Picto, c: [f32; 2], unit: f32, alpha: f32) {
    let ink = |i: Ink| match i {
        Line => vd::TEXT,
        Blue => vd::ACCENT,
        Body => vd::TEXT_FAINT,
    }
    .alpha(alpha);
    let width = 1.05 * unit;
    let run = |p: &mut Painter, points: &[[f32; 2]], side: f32, color: Rgba| {
        for s in points.windows(2) {
            let at = |q: [f32; 2]| [c[0] + q[0] * side * unit, c[1] + q[1] * unit];
            p.segment(at(s[0]), at(s[1]), width, color);
        }
    };
    for mark in picto {
        match *mark {
            Path(i, points) => run(p, points, 1.0, ink(i)),
            Paths(i, points) => [1.0, -1.0].iter().for_each(|&side| run(p, points, side, ink(i))),
            Curve(i, points) => run(p, &smooth(points), 1.0, ink(i)),
            Curves(i, points) => {
                let points = smooth(points);
                [1.0, -1.0].iter().for_each(|&side| run(p, &points, side, ink(i)));
            }
            Ring(i, [x, y, r]) => frame(p, c, unit, [x - r, y - r, 2.0 * r, 2.0 * r], r, width, ink(i)),
            Frame(i, r, radius) => frame(p, c, unit, r, radius, width, ink(i)),
        }
    }
}

/// The outline of a rounded rectangle, its line centred on it as the others are.
fn frame(p: &mut Painter, c: [f32; 2], unit: f32, [x, y, w, h]: [f32; 4], radius: f32, width: f32, color: Rgba) {
    let r = Rect::new(c[0] + x * unit, c[1] + y * unit, w * unit, h * unit).inset(-width * 0.5, -width * 0.5);
    p.border(r, color, width, radius * unit + width * 0.5, None);
}

/// The colour a piece's name says it has.
pub(crate) fn tint(name: &str) -> Option<Rgba> {
    // "bleu marine" before "bleu".
    const TINTS: [(&str, u32); 18] = [
        ("marine", 0x1F2F5C),
        ("noir", 0x14161B),
        ("blanc", 0xF4F5F7),
        ("gris", 0x8B919C),
        ("bleu", 0x2F6FD6),
        ("rouge", 0xC9302C),
        ("vert", 0x2F9A4B),
        ("marron", 0x6E4527),
        ("kaki", 0xA8976A),
        ("olive", 0x66702F),
        ("rose", 0xEE86AE),
        ("jaune", 0xF2CB3B),
        ("orange", 0xEE7D24),
        ("violet", 0x7E45B8),
        ("crème", 0xEFE4C8),
        ("beige", 0xD8C3A0),
        ("doré", 0xD0A441),
        ("argenté", 0xC3C9D1),
    ];
    let hex = TINTS.iter().find(|(word, _)| name.split(' ').any(|w| w.starts_with(word)))?.1;
    Some(Rgba::hex(hex))
}

/// What a hair colour roughly looks like, light to dark: its name only says the family, so those of
/// one family differ a little and by no more than that.
pub(crate) fn hair(name: &str) -> [Rgba; 3] {
    const FAMILIES: [(&str, [u32; 3]); 8] = [
        ("noire", [0x45434C, 0x26252B, 0x121116]),
        ("brune", [0x8A5E40, 0x5F3D28, 0x382216]),
        ("blonde", [0xF0D79B, 0xD5AE66, 0xA27B3C]),
        ("rousse", [0xDD8145, 0xB4521F, 0x7A3012]),
        ("grise", [0xCDD1D7, 0x9A9FA8, 0x6A6F79]),
        ("claire", [0xF4E6C6, 0xDFC79A, 0xB99F72]),
        // Dyed, in any colour at all.
        ("teinte", [0xE469B0, 0x8A5BE0, 0x2FA8D8]),
        ("décolorée", [0xFBF7EA, 0xEDE4CC, 0xCFC3A4]),
    ];
    let family = FAMILIES.iter().find(|(word, _)| name.contains(word)).map_or(FAMILIES[1].1, |f| f.1);
    let number: u32 = name.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(1);
    let by = (number * 5 % 9) as f32 / 8.0 - 0.5;
    let to = Rgba::hex(if by < 0.0 { 0x000000 } else { 0xFFFFFF });
    family.map(|c| Rgba::hex(c).mix_srgb(to, by.abs() * 0.28))
}

#[cfg(test)]
mod tests {
    use super::*;
    use seventh_proto::look::SLOTS;
    use seventh_proto::wardrobe;

    #[test]
    fn every_piece_has_a_drawing_that_stays_within_its_tile() {
        for slot in 0..SLOTS as u8 {
            for man in [false, true] {
                for piece in wardrobe::pieces(slot, man) {
                    let picto = of(slot, piece.name);
                    for mark in picto {
                        let points: Vec<[f32; 2]> = match *mark {
                            Path(_, q) | Paths(_, q) => q.to_vec(),
                            Curve(_, q) | Curves(_, q) => smooth(q),
                            Ring(_, [x, y, r]) => vec![[x - r, y - r], [x + r, y + r]],
                            Frame(_, [x, y, w, h], _) => vec![[x, y], [x + w, y + h]],
                        };
                        assert!(points.iter().flatten().all(|v| v.abs() <= 12.5), "{}: {points:?}", piece.name);
                    }
                }
            }
        }
    }

    #[test]
    fn a_name_says_its_colour() {
        assert_eq!(tint("Chapeau bleu marine 3"), Some(Rgba::hex(0x1F2F5C)));
        assert_eq!(tint("Baskets blanches 12"), Some(Rgba::hex(0xF4F5F7)));
        assert_eq!(tint("Veste 4"), None);
        // Every hair colour is of a known family.
        for piece in wardrobe::pieces(HAIR_COLOUR, false) {
            let known = ["noire", "brune", "blonde", "rousse", "grise", "claire", "teinte", "décolorée"];
            assert!(known.iter().any(|w| piece.name.contains(w)), "{}", piece.name);
        }
        assert_ne!(hair("Couleur brune 1"), hair("Couleur brune 2"));
    }
}
