"""Styles of boxes, of arrows and of the ways that these go, with matplotlib's names and options."""

import inspect

from . import _vizers
from .path import Path
from .transforms import IdentityTransform


class _Style:
    """One of a group of styles: `BoxStyle("round", pad=0.3)`, `BoxStyle("round,pad=0.3")` or `BoxStyle.Round(pad=0.3)`."""

    _style_list = {}

    def __new__(cls, stylename, **kwargs):
        name, *given = stylename.replace(" ", "").split(",")
        found = cls._style_list.get(name.lower())
        if found is None:
            raise ValueError(f"Unknown style: {stylename!r}")
        try:
            given = {k: float(v) for k, v in (one.split("=") for one in given)}
        except ValueError as err:
            raise ValueError(f"Incorrect style argument: {stylename!r}") from err
        return found(**given | kwargs)

    @classmethod
    def get_styles(cls):
        """The class of each style by its name."""
        return cls._style_list

    @classmethod
    def pprint_styles(cls):
        """All styles and their options, as a table."""
        rows = [("Class", "Name", "Parameters")]
        for name, style in cls._style_list.items():
            rows.append((style.__name__, f"``{name}``", str(inspect.signature(style))[1:-1] or "None"))
        wide = [max(len(row[i]) for row in rows) for i in range(3)]
        line = "  ".join("=" * w for w in wide)
        body = ["  ".join(cell.ljust(w) for cell, w in zip(row, wide)) for row in rows]
        return "\n".join(f"    {text}" for text in ("", line, body[0], line, *body[1:], line))


class _One:
    """A style with its options as attributes. What was not given is `None` where it follows from the others."""

    _usual = {}

    def __init__(self, *args, **given):
        given = self.__signature__.bind(*args, **given)
        self._asked = {*given.arguments}
        given.apply_defaults()
        self.__dict__.update(given.arguments)

    def __str__(self):
        """As the core reads it: `round,pad=0.3`. Heads of arrows that nobody gave a size are as vizers draws them."""
        whole = isinstance(self, _Box)
        given = (
            (k, getattr(self, k)) for k, v in self._usual.items() if whole or k in self._asked or getattr(self, k) != v
        )
        return ",".join([self._name, *(f"{k}={float(v)!r}" for k, v in given if v is not None)])

    def __repr__(self):
        return f"<{type(self).__name__} {self}>"


def _group(group, base, **styles):
    """Adds to a group its classes, by their names there: what each is called in text, what it is, and its options."""
    group._style_list = {}
    for title, (name, doc, usual) in styles.items():
        keyed = [inspect.Parameter(k, inspect.Parameter.POSITIONAL_OR_KEYWORD, default=v) for k, v in usual.items()]
        body = {"__doc__": doc, "_name": name, "_usual": usual, "__signature__": inspect.Signature(keyed)}
        made = type(title, (base,), body)
        made.__qualname__, made.__module__ = f"{group.__name__}.{title}", "vizers.patches"
        setattr(group, title, made)
        group._style_list[name] = made


class _Box(_One):
    def __call__(self, x0, y0, width, height, mutation_size):
        """The line around a rectangle, for letters of a size."""
        return Path._of(_vizers.Surround.parse(str(self)).outline(x0, y0, width, height, mutation_size))


class BoxStyle(_Style):
    """Boxes around words or a rectangle. A function of your own that takes `x0, y0, width, height, mutation_size` and gives a
    `Path` is one too."""


_SIGN = {"pad": 0.3, "head_width": 1.5, "head_angle": 90}
_group(
    BoxStyle,
    _Box,
    Square=("square", "Straight sides.", {"pad": 0.3}),
    Circle=("circle", "A circle.", {"pad": 0.3}),
    Ellipse=("ellipse", "An ellipse.", {"pad": 0.3}),
    RArrow=("rarrow", "A sign that points to the right.", _SIGN),
    LArrow=("larrow", "A sign that points to the left.", _SIGN),
    DArrow=("darrow", "A sign that points to both sides.", _SIGN),
    Round=("round", "Round corners.", {"pad": 0.3, "rounding_size": None}),
    Round4=("round4", "Sides that bend out.", {"pad": 0.3, "rounding_size": None}),
    Sawtooth=("sawtooth", "Teeth all around.", {"pad": 0.3, "tooth_size": None}),
    Roundtooth=("roundtooth", "Round teeth all around.", {"pad": 0.3, "tooth_size": None}),
)


