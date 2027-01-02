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
     `colors` (what a colour bar of it shows), `shades_end`/`end_shades` and `between` (for animations),
     `wants_full_grid`, `covers`, `stands_on_zero`. `has_own_color` says whether it was given a colour: it then gives its look
     back to the style's cycle. `group_ticks` puts marks with names at an axis, as the boxes of a box plot have.
   - One value does for all (`data.for_all(n)`, `alike([x, y, z])`) where matplotlib says so.
2. **Binding:** `crates/vizers-py/src/<kind>.rs` with `#[pymethods] impl Figure { ... }` (several such blocks are fine) and a
   setter for `set_artist` that is listed in `artists::SETTERS`. Add `mod <kind>;` in `lib.rs`.
   What an artist says when it is asked, such as `get_color`, is in `state.rs` (`get_artist`), and in Python in `_state.py`: give
   the class `CollectionState` or `PatchState` if it has an inside and an edge.
3. **Python:** `python/vizers/_<group>.py` with a class whose methods become those of `Axes`, `MIXINS = [ThatClass]` and
   `PYPLOT = ["kind", ...]`, and its name in `_charts.py`. That gives `ax.kind()` and `plt.kind()`. Use `take` for keyword
   arguments and `only` to refuse what is not there: an argument is never ignored in silence. `self._add(Class, index, look)`
   wraps the artist. If one call makes several, wrap each with `self._add_one(...)` and end with
   `self.figure._core.settle(self._index)`.
4. **Tests:** unit tests beside the Rust code, `tests/test_<group>.py`, and one chart in `crates/vizers/examples/both.rs` with its
   twin in `tests/test_both_languages.py`, which have to give the same files. **Words:** a line in `COMPATIBILITY.md` and in
   `CHANGELOG.md` under `Unreleased`.
5. **The list:** in `docs/matplotlib.toml`, which has every name of matplotlib, the state of the new one goes from `open ...` to
   `yes Type::item`, where `Type::item` is how a Rust program does the same. `tests/test_compatibility.py` fails until it is so.

**What belongs where:** whatever a person can do from Python works from Rust. So Python has names of arguments, defaults that
only matplotlib's users expect, and messages for what is not there. Counting, filling up, sharing, colours, places and words
along an axis are in the core. If you write a loop or a formula in Python, it is probably in the wrong place.

`artists/bars.rs`, `vizers-py/src/artists.rs` and `bar` in `_figure.py` are the example to copy.

### Drawing

`draw(&self, chart, marks)` asks `chart` and pushes shapes:

| Need | Call |
| --- | --- |
| a place on the page | `chart.place([x, y, z], zorder)`: a point and a key, or `None` for a gap. Never compute one by hand: this is what makes 3D work |
| to draw | `marks.push(key, Shape::filled(path, color))`, `Shape::stroked(path, Stroke { .. })` |
| a colour | `chart.color(paint, &self.common)` for lines and points, `chart.area_color(..)` for areas |
| markers | `chart.marker(marker, size, color)`, then `chart.markers(&look, places, marks)` |
| text | `chart.label(words, at, align, bold)`; with a font of its own `font.line(words, size, weight, style)`, then `line.shape(color)` and `moved`. Words hold formulas by themselves |
| an area with a pattern and an edge | `marks.area(key, &path, fill, edge, hatch, clip, chart)`, and `chart.sample_area(..)` in a legend |
| words on an area | `on(chart, color)` is the colour that can be read there |
| room for words beyond the chart | `room(..)` beside it, `below(..)` under everything else |
| pixels | `Shape::from(Picture { image, area, smooth })`: an `Image` of RGBA rows that fills a rectangle |
| an area that is straight in the data, and round in a polar chart | `chart.outline(corners)` |
| to cut at the limits | `clip: chart.clip(points)` |
| the look from the cycle | `chart.look(&self.common)`, and not `chart.style.look`: a chart may have a cycle of its own |
| other looks | `chart.style`: `ink` for titles, `muted` for axes, `paper` for what parts marks, sizes |

An artist that covers what it is drawn on tells so in `obstacles`, and notes keep off it; one with markers tells their
`points`, so that no name stands by the wrong one. One that says something about the chart and is no data, such as a line at
a limit, answers `true` to `is_note` and takes `Common::plain` in place of a look from the cycle.

