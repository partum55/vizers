"""Scales, marks, dates and second axes: numbers against matplotlib."""

import datetime as dt
import importlib
import io
import math
import zoneinfo

import matplotlib
import numpy as np
import pytest

matplotlib.use("Agg")
import matplotlib.dates as their_dates
import matplotlib.pyplot as their_plt
import matplotlib.ticker as theirs

import vizers.pyplot as plt
from vizers import dates, ticker

X = np.linspace(1, 1000, 50)
ONE = [1, 10, 100]


@pytest.fixture(autouse=True)
def closed():
    yield
    plt.close("all")
    their_plt.close("all")


def on_both(draw):
    """What a function finds on a chart of each."""
    found = []
    for module in (plt, their_plt):
        _fig, ax = module.subplots()
        found.append(draw(ax))
    return found


# ------------------------------------------------------------------------------------------------------------------- scales

SCALES = {
    "log": (("log", {}), [0.001, 0.5, 1, 20, 3e7]),
    "log2": (("log", {"base": 2}), [0.25, 1, 8, 9]),
    "symlog": (("symlog", {"linthresh": 3, "linscale": 0.5}), [-1e4, -3, -1, 0, 2, 3, 50]),
    "asinh": (("asinh", {"linear_width": 2}), [-1e4, -3, 0, 2, 50]),
    "logit": (("logit", {}), [0.001, 0.5, 0.9, 0.9999]),
    "function": (("function", {"functions": (np.sqrt, np.square)}), [0, 1, 2, 100]),
}


@pytest.mark.parametrize("name", SCALES)
def test_a_scale_has_the_places_of_matplotlib(name):
    from vizers import _vizers
    from vizers._axis import _scale

    (kind, options), at = SCALES[name]
    spec, _ = _scale(kind, options)
    _fig, ax = their_plt.subplots()
    ax.set_xscale(kind, **options)
    there = lambda v: ax.xaxis.get_transform().transform(np.array(v, float))
    # A scale may differ by a factor and a shift: both are taken from the ends.
    straight = lambda v: (np.array(v) - v[0]) / (v[-1] - v[0])
    ours = _vizers.scaled(spec, [float(v) for v in at])
    np.testing.assert_allclose(straight(ours), straight(there(at)), atol=1e-12)
    np.testing.assert_allclose(_vizers.scaled(spec, ours, True), at, rtol=1e-9, atol=1e-9)


@pytest.mark.parametrize("scale", ["linear", "log", "symlog", "asinh"])
def test_limits_with_a_margin(scale):
    def draw(ax):
        ax.scatter(X, X * 3)
        ax.set_xscale(scale)
        ax.set_yscale(scale)
        ax.margins(0.05)
        return ax.get_xlim(), ax.get_ylim()

    np.testing.assert_allclose(*on_both(draw), rtol=1e-9)


def test_margins_and_ends():
    def draw(ax):
        ax.plot(X, X)
        ax.margins(0.2, 0)
        ends = [*ax.get_xlim(), *ax.get_ylim()]
        ax.invert_xaxis()
        ax.set_xbound(5, 50)
        ends += [*ax.get_xlim(), *ax.get_xbound()]
        ax.autoscale(axis="x", tight=True)
        ax.set_ylim(3, 7)
        ends += [*ax.get_ylim(), ax.get_autoscaley_on(), ax.xaxis_inverted()]
        return [float(v) for v in ends]

    np.testing.assert_allclose(*on_both(draw), rtol=1e-9)


def test_what_is_not_positive():
    for way in ("clip", "mask"):
        ax = plt.subplots()[1]
        ax.plot([1, 2, 3, 4], [1, -1, 10, 100])
        ax.set_yscale("log", nonpositive=way)
        ax.figure.savefig(io.BytesIO())
        assert ax.get_ylim()[0] > 0
    with pytest.raises(ValueError):
        ax.set_yscale("log", nonpositive="no")
    with pytest.raises(ValueError):
        ax.set_yscale("log", base=1)
    with pytest.raises(ValueError, match="no scale"):
        ax.set_yscale("logs")
    with pytest.raises(TypeError, match="bse"):
        ax.set_yscale("log", bse=2)


