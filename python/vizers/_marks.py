"""Lines at limits, spans, filled areas, arrows, labels of bars and pies, tables and patterns."""

from ._artist import Artist, BarContainer, only, take
from ._data import flat, many, number, numbers, parse_format
from ._state import CollectionState, PatchState
from ._text import FONT, _Fonts, _one_name

_LINE = {"color": "color", "linewidth": "width", "linestyle": "dash"}
_FACE = {
    "facecolor": "color",
    "edgecolor": "edge",
    "linewidth": "edge_width",
    "linestyle": "dash",
    "hatch": "hatch",
    "hatchcolor": "hatch_color",
}


class Guide(Artist):
    """A line across the chart."""

    _keys = Artist._keys | _LINE
    _sideways = False

    def set_ydata(self, y):
        """Another place for a line of `axhline`."""
        self._put("ends", (float(flat(y)[0]), None))

    set_xdata = set_ydata


class _Filled:
    """What `fill=False` says to the areas here."""

    def _put_all(self, given):
        if "hollow" in given:
            given["hollow"] = not given["hollow"]
        super()._put_all(given)


class Span(PatchState, _Filled, Artist):
    """A band across the chart."""

    _keys = Artist._keys | _FACE | {"linewidth": "width", "color": "color", "fill": "hollow"}


class Segments(Artist):
    """The lines of `hlines` or `vlines`."""

    _keys = Artist._keys | _LINE | {"colors": "color", "linestyles": "dash"}

    def _put_all(self, given):
        width, dash = given.get("width"), given.get("dash")
        if width is not None and many(width):
            given["width"] = numbers(width)
        if isinstance(dash, list):
            given["dashes"] = given.pop("dash")
        super()._put_all(given)


class Polygon(PatchState, _Filled, Artist):
    """An area of `fill`."""

    _keys = Artist._keys | _FACE | {"color": "color", "fill": "hollow"}


class Pieces(CollectionState, _Filled, Artist):
    """The bars of `broken_barh`."""

    _keys = Polygon._keys


class FancyArrow(Artist):
    """The arrow of `arrow`."""

    _keys = Artist._keys | _LINE | {"facecolor": "color", "edgecolor": "edge"}

    def _put_all(self, given):
        for key, value in given.items():
            self._put(key, value)


class Words(_Fonts):
    """Words that are a part of something: of a pie, or of a table."""

    _keys = FONT

    def __init__(self, figure, put, text):
        self._figure, self._put, self._text = figure, put, text

    def _core_of(self):
        return self._figure

    def set(self, **given):
        given = _one_name(given)
        for key, value in take("a text", given, self._keys).items():
            self._put(key, value)
        self._asked = self._asked | given

    def set_text(self, text):
        super().set_text(text)
        self._text = str(text)

    def get_text(self):
        return self._text


def pie_words(artist, words, share):
    """An object for each of the words of a pie."""

    def one(i, text):
        return Words(artist.figure, lambda key, value: artist._put("one", (i, share, key, value)), text)

    return [one(i, text) for i, text in enumerate(words)]


class BarText:
    """What is written on one bar."""

    def __init__(self, text):
        self._text = text

    def get_text(self):
        return self._text

    def __repr__(self):
        return f"BarText({self._text!r})"


class Cell:
    """One cell of a table."""

    def __init__(self, table, row, column):
        self._table, self._at = table, (row, column)

    def _put(self, key, value):
        self._table._put("cell", (*self._at, key, value))

    def get_text(self):
        table = self._table
        return Words(table.figure, self._put, table.figure._core.cell_words(table.axes._index, table._index, *self._at))

    def set_facecolor(self, color):
        self._put("fill", color)

    set_color = set_facecolor

    def set_text_props(self, **given):
        for key, value in take(
            "a cell", _one_name(given), FONT | {"ha": "align", "horizontalalignment": "align"}
        ).items():
            self._put(key, value)


