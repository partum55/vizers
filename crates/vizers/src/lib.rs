#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod animation;
mod arrow;
mod artists;
mod axes;
mod axis;
mod backend;
mod calendar;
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
mod hatch;
mod layout;
mod legend;
mod matrix;
mod norm;
mod order;
mod scale;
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
mod written;

pub use animation::{Animation, Film, Frame, Transition, frames};
pub use arrow::{Arrow, Body, Tip, Way};
pub use artists::{
    Across, Area, ArrowKey, Arrows, Artist, BarLabels, Bars, Bars3, Blend, Boxes, ColorBar,
    ColorScale, Common, Contours, Edge, Endless, ErrorBars, Every, Ground, Guide, Heat, KeyGround,
    KeySide, Length, Levels, Line, LineLabels, LineLook, Object, Panel, PanelShape, Patch, Patches,
    Pie, PieLabels, Pivot, Pointer, Scatter, Scope, Segments, Shaded, Shades, Sheet, Side, Spot,
    Stems, Surface, Table, TableCell, TablePlace, Text, Toward, Up, Violins, Wedge, WedgeWords,
    Wires,
};
pub use axes::{Align, Axes, Cell, Corner, EdgeAt, Inset, Places, Site, Spine};
pub use axis::{Axis, AxisSide, End, Mark, TickMarks, TickWay};
pub use backend::{About, FileFormat, Format, Image, pdf};
pub use calendar::{Calendar, Date, Words, Zone};
pub use color::{Color, Paint};
pub use colormap::Colormap;
pub use contour::{Curve, Grid};
pub use data::{Bins, Data, Histogram, histogram};
pub use easing::Easing;
pub use error::{Error, Result};
pub use figure::{Background, Figure, Output, Share};
pub use font::{Font, FontSize};
pub use geom::{Path, Point, Rect, Step};
pub use grid::{Gaps, GridSpec, Subfigure, Tile, tiles};
pub use hatch::Hatch;
pub use layout::{Chart, Extent, FaceLook, Limits, MarkerLook, MarkerStyle, Marks, Place};
pub use legend::{Handle, Legend, Sample, Spacing};
pub use matrix::Matrix;
pub use norm::{FittedNorm, Norm, Spread};
pub use scale::{Beyond, Scale, Warp};
pub use scene::{Clip, Picture, Scene, Shape, Stroke};
pub use settings::Settings;
pub use space::{Camera, Disc, Placed, Polar, Space, View};
pub use stat::{
    Bandwidth, Baseline, BoxStats, Steps, ViolinStats, Whiskers, box_stats, violin_stats,
};
pub use style::{Border, Dash, Fonts, LegendLook, LineFormat, Look, Marker, Style, Turn};
pub use text::{Cut, Glyph, Letters, Spelled, Weight, check as check_words};
pub use ticks::dates::{Rhythm, Unit};
pub use ticks::find::{Finder, Round, Ticks};
pub use ticks::write::{Writer, Writing};
pub use value::Value;
#[cfg(feature = "window")]
pub use window::Screen;
pub use window::{Act, Button, Key, Viewer};
pub use written::Written;
