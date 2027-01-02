"""What all kinds of artists share."""

import copy
from types import SimpleNamespace

from . import _vizers
from ._data import are_numbers, colors, many, numbers, values
from ._state import PLACING, ArtistState, CollectionState, LineState, PointsState
from .cm import ScalarMappable as Free
from .colors import Normalize, colormap_parts, named_norm, norm_parts


def only(name, rest):
    """Says what is not there, instead of drawing something else than was asked for."""
    if rest:
        raise TypeError(f"vizers does not have {', '.join(map(repr, rest))} of {name} yet")


_ALIASES = {
    "c": "color",
    "lw": "linewidth",
    "ls": "linestyle",
    "ms": "markersize",
    "fc": "facecolor",
    "ec": "edgecolor",
    "edgecolors": "edgecolor",
    "facecolors": "facecolor",
    "linewidths": "linewidth",
    "linestyles": "linestyle",
    "ds": "drawstyle",
    "mfc": "markerfacecolor",
    "mec": "markeredgecolor",
    "mew": "markeredgewidth",
    "aa": "antialiased",
    "hatchcolors": "hatchcolor",
}


def take(name, given, keys):
    """The arguments of an artist by the names of the core, with matplotlib's short names resolved."""
    given = {_ALIASES.get(k, k): v for k, v in given.items()}
    # An animation finds out by itself what moves, and in files of lines a matrix is one picture already.
    given = {k: v for k, v in given.items() if k not in ("animated", "rasterized")}
    only(name, [k for k in given if k not in keys])
    return {keys[k]: v for k, v in given.items() if v is not None}


def _setter(name):
    def setter(self, value):
        self.set(**{name: value})

    setter.__name__ = f"set_{name}"
    return setter


class Artist(ArtistState):
    """Something in a chart. Its setters change it where it is. One that is made by itself waits to be added to a chart."""

    _keys = {
        "label": "label",
        "alpha": "alpha",
        "zorder": "zorder",
        "path_effects": "effects",
        "visible": "visible",
        "transform": "transform",
        "clip_on": "clip_on",
        "clip_box": "clip_box",
        "clip_path": "clip_path",
        "url": "link",
        "gid": "id",
    }

    def __init_subclass__(cls):
        """A setter for everything that can be given when it is made, by its short name too: `set_linewidth`, `set_lw`."""
        super().__init_subclass__()
        for name in [*cls._keys, *(short for short, name in _ALIASES.items() if name in cls._keys)]:
            if name != "antialiased" and _ALIASES.get(name) != "antialiased" and not hasattr(cls, f"set_{name}"):
                setattr(cls, f"set_{name}", _setter(name))

    _axes = figure = _index = None

    @property
    def axes(self):
        """The chart that it is in."""
        return self._axes

    @axes.setter
    def axes(self, axes):
        self._axes = axes

    def _wait(self, made, given):
        """Keeps what it was made of, and its look, until it is in a chart."""
        self._label = str(given.get("label", ""))
        self._made, self._waiting = made, given

    def _put(self, key, value):
        if key == "effects":
            value = self._effects = list(value or ())
        if self._index is None:
            if getattr(self, "_made", None) is None:
                raise ValueError("this was taken out of its chart")
            self._waiting[key] = value
            return
        if key in PLACING:
            value = self._placed(key, value)
        self.figure._core.set_artist(self.axes._index, self._index, key, value)

    def _enter(self, axes):
        """Has the core of a chart make what waited, and gives its number there."""
        raise TypeError(
            f"vizers can't add a {type(self).__name__} that was made by itself: the functions of a chart make it"
        )

    def _join(self, axes):
        """What `add_artist` does."""
        return axes._adopt(self)

    def _home(self):
        """The core that has it, the number of its chart and its own. One that waits gets a figure which nobody sees."""
        if self._index is not None:
            return self.figure._core, self.axes._index, self._index
        if getattr(self, "_made", None) is None:
            raise RuntimeError("this is in no chart: it was taken out of its own for good, so make another one")
        core = _vizers.Figure()
        core.add_at((0, 0, 1, 1))
        twin = copy.copy(self)
        figure = SimpleNamespace(_core=core)
        figure._root = figure
        twin.__dict__.update(figure=figure, _axes=SimpleNamespace(figure=figure, _index=0))
        twin.__dict__["_index"] = twin._enter(twin._axes)
        twin._put_all(dict(self._waiting))
        return core, 0, twin._index

    def _put_all(self, given):
        for key, value in given.items():
            if key == "color":
                one, each = colors(value)
                self._put("color", one) if each is None else self._put("colors", each)
            else:
                self._put(key, value)

    def set(self, **given):
        given = take(f"{type(self).__name__}.set", given, self._keys)
        if "label" in given:
            self._label = str(given["label"])
            given["label"] = self._label
        self._put_all(given)

    def get_color(self):
        """The colour that it was given, or its place in the style's cycle, such as "C0"."""
        core, *home = self._home()
        return core.color_of(*home)

    def get_label(self):
        return self._label

    def set_rasterized(self, rasterized):
        """Changes nothing that is seen: in files of lines a matrix is one picture already, and all else stays sharp."""

    def set_label(self, label):
        self.set(label=label)

    def set_color(self, color):
        self.set(color=color)

    def set_alpha(self, alpha):
        self.set(alpha=1.0 if alpha is None else alpha)

    def set_zorder(self, zorder):
        self.set(zorder=zorder)

    def set_visible(self, visible):
        self.set(visible=bool(visible))


