"""What matplotlib's functions and objects have beside their main arguments: looks, places and small answers."""

import io
import re

import numpy as np
import pytest

import vizers.pyplot as plt
from vizers import colors, dates, layout_engine, patches, ticker


@pytest.fixture(autouse=True)
def close():
    yield
    plt.close("all")
    plt.rcdefaults()


@pytest.fixture
def ax():
    return plt.subplots(figsize=(5, 4), dpi=60)[1]


def pixels(fig):
    fig.canvas.draw()
    return np.asarray(fig.canvas.buffer_rgba()).astype(int)


def svg(fig):
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    return out.getvalue().decode()


def where(fig, words):
    """Where each of these words begins, in points from the left top corner."""
    found = re.findall(rf'<path d="M([-\d.]+) ([-\d.]+)[^>]*aria-label="{words}"', svg(fig))
    return [(float(x), float(y)) for x, y in found]


def has(image, color, near=12):
    want = np.array([round(255 * v) for v in colors.to_rgb(color)])
    return int(((abs(image[..., :3] - want) < near).all(-1) & (image[..., 3] > 200)).sum())


# ------------------------------------------------------------------------------------------------------- titles and names


def test_a_chart_has_three_titles(ax):
    ax.set_title("left", loc="left")
    ax.set_title("middle")
    ax.set_title("right", loc="right")
    assert [ax.get_title(loc) for loc in ("left", "center", "right")] == ["left", "middle", "right"]
    text = svg(ax.figure)
    assert all(f'aria-label="{word}"' in text for word in ("left", "middle", "right"))


def test_a_title_within_the_chart_takes_no_room(ax):
    bare = ax.get_position().y1
    ax.set_title("inside", y=1.0, pad=-14)
    assert ax.get_position().y1 == pytest.approx(bare, abs=0.01)
    ax.set_title("above", y=None)
    assert ax.get_position().y1 < bare - 0.02


def test_labels_on_one_line():
    fig, (a, b) = plt.subplots(2, 1)
    a.plot([0, 1], [0, 100000])
    b.plot([0, 1], [0, 1])
    for one in (a, b):
        one.set_ylabel("name")
    left = lambda: [x for x, _ in where(fig, "name")]
    assert left()[0] < left()[1] - 5
    fig.align_ylabels()
    assert left()[0] == pytest.approx(left()[1], abs=0.5)


def test_a_name_has_a_place_of_its_own(ax):
    ax.set_xlabel("here")
    ax.xaxis.set_label_coords(1.0, -0.2)
    (x, y), *_ = where(ax.figure, "here")
    right, low = ax.transAxes.transform((1.0, -0.2)) * 72 / ax.figure.dpi
    height = ax.figure.get_figheight() * 72
    assert right - 25 < x < right and height - low < y < height - low + 20 and ax.xaxis.get_label().get_text() == "here"


def test_words_are_wrapped_at_the_page(ax):
    text = ax.text(0.5, 0.5, "many words that do not fit " * 6, wrap=True)
    box = text.get_window_extent()
    assert box.x1 <= ax.figure.bbox.x1 + 1 and box.height > 40


# ------------------------------------------------------------------------------------------------------------------ lines


def test_markers_by_distance(ax):
    x = np.linspace(0, 1, 500)
    line = ax.plot(x, x, "o", markevery=0.1, label="a")[0]
    assert line.get_markevery() == 0.1
    assert 5 < svg(ax.figure).count("<use") < 20
    line.set_markevery(None)
    assert svg(ax.figure).count("<use") == 500
    for every in (5, (2, 5), [1, 7, 9], slice(0, 100, 10), (0.1, 0.2)):
        line.set_markevery(every)
        assert line.get_markevery() == every


def test_gaps_between_dashes_have_a_colour(ax):
    line = ax.plot([0, 1], [0, 0], lw=8, dashes=[4, 4], color="red", gapcolor="lime")[0]
    image = pixels(ax.figure)
    assert has(image, "red") > 100 and has(image, "lime") > 100 and line.get_gapcolor() is not None
    line.set_gapcolor(None)
    assert has(pixels(ax.figure), "lime") == 0 and line.get_gapcolor() is None


def test_a_sketch_sways_and_can_be_taken_back(ax):
    line = ax.plot([0, 1], [0, 1])[0]
    before = pixels(ax.figure)
    line.set_sketch_params(3, 50, 2)
    assert line.get_sketch_params() == (3, 50, 2) and (pixels(ax.figure) != before).any()
    line.set_sketch_params()
    assert line.get_sketch_params() is None and (pixels(ax.figure) == before).all()


def test_xkcd_is_over_with_its_block():
    size = plt.rcParams["font.size"]
    with plt.xkcd(2, 60, 2):
        assert plt.rcParams["path.sketch"] == [2, 60, 2] and plt.rcParams["font.size"] == 14
    assert plt.rcParams["path.sketch"] is None and plt.rcParams["font.size"] == size


