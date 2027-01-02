# Architecture

One way from data to a file, in Rust. Python only converts arguments and calls it.

```text
Settings
  │ (what new figures have)
  ▼
Figure ──layout──▶ Scene ──backend──▶ PDF, SVG, EPS, PNG, JPEG, TIFF, WebP, GIF, MP4, HTML
  ▲                  ▲  └──window──▶ a screen
  │ Animation        │ Space
  │ (which moment)   │ (where a point of the data is on the page)
```

| Step | Module | What it knows |
| --- | --- | --- |
| Figure | `figure`, `axes`, `artist`, `axis` | What was asked for: data, labels, limits. No pixels, no colours that were not given. |
| Settings | `settings`, `value` | matplotlib's `rcParams` and files of styles. Only it knows these names: a figure is made by it and then free of it. |
| Style | `style` | All looks as plain data. Read while drawing, so one figure can be saved in several styles. |
| Layout | `layout`, `ticks`, `text` | Limits, ticks, margins, and what goes where. |
| Space | `space` | The only way from data to the page, in two dimensions and in three. |
| Scene | `scene` | Paths with a fill and a stroke, in points of 1/72 inch, back to front. Text is outlines by now, and remembers its letters for PDF. |
| Backend | `backend` | One function from a `Scene` to bytes. It knows nothing of charts. |
| Window | `window` | `Viewer` is what keys and the mouse do to a figure, and needs no screen; `Screen` is the window itself. |
| Animation | `animation`, `tween`, `easing` | A figure as a function of time, and what is between two states of one. |

## Axes

- A `Scale` is two functions: from a number to its place and back. `Limits::unit` is the only one that calls them for a chart, so
  an artist knows nothing of scales. Ends, margins and steps are found on the scale and not among the numbers. Only what is
  as wide on the page everywhere asks for them itself: bars and hexagons.
- A date is days since 1970 in UTC, as `f64`. What makes an axis one of dates is its `Calendar`: the time zone and the words.
- `Ticks` says where marks are and `Writing` what stands at them. Without either, `layout/numbers.rs` tries round numbers, powers
  or units of the calendar from fine to coarse, and takes the finest whose words have room.
- A second axis is an `Axes` of its own that is `over` another and shares its place, its margins and one pair of limits. An axis
  in other units has a `Warp` in place of data.
- A polar chart is a `View`. `Space` bends points, and what is straight between two of them only in the data goes through
  `chart.outline`, which puts points between.
- A `Projection` in `plane.rs` is a chart whose `x` and `y` go through a `Transform` together: the maps of a `Globe`, or one of your own. It
  says what part of the picture is seen, the line around it and where the numbers stand, and `layout/globe.rs` draws the grid.
- `Rail`s in `rail.rs` are axes along lines of their own, in place of the usual ones: along a side, through the chart at a value, or along a
  curve. `layout/rails.rs` finds their marks and words, and `Curves` is a grid that has its own coordinates under the data.
- `figure.lay_through` puts a chart over another one whose data goes through a transform to the numbers of that one.

## 3D

- Lines and points carry an optional `z`, and every `Axes` has three axes. In a flat chart the third is unused.
- An `Axes` has a `View`: `Flat`, `Polar`, or `Orbit(Camera)` with an azimuth, an elevation and a perspective.
- Artists never compute a place on the page. They ask `Space::place([x, y, z])`, which answers with a point and a depth. So
  an artist written for two dimensions is drawn in three, and there is one code path for both.
- In a flat view things are sorted by `zorder`. In an orbit `Marks::face`, `line` and `marker` keep their corners, and `order`
  finds what is in front.

### What hides what

Sorting faces by the distance of their middles goes wrong where a large face is beside a small one, and has no answer at all for
faces that cross. `order::painter_order` compares on the page instead, where a projection that keeps planes flat makes the depth
of every face an even slope:

1. Pairs whose boxes overlap come from a grid of cells. For each pair the part is found where both are, and there their depths
   are compared. What passes through each other is cut along the line where it meets.
2. "Is behind" makes a graph, which is sorted so that everything is painted after what it hides.
3. Things that hide each other in a ring have no order. They alone go through a tree of planes that cuts them until they have one.

The backends get shapes in their order and know nothing of depth, so PNG and SVG show the same. Tests compare the result with a
depth buffer. A surface of 100 by 100 cells takes about a tenth of a second.

What is not exact: a cell with four corners out of one plane is two triangles; the thickness of a line and a marker has no depth
of its own, so at the edge of a face up to half of the width can be on the wrong side; and faces that are transparent have no
paint over the seams between them, so these can be seen as fine lines.

## Layout

