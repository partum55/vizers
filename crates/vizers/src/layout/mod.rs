//! From a figure to shapes: the limits of the axes, the room that words need, and then every line and letter.

mod draw;
mod limits;
mod measure;

pub use draw::{Chart, MarkerLook, Marks, Place, scene};
pub use limits::{Extent, Limits, limits};
