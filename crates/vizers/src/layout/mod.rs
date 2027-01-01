//! From a figure to shapes: the limits of the axes, the room that words need, and then every line and letter.

mod around;
mod bars;
mod bodies;
mod draw;
mod frame;
mod legend;
mod limits;
mod measure;
mod numbers;
mod polar;

pub use bodies::FaceLook;
pub use draw::{Chart, MarkerLook, MarkerStyle, Marks, Place, marks, places, scenes};
pub use limits::{Extent, Limits, limits, limits_of_all, together};
pub(crate) use measure::wrap;
