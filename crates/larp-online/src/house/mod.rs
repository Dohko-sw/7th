//! Homes, in the game: the interior itself ([`scene`]), and for now a way to see one alone
//! ([`probe`]). See `docs/online-housing.md`.

pub mod night;
pub mod probe;
pub mod scene;
mod shapes;
mod storeys;

pub(crate) use shapes::bounds::stay_in;
pub(crate) use shapes::doors::{is_locked, near as doors_near};
pub(crate) use shapes::indoors::indoors;
pub(crate) use shapes::rooms::{self, Inside, Interior};
pub(crate) use shapes::signals::signals;

/// Where the title is, for the shapes. Nothing is read or changed before a home is asked for.
pub(crate) fn at(base: usize, size: usize) {
    shapes::at(base, size);
}
