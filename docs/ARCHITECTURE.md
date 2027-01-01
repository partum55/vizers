# Architecture

One way from data to a file, in Rust. Python only converts arguments and calls it.

```text
Figure ──layout──▶ Scene ──backend──▶ PNG, SVG
  ▲                  ▲
  │ Animation        │ Space
  │ (which moment)   │ (where a point of the data is on the page)
```

| Step | Module | What it knows |
| --- | --- | --- |
| Figure | `figure`, `axes`, `artist`, `axis` | What was asked for: data, labels, limits. No pixels, no colours that were not given. |
| Style | `style` | All looks as plain data. Read while drawing, so one figure can be saved in several styles. |
| Layout | `layout`, `ticks`, `text` | Limits, ticks, margins, and what goes where. |
| Space | `space` | The only way from data to the page, in two dimensions and in three. |
| Scene | `scene` | Paths with a fill and a stroke, in points of 1/72 inch, back to front. Text is outlines by now. |
| Backend | `backend` | One function from a `Scene` to bytes. It knows nothing of charts. |
| Animation | `animation` | A figure as a function of time. |

## 3D

- Lines and points carry an optional `z`, and every `Axes` has three axes. In a flat chart the third is unused.
- An `Axes` has a `View`: `Flat`, or `Orbit(Camera)` with an azimuth, an elevation and a perspective.
- Artists never compute a place on the page. They ask `Space::place([x, y, z])`, which answers with a point and a depth. So
  an artist written for two dimensions is drawn in three, and there is one code path for both.
- A flat view is drawn by `zorder`. An orbit is drawn by what is in front: `order` compares everything that overlaps on the
  page, cuts what passes through each other, and gives one list from the farthest to the nearest. So PNG and SVG show the same,
  and no backend needs a depth buffer.

Works today in Rust: lines, points and single faces, with a grid, ticks and labels on the three back walls. Not yet: surfaces as
a kind of chart, and any of it from Python.

## Animation

- `Animation` holds a figure and a function that changes a copy of it for a `Frame` (`index`, `count`, `progress` from 0 to
  1, `seconds`). Each frame starts from the same figure, so frames can be drawn in any order, or in parallel.
- Limits are found over all frames before the first is drawn, so the axes stand still while the data moves.
- A frame is an ordinary `Scene`, so every chart, style and backend works in an animation without knowing of it.
- `zorder`, colours and data are fields of the artists, so anything can move: the camera too.

Works today in Rust: `Animation::scenes`, and `save` to an animated PNG, which the `png` crate writes anyway. Not yet: GIF and
MP4, and any of it from Python. Another format is one more function that takes the frames.

## Styles

A `Style` is a struct of colours, sizes and a cycle of looks. The simple ones are in `style.rs`. A designed style is another
value of the same struct; what it needs beyond today's fields becomes a field that is off in the simple ones.

## Why it is not built on ...

- **A GPU.** Charts are saved far more often than they are turned by hand, and a GPU is missing on servers and in CI.
- **The system's fonts.** The same chart has to look the same everywhere, so Inter is built in, and text is saved as outlines.
