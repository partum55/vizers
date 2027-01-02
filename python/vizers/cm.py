"""Colour maps, and numbers as colours without a chart."""

from .colors import Normalize, colormaps, get_cmap, named_norm


class ScalarMappable:
    """A norm and a map that a colour bar can show though nothing is drawn by them: `colorbar(ScalarMappable(norm, cmap), ax=ax)`."""

    def __init__(self, norm=None, cmap=None):
        self.norm = norm if isinstance(norm, Normalize) or norm is None else named_norm(norm)
        self.cmap = None if cmap is None else get_cmap(cmap)
        self._numbers = self._bar = None

    @property
    def colorbar(self):
        """The last colour bar that was made for it."""
        return self._bar

    def set_array(self, A):
        """Numbers that decide the ends of a norm which has none."""
        self._numbers = A
        if A is not None and len(A):
            self.norm = self.norm or Normalize()
            self.norm.autoscale_None(A)

    def get_array(self):
        return self._numbers

    def set_clim(self, vmin=None, vmax=None):
        self.norm = self.norm or Normalize()
        self.norm.vmin = self.norm.vmin if vmin is None else vmin
        self.norm.vmax = self.norm.vmax if vmax is None else vmax

    def get_clim(self):
        return (None, None) if self.norm is None else (self.norm.vmin, self.norm.vmax)

    def set_cmap(self, cmap):
        self.cmap = get_cmap(cmap)

    def get_cmap(self):
        return self.cmap

    def set_norm(self, norm):
        self.norm = norm

    def to_rgba(self, x, alpha=None):
        """The colours of numbers, each as red, green, blue and alpha from 0 to 1."""
        norm = self.norm or Normalize()
        found = (self.cmap or get_cmap("viridis"))(norm(x))
        if alpha is None:
            return found
        return (*found[:3], alpha) if isinstance(found, tuple) else [(*map(float, c[:3]), alpha) for c in found]


def __getattr__(name):
    """`cm.viridis` is the map of this name."""
    return getattr(colormaps, name)


__all__ = ["ScalarMappable", "get_cmap"]