class Line2D(LineState, Artist):
    _keys = Artist._keys | {
        "color": "color",
        "linewidth": "width",
        "linestyle": "dash",
        "dashes": "dashes",
        "gapcolor": "gap_color",
        "marker": "marker",
        "markersize": "size",
        "markerfacecolor": "face",
        "markeredgecolor": "edge",
        "markeredgewidth": "edge_width",
        "fillstyle": "hollow",
        "markevery": "every",
        "drawstyle": "steps",
        "markerfacecoloralt": "other",
        "solid_capstyle": "solid_cap",
        "dash_capstyle": "dashed_cap",
        "solid_joinstyle": "solid_join",
        "dash_joinstyle": "dashed_join",
        "antialiased": "antialiased",
    }

    def __init__(self, xdata, ydata, **given):
        self._wait((numbers(xdata), numbers(ydata)), take("Line2D", given, self._keys))
        if type(self).set_data is not Line2D.set_data:
            self.set_data(*self._made)

    def update_from(self, other):
        """Takes the look of another line, or of a shape or a collection as far as it has the same things."""
        if isinstance(other, Line2D) and (self._index is None) == (other._index is None):
            return self._look_like(other)
        for name, of in (("color", "edgecolor"), ("linewidth", "linewidth"), ("linestyle", "linestyle")):
            get = getattr(other, f"get_{name}", None) or getattr(other, f"get_{of}", None)
            if get is not None:
                found = get()
                if name == "linestyle" and isinstance(found, list):  # of a collection
                    found = "-" if found[0][1] is None else found[0]
                elif hasattr(found, "tolist"):
                    found = found.tolist()
                    found = found[0] if found else None
                if found is not None:
                    self.set(**{name: found})
        if isinstance(other, Line2D):
            for name in ("marker", "markersize", "markerfacecolor", "markeredgecolor", "markeredgewidth", "fillstyle"):
                found = getattr(other, f"get_{name}")()
                if found is not None:
                    self.set(**{name: found})

    def _put_all(self, given):
        if not given.pop("antialiased", True):
            raise NotImplementedError("vizers draws all edges smooth")
        if "dashes" in given:
            lengths = given.pop("dashes")
            lengths = [] if lengths is None or None in tuple(lengths) else [float(v) for v in lengths]
            given["dash"] = lengths or "-"
        for end in ("solid_cap", "solid_join", "dashed_cap", "dashed_join"):
            if end in given:
                self.__dict__.setdefault("_ends", {})[end] = given[end] = str(getattr(given[end], "value", given[end]))
        filled = given.pop("hollow", getattr(given.get("marker"), "_fillstyle", None))
        if filled is not None:
            self._fillstyle = filled
            given["hollow"] = filled == "none"
            given["half"] = None if filled in ("full", "none") else filled
            if hasattr(given.get("marker"), "_fillstyle"):  # it is cut already
                del given["half"]
        if "marker" in given:
            self._marker = given["marker"]
        if "other" in given:
            self._other = given["other"]
        if given.get("marker") in ("", " ", "None", "none"):
            del given["marker"]
        if "every" in given:
            self.set_markevery(given.pop("every"))
        if str(given.get("steps", "")).startswith(("steps", "default")):
            given["steps"] = {"default": None, "steps": "pre"}.get(given["steps"], given["steps"][6:])
        super()._put_all(given)

    def _enter(self, chart):
        """Has the core of a chart make it, and gives its number there."""
        return chart.figure._core.line(chart._index, *self._made)

    def set_data(self, x, y):
        if self._index is None:
            self._made = numbers(x), numbers(y)
        else:
            self._put("data", (numbers(x), numbers(y)))

    def get_data(self):
        core, *home = self._home()
        x, y = core.data(*home)
        return numbers(x), numbers(y)

    def get_xdata(self):
        return self.get_data()[0]

    def get_ydata(self):
        return self.get_data()[1]

    def set_xdata(self, x):
        """Another `x` for the same points. To change how many there are, use `set_data`."""
        self.set_data(x, self.get_ydata())

    def set_ydata(self, y):
        """Another `y` for the same points. To change how many there are, use `set_data`."""
        self.set_data(self.get_xdata(), y)

    def set_linewidth(self, width):
        self.set(linewidth=width)

    def set_linestyle(self, style):
        self.set(linestyle=style)

    def set_c(self, color):
        self.set(color=color)

    set_lw, set_ls = set_linewidth, set_linestyle

    def set_marker(self, marker):
        self.set(marker=marker)


