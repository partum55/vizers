"""Words as things of their own, with the names of `matplotlib.text`: `ax.add_artist(Text(1, 2, "here"))`."""

from ._text import Annotation, OffsetFrom, Text
from .textpath import TextPath

__all__ = ["Annotation", "OffsetFrom", "Text", "TextPath"]
