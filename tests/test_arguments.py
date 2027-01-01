"""Arguments that many charts have: how cells are blended, heads of arrows, statistics that were found before."""

import io

import matplotlib as mpl
import matplotlib.pyplot as mplt
import numpy as np
import pytest
from matplotlib import cbook
from PIL import Image

import vizers.pyplot as plt

rng = np.random.default_rng(3)
GROUPS = [rng.normal(i, 1 + i / 3, 80) for i in range(3)]


@pytest.fixture(autouse=True)
def fresh():
    mpl.rcdefaults()
    yield
    plt.close("all")
    mplt.close("all")


def drawn(module, size, **given):
    """The pixels of an `imshow` of one pixel for each of `size`, without anything around it."""
    fig = module.figure(figsize=(size[0] / 100, size[1] / 100), dpi=100)
    data = given.pop("data")
    if module is mplt:
        ax = fig.add_axes((0, 0, 1, 1))
        ax.axis("off")
        ax.imshow(data, aspect="auto", **given)
        out = io.BytesIO()
        fig.savefig(out)
        return np.asarray(Image.open(out).convert("RGB")).astype(int)
    ax = fig.add_subplot()
    ax.axis("off")
    ax.imshow(data, aspect="auto", **given)
    out = io.BytesIO()
    fig.savefig(out, transparent=True, dpi=400)
    picture = Image.open(out)
    picture = picture.crop(picture.getbbox()).convert("RGB").resize(size, Image.Resampling.BOX)
    return np.asarray(picture).astype(int)


@pytest.mark.parametrize(
    "name",
    ["nearest", "bilinear", "bicubic", "spline16", "spline36", "hanning", "hamming", "hermite", "kaiser", "quadric", "catrom",
     "gaussian", "bessel", "mitchell", "sinc", "lanczos", "blackman"],
)  # fmt: skip
def test_cells_are_blended_as_in_matplotlib(name):
    data = np.random.default_rng(1).random((13, 15))
    given = {"data": data, "interpolation": name, "cmap": "gray", "vmin": -0.5, "vmax": 1.5}
    ours, theirs = (drawn(module, (300, 260), **given) for module in (plt, mplt))
    middle = np.s_[85:-85, 85:-85]  # what is beyond the edges is not the same
    assert abs(ours[middle] - theirs[middle]).mean() < (1.5 if name == "nearest" else 1.0)


def test_each_cell_and_each_point_has_its_own_alpha():
    data, alpha = np.ones((2, 3)), np.array([[0, 0.5, 1], [1, 0.25, 0]])
    for name in ("imshow", "pcolormesh"):
        fig, ax = plt.subplots(figsize=(3, 2))
        ax.axis("off")
        shown = getattr(ax, name)(data, alpha=alpha, cmap="viridis", vmin=0, vmax=2)
        assert shown.get_alpha() == 1
        out = io.BytesIO()
        fig.savefig(out, format="png")
        seen = {a for _, (*_, a) in Image.open(out).convert("RGBA").getcolors(1 << 20)}
        assert {0, 64, 128, 255} <= seen
        with pytest.raises(ValueError, match="6 cells"):
            getattr(ax, name)(data, alpha=[1, 2])
    fig, ax = plt.subplots()
    ax.scatter([1, 2], [1, 2], alpha=[0.5, 1], s=500)
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    assert b"0.5" in out.getvalue()
    with pytest.raises(ValueError, match="alpha"):
        ax.scatter([1, 2], [1, 2], alpha=[0.5, 1, 1])


@pytest.mark.parametrize("origin", [None, "upper", "lower"])
@pytest.mark.parametrize("extent", [None, (0, 3, 10, 30)])
def test_contours_without_places_are_where_matplotlib_has_them(origin, extent):
    z = np.add.outer(np.arange(5.0), np.arange(7.0) ** 2)
    theirs = mplt.figure().add_subplot().contour(z, origin=origin, extent=extent, levels=[3.3])
    ax = plt.figure().add_subplot()
    ax.contour(z, origin=origin, extent=extent, levels=[3.3])
    x, y = ax.figure._core.contour_places(5, 7, extent, None if origin is None else origin == "upper")
    wanted = mplt.figure().add_subplot().contour(x, y, z, levels=[3.3])
    for a, b in zip(theirs.get_paths(), wanted.get_paths()):
        np.testing.assert_allclose(a.vertices, b.vertices)
    with pytest.raises(ValueError, match="origin"):
        ax.contour(z, origin="left")


def test_a_cell_with_a_gap_can_be_left_out():
    z = np.add.outer(np.arange(4.0), np.arange(4.0))
    z[1, 1] = np.nan

    def holes(**given):
        fig, ax = plt.subplots(figsize=(3, 3))
        ax.axis("off")
        ax.contourf(z, levels=[-1, 9], colors="k", **given)
        out = io.BytesIO()
        fig.savefig(out, transparent=True)
        picture = Image.open(out)
        alpha = np.asarray(picture.crop(picture.getbbox()))[..., 3]
        return (alpha < 128).mean()

    assert abs(holes() - 2 / 9) < 0.01
    assert abs(holes(corner_mask=False) - 4 / 9) < 0.01


