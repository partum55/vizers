"""What happens to a figure, and the functions that want to know: of `canvas.mpl_connect` and of `ax.callbacks`."""

from .cbook import CallbackRegistry

# What a window tells of.
POINTER = ("button_press_event", "button_release_event", "motion_notify_event", "scroll_event")
KEYS = ("key_press_event", "key_release_event")
_KNOWN = (*POINTER, *KEYS, "draw_event", "close_event")


class Event:
    """Something that happened: `name`, `canvas`, and for what was done in a window `x` and `y` in pixels from the left lower
    corner, `inaxes`, `xdata` and `ydata`, `button`, `key` and `step`."""

    guiEvent = None
    x = y = inaxes = xdata = ydata = button = key = None
    step, dblclick = 0, False

    def __init__(self, name, canvas, **rest):
        self.name, self.canvas = name, canvas
        self.__dict__.update(rest)


class Events:
    """The functions of one figure."""

    def __init__(self, figure):
        self._figure, self._registry = figure, CallbackRegistry(_KNOWN)
        self._busy = False

    def connect(self, name, func):
        if name not in _KNOWN:
            raise NotImplementedError(f"vizers tells of {', '.join(map(repr, _KNOWN))}, and not of {name!r}")
        return self._registry.connect(name, func)

    def disconnect(self, number):
        self._registry.disconnect(number)

    def wants_window(self):
        return any(self.wants(name) for name in (*POINTER, *KEYS))

    def wants(self, name):
        return bool(self._registry.callbacks.get(name))

    def tell(self, name, **rest):
        self._registry.process(name, Event(name, self._figure.canvas, **rest))

    def drawn(self):
        """Tells of a drawing, unless that is what the functions do themselves."""
        if self._busy:
            return
        self._busy = True
        try:
            for ax in self._figure.axes:
                ax._tell_limits()
            self.tell("draw_event", renderer=self._figure.canvas)
        finally:
            self._busy = False

    def done(self, name, how, at, on):
        """Something was done in the window. `how` is the button, the steps or the key."""
        figure = self._figure
        rest = {}
        if at is not None:
            rest |= {"x": at[0] * figure.dpi / 72, "y": at[1] * figure.dpi / 72}
        if on is not None:
            index, x, y = on
            inside = next((ax for ax in figure.axes if ax._index == index), None)
            rest |= {"inaxes": inside, "xdata": x, "ydata": y}
        if name in KEYS:
            rest["key"] = how
        elif name == "scroll_event":
            rest |= {"step": how, "button": "up" if how > 0 else "down"}
        else:
            rest["button"] = how
        self.tell(name, **rest)
