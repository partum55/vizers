"""Dates and times as the core has them: days since the start of 1970 in UTC."""

import datetime as dt
import functools
import locale
import math
import zoneinfo

import numers as nm

from . import _vizers

_EPOCH = dt.datetime(1970, 1, 1)
_MICROS = 86_400e6
_language = None


def set_language(name):
    """The language of the months on axes: `"en"`, `"uk"`, or `None` for that of the computer if vizers knows it."""
    global _language
    if name is not None:
        _vizers.check_language(name)
    _language = name


def get_language():
    if _language is not None:
        return _language
    return "uk" if (locale.getlocale(locale.LC_TIME)[0] or "").lower().startswith(("uk", "ukr")) else "en"


@functools.lru_cache(maxsize=64)
def shifts(tz):
    """From when on, in days, clocks of a time zone are how many hours ahead of UTC."""
    if tz is None:
        return ()
    hours = lambda days: tz.utcoffset(_ZERO(days, tz)).total_seconds() / 3600
    if isinstance(tz, dt.timezone):
        return ((-math.inf, tz.utcoffset(None).total_seconds() / 3600),)
    found = [(-math.inf, hours(-25567.0))]  # from 1900 to 2100, a look a month
    day = -25567.0
    while day < 47482:
        after = day + 28
        if hours(after) != found[-1][1]:
            low, high = day, after
            while high - low > 0.4 / 86400:
                middle = (low + high) / 2
                low, high = (middle, high) if hours(middle) == found[-1][1] else (low, middle)
            found.append((round(high * 86400) / 86400, hours(after)))
        day = after
    return tuple(found)


def _ZERO(days, tz):
    return (_EPOCH + dt.timedelta(days=days)).replace(tzinfo=dt.UTC).astimezone(tz)


def zone(tz):
    """A time zone by its name, by its hours such as "+02:00", or as it is."""
    if not isinstance(tz, str):
        return tz
    return dt.datetime.strptime(tz, "%z").tzinfo if tz[:1] in ("+", "-") else zoneinfo.ZoneInfo(tz)


class Dates:
    """Moments as an array of days, with the time zone that they were given in."""

    def __init__(self, days, tz=None):
        self._days, self.tz = nm.ascontiguousarray(nm.asarray(days, dtype=nm.float64)), tz

    @property
    def _calendar(self):
        """What the core shows them by."""
        return list(shifts(self.tz)), get_language()

    shape = property(lambda self: self._days.shape)
    ndim = property(lambda self: self._days.ndim)
    size = property(lambda self: self._days.size)
    dtype = property(lambda self: self._days.dtype)
    T = property(lambda self: Dates(self._days.T, self.tz))

    def __buffer__(self, flags):
        return memoryview(self._days)

    def __len__(self):
        return len(self._days)

    def __iter__(self):
        return iter(self._days)

    def __getitem__(self, key):
        found = self._days[key]
        return Dates(found, self.tz) if getattr(found, "shape", ()) else float(found)

    def reshape(self, *shape):
        return Dates(self._days.reshape(*shape), self.tz)

    def tolist(self):
        return self._days.tolist()


def _is_missing(moment):
    """`None`, a gap in numbers, or the NaT of pandas, which is a datetime without a year."""
    return math.isnan(getattr(moment, "year", math.nan))


def one(moment):
    """A date, a time or a moment of pandas as days."""
    if isinstance(moment, dt.datetime):
        if _is_missing(moment):
            return math.nan
        if moment.tzinfo is not None:
            moment = moment.astimezone(dt.UTC).replace(tzinfo=None)
        since = moment - _EPOCH
        return since.days + (since.seconds + since.microseconds * 1e-6) / 86400
    return float(moment.toordinal() - 719163)


def is_date(value):
    return isinstance(value, (dt.date, dt.datetime))


def is_length(value):
    return isinstance(value, dt.timedelta)


def from_list(data):
    """A list of dates, of which some may be missing."""
    tz = next((v.tzinfo for v in data if getattr(v, "tzinfo", None) is not None), None)
    return Dates([math.nan if _is_missing(v) else one(v) for v in data], tz)


def from_array(data):
    """An array of datetime64 or timedelta64, or a column of pandas with moments."""
    tz = getattr(data.dtype, "tz", None)
    kind = data.dtype.kind
    if type(data).__module__.startswith("pandas"):
        data = data.to_numpy(f"{'datetime64' if kind == 'M' else 'timedelta64'}[us]")
    micros = data.astype(f"{'datetime64' if kind == 'M' else 'timedelta64'}[us]").astype("int64")
    # The least number of 64 bits stands for no date.
    days = nm.asarray(micros, dtype=nm.float64)
    days = nm.where(days < -9.2e18, math.nan, days) / _MICROS
    return Dates(days, tz) if kind == "M" else days


def moment(days, tz=None):
    """Days as a datetime of Python, to the microsecond."""
    whole = math.floor(days)
    micros = round((days - whole) * _MICROS)
    utc = (_EPOCH + dt.timedelta(days=whole, microseconds=micros)).replace(tzinfo=dt.UTC)
    return utc if tz is None else utc.astimezone(tz)
