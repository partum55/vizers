"""Places and words for angles: degrees, minutes and seconds, or hours of 15 degrees."""

from .. import _vizers
from .._data import numbers
from .grid_finder import _ALL, ExtremeFinderSimple

__all__ = [
    "ExtremeFinderCycle", "FormatterDMS", "FormatterHMS", "LocatorD", "LocatorDM", "LocatorDMS", "LocatorH", "LocatorHM",
    "LocatorHMS", "select_step", "select_step24", "select_step360",
]  # fmt: skip


class LocatorBase:
    """About `nbins` steps of round parts of an angle."""

    _hours, _least = False, 3600

    def __init__(self, nbins, include_last=True):
        self.nbins, self._include_last = nbins, include_last

    def set_params(self, nbins=None):
        if nbins is not None:
            self.nbins = int(nbins)

    def _find(self):
        return "angles", int(self.nbins), self._hours, float(self._least), bool(self._include_last)

    def __call__(self, v1, v2):
        marks, factor = _vizers.angle_marks(*sorted((float(v1), float(v2))), *self._find()[1:])
        return numbers(marks), len(marks), factor


def _locator(name, hours, least, doc):
    return type(name, (LocatorBase,), {"_hours": hours, "_least": least, "__doc__": doc})


LocatorDMS = _locator("LocatorDMS", False, 3600, "Degrees, minutes, seconds and parts of them.")
LocatorDM = _locator("LocatorDM", False, 60, "Degrees, minutes and parts of them.")
LocatorD = _locator("LocatorD", False, 1, "Degrees and parts of them.")
LocatorHMS = _locator("LocatorHMS", True, 3600, "Hours of 15 degrees, their minutes, seconds and parts of them.")
LocatorHM = _locator("LocatorHM", True, 60, "Hours of 15 degrees, their minutes and parts of them.")
LocatorH = _locator("LocatorH", True, 1, "Hours of 15 degrees and parts of them.")


def select_step(v1, v2, nv, hour=False, include_last=True, threshold_factor=3600.0):
    """The places from `v1` to `v2` in about `nv` steps, how many they are, and the factor that they are times too large."""
    unit = 15 if hour else 1
    ends = sorted((float(v1) * unit, float(v2) * unit))
    marks, factor = _vizers.angle_marks(*ends, int(nv), bool(hour), float(threshold_factor), bool(include_last))
    return numbers(marks) / unit, len(marks), factor


def select_step24(v1, v2, nv, include_last=True, threshold_factor=3600):
    levels, n, factor = select_step(v1 / 15, v2 / 15, nv, True, include_last, threshold_factor)
    return levels * 15, n, factor


def select_step360(v1, v2, nv, include_last=True, threshold_factor=3600):
    return select_step(v1, v2, nv, False, include_last, threshold_factor)


class FormatterDMS:
    """Writes degrees, minutes and seconds."""

    _write = "degrees"

    def __call__(self, direction, factor, values):
        """The words for these places."""
        return _vizers.angle_words(float(factor), numbers(values), self._write == "hours")


class FormatterHMS(FormatterDMS):
    """Writes hours, minutes and seconds."""

    _write = "hours"


class ExtremeFinderCycle(ExtremeFinderSimple):
    """The same for coordinates that begin again, such as angles after 360 degrees, or that end somewhere."""

    def __init__(self, nx, ny, lon_cycle=360.0, lat_cycle=None, lon_minmax=None, lat_minmax=(-90, 90)):
        super().__init__(nx, ny)
        ends = lambda pair: _ALL if pair is None else tuple(float(v) for v in pair)
        self.lon_cycle, self.lat_cycle = lon_cycle, lat_cycle
        self.lon_minmax, self.lat_minmax = lon_minmax, lat_minmax
        self._cycles = tuple(None if not c else float(c) for c in (lon_cycle, lat_cycle))
        self._bounds = ends(lon_minmax), ends(lat_minmax)
