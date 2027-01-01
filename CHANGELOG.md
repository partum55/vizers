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
- `vizers.animation`: `FuncAnimation`, and `Transition` between states of a chart with easing.
- Animations as transparent GIF, as MP4 and as animated PNG, with axes and colours that stand still and nothing to
  install.
- Counting charts: `hexbin`, `hist2d`, `stairs`, `ecdf`, `grouped_bar`, `spy`, and `hist` of several data sets, stacked, weighted,
  cumulative or as outlines, with NumPy's rules for bins.
- `eventplot`, `barbs`, and points coloured by numbers with `scatter(c=..., cmap=...)`.
- From Rust everything that Python has: shared axes of a grid, formats such as `"r--o"`, outputs in another style or on a
  background, norms and colour maps by name, names of boxes and violins, and matplotlib's setters.
- `docs/matplotlib.toml`: every public name of matplotlib, with what vizers has of it, checked by a test.

### Changed

- An axis that is turned round with `invert_xaxis` goes on following the data.
- A series with a colour for each of its marks takes no colour from the cycle, as in matplotlib.
- Norms can be called, and `vizers.colors.Colormap` is the map of the core.

### Fixed

- `plot(x, y, "steelblue")`: a format may be the name of a colour.
