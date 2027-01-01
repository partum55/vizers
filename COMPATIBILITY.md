# Compatibility

What vizers has of `matplotlib.pyplot`, and where it deliberately differs. The reference is matplotlib 3.11.
`tests/test_matplotlib_code.py` runs the same code on both, and holds a list of common code that vizers refuses.

What is not there raises an error that says so. vizers never ignores an argument that would change the picture.

## What is there

| matplotlib | vizers |
| --- | --- |
| `plot` | `y`, `x, y`, formats such as `"r--o"`, several in one call, columns; `color`, `linewidth`, `linestyle`, `marker`, `markersize`, `markerfacecolor`, `markeredgecolor`, `markeredgewidth`, `markevery` by points, `drawstyle`, `alpha`, `label`, `zorder` and their short names |
| `scatter` | `s`, `c` as colours, `marker`, `edgecolors`, `linewidths`, `alpha`, `label` |
| `bar` | names or numbers, `width`, `bottom`, `align`, `color` for all or each, `edgecolor`, `linewidth` |
| `hist` | `bins` as a number or edges, `range`, `density`; one data set at a time. Counts equal NumPy's |
| `figure`, `subplots`, `subplot`, `add_subplot` | `figsize`, `dpi`, `sharex`, `sharey`, `squeeze`, charts over several cells |
| `title`, `xlabel`, `ylabel`, `suptitle`, `legend`, `grid`, `axis` | without arguments for fonts |
| `xlim`, `ylim`, `xticks`, `yticks`, `tick_params` | limits, places, names, `rotation` along `x` |
| `savefig` | PNG and SVG, `dpi`, `transparent`, `facecolor`, `format` |
| `show` | a picture in a notebook, or in the viewer of the computer. No window to zoom in |
| `gca`, `gcf`, `close`, `clf`, `cla` | yes |

| `setp`, `getp`, `get`, `findobj`, and `get_...` of charts, lines, points, areas, bars and shapes | `line.get_color()` is `"C0"` while the line follows the style: `colors.to_rgb` makes numbers of it. Points that were given no edge say that they have none |
| `patches` | `Rectangle`, `Circle`, `Ellipse`, `Polygon`, `Wedge`, `Arc`, `RegularPolygon`; the axes follow them, which matplotlib does not do. No `hatch` and no `transform` |

`docs/matplotlib.toml` has every public name of matplotlib with its state in vizers, and a test checks it.

Data are lists, and arrays of numers, NumPy and pandas. Names make an axis of names.

## Axes

| matplotlib | vizers |
| --- | --- |
| `set_xscale`, `xscale`, `loglog`, `semilogx`, `semilogy` | `linear`, `log`, `symlog`, `logit`, `asinh`, and `function` and `functionlog` with two functions of your own; `base`, `subs`, `linthresh`, `linscale`, `linear_width`, `nonpositive` |
| dates | `datetime`, `date`, `numpy.datetime64`, arrays of numers, pandas with time zones and periods, wherever numbers go: also as limits and marks, and `timedelta` as the width of a bar. An axis of dates writes the larger unit once, in a second row. `vizers.dates` has the locators and formatters, `date2num` and the rest, and `set_language("uk")` for Ukrainian months |
| `twinx`, `twiny`, `secondary_xaxis`, `secondary_yaxis` | yes |
| `projection="polar"`, `polar`, `rgrids`, `thetagrids` | yes, with lines, points, bars, areas, contours, `pcolormesh` and the rest; `set_theta_zero_location`, `set_theta_direction`, `set_thetamin`, `set_thetamax`, `set_rlim`, `set_rorigin`, `set_rlabel_position`. |
| `vizers.ticker` | locators and formatters, also a function and a class of your own; `minorticks_on`, `locator_params`, `ticklabel_format`, `tick_params` with `which`, sides, lengths, colours and the grid |
| `margins`, `autoscale`, `set_xbound`, `invert_xaxis`, `axis` | yes |
| `ax.spines` | `set_visible`, `set_color`, `set_linewidth`, `set_position` with `"zero"`, `"center"`, `("data", v)`, `("axes", v)` and `("outward", points)` |