Use the style and not colours of your own, and look at the result in all four styles. Units are points of 1/72 inch, `y` down.

### Other coordinates

`common.transform` says what the numbers of an artist mean, and `common.clipping` what it is cut to. Whoever asks
`chart.place` and `chart.outline` gets both for nothing: `draw_one` gives the chart a route, and cuts what comes out.

- `Transform` in `transform.rs` is the description: `data()`, `axes()`, `points()`, `pixels()`, `Figure(None)`, an `Affine`, and
  `then`, `blend`, `inverse`, `moved`. It ends in pixels from the left lower corner of the page, at the dpi of the figure. `shared()`
  follows later changes of what it was made from, `clone()` freezes them.
- `Route` is the same once the layout is known. `figure.follow(&transform, points)` works it out from outside.
- `Transform::Artist(chart, number)` is the box of something that is drawn, and `BoxOf` any box in any coordinates.
- A kind that goes by the axes of its chart and not by places, such as `hexbin`, answers `false` to `is_free`, and
  refuses a transform. One that counts for the limits tells its `corners`, so that they are right when it is turned.
- `figure.sheet` holds artists that lie on the page and in no chart. In Python that is `fig.add_artist`.
- In the binding, `transform`, `clip_on`, `clip_box` and `clip_path` are settings of every artist. In Python `as_transform` takes
  what a caller gave, `Moved` in `_state.py` has the getters and setters, and `PLACING` the names for `only`.

`Path::from_codes` and `to_codes` speak matplotlib's codes; `holds`, `crosses`, `within` and `lines` are in `outline.rs`.

## Colours for numbers

`Colormap::named(&style.colormap)?.at(t)` with `t` from 0 to 1 is the colour that a style has for a number, and
`style.diverging` is its map about a middle. Another map is a list of stops in `colormap.rs` and its name there.

An artist that colours by numbers has a `Shades`, which holds the map, the norm and the colour bar, and implements `Shaded`.
Then `colorbar`, `norm`, `vmin` and the rest work for it: in `fields.rs` of the binding add it to `shaded`, and in Python make
its class a `ScalarMappable`. `artists/arrows.rs` is the example to copy.

Return the bar of your `Shades` from `Artist::bar` too: a bar that is not at the right of its own chart is found by it.

## 3D

`ax.view = View::Orbit(Camera { .. })` makes a chart 3D; `self.heights(z, n)` in an `Axes` method does it and checks `z`. Give
`Marks` the geometry and it finds what hides what, cuts at the limits and lights the faces:

| Need | Call |
| --- | --- |
| a flat piece, by its corners in the data | `marks.face(chart, &corners, &FaceLook { fill, edge, light })` |
| a line that can pass behind things | `marks.line(chart, &points, &stroke)` |
| a marker | `marks.marker(chart.place(v, 0.0)?, &look)`, or `chart.markers(..)` as in a flat chart |
| one thing over another at the same depth | `marks.next_layer()` between them |

A shape given to `marks.push` in space counts as one flat mark at the depth of its key. `chart.holds([x, y, z])` says whether a
point is inside the limits. Walls are in `layout/draw.rs`, the words around them in `layout/around.rs`, and the order in
`order.rs`.

## Frames

`frames(&[Figure]) -> Vec<Scene>` draws figures that follow each other with axes that stand still, `Animation` makes the figures
from a function of time, and `Film` writes them. An artist needs nothing for this, unless it colours by numbers: then it
has `shades_end` and `end_shades`, so that a colour is the same number in every frame. `Shades` does the work.

To move in a `Transition` as well, and not only fade, an artist has `between(&self, to, t, style)`: itself on the way to another
of its kind. `tween.rs` has `mix`, `mix_all` and the three basic ones as examples. Another format of moving pictures implements
`backend::film::Film` and gets a line in `Format`.

## Checks

```bash
uv venv && uv pip install maturin pytest pillow matplotlib numers ruff
source .venv/bin/activate && maturin develop
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test -p vizers
python -m pytest -q && ruff check && ruff format --check
```
