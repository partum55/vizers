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
mod data;
mod easing;
mod error;
mod figure;
mod geom;
mod layout;
mod order;
mod scene;
mod space;
mod style;
mod text;
mod ticks;
mod tween;

pub use animation::{Animation, Film, Frame, Transition, frames};
pub use artists::{Artist, Bars, Common, Line, Object, Scatter, Scope};
pub use axes::{Align, Axes, Cell, Corner, Legend};
pub use axis::{Axis, Ticks};
pub use backend::{Format, Image};
pub use color::{Color, Paint};
pub use colormap::Colormap;
pub use data::{Bins, Data, Histogram, histogram};
pub use easing::Easing;
pub use error::{Error, Result};
pub use figure::Figure;
pub use geom::{Path, Point, Rect, Step};
pub use layout::{Chart, Extent, FaceLook, Limits, MarkerLook, Marks, Place};
pub use scene::{Picture, Scene, Shape, Stroke};
pub use space::{Camera, Placed, Space, View};
pub use style::{Dash, Look, Marker, Style};
