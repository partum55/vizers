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

- **Kinds of charts:** `fill_between`, `barh`, `errorbar`, `pie`, `boxplot`, `imshow`, `contour` and 3D.
- **Things on a chart:** `text`, `annotate`, `axhline`, `axvline`, a second axis with `twinx`.
- **Axes:** logarithmic ones, and dates: pass dates as strings.
- **Colours for numbers** in `scatter(c=numbers, cmap=...)`.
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

## Animations

| matplotlib | vizers |
| --- | --- |
| `animation.FuncAnimation` | Yes. `func` is called once for each frame, however many files are saved. |
| `Animation.save` | `.gif`, `.mp4` and animated `.png`. `writer` is taken and changes nothing; `codec`, `bitrate`, `metadata`, `extra_args` and `savefig_kwargs` are refused. |
| `frames=None` | Needs `save_count`. |
| `repeat`, `repeat_delay` | Yes, in the file: `repeat=False` makes a GIF that plays once, and the last frame stays for the delay. |
| `blit`, `cache_frame_data` | Taken; they change nothing. |
| Limits | Hold the data of all frames and stand still. Those that `func` sets with `set_xlim` or `set_ylim` move. |
| `ArtistAnimation`, `to_jshtml`, `to_html5_video`, live windows, `pause` | No. |
| `Line2D.set_data`, `set_xdata`, `set_ydata`, `PathCollection.set_offsets`, `set_sizes` | Yes. |
| `for bar in bars: bar.set_height(...)` | Yes, and `bars.set_heights([...])` for all at once. Other setters of one bar: no. |
| `title.set_text` | No: call `ax.set_title` in `func`. |
| — | `Transition`: matplotlib has nothing like it. |

What plays where, by the documentation of Microsoft, Google and Apple, and for a GIF in Keynote by a guide of Envato Tuts+. It was
not tried in the programs themselves:

| | PowerPoint | Google Slides | Keynote | Transparent |
| --- | --- | --- | --- | --- |
| `.gif` | Yes | Yes | Yes | Yes, but no half-transparent pixels: edges are blended with the style's background |
| `.mp4` (H.264) | Yes | Yes, from Google Drive | Yes | No |
| Animated `.png` | A still picture | Not documented | Not documented | Yes |
