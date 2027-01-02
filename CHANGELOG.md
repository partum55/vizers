# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Added

- `vizers.cbook`, and matplotlib's sample data if matplotlib is installed or `VIZERS_DATA_PATH` names a folder with it.
- Several titles for a chart, frames around titles and names of axes, places of your own for names, and `fig.align_labels`,
  `align_xlabels`, `align_ylabels` and `align_titles`.
- The look of a grid, words that `wrap`, dashes with a `gapcolor`, markers at even distances along a line (`markevery=0.1`), half of an
  arrow, and hollow bars and histograms.
- Edges, hatches and links for each point, hatches in a colour of their own, and links in SVG and PDF.
- Legends outside of the charts (`"outside right upper"`), with a shadow and a `zorder`.
- Contours with a `locator` or as the edges of others, labels of contours at places of your own, and colour bars with small marks,
  lines, an anchor and a look of their numbers.
- `canvas.mpl_connect` for the pointer, keys, drawing and closing, and `ax.callbacks`. In Rust `Screen::listen` and `Event`.
- Layout engines, `tight_layout(pad=, rect=)`, grids that change after their charts are made, and room for insets that stand
  beside a chart.
- Marks by rules of the calendar, such as the last working day of each month: `RRuleLocator`, and in Rust `Ticks::Rule`.
- `SymmetricalLogLocator`, limits that give way to an aspect (`set_adjustable("datalim")`), and limits at round numbers.
- `plt.xkcd`, `path.sketch` and `set_sketch_params`: lines as if drawn by hand. In Rust `Sketch`.
- In space, words along an axis, errors that are limits, `axlim_clip` and `zsort`.
- Places in other coordinates: `vizers.transforms`, `transform=` on everything that has places, `ax.transData` and its like, which
  also answer what pixel a number is at, and `fig.add_artist`.
- `vizers.path`, and `set_clip_path`, `set_clip_box` and `set_clip_on`.
- Charts beside charts with sizes of their own: `vizers.axes_grid1` with dividers, `ImageGrid`, `RGBAxes`, insets that are zoomed,
  hosts with a third axis, and bars of a size and arrows of directions in a corner.
- Axes along lines of their own: `vizers.axisartist` with axes through zero, arrows at their ends, grids of curves, and charts with the
  shape of a sector.
- Maps of the earth: `aitoff`, `hammer`, `lambert` and `mollweide`; and projections of your own with `vizers.projections`.
- `set_anchor`, `legend(labelcolor="linecolor")`, and the colours of the cycle for spines.
- All shapes of `vizers.patches`, among them `PathPatch`, `FancyBboxPatch`, `FancyArrowPatch`, `ConnectionPatch` and `Shadow`, with
  the styles of boxes, arrows and connections and all their options, in Rust as `Surround`, `Arrow` and `Link`.
- Many shapes at once: `PatchCollection`, `PathCollection`, `EllipseCollection` and the rest of `vizers.collections`, with sizes in
  points, in parts of the chart or along its axes, and colours by numbers. In Rust that is `Shapes`.
- `ax.patch` and `fig.patch`, names of things in an SVG (`gid`), `sticky_edges`, `update_from`, `fig.subplotpars`, and
  `ax.set_navigate` and `ax.set_forward_navigation_events` for charts that lie over each other in a window.
- Classes of your own with a `draw`, and functions that wait for a `draw_event`, are called before each picture.
- A second axis at a value of the other one, `set_aspect("equalxy")` and its like, and `sharez`, in space.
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
- Counting charts: `hexbin`, `hist2d`, `stairs`, `ecdf`, `grouped_bar`, `spy`, and `hist` of several data sets, stacked, weighted,
  cumulative or as outlines, with NumPy's rules for bins.
- `eventplot`, `barbs`, and points coloured by numbers with `scatter(c=..., cmap=...)`.
- `streamplot`; `triplot`, `tripcolor`, `tricontour` and `tricontourf` over scattered points; `shading="gouraud"`.
- Spectra and what belongs to them: `psd`, `csd`, `cohere`, `specgram`, `magnitude_spectrum` and its like, `acorr` and `xcorr`.
- Colour bars at every side, in a chart of their own, shared by several charts, and for surfaces; all maps of matplotlib.
- `imread`, `imsave` and `figimage`.
- The rest of the charts in space: `plot_trisurf`, `voxels`, `contour`, `contourf`, `quiver`, `stem`, `errorbar`, `bar` and
  `fill_between`, polygons and lines of your own, light from any side, and a camera that leans and zooms.
- `bxp` and `violin` for statistics that are there already, `boxplot(...)["medians"][0].set_color(...)` and its like, and `stem` as
  three parts.
- All of matplotlib's kinds of `interpolation`, an `alpha` for each cell or point, units and heads of arrows, and contours with
  `origin`, `extent` and `corner_mask`. `bicubic` is matplotlib's softer one now; `catrom` is what it was.
- `LineCollection` and `PolyCollection` with `ax.add_collection`, `colors.LightSource`, and `legend_elements` of points.
- From Rust everything that Python has: shared axes of a grid, formats such as `"r--o"`, outputs in another style or on a
  background, norms and colour maps by name, names of boxes and violins, and matplotlib's setters.
