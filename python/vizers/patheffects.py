"""What is drawn of an artist besides or in place of it, with the names of `matplotlib.patheffects`.

Every artist takes a list of them as `path_effects`. Without `Normal()` among them the artist itself is not drawn.
"""

import math

from ._data import colors

__all__ = [
    "AbstractPathEffect", "Normal", "PathEffectRenderer", "PathPatchEffect", "SimpleLineShadow", "SimplePatchShadow", "Stroke",
    "TickedStroke", "withSimplePatchShadow", "withStroke", "withTickedStroke",
]  # fmt: skip

_PEN = {
    "linewidth": "width", "lw": "width", "foreground": "color", "alpha": "alpha", "capstyle": "cap", "joinstyle": "join",
    "dashes": "dash", "linestyle": "dash",
}  # fmt: skip


def _pen(given):
    out = {}
    for key, value in given.items():
        if key == "antialiased":
            if not value:
                raise NotImplementedError("vizers draws all edges smooth")
        elif key not in _PEN:
            raise TypeError(f"an effect has no {key!r}: take {', '.join(_PEN)}")
        else:
            out[_PEN[key]] = value
    if out.get("color") is not None:
        out["color"] = colors(out["color"])[0]
    return {k: getattr(v, "value", v) for k, v in out.items()}


def _point(offset):
    x, y = offset
    return [float(x), float(y)]


class AbstractPathEffect:
    """What all effects are. vizers draws in Rust, so an effect of your own is a list of those here and not a new class."""

    _layers = ()


class PathEffectRenderer:
    """In matplotlib what draws effects. In vizers the core does."""

    def __init__(self, path_effects, renderer):
        raise NotImplementedError("vizers draws effects by itself: give them to an artist as path_effects")


class Normal(AbstractPathEffect):
    """The artist as it is."""

    _layers = (("normal", {}),)


class Stroke(AbstractPathEffect):
    """The artist with another line, such as `Stroke(linewidth=3, foreground="w")` behind words. `offset` is in points."""

    def __init__(self, offset=(0, 0), **kwargs):
        self._layers = (("stroke", {"by": _point(offset)} | _pen(kwargs)),)


class SimplePatchShadow(AbstractPathEffect):
    """Its area in a dark and pale colour, a little aside."""

    def __init__(self, offset=(2, -2), shadow_rgbFace=None, alpha=None, rho=0.3, **kwargs):
        fill = None if shadow_rgbFace is None else colors(shadow_rgbFace)[0]
        look = {"by": _point(offset), "fill": fill, "alpha": 0.3 if alpha is None else float(alpha), "dark": float(rho)}
        self._layers = (("shadow", look | _pen(kwargs)),)


class SimpleLineShadow(AbstractPathEffect):
    """Its line in a pale colour, a little aside. `shadow_color=None` takes its own, as much darker as `rho` says."""

    def __init__(self, offset=(2, -2), shadow_color="k", alpha=0.3, rho=0.3, **kwargs):
        fill = None if shadow_color is None else colors(shadow_color)[0]
        look = {"by": _point(offset), "fill": fill, "alpha": float(alpha), "dark": float(rho)}
        self._layers = (("line_shadow", look | _pen(kwargs)),)


class PathPatchEffect(AbstractPathEffect):
    """Its outline as a shape with a look of its own: `facecolor`, `edgecolor`, `linewidth`, `linestyle`, `hatch`, `alpha`."""

    _names = {
        "facecolor": "fill", "fc": "fill", "edgecolor": "color", "ec": "color", "linewidth": "width", "lw": "width",
        "linestyle": "dash", "ls": "dash", "capstyle": "cap", "joinstyle": "join", "hatch": "hatch",
    }  # fmt: skip

    def __init__(self, offset=(0, 0), **kwargs):
        look, alpha = {"by": _point(offset), "fill": "C0"}, kwargs.pop("alpha", None)
        if kwargs.pop("fill", True) is False:
            kwargs["facecolor"] = "none"
        if "color" in kwargs:
            both = kwargs.pop("color")
            kwargs = {"facecolor": both, "edgecolor": both} | kwargs
        for key, value in kwargs.items():
            if key not in self._names:
                raise TypeError(f"PathPatchEffect has no {key!r}: take {', '.join(self._names)} or alpha")
            look[self._names[key]] = value
        for key in ("fill", "color"):
            if look.get(key) is not None:
                look[key] = _faded(look[key], alpha)
        self._layers = (("area", look),)


def _faded(color, alpha):
    from .colors import to_rgba

    return to_rgba(color, alpha)


class TickedStroke(AbstractPathEffect):
    """Short strokes on its line, which say on which side of it something is not allowed.

    One stands every `spacing` points and is `length` times as long as that. `angle` is from the way that the line goes to them:
    90 degrees is to the left.
    """

    def __init__(self, offset=(0, 0), spacing=10.0, angle=45.0, length=math.sqrt(2), **kwargs):
        look = {"by": _point(offset), "apart": float(spacing), "degrees": float(angle), "length": float(length)}
        self._layers = (("ticks", look | _pen(kwargs)),)


def _over(effect):
    """The same with the artist itself over it."""

    class WithNormal(effect):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, **kwargs)
            self._layers = (*self._layers, *Normal._layers)

    WithNormal.__name__ = WithNormal.__qualname__ = f"with{effect.__name__}"
    WithNormal.__doc__ = f"{effect.__name__}, and the artist itself over it."
    return WithNormal


withStroke, withSimplePatchShadow, withTickedStroke = map(_over, (Stroke, SimplePatchShadow, TickedStroke))
