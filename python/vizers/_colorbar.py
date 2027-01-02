"""The bars that say which colour is which number."""

from ._artist import ScalarMappable, only, take
from ._data import many, numbers
from ._text import FONT
from .cm import ScalarMappable as Free
from .colors import colormap_parts, norm_parts
from .ticker import ScalarFormatter
from .transforms import Bbox

_EXTEND = {"neither": (False, False), "min": (True, False), "max": (False, True), "both": (True, True)}
_SIDES = {"right": "vertical", "left": "vertical", "top": "horizontal", "bottom": "horizontal"}


def extend_parts(extend):
    if extend not in _EXTEND:
        raise ValueError(f"extend is one of {', '.join(map(repr, _EXTEND))}, not {extend!r}")
    return _EXTEND[extend]


class _Number:
    """One number of a bar. Where it stands by its place is its own, and its look is that of all."""

    def __init__(self, bar, index, words):
        self._bar, self._index, self._words = bar, index, words

    def get_text(self):
        return self._words

    def _lean(self, places, place):
        if place not in places:
            raise ValueError(f"{place!r} is not one of {', '.join(map(repr, places))}")
        lean = self._bar._look["lean"]
        lean += [0.5] * (self._index + 1 - len(lean))
        lean[self._index] = places[place]
        self._bar._put()

    def set_verticalalignment(self, align):
        """Which part of the number is at its place along an upright bar."""
        if self._bar.orientation == "vertical":
            self._lean({"bottom": 1.0, "baseline": 1.0, "center": 0.5, "center_baseline": 0.5, "top": 0.0}, align)

    set_va = set_verticalalignment

    def set_horizontalalignment(self, align):
        """Which part of the number is at its place along a bar that lies."""
        if self._bar.orientation == "horizontal":
            self._lean({"left": 1.0, "center": 0.5, "right": 0.0}, align)

    set_ha = set_horizontalalignment

    def set_fontsize(self, size):
        self._bar._change(number_size=size)

    set_size = set_fontsize

    def set_color(self, color):
        self._bar._change(number_color=color)


class _Along:
    """The axis of a bar: `colorbar.ax.yaxis`."""

    def __init__(self, side):
        self._side = side

    def set_tick_params(self, which="major", reset=False, **given):
        self._side.tick_params(which=which, **given)

    def set_ticks(self, ticks, labels=None):
        self._side._bar.set_ticks(ticks, labels=labels)

    def set_ticklabels(self, labels):
        self._side._bar.set_ticklabels(labels)

    def get_ticklabels(self):
        return self._side.get_yticklabels()

    def set_label_text(self, label, **rest):
        self._side._bar.set_label(label, **rest)


class _Side:
    """What `colorbar.ax` is: the words of the bar by the names of an axes, and everything else of the chart that it fills."""

    def __init__(self, bar, chart):
        self._bar, self._chart = bar, chart

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        if self._chart is None:
            raise AttributeError(f"this colour bar has no axes of its own, and so no {name!r}: give it some with `cax`")
        return getattr(self._chart, name)

    yaxis = xaxis = property(lambda self: _Along(self))

    def _named(self, upright, label, rest):
        if upright != (self._bar.orientation == "vertical"):
            raise NotImplementedError("a colour bar has words along its numbers only")
        self._bar.set_label(label, **rest)

    def set_ylabel(self, label, **rest):
        self._named(True, label, rest)

    def set_xlabel(self, label, **rest):
        self._named(False, label, rest)

    def set_yticks(self, ticks, labels=None):
        self._bar.set_ticks(ticks, labels=labels)

    set_xticks = set_yticks

    def set_yticklabels(self, labels):
        self._bar.set_ticklabels(labels)

    set_xticklabels = set_yticklabels

    def get_yticklabels(self, minor=False, which=None):
        """The numbers that were asked for. Those that a bar chooses by itself depend on how long it is."""
        return [_Number(self._bar, i, words) for i, words in enumerate(self._bar._words() or [])]

    get_xticklabels = get_yticklabels

    def tick_params(self, axis="both", which="major", **given):
        """`labelsize`, `labelcolor`, and whether there are numbers."""
        if which == "minor":
            only("tick_params of a colour bar", given)
            return
        look, sides = {}, {"labelright", "labelleft", "labeltop", "labelbottom"}
        if given.get("labelsize") is not None:
            look["number_size"] = given["labelsize"]
        if given.get("labelcolor", given.get("colors")) is not None:
            look["number_color"] = given.get("labelcolor", given.get("colors"))
        own = f"label{self._bar._side}"
        if own in given:
            look["numbers"] = bool(given[own])
        known = {"labelsize", "labelcolor", "colors"} | sides
        # There are no marks at the numbers of a bar whose size could change.
        only("tick_params of a colour bar", [k for k in given if k not in known | {"length", "width", "size"}])
        if any(given[side] for side in sides - {own} if side in given):
            raise NotImplementedError(
                "the numbers of a colour bar are on the side away from the chart: use `ticklocation`"
            )
        self._bar._change(**look)

    def get_position(self, original=False):
        """Where the bar is on the page, in parts of it from the left bottom corner."""
        if self._chart is not None:
            return self._chart.get_position(original)
        x, y, w, h = self._bar._place()
        return Bbox.from_extents(x, 1 - y - h, x + w, 1 - y)

    def set_position(self, pos, which="both"):
        """Another place along the side of its chart: how far away and how wide the bar is stays as it was."""
        if self._chart is not None:
            return self._chart.set_position(pos, which)
        box, now = [float(v) for v in getattr(pos, "bounds", pos)], self.get_position().bounds
        upright = self._bar.orientation == "vertical"
        across = (0, 2) if upright else (1, 3)
        if any(abs(box[i] - now[i]) > 1e-6 for i in across):
            raise NotImplementedError(
                "a bar beside its chart moves along it only: make a chart for it with fig.add_axes, and give that as `cax`"
            )
        look = self._bar._look
        # The whole side, from how long the bar is now and where it stands.
        begin, long = (box[1], box[3]) if upright else (box[0], box[2])
        whole = now[3 if upright else 2] / look["shrink"]
        first = now[1 if upright else 0] - (whole - whole * look["shrink"]) * look["anchor"]
        part = long / whole
        if not 0 < part <= 1 + 1e-9 or begin < first - 1e-9 or begin + long > first + whole + 1e-9:
            raise NotImplementedError(
                "a bar beside its chart is no longer than it: give it a chart of its own with `cax`"
            )
        rest = whole - long
        self._bar._change(shrink=min(part, 1.0), anchor=(begin - first) / rest if rest > 1e-9 else 0.5)


