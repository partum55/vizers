"""Things that stand in a corner of a chart, with the names of `mpl_toolkits.axes_grid1.anchored_artists`."""

from ..offsetbox import AnchoredOffsetbox, AuxTransformBox, DrawingArea, TextArea, VPacker
from ..patches import ArrowStyle, FancyArrowPatch, PathPatch, Rectangle
from ..text import TextPath
from ..transforms import Affine2D

__all__ = ["AnchoredAuxTransformBox", "AnchoredDirectionArrows", "AnchoredDrawingArea", "AnchoredSizeBar"]


class AnchoredDrawingArea(AnchoredOffsetbox):
    """An empty sheet of so many points: `drawing_area.add_artist` draws on it."""

    def __init__(
        self, width, height, xdescent, ydescent, loc, pad=0.4, borderpad=0.5, prop=None, frameon=True, **given
    ):  # fmt: skip
        self.da = self.drawing_area = DrawingArea(width, height, xdescent, ydescent)
        super().__init__(loc, pad=pad, borderpad=borderpad, child=self.da, prop=prop, frameon=frameon, **given)


class AnchoredAuxTransformBox(AnchoredOffsetbox):
    """Artists in the numbers of a transform, such as `ax.transData`: `drawing_area.add_artist` adds them."""

    def __init__(self, transform, loc, pad=0.4, borderpad=0.5, prop=None, frameon=True, **given):
        self.drawing_area = AuxTransformBox(transform)
        super().__init__(
            loc, pad=pad, borderpad=borderpad, child=self.drawing_area, prop=prop, frameon=frameon, **given
        )


class AnchoredSizeBar(AnchoredOffsetbox):
    """A bar that is `size` long in the numbers of `transform`, and words that say how long that is."""

    def __init__(
        self, transform, size, label, loc, pad=0.1, borderpad=0.1, sep=2, frameon=True, size_vertical=0, color="black",
        label_top=False, fontproperties=None, fill_bar=None, **given,
    ):  # fmt: skip
        fill = size_vertical > 0 if fill_bar is None else bool(fill_bar)
        self.size_bar = AuxTransformBox(transform)
        self.size_bar.add_artist(
            Rectangle((0, 0), size, size_vertical, fill=fill, facecolor=color, edgecolor=color, linewidth=1.5)
        )
        letters = {"color": color} if fontproperties is None else {"color": color, "fontproperties": fontproperties}
        self.txt_label = TextArea(label, textprops=letters)
        parts = [self.txt_label, self.size_bar] if label_top else [self.size_bar, self.txt_label]
        box = VPacker(children=parts, align="center", pad=0, sep=sep)
        super().__init__(loc, pad=pad, borderpad=borderpad, child=box, prop=fontproperties, frameon=frameon, **given)


class AnchoredDirectionArrows(AnchoredOffsetbox):
    """Two arrows with names that say what is right and what is up, turned by `angle`. Lengths are in the numbers of `transform`."""

    def __init__(
        self, transform, label_x, label_y, length=0.15, fontsize=0.08, loc="upper left", angle=0, aspect_ratio=1, pad=0.4,
        borderpad=0.4, frameon=False, color="w", alpha=1, sep_x=0.01, sep_y=0, fontproperties=None, back_length=0.15,
        head_width=10, head_length=15, tail_width=2, text_props=None, arrow_props=None, **kwargs,
    ):  # fmt: skip
        look = {"color": color, "alpha": alpha}
        text_props, arrow_props = look | (text_props or {}), look | (arrow_props or {})
        style = ArrowStyle("Simple", head_width=head_width, head_length=head_length, tail_width=tail_width)
        fontproperties = kwargs.pop("prop", None) if fontproperties is None else fontproperties
        self.box = AuxTransformBox(transform + Affine2D().rotate_deg(angle))
        x, y, back = length, length * aspect_ratio, back_length
        ends = ((0, back * y), (x, back * y)), ((back * x, 0), (back * x, y))
        self.arrow_x, self.arrow_y = (
            FancyArrowPatch(*pair, arrowstyle=style, shrinkA=0.0, shrinkB=0.0, **arrow_props) for pair in ends
        )
        places = (x + sep_x, back * y + sep_y), (x * back + sep_x, y * (1 - back) + sep_y)
        self.text_path_x, self.text_path_y = (
            TextPath(at, label, size=fontsize, prop=fontproperties) for at, label in zip(places, (label_x, label_y))
        )
        self.p_x, self.p_y = (PathPatch(path, **text_props) for path in (self.text_path_x, self.text_path_y))
        for part in (self.arrow_x, self.arrow_y, self.p_x, self.p_y):
            self.box.add_artist(part)
        super().__init__(loc, pad=pad, borderpad=borderpad, child=self.box, frameon=frameon, **kwargs)
