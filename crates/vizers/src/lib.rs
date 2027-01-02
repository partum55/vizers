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
mod divider;
mod easing;
mod effects;
mod error;
mod figure;
mod font;

mod geom;
mod grid;
mod hatch;
mod layout;
mod legend;
mod light;
mod matrix;
mod norm;
mod order;
mod outline;
mod plane;
mod rail;
mod scale;
mod scene;
mod setters;
mod settings;
mod sign;
mod sketch;
mod space;
mod stat;
mod style;
mod surround;
mod text;
mod ticks;
mod transform;
mod triangles;
mod tween;
mod value;
mod window;
mod written;

pub use animation::{Animation, Film, Frame, Transition, frames};
pub use arrow::{Arrow, Body, Dart, Tip, Way};
pub use artists::{
    Across, Along, Area, ArrowHalf, ArrowHead, ArrowKey, ArrowUnit, Arrows, Artist, BarLabels,
    BarOf, BarPlace, Barbs, Bars, Bars3, Blend, BoxPart, Boxes, Clipping, ColorBar, Colors, Common,
    Contours, DartSizes, Edge, Endless, ErrorBars, Events, Every, Faces, Ground, Guide, Heat,
    Hexes, HistKind, HistLook, Item, KeyGround, KeySide, Length, Levels, Line, LineLabels,
    LineLook, Link, LinkWay, Mesh, Nest, NestSeat, Object, Pack, Panel, Patch, Patches, Pie,
    PieLabels, Pivot, Pointer, Reading, Reduce, Region, Scatter, Scope, Segments, Shaded, Shades,
    Shadow, ShapeUnit, Shapes, SharedBar, Sheet, Side, Sides, Spot, Stairs, Stand, Stems, Strands,
    Streams, Surface, Table, TableCell, TablePlace, Text, Toward, Up, ViolinPart, Violins, Wedge,
    WedgeWords, Wires, grid_places,
};
pub use axes::{Align, Axes, Cell, Corner, EdgeAt, Inset, Places, Site, Spine, Title, TitleLook};
pub use axis::{Axis, AxisSide, End, GridLook, Mark, TickMarks, TickWay};
pub use backend::{About, FileFormat, Format, Image, Pixels, pdf};
pub use calendar::{Calendar, Date, Words, Zone};
pub use color::{Color, Paint};
pub use colormap::{Colormap, Turns};
pub use contour::{Curve, Field, Grid};
pub use data::{Bins, Data, Histogram, bin_edges, histogram};
pub use divider::{
    Anchored, BarsFor, Divided, Divider, GridBars, GridLabels, GridShare, PictureGrid, Pictures,
    Reach, Scaling, Track, TrackUnit, Zoomed,
};
pub use easing::Easing;
pub use effects::{Effect, Pen};
pub use error::{Error, Result};
pub use figure::{Background, Figure, Output, Pasted, Share};
pub use font::{Font, FontSize, WEIGHTS};
pub use geom::{Path, Point, Rect, Step};
pub use grid::{Gaps, GridSpec, Subfigure, Tile, tiles};
pub use hatch::Hatch;
pub use layout::{Chart, Extent, FaceLook, Light, Limits, MarkerLook, MarkerStyle, Marks, Place};
pub use legend::{Dropped, Handle, Legend, Sample, Spacing};
pub use light::{LightBlend, LightSource};
pub use matrix::Matrix;
pub use norm::{FittedNorm, Norm, Spread};
pub use plane::{Globe, GridEnds, Projection};
pub use rail::{
    Course, Curves, Extremes, Found, Lead, Level, Marking, Rail, RailLine, RailMarks, RailTip,
    RailWords,
};
pub use scale::{Beyond, Scale, Warp};
pub use scene::{Cap, Clip, Ends, Join, Picture, Scene, Shape, Stroke};
pub use settings::Settings;
pub use sign::{Corners, Half, Sign};
pub use sketch::Sketch;
pub use space::{Camera, Disc, Placed, Polar, Space, View};
pub use stat::{
    Bandwidth, Baseline, BinRule, BoxRule, BoxStats, Counting, Cumulative, Detrend, HexBins,
    Histogram2, Histograms, Lags, Lattice, Mode, Spectra, Spectral, Steps, Streaming, ViolinStats,
    Whiskers, box_stats, coherence, correlate, cross_spectrum, hex_bins, histogram2, histograms,
    shares_up_to, spectra, stream_lines, violin_stats,
};
pub use style::{Border, Dash, Fonts, LegendLook, LineFormat, Look, Marker, Style, Turn};
pub use surround::{Outline, Surround, SurroundShape};
pub use text::{
    Cut, Face, Family, FontAbout, Formulas, Glyph, Letters, Measures, Spelled, Weight,
    check as check_words, line as words_line,
};
pub use ticks::dates::{Rhythm, Unit};
pub use ticks::find::{Finder, Round, Ticks};
pub use ticks::rule::{Often, Rule};
pub use ticks::write::{Writer, Writing};
pub use ticks::{labels as tick_labels, round_ticks};
pub use transform::{Affine, BoxOf, Live, Route, Seat, Stage, Transform, Warp2};
pub use triangles::{Heights, Slopes, TriangleFinder, Triangles};
pub use value::Value;
#[cfg(feature = "window")]
pub use window::Screen;
pub use window::{Act, Button, Did, Event, Key, Viewer};
pub use written::Written;
