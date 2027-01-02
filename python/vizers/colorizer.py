"""A norm and a map that several artists share, with matplotlib's names: `ax.imshow(data, colorizer=Colorizer("magma"))`."""

import weakref

from .colors import Normalize, get_cmap, named_norm

__all__ = ["Colorizer"]


class Colorizer:
    """What makes colours of numbers. What is drawn with it follows each change of it."""

    def __init__(self, cmap=None, norm=None):
        self._users = weakref.WeakSet()
        self._cmap = None if cmap is None else get_cmap(cmap)
        self._norm = named_norm(norm) if isinstance(norm, str) else norm or Normalize()

    @property
    def cmap(self):
        return get_cmap(self._cmap)

    @cmap.setter
    def cmap(self, cmap):
        self._cmap = get_cmap(cmap)
        for artist in self._users:
            artist.set(cmap=self._cmap)

    @property
    def norm(self):
        return self._norm

    @norm.setter
    def norm(self, norm):
        self._norm = named_norm(norm) if isinstance(norm, str) else norm or Normalize()
        for artist in self._users:
            artist.set(norm=self._norm)

    @property
    def vmin(self):
        return self._norm.vmin

    @vmin.setter
    def vmin(self, vmin):
        self._norm.vmin = vmin

    @property
    def vmax(self):
        return self._norm.vmax

    @vmax.setter
    def vmax(self, vmax):
        self._norm.vmax = vmax

    @property
    def clip(self):
        return self._norm.clip

    @clip.setter
    def clip(self, clip):
        self._norm.clip = clip

    def get_clim(self):
        return self._norm.vmin, self._norm.vmax

    def set_clim(self, vmin=None, vmax=None):
        """Both ends of the numbers, as two arguments or as one pair. What is `None` stays."""
        if vmax is None and hasattr(vmin, "__len__"):
            vmin, vmax = vmin
        self._norm._change(**{name: v for name, v in (("vmin", vmin), ("vmax", vmax)) if v is not None})

    def autoscale(self, A):
        """Takes both ends from numbers."""
        self._norm.autoscale(A)

    def autoscale_None(self, A):
        """Takes the ends that are open from numbers."""
        self._norm.autoscale_None(A)

    def to_rgba(self, x, alpha=None, bytes=False, norm=True):
        """The colours of numbers, each as red, green, blue and alpha."""
        return self.cmap(self._norm(x) if norm else x, alpha, bytes)