class Table(Artist):
    """Words in rows and columns. `table[row, column]` is a cell, counted with the names of the columns as row 0 and the names
    of the rows as column -1."""

    _keys = {"zorder": "zorder", "visible": "visible", "alpha": "alpha", "fontsize": "font_size", "label": "label"}

    def _cells(self):
        rows, columns, names = self.figure._core.table_shape(self.axes._index, self._index)
        return [(r, c - names) for r in range(rows) for c in range(columns)]

    def __getitem__(self, at):
        if at not in self._cells():
            raise KeyError(at)
        return Cell(self, *at)

    def get_celld(self):
        return {at: Cell(self, *at) for at in self._cells()}

    def set_fontsize(self, size):
        self._put("font_size", float(size))

    def auto_set_font_size(self, value=True):
        """Does nothing: words get smaller only where they would not fit."""

    def auto_set_column_width(self, col):
        """Does nothing: columns make room for their words."""

    def scale(self, xscale, yscale):
        """Makes the cells wider and higher."""
        self._scale = tuple(a * float(b) for a, b in zip(getattr(self, "_scale", (1.0, 1.0)), (xscale, yscale)))
        self._put("scale", self._scale)


_TABLE_PLACES = {
    "best": "center",
    "bottom": "bottom",
    "top": "top",
    "center": "center",
    "upper right": None,
    "upper left": None,
    "lower left": None,
    "lower right": None,
    "center left": None,
    "center right": None,
    "lower center": None,
    "upper center": None,
}