def test_bars_on_a_log_axis_begin_at_a_power():
    ax = plt.subplots()[1]
    ax.bar(["a", "b"], [0.02, 300])
    ax.set_yscale("log")
    low, high = ax.get_ylim()
    assert low == pytest.approx(0.01)
    assert high > 300


def test_errors_in_functions_are_raised():
    ax = plt.subplots()[1]
    ax.plot(X, X)
    ax.xaxis.set_major_formatter(lambda v, pos: 1 / 0)
    with pytest.raises(ZeroDivisionError):
        ax.figure.savefig(io.BytesIO())


# -------------------------------------------------------------------------------------------------------------------- marks

LOCATORS = [
    ("MultipleLocator", (0.25,), {}, [(0, 1), (-0.3, 2.1)]),
    ("MultipleLocator", (3,), {"offset": 1}, [(0, 20)]),
    ("LinearLocator", (5,), {}, [(0, 1), (-3, 11)]),
    ("FixedLocator", ([1, 2, 5],), {}, [(0, 6)]),
    ("LogLocator", (), {}, [(1, 1e5), (0.5, 2e3)]),
    ("LogLocator", (2,), {}, [(1, 64)]),
    ("LogLocator", (10, [1, 2, 5]), {}, [(1, 1e3)]),
    ("MaxNLocator", (4,), {}, [(0, 1), (0, 7.3), (-12, 31), (1e5, 3e5)]),
    ("MaxNLocator", (), {"nbins": 6, "steps": [1, 2, 5, 10]}, [(0, 1), (0, 73)]),
    ("MaxNLocator", (), {"nbins": 8, "integer": True}, [(0, 3), (0, 40)]),
]


@pytest.mark.parametrize("name, args, given, ends", LOCATORS)
def test_locators(name, args, given, ends):
    for lo, hi in ends:
        ours = list(getattr(ticker, name)(*args, **given).tick_values(lo, hi))
        # matplotlib may give marks beyond the ends, which are not drawn.
        found = getattr(theirs, name)(*args, **given).tick_values(lo, hi)
        inside = [v for v in found if lo - 1e-9 * abs(lo) <= v <= hi + 1e-9 * abs(hi)]
        np.testing.assert_allclose(ours, inside, atol=1e-12, err_msg=f"{name} {lo} {hi}")


FORMATTERS = [
    ("PercentFormatter", (), {"xmax": 1, "decimals": 1}, [0, 0.256, 1]),
    ("PercentFormatter", (50,), {"decimals": 0, "symbol": " %"}, [10, 25]),
    ("EngFormatter", ("Hz",), {}, [0, 1, 1500, 2.5e6, 3e-6, -0.02]),
    ("EngFormatter", (), {"places": 1, "sep": ""}, [999.96, 1234]),
    ("FormatStrFormatter", ("%.2f",), {}, [1, 2.345]),
    ("StrMethodFormatter", ("{x:,.0f} км",), {}, [1, 1234567]),
    ("LogFormatterExponent", (), {}, [1, 1000]),
]


@pytest.mark.parametrize("name, args, given, at", FORMATTERS)
def test_formatters(name, args, given, at):
    plain = lambda words: words.replace("\N{MICRO SIGN}", "\N{GREEK SMALL LETTER MU}")
    ours, other = getattr(ticker, name)(*args, **given), getattr(theirs, name)(*args, **given)
    other.axis = type("", (), {"get_view_interval": lambda s: (1, 1e9), "get_data_interval": lambda s: (1, 1e9)})()
    assert [plain(ours(v, i)) for i, v in enumerate(at)] == [plain(other(v, i)) for i, v in enumerate(at)]


def test_log_marks_are_where_matplotlib_has_them():
    def draw(ax):
        ax.loglog([1, 1e5], [1, 1e3])
        return ax.get_xticks(), ax.get_xlim()

    (ours, _), (other, (lo, hi)) = on_both(draw)
    np.testing.assert_allclose(ours, [v for v in other if lo <= v <= hi])


def test_helpers_of_matplotlib_work_too():
    ax = plt.subplots()[1]
    ax.plot([0, 1], [0, 1])
    ax.set_xlim(0, 1)
    ax.xaxis.set_major_locator(theirs.MultipleLocator(0.5))
    ax.xaxis.set_major_formatter(theirs.PercentFormatter(1))
    assert [label.get_text() for label in ax.get_xticklabels()] == ["0%", "50%", "100%"]

    class Own(ticker.Locator):
        def tick_values(self, lo, hi):
            return [lo, hi]

    ax.xaxis.set_major_locator(Own())
    assert list(ax.get_xticks()) == [0, 1]