Charts are in cells of grids, at places of their own, or over other charts: `axes::Site`. A `Subfigure` is a grid within a cell. `layout::measure`
finds how much room each chart needs for its words, gives the lines of each grid the room of all charts beside them, and does it three
times, since what fits depends on the size. A `Divider` has rows and columns in inches, in parts of a chart or of what is free; `layout/divided.rs`
finds them so that charts with an aspect and their neighbours fit, and an `Anchored` chart is as large as it says in a corner of another one. `layout::bars` then adds the room of colour bars that are beside several charts.

## Files

A backend gets shapes, and a shape of words also has its `Spelled` letters. PDF writes these with the fonts cut down to the letters that are
used (`subsetter`), so that text stays text; a formula is outlines with the typed words behind them, unseen. All other files take the outlines.
JPEG and EPS have no transparency, and are drawn on the background or on the paper of the style.

## Windows

`window::Viewer` holds the figure as it was and as it is seen, and turns an `Act` into the next picture, so that tests need no screen. `Screen`
opens windows with `winit` and puts pixels on them with `softbuffer`, without a GPU. Python runs the same loop from the thread that
called it, which is what macOS asks for, and lets go of it between the steps of `pause`.

## Animation

- `Animation` holds a figure and a function that changes a copy of it for a `Frame` (`index`, `count`, `progress` from 0 to
  1, `seconds`). Each frame starts from the same figure, so frames can be drawn in any order, or in parallel.
- Limits are found over all frames before the first is drawn, so the axes stand still while the data moves.
- A frame is an ordinary `Scene`, so every chart, style and backend works in an animation without knowing of it.
- `zorder`, colours and data are fields of the artists, so anything can move: the camera too.
- Margins, the way values are written, the turn and the size of names and the ends of colour maps are agreed on by all frames,
  for the same reason.
- `Transition` makes the figures between two states. Artists are matched by their order, and each knows its own way through
  `Artist::between`. One that has none fades out, and the next state's fades in.
- A `Film` is scenes with the time of each. `backend::film` gives its pictures to a writer one by one, a few at a time in
  parallel, so that a long film does not fill the memory.

| Format | Why it is there | How it stays small |
| --- | --- | --- |
| GIF | The one that PowerPoint, Google Slides and Keynote all play, and it can be transparent | One palette for all frames, in which the large areas are exact; each frame is only what changed |
| MP4 | Smooth, small, all colours. H.264 by `backend/h264`, in a container that `backend/mux.rs` writes | What stands still takes nothing, and what moves is found where it was |
| Animated PNG | Smooth transparency on web pages | Each frame is only what changed |

The encoder of H.264 is vizers' own, so that a build needs Rust and nothing else. It does what charts need and no more: one
quality, movement by whole pixels, and no filter that would blur lines. FFmpeg and OpenH264 decode what it writes to exactly the
pixels that it expects, and its files are about as large as those of OpenH264 at the same quality. H.264 itself is covered by
patents in some countries, whoever writes the encoder.

Not there: WebP, which no presentation program takes as a moving picture, and animated SVG, which none of them plays.

## Words

`text` turns words into outlines, and a word is anything that a person reads: a title, a number, a formula. Formulas are parsed by
`text::parse`, which knows the names of matplotlib's `mathtext`, and set by `text::formula` with the rules and the numbers of TeX
that are in the `MATH` table of the font. Letters are those of the words beside them, and signs are of Noto Sans Math, or of STIX Two
Math beside letters with serifs. There is no way around it: who writes words gets formulas.

Words that look for a place ask every artist for its `obstacles`, and take the first of some places about their point that covers
least. They are placed one after another, each as an obstacle to the next.

A `Family` is a small number for a list of fonts, so that a `Cut` can be copied: `text::fonts` keeps what was asked for. Its first
three are general ones, and a style can say what they are. A `Face` is one font that was read, and stays until the program ends.
`text::system` looks through the folders of the computer only when somebody names a font that is not built in.

## Styles

A `Style` is a struct of colours, sizes and a cycle of looks. The simple ones are in `style.rs`. `Settings` changes it by matplotlib's names, and
reads it from files: those that matplotlib ships are a few lines each in `named.mplstyle`. A designed style is another
value of the same struct; what it needs beyond today's fields becomes a field that is off in the simple ones.

## Why it is not built on ...

- **A GPU.** Charts are saved far more often than they are turned by hand, a window draws them fast enough without one, and a GPU is missing on servers and in CI.
- **The system's fonts.** The same chart has to look the same everywhere, so Inter, a font with serifs and one of even width are built in,
  and go into a PDF with it. Only a font that is asked for by its own name comes from the computer.
