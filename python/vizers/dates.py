"""Dates on axes, by the names of `matplotlib.dates`.

`plot` and the others take dates as they are: `datetime`, `date`, `datetime64` of NumPy or numers, and columns of pandas. This
module is for marks and words of your own. In the core a date is a number of days since 1970 in UTC.
"""

import datetime
import math

from . import _moments, _vizers
from . import ticker as _ticker
from ._data import many, number, numbers
from ._moments import get_language, set_language  # noqa: F401 - both are for people to call

MO, TU, WE, TH, FR, SA, SU = range(7)
MONDAY, TUESDAY, WEDNESDAY, THURSDAY, FRIDAY, SATURDAY, SUNDAY = range(7)
YEARLY, MONTHLY, WEEKLY, DAILY, HOURLY, MINUTELY, SECONDLY, MICROSECONDLY = range(8)
HOURS_PER_DAY, MIN_PER_HOUR, SEC_PER_MIN, MONTHS_PER_YEAR = 24.0, 60.0, 60.0, 12.0
DAYS_PER_WEEK, DAYS_PER_MONTH, DAYS_PER_YEAR = 7.0, 30.0, 365.0
SEC_PER_DAY, MUSECONDS_PER_DAY = 86400.0, 86400e6
UTC = datetime.UTC


def date2num(d):
    """Dates as days since 1970."""
    if many(d):
        return numbers(d)[:] if not isinstance(d, _moments.Dates) else d
    return number(d)


def num2date(x, tz=None):
    """Days since 1970 as moments in a time zone, in UTC unless given."""
    tz = _moments.zone(tz)
    return [_moments.moment(v, tz) for v in numbers(x).tolist()] if many(x) else _moments.moment(float(x), tz)


def num2timedelta(x):
    return [datetime.timedelta(days=v) for v in numbers(x).tolist()] if many(x) else datetime.timedelta(days=x)


def datestr2num(d, default=None):
    """Dates that are written as ISO 8601 has them, `2026-03-01 12:30`, as days."""
    if many(d):
        return numbers([datestr2num(v) for v in d])
    return number(datetime.datetime.fromisoformat(d))


def drange(dstart, dend, delta):
    """Days from one date to another, without the last, by steps."""
    first, step = number(dstart), number(delta)
    return numbers([first + i * step for i in range(max(math.ceil(round((number(dend) - first) / step, 9)), 0))])


def get_epoch():
    return "1970-01-01T00:00:00"


def set_epoch(epoch):
    if str(epoch).replace("T00:00:00", "") != "1970-01-01":
        raise NotImplementedError("vizers counts days from 1970: with 64 bits that is exact to a microsecond")


# ----------------------------------------------------------------------------------------------------------------- locators


def _list(value, usual=None):
    if value is None:
        return usual or []
    return [int(v) for v in value] if many(value) or isinstance(value, range) else [int(value)]


class DateLocator(_ticker.Locator):
    """Marks by the calendar."""

    _unit, _every, _only, _weekdays, _start = "day", 1, (), (), (1, 1)

    def __init__(self, tz=None):
        self.tz = _moments.zone(tz)

    def set_tzinfo(self, tz):
        self.tz = _moments.zone(tz)

    def _spec(self):
        return ("dates", self._unit, int(self._every), list(self._only), list(self._weekdays), self._start)

    def tick_values(self, vmin, vmax):
        found = _vizers.tick_values(self._spec(), number(vmin), number(vmax), list(_moments.shifts(self.tz)))
        return numbers(found)


class AutoDateLocator(DateLocator):
    """Years, months, days or hours, as many as have room."""

    def __init__(self, tz=None, minticks=5, maxticks=None, interval_multiples=True):
        super().__init__(tz)

    def _spec(self):
        return ("auto",)


class YearLocator(DateLocator):
    def __init__(self, base=1, month=1, day=1, tz=None):
        super().__init__(tz)
        self._unit, self._every, self._start = "year", int(base), (int(month), int(day))


class MonthLocator(DateLocator):
    def __init__(self, bymonth=None, bymonthday=1, interval=1, tz=None):
        super().__init__(tz)
        days = _list(bymonthday)
        if len(days) != 1 or days[0] < 1:
            raise NotImplementedError("vizers marks months at one day: for several take DayLocator")
        self._unit, self._every, self._only, self._start = "month", interval, _list(bymonth), (1, days[0])


class WeekdayLocator(DateLocator):
    def __init__(self, byweekday=1, interval=1, tz=None):
        super().__init__(tz)
        self._every, self._weekdays = interval, _list(byweekday)


class DayLocator(DateLocator):
    def __init__(self, bymonthday=None, interval=1, tz=None):
        super().__init__(tz)
        self._every, self._only = interval, _list(bymonthday)


class HourLocator(DateLocator):
    def __init__(self, byhour=None, interval=1, tz=None):
        super().__init__(tz)
        self._unit, self._every, self._only = "hour", interval, _list(byhour)


class MinuteLocator(DateLocator):
    def __init__(self, byminute=None, interval=1, tz=None):
        super().__init__(tz)
        self._unit, self._every, self._only = "minute", interval, _list(byminute)


class SecondLocator(DateLocator):
    def __init__(self, bysecond=None, interval=1, tz=None):
        super().__init__(tz)
        self._unit, self._every, self._only = "second", interval, _list(bysecond)


class MicrosecondLocator(DateLocator):
    def __init__(self, interval=1, tz=None):
        super().__init__(tz)
        self._unit, self._every = "micro", interval


# --------------------------------------------------------------------------------------------------------------------- words


class DateFormatter(_ticker.Formatter):
    """Dates by a format of `strftime`: `"%d.%m"`."""

    def __init__(self, fmt, tz=None, *, usetex=None):
        self.fmt, self.tz = fmt, _moments.zone(tz)

    def _spec(self):
        return ("date", self.fmt)

    def set_tzinfo(self, tz):
        self.tz = _moments.zone(tz)

    def format_ticks(self, values):
        dates = list(_moments.shifts(self.tz)), get_language()
        return _vizers.written(self._spec(), numbers(values), None, dates)

    def __call__(self, x, pos=0):
        return self.format_ticks([x])[0]


class AutoDateFormatter(DateFormatter):
    """What an axis of dates writes by itself: the small unit at each mark, and the large one under it where it changes."""

    def __init__(self, locator=None, tz=None, defaultfmt="%Y-%m-%d", **_):
        super().__init__(defaultfmt, tz)

    def _spec(self):
        return ("auto",)


class ConciseDateFormatter(AutoDateFormatter):
    """The same: dates are always written short."""


__all__ = [n for n in globals() if n[0] != "_" and n not in ("datetime", "math", "many", "number", "numbers")]
