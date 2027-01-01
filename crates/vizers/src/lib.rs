#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod animation;
mod artists;
mod axes;
mod axis;
mod backend;
mod color;
#[rustfmt::skip]
mod color_names;
mod colormap;
mod contour;
mod data;
mod error;
mod figure;
mod geom;
mod layout;
mod matrix;
mod norm;
mod order;
mod scene;
mod space;
mod style;
mod text;
mod ticks;

pub use animation::{Animation, Frame, frames};
pub use artists::{
    Arrows, Artist, Bars, Blend, ColorBar, Common, Contours, Heat, Length, Levels, Line,
    LineLabels, Object, Pivot, Scatter, Scope, Shaded, Shades,
};
pub use axes::{Align, Axes, Cell, Corner, Legend};
pub use axis::{Axis, Ticks};
pub use backend::Image;
pub use color::{Color, Paint};
pub use colormap::Colormap;
pub use contour::{Curve, Grid};
pub use data::{Bins, Data, Histogram, histogram};
pub use error::{Error, Result};
pub use figure::Figure;
pub use geom::{Path, Point, Rect, Step};
pub use layout::{Chart, Extent, FaceLook, Limits, MarkerLook, Marks, Place};
pub use matrix::Matrix;
pub use norm::{FittedNorm, Norm, Spread};
pub use scene::{Picture, Scene, Shape, Stroke};
pub use space::{Camera, Placed, Space, View};
pub use style::{Dash, Look, Marker, Style};