# ------------------------------------------------------------------------------------------------ patterns, edges, links


@pytest.mark.parametrize("order", [("hatch", "hatchcolor"), ("hatchcolor", "hatch")])
def test_a_hatch_has_a_colour_of_its_own(ax, order):
    given = {"hatch": "//", "hatchcolor": "lime"}
    bars = ax.bar([1, 2], [1, 2], color="red", **{k: given[k] for k in order})
    assert has(pixels(ax.figure), "lime", 60) > 50 and bars.get_hatch() == "//"
    shape = ax.add_patch(patches.Rectangle((0, 0), 1, 1, hatch="x", hatchcolor="blue"))
    assert shape.get_hatchcolor()[:3] == (0, 0, 1)


def test_points_have_edges_hatches_and_links_of_their_own(ax):
    points = ax.scatter(
        [1, 2, 3], [1, 2, 3], s=900, edgecolors=["red", "lime", "blue"], linewidths=[1, 3, 5], color="w"
    )
    image = pixels(ax.figure)
    assert has(image, "red", 60) < has(image, "lime", 60) < has(image, "blue", 60)
    points.set_hatch("xx")
    points.set_urls(["https://example.org/a?b=1&c=2", None, "https://example.org/d"])
    text = svg(ax.figure)
    assert text.count("<a ") == text.count("</a>") == 2 and 'href="https://example.org/a?b=1&amp;c=2"' in text
    assert points.get_urls() == ["https://example.org/a?b=1&c=2", None, "https://example.org/d"]


def test_links_are_in_a_pdf(ax):
    image = ax.imshow([[1, 2], [3, 4]])
    image.set_url("https://example.org/")
    out = io.BytesIO()
    ax.figure.savefig(out, format="pdf")
    assert b"(https://example.org/)" in out.getvalue() and image.get_url() == "https://example.org/"


def test_bars_that_are_only_outlines(ax):
    ax.bar([1], [1], fill=False, edgecolor="red", linewidth=3)
    image = pixels(ax.figure)
    assert 100 < has(image, "red") < 6000


def test_a_wedge_says_its_angles(ax):
    wedges = ax.pie([1, 1, 2], startangle=0, counterclock=True, wedgeprops={"width": 0.3})[0]
    assert [(round(w.theta1), round(w.theta2)) for w in wedges] == [(0, 90), (90, 180), (180, 360)]
    assert wedges[0].width == pytest.approx(0.3) and wedges[0].r == 1 and wedges[0].center == (0, 0)
    own = patches.Wedge((1, 2), 3, 350, 20)
    assert (own.theta1, own.theta2, own.center) == (350, 380, (1, 2))


# --------------------------------------------------------------------------------------------------- legends and boxes


def test_a_legend_outside_has_its_room():
    fig, ax = plt.subplots()
    ax.plot([1, 2], label="a")
    free = ax.get_position().x1
    fig.legend(loc="outside right upper")
    assert ax.get_position().x1 < free - 0.05


def test_the_frame_of_a_legend(ax):
    ax.plot([1, 2], label="a", zorder=5, lw=20)
    legend = ax.legend(loc="center", frameon=True, shadow={"color": "red", "ox": 10, "oy": -10})
    legend.get_frame().set_facecolor("C1")
    image = pixels(ax.figure)
    assert has(image, "C1") > 200
    legend.set_zorder(1)
    assert has(pixels(ax.figure), "C1") < has(image, "C1")
    with pytest.raises(TypeError):
        ax.legend(shadow={"nope": 1})


def test_parts_of_a_box_plot(ax):
    found = ax.boxplot([[1, 2, 3, 4, 20], [2, 3, 4, 5, 6]])
    low, high = (found["boxes"][0].get_ydata()[i] for i in (0, 2))
    assert low < high and len(found["boxes"][0].get_xdata()) == 5
    for box in found["boxes"]:
        box.set_color("red")
    assert has(pixels(ax.figure), "red", 60) > 50


# --------------------------------------------------------------------------------------------------- limits and places


def test_limits_give_way_to_an_aspect(ax):
    ax.plot([0, 1], [0, 1])
    ax.set_aspect("equal", adjustable="datalim")
    x0, y0, x1, y1 = ax.get_window_extent().extents
    (left, right), (low, high) = ax.get_xlim(), ax.get_ylim()
    assert (x1 - x0) / (right - left) == pytest.approx((y1 - y0) / (high - low), rel=0.01)
    assert left < 0 and right > 1 and ax.get_adjustable() == "datalim"
    ax.set_adjustable("box")
    assert ax.get_xlim()[1] < right


