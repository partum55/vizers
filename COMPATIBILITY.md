# Compatibility

What vizers has of `matplotlib.pyplot`, and where it deliberately differs. The reference is matplotlib 3.11.
`tests/test_matplotlib_code.py` runs the same code on both, and holds a list of common code that vizers refuses.

What is not there raises an error that says so. vizers never ignores an argument that would change the picture.

## What is there

| matplotlib | vizers |
| --- | --- |
| `plot` | `y`, `x, y`, formats such as `"r--o"`, several in one call, columns; `color`, `linewidth`, `linestyle`, `marker`, `markersize`, `alpha`, `label`, `zorder` and their short names |
| `scatter` | `s`, `c` as colours, `marker`, `edgecolors`, `linewidths`, `alpha`, `label` |
| `bar` | names or numbers, `width`, `bottom`, `align`, `color` for all or each, `edgecolor`, `linewidth` |
| `hist` | `bins` as a number or edges, `range`, `density`; one data set at a time. Counts equal NumPy's |
| `figure`, `subplots`, `subplot`, `add_subplot` | `figsize`, `dpi`, `sharex`, `sharey`, `squeeze`, charts over several cells |
| `title`, `xlabel`, `ylabel`, `suptitle`, `legend`, `grid`, `axis` | without arguments for fonts |
| `xlim`, `ylim`, `xticks`, `yticks`, `tick_params` | limits, places, names, `rotation` along `x` |
| `savefig` | PNG and SVG, `dpi`, `transparent`, `facecolor`, `format` |
| `show` | a picture in a notebook, or in the viewer of the computer. No window to zoom in |
| `gca`, `gcf`, `close`, `clf`, `cla` | yes |

Data are lists, and arrays of numers, NumPy and pandas. Names make an axis of names.

## What is not there yet

- **Kinds of charts:** `fill_between`, `barh`, `errorbar`, `pie`, `boxplot`, `imshow`, `contour` and animations.
- **Things on a chart:** `text`, `annotate`, `axhline`, `axvline`, a second axis with `twinx`.
- **Axes:** logarithmic ones, and dates: pass dates as strings.
- **Colours for numbers** in a flat `scatter(c=numbers, cmap=...)`.
- **Text:** `$x^2$` is drawn as it stands. There is one font, and its sizes belong to the style.
- **`rcParams`**, and matplotlib's style sheets.
- **PDF** and other formats.

## What differs

- **The look.** That is the point: see the styles in the README. `style` is an argument of `figure`, `subplots` and `savefig`.
- **A figure is 6.4 by 4 inches** at 200 pixels per inch, in place of 6.4 by 4.8 at 100, and transparent.
- **Titles are at the left**, and legends above the chart. `loc="center"` and `legend(loc="upper right")` move them.
- **Layout is automatic**, so `tight_layout` and `subplots_adjust` do nothing, and `bbox_inches` changes nothing.
- **One cycle of colours** for all kinds of charts in an axes. matplotlib starts again for bars and points.
- **A bar is half as wide as its place** unless `width` is given, in place of 0.8.
- **An axis starts at zero if that is near**, and has whole numbers only where all data is whole.
- **`subplots` gives a grid of its own**, not an array: it has `shape`, `flat`, `ravel()` and indices such as `[0, 1]` and `[:, 0]`.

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
