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
mod light;
mod matrix;
mod norm;
mod order;
mod scene;
mod setters;
mod space;
mod stat;
mod style;
mod text;
mod ticks;
mod triangles;
mod tween;

pub use animation::{Animation, Film, Frame, Transition, frames};
pub use artists::{
    Area, Arrows, Artist, BarOf, BarPlace, Barbs, Bars, Bars3, Blend, Boxes, ColorBar, Colors,
    Common, Contours, Edge, ErrorBars, Events, Every, Faces, Heat, Hexes, HistKind, HistLook,
    Length, Levels, Line, LineLabels, Mesh, Object, Patch, Pie, PieLabels, Pivot, Reading, Reduce,
    Scatter, Scope, Shaded, Shades, SharedBar, Sheet, Side, Sides, Stairs, Stand, Stems, Strands,
    Streams, Surface, Violins, Wedge, Wires,
};
pub use axes::{Align, Axes, Cell, Corner, Inset, Places, Spot};
pub use axis::{Axis, Ticks};
pub use backend::{About, FileFormat, Format, Image, Pixels, pdf};
pub use color::{Color, Paint};
pub use colormap::Colormap;
pub use contour::{Curve, Field, Grid};
pub use data::{Bins, Data, Histogram, bin_edges, histogram};
pub use easing::Easing;
pub use error::{Error, Result};
pub use figure::{Background, Figure, Output, Pasted, Share};
pub use font::{Font, FontSize};
pub use geom::{Path, Point, Rect, Step};
pub use grid::{Gaps, GridSpec, Panel, Tile, tiles};
pub use layout::{Chart, Extent, FaceLook, Light, Limits, MarkerLook, Marks, Place};
pub use legend::{Handle, Legend, Sample, Spacing};
pub use light::{LightBlend, LightSource};
pub use matrix::Matrix;
pub use norm::{FittedNorm, Norm, Spread};
pub use scene::{Picture, Scene, Shape, Stroke};
pub use space::{Camera, Placed, Space, View};
pub use stat::{
    Bandwidth, Baseline, BinRule, BoxStats, Counting, Cumulative, Detrend, HexBins, Histogram2,
    Histograms, Lags, Lattice, Mode, Spectra, Spectral, Steps, Streaming, ViolinStats, Whiskers,
    box_stats, coherence, correlate, cross_spectrum, hex_bins, histogram2, histograms,
    shares_up_to, spectra, stream_lines, violin_stats,
};
pub use style::{Dash, LineFormat, Look, Marker, Style, Turn};
pub use text::{Cut, Glyph, Letters, Spelled, Weight, check as check_words};
pub use ticks::{labels as tick_labels, round_ticks};
pub use triangles::Triangles;
