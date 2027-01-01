//! From a figure to shapes: the limits of the axes, the room that words need, and then every line and letter.

mod around;
mod bodies;
mod draw;
mod limits;
mod measure;

pub use bodies::FaceLook;
pub use draw::{Chart, MarkerLook, Marks, Place, scene};
pub use limits::{Extent, Limits, limits};
pub(crate) use measure::wrap;