def test_small_marks():
    ax = plt.subplots()[1]
    ax.plot(range(11))
    ax.set_xlim(0, 10)
    ax.set_xticks([0, 5, 10])
    assert len(ax.get_xticks(minor=True)) == 0
    ax.minorticks_on()
    assert list(ax.get_xticks(minor=True)) == [1, 2, 3, 4, 6, 7, 8, 9]
    ax.xaxis.set_minor_locator(ticker.MultipleLocator(2.5))
    assert list(ax.get_xticks(minor=True)) == [2.5, 7.5]
    ax.minorticks_off()
    assert len(ax.get_xticks(minor=True)) == 0


def test_formats_of_numbers():
    ax = plt.subplots()[1]
    ax.plot([0, 2e9], [0, 1])
    ax.set_xticks([0, 1e9, 2e9])
    words = lambda: [label.get_text() for label in ax.get_xticklabels()]
    assert "10" in words()[1]
    ax.ticklabel_format(style="plain", axis="x")
    assert words()[1].replace("\u202f", "") == "1000000000"
    ax.ticklabel_format(style="sci", axis="x", scilimits=(0, 0))
    assert words()[2] == "2×10⁹"
    ax.locator_params(axis="y", nbins=3)
    assert list(ax.get_yticks()) == [0, 0.5, 1]


# -------------------------------------------------------------------------------------------------------------------- dates

MOMENTS = {
    "datetime": [dt.datetime(2026, 3, 1, 12), dt.datetime(2026, 3, 2, 6, 30)],
    "date": [dt.date(1969, 12, 31), dt.date(2026, 3, 2)],
    "datetime64": np.array(["2026-03-01T12", "2026-03-02T06:30"], "datetime64[ns]"),
    "a zone": [dt.datetime(2026, 7, 1, tzinfo=zoneinfo.ZoneInfo("Europe/Kyiv"))] * 2,
}


@pytest.mark.parametrize("name", MOMENTS)
def test_dates_are_the_days_of_matplotlib(name):
    ours = [float(v) for v in dates.date2num(MOMENTS[name])]
    np.testing.assert_allclose(ours, their_dates.date2num(MOMENTS[name]), rtol=0, atol=1e-9)


def test_dates_come_from_everywhere():
    pd = pytest.importorskip("pandas")
    nm = importlib.import_module("numers")
    day = 20454.0  # the first of January 2026
    for data in (
        [dt.date(2026, 1, 1), None],
        [dt.datetime(2026, 1, 1), pd.NaT],
        pd.to_datetime(["2026-01-01", None]),
        pd.Series(pd.to_datetime(["2026-01-01", None])),
        pd.Series([dt.date(2026, 1, 1), None]),
        nm.array(["2026-01-01", "NaT"], dtype="datetime64[D]"),
        [np.datetime64("2026-01-01"), np.datetime64("NaT")],
    ):
        ax = plt.subplots()[1]
        (line,) = ax.plot(data, [1, 2])
        first, second = line.get_xdata()
        assert first == day and math.isnan(second), type(data)
        assert ax.figure._core.axis_kind(0, 0) == ("linear", True)
    ax = plt.subplots()[1]
    (line,) = ax.plot(pd.period_range("2026-01", periods=2, freq="M"), [1, 2])
    assert list(line.get_xdata()) == [day, day + 31]


def test_a_time_zone():
    kyiv = zoneinfo.ZoneInfo("Europe/Kyiv")
    ax = plt.subplots()[1]
    # Clocks go an hour on in the night of the 29th of March.
    ax.plot([dt.datetime(2026, 3, 28, tzinfo=kyiv), dt.datetime(2026, 3, 31, tzinfo=kyiv)], [1, 2])
    ax.xaxis.set_major_locator(dates.DayLocator(tz=kyiv))
    ax.xaxis.set_major_formatter(dates.DateFormatter("%d %H:%M"))
    assert [label.get_text() for label in ax.get_xticklabels()] == ["28 00:00", "29 00:00", "30 00:00", "31 00:00"]
    ends = [dt.datetime(2026, 3, 20, tzinfo=kyiv), dt.datetime(2026, 4, 5, tzinfo=kyiv)]
    found = their_dates.DayLocator(tz=kyiv).tick_values(*ends)
    np.testing.assert_allclose(dates.DayLocator(tz=kyiv).tick_values(*ends), found, atol=1e-9)