def extent_of_arrow(**given):
    fig, ax = plt.subplots(figsize=(5, 3), dpi=100)
    ax.axis("off")
    ax.set_xlim(0, 10)
    ax.set_ylim(0, 5)
    ax.quiver([1], [2], [2.0], [0.0], color="k", **given)
    out = io.BytesIO()
    fig.savefig(out, transparent=True)
    left, top, right, bottom = Image.open(out).getbbox()
    return right - left, bottom - top


def test_arrows_are_as_long_and_as_wide_as_their_units_say():
    dots = {"scale": 0.02, "scale_units": "dots", "width": 10, "units": "dots"}
    assert extent_of_arrow(**dots, headwidth=4, headlength=3, headaxislength=3) == (100, 40)
    up = extent_of_arrow(**{**dots, "angles": 90}, headwidth=4, headlength=3, headaxislength=3)
    assert up == pytest.approx((40, 100), abs=1)
    inches = {"scale": 2, "scale_units": "inches", "width": 0.1, "units": "inches"}
    assert extent_of_arrow(**inches, headwidth=4, headlength=3, headaxislength=3) == (100, 40)
    # Along x there are 10 units, and along y there are 5.
    wide, high = extent_of_arrow(scale=1, units="x", width=0.25, headwidth=2)
    taller = extent_of_arrow(scale=1, units="y", width=0.25, headwidth=2)
    assert wide == pytest.approx(4 * high, abs=6) and taller[0] == pytest.approx(4 * taller[1], abs=6)
    ax = plt.figure().add_subplot()
    with pytest.raises(ValueError, match="angles"):
        ax.quiver([1, 2, 3], [1, 2, 3], [1, 1, 1], [1, 1, 1], angles=[1, 2])
    with pytest.raises(ValueError, match="miles"):
        ax.quiver([1], [1], [1], [1], units="miles", width=1)


def test_boxes_of_statistics_are_those_of_the_data():
    found = cbook.boxplot_stats(GROUPS, labels=["a", "b", "c"])
    ax = plt.figure().add_subplot()
    boxes = ax.bxp(found, orientation="horizontal", positions=[1, 3, 5])
    for ours, theirs in zip(boxes.stats, found):
        for key in ("med", "q1", "q3", "whislo", "whishi", "cilo", "cihi", "mean"):
            assert ours[key] == pytest.approx(theirs[key])
        np.testing.assert_allclose(ours["fliers"], theirs["fliers"])
    np.testing.assert_allclose(boxes["medians"][1].get_xdata(), [found[1]["med"]] * 2)
    least = {"med": 2, "q1": 1, "q3": 3, "whislo": 0, "whishi": 4}
    assert ax.bxp([least], showfliers=False).stats[0]["cilo"] == 2
    with pytest.raises(KeyError, match="q3"):
        ax.bxp([{"med": 2, "q1": 1}])


def test_medians_and_notches_of_your_own():
    ax = plt.figure().add_subplot()
    given = {"usermedians": [None, 1.4, None], "conf_intervals": [None, None, (1, 3)]}
    ours = ax.boxplot(GROUPS, notch=True, **given).stats
    plain = ax.boxplot(GROUPS).stats
    assert (ours[1]["med"], ours[0]["med"]) == (1.4, plain[0]["med"])
    assert (ours[2]["cilo"], ours[2]["cihi"]) == (1, 3)
    flat = [1, 1, 1, 1, 1, 1, 5]
    assert ax.boxplot([flat]).stats[0]["whishi"] == 1
    assert ax.boxplot([flat], autorange=True).stats[0]["whishi"] == 5
    again = ax.boxplot(GROUPS, notch=True, bootstrap=5000).stats
    np.random.seed(0)
    for a, b in zip(again, cbook.boxplot_stats(GROUPS, bootstrap=5000)):
        assert a["cilo"] == pytest.approx(b["cilo"], abs=0.12)
        assert a["cihi"] == pytest.approx(b["cihi"], abs=0.12)


