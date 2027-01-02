"""Charts over charts: in a corner, in any box, or as a magnified part."""

from .._artist import _ALIASES, only
from ..transforms import IdentityTransform, as_transform

__all__ = ["inset_axes", "mark_inset", "zoomed_inset_axes"]

_CORNERS = {
    1: "upper right", 2: "upper left", 3: "lower left", 4: "lower right", 5: "center right", 6: "center left",
    7: "center right", 8: "lower center", 9: "upper center", 10: "center",
}  # fmt: skip


def _corner(loc):
    if isinstance(loc, int):
        if loc not in _CORNERS:
            raise ValueError(f"a corner is 1 to 10 or a name such as 'upper right', and not {loc}")
        return _CORNERS[loc]
    return loc


def _put(parent, width, height, loc, box, transform, axes_class, given, borderpad):
    """Another chart over `parent`, in a corner of a box."""
    if box is None:
        box, transform = (0, 0, 1, 1), parent.transAxes
    elif transform is None and hasattr(box, "_node"):
        transform = IdentityTransform()
    elif transform is None:
        raise ValueError("say what bbox_to_anchor is counted in, such as bbox_transform=ax.transAxes")
    if hasattr(box, "bounds"):
        box = box.bounds
    left, bottom, wide, high = (*box, 0, 0)[:4]
    if wide == 0 == high and not (isinstance(width, float) and isinstance(height, float)):
        raise ValueError("a box of two numbers has no size: give width and height in inches")
    # matplotlib counts the distance in sizes of the font, which there has 10 points.
    index = parent.figure._core.add_anchored(
        parent._index, as_transform(transform, parent)._core, ((left, left + wide), (bottom, bottom + high)), width, height, loc,
        10.0 * borderpad,
    )  # fmt: skip
    inset = parent.figure._new_axes(index, None, None, None, None, dict(given or {}), axes_class=axes_class)
    inset._over = parent
    return inset


def _length(size):
    if isinstance(size, str):
        if not size.endswith("%"):
            raise ValueError(f"a size is a number of inches or a part such as '30%', and not {size!r}")
        return "part", float(size[:-1]) / 100
    return float(size)


def inset_axes(
    parent_axes, width, height, loc="upper right", bbox_to_anchor=None, bbox_transform=None, axes_class=None,
    axes_kwargs=None, borderpad=0.5,
):  # fmt: skip
    """A chart over `parent_axes`, in the corner `loc`. Sizes are inches, or a part of the chart such as `"30%"`.

    With `bbox_to_anchor`, a box `(left, bottom, width, height)` in units of `bbox_transform`, it is in a corner of that one.
    """
    box = (_length(width), _length(height), _corner(loc), bbox_to_anchor, bbox_transform)
    return _put(parent_axes, *box, axes_class, axes_kwargs, borderpad)


def zoomed_inset_axes(
    parent_axes, zoom, loc="upper right", bbox_to_anchor=None, bbox_transform=None, axes_class=None, axes_kwargs=None,
    borderpad=0.5,
):  # fmt: skip
    """A chart over another one whose units are `zoom` times as long. How large it is follows from its limits."""
    size = ("zoom", float(zoom))
    box = (_corner(loc), bbox_to_anchor, bbox_transform)
    return _put(parent_axes, size, size, *box, axes_class, axes_kwargs, borderpad)


def mark_inset(parent_axes, inset_axes, loc1, loc2, **kwargs):
    """Frames the part of `parent_axes` that `inset_axes` shows, and joins two corners of both."""
    given = {_ALIASES.get(name, name): value for name, value in kwargs.items()}
    only(
        "mark_inset",
        [k for k in given if k not in ("color", "edgecolor", "facecolor", "linewidth", "linestyle", "fill")],
    )
    color, fill = given.get("edgecolor", given.get("color")), given.get("facecolor", "none")
    parent_axes.figure._core.set_zoomed(
        inset_axes._index,
        parent_axes._index,
        [_corner(loc1), _corner(loc2)],
        color,
        float(given.get("linewidth", 1.0)),
        given.get("linestyle"),
        fill if given.get("fill", True) else "none",
    )
