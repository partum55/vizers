"""What stands before a name in a legend, with the names of `matplotlib.legend_handler`.

The core draws a sample of every artist by itself, and several in one place for a tuple of artists. A class of your own says what
to draw for others: `ax.legend([thing], ["name"], handler_map={Thing: MyHandler()})`.
"""

import numers as nm

from ._artist import Artist, Line2D
from .offsetbox import DrawingArea
from .patches import Rectangle


class HandlerBase:
    """One of your own has `create_artists`, which gives artists in points from the left lower corner of their place."""

    def __init__(self, xpad=0.0, ypad=0.0, update_func=None):
        self._xpad, self._ypad, self._update_prop_func = xpad, ypad, update_func

    def _default_update_prop(self, legend_handle, orig_handle):
        legend_handle.update_from(orig_handle)

    def update_prop(self, legend_handle, orig_handle, legend):
        """Gives what is drawn the look of what it is drawn for."""
        (self._update_prop_func or self._default_update_prop)(legend_handle, orig_handle)

    def adjust_drawing_area(self, legend, orig_handle, xdescent, ydescent, width, height, fontsize):
        x, y = self._xpad * fontsize, self._ypad * fontsize
        return xdescent - x, ydescent - y, width - x, height - y

    def legend_artist(self, legend, orig_handle, fontsize, handlebox):
        place = handlebox.xdescent, handlebox.ydescent, handlebox.width, handlebox.height
        place = self.adjust_drawing_area(legend, orig_handle, *place, fontsize)
        artists = self.create_artists(legend, orig_handle, *place, fontsize, handlebox.get_transform())
        for artist in artists:
            handlebox.add_artist(artist)
        return artists[0]

    def create_artists(self, legend, orig_handle, xdescent, ydescent, width, height, fontsize, trans):
        raise NotImplementedError("a handler of your own says what to draw")


class HandlerNpoints(HandlerBase):
    """Draws so many points."""

    def __init__(self, marker_pad=0.3, numpoints=None, **given):
        super().__init__(**given)
        self._numpoints, self._marker_pad = numpoints, marker_pad

    def get_numpoints(self, legend):
        return 1 if self._numpoints is None else self._numpoints

    def get_xdata(self, legend, xdescent, ydescent, width, height, fontsize):
        """Where the line goes, and where its points are."""
        n = self.get_numpoints(legend)
        if n > 1:
            pad = self._marker_pad * fontsize
            found = nm.linspace(pad - xdescent, width - pad - xdescent, n)
            return found, found
        return [-xdescent, width - xdescent], [0.5 * width - xdescent]


class HandlerNpointsYoffsets(HandlerNpoints):
    """Draws so many points, each at a height of its own."""

    def __init__(self, numpoints=None, yoffsets=None, **given):
        super().__init__(numpoints=numpoints, **given)
        self._yoffsets = yoffsets

    def get_ydata(self, legend, xdescent, ydescent, width, height, fontsize):
        offsets = (0.375, 0.5, 0.3125) if self._yoffsets is None else self._yoffsets
        n = self.get_numpoints(legend)
        return nm.asarray([height * float(offsets[i % len(offsets)]) for i in range(n)])


class HandlerLine2D(HandlerNpoints):
    def create_artists(self, legend, orig_handle, xdescent, ydescent, width, height, fontsize, trans):
        x, _ = self.get_xdata(legend, xdescent, ydescent, width, height, fontsize)
        every = None
        if self.get_numpoints(legend) == 1:
            x, every = [x[0], (x[0] + x[-1]) / 2, x[-1]], [1]
        line = Line2D(x, [(height - ydescent) / 2] * len(x), **({} if every is None else {"markevery": every}))
        self.update_prop(line, orig_handle, legend)
        line.set_transform(trans)
        return [line]


HandlerLine2DCompound = HandlerLine2D


class HandlerPatch(HandlerBase):
    """Draws a shape: `patch_func(legend=, orig_handle=, xdescent=, ydescent=, width=, height=, fontsize=)` makes it."""

    def __init__(self, patch_func=None, **given):
        super().__init__(**given)
        self._patch_func = patch_func

    def create_artists(self, legend, orig_handle, xdescent, ydescent, width, height, fontsize, trans):
        if self._patch_func is None:
            shape = Rectangle((-xdescent, -ydescent), width, height)
        else:
            shape = self._patch_func(
                legend=legend, orig_handle=orig_handle, xdescent=xdescent, ydescent=ydescent, width=width, height=height,
                fontsize=fontsize,
            )  # fmt: skip
        self.update_prop(shape, orig_handle, legend)
        shape.set_transform(trans)
        return [shape]


class HandlerLineCollection(HandlerLine2D):
    def _default_update_prop(self, legend_handle, orig_handle):
        legend_handle.set_color(orig_handle.get_colors()[0].tolist())
        legend_handle.set_linestyle(orig_handle.get_linestyle()[0])
        legend_handle.set_linewidth(float(orig_handle.get_linewidth()[0]))


class HandlerTuple(HandlerBase):
    """Draws several artists in one place, or beside each other with `ndivide=None`. `pad` is between them, in sizes of letters."""

    def __init__(self, ndivide=1, pad=None, **given):
        super().__init__(**given)
        self._ndivide, self._pad = ndivide, pad

    def _sample(self, legend, handles):
        pad = legend._asked[4].get("borderpad", 0.4) if self._pad is None else self._pad
        each = [sample_of(legend, one) for one in handles]
        return "several", each, len(each) if self._ndivide is None else int(self._ndivide), float(pad)


class _Native(HandlerBase):
    """Leaves the sample to the core."""

    def __init__(self, *_, **given):
        for name, value in given.items():
            if value is not None:
                raise NotImplementedError(f"the core draws this sample by itself, without {name}")


class HandlerPolyCollection(_Native):
    """Draws the areas of `fill_between` and the like."""


class HandlerRegularPolyCollection(_Native):
    """Draws points."""


class HandlerPathCollection(_Native):
    """Draws the points of a scatter."""


class HandlerCircleCollection(_Native):
    """Draws circles."""


class HandlerErrorbar(_Native):
    """Draws a point with its error bars."""


class HandlerStem(_Native):
    """Draws stems."""


class HandlerStepPatch(_Native):
    """Draws the outline or the area of `stairs`."""


def _handler(legend, handle):
    """What was given for an artist: for itself, or for its class or one that this comes from."""
    given = legend.handler_map
    try:
        if handle in given:
            return given[handle]
    except TypeError:  # it can't be a key
        pass
    return next((given[kind] for kind in type(handle).__mro__ if kind in given), None)


def sample_of(legend, handle):
    """What the core draws before a name."""
    handler = _handler(legend, handle)
    if handler is None and isinstance(handle, tuple):
        handler = HandlerTuple()
    if isinstance(handler, HandlerTuple):
        return handler._sample(legend, handle)
    if handler is None or isinstance(handler, _Native):
        if not isinstance(handle, Artist):
            raise TypeError(f"a {type(handle).__name__} is no artist: say what to draw for it in handler_map")
        return "artist", *handle._home()
    size, width, height = legend._size()
    box = DrawingArea(width, height)
    handler.legend_artist(legend, handle, size, box)
    figure, index, *_ = legend._asked
    axes = next((ax for ax in figure._root._charts if ax._index == (index or 0)), None)
    if axes is None:
        raise ValueError("a figure needs a chart before it gets such a legend")
    return "sheet", axes._index, box._enter_all(axes)