class ArrowStyle(_Style):
    """What an arrow has at its ends, or its shape as a whole. Lengths are parts of its `mutation_scale`."""


_HEADS = {"head_length": 0.4, "head_width": 0.2, "widthA": 1.0, "widthB": 1.0, "lengthA": 0.2, "lengthB": 0.2}
_HEADS |= {"angleA": 0, "angleB": 0}
_A, _B = {"widthA": 1.0, "lengthA": 0.2, "angleA": 0}, {"widthB": 1.0, "lengthB": 0.2, "angleB": 0}
_group(
    ArrowStyle,
    _One,
    Curve=("-", "A line.", {}),
    CurveA=("<-", "A head at its start.", _HEADS),
    CurveB=("->", "A head at its end.", _HEADS),
    CurveAB=("<->", "A head at both ends.", _HEADS),
    CurveFilledA=("<|-", "A full head at its start.", _HEADS),
    CurveFilledB=("-|>", "A full head at its end.", _HEADS),
    CurveFilledAB=("<|-|>", "A full head at both ends.", _HEADS),
    BracketA=("]-", "A bracket at its start.", _A),
    BracketB=("-[", "A bracket at its end.", _B),
    BracketAB=("]-[", "A bracket at both ends.", _A | _B),
    BarAB=("|-|", "A bar at both ends.", {"widthA": 1.0, "angleA": 0, "widthB": 1.0, "angleB": 0}),
    BracketCurve=("]->", "A bracket at its start and a head at its end.", _A),
    CurveBracket=("<-[", "A head at its start and a bracket at its end.", _B),
    Simple=("simple", "An area with a head.", {"head_length": 0.5, "head_width": 0.5, "tail_width": 0.2}),
    Fancy=(
        "fancy",
        "An area with a head and a swallow's tail.",
        {"head_length": 0.4, "head_width": 0.4, "tail_width": 0.4},
    ),
    Wedge=("wedge", "An area that gets thin.", {"tail_width": 0.3, "shrink_factor": 0.5}),
)


class ConnectionStyle(_Style):
    """How an arrow gets from one point to another."""


_group(
    ConnectionStyle,
    _One,
    Arc3=("arc3", "A bow, whose middle is pulled to the side.", {"rad": 0.0}),
    Angle3=("angle3", "A curve that leaves its ends at two angles.", {"angleA": 90, "angleB": 0}),
    Angle=("angle", "Two lines that leave its ends at two angles.", {"angleA": 90, "angleB": 0, "rad": 0.0}),
    Arc=("arc", "Lines with an arm at each end.", {"angleA": 0, "angleB": 0, "armA": None, "armB": None, "rad": 0.0}),
    Bar=("bar", "Out to the side, along, and back.", {"armA": 0.0, "armB": 0.0, "fraction": 0.3, "angle": None}),
)


def box_style(style):
    """A style of boxes as the core takes it."""
    if isinstance(style, str):
        name = style.split(",")[0].strip().lower()
        known = BoxStyle._style_list.get(name)
        if known is None or issubclass(known, _Box):
            return style
        style = BoxStyle(style)  # one that was added to the list
    if isinstance(style, _Box):
        return str(style)
    if not callable(style):
        raise TypeError("a boxstyle is a name, a BoxStyle, or a function that gives a path")

    def draw(*box):
        path = style(*box)
        if not isinstance(path, Path):
            raise TypeError("a boxstyle of your own gives a vizers.path.Path")
        return path._core

    return _vizers.Surround.own(draw)


def panel_props(given):
    """matplotlib's `bbox` of words as the core takes it."""
    if given is None or "boxstyle" not in given:
        return given
    return dict(given) | {"boxstyle": box_style(given["boxstyle"])}


_NOWHERE = Path([[0, 0]])._core, IdentityTransform()._core


def arrow_props(given):
    """matplotlib's `arrowprops` as the core takes it."""
    from ._state import _area

    given = dict(given)
    for name, group in (("arrowstyle", ArrowStyle), ("connectionstyle", ConnectionStyle)):
        style = given.get(name)
        if style is None or isinstance(style, str):
            continue
        if not isinstance(style, _One):
            raise NotImplementedError(f"vizers takes an {name} by its name or as one of {group.__name__}")
        given[name] = str(style)
    for side in ("patchA", "patchB"):
        if side in given:
            # None says that it may begin inside the box of the words.
            given[side] = _NOWHERE if given[side] is None else _area(given[side])
    return given
