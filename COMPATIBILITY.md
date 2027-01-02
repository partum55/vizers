# Compatibility

What vizers has of `matplotlib.pyplot`, and where it deliberately differs. The reference is matplotlib 3.11.
`tests/test_matplotlib_code.py` runs the same code on both, and holds a list of common code that vizers refuses.

What is not there raises an error that says so. vizers never ignores an argument that would change the picture.

## What is there

| matplotlib | vizers |
| --- | --- |
| `plot` | `y`, `x, y`, formats such as `"r--o"`, several in one call, columns; `color`, `linewidth`, `linestyle`, `marker`, `markersize`, `markerfacecolor`, `markeredgecolor`, `markeredgewidth`, `markevery` by numbers or by distance, `gapcolor`, `fillstyle` `full` or `none`, `drawstyle`, cap styles `round` and `butt`, `alpha`, `label`, `zorder` and their short names |
| `scatter` | `s`, `c` as colours or as numbers with `cmap`, `norm`, `vmin` and `vmax`, `marker`, `edgecolors` and `linewidths` for all or each, `hatch`, `urls`, `alpha`, `label` |
| `bar` | names or numbers, `width`, `bottom`, `align`, `color`, `edgecolor`, `linewidth` and `hatch` for all or each, `linestyle`, `xerr`, `yerr`, `ecolor`, `capsize`, `error_kw`, `tick_label` |
| `figure`, `subplots`, `subplot`, `add_subplot` | `figsize`, `dpi`, `facecolor`, `FigureClass`, `sharex`, `sharey`, `squeeze`, charts over several cells |
| `title`, `xlabel`, `ylabel`, `suptitle` | size, weight, style, colour, place, distance and frame of the words, a title at each of `left`, `center` and `right`, `fig.align_labels`, and `set_text` and its like on what they give |
| `legend`, `figlegend` | `handles`, `labels`, every `loc`, `bbox_to_anchor`, `ncols`, `title`, fonts, frame, colours, also `labelcolor="linecolor"`, `shadow`, spacing, `reverse`, and for a figure `"outside right upper"` and its like; `vizers.patches.Patch` and `vizers.lines.Line2D` as handles |
| `grid`, `axis` | on and off, and the colour, width, style and `alpha` of a grid; `axis` takes limits, `"equal"`, `"off"` |
| `xlim`, `ylim`, `xticks`, `yticks`, `tick_params` | limits, places, names, `rotation` along `x` |
| `savefig` | see [Files](#files) |
| `show`, `pause`, `draw`, `ion`, `ioff` | see [Windows](#windows); in a notebook, a picture |
| `gca`, `gcf`, `sca`, `gci`, `close`, `clf`, `cla` | yes |
| `setp`, `getp`, `get`, `findobj`, and `get_...` of charts, lines, points, areas, bars and shapes | `line.get_color()` is `"C0"` while the line follows the style: `colors.to_rgb` makes numbers of it. Points that were given no edge say that they have none |
| `patches`, `collections` | see [Shapes](#shapes) |

`docs/matplotlib.toml` has every public name of matplotlib with its state in vizers, and a test checks it.

Of the 443 examples in matplotlib's gallery that need no window of their own, 313 run with vizers when only the imports are changed. What
the others want is under [What is not there yet](#what-is-not-there-yet).

Data are lists and arrays of numers, NumPy, pandas and polars, as the [README](README.md#what-it-draws) lists them. Names make an axis of
names. `data=` takes the names of columns in all functions that have it in matplotlib, and for the same arguments; the
legend has the name of the column.

What a mask hides is a gap in all charts, and is left out of counts and statistics. matplotlib does so in most, but counts hidden
values in `hist` of several data sets, `hist2d`, `violinplot` and spectra, and draws them in `stairs`, `fill` and `bar3d`. Where a
gap has no meaning, as in `pie`, `ecdf` and `stackplot`, it is an error.

## Counting, and rows of marks

| Function | Works | Not yet |
| --- | --- | --- |
| `hist` | one data set or several, names too; `bins` as a number, edges or any rule of NumPy, `range`, `density`, `weights`, `cumulative`, `bottom`, all four of `histtype`, `align`, `orientation`, `rwidth`, `stacked`, `log`, `color`, `label`, and for each data set a `hatch`, an edge and a line of its own. Counts equal NumPy's | |
| `hist2d` | `bins` of every form, `range`, `density`, `weights`, `cmin`, `cmax`, and what `pcolormesh` takes | |
| `hexbin` | `C`, `reduce_C_function`, `gridsize`, `bins` as `"log"`, a number or edges, `extent`, `mincnt`, `marginals`, `xscale`, `yscale`, `edgecolors`, `linewidths`, colours | |
| `stairs` | `edges`, `orientation`, `baseline` (one, one for each, or `None`), `fill`, colours, `linewidth`, `linestyle`, `hatch` | |
| `eventplot` | all arguments | |
| `ecdf` | `weights`, `complementary`, `orientation`, `compress`, and what `plot` takes | |
| `grouped_bar` | lists, a dict or a table; `positions`, `group_spacing`, `bar_spacing`, `tick_labels`, `labels`, `orientation`, `colors` | |
| `spy` | `precision`, `marker`, `markersize`, `aspect`, `origin`, sparse matrices | |
| `barbs` | `X`, `Y`, `C`, `length`, `pivot` as a word, `barbcolor`, `flagcolor`, `sizes`, `fill_empty`, `rounding`, `barb_increments`, `flip_barb`, colours | |

What differs in them:

- `hexbin` has 30 hexagons across in place of 100, and does not draw those without a point; `mincnt=0` is the same as 1. On an
  axis that is logarithmic already it counts as with `xscale="log"`, so that the hexagons are even, and `get_offsets` gives
  places in the data there, and not their powers.
- `spy` takes the two ends of the style's map in place of white and black.
- All rows of an `eventplot` have one colour. Bars in a group are a sliver apart (`bar_spacing=0.08`).
- `ecdf(compress=True)` gives each value the share of all that are equal to it. matplotlib 3.11 gives it that of the first.
- Rules such as `bins="auto"` have no bins narrower than 1 for whole numbers, also if they are given as floats.

## Streams, triangles and signals

| Function | Works | Not yet |
| --- | --- | --- |
| `streamplot` | `density`, `color` and `linewidth` as one or as a field, `cmap`, `norm`, `arrowsize`, `minlength`, `maxlength`, `start_points`, `integration_direction`, `broken_streamlines`, `num_arrows`, `arrowstyle` `-\|>`, `->` or `-`, `transform`. Gives `lines`, for a colour bar | other arrow styles |
| `triplot`, `tripcolor`, `tricontour`, `tricontourf` | points with or without `triangles` and `mask`, `vizers.tri.Triangulation`, `facecolors`, `shading` `flat` or `gouraud`, and what `pcolormesh` and `contour` take | |
| `vizers.tri` | `LinearTriInterpolator` and `CubicTriInterpolator` with every `kind`, `UniformTriRefiner`, `TriAnalyzer` and `get_trifinder`. The numbers are matplotlib's, and in Rust they are `Heights`, `Triangles::finer` and `Triangles::flat_at_border` | a finder of your own counts in calls, and not in `gradient` |
| `psd`, `csd`, `cohere`, `specgram` | `NFFT`, `Fs`, `Fc`, `detrend`, `window`, `noverlap`, `pad_to`, `sides`, `scale_by_freq`, `mode`, `scale` | |
| `magnitude_spectrum`, `angle_spectrum`, `phase_spectrum`, `acorr`, `xcorr` | all their own arguments | |
| `imread`, `imsave`, `figimage` | PNG, JPEG, WebP and GIF, and others with Pillow | |

The numbers of all of them are those of matplotlib. `triplot` and `streamplot` draw thin lines, and a `specgram` fills its chart.

## Settings and styles

| matplotlib | vizers |
| --- | --- |
| `rcParams`, `rc`, `rc_context`, `rcdefaults`, `rc_file` | every name of matplotlib can be read. Those that vizers has change the charts; to set another one to what it is changes nothing, and to anything else is an error |
| `style.use`, `style.context`, `style.library` | vizers' four styles, matplotlib's by their names, files, dicts, lists of them |
| `.mplstyle` files | the same file for Rust and Python. `base: dark` starts from a style, and `paper`, `ink`, `muted`, `bar_width`, `colormap` and some more are vizers' own. What vizers lacks is left out with a warning |
| `cycler` | `color`, `linestyle`, `marker`, `linewidth`, `markersize`, added and multiplied |

matplotlib's styles give their colours, their grid and what is behind the data. Fonts and distances stay those of vizers, so the
picture is not the same. `classic` has the colours and the frame, and not the old sizes.

## Layout

| matplotlib | vizers |
| --- | --- |
| `GridSpec`, `GridSpecFromSubplotSpec`, `subplot2grid` | ratios, spans, `wspace`, `hspace`, edges, grids in grids |
| `subplot_mosaic` | words, lists, nested lists, `empty_sentinel`, `per_subplot_kw`, ratios |
| `subfigures`, `add_subfigure` | with a title, a legend, labels and a colour of their own; no frame around them |
| `add_axes`, `inset_axes`, `indicate_inset_zoom` | places in parts of the figure or the chart; `transform` is refused |
| `subplots_adjust`, `tight_layout`, `layout=`, `set_layout_engine` | charts always keep the room that words need, so distances are the least ones; `pad`, `w_pad`, `h_pad`, `rect`, and `layout_engine.ConstrainedLayoutEngine` and `TightLayoutEngine` with theirs |
| `GridSpec.update`, `GridSpec.tight_layout`, `set_subplotspec`, `set_anchor` | yes, also after the charts were made |
| `colorbar` | `ax=` one chart or several, `cax=`, `location` at all four sides, `orientation`, `shrink`, also for a `ScalarMappable` alone, `ticks`, `format`, `extend`, `spacing`, `drawedges`, and several bars for one artist |

## Files

`.pdf`, `.svg`, `.svgz`, `.eps`, `.ps`, `.png`, `.jpg`, `.tif`, `.webp`, and a still `.gif`. `savefig` takes `dpi`, `format`, `transparent`, `facecolor`,
`metadata` and `pil_kwargs={"quality": ...}`; `bbox_inches` and `pad_inches` change nothing, since nothing is cut off and no room is
left over.

- **PDF** has the letters of the fonts that it needs, so words can be selected, searched and copied, in Cyrillic too. Formulas are
  selected as they were typed. `backends.backend_pdf.PdfPages` puts several figures into one file.
- **SVG** has text as outlines, so that it looks the same everywhere. `.svgz` is the same in less room. `pgf` is not there.
- **EPS** has no transparency: see-through colours are mixed with the background.

## Windows

`plt.show()` opens the figures in windows and waits for them, `show(block=False)` and `pause` do not wait. Rust has
`figure.show()` with the feature `window`.

| In the window | |
| --- | --- |
| Drag | moves a chart; turns one in space |
| Wheel | zooms at the pointer |
| Drag with the right button, or with Shift | zooms into a box |
| `h`, `s`, `g`, `f`, `q` | back to the start, save, grid, full screen, close. `F1` shows all keys |
| Space | stops and plays an animation |

Without a screen, or with `vizers.use("agg")`, nothing opens. `canvas.mpl_connect` tells functions of buttons, the
pointer, the wheel, keys, drawing and closing, and `ax.callbacks` of other limits. `pick_event`, `ginput` and `widgets` are not there. It was tried on
Linux with X11 on a screen that nobody sees, and not yet on Wayland, macOS and Windows.

## Words, lines and marks

| matplotlib | vizers |
| --- | --- |
| `$...$` | formulas wherever words go, as matplotlib's own `mathtext` sets them: no LaTeX needed. Fractions, roots, sums, accents, brackets that grow, `\mathrm` and its like, and the names of 590 signs |
| `text`, `figtext` | places in the data, in parts of the chart (`transform=ax.transAxes`) or of both; fonts, `ha`, `va`, `ma`, `rotation`, `rotation_mode`, `bbox` with its box styles, several lines, `wrap`, `transform_rotates_text`, `url` |
| `annotate` | `xytext`, `xycoords`, `textcoords` (data, fractions, offsets), `arrowprops` with matplotlib's arrow styles and the connections `arc3`, `angle3`, `angle`, or `width`, `headwidth`, `shrink` |
| `arrow` | all sizes, `length_includes_head` |
| `axhline`, `axvline`, `axline`, `axhspan`, `axvspan`, `hlines`, `vlines` | all of their own arguments, colours, widths, line styles, `hatch`, `label` |
| `fill`, `broken_barh` | all |
| `bar_label` | `labels`, `fmt` of any kind, `label_type`, `padding`, fonts, `rotation` |
| `pie_label` | `distance`, `textprops`, `rotate`, formats with `absval` and `frac` |
| `table` | `cellText`, all colours and alignments, `colWidths`, `bbox`, `loc` but those beside the chart, `scale`, `set_fontsize`, `table[row, column]`; `edges` is `closed`, `horizontal` or `open` |
| `quiverkey` | all but `zorder` |
| `plt.xkcd`, `path.sketch`, `set_sketch_params` | lines as if drawn by hand, with the same hand each time; the letters stay those of Inter |
| `hatch` | `/ \ \| - + x o O . *`, on bars, areas, layers, wedges, boxes, violins, spans and filled contours |

**Fonts:** `sans-serif` is Inter, `serif` is STIX Two Text and `monospace` is JetBrains Mono, all built in, so that they are the same
everywhere. `DejaVu Sans`, `DejaVu Serif` and `DejaVu Sans Mono`, which matplotlib brings with it, lead to them. Any other name is
looked for on the computer, and a file is read with `FontProperties(fname=...)`, `font=Path(...)` or `fontManager.addfont`. Where
there is no such font, vizers warns and takes Inter, as matplotlib does with its own. A list of names goes letter by letter to
the first that has it. `small-caps` are made from the capitals if need be. Formulas are in the letters of the words around them,
unless `math_fontfamily` or `mathtext.fontset` say `cm`, `stix` or `dejavuserif` (all STIX Two), or `dejavusans` or `stixsans`
(Inter). `vizers.ft2font` reads what is in a font, but makes no bitmaps of it. The files of matplotlib's own fonts are not there.

**Not there:** in formulas `\not` and a few rare accents such as `\overarc`.

What differs in them:

- `annotate` without `xytext` puts the words beside the point, where they cover no point, no line and no other words, and
  stand nearer to it than to any other marker. matplotlib puts them on the point.
- Lines and bands at a value are thin and grey, behind the data, and take no colour from the cycle.
- Labels of bars that are wider than their bars get smaller, and then stand upright. They stand beyond error bars, and lines
  under them are broken.
- Hatches have the colour of `hatchcolor`, of the edge, or one that can be seen on the area. Words on them stay free.
- `arrow` without sizes is a line with a head, and its head is never crooked where the units of the axes differ.
- A table has thin lines between the rows and no frame, and stands under the numbers and the name of the axis.

## Axes

| matplotlib | vizers |
| --- | --- |
| `set_xscale`, `xscale`, `loglog`, `semilogx`, `semilogy` | `linear`, `log`, `symlog`, `logit`, `asinh`, and `function` and `functionlog` with two functions of your own; `base`, `subs`, `linthresh`, `linscale`, `linear_width`, `nonpositive` |
| dates | `datetime`, `date`, `numpy.datetime64`, arrays of numers, pandas with time zones and periods, wherever numbers go: also as limits and marks, and `timedelta` as the width of a bar. An axis of dates writes the larger unit once, in a second row. `vizers.dates` has the locators and formatters, `date2num` and the rest, `rrulewrapper` and `RRuleLocator` with rules of the calendar that need no dateutil, and `set_language("uk")` for Ukrainian months |
| `twinx`, `twiny`, `secondary_xaxis`, `secondary_yaxis` | yes; a second axis stands at a side, at a part of the chart, or at a value with `transform=ax.transData` |
| `projection="polar"`, `polar`, `rgrids`, `thetagrids` | yes, with lines, points, bars, areas, contours, `pcolormesh` and the rest; `set_theta_zero_location`, `set_theta_direction`, `set_thetamin`, `set_thetamax`, `set_rlim`, `set_rorigin`, `set_rlabel_position` |
| `vizers.ticker` | locators and formatters, also a function and a class of your own; `SymmetricalLogLocator`, `minorticks_on`, `locator_params`, `ticklabel_format`, `tick_params` with `which`, sides, lengths, colours and the grid |
| `margins`, `autoscale`, `set_xbound`, `invert_xaxis`, `axis`, `set_anchor` | yes, and `set_adjustable("datalim")`, `axes.autolimit_mode` |
| `ax.spines` | `set_visible`, `set_color`, `set_linewidth`, `set_position` with `"zero"`, `"center"`, `("data", v)`, `("axes", v)` and `("outward", points)`, `set_bounds` |

What differs in them:

- Logarithmic axes write 1, 10 and 100, and powers such as 10⁷ only where there are numbers from a million on or below 0.0001. Small marks stand there by themselves.
- Dates keep to what they are: an axis of whole days has no hours, and one alone has a day on each side.
- The numbers of a second axis have the colour of its line, if it has one. `tick_params(colors=...)` changes it.
- The legends of two charts over each other are one. `loc` puts each where you say.
- Numbers are always written whole: there is no offset or `1e6` at the end of an axis. Where `scilimits` ask for powers of ten, each
  number has its own.
- On a polar axis bars start at the middle. Numbers of `r` stand where there is room between the angles.
- Numbers at the `y` axis can't be turned.

## Charts beside and over charts

`matplotlib` becomes `vizers`, and `mpl_toolkits.axes_grid1` becomes `vizers.axes_grid1`.

| | What is there | Not there |
| --- | --- | --- |
| `make_axes_locatable`, `append_axes`, `Divider`, `SubplotDivider`, `HBoxDivider`, `VBoxDivider`, `Size` | sizes in inches, in parts of a chart or of what is free, `new_locator` also for several cells, `auto_adjust` | |
| `ImageGrid`, `AxesGrid`, `Grid` | `direction`, `axes_pad`, `share_all`, `share_x`, `share_y`, `label_mode`, `aspect`, and colour bars with `cbar_mode`, `cbar_location`, `cbar_size` and `cbar_pad` | |
| `RGBAxes`, `make_rgb_axes` | yes | |
| `inset_axes`, `zoomed_inset_axes`, `mark_inset` of `inset_locator` | sizes in inches or parts, `bbox_to_anchor` with any `bbox_transform`, `borderpad` | `BboxPatch` and `BboxConnector` by themselves |
| `AnchoredSizeBar`, `AnchoredDirectionArrows`, `AnchoredDrawingArea`, `AnchoredAuxTransformBox` of `anchored_artists` | yes | |
| `host_subplot`, `host_axes`, `HostAxes`, `ParasiteAxes` | `twinx`, `twiny`, `twin` with a transform, `get_aux_axes`; the legend of the host names what is in all of them | `sharex` and `sharey` with another chart than the host |
| `ax.axis["left"]` | `toggle`, `set_visible`, `set_label`, the marks, the numbers and the name | |
| `set_axes_locator` | what a divider gives | a function of your own |

- Distances are the least ones: where the numbers of two neighbours need more, they get it. So nothing has to be tried out.

## Axes along lines of their own

`mpl_toolkits.axisartist` becomes `vizers.axisartist`.

| | What is there |
| --- | --- |
| `Axes`, `AxesZero`, `HostAxes`, `ParasiteAxes` | `ax.axis[...]` with axes that can be added and taken out, `new_fixed_axis` with an `offset`, `new_floating_axis`, `toggle_axisline` |
| an axis | `line`, `major_ticks`, `major_ticklabels`, `label`, `toggle`, `set_axis_direction`, `set_ticklabel_direction`, `set_axislabel_direction`, `invert_ticklabel_direction`, `set_axisline_style` with `"->"` and `"-\|>"`, `get_helper().set_extremes` |
| `GridHelperCurveLinear` | a transform or a pair of functions, `ExtremeFinderSimple`, `angle_helper.ExtremeFinderCycle`, and locators and formatters, also functions of your own |
| `floating_axes` | `FloatingAxes` with the shape of a part of a grid, and charts over it in the coordinates of the grid |
| `angle_helper` | `LocatorDMS`, `LocatorHMS` and the others with the same places as matplotlib, `FormatterDMS`, `FormatterHMS` |

What differs in them:

- Words along a curve are never upside down. Where they would touch, some are left out, and a name goes along its line to where
  there is room.
- Words on top of data have a thin edge in the colour of the slide.
- The grid is on, as in all charts of the style. `ax.grid(False)` takes it away.

## Projections

| | What is there |
| --- | --- |
| `projection="aitoff"`, `"hammer"`, `"lambert"`, `"mollweide"` | yes, with `set_longitude_grid`, `set_latitude_grid`, `set_longitude_grid_ends`, and `center_longitude` and `center_latitude` of `lambert` |
| `register_projection`, `get_projection_class`, `get_projection_names` | yes |
| a class of your own | `_set_lim_and_transforms` with a `self.transData` that ends in `self.transAxes`, `_gen_axes_patch`, `_gen_axes_spines`, `_init_axis`, `get_xaxis_transform`, and `get_xaxis_text1_transform` for where the numbers stand |

- Lines between two points of a map are bent as the map is.
- The core draws the grid and the marks of a projection, where its transforms say. A `draw` of your own in a class of `vizers.axis` or
  `vizers.spines` is not called, and a warning says so.

## Other coordinates

`transform=` works for everything that has places, and things count for the limits where they end up.

| | What is there | Not there |
| --- | --- | --- |
| `vizers.transforms` | `Affine2D`, `Bbox`, `TransformedBbox`, `blended_transform_factory`, `composite_transform_factory`, `ScaledTranslation`, `offset_copy`, the `BboxTransform`s, `AffineDeltaTransform`, `TransformedPath`, and classes of your own with `transform_non_affine` and `inverted` | `TransformNode` and how changes are passed on: a transform is asked anew for each picture |
| A chart | `transData`, `transAxes`, `transScale`, `transLimits`, `get_xaxis_transform`, `get_yaxis_transform`, `bbox`, `viewLim`, and for a figure `transFigure`, `transSubfigure`, `dpi_scale_trans`, `bbox` | |
| An artist | `get_transform`, `set_transform`, `get_window_extent`, `set_clip_path`, `set_clip_box`, `set_clip_on` | `hexbin` and `quiver` go by the axes of their chart and refuse a transform |
| `fig.add_artist` | lines and patches on the page, behind the charts with a `zorder` below 0 | |
| `vizers.path` | `Path` with codes, known shapes, arcs, `contains_points`, `intersects_path`, `to_polygons`, `clip_to_bbox`, `interpolated` | |

`ax.transData.transform(...)` lays out the figure as it is then. matplotlib can be wrong before the first `draw`.

## Shapes

| | What is there | Not there |
| --- | --- | --- |
| `vizers.patches` | `Rectangle`, `Circle`, `Ellipse`, `Annulus`, `Arc`, `Wedge`, `Polygon`, `RegularPolygon`, `CirclePolygon`, `PathPatch`, `StepPatch`, `Arrow`, `FancyArrow`, `FancyBboxPatch`, `FancyArrowPatch`, `ConnectionPatch`, `Shadow`, with the getters and setters of their parts, `hatch`, `contains_point`, `update_from` | `mutation_aspect` of arrows |
| `BoxStyle`, `ArrowStyle`, `ConnectionStyle` | every style with all its options, by name or as a class, for shapes, for the `bbox` of words and for `annotate`; a function of your own as a `boxstyle`; `patchA`, `patchB`, `relpos` | arrows and ways of your own |
| `vizers.collections` | `PatchCollection` with `match_original`, `PathCollection`, `PolyCollection`, `LineCollection`, `RegularPolyCollection`, `StarPolygonCollection`, `AsteriskPolygonCollection`, `CircleCollection`, `EllipseCollection` in all units, `EventCollection`; `offsets`, `offset_transform`, `sizes`, numbers with a `cmap` | |
| `ax.patch`, `fig.patch` | colour, `alpha`, `visible`, and as what something else is cut to | its edge: take `ax.spines` |
| `gid` | the `id` of a group in an SVG | in space |
| `sticky_edges`, `fig.subplotpars` | yes | |
| `draw` of a class of your own, `canvas.mpl_connect("draw_event", ...)` | called before each picture | |

The axes follow shapes, which matplotlib does not do. A `PathPatch` has an edge only if you ask for one, and heads of arrows are a
little longer than matplotlib's unless you give their size. An arc ends where you say at each size of the page, and a hole is not
inside of a ring.

## Statistical charts

| Function | Works | Not yet |
| --- | --- | --- |
| `boxplot` | `notch`, `sym`, `orientation`, `vert`, `whis`, `positions`, `widths`, `patch_artist`, `showmeans`, `meanline`, `showcaps`, `showbox`, `showfliers`, `capwidths`, `tick_labels`, `manage_ticks`, `label`, `zorder`; in `boxprops` colours and `linewidth`, in `medianprops`, `whiskerprops` and `capprops` `color`, `linewidth` and `linestyle`, in `meanprops` those and the marker, `hatch`, in `flierprops` `marker`, `markersize` and colour; `bootstrap`, `usermedians`, `conf_intervals`, `autorange`; `["boxes"]`, `["medians"]`, `["whiskers"]`, `["caps"]`, `["means"]` and `["fliers"]` one by one | |
| `bxp`, `violin` | the statistics of `cbook.boxplot_stats` and `cbook.violin_stats`, and what `boxplot` and `violinplot` take | |
| `violinplot` | `positions`, `orientation`, `vert`, `widths`, `showmeans`, `showextrema`, `showmedians`, `quantiles`, `points`, `bw_method` by name or number, `side`, `facecolor`, `linecolor`, `hatch`, a function as `bw_method`; `["bodies"][i].set_facecolor(...)`, `["cmeans"]`, `["cbars"]` and so on | |
| `errorbar` | `yerr`, `xerr` (one, one for each, or two rows), `fmt`, `ecolor`, `elinewidth`, `elinestyle`, `capsize`, `capthick`, `barsabove`, `errorevery`, `lolims`, `uplims`, `xlolims`, `xuplims`, and what `plot` takes | |
| `fill_between`, `fill_betweenx` | `where`, `interpolate`, `step`, colours, `linewidth`, `linestyle`, `hatch`, `alpha`, `label`, `zorder` | |
| `stackplot` | `labels`, `colors`, all four of `baseline`, `alpha`, `edgecolor`, `linewidth`, `hatch` | |
| `pie` | `explode`, `labels`, `colors`, `autopct`, `pctdistance`, `labeldistance`, `startangle`, `counterclock`, `radius`, `center`, `normalize`, `textprops`, `rotatelabels`, `frame`, `hatch`, `shadow`; in `wedgeprops` `width`, `edgecolor`, `linewidth`, `alpha` | |
| `barh` | `height`, `left`, `align`, and what `bar` takes | |
| `step` | `where`, and what `plot` takes | |
| `stem` | `linefmt`, `markerfmt`, `basefmt`, `bottom`, `label`, `orientation` | a line in `markerfmt` |

What differs in them:

- Boxes are full, without caps; `patch_artist=False` and `showcaps=True` bring both back.
- Violins mark the median and the quartiles, not the ends; `showmedians=False` and `showextrema=True` change that.
- `boxplot` leaves NaN out. matplotlib draws no box for a group with one.
- `fill_between` is see-through (`alpha=0.3`) unless `alpha` is given.
- A pie starts at twelve o'clock and goes with the clock. With a `startangle` it goes as in matplotlib. A share that does not fit on its wedge stands beside it, with the name.
- `boxplot` and `violinplot` give one object for all boxes. It answers as matplotlib's dict of lists does.

## Matrices, contours and arrows

What is not listed as an argument here raises an error, and is never ignored in silence.

| Function | Arguments |
| --- | --- |
| `imshow`, `matshow` | `cmap`, `norm`, `vmin`, `vmax`, `clim`, `aspect`, `origin`, `extent`, `alpha` (one for all, or one for each cell), all 17 kinds of `interpolation`, `interpolation_stage`. Numbers, or colours as `(rows, columns, 3 or 4)` |
| `pcolormesh`, `pcolor`, `pcolorfast` | `X` and `Y` as edges or middles, in one or two dimensions; `cmap`, `norm`, `vmin`, `vmax`, `alpha` (one for all, or one for each cell), `edgecolors`, `linewidth`, `shading`: `auto`, `flat`, `nearest` or `gouraud` |
| `contour`, `contourf` | `X`, `Y`, `levels`, `colors`, `cmap`, `norm`, `vmin`, `vmax`, `alpha`, `extend`, `extent`, `origin`, `corner_mask`, `locator`, for bands `hatches`, and for lines `linewidths`, `linestyles` and `negative_linestyles` |
| `clabel` | `levels`, `fontsize`, `fmt`, `colors`, `manual` places |
| `quiver` | `X`, `Y`, `C`, `scale`, `scale_units` and `units` of every kind, `angles`: `uv`, `xy` or degrees, `headwidth`, `headlength`, `headaxislength`, `minshaft`, `minlength`, `pivot`, `width`, `color`, `cmap`, `norm`, `alpha` |
| `quiverkey` | `angle`, `coordinates`, `color`, `labelsep`, `labelpos`, `labelcolor`, `fontproperties` |
| `colorbar` | `label`, `ticks`, `format`, `shrink`, `extend`, `location`, `orientation`, `ax` with one chart or several, `cax`, `spacing`, `drawedges`, `boundaries`, `values`, `anchor`, `minorticks_on`, `add_lines`, and any `cm.ScalarMappable`; `fraction`, `pad` and `aspect` change nothing |

Of its own, vizers has `values=True` for `imshow` and `pcolormesh`, which writes the numbers into the cells.

**Different on purpose:**

- The default map belongs to the style and is not viridis: `azure`, `glow` on dark slides, `ink` in `mono`. A norm about a
  middle (`CenteredNorm`, `TwoSlopeNorm`) takes one of two hues: `balance` or `balance_dark`. `mono` has no such map.
- All maps of matplotlib are there by their names, `jet` too, and `cmap=` also takes a map object of matplotlib.
- Cells that are large are parted by a thin gap, as the bars of a histogram are.
- `matshow` has the numbers of the columns below and not above.
- Lines and arrows in the map of a style leave out its palest part, which can't be seen on a slide.

`vizers.colors` has `Normalize`, `LogNorm`, `SymLogNorm` (base 10), `PowerNorm`, `TwoSlopeNorm`, `CenteredNorm`,
`BoundaryNorm`, `AsinhNorm`, `FuncNorm`, `BASE_COLORS`, `TABLEAU_COLORS`, `CSS4_COLORS`, `ListedColormap`, `LinearSegmentedColormap.from_list` and `from_levels_and_colors`. `vizers.colormaps`, `plt.cm`
and `plt.get_cmap` have the maps, `tab10`, `Set2` and the like among them, and `vizers.color_sequences` has the colours of those.

Colours have all of matplotlib's names, those of the xkcd survey too, and may come with how opaque they are: `("green", 0.3)`.
`LinearSegmentedColormap` takes parts with jumps and `gamma`, both `register` names of your own, and a `colorizer.Colorizer` is
shared by several pictures. Colours are kept as whole numbers from 0 to 255, so that `cmap(0.3)` is off by up to 0.002.
The cycle of colours is that of the style and not `tab10`; `plt.style.use("tableau-colorblind10")` or `axes.prop_cycle` change it.

## Charts in space

`add_subplot(projection="3d")`, `subplots(subplot_kw={"projection": "3d"})` and `plt.axes(projection="3d")`.

| matplotlib | vizers |
| --- | --- |
| `plot`, `plot3D` | yes, with `zs` and `zdir` |
| `scatter`, `scatter3D` | yes, with `c` as numbers and `cmap`, `zs`, `zdir`; far points are paler only with `depthshade=True` |
| `plot_surface` | yes, with `cmap`, `vmin`, `vmax`, `edgecolor`, `norm`, `shade`, `alpha`, `facecolors`, `lightsource`, `rstride`, `cstride`, `rcount` and `ccount`. All rows and columns are drawn up to 200 each way, where matplotlib takes 50 |
| `plot_wireframe` | yes; at most 30 lines each way unless asked, where matplotlib takes 50 |
| `bar3d` | yes; `x` and `y` may be names |
| `view_init`, `set_box_aspect`, `set_proj_type`, `set_aspect` | yes, with `roll` and `zoom`, and without `vertical_axis`; the aspect is `"equal"`, of all axes or as `"equalxy"` of two, or `"auto"` |
| `set_zlim`, `set_zlabel`, `set_zticks`, `set_zticklabels`, `invert_zaxis` | yes |
| `plot_trisurf`, `voxels`, `fill_between` | yes, with colours for each piece, `edgecolor`, `shade` and `lightsource` |
| `contour`, `contourf`, `tricontour`, `tricontourf` | yes, with `zdir` and `offset`, `extend3d` and `clabel` |
| `quiver`, `stem`, `errorbar`, `bar` with `zs` and `zdir` | yes |
| `add_collection3d` | `Poly3DCollection` and `Line3DCollection` of `vizers.art3d`, and flat ones of `vizers.collections` with `zs` and `zdir` |
| `text`, `text2D` | yes; with `zdir` words go along an axis or a direction |
| `colorbar` | yes, of all that has a map |
| `colors.LightSource` | `hillshade`, `shade`, `shade_rgb` with the blends of matplotlib |

What differs on purpose: data beyond the limits is cut, and surfaces that cross are drawn right, where matplotlib paints one over
the other. `zorder` only decides between things at the same depth.

## Animations

| matplotlib | vizers |
| --- | --- |
| `animation.FuncAnimation` | Yes. `func` is called once for each frame, however many files are saved. |
| `Animation.save` | `.gif`, `.mp4`, animated `.png` and `.html`. `writer` is taken and changes nothing; `codec`, `bitrate`, `metadata`, `extra_args` and `savefig_kwargs` are refused. |
| `frames=None` | Needs `save_count`. |
| `repeat`, `repeat_delay` | Yes, in the file: `repeat=False` makes a GIF that plays once, and the last frame stays for the delay. |
| `blit`, `cache_frame_data` | Taken; they change nothing. |
| Limits | Hold the data of all frames and stand still. Those that `func` sets with `set_xlim` or `set_ylim` move. |
| Colours for numbers | Hold the data of all frames too, where matplotlib keeps those of the first. `vmin`, `vmax` and `set_clim` decide otherwise. |
| `ArtistAnimation` | Yes. What is in no frame is there all the time. |
| `to_jshtml`, `to_html5_video`, `animation.html`, in a notebook too | Yes. The page has a slider, buttons and keys, and needs nothing from the network. |
| `pause`, `resume`, playing in a window | Yes. |
| `Line2D.set_data`, `set_xdata`, `set_ydata`, `PathCollection.set_offsets`, `set_sizes` | Yes. |
| `for bar in bars: bar.set_height(...)` | Yes, and `bars.set_heights([...])` for all at once. Of one bar there is also `set_color`. |
| `title.set_text`, and the setters of text, guides and labels | Yes. |
| — | `Transition`: matplotlib has nothing like it. Lines, points, bars and the camera move; all other kinds fade from one state to the next. |

What plays where, by the documentation of Microsoft, Google and Apple, and for a GIF in Keynote by a guide of Envato Tuts+. It was
not tried in the programs themselves:

| | PowerPoint | Google Slides | Keynote | Transparent |
| --- | --- | --- | --- | --- |
| `.gif` | Yes | Yes | Yes | Yes, but no half-transparent pixels: edges are blended with the style's background |
| `.mp4` (H.264) | Yes | Yes, from Google Drive | Yes | No |
| Animated `.png` | A still picture | Not documented | Not documented | Yes |

## Helpers and sample data

`vizers.cbook` has `boxplot_stats`, `violin_stats`, `get_sample_data`, `flatten`, `contiguous_regions`, `pts_to_prestep` and its
like, `simple_linear_interpolation`, `CallbackRegistry` and some more. `get_sample_data` reads the files of a matplotlib that is
installed beside vizers, or of the folder in `VIZERS_DATA_PATH`. vizers has no copies, since not all of these files say what may be
done with them.

## What is not there yet

- **Places:** scales of your own.
- **Shapes:** `sankey`.
- **Windows:** `pick_event`, `widgets`, `ginput`.
- **Helpers:** `units`, `mlab`, `scale`, and image classes of your own that draw with matplotlib's renderer.
- **Looks:** frames around a whole figure.
- **Dates:** another epoch than 1970, which changes only numbers that nobody sees.
- **In space:** `vertical_axis` of `view_init`.
- **Colours:** maps of two and more variables, such as `BivarColormap`.

## What differs

- **The look.** That is the point: see the styles in the README. `style` is an argument of `figure`, `subplots` and `savefig`.
- **A figure is 6.4 by 4 inches** at 200 pixels per inch, in place of 6.4 by 4.8 at 100, and transparent.
- **Titles are at the left**, and legends above the chart. `loc="center"` and `legend(loc="upper right")` move them.
- **Layout is automatic**, so `tight_layout` does nothing, and `subplots_adjust` asks for the least distances.
- **One cycle of colours** for all kinds of charts in an axes. matplotlib starts again for bars and points. Only
  `fill_between` counts on its own, so that a band has the colour of its line.
- **A bar is half as wide as its place** unless `width` is given, in place of 0.8.
- **An axis starts at zero if that is near**, and has whole numbers only where all data is whole.
- **`subplots` gives a grid of its own**, not an array: it has `shape`, `flat`, `T`, `ravel()`, `reshape()` and indices such as `[0, 1]`
  and `[:, 0]`, and `np.array(axs)` makes an array of it.