class Marking:
    """The methods of `Axes` that mark something in a chart."""

    @property
    def tables(self):
        return [a for a in self._artists if isinstance(a, Table)]

    def _guide(self, name, upright, at, part, given):
        look = take(name, given, Guide._keys)
        look["part"] = tuple(float(v) for v in part)
        self._dated(int(not upright), at)
        return self._add(Guide, self.figure._core.guide(self._index, upright, flat(at)), look)

    def axhline(self, y=0, xmin=0, xmax=1, **given):
        """A line across the chart at a value of `y`. It is thin and grey unless told otherwise."""
        return self._guide("axhline", False, y, (xmin, xmax), given)

    def axvline(self, x=0, ymin=0, ymax=1, **given):
        """A line up the chart at a value of `x`."""
        return self._guide("axvline", True, x, (ymin, ymax), given)

    def _span(self, name, upright, low, high, part, given):
        look = take(name, given, Span._keys)
        look["part"] = tuple(float(v) for v in part)
        self._dated(int(not upright), low)
        return self._add(Span, self.figure._core.guide(self._index, upright, flat(low), flat(high)), look)

    def axhspan(self, ymin, ymax, xmin=0, xmax=1, **given):
        """A band across the chart between two values of `y`, behind everything else."""
        return self._span("axhspan", False, ymin, ymax, (xmin, xmax), given)

    def axvspan(self, xmin, xmax, ymin=0, ymax=1, **given):
        """A band up the chart between two values of `x`."""
        return self._span("axvspan", True, xmin, xmax, (ymin, ymax), given)

    def axline(self, xy1, xy2=None, *, slope=None, **given):
        """A line without ends, through two points or through one with a slope."""
        look = take("axline", given, Guide._keys)
        point = None if xy2 is None else self._point(*xy2)
        index = self.figure._core.endless(self._index, self._point(*xy1), point, slope)
        return self._add(Guide, index, look)

    def _segments(self, name, upright, at, low, high, given):
        look = take(name, {k: v for k, v in given.items() if v is not None and v != ""}, Segments._keys)
        self._dated(int(not upright), at)
        self._dated(int(upright), low)
        index = self.figure._core.segments(self._index, upright, flat(at), self._ends(low), self._ends(high))
        return self._add(Segments, index, look)

    @staticmethod
    def _ends(at):
        return numbers(at if many(at) else [at])

    def hlines(self, y, xmin, xmax, colors=None, linestyles=None, *, label="", **given):
        """Lines that lie at each `y`, from `xmin` to `xmax`."""
        given = {"colors": colors, "linestyles": linestyles, "label": label} | given
        return self._segments("hlines", False, y, xmin, xmax, given)

    def vlines(self, x, ymin, ymax, colors=None, linestyles=None, *, label="", **given):
        """Lines that stand at each `x`, from `ymin` to `ymax`."""
        given = {"colors": colors, "linestyles": linestyles, "label": label} | given
        return self._segments("vlines", True, x, ymin, ymax, given)

    def fill(self, *args, **given):
        """The areas inside lines that are closed: `fill(x, y)`, `fill(x, y, "r")`, and several of these in a row."""
        given = take("fill", given, Polygon._keys)
        args, areas = list(args), []
        while args:
            if len(args) < 2 or isinstance(args[1], str):
                raise TypeError("fill takes x and y, and then a colour")
            x, y = args.pop(0), args.pop(0)
            look = {}
            if args and isinstance(args[0], str):
                text = parse_format(args.pop(0))
                only("fill", [k for k in text if k != "color"])
                look = dict(text)
            areas.append(self._add(Polygon, self.figure._core.fill(self._index, flat(x), flat(y)), look | given))
        return areas

    def broken_barh(self, xranges, yrange, align="bottom", **given):
        """Pieces of a bar that lies: `xranges` has the start and the width of each, `yrange` the height where it lies and
        how high it is."""
        look = take("broken_barh", given, Polygon._keys)
        if align not in ("bottom", "center", "top"):
            raise ValueError("align is 'bottom', 'center' or 'top'")
        y, high = yrange
        if isinstance(y, str):
            (y,) = self.figure._core.name_places(self._index, 1, [y])
        y, high = number(y), number(high)
        y -= {"bottom": 0.0, "center": high / 2, "top": high}[align]
        xranges = [tuple(piece) for piece in xranges]
        self._dated(0, [x for x, _ in xranges])
        pieces = [(number(x), number(w)) for x, w in xranges]
        return self._add(Pieces, self.figure._core.broken_bar(self._index, pieces, y, y + high), look)

    def arrow(
        self,
        x,
        y,
        dx,
        dy,
        *,
        width=None,
        head_width=None,
        head_length=None,
        length_includes_head=False,
        shape="full",
        **given,
    ):
        """An arrow from a point, so far across and up. Its sizes are in units of the axes, as in matplotlib; without them it is
        a line with a head. Its head stays straight where the units of the axes differ."""
        look = take("arrow", given, FancyArrow._keys)
        if width is not None or head_width is not None or head_length is not None:
            width = 0.001 if width is None else float(width)
            head = 3 * width if head_width is None else float(head_width)
            look["sizes"] = (width, head, 1.5 * head if head_length is None else float(head_length))
        if shape != "full" and "sizes" not in look:
            raise NotImplementedError("half an arrow has sizes: give width, head_width or head_length")
        look["half"] = shape
        look["head_inside"] = bool(length_includes_head)
        index = self.figure._core.pointer(self._index, *self._point(x, y), number(dx), number(dy))
        return self._add(FancyArrow, index, look)

    def bar_label(self, container, labels=None, *, fmt=None, label_type="edge", padding=None, **given):
        """Writes the height of each bar at its end, or on it with `label_type="center"`. Of a stacked bar that is its own height,
        as in matplotlib, and not the sum.

        Labels that are wider than their bars get smaller, and then stand upright. `padding` is in points.
        """
        if not isinstance(container, BarContainer):
            raise TypeError("bar_label takes what bar, barh or hist gave")
        if label_type not in ("edge", "center"):
            raise ValueError("label_type is 'edge' or 'center'")
        options = take("bar_label", _one_name(given), FONT | {"rotation": "turn"})
        options["on_bars"] = label_type == "center"
        core, at = container.figure._core, (container.axes._index, container._index)
        words = None if labels is None else [None if v is None else str(v) for v in labels]
        if callable(fmt):
            values = core.bar_values(*at)
            words = (words or []) + [None] * (len(values) - len(words or []))
            words = [str(fmt(v)) if w is None else w for w, v in zip(words, values)]
        elif fmt is not None:
            options["format"] = fmt
        if padding is not None:
            options["gaps"] = numbers(padding)
        return [BarText(text) for text in core.bar_labels(*at, words, options)]

    def pie_label(self, container, labels, *, distance=0.6, textprops=None, rotate=False, alignment="auto"):
        """More words on a pie: one for each wedge, or a format such as `"{absval:.0f}"` or `"{frac:.0%}"`. They stand on the
        wedges, and beside the pie with a `distance` from 1 on."""
        if alignment != "auto":
            raise NotImplementedError("vizers aligns the words of a pie by itself")
        words = labels if isinstance(labels, str) else [str(v) for v in labels]
        wedges = [w._index for w in container.wedges]
        index, words = self.figure._core.pie_label(self._index, wedges, words, container.values, float(distance))
        artist = self._add(Artist, index, {})
        artist._put("turned", bool(rotate))
        texts = pie_words(artist, words, distance < 1)
        for text in texts:
            text.set(**(textprops or {}))
        return texts

    def table(
        self,
        cellText=None,
        cellColours=None,
        cellLoc=None,
        colWidths=None,
        rowLabels=None,
        rowColours=None,
        rowLoc=None,
        colLabels=None,
        colColours=None,
        colLoc=None,
        loc="bottom",
        bbox=None,
        edges="closed",
        **given,
    ):
        """A table under the chart, or in it: `loc="center"` with `ax.axis("off")` is a table on its own.

        It has thin lines between the rows. `edges="open"` leaves them out.
        """
        look = take("table", given, Table._keys)
        if cellText is None and cellColours is None:
            raise ValueError("a table needs cellText or cellColours")
        shape = cellText if cellText is not None else [["" for _ in row] for row in cellColours]
        cells = [[str(v) for v in row] for row in shape]
        if edges not in ("closed", "open", "horizontal", ""):
            raise NotImplementedError("vizers has tables with edges='closed', 'horizontal' or 'open'")
        if bbox is not None:
            look["at"] = [float(v) for v in bbox]
        elif loc in _TABLE_PLACES:
            look["at"] = _TABLE_PLACES[loc] or loc
        else:
            raise NotImplementedError(f"vizers has no tables at loc={loc!r}")
        look["lines"] = edges in ("closed", "horizontal")
        if colLabels is not None:
            look["column_names"] = [str(v) for v in colLabels]
        if rowLabels is not None:
            look["row_names"] = [str(v) for v in rowLabels]
        if colWidths is not None:
            look["widths"] = numbers(colWidths)
        table = self._add(Table, self.figure._core.table(self._index, cells), look)
        for key, align in (("cells", cellLoc), ("row_cells", rowLoc), ("column_cells", colLoc)):
            if align is not None:
                table._put(key, ("align", align))
        top = int(colLabels is not None)
        for r, row in enumerate(cellColours or []):
            for c, color in enumerate(row):
                table[r + top, c].set_facecolor(color)
        for c, color in enumerate(colColours or []):
            table[0, c].set_facecolor(color)
        for r, color in enumerate(rowColours or []):
            table[r + top, -1].set_facecolor(color)
        return table

    def quiverkey(
        self,
        Q,
        X,
        Y,
        U,
        label,
        *,
        angle=0,
        coordinates="axes",
        color=None,
        labelsep=None,
        labelpos="N",
        labelcolor=None,
        fontproperties=None,
        **rest,
    ):
        """An arrow beside the chart that says how long one of size `U` is. The chart makes room for it."""
        only("quiverkey", rest)
        options = take("fontproperties", _one_name({"font": fontproperties}), FONT)
        options |= {"at": (float(X), float(Y)), "of": coordinates, "angle": float(angle), "side": labelpos}
        if labelsep is not None:
            options["gap"] = 72.0 * float(labelsep)
        if color is not None:
            options["arrow_color"] = color
        if labelcolor is not None:
            options["color"] = labelcolor
        Q.figure._core.arrow_key(Q.axes._index, Q._index, float(U), str(label), options)


MIXINS = [Marking]
PYPLOT = [
    "arrow", "axhline", "axhspan", "axline", "axvline", "axvspan", "bar_label", "broken_barh", "fill", "hlines",
    "pie_label", "quiverkey", "table", "vlines",
]  # fmt: skip