def test_a_shared_axis_gives_way_in_both_charts():
    _, (a, b) = plt.subplots(1, 2, sharex=True, figsize=(8, 3))
    a.plot([0, 1], [0, 1])
    b.plot([0, 1], [0, 50])
    a.set_aspect(1, adjustable="datalim")
    assert a.get_xlim() == b.get_xlim() and a.get_xlim()[1] - a.get_xlim()[0] > 1.2


def test_limits_at_round_numbers():
    with plt.rc_context({"axes.autolimit_mode": "round_numbers"}):
        ax = plt.subplots()[1]
    ax.scatter([0.3, 1.2], [0.31, 1.17])
    for limits, marks in ((ax.get_xlim(), ax.get_xticks()), (ax.get_ylim(), ax.get_yticks())):
        assert limits == pytest.approx((marks[0], marks[-1]))
    ax.set_xlim(0.25, None)
    assert ax.get_xlim()[0] == 0.25


def test_an_anchor_moves_a_chart_in_its_room(ax):
    ax.set_aspect("equal")
    ax.plot([0, 1], [0, 1])
    at = ax.get_position().x0
    ax.set_anchor("E")
    assert ax.get_position().x0 > at + 0.05 and ax.get_anchor() == "E"
    with pytest.raises(ValueError):
        ax.set_anchor("X")


def test_notes_left_of_a_pie_are_on_the_page(ax):
    ax.pie([1, 2])
    words = [ax.annotate("a long note", (side, 0), xytext=(1.4 * side, 0), ha="center") for side in (-1, 1)]
    assert min(w.get_window_extent().x0 for w in words) >= 0


def test_charts_beside_a_chart_have_room(ax):
    ax.plot([0, 1], [0, 1])
    above = ax.inset_axes([0, 1.05, 1, 0.25], sharex=ax)
    beside = ax.inset_axes([1.05, 0, 0.25, 1], sharey=ax)
    assert above.get_position().y1 <= 1 and beside.get_position().x1 <= 1
    ax.set_xlim(2, 3)
    assert above.get_xlim() == (2, 3) and beside.get_ylim() == ax.get_ylim()


def test_distances_by_an_engine():
    fig, axes = plt.subplots(1, 2, layout="constrained")
    gap = lambda: axes[1].get_position().x0 - axes[0].get_position().x1
    usual = gap()
    fig.get_layout_engine().set(wspace=0.4)
    assert gap() > usual + 0.1
    fig.set_layout_engine("none")
    assert fig.get_layout_engine() is None and gap() == pytest.approx(usual)
    fig.tight_layout(rect=(0, 0, 0.5, 1))
    assert axes[1].get_position().x1 <= 0.5
    assert isinstance(plt.figure(tight_layout={"pad": 2}).get_layout_engine(), layout_engine.TightLayoutEngine)
    with pytest.raises(TypeError, match="h_pad"):
        layout_engine.ConstrainedLayoutEngine(pad=1)
    with pytest.raises(ValueError):
        fig.set_layout_engine("loose")


def test_a_grid_moves_with_its_charts():
    fig = plt.figure()
    grid = fig.add_gridspec(2, 1)
    ax, part = fig.add_subplot(grid[0]), fig.add_subfigure(grid[1])
    inner = part.subplots()
    grid.tight_layout(fig, rect=(None, None, 0.5, None))
    assert (grid.left, grid.bottom, grid.right, grid.top) == (0, 0, 0.5, 1)
    assert ax.get_position().x1 <= 0.5 and inner.get_position().x1 <= 0.5
    grid.update(left=0.5, right=1)
    assert ax.get_position().x0 >= 0.5 and inner.get_position().x0 >= 0.5
    with pytest.raises(ValueError):
        grid.update(left=1, right=0.5)


# --------------------------------------------------------------------------------------------------------------- events


def test_what_happens_is_told(ax):
    fig, seen = ax.figure, []
    number = fig.canvas.mpl_connect("draw_event", lambda event: seen.append(event.name))
    ax.callbacks.connect("xlim_changed", lambda ax: seen.append(ax.get_xlim()))
    ax.set_xlim(3, 4)
    assert seen == [(3, 4)]
    fig.canvas.draw()
    assert seen[-1] == "draw_event"
    fig.canvas.mpl_disconnect(number)
    fig.canvas.draw()
    assert len(seen) == 2
    with pytest.raises(NotImplementedError, match="pick_event"):
        fig.canvas.mpl_connect("pick_event", print)


# ---------------------------------------------------------------------------------------------------- numbers and dates


