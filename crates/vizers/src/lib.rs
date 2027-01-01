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
mod easing;
mod error;
mod figure;
mod font;
mod geom;
mod grid;
mod layout;
mod legend;
mod matrix;
mod norm;
mod order;
mod scene;
mod setters;
mod settings;
mod space;
mod stat;
mod style;
mod text;
mod ticks;
mod tween;
mod value;
mod window;

pub use animation::{Animation, Film, Frame, Transition, frames};
pub use artists::{
    Area, Arrows, Artist, Bars, Bars3, Blend, Boxes, ColorBar, Common, Contours, ErrorBars, Every,
    Heat, Length, Levels, Line, LineLabels, Object, Patch, Pie, PieLabels, Pivot, Scatter, Scope,
    Shaded, Shades, Sheet, Side, Stems, Surface, Violins, Wedge, Wires,
};
pub use axes::{Align, Axes, Cell, Corner, Inset, Places, Spot};
pub use axis::{Axis, Ticks};
pub use backend::{About, FileFormat, Format, Image, pdf};
pub use color::{Color, Paint};
pub use colormap::Colormap;
pub use contour::{Curve, Grid};
pub use data::{Bins, Data, Histogram, histogram};
pub use easing::Easing;
pub use error::{Error, Result};
pub use figure::{Background, Figure, Output, Share};
pub use font::{Font, FontSize};
pub use geom::{Path, Point, Rect, Step};
pub use grid::{Gaps, GridSpec, Panel, Tile, tiles};
pub use layout::{Chart, Extent, FaceLook, Limits, MarkerLook, Marks, Place};
pub use legend::{Handle, Legend, Sample, Spacing};
pub use matrix::Matrix;
pub use norm::{FittedNorm, Norm, Spread};
pub use scene::{Picture, Scene, Shape, Stroke};
pub use settings::Settings;
pub use space::{Camera, Placed, Space, View};
pub use stat::{
    Bandwidth, Baseline, BoxStats, Steps, ViolinStats, Whiskers, box_stats, violin_stats,
};
pub use style::{Border, Dash, Fonts, LegendLook, LineFormat, Look, Marker, Style, Turn};
pub use text::{Cut, Glyph, Letters, Spelled, Weight, check as check_words};
pub use value::Value;
#[cfg(feature = "window")]
pub use window::Screen;
pub use window::{Act, Button, Key, Viewer};
