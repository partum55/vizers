"""Things that stand in a corner of a chart, with the names of `mpl_toolkits.axes_grid1.anchored_artists`."""

from ..offsetbox import AnchoredOffsetbox, AuxTransformBox, DrawingArea, TextArea, VPacker
from ..patches import Rectangle

__all__ = ["AnchoredAuxTransformBox", "AnchoredDrawingArea", "AnchoredSizeBar"]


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
