//! From a figure to shapes: the limits of the axes, the room that words need, and then every line and letter.

mod around;
mod bodies;
mod draw;
mod legend;
mod limits;
mod measure;

pub use bodies::FaceLook;
pub use draw::{Chart, Every, MarkerLook, MarkerStyle, Marks, Place, scenes};
pub use limits::{Extent, Limits, limits, limits_of_all};
pub(crate) use measure::wrap;