_LOCS = {"left": "left", "bottom": "left", "center": "center", "right": "right", "top": "right"}


class Colorbar:
    """A bar that says which colour is which number: beside a chart, beside several, or in one of its own."""

    def __init__(self, mappable, put, side, cax, look, place=None):
        self.mappable, self._to, self._side, self._look = mappable, put, side, look
        self._where = place
        self.orientation = _SIDES[side]
        self.ax = _Side(self, cax)
        self._names = None
        self._format = look.pop("format")
        self._put()

    def _words(self):
        """What stands at the numbers that were asked for."""
        ticks = self._look["ticks"]
        if self._names is not None or ticks is None:
            return self._names
        if self._format is not None:
            return _written(self._format, ticks.tolist())
        return ScalarFormatter().format_ticks(ticks)

    def _put(self):
        names = self._words() if self._format is not None or self._names is not None else None
        self._to({**self._look, "names": names, "side": self._side})

    def _change(self, **given):
        self._look |= given
        self._put()

    def _place(self):
        found = None if self._where is None else self._where()
        if found is None:
            raise NotImplementedError(
                "vizers tells the place of a bar beside one chart, and of one in a chart of its own"
            )
        return found

    def set_label(self, label, *, loc=None, rotation=None, labelpad=None, **font):
        """What the numbers are. `loc` is where along the bar it stands, `rotation=270` lets it read downwards."""
        look = {"label": str(label)}
        if loc is not None:
            if loc not in _LOCS:
                raise ValueError(f"loc is one of {', '.join(map(repr, _LOCS))}, not {loc!r}")
            look["label_align"] = _LOCS[loc]
        if rotation is not None:
            turn = {"vertical": 90, "horizontal": 0}.get(rotation, rotation) % 360
            if turn not in ((90, 270) if self.orientation == "vertical" else (0,)):
                raise NotImplementedError("the label of a colour bar is written along it")
            look["label_down"] = turn == 270
        if labelpad is not None:
            look["label_gap"] = float(labelpad) - 4.0
        # Which part of turned words is where changes nothing: they never touch the numbers.
        font = {k: v for k, v in font.items() if k not in ("va", "ha", "verticalalignment", "horizontalalignment")}
        look["label_font"] = self._look["label_font"] | take("the label of a colour bar", font, FONT)
        self._change(**look)

    def set_ticks(self, ticks, *, labels=None, format=None, minor=False):
        """Where the numbers stand, and words in their place."""
        if minor:
            raise NotImplementedError("vizers finds the small marks of a colour bar by itself: use minorticks_on()")
        self._look["ticks"], self._names = numbers(ticks), None
        if format is not None:
            self._format = format
        if labels is not None:
            self.set_ticklabels(labels)
        self._put()

    def get_ticks(self, minor=False):
        """Where the numbers stand that were asked for; an empty array if the bar chooses."""
        return numbers([] if self._look["ticks"] is None else self._look["ticks"])

    def set_ticklabels(self, labels):
        ticks = self._look["ticks"]
        if ticks is None or len(ticks) != len(labels):
            raise ValueError("set as many ticks before their labels")
        self._names = [str(v) for v in labels]
        self._put()

    def minorticks_on(self):
        """Marks at the numbers, and small ones between them."""
        self._change(small_marks=True)

    def minorticks_off(self):
        self._change(small_marks=False)

    def add_lines(self, CS, erase=True):
        """Draws the lines of a `contour` on the bar, each at its number."""
        place = CS.axes._index, CS._index
        self._change(contours=[place] if erase else [*self._look["contours"], place])

    def remove(self):
        """Takes the bar out of the figure."""
        self._to(None)


