"""matplotlib's `matplotlib.layout_engine`: the distances between charts.

vizers has one layout, in which charts always make room for what is written. An engine only says how far apart they are.
"""

from ._settings import rcParams


class LayoutEngine:
    """Distances that a figure keeps. `set` changes them, also later."""

    _names = ()
    adjust_compatible = colorbar_gridspec = True

    def __init__(self, **given):
        self._params, self._figure = dict.fromkeys(self._names), None
        self.set(**given)

    def get(self):
        return dict(self._params)

    def set(self, **given):
        for name, value in given.items():
            if name not in self._names:
                raise TypeError(f"{type(self).__name__} has no {name!r}: it has {', '.join(self._names)}")
            if value is not None:
                self._params[name] = value
        if self._figure is not None:
            self.execute(self._figure)

    def _join(self, figure):
        self._figure = figure
        self.execute(figure)

    def execute(self, fig):
        """Gives the figure these distances."""
        for key, value in self._gaps().items():
            fig._core.set_panel(fig._panel, key, value)

    def _gaps(self):
        return {}


class TightLayoutEngine(LayoutEngine):
    """`pad` is the room at the edge of the figure, and `w_pad` and `h_pad` that between what is written beside two charts: all in
    sizes of the font. `rect` is `(left, bottom, right, top)`, the part of the figure that all charts are in."""

    _names = ("pad", "h_pad", "w_pad", "rect")

    def _gaps(self):
        size = rcParams["font.size"]
        pad, high, wide = (None if self._params[n] is None else self._params[n] * size for n in self._names[:3])
        gaps = {"edge": pad, "apart": [pad if high is None else high, pad if wide is None else wide]}
        left, bottom, right, top = self._params["rect"] or (None,) * 4
        gaps["outside"] = [
            left or 0.0,
            1 - (1 if top is None else top),
            1 - (1 if right is None else right),
            bottom or 0.0,
        ]
        return gaps


class ConstrainedLayoutEngine(LayoutEngine):
    """`w_pad` and `h_pad` are the room around each chart with all that is written there, in inches. `wspace` and `hspace` are
    the part of the figure that all the room between charts takes. `rect` is `(left, bottom, width, height)`."""

    _names = ("h_pad", "w_pad", "hspace", "wspace", "rect")
    adjust_compatible = colorbar_gridspec = False

    def __init__(self, *, compress=False, **given):
        self._compress = compress
        super().__init__(**given)

    def _gaps(self):
        pads = [None if self._params[n] is None else 2 * 72 * self._params[n] for n in ("h_pad", "w_pad")]
        left, bottom, width, height = self._params["rect"] or (0, 0, 1, 1)
        return {
            "apart": pads,
            "spread": [self._params["hspace"], self._params["wspace"]],
            "outside": [left, max(1 - bottom - height, 0), max(1 - left - width, 0), bottom],
        }


class PlaceHolderLayoutEngine(LayoutEngine):
    """An engine that does nothing."""

    def __init__(self, adjust_compatible=True, colorbar_gridspec=True, **_):
        self.adjust_compatible, self.colorbar_gridspec = adjust_compatible, colorbar_gridspec
        super().__init__()


def engine(layout, given=None):
    """The engine that `layout=` names, and `None` for `"none"`."""
    if layout is None or isinstance(layout, LayoutEngine):
        return layout
    given = given or {}
    if layout == "tight":
        return TightLayoutEngine(**given)
    if layout in ("constrained", "compressed"):
        return ConstrainedLayoutEngine(compress=layout == "compressed", **given)
    if layout == "none":
        return None
    raise ValueError(f"no layout {layout!r}: there are 'constrained', 'compressed', 'tight' and 'none'")


__all__ = ["ConstrainedLayoutEngine", "LayoutEngine", "PlaceHolderLayoutEngine", "TightLayoutEngine"]