What differs in them:

- Logarithmic axes write 1, 10 and 100, and powers such as 10⁷ only where there are numbers from a million on or below 0.0001. Small marks stand there by themselves.
- Dates keep to what they are: an axis of whole days has no hours, and one alone has a day on each side.
- The numbers of a second axis have the colour of its line, if it has one. `tick_params(colors=...)` changes it.
- The legends of two charts over each other are one. `loc` puts each where you say.
- Numbers are always written whole: there is no offset or `1e6` at the end of an axis. Where `scilimits` ask for powers of ten, each
  number has its own.
- On a polar axis bars start at the middle. Numbers of `r` stand where there is room between the angles.
- Numbers at the `y` axis can't be turned.

## Statistical charts

| Function | Works | Not yet |
| --- | --- | --- |
| `boxplot` | `notch`, `sym`, `orientation`, `vert`, `whis`, `positions`, `widths`, `patch_artist`, `showmeans`, `showcaps`, `showfliers`, `tick_labels`, `manage_ticks`, `label`, `zorder`; in `boxprops` colours and `linewidth`, in `medianprops` `color` and `linewidth`, in `whiskerprops` `linewidth`, in `flierprops` `marker`, `markersize` and colour; `["boxes"][i].set_facecolor(...)` | `bootstrap`, `usermedians`, `conf_intervals`, `meanline`, `showbox`, `capprops`, `meanprops`, `autorange`, `capwidths`; whiskers, medians and outliers one by one; `bxp` |
| `violinplot` | `positions`, `orientation`, `vert`, `widths`, `showmeans`, `showextrema`, `showmedians`, `quantiles`, `points`, `bw_method` by name or number, `side`, `facecolor`; `["bodies"][i].set_facecolor(...)` | `linecolor`, a function as `bw_method`; `violin` |
| `errorbar` | `yerr`, `xerr` (one, one for each, or two rows), `fmt`, `ecolor`, `elinewidth`, `capsize`, `barsabove`, `errorevery`, and what `plot` takes | `lolims`, `uplims`, `xlolims`, `xuplims`, `capthick`, `elinestyle` |
| `fill_between`, `fill_betweenx` | `where`, `interpolate`, `step`, colours, `linewidth`, `alpha`, `label`, `zorder` | `hatch`, `linestyle` |
| `stackplot` | `labels`, `colors`, all four of `baseline`, `alpha`, `edgecolor`, `linewidth` | `hatch` |
| `pie` | `explode`, `labels`, `colors`, `autopct`, `pctdistance`, `labeldistance`, `startangle`, `counterclock`, `radius`, `center`, `normalize`; in `wedgeprops` `width`, `edgecolor`, `linewidth`, `alpha` | `shadow`, `textprops`, `rotatelabels`, `frame`, `hatch`; `pie_label` |
| `barh` | `height`, `left`, `align`, colours, `linewidth`, `alpha`, `label` | `xerr`, `yerr`, `tick_label` |
| `step` | `where`, and what `plot` takes | |
| `stem` | `linefmt`, `markerfmt`, `basefmt`, `bottom`, `label`, `orientation` | a line style in `basefmt`, a line in `markerfmt` |

What differs in them:

- Boxes are full, without caps; `patch_artist=False` and `showcaps=True` bring both back.
- Violins mark the median and the quartiles, not the ends; `showmedians=False` and `showextrema=True` change that.
- `boxplot` leaves NaN out. matplotlib draws no box for a group with one.
- `fill_between` is see-through (`alpha=0.3`) unless `alpha` is given.
- A pie starts at twelve o'clock and goes with the clock. A share that does not fit on its wedge stands beside it, with the name.
- `boxplot` and `violinplot` give one object for all boxes, not a dict of lists. It answers to `["boxes"]` or `["bodies"]`.

## Matrices, contours and arrows

What is not listed as an argument here raises an error, and is never ignored in silence.

