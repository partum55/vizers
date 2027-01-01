"""PDFs of several pages: matplotlib's `PdfPages`."""

import os
import pathlib

from .. import _vizers
from .._artist import only
from .._figure import _IDLE, _background, _info

__all__ = ["PdfPages"]


class PdfPages:
    """A PDF with a page for each figure.

    with PdfPages("charts.pdf") as pdf:
        pdf.savefig(fig)
    """

    def __init__(self, filename, metadata=None, **rest):
        only("PdfPages", [k for k in rest if k != "keep_empty"])
        self._file, self._info, self._pages = filename, dict(metadata or {}), []

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def savefig(self, figure=None, *, style=None, transparent=None, facecolor=None, **rest):
        """Adds a figure as it is now, or the one in use."""
        only("savefig", [k for k in rest if k not in (*_IDLE, "dpi")])
        from .. import pyplot

        if figure is None:
            figure = pyplot.gcf()
        elif isinstance(figure, int):
            figure = pyplot.figure(figure)
        self._pages.append((figure._core.snapshot(), style, _background(transparent, facecolor)))

    def infodict(self):
        """What the file says of itself: a dict that can be changed until it is closed."""
        return self._info

    def get_pagecount(self):
        return len(self._pages)

    def close(self):
        """Writes the file. Without a page there is none."""
        pages, self._pages = self._pages, []
        if not pages:
            return
        data = _vizers.pdf(pages, _info(self._info))
        if isinstance(self._file, (str, os.PathLike)):
            pathlib.Path(self._file).write_bytes(data)
        else:
            self._file.write(data)