def _written(form, ticks):
    """Numbers in a format: '%.1f', '{x:.1f}', '{:.1f}', a function or a formatter."""
    if hasattr(form, "format_ticks"):
        return [str(v) for v in form.format_ticks(ticks)]
    if callable(form):
        return [str(form(v)) for v in ticks]
    return [form % v if "%" in form and "{" not in form else form.format(v, x=v) for v in ticks]


def _charts(ax):
    """One chart or several as a list."""
    if hasattr(ax, "flat"):
        ax = ax.flat
    found = []
    for one in ax if many(ax) else [ax]:
        found += _charts(one) if many(one) or hasattr(one, "flat") else [one]
    return found


def colorbar(
    figure,
    mappable,
    cax=None,
    ax=None,
    *,
    label="",
    ticks=None,
    format=None,
    shrink=1.0,
    extend=None,
    orientation=None,
    location=None,
    ticklocation="auto",
    drawedges=False,
    spacing="uniform",
    anchor=None,
    **rest,
):
    # How far away and how wide the bar is belongs to the layout.
    only("colorbar", [k for k in rest if k not in ("fraction", "pad", "aspect", "use_gridspec")])
    if getattr(mappable, "axes", True) is None and mappable._kept is not None:
        mappable = mappable._kept
    free = isinstance(mappable, Free)
    if not free and not isinstance(mappable, ScalarMappable):
        raise TypeError("a colour bar is for what draws numbers as colours, such as what imshow gives")
    if not free and not mappable._mapped:
        raise ValueError("this has no numbers for a colour bar: give them, as in scatter(x, y, c=numbers)")
    if orientation not in (None, "vertical", "horizontal"):
        raise ValueError("orientation is 'vertical' or 'horizontal'")
    if location is not None and location not in _SIDES:
        raise ValueError(f"location is one of {', '.join(map(repr, _SIDES))}, not {location!r}")
    if location is not None and orientation not in (None, _SIDES[location]):
        raise TypeError(f"a bar at the {location} is {_SIDES[location]}")
    side = location or ("bottom" if orientation == "horizontal" else "right")
    if ticklocation != "auto":
        if _SIDES.get(ticklocation) != _SIDES[side]:
            raise ValueError("ticklocation is a side along the bar")
        if cax is None and ticklocation != side:
            raise NotImplementedError("the numbers of a colour bar are on the side away from the chart")
        side = ticklocation
    if spacing not in ("uniform", "proportional"):
        raise ValueError("spacing is 'uniform' or 'proportional'")
    look = {
        "label": str(label),
        "ticks": None if ticks is None else numbers(ticks),
        "format": format,
        "shrink": float(shrink),
        "extend": None if extend is None else extend_parts(extend),
        "lines": bool(drawedges),
        "even": spacing == "proportional",
        "anchor": 0.5 if anchor is None else float(anchor[_SIDES[side] == "vertical"]),
        "small_marks": False,
        "numbers": True,
        "number_size": None,
        "number_color": None,
        "lean": [],
        "contours": [],
        "label_font": {},
        "label_align": "center",
        "label_down": False,
        "label_gap": 0.0,
    }
    if format is not None and ticks is None:
        raise NotImplementedError("vizers writes round numbers by itself: give ticks with the format")
    if free and cax is None and ax is None:
        raise ValueError("this belongs to no chart: say beside which the bar is, with ax=")
    charts = [] if ax is None else _charts(ax)
    if cax is None and not free and (not charts or charts == [mappable.axes]):
        where = lambda: figure._core.bar_place(mappable.axes._index, mappable._index)
        mappable._bar = Colorbar(mappable, lambda parts: mappable._put("bar", parts), side, None, look, where)
        return mappable._bar
    place = {"beside": [c._index for c in charts]} if cax is None else {"inside": cax._index}
    if free:
        place["shades"] = (
            None if mappable.cmap is None else colormap_parts(mappable.cmap),
            norm_parts(mappable.norm or "linear", None, None),
        )
    else:
        place["artist"] = (mappable.axes._index, mappable._index)
    index = figure._core.add_bar(**place)
    if cax is not None:
        # Its numbers are at the side of the bar, until the chart is told otherwise.
        near = side in ("left", "bottom")
        shown = cax.__dict__.setdefault("_shown", [[True, False, True, False] for _ in range(3)])
        shown[_SIDES[side] == "vertical"][:] = [near, not near] * 2
    mappable._bar = Colorbar(mappable, lambda parts: figure._core.set_bar(index, parts), side, cax, look)
    return mappable._bar