def test_lines_of_a_box_plot_change_one_by_one():
    fig, ax = plt.subplots()
    boxes = ax.boxplot(GROUPS, showmeans=True, showcaps=True)
    assert [len(boxes[k]) for k in ("boxes", "whiskers", "caps", "medians", "fliers", "means")] == [3, 6, 6, 3, 3, 3]
    for median, color in zip(boxes["medians"], ("#010203", "#040506", "#070809")):
        median.set_color(color)
    boxes["whiskers"][0].set(color="#0a0b0c", linewidth=3, linestyle="--")
    boxes["caps"][5].set_color("#0d0e0f")
    boxes["fliers"][0].set_markeredgecolor("#101112")
    plt.setp(boxes["whiskers"][2:4], color="#131415")
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    for color in (b"#010203", b"#040506", b"#070809", b"#0a0b0c", b"#0d0e0f", b"#101112", b"#131415"):
        assert color in out.getvalue()
    theirs = mplt.figure().add_subplot().boxplot(GROUPS)
    for key in ("whiskers", "medians", "caps"):
        for a, b in zip(boxes[key], theirs[key]):
            np.testing.assert_allclose(a.get_ydata(), b.get_ydata())
    with pytest.raises(AttributeError):
        boxes["medians"][0].set_sound("loud")
    with pytest.raises(KeyError):
        boxes["lids"]


def test_violins_of_statistics_and_their_lines():
    at = np.linspace(0, 5, 50)
    stats = [
        {"coords": at, "vals": 3 * np.exp(-((at - m) ** 2)), "mean": m, "median": m, "min": 0, "max": 5} for m in (2, 4)
    ]
    fig, ax = plt.subplots()
    violins = ax.violin(stats, [1, 2], showmeans=True, showextrema=True)
    violins["cbars"].set_color("#010203")
    violins["cmeans"].set_edgecolor("#040506")
    violins["bodies"][1].set_facecolor("#070809")
    told = []
    ax.violinplot(GROUPS, bw_method=lambda kde: told.append(kde.n) or kde.scotts_factor() / 2)
    assert told == [80, 80, 80]
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    assert all(color in out.getvalue() for color in (b"#010203", b"#040506", b"#070809"))
    with pytest.raises(ValueError, match="vals"):
        ax.violin([stats[0] | {"vals": [1]}])


def test_stems_are_three_things_too():
    fig, ax = plt.subplots()
    heads, lines, base = ax.stem([1, 2, 3])
    heads.set_markerfacecolor("#010203")
    plt.setp(lines, color="#040506", linewidth=2)
    base.set_color("#070809")
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    assert all(color in out.getvalue() for color in (b"#010203", b"#040506", b"#070809"))
    base.set_visible(False)
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    assert b"#070809" not in out.getvalue()


def test_a_look_for_each_data_set():
    fig, ax = plt.subplots()
    ax.hist(GROUPS, hatch=["/", "x", "."], edgecolor=["#010203", "#040506", "#070809"])
    ax.stairs([1, 2], fill=True, hatch="/")
    ax.figure.add_subplot(2, 1, 2).pie([1, 2], shadow={"ox": -0.1, "shade": 1, "alpha": 1})
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    assert all(color in out.getvalue() for color in (b"#010203", b"#040506", b"#070809", b"#000000"))
    with pytest.raises(TypeError, match="blur"):
        ax.pie([1], shadow={"blur": 1})


def test_places_can_be_two_ends():
    ax = plt.figure().add_subplot()
    cells = ax.pcolorfast((0, 10), (0, 3), np.ones((3, 5)))
    ax.figure.colorbar(cells)
    assert ax.get_xlim() == (0, 10) and ax.get_ylim() == (0, 3)


def test_hexagons_have_strips_at_the_edges():
    fig, ax = plt.subplots(figsize=(4, 4))
    ax.axis("off")
    x = [0.0, 0.1, 0.2, 9.0, 10.0]
    ax.hexbin(x, x, gridsize=(2, 2), marginals=True, cmap="viridis", extent=(0, 10, 0, 10))
    ax.set_xlim(0, 10)
    ax.set_ylim(0, 10)
    out = io.BytesIO()
    fig.savefig(out, transparent=True)
    picture = Image.open(out)
    picture = picture.crop(picture.getbbox())
    w, h = picture.size
    first, last = mpl.colormaps["viridis"](0.0), mpl.colormaps["viridis"](1.0)
    for at, color in (((0.25, 0.98), last), ((0.75, 0.98), first), ((0.02, 0.88), last), ((0.02, 0.12), first)):
        found = picture.getpixel((int(at[0] * w), int(at[1] * h)))
        np.testing.assert_allclose(found[:3], np.array(color[:3]) * 255, atol=2)
    with pytest.raises(NotImplementedError):
        ax.hexbin(x, x, C=x, reduce_C_function=np.std, marginals=True)


def test_a_net_has_no_value_at_its_end():
    def words(draw):
        fig, ax = plt.subplots(style="minimal")
        draw(ax)
        out = io.BytesIO()
        fig.savefig(out, format="svg")
        return out.getvalue().count(b"aria-label")

    spiral = np.linspace(0, 12, 99)
    line, net = (
        words(lambda ax: ax.plot([0, 1, 2], [1, 3, 2])),
        words(lambda ax: ax.plot(np.cos(spiral), np.sin(spiral))),
    )
    assert net > line  # it has an axis of its own in place of a number at its end