_SHADES = {"cmap": "map", "norm": "norm", "vmin": "vmin", "vmax": "vmax", "colorizer": "colorizer"}


def _shades(given):
    """Puts the map, the norm and its limits into the form of the core."""
    norm = norm_parts(given.pop("norm", None), given.pop("vmin", None), given.pop("vmax", None))
    if norm is not None:
        given["norm"] = norm
    if "map" in given:
        given["map"] = colormap_parts(given["map"])
    return given


class ScalarMappable(Artist):
    """An artist that draws numbers as colours."""

    _keys = Artist._keys | _SHADES
    _mapped = True  # whether it has numbers, and not colours alone
    _norm = None  # the one that was given, or asked for
    _bar = None

    @property
    def colorbar(self):
        """The last colour bar that was made for it."""
        return self._bar

    def _put(self, key, value):
        if key == "alpha" and many(value):
            key, value = "alphas", numbers(value).reshape(-1)
        super()._put(key, value)
        if key == "numbers":
            self._mapped = True

    def _put_all(self, given):
        shared = given.pop("colorizer", None)
        if shared is not None:
            if any(given.get(k) is not None for k in ("map", "norm", "vmin", "vmax")):
                raise ValueError("a colorizer has the map and the norm already")
            shared._users.add(self)
            given = {"norm": shared.norm, "map": shared.cmap} | {k: v for k, v in given.items() if v is not None}
            self._colorizer = shared
        norm = given.get("norm")
        super()._put_all(_shades(given))
        if isinstance(norm, str):
            norm = named_norm(norm)
        if isinstance(norm, Normalize) and self._index is not None:
            self._use(norm)
            norm._fill(*self.get_clim())
        elif "norm" in given:  # new limits for the same kind of norm
            self._leave()

    def _use(self, norm):
        self._leave()
        self._norm = norm
        object.__setattr__(norm, "_users", (*norm._users, self))

    def _leave(self):
        if self._norm is not None:
            object.__setattr__(self._norm, "_users", tuple(a for a in self._norm._users if a is not self))
            self._norm = None

    def _follow(self, norm):
        """Takes a norm of its own after that has changed."""
        if self._index is not None:
            self._put("norm", norm_parts(norm, None, None))

    def remove(self):
        kept = None
        if self._mapped:  # a colour bar may still be made for it
            norm = copy.copy(self.norm)
            object.__setattr__(norm, "_users", ())
            norm._fill(*self.get_clim())
            kept = Free(norm, self.get_cmap())
        self._leave()
        super().remove()
        self._kept = kept

    _kept = None

    def _shaded(self, name):
        core, *home = self._home()
        return getattr(core, name)(*home)

    _colorizer = None

    @property
    def colorizer(self):
        """The norm and the map that it is drawn with, for others to share: `ax.imshow(data, colorizer=image.colorizer)`."""
        from .colorizer import Colorizer

        if self._colorizer is None:
            self._colorizer = Colorizer(self.get_cmap(), self.norm)
            self._colorizer._users.add(self)
        return self._colorizer

    def set_cmap(self, cmap):
        self.set(cmap=cmap)

    def get_cmap(self):
        """Its map. What is set on that is drawn too: `image.cmap.set_bad("0.8")`."""
        found = self._shaded("color_map")
        found._tell(lambda cmap: self.set(cmap=cmap))
        return found

    cmap = property(get_cmap, set_cmap)

    def set_norm(self, norm):
        self.set(norm=Normalize() if norm is None else norm)

    def _get_norm(self):
        """Its norm with the limits that it has. What is set on it is drawn: `image.norm.vmax = 3`."""
        if self._norm is None:
            self._use(Normalize())
            self._norm._fill(*self.get_clim())
        return self._norm

    norm = property(_get_norm, set_norm)

    def set_clim(self, vmin=None, vmax=None):
        if vmax is None and many(vmin):
            vmin, vmax = vmin
        given = {"vmin": vmin, "vmax": vmax}
        self.norm._change(**{name: v for name, v in given.items() if v is not None})

    def get_clim(self):
        return self._shaded("color_limits")

    def get_array(self):
        """The numbers that it draws as colours, or `None`."""
        found, columns = self._shaded("color_numbers")
        if found is None:
            return None
        found = numbers(found).astype(int) if self._whole else numbers(found)
        return found if columns is None else found.reshape(len(found) // columns, columns)

    _whole = False  # whether they came as whole numbers

    def autoscale(self):
        """Takes the limits of its colours from its numbers."""
        self.norm.autoscale(self.get_array())

    def autoscale_None(self):
        """Takes those limits of its colours from its numbers that were not set. They are so by themselves."""
        self.norm.autoscale_None(self.get_array())

    def to_rgba(self, x, alpha=None, bytes=False, norm=True):
        """The colours that it would give to numbers, each as red, green, blue and alpha."""
        from .cm import ScalarMappable as Free

        if bytes:
            raise NotImplementedError("vizers gives colours from 0 to 1")
        return Free(self.norm if norm else Normalize(0, 1), self.get_cmap()).to_rgba(x, alpha)


class PathCollection(PointsState, ScalarMappable):
    """The points of a scatter."""

    _keys = ScalarMappable._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "marker": "marker",
        "hatch": "hatch",
        "hatchcolor": "hatch_color",
        "urls": "links",
    }
    _mapped = False

    def _put_all(self, given):
        super()._put_all(_edges(given))

    def set_array(self, data):
        """A number for each point that gives its colour."""
        self._put("numbers", numbers(data))

    def legend_elements(self, prop="colors", num="auto", fmt=None, func=None, **given):
        """Points and words for a legend of the numbers that colours or sizes stand for: `ax.legend(*points.legend_elements())`.

        `num` is about how many, a list of numbers, or `None` for all there are. `func` makes numbers of areas.
        """
        if prop not in ("colors", "sizes"):
            raise ValueError("prop is 'colors' or 'sizes'")
        data = self.get_array() if prop == "colors" else self.get_sizes()
        if data is None:
            raise ValueError("these points have no numbers for their colours")
        func = func or (lambda v: v)
        there = sorted(set(data.tolist()))
        many_there = len(there) > (9 if num == "auto" else 0)
        if num is None or num == "auto" and not many_there:
            places, shown = there, [float(v) for v in values(func(numbers(there))).tolist()]
            words = None
        else:
            fine = [there[0] + (there[-1] - there[0]) * i / 255 for i in range(256)]
            seen = [float(v) for v in values(func(numbers(fine))).tolist()]
            if many(num):
                shown, words = [float(v) for v in num], None
            else:
                shown, words = _vizers.round_numbers(min(seen), max(seen), 9 if num == "auto" else int(num))
            places = [_between(v, seen, fine) for v in shown]
        if words is None:
            words = [f"{v:g}" for v in shown]
        if fmt is not None:
            words = [fmt(v, None) if callable(fmt) else fmt.format(x=v) for v in shown]
        color = self.to_rgba(numbers(places)) if prop == "colors" else [given.pop("color", "black")] * len(places)
        size = given.pop("size", None)
        look = {"linestyle": "none", "marker": self._get("marker"), **given}
        points = [
            Line2D([0], [0], **{"color": c, "markersize": (v**0.5 if prop == "sizes" else size or 7.0), **look})
            for c, v in zip(color, places)
        ]
        return points, words

    def set_offsets(self, offsets):
        """Other points: a row of `x` and `y` for each."""
        flat = numbers([v for row in offsets for v in row] if not hasattr(offsets, "reshape") else offsets)
        if len(flat) % 2:
            raise ValueError("the offsets are two numbers for each point")
        self._put("data", (numbers(flat[0::2]), numbers(flat[1::2])))

    def set_sizes(self, sizes):
        """Areas in points squared, one for all or one for each."""
        self._put("sizes", numbers(sizes) ** 0.5)


