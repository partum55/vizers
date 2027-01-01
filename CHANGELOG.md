# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Added

- Lines, points, bars and histograms, in grids of charts with shared axes.
- Titles, labels of axes, ticks, legends above or inside a chart, and Cyrillic with the built-in font Inter.
- The styles `simple`, `dark`, `mono` and `minimal`, and styles of your own.
- Matrices and fields: `imshow`, `matshow`, `pcolormesh`, `contour`, `contourf`, `clabel` and `quiver`, with colour bars.
- Colour maps under matplotlib's names, one of its own for each style, and norms: linear, log, symlog, power, two slopes,
  centered and boundaries.
- PNG with transparency and its size in inches, and SVG with text as outlines.
- Box plots, violins, error bars, bands, stacked areas, pies and rings, bars that lie, steps and stems.
- Charts in space with `projection="3d"`: lines, points, surfaces, wireframes and boxes. What is in front hides what is behind,
  also where surfaces cross, in PNG and SVG alike.
- Scales of axes: logarithmic, symmetric, logit, asinh and functions of your own.
- Dates and times from Python, NumPy, numers, pandas and chrono, with months and years in a second row, in English or Ukrainian.
- Second axes: `twinx`, `twiny`, and axes in other units with `secondary_xaxis`.
- Polar charts, of all kinds that have a place there.
- `vizers.ticker` and `vizers.dates` with matplotlib's locators and formatters, small marks, margins and spines.
- `vizers.animation`: `FuncAnimation`, and `Transition` between states of a chart with easing.
- Animations as transparent GIF, as MP4 and as animated PNG, with axes and colours that stand still and nothing to
  install.
- From Rust everything that Python has: shared axes of a grid, formats such as `"r--o"`, outputs in another style or on a
  background, norms and colour maps by name, names of boxes and violins, and matplotlib's setters.
- A test that draws the same charts from Rust and from Python, and compares the files.
- Shapes in the numbers of the axes: `vizers.patches` with `Rectangle`, `Circle`, `Ellipse`, `Polygon`, `Wedge`, `Arc` and
  `RegularPolygon`, and `ax.add_patch`.
- What charts and artists say of themselves: `get_color`, `get_linewidth`, `get_xlabel`, `get_xbound`, `ax.lines`, `plt.getp`,
  `plt.findobj` and some hundred more, and `plt.setp`. `artist.remove()` takes one out.
- Markers with a face and an edge of their own and only at some points (`markevery`), `drawstyle`, a cycle of looks for one
  chart (`set_prop_cycle`), a grid over the data (`set_axisbelow(False)`), and `sharex` and `sharey` between any two charts.
- `AsinhNorm`, `FuncNorm`, `from_levels_and_colors`, and functions of `vizers.colors` such as `to_rgb`, `to_hex` and `rgb_to_hsv`.
- `ArtistAnimation`.
- `docs/matplotlib.toml`: every public name of matplotlib, with what vizers has of it, checked by a test.

### Changed

- Videos are encoded in Rust: building vizers needs no C++ compiler any more, and `.mp4` needs no feature in Rust.
- An axis that is turned round with `invert_xaxis` goes on following the data.
- A series with a colour for each of its marks takes no colour from the cycle, as in matplotlib.
- Norms can be called, and `vizers.colors.Colormap` is the map of the core.

### Fixed

- `plot(x, y, "steelblue")`: a format may be the name of a colour.