DATE_LOCATORS = [
    ("YearLocator", {}, (dt.datetime(2019, 5, 1), dt.datetime(2026, 2, 1))),
    ("YearLocator", {"base": 5, "month": 7, "day": 4}, (dt.datetime(1988, 1, 1), dt.datetime(2026, 2, 1))),
    ("MonthLocator", {}, (dt.datetime(2025, 11, 5), dt.datetime(2026, 4, 1))),
    ("MonthLocator", {"bymonth": [1, 7], "bymonthday": 15}, (dt.datetime(2020, 1, 1), dt.datetime(2023, 1, 1))),
    ("WeekdayLocator", {"byweekday": [0, 4]}, (dt.datetime(2026, 1, 1), dt.datetime(2026, 2, 1))),
    ("DayLocator", {"bymonthday": [1, 15]}, (dt.datetime(2026, 1, 1), dt.datetime(2026, 4, 20))),
    ("HourLocator", {"byhour": range(0, 24, 6)}, (dt.datetime(2026, 1, 1), dt.datetime(2026, 1, 3, 5))),
    ("MinuteLocator", {"byminute": [0, 30]}, (dt.datetime(2026, 1, 1), dt.datetime(2026, 1, 1, 5, 10))),
]


@pytest.mark.parametrize("name, given, ends", DATE_LOCATORS)
def test_marks_by_the_calendar(name, given, ends):
    lo, hi = (their_dates.date2num(v) for v in ends)
    found = getattr(their_dates, name)(**given).tick_values(*ends)
    found = [v for v in found if lo - 1e-9 <= v <= hi + 1e-9]
    np.testing.assert_allclose(getattr(dates, name)(**given).tick_values(*ends), found, atol=1e-9)


def test_formats_of_dates():
    for text in ("%d.%m.%Y", "%b %y", "%A, %d %B", "%H:%M:%S", "%j %%"):
        for day in (0.0, 20513.52, 11016.999):
            assert dates.DateFormatter(text)(day) == their_dates.DateFormatter(text)(day)


def test_words_of_dates():
    def words(start, days, language="en"):
        dates.set_language(language)
        try:
            ax = plt.subplots()[1]
            ax.plot([start, start + dt.timedelta(days=days)], [0, 1])
            return [label.get_text() for label in ax.get_xticklabels()]
        finally:
            dates.set_language(None)

    months = words(dt.date(2025, 10, 1), 240)
    assert months[0] == "Oct\n2025" and "Jan\n2026" in months and "Nov" in months
    assert words(dt.date(2026, 1, 1), 200, "uk")[0] == "січ\n2026"
    assert words(dt.datetime(2026, 3, 1), 0.5)[0] == "00:00\nMar 1"
    with pytest.raises(ValueError):
        dates.set_language("xx")


def test_numbers_as_dates():
    ax = plt.subplots()[1]
    ax.plot([20454, 20500], [1, 2])
    ax.xaxis_date()
    assert ax.get_xticklabels()[0].get_text().endswith("2026")
    assert dates.num2date(20454.5) == dt.datetime(2026, 1, 1, 12, tzinfo=dt.UTC)
    assert len(dates.drange(dt.date(2026, 1, 1), dt.date(2026, 1, 3), dt.timedelta(hours=6))) == 8