| Function | Arguments |
| --- | --- |
| `imshow`, `matshow` | `cmap`, `norm`, `vmin`, `vmax`, `aspect`, `origin`, `extent`, `alpha` (one for all), `interpolation`: `nearest`, `bilinear` or `bicubic`. Numbers, or colours as `(rows, columns, 3 or 4)` |
| `pcolormesh`, `pcolor` | `X` and `Y` as edges or middles, in one or two dimensions; `cmap`, `norm`, `vmin`, `vmax`, `alpha`, `edgecolors`, `linewidth`, `shading`: `auto`, `flat` or `nearest` |
| `contour`, `contourf` | `X`, `Y`, `levels`, `colors`, `cmap`, `norm`, `vmin`, `vmax`, `alpha`, `extend`, and for lines `linewidths` and one `linestyles` |
| `clabel` | `levels`, `fontsize`, `fmt` |
| `quiver` | `X`, `Y`, `C`, `scale`, `scale_units`: `width`, `height`, `inches` or `xy`, `angles`: `uv` or `xy`, `pivot`, `width`, `color`, `cmap`, `norm`, `alpha` |
| `colorbar` | `label`, `ticks`, `shrink`, `extend`; `fraction`, `pad` and `aspect` change nothing |

Of its own, vizers has `values=True` for `imshow` and `pcolormesh`, which writes the numbers into the cells.

**Not there:** `shading="gouraud"`, `hatches`, `corner_mask=False`, `negative_linestyles`, `extent` and `origin` of contours, a
line style for each contour, an `alpha` for each cell, other kinds of `interpolation`, `units`, `headwidth` and its like,
`quiverkey`, `streamplot`, `tricontour`, `hexbin`, colour bars below a chart, in axes of their own (`cax`) or shared by
several charts, and `scatter(c=numbers)`.

**Different on purpose:**

- The default map belongs to the style and is not viridis: `azure`, `glow` on dark slides, `ink` in `mono`. A norm about a
  middle (`CenteredNorm`, `TwoSlopeNorm`) takes one of two hues: `balance` or `balance_dark`. `mono` has no such map.
- There is no `jet`, `turbo` or other rainbow. `cmap=` also takes a map object of matplotlib, if you need one.
- Cells that are large are parted by a thin gap, as the bars of a histogram are.
- `matshow` has the numbers of the columns below and not above.
- Lines and arrows in the map of a style leave out its palest part, which can't be seen on a slide.

`vizers.colors` has `Normalize`, `LogNorm`, `SymLogNorm` (base 10), `PowerNorm`, `TwoSlopeNorm`, `CenteredNorm`,
`BoundaryNorm`, `AsinhNorm`, `FuncNorm`, `ListedColormap`, `LinearSegmentedColormap.from_list` and `from_levels_and_colors`. `vizers.colormaps`, `plt.cm`
and `plt.get_cmap` have the maps.

## Charts in space

`add_subplot(projection="3d")`, `subplots(subplot_kw={"projection": "3d"})` and `plt.axes(projection="3d")`.

| matplotlib | vizers |
| --- | --- |
| `plot`, `plot3D` | yes; `zdir` other than `"z"` is refused |
| `scatter`, `scatter3D` | yes, with `c` as numbers and `cmap`; far points are not paler, and `depthshade=True` is refused |
| `plot_surface` | yes, with `cmap`, `vmin`, `vmax`, `edgecolor`, `shade`, `alpha`; no `facecolors`, `norm` and `lightsource`. All rows and columns are drawn up to 200 each way, where matplotlib takes 50 |
| `plot_wireframe` | yes; at most 30 lines each way unless asked, where matplotlib takes 50 |
| `bar3d` | yes; `x` and `y` may be names |
| `view_init`, `set_box_aspect`, `set_proj_type`, `set_aspect` | yes; no `roll`, `vertical_axis` and `zoom`; the aspect is `"equal"` or `"auto"` |
| `set_zlim`, `set_zlabel`, `set_zticks`, `set_zticklabels`, `invert_zaxis` | yes |
| `plot_trisurf`, `contour`, `quiver`, `voxels`, `stem`, `text`, `bar` with `zs` | no |
| a colour bar of a surface | no |