def _between(v, seen, fine):
    """Where a function that goes one way reaches a number, by what it gives at many places."""
    for i in range(len(seen) - 1):
        a, b = seen[i], seen[i + 1]
        if min(a, b) <= v <= max(a, b):
            return fine[i] if a == b else fine[i] + (fine[i + 1] - fine[i]) * (v - a) / (b - a)
    return fine[0] if abs(v - seen[0]) < abs(v - seen[-1]) else fine[-1]


def scatter_look(n, s, c, marker, given):
    """The look of `n` points for the core. Numbers as `c` are those that a map makes colours of."""
    first = {}
    if are_numbers(c, n):
        first = {"numbers": numbers(c)}
        given = {k: v for k, v in given.items() if k != "plotnonfinite" or v}
    else:
        only("scatter with colours that are not numbers", [k for k in given if k in _SHADES and given[k] is not None])
        given = {"color": c} | given
    look = first | take("scatter", {"marker": marker} | given, PathCollection._keys)
    if isinstance(look.get("edge"), str) and look["edge"] == "face":
        del look["edge"]
    if s is not None:
        look["sizes"] = numbers(s) ** 0.5
    return look


def _edges(given):
    """Lines around things, where each has a colour or a width of its own."""
    edge, width = given.get("edge"), given.get("edge_width")
    each = None if edge is None else colors(edge)[1]
    if each is not None or width is not None and many(width):
        if edge is None:
            raise NotImplementedError("widths for each edge need edgecolor too")
        given["edges"] = (each or [given.pop("edge")], numbers(1.0 if width is None else width))
        given.pop("edge", None), given.pop("edge_width", None)
    return given