@pytest.mark.parametrize(
    "draw",
    [
        lambda ax, d: ax.scatter(d, range(5)),
        lambda ax, d: ax.bar(d, range(5), width=dt.timedelta(hours=8)),
        lambda ax, d: ax.errorbar(d, range(5), yerr=1),
        lambda ax, d: ax.fill_between(d, range(5), 1),
        lambda ax, d: ax.stackplot(d, range(5)),
        lambda ax, d: ax.stem(d, range(5)),
        lambda ax, d: ax.step(d, range(5)),
        lambda ax, d: ax.hist(d),
        lambda ax, d: ax.pcolormesh(d, range(5), np.eye(5)),
        lambda ax, d: ax.contourf(d, range(5), np.eye(5)),
        lambda ax, d: ax.boxplot([range(5)] * 5, positions=d),
        lambda ax, d: ax.quiver(d, range(5), range(5), range(5)),
        lambda ax, d: ax.hist([d, d], histtype="step"),
        lambda ax, d: ax.hist2d(d, range(5)),
        lambda ax, d: ax.hexbin(d, range(5)),
        lambda ax, d: ax.stairs(range(4), d, fill=True),
        lambda ax, d: ax.eventplot([d, d[:3]]),
        lambda ax, d: ax.ecdf(d),
        lambda ax, d: ax.scatter(d, range(5), c=range(5)),
        lambda ax, d: ax.pcolormesh(d, range(5), np.eye(5), shading="gouraud"),
        lambda ax, d: ax.contour(d, range(5), np.eye(5), 3),
        lambda ax, d: ax.barbs(d, range(5), range(5), range(5)),
        lambda ax, d: ax.tricontourf(d, [0, 2, 0, 2, 0], range(5)),
        lambda ax, d: ax.tripcolor(d, [0, 2, 0, 2, 0], range(5)),
        lambda ax, d: ax.triplot(d, [0, 2, 0, 2, 0]),
    ],
)
def test_every_kind_of_chart_takes_dates(draw):
    ax = plt.subplots()[1]
    draw(ax, [dt.date(2026, 1, 1) + dt.timedelta(days=i) for i in range(5)])
    assert ax.figure._core.axis_kind(0, 0)[1]
    assert 20450 < ax.get_xlim()[0] < ax.get_xlim()[1] < 20462


# --------------------------------------------------------------------------------------------------------------- second axes


def test_twins():
    fig, ax = plt.subplots()
    ax.plot(X, X)
    twin = ax.twinx()
    (_line,) = twin.plot(X * 2, X**2)
    assert ax.get_xlim() == twin.get_xlim()
    ax.set_zorder(twin.get_zorder() + 1)
    assert ax.get_zorder() == 1
    assert ax.get_xaxis() is ax.xaxis
    assert ax.get_xlim()[1] >= 2000
    assert ax.get_ylim()[1] < twin.get_ylim()[1]
    ax.set_xlim(0, 5)
    assert twin.get_xlim() == (0, 5)
    twin.set_yscale("log")
    assert (ax.get_yscale(), twin.get_yscale()) == ("linear", "log")
    ax.set_xscale("log")
    assert twin.get_xscale() == "log"
    assert ax.get_position() == twin.get_position()
    fig.savefig(io.BytesIO())
    with pytest.raises(ValueError):
        plt.figure().add_subplot(projection="3d").twinx()


def test_other_units():
    _fig, ax = plt.subplots()
    ax.plot([0, 100], [0, 1])
    ax.set_xlim(0, 100)
    second = ax.secondary_xaxis("top", functions=(lambda c: c * 1.8 + 32, lambda f: (f - 32) / 1.8))
    assert second.get_xlim() == pytest.approx((32, 212))
    ax.set_xlim(100, 200)
    assert second.get_xlim() == pytest.approx((212, 392))


def test_sides_and_lines():
    fig, ax = plt.subplots()
    ax.plot(X, X)
    before = ax.get_position()
    ax.yaxis.tick_right()
    ax.yaxis.set_label_position("right")
    assert ax.get_position().x0 < before.x0
    ax.spines[:].set_visible(True)
    ax.spines["top"].set(color="red", linewidth=2)
    assert list(ax.spines) == ["left", "right", "bottom", "top"]
    with pytest.raises(KeyError):
        ax.spines["middle"]
    with pytest.raises(ValueError):
        ax.spines["left"].set_position(("nowhere", 1))
    fig.savefig(io.BytesIO())


def test_shared_axes():
    _fig, (a, b) = plt.subplots(1, 2)
    a.plot([0, 10], [0, 1])
    b.plot([0, 50], [0, 1])
    b.sharex(a)
    b.set_xscale("symlog")
    assert a.get_xlim() == b.get_xlim()
    assert a.get_xscale() == "symlog"


# --------------------------------------------------------------------------------------------------------------------- polar


