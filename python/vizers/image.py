"""Pictures as numbers: reading them, writing them, and putting them behind the charts of a figure."""

import io
import os
import pathlib

import numers as nm

from . import _vizers
from ._artist import only
from ._data import values
from ._settings import rcParams
from .colors import colormap_parts, norm_parts


def pixels(picture):
    """Those of a picture of Pillow as an array, and anything else as it is."""
    known = None if hasattr(picture, "shape") else getattr(picture, "__array_interface__", None)
    if known is None or not isinstance(known.get("data"), bytes):
        return picture
    return nm.frombuffer(known["data"], dtype=known["typestr"].lstrip("|<")).reshape(known["shape"])


def rows_of_numbers(data):
    """Numbers in two or more dimensions. What is `None` or hidden by a mask is a gap."""
    if hasattr(data, "mask") and hasattr(data, "filled"):
        return values(data.astype(float).filled(float("nan")))
    if isinstance(data, (list, tuple)):
        gap = float("nan")
        data = [[gap if v is None else v for v in row] if isinstance(row, (list, tuple)) else row for row in data]
    return values(data)


def bytes_of(X, data):
    """Parts of colours from 0 to 255. Whole numbers go to 255 by themselves, and others to 1."""
    if getattr(getattr(X, "dtype", None), "kind", "f") in "iu":
        return data.reshape(-1)
    return data.reshape(-1).clip(0.0, 1.0) * 255.0


def picture_parts(X, cmap=None, norm=None, vmin=None, vmax=None, origin=None):
    """A matrix, or rows of colours, as the core takes them for a picture of their own."""
    if origin not in (None, "upper", "lower"):
        raise ValueError("the origin is 'upper' or 'lower'")
    X = pixels(X)
    data = rows_of_numbers(X)
    shape = tuple(getattr(data, "shape", ()))
    if len(shape) == 3 and shape[2] == 1:
        data, shape = data.reshape(shape[:2]), shape[:2]
    if not (len(shape) == 2 or len(shape) == 3 and shape[2] in (3, 4)):
        raise TypeError(f"a picture has rows and columns of numbers or of colours, and not the shape {shape}")
    by = norm_parts(norm or "linear", None, None) if vmin is vmax is None else norm_parts(norm, vmin, vmax)
    flat = data.reshape(-1) if len(shape) == 2 else bytes_of(X, data)
    parts = 1 if len(shape) == 2 else shape[2]
    return shape[0], shape[1], parts, flat, None if cmap is None else colormap_parts(cmap), by, origin != "lower"


def imread(fname, format=None):
    """The numbers of a picture in a PNG, JPEG, WebP or GIF: rows, columns, and red, green, blue and alpha.

    Those of a PNG go from 0 to 1, and those of the others are whole and go to 255, as in matplotlib. The file itself says
    what it is, so `format` changes nothing. Others, such as TIFF, are read with Pillow if that is there. `fname` is a path, or an open file.
    """
    if hasattr(fname, "read"):
        data = fname.read()
    else:
        if isinstance(fname, str) and "://" in fname:
            raise ValueError("open the address for reading, and give what that gives to imread")
        data = pathlib.Path(fname).read_bytes()
    if not data.startswith((b"\x89PNG", b"\xff\xd8", b"RIFF", b"GIF8")):
        try:
            from PIL import Image
        except ImportError:
            raise NotImplementedError(
                "vizers reads PNG, JPEG, WebP and GIF: for other pictures install Pillow"
            ) from None
        out = io.BytesIO()
        try:
            Image.open(io.BytesIO(data)).save(out, "png")
        except OSError as e:
            raise ValueError("this is none of PNG, JPEG, WebP and GIF, and Pillow does not read it") from e
        data, png = out.getvalue(), False
    else:
        png = data.startswith(b"\x89PNG")
    rows, cols, parts, found, fine, _ = _vizers.read_image(data)
    found = nm.frombuffer(found, dtype=nm.uint16 if fine else nm.uint8).copy()
    if png:
        found = found.astype(nm.float32) / (65535 if fine else 255)
    return found.reshape(rows, cols) if parts == 1 else found.reshape(rows, cols, parts)


def imsave(
    fname, arr, vmin=None, vmax=None, cmap=None, format=None, origin=None, dpi=100, *, metadata=None, pil_kwargs=None
):
    """Writes a matrix, or rows of colours, as a picture with one pixel for each: PNG, JPEG, TIFF, WebP, GIF or raw.

    Numbers get the colours of `cmap`, which is that of the style unless it is given.
    """
    from . import _figure

    only("imsave", [k for k in pil_kwargs or {} if k != "quality"])
    named = isinstance(fname, (str, os.PathLike))
    suffix = pathlib.PurePath(fname).suffix if named else ""
    kind = (format or suffix.lstrip(".") or "png").lower()
    if kind in ("pdf", "svg", "svgz", "eps", "ps"):
        fig = _figure.Figure(dpi=dpi)
        fig.figimage(arr, cmap=cmap, vmin=vmin, vmax=vmax, origin=origin, resize=True)
        return fig.savefig(fname, format=kind, metadata=metadata)
    info = [(str(k), str(v)) for k, v in (metadata or {}).items() if v is not None]
    if info and kind != "png":
        raise ValueError("only a PNG of pixels can say something of itself")
    parts = picture_parts(arr, cmap, None, vmin, vmax, origin)
    data = _vizers.write_image(parts, rcParams._core, kind, float(dpi), info, (pil_kwargs or {}).get("quality"))
    if named:
        pathlib.Path(fname).write_bytes(data)
    else:
        fname.write(data)


class FigureImage:
    """A picture behind the charts."""

    def __init__(self, figure, index):
        self.figure, self._index = figure, index

    def set_alpha(self, alpha):
        self.figure._core.set_picture_alpha(self._index, 1.0 if alpha is None else float(alpha))


class Images:
    """What `Figure` has for pictures."""

    def figimage(
        self,
        X,
        xo=0,
        yo=0,
        alpha=None,
        norm=None,
        cmap=None,
        vmin=None,
        vmax=None,
        origin=None,
        resize=False,
        zorder=0,
        **rest,
    ):
        """Puts a picture behind the charts, pixel by pixel, `xo` from the left and `yo` from the bottom.

        With a `zorder` over zero it is over the charts. `resize=True` makes the figure as large as the picture.
        """
        only("figimage", rest)
        parts = picture_parts(X, cmap, norm, vmin, vmax, origin)
        index = self._core.figimage(
            parts, (float(xo), float(yo)), 1.0 if alpha is None else float(alpha), bool(resize), zorder > 0
        )
        return FigureImage(self, index)


__all__ = ["FigureImage", "imread", "imsave"]
