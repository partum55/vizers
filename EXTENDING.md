# Extending vizers

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first. The core knows no kinds of charts: each one is a file of its own, so
several people can add some at once without touching the same lines.

## A kind of chart

1. **Rust:** `crates/vizers/src/artists/<kind>.rs`, and two lines (`mod`, `pub use`) in `artists/mod.rs`. In it are
   - a struct with the data, `Option`s for everything that the style decides, and a `common: Common`;
   - `common_setters!(Kind);` and setters that return `&mut Self`;
   - `impl Axes { pub fn kind(&mut self, ...) -> Result<&mut Kind> }`, which ends in `self.add(Kind { common: self.common(zorder), ... })`.
     `self.numbers(x, y)` turns data and names into numbers;
   - `impl Artist for Kind`: `extent` (how far the data goes), `draw`, `sample` (for the legend), and where needed
     `side`/`draw_side` (room beside the chart, for a colour bar), `wants_full_grid`, `covers`, `stands_on_zero`.
2. **Binding:** `crates/vizers-py/src/<kind>.rs` with `#[pymethods] impl Figure { ... }` (several such blocks are fine) and a
   setter for `set_artist` that is listed in `artists::SETTERS`. Add `mod <kind>;` in `lib.rs`.
3. **Python:** `python/vizers/_<group>.py` with a class whose methods become those of `Axes`, `MIXINS = [ThatClass]` and
   `PYPLOT = ["kind", ...]`, and its name in `_charts.py`. That gives `ax.kind()` and `plt.kind()`. Use `take` for keyword
   arguments and `only` to refuse what is not there: an argument is never ignored in silence. `self._add(Class, index, look)`
   wraps the artist.
4. **Tests:** unit tests beside the Rust code and `tests/test_<group>.py`. **Words:** a line in `COMPATIBILITY.md` and in
   `CHANGELOG.md` under `Unreleased`.

`artists/bars.rs`, `vizers-py/src/artists.rs` and `bar` in `_figure.py` are the example to copy.

### Drawing

`draw(&self, chart, marks)` asks `chart` and pushes shapes:

| Need | Call |
| --- | --- |
| a place on the page | `chart.place([x, y, z], zorder)`: a point and a key, or `None` for a gap. Never compute one by hand: this is what makes 3D work |
| to draw | `marks.push(key, Shape::filled(path, color))`, `Shape::stroked(path, Stroke { .. })` |
| a colour | `chart.color(paint, &self.common)` for lines and points, `chart.area_color(..)` for areas |
| markers | `chart.marker(marker, size, color)`, then `chart.markers(&look, places, marks)` |
| text | `chart.label(words, at, align, bold)` |
| pixels | `Shape::from(Picture { image, area, smooth })`: an `Image` of RGBA rows that fills a rectangle |
| to cut at the limits | `clip: chart.clip(points)` |
| other looks | `chart.style`: `ink` for titles, `muted` for axes, `paper` for what parts marks, sizes |

Use the style and not colours of your own, and look at the result in all four styles. Units are points of 1/72 inch, `y` down.

## Colours for numbers

`Colormap::named(&style.colormap)?.at(t)` with `t` from 0 to 1 is the colour that a style has for a number, and
`style.diverging` is its map about a middle. Another map is a list of stops in `colormap.rs` and its name there.

An artist that colours by numbers has a `Shades`, which holds the map, the norm and the colour bar, and implements `Shaded`.
Then `colorbar`, `norm`, `vmin` and the rest work for it: in `fields.rs` of the binding add it to `shaded`, and in Python make
its class a `ScalarMappable`. `artists/arrows.rs` is the example to copy.

## 3D

`ax.view = View::Orbit(Camera { .. })` makes a chart 3D; `self.heights(z, n)` in an `Axes` method does it and checks `z`. Give
`Marks` the geometry and it finds what hides what, cuts at the limits and lights the faces:

| Need | Call |
| --- | --- |
| a flat piece, by its corners in the data | `marks.face(chart, &corners, &FaceLook { fill, edge, shade })` |
| a line that can pass behind things | `marks.line(chart, &points, &stroke)` |
| a marker | `marks.marker(chart.place(v, 0.0)?, &look)`, or `chart.markers(..)` as in a flat chart |
| one thing over another at the same depth | `marks.next_layer()` between them |

A shape given to `marks.push` in space counts as one flat mark at the depth of its key. `chart.holds([x, y, z])` says whether a
point is inside the limits. Walls are in `layout/draw.rs`, the words around them in `layout/around.rs`, and the order in
`order.rs`.

## Frames

`frames(&[Figure]) -> Vec<Scene>` draws figures that follow each other with axes that stand still, `Animation` makes the figures
from a function of time, and `Film` writes them. An artist needs nothing for this.

To move in a `Transition` as well, and not only fade, an artist has `between(&self, to, t, style)`: itself on the way to another
of its kind. `tween.rs` has `mix`, `mix_all` and the three basic ones as examples. Another format of moving pictures implements
`backend::film::Film` and gets a line in `Format`.

## Who edits what

While several threads work at once, only the core's thread edits `layout/`, `backend/raster.rs`, `backend/svg.rs`, `scene.rs`,
`space.rs`, `style.rs`, `text.rs`, `ticks.rs`, `geom.rs`, `axes.rs`, `figure.rs`, `artists/mod.rs` beyond the two lines, and
`_figure.py`, `_artist.py`, `pyplot.py`. If you need a change there, send it as a small patch.

| Thread | Its files |
| --- | --- |
| Statistics | `artists/` and bindings for its charts, `_stats.py` |
| Fields | `colormap.rs`, `artists/` for images, contours and colour bars, `_fields.py` |
| 3D | `artists/` for surfaces and wires, `_space.py`, 3D parts of `layout/draw.rs` (`walls`) as patches |
| Animation | `animation.rs`, new files in `backend/`, `animation.py` |

Each works on a branch `feat/<group>` from `main`. Lines added to `artists/mod.rs`, `lib.rs`, `_charts.py`, `CHANGELOG.md` and
`COMPATIBILITY.md` merge by hand in a minute.

## Checks

```bash
uv venv && uv pip install maturin pytest pillow matplotlib numers ruff
source .venv/bin/activate && maturin develop
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test -p vizers
python -m pytest -q && ruff check && ruff format --check
```