What differs on purpose: data beyond the limits is cut, and surfaces that cross are drawn right, where matplotlib paints one over
the other. `zorder` only decides between things at the same depth.

## Animations

| matplotlib | vizers |
| --- | --- |
| `animation.FuncAnimation` | Yes. `func` is called once for each frame, however many files are saved. |
| `Animation.save` | `.gif`, `.mp4` and animated `.png`. `writer` is taken and changes nothing; `codec`, `bitrate`, `metadata`, `extra_args` and `savefig_kwargs` are refused. |
| `frames=None` | Needs `save_count`. |
| `repeat`, `repeat_delay` | Yes, in the file: `repeat=False` makes a GIF that plays once, and the last frame stays for the delay. |
| `blit`, `cache_frame_data` | Taken; they change nothing. |
| Limits | Hold the data of all frames and stand still. Those that `func` sets with `set_xlim` or `set_ylim` move. |
| Colours for numbers | Hold the data of all frames too, where matplotlib keeps those of the first. `vmin`, `vmax` and `set_clim` decide otherwise. |
| `ArtistAnimation` | Yes. What is in no frame is there all the time. |
| `to_jshtml`, `to_html5_video`, live windows, `pause` | No. |
| `Line2D.set_data`, `set_xdata`, `set_ydata`, `PathCollection.set_offsets`, `set_sizes` | Yes. |
| `for bar in bars: bar.set_height(...)` | Yes, and `bars.set_heights([...])` for all at once. Of one bar there is also `set_color`. |
| `title.set_text` | No: call `ax.set_title` in `func`. |
| — | `Transition`: matplotlib has nothing like it. Lines, points, bars and the camera move; all other kinds fade from one state to the next. |

What plays where, by the documentation of Microsoft, Google and Apple, and for a GIF in Keynote by a guide of Envato Tuts+. It was
not tried in the programs themselves:

| | PowerPoint | Google Slides | Keynote | Transparent |
| --- | --- | --- | --- | --- |
| `.gif` | Yes | Yes | Yes | Yes, but no half-transparent pixels: edges are blended with the style's background |
| `.mp4` (H.264) | Yes | Yes, from Google Drive | Yes | No |
| Animated `.png` | A still picture | Not documented | Not documented | Yes |

## What is not there yet

- **Kinds of charts:** `hexbin`, `hist2d`, `streamplot`, `tricontour`, `eventplot`, and all else that is not named on
  this page.
- **Things on a chart:** `text`, `annotate`, `axhline`, `axvline`.
- **Colours for numbers** in a flat `scatter(c=numbers, cmap=...)`.
- **Text:** `$x^2$` is drawn as it stands. There is one font, and its sizes belong to the style.
- **`rcParams`**, and matplotlib's style sheets.
- **PDF** and other formats.

## What differs

- **The look.** That is the point: see the styles in the README. `style` is an argument of `figure`, `subplots` and `savefig`.
- **A figure is 6.4 by 4 inches** at 200 pixels per inch, in place of 6.4 by 4.8 at 100, and transparent.
- **Titles are at the left**, and legends above the chart. `loc="center"` and `legend(loc="upper right")` move them.
- **Layout is automatic**, so `tight_layout` and `subplots_adjust` do nothing, and `bbox_inches` changes nothing.
- **One cycle of colours** for all kinds of charts in an axes. matplotlib starts again for bars and points. Only
  `fill_between` counts on its own, so that a band has the colour of its line.
- **A bar is half as wide as its place** unless `width` is given, in place of 0.8.
- **An axis starts at zero if that is near**, and has whole numbers only where all data is whole.
- **`subplots` gives a grid of its own**, not an array: it has `shape`, `flat`, `ravel()` and indices such as `[0, 1]` and `[:, 0]`.