- Formulas between dollar signs in all words, without LaTeX, and letters of other sizes, weights, slants and colours.
- `text`, `annotate` with arrows and boxes, `arrow` and `figtext`. Notes find a free place beside their points.
- Lines and bands at a value: `axhline`, `axvline`, `axline`, `axhspan`, `axvspan`, `hlines`, `vlines`; `fill` and `broken_barh`.
- `bar_label`, `pie_label`, `table`, `quiverkey`, error bars and names of bars, and patterns on all areas with `hatch`.
- Legends with handles of your own, columns, a title and a place beside the chart, and one for a whole figure.
- Markers with an inside, an edge and a step of their own, 17 more of them, and dashes that begin where you say.
- A test that draws the same charts from Rust and from Python, and compares the files.
- Shapes in the numbers of the axes: `vizers.patches` with `Rectangle`, `Circle`, `Ellipse`, `Polygon`, `Wedge`, `Arc` and
  `RegularPolygon`, and `ax.add_patch`.
- What charts and artists say of themselves: `get_color`, `get_linewidth`, `get_xlabel`, `get_xbound`, `ax.lines`, `plt.getp`,
  `plt.findobj` and some hundred more, and `plt.setp`. `artist.remove()` takes one out.
- Markers with a face and an edge of their own and only at some points (`markevery`), `drawstyle`, a cycle of looks for one
  chart (`set_prop_cycle`), a grid over the data (`set_axisbelow(False)`), and `sharex` and `sharey` between any two charts.
- `AsinhNorm`, `FuncNorm`, `from_levels_and_colors`, and functions of `vizers.colors` such as `to_rgb`, `to_hex` and `rgb_to_hsv`.
- PDF with text that can be selected, in Cyrillic too, and `PdfPages`; EPS and PostScript, JPEG, TIFF and WebP; `metadata`.
- `rcParams`, `rc`, `rc_context`, `rcdefaults` and `cycler`, and in Rust `Settings`. Styles in `.mplstyle` files that both languages
  read, and matplotlib's styles by their names.
- `GridSpec`, `subplot_mosaic`, `subplot2grid`, `subfigures`, `add_axes`, `inset_axes`, and `indicate_inset_zoom`.
- Colour bars at all sides, for several charts, in axes of their own, and for a `ScalarMappable` alone.
- Windows with `plt.show()` and `figure.show()`: move, zoom, turn charts in space, play animations.
- `ArtistAnimation`, `to_jshtml`, `to_html5_video`, `pause`, and animations as `.html` that plays by itself.
- `spines`, colours behind a chart and a figure, `set_box_aspect`, `imread` and `imsave`.
- 27 more colour maps, among them `tab10`, `Set2`, `coolwarm` and `twilight`, and names of colours in groups.
- `docs/matplotlib.toml`: every public name of matplotlib, with what vizers has of it, checked by a test.
- `data=`, with the names of columns of a table in place of the columns, in all functions that have it in matplotlib.
- Other fonts than Inter: `serif` and `monospace` are built in, and any font of the computer or of a file works by its name, in PDF
  too. `font.family` and its like, `math_fontfamily`, `small-caps`, and `vizers.font_manager` and `vizers.ft2font`.
- Colours by the names of the xkcd survey (`"xkcd:sea green"`) and with how opaque they are (`("green", 0.3)`), colour maps of
  your own by their parts, `register` for maps and for cycles, `set_under` and its like, and `vizers.colorizer.Colorizer`.
- Values between scattered points, flat or smooth, finer triangles and a mask for thin ones: `vizers.tri`, and `Heights` in Rust.

### Changed

- `BoundaryNorm` with `ncolors` gives whole numbers, as in matplotlib.
- The title of a chart that is narrower than its place goes on over the free room beside it, and a chart makes way for notes that
  would begin before the page.
- A pie with a `startangle` goes against the clock from there, as in matplotlib. Without one it starts at twelve o'clock and goes
  with the clock, as before.
- A chart in a grid that lies over another one makes room for itself, as one at a place of its own does.
- The name of an axis whose line is inside of the chart stands at that line, and labels of pale bars can be read.
- The angles of `Patch::arc` are those that are seen, also on a flat ellipse.
- Videos are encoded in Rust: building vizers needs no C++ compiler any more, and `.mp4` needs no feature in Rust.
- An axis that is turned round with `invert_xaxis` goes on following the data.
- A series with a colour for each of its marks takes no colour from the cycle, as in matplotlib.
- An install from source takes half as long: 114 seconds in place of 206 on a machine with 4 processors. The library is 3 MB larger.
- Norms can be called, and `vizers.colors.Colormap` is the map of the core.

### Fixed

- `set_xlim` and `invert_xaxis` of one of several charts with a shared axis are for all of them, also where each has a picture.
- The style `minimal` keeps the axes of nets and spirals, which have no end that says what they came to.
- No thin lines show between the faces of a surface in small pictures.
- `linewidth` before `edgecolor` among the arguments of a bar is no longer lost.
- The offset of `linestyle=(offset, (dash, gap))` is no longer ignored.
- `plot(x, y, "steelblue")`: a format may be the name of a colour.
- Masks of `numers.ma` and `numpy.ma`, and in Rust a `None` among `Option`s, are gaps in all charts. They were drawn before as if
  nothing was hidden.
- Columns of polars with names, dates and gaps.
