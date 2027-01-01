"""The bars that say which colour is which number."""

from ._artist import ScalarMappable, only
from ._data import many, numbers
from .cm import ScalarMappable as Free
from .colors import colormap_parts, norm_parts

_EXTEND = {"neither": (False, False), "min": (True, False), "max": (False, True), "both": (True, True)}
_SIDES = {"right": "vertical", "left": "vertical", "top": "horizontal", "bottom": "horizontal"}


def extend_parts(extend):
    if extend not in _EXTEND:
        raise ValueError(f"extend is one of {', '.join(map(repr, _EXTEND))}, not {extend!r}")
    return _EXTEND[extend]


class _Side:
    """What `colorbar.ax` is: the words of the bar by the names of an axes, and everything else of the chart that it fills."""

    def __init__(self, bar, chart):
        self._bar, self._chart = bar, chart

    def __getattr__(self, name):
        if self._chart is None:
            raise AttributeError(f"this colour bar has no axes of its own, and so no {name!r}: give it some with `cax`")
        return getattr(self._chart, name)

    def _named(self, upright, label, rest):
        only("the label of a colour bar", [k for k in rest if k not in ("rotation", "va", "ha", "labelpad", "loc")])
        if upright != (self._bar.orientation == "vertical"):
            raise NotImplementedError("a colour bar has words along its numbers only")
        self._bar.set_label(label)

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


class Colorbar:
    """A bar that says which colour is which number: beside a chart, beside several, or in one of its own."""

    def __init__(self, mappable, put, side, cax, look):
        self.mappable, self._to, self._side, self._look = mappable, put, side, look
        self.orientation = _SIDES[side]
        self.ax = _Side(self, cax)
        self._names = None
        self._format = look.pop("format")
        self._put()

    def _put(self):
        look = self._look
        ticks, names = look["ticks"], self._names
        if names is None and ticks is not None and self._format is not None:
            names = [_written(self._format, v) for v in ticks.tolist()]
        parts = look["label"], ticks, names, look["shrink"], look["extend"], self._side, look["lines"], look["even"]
        self._to(parts)

    def set_label(self, label):
        self._look["label"] = str(label)
        self._put()

    def set_ticks(self, ticks, *, labels=None, format=None):
        """Where the numbers stand, and words in their place."""
        self._look["ticks"], self._names = numbers(ticks), None
        if format is not None:
            self._format = format
        if labels is not None:
            self.set_ticklabels(labels)
        self._put()

    def set_ticklabels(self, labels):
        ticks = self._look["ticks"]
        if ticks is None or len(ticks) != len(labels):
            raise ValueError("set as many ticks before their labels")
        self._names = [str(v) for v in labels]
        self._put()

    def remove(self):
        """Takes the bar out of the figure."""
        self._to(None)


def _written(form, v):
    """A number in a format: '%.1f', '{x:.1f}', '{:.1f}' or a function."""
    if callable(form):
        return str(form(v))
    return form % v if "%" in form and "{" not in form else form.format(v, x=v)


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
    **rest,
):
    # How far away and how wide the bar is belongs to the layout.
    only("colorbar", [k for k in rest if k not in ("fraction", "pad", "aspect", "use_gridspec")])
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
    }
    if format is not None and ticks is None:
        raise NotImplementedError("vizers writes round numbers by itself: give ticks with the format")
    if free and cax is None and ax is None:
        raise ValueError("this belongs to no chart: say beside which the bar is, with ax=")
    charts = [] if ax is None else _charts(ax)
    if cax is None and not free and (not charts or charts == [mappable.axes]):
        mappable._bar = Colorbar(mappable, lambda parts: mappable._put("bar", parts), side, None, look)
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
    mappable._bar = Colorbar(mappable, lambda parts: figure._core.set_bar(index, parts), side, cax, look)
    return mappable._bar
