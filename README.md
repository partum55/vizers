<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <img src="docs/assets/logo-light.svg" alt="vizers" width="420">
  </picture>
</p>

<p align="center">
  <b>Charts for presentations, written in Rust.</b><br>
  matplotlib's names, a look that needs no tuning, and a transparent background for your slide.
</p>

<p align="center">
  <b>Docs</b>: <a href="docs/ARCHITECTURE.md">Architecture</a> · <a href="COMPATIBILITY.md">Compatibility</a> · <a href="EXTENDING.md">Extending</a>
  &nbsp;|&nbsp; <a href="CHANGELOG.md">Changelog</a>
</p>

vizers draws lines, points, bars and histograms, statistical charts, heat maps, contours and arrows, and charts in space. It saves
them as PDF with text that can be selected, SVG, PNG and more, moves them in GIF and MP4, and shows them in a window. It is the third of a family, after
[numers](https://github.com/partum55/numers) (NumPy) and [sciers](https://github.com/partum55/sciers) (SciPy). It is young:
[COMPATIBILITY.md](COMPATIBILITY.md) says what is there and what is not.

vizers is an independent project, not affiliated with or endorsed by matplotlib or its developers.

## Styles

A chart is simple unless you ask for something else: `plt.subplots(style="dark")`, or `plt.savefig("chart.png", style="mono")`
for one file.

**`simple`**, the default:

![Three charts in the style simple](docs/assets/simple.png)

**`dark`**, for dark slides:

![Three charts in the style dark](docs/assets/dark.png)

**`mono`**, for print: lines differ by their dashes, points by their shapes, bars by their greys.

![Three charts in the style mono](docs/assets/mono.png)

**`minimal`**, with the numbers on the chart in place of the axes:

![Three charts in the style minimal](docs/assets/minimal.png)

A style of your own is a file that Rust and Python both read, with matplotlib's names and some of vizers' own:

```yaml
# brand.mplstyle, in ~/.config/vizers/styles, in a folder that VIZERS_STYLES names, or anywhere by its path
base: simple
axes.prop_cycle: cycler('color', ['0057b7', 'd99a00', '2a9d5c'])
axes.titlesize: x-large
legend.frameon: True
bar_width: 0.7
```

```python
plt.style.use("brand")  # in Rust: settings.use_style("brand")?, then settings.figure()
plt.rcParams["figure.figsize"] = (8, 4.5)
with plt.rc_context({"font.size": 16}):
    ...
```

The names of matplotlib's styles, such as `ggplot` or `seaborn-v0_8-whitegrid`, give their colours too.

## More kinds

Box plots, violins, error bars, bands, stacked areas, pies, steps and stems:

![Nine statistical charts](docs/assets/stats-simple.png)

Matrices, contours and arrows, with colour bars:

![A correlation matrix, filled contours and a field of arrows](docs/assets/fields.png)

Counts in hexagons and on grids, points coloured by numbers, groups of bars, stairs, events and wind:

![Twelve charts that count](docs/assets/counts-simple.png)

Streams, triangles between points, and spectra:

![Nine charts of fields and signals](docs/assets/flows-simple.png)

Words, formulas and arrows, labels on bars, lines at limits, patterns and tables. Formulas need no LaTeX, and notes find a free
place by themselves:

![Notes with arrows, labels on bars, a formula, and names beside points](docs/assets/text-simple.png)

## Tables of polars and pandas

A chart of a table is one line. It takes the names of columns, `by=` gives each group its colour and its name in the legend, and
the axes are named after the columns:

```python
import polars as pl
import vizers

df = pl.read_csv("sales.csv")
df.vizers.line("month", "sold", by="city").savefig("sales.png")
```

```rust
use vizers::Tabular; // with the feature `polars`

df.vizers().line("month", "sold")?.by("city")?.save("sales.png")?;
```

![Nine charts of tables](docs/assets/tables-simple.png)

- **Kinds:** `line`, `scatter`, `area`, `bar`, `barh`, `hist`, `boxplot`, `violinplot` and `pie`, with `stacked=`, `style=`, `title=`,
  `ax=` and what the chart itself takes.
- **Long or wide:** `by="city"` for a row per city, or `df.vizers.line("month", ["Kyiv", "Lviv"])` for a column per city.
- **LazyFrame and expressions:** `lf.vizers.bar("month", pl.col("sold") / 1000, by="city")` runs one
  query, for the columns of the chart only.
- **polars' own `df.plot`** stays as it is.

pandas has `df.vizers` too. And the code that you have already, `df.plot` with all its kinds, is drawn by vizers after one line:

```python
pd.options.plotting.backend = "vizers"
df.plot.bar(x="month", stacked=True)
```

Columns of polars are read from their own memory, with neither NumPy nor pyarrow between.

## Axes

Logarithmic axes, dates, a second axis and polar charts. An axis of dates writes the year once, legends of two charts over each
other are one, and the months can be Ukrainian: `vizers.dates.set_language("uk")`.

![Logarithmic axes, dates, two axes in one chart and polar charts](docs/assets/axes-simple.png)

## In space

`add_subplot(projection="3d")`. What is in front hides what is behind, also where surfaces cross, in PNG and in SVG:

![Charts in space](docs/assets/3d-simple.png)

![Nets, blocks, contours, arrows, stems and light in space](docs/assets/solids-simple.png)

![Planes, strips, a line and a ball that pass through each other](docs/assets/3d-crossing.png)

## Many charts on a page

Grids with ratios, mosaics, figures in figures, charts over charts, and colour bars for one chart or for all of them:

```python
fig, ax = plt.subplot_mosaic("AAB;CDB", width_ratios=[1, 1, 1.4], figsize=(10, 5))
ax["A"].plot(days, sales)
near = ax["A"].inset_axes([0.05, 0.55, 0.35, 0.4])
fig.savefig("page.pdf")  # words stay words: they can be selected, searched and read aloud
```

![A page with charts of several sizes, a colour bar, and a chart over a chart](docs/assets/page.png)

## Quick start

vizers is not on PyPI or crates.io yet, so it is built from source. That needs Rust 1.89+ and
[uv](https://docs.astral.sh/uv/), and nothing else: no C or C++ compiler, no ffmpeg, no LaTeX. The first build takes a few minutes.

```bash
uv add git+https://github.com/partum55/vizers
```

```python
import vizers.pyplot as plt

fig, ax = plt.subplots()
ax.plot([1, 2, 3, 4], [12, 18, 27, 64], label="Дохід")
ax.plot([1, 2, 3, 4], [20, 24, 29, 41], label="Витрати")
ax.set_title("Дохід обігнав витрати")
ax.set_xlabel("Квартал")
ax.legend()
fig.savefig("chart.png")  # transparent, 200 pixels per inch
fig.savefig("chart.svg")  # needs no fonts
fig.savefig("chart.pdf")  # for papers: fonts are inside, and text is text
plt.show()  # a window: drag to move, turn the wheel to zoom, drag a chart in space to turn it
fig.savefig("dark.png", style="dark")  # the same chart for a dark slide
```

In Rust, `cargo add --git https://github.com/partum55/vizers vizers`:

```rust
use vizers::{Figure, Output, Style};

let mut figure = Figure::subplots(1, 1);
let ax = figure.ax(0);
ax.plot([1, 2, 3, 4], [12, 18, 27, 64])?.label("Дохід");
ax.plot([1, 2, 3, 4], [20, 24, 29, 41])?.label("Витрати").format("o--")?;
ax.set_title("Дохід обігнав витрати").set_xlabel("Квартал");
ax.legend();
figure.save("chart.png")?;
figure.save_as("dark.png", &Output::new().style(Style::dark()))?;
```

## What it draws

| | Python | Rust |
| --- | --- | --- |
| Numbers | lists, tuples, ranges, generators, `array.array`; arrays of [numers](https://github.com/partum55/numers) and NumPy of any real type; columns of pandas and polars | vectors, slices and arrays of `f32`, `f64` and whole numbers; `&numers::Array` with the feature `numers`; `&Series` and `&Column` of polars with the feature `polars` |
| Gaps | `None`, NaN, NaT, `pandas.NA`, and what a mask hides: `numers.ma`, `numpy.ma` | NaN, and `None` among `Option`s |
| Names | strings in any of these | `&str`, `String` |
| Dates | `date`, `datetime` with time zones, `datetime64`, those of pandas and polars | `Date`, and those of chrono with the feature `chrono` |
| Matrices | nested lists, arrays in two dimensions, a DataFrame | `Matrix`, nested vectors and arrays, `&numers::Array` |
| Tables | `df.vizers` of polars and pandas. `data=`: `ax.scatter("age", "income", data=df)` with a DataFrame, a LazyFrame, a dict or an array with fields | `Columns`, and a `DataFrame` with the feature `polars` |

vizers itself needs only numers. NumPy, pandas and polars are taken if you have them, and not installed.

## One core

It is one core for both languages: what Python can say, Rust can say too, and the files are the same to the byte.
[One chart of each kind in Rust](crates/vizers/examples/both.rs), and [the same in Python](tests/test_both_languages.py).

- **Layout is automatic.** Titles wrap, long names turn, legends stand above the chart, and nothing is cut off.
- **Cyrillic works everywhere.** [Inter](https://github.com/rsms/inter) is built in, so a chart looks the same on every computer.
- **Styles are data.** `{"base": "simple", "colors": ["#0057b7", "#ffd700"], "bar_width": 0.7}` is a style too.
- **3D that is right.** Surfaces that cross are cut where they meet, in PNG and SVG alike: `add_subplot(projection="3d")`.
- **Animations for slides.** See below.

![A histogram of two groups](docs/assets/hist.png)

## Animations

```python
from vizers.animation import FuncAnimation, Transition

fig, ax = plt.subplots()
bars = ax.bar(["Київ", "Львів", "Одеса"], [21, 29, 37])

Transition(fig, lambda: bars.set_heights([64, 52, 45])).save("growth.gif")
```

![Bars that grow from year to year](docs/assets/growth.gif)

`FuncAnimation` is matplotlib's. Both write a `.gif`, which plays in PowerPoint, Google Slides and Keynote and is transparent
like the rest, an `.mp4`, which is smoother and has a background, an animated `.png` for web pages, and an `.html` that plays by
itself, with a slider and buttons. There is no ffmpeg to
install, and the axes stand still while the data moves. [More](docs/animations.py).

## License

[MIT](LICENSE). The built-in fonts are under the [SIL Open Font License](crates/vizers/fonts/OFL.txt), and some colour maps are
by [others](crates/vizers/THIRD_PARTY.md).