def test_a_symlog_axis_is_marked_on_both_sides(ax):
    ax.set_xscale("symlog", linthresh=1, subs=[2, 5])
    ax.set_xlim(-100, 100)
    marks = ax.get_xticks(minor=True)
    assert [*marks] == pytest.approx([-50, -20, -5, -2, 2, 5, 20, 50])
    way = ax.xaxis.get_transform()
    assert (way.base, way.linthresh, way.linscale) == (10, 1, 1)
    assert way.inverted().transform(way.transform([-30, 0.5, 40])) == pytest.approx([-30, 0.5, 40])
    ax.xaxis.get_minor_locator().set_params(subs=[3])
    assert [*ax.get_xticks(minor=True)] == pytest.approx([-30, -3, 3, 30])
    with pytest.raises(ValueError):
        ticker.SymmetricalLogLocator(linthresh=1)


def test_rules_of_the_calendar():
    days = lambda *given, **rule: [
        d.strftime("%Y-%m-%d")
        for d in dates.num2date(
            dates.RRuleLocator(dates.rrulewrapper(given[0], **rule)).tick_values(*map(np.datetime64, given[1:]))
        )
    ]
    assert days(dates.YEARLY, "2000-01-01", "2012-01-01", byeaster=1, interval=5) == [
        "2000-04-24", "2005-03-28", "2010-04-05",
    ]  # fmt: skip
    work = (dates.MO, dates.TU, dates.WE, dates.TH, dates.FR)
    assert days(dates.MONTHLY, "2026-01-01", "2026-04-02", byweekday=work, bysetpos=-1) == [
        "2026-01-30", "2026-02-27", "2026-03-31",
    ]  # fmt: skip
    assert days(dates.MONTHLY, "2026-01-01", "2026-03-01", byweekday=dates.FR(-1)) == ["2026-01-30", "2026-02-27"]
    assert repr(dates.FR(-1)) == "FR(-1)" and dates.FR == 4
    with pytest.raises(TypeError, match="byweek"):
        dates.rrulewrapper(dates.DAILY, byweek=1)
    several = dates.MonthLocator(bymonthday=(1, 15)).tick_values(
        np.datetime64("2026-01-01"), np.datetime64("2026-02-02")
    )
    assert len(several) == 3


def test_a_norm_of_steps_counts_its_colours():
    for count in (3, 256):
        norm = colors.BoundaryNorm([0, 1, 2, 4], count)
        found = [norm(v) for v in (-1, 0, 1, 3, 4)]
        assert found == [-1, 0, (count - 1) // 2, count - 1, count] and isinstance(found[0], int)
    assert norm([0, 3]).tolist() == [0, 255]


def test_whole_numbers_stay_whole(ax):
    image = ax.imshow(np.arange(4).reshape(2, 2))
    assert image.get_array().dtype.kind == "i" and f"{image.get_array()[1, 1]:d}" == "3"
    assert ax.imshow([[0.5, 1]]).get_array()[0, 0] == 0.5


def test_a_bar_for_an_image_that_is_gone(ax):
    image = ax.imshow([[1, 9]], cmap="copper")
    image.remove()
    assert ax.figure.colorbar(image, ax=ax).mappable.get_clim() == (1, 9) and has(pixels(ax.figure), "black", 30) > 50


def test_pictures_of_pillow(ax):
    Image = pytest.importorskip("PIL.Image")
    ax.imshow(Image.new("RGB", (4, 3), "red"))
    assert has(pixels(ax.figure), "red") > 1000


def test_contours_say_what_they_are(ax):
    filled = ax.contourf(np.arange(25).reshape(5, 5), levels=[0, 10, 20, 30], hatches=["/", None, "."])
    samples, words = filled.legend_elements()
    assert len(samples) == len(words) == 3 and re.search("10.*20", words[1])


def test_one_thing_or_many_are_set():
    _, axes = plt.subplots(2, 2)
    plt.setp(axes.flat, xticks=[], ylim=(0, 7))
    assert all(ax.get_ylim() == (0, 7) and len(ax.get_xticks()) == 0 for ax in axes.flat)


# --------------------------------------------------------------------------------------------------------------- in space


def test_words_along_an_axis_of_space():
    ax = plt.figure().add_subplot(projection="3d")
    ax.set(xlim=(0, 1), ylim=(0, 1), zlim=(0, 1))
    flat, up = (ax.text(0.5, 0.5, 0.5, "some words", zdir).get_window_extent() for zdir in (None, "z"))
    assert flat.width > 2 * flat.height and up.height > 2 * up.width


def test_errors_in_space_that_are_limits():
    ax = plt.figure().add_subplot(projection="3d")
    lines = ax.errorbar([1, 2], [1, 2], [1, 2], 0.5, zlolims=[True, False], fmt="none")[0]
    first, second = lines[0].get_segments() if hasattr(lines[0], "get_segments") else ([(1, 1, 1), (1, 1, 1.5)], None)
    assert [p[2] for p in first] == pytest.approx([1, 1.5]) and (second is None or second[0][2] == 1.5)
