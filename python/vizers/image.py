"""Pictures in files: matplotlib's `imread` and `imsave`."""

import os
import pathlib

from . import _vizers
from ._data import numbers
from ._fields import _array
from ._figure import _info, _quality
from ._settings import rcParams


def imread(fname, format=None):
    """The pixels of a picture as numbers from 0 to 1: rows, columns and the parts of colours, or only rows and columns of
    greys. vizers reads PNG and WebP itself, and others with Pillow if that is there."""
    if hasattr(fname, "read"):
        data = fname.read()
    else:
        data = pathlib.Path(fname).read_bytes()
    if not data.startswith((b"\x89PNG", b"RIFF")):
        try:
            import io

            from PIL import Image
        except ImportError:
            raise NotImplementedError("vizers reads .png and .webp itself: for other pictures install Pillow") from None
        out = io.BytesIO()
        Image.open(io.BytesIO(data)).save(out, "png")
        data = out.getvalue()
    w, h, pixels = _vizers.read_image(data)
    pixels = numbers(pixels).reshape(h, w, 4)
    kind = data[25] if data.startswith(b"\x89PNG") else 6
    if kind == 0:  # greys
        return pixels[:, :, 0]
    return pixels[:, :, :3] if kind == 2 else pixels


def imsave(
    fname,
    arr,
    vmin=None,
    vmax=None,
    cmap=None,
    format=None,
    origin=None,
    dpi=100,
    *,
    metadata=None,
    pil_kwargs=None,
):
    """Writes a matrix as a picture with one pixel for each number, in the colours of a map, or a picture of given colours."""
    if origin not in (None, "upper", "lower"):
        raise ValueError("the origin is 'upper' or 'lower'")
    data = _array(arr)
    shape = getattr(data, "shape", ())
    if len(shape) == 2:
        cmap = rcParams["image.cmap"] if cmap is None else cmap
        flat = [v for color in _vizers.mapped(data.reshape(-1), cmap, vmin, vmax) for v in color]
        rows, cols, parts = *shape, 4
    elif len(shape) == 3 and shape[2] in (3, 4):
        whole = getattr(getattr(arr, "dtype", None), "kind", "f") in "iu"
        flat = [v / 255 if whole else v for v in data.reshape(-1).tolist()]
        rows, cols, parts = shape
    else:
        raise TypeError(f"a picture has rows and columns of numbers or colours, and not the shape {tuple(shape)}")
    byte = [round(min(max(v, 0), 1) * 255) for v in flat]
    if parts == 3:
        byte = [v for i in range(0, len(byte), 3) for v in (*byte[i : i + 3], 255)]
    if origin == "lower":
        byte = [v for r in reversed(range(rows)) for v in byte[4 * r * cols : 4 * (r + 1) * cols]]
    named = isinstance(fname, (str, os.PathLike))
    suffix = pathlib.PurePath(fname).suffix.lstrip(".") if named else ""
    kind = (format or suffix or "png").lower()
    data = _vizers.write_image((cols, rows), bytes(byte), kind, float(dpi), _quality(pil_kwargs), _info(metadata))
    if named:
        pathlib.Path(fname).write_bytes(data)
    else:
        fname.write(data)
