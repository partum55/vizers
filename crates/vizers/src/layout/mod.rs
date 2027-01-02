//! From a figure to shapes: the limits of the axes, the room that words need, and then every line and letter.

mod around;
mod bodies;
mod divided;
mod draw;
mod fit;
mod frame;
mod globe;
mod legend;
mod limits;
mod measure;
mod numbers;
mod polar;
mod rails;

pub use bodies::{FaceLook, Light};
pub use draw::{Chart, MarkerLook, MarkerStyle, Marks, Place, bar_place, marks, places, scenes};
pub(crate) use draw::{Whole, ask};
pub use limits::{Extent, Limits, limits, limits_of_all, together};
pub(crate) use measure::{SIDE_GAP, wrap};
