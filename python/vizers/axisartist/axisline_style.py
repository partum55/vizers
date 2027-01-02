"""What is at the end of the line of an axis: `axis.set_axisline_style("-|>", size=1.5)`."""

from .._artist import only

__all__ = ["AxislineStyle"]


class AxislineStyle:
    """`"->"` for an open arrow, or `"-|>"` for a full one. `size` is in sizes of the numbers, and `facecolor` is for the full one.
    They may stand in the name too: `"-|>,size=1.5"`."""

    _known = {"->": ("size",), "-|>": ("size", "facecolor")}

    def __init__(self, stylename, **kwargs):
        name, *parts = (part.strip() for part in stylename.split(","))
        if name not in self._known:
            raise ValueError(f"Unknown style: {stylename!r}: take one of {', '.join(map(repr, self._known))}")
        given = dict(part.split("=", 1) for part in parts) | kwargs
        only(f"the style {name!r}", [k for k in given if k not in self._known[name]])
        self._name, self._size, self._face = name, float(given.get("size", 1)), given.get("facecolor")

    @property
    def _spec(self):
        return self._name, self._size, self._face

    @classmethod
    def get_styles(cls):
        return dict.fromkeys(cls._known, cls)