def test_polar():
    fig, ax = plt.subplots(subplot_kw={"projection": "polar"})
    ax.plot(np.linspace(0, 6, 50), X)
    assert ax.get_xlim() == pytest.approx((0, 2 * math.pi))
    assert ax.get_ylim()[0] == 0
    assert [label.get_text() for label in ax.get_xticklabels()][:3] == ["0°", "45°", "90°"]
    ax.set_thetamin(0)
    ax.set_thetamax(90)
    assert (ax.get_thetamin(), ax.get_thetamax()) == pytest.approx((0, 90))
    ax.set_rlim(10, 2000)
    assert (ax.get_rmin(), ax.get_rmax()) == (10, 2000)
    ax.set_theta_zero_location("N")
    assert ax.get_theta_offset() == pytest.approx(math.pi / 2)
    ax.set_rscale("log")
    fig.savefig(io.BytesIO())
    with pytest.raises(ValueError):
        ax.set_theta_zero_location("up")
    with pytest.raises(ValueError):
        ax.set_rgrids([0, 1])


@pytest.mark.parametrize("style", ["simple", "dark", "mono", "minimal"])
@pytest.mark.parametrize("kind", ["log", "dates", "polar", "twin"])
def test_every_style_draws_them(style, kind):
    fig, ax = plt.subplots(style=style, subplot_kw={"projection": "polar"} if kind == "polar" else {})
    at = np.datetime64("2026-01-01") + np.arange(50) if kind == "dates" else X
    ax.plot(at, X, label="a")
    ax.bar(at, X, label="b")
    if kind == "log":
        ax.set_xscale("log")
        ax.set_yscale("log")
    if kind == "twin":
        ax.twinx().plot(X, X**2)
    ax.legend()
    for name in ("png", "svg", "pdf"):
        fig.savefig(out := io.BytesIO(), format=name)
        assert len(out.getvalue()) > 1000


def test_a_film_on_these_axes():
    from vizers.animation import Transition

    def state(top):
        fig, ax = plt.subplots()
        ax.plot([dt.date(2026, 1, 1), dt.date(2026, 2, 1)], [1, top])
        ax.set_yscale("log")
        return fig

    out = io.BytesIO()
    out.name = "a.gif"
    Transition(state(10), state(1000), seconds=0.2, hold=0.1, fps=10).save(out)
    assert out.getvalue().startswith(b"GIF8")


def test_marks_stand_at_dates():
    day = dt.date(2026, 3, 1)
    draws = {
        "a line": lambda ax: ax.axvline(day),
        "a band": lambda ax: ax.axvspan(day, dt.date(2026, 3, 9)),
        "words": lambda ax: ax.text(day, 1, "a"),
        "a note": lambda ax: ax.annotate("a", (day, 1), xytext=(dt.date(2026, 3, 9), 2)),
        "lines up": lambda ax: ax.vlines([day], 0, 1),
        "a line across": lambda ax: ax.hlines(1, day, dt.date(2026, 3, 9)),
        "pieces": lambda ax: ax.broken_barh([(day, dt.timedelta(3))], (0, 1)),
    }
    for name, draw in draws.items():
        _, ax = plt.subplots()
        draw(ax)
        ax.set_xlim(dt.date(2026, 2, 20), dt.date(2026, 3, 20))
        words = [t.get_text() for t in ax.get_xticklabels()]
        assert any("Mar" in w for w in words), name
        ax.figure.savefig(io.BytesIO(), format="svg")


def test_guides_go_around_a_circle():
    _, ax = plt.subplots(subplot_kw={"projection": "polar"})
    ax.plot([0, 3], [1, 2])
    ax.axhline(1.5, color="#123456")
    ax.axvspan(0.5, 1, color="#654321")
    out = io.BytesIO()
    ax.figure.savefig(out, format="svg")
    shapes = [p for p in out.getvalue().decode().split("<") if "#123456" in p or "#654321" in p]
    assert len(shapes) == 2 and all(" C" in s or "C" in s.split('d="')[1] for s in shapes)


def test_charts_with_one_axis_have_its_ends_together():
    _fig, (a, b, c) = plt.subplots(1, 3, sharex=True)
    for ax in (a, b, c):
        ax.imshow([[1, 2, 3]])
    b.set_xlim(2, 0)
    assert [ax.get_xlim() for ax in (a, b, c)] == [(2, 0)] * 3