class Rectangle:
    """One bar of several."""

    def __init__(self, bars, index):
        self._bars, self._index = bars, index

    def _side(self, i):
        return self._bars._get("sides")[self._index][i]

    def get_x(self):
        return self._side(0)

    def get_y(self):
        return self._side(2)

    def get_xy(self):
        return self.get_x(), self.get_y()

    def get_width(self):
        return self._side(1) - self._side(0)

    def get_height(self):
        return self._side(3) - self._side(2)

    def get_center(self):
        left, right, bottom, top = self._bars._get("sides")[self._index]
        return (left + right) / 2, (bottom + top) / 2

    def get_facecolor(self):
        faces = self._bars._get("faces")
        return faces[self._index if len(faces) > 1 else 0]

    def set_facecolor(self, color):
        """Another colour for this one bar."""
        self._bars._put("one_color", (self._index, colors(color)[0]))

    set_color = set_facecolor

    def set_height(self, height):
        heights = list(self._bars.get_heights())
        heights[self._index] = float(height)
        self._bars.set_heights(heights)


class BarContainer(CollectionState, Artist):
    """The bars of one call. It can be gone through bar by bar; `set_heights` changes all at once, which matplotlib lacks."""

    _keys = Artist._keys | {
        "color": "color",
        "facecolor": "color",
        "edgecolor": "edge",
        "linewidth": "edge_width",
        "linestyle": "dash",
        "fill": "hollow",
        "hatch": "hatch",
        "hatchcolor": "hatch_color",
    }

    def _put_all(self, given):
        if "hollow" in given:
            given["hollow"] = not given["hollow"]
        super()._put_all(_edges(given))

    def get_heights(self):
        return numbers(self.figure._core.data(self.axes._index, self._index)[1])

    def set_heights(self, heights):
        self._put("heights", numbers(heights))

    @property
    def patches(self):
        return [Rectangle(self, i) for i in range(len(self))]

    def __len__(self):
        return len(self.get_heights())

    def __iter__(self):
        return iter(self.patches)

    def __getitem__(self, index):
        return self.patches[index]
