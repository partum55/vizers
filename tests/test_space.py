"""Charts in space."""

import io
import re

import numers as nm
import pytest
from PIL import Image

import vizers.pyplot as plt

STYLES = ["simple", "dark", "mono", "minimal"]


@pytest.fixture
def ax():
    yield plt.figure(figsize=(4, 3)).add_subplot(projection="3d")
    plt.close("all")


def grid(n=12):
    at = nm.linspace(-1, 1, n)
    return nm.meshgrid(at, at)


def svg(ax):
    out = io.BytesIO()
    ax.figure.savefig(out, format="svg")
    return out.getvalue().decode()


def pixels(ax, **given):
    out = io.BytesIO()
    ax.figure.savefig(out, format="png", dpi=100, **given)
    return Image.open(out).convert("RGBA")


def count(image, want):
    return sum(n for n, color in image.getcolors(1 << 20) if want(color))


def faces(text):
    """How many filled paths there are that are not words."""
    return len(re.findall(r'<path [^>]*fill="#', text)) - text.count("aria-label")


def is_red(c):
    return c[3] > 200 and c[0] > 130 and c[1] < 60 and c[2] < 60


def is_green(c):
    return c[3] > 200 and c[1] > 90 and c[0] < 60 and c[2] < 60


@pytest.mark.parametrize("style", STYLES)
def test_every_kind_is_drawn_in_every_style(ax, style):
    x, y = grid()
    ax.figure.set_style(style)
    ax.plot([0, 1], [0, 1], [0, 1], "r--o", label="лінія")
    ax.scatter([0, 1], [0, 1], 0.5, s=30, label="точки")
    ax.plot_surface(x, y, x * y, label="поверхня")
    ax.plot_wireframe(x, y, x + y, label="сітка")
    ax.bar3d([0, 1], 0, 0, 0.2, 0.2, [0.5, 1], label="стовпчики")
    ax.set(title="Усе разом", xlabel="x", ylabel="y", zlabel="висота", zlim=(-2, 2))
    ax.legend()
    text = svg(ax)
    for word in ("Усе", "лінія", "точки", "поверхня", "сітка", "стовпчики", "висота"):
        assert word in text
    assert pixels(ax).getbbox() is not None


@pytest.mark.parametrize("elev", [-60, -20, 0, 5, 30, 90])
@pytest.mark.parametrize("azim", [0, 45, 90, 200, 275])
def test_nothing_leaves_the_page(ax, elev, azim):
    x, y = grid(5)
    ax.plot_surface(x * 1000, y * 1000, x * y)
    ax.set(xlabel="довга назва осі", ylabel="ще довша назва осі", zlabel="висота")
    ax.view_init(elev, azim)
    image = pixels(ax)
    w, h = image.size
    left, top, right, bottom = image.getbbox()
    assert left > 0 and top > 0 and right < w and bottom < h


def test_what_is_in_front_hides_what_is_behind(ax):
    ax.set_axis_off()
    ax.view_init(0, 0)  # from the end of the x axis
    sheet = [[0.0, 1.0], [0.0, 1.0]]
    far = ax.plot_surface([[0, 0], [0, 0]], [[0, 0], [1, 1]], sheet, color="red", shade=False)
    ax.plot_surface([[1, 1], [1, 1]], [[0, 0], [1, 1]], sheet, color="green", shade=False)
    image = pixels(ax)
    assert count(image, is_green) > 1000
    assert count(image, is_red) == 0
    ax.view_init(0, 180)
    image = pixels(ax)
    assert count(image, is_green) == 0 and count(image, is_red) > 1000
    far.set_visible(False)
    assert count(pixels(ax), is_green) > 1000


def test_surfaces_that_cross_each_show_their_half(ax):
    ax.set_axis_off()
    ax.view_init(90, 0)
    x, y = grid(2)
    ax.plot_surface(x, y, x, color="red", shade=False)
    ax.plot_surface(x, y, -x, color="green", shade=False)
    image = pixels(ax)
    red, green = count(image, is_red), count(image, is_green)
    assert red > 1000 and abs(red - green) < 0.05 * red


def test_data_beyond_the_limits_is_cut(ax):
    ax.set_axis_off()
    x, y = grid(4)
    ax.plot_surface(x, y, x * 0, color="red", shade=False)
    ax.set_zlim(-1, 1)
    whole = count(pixels(ax), is_red)
    ax.scatter([5], [5], [5], c="green", s=400)
    ax.set_xlim(-1, 0)
    ax.set_ylim(-1, 1)
    image = pixels(ax)
    # Half of the sheet fills the box now, and the point is beyond it.
    assert count(image, is_green) == 0
    assert abs(count(image, is_red) - whole) < 0.1 * whole


def test_camera(ax):
    assert (ax.elev, ax.azim) == (30, -60)
    ax.plot([0, 1], [0, 1], [0, 1])
    first = svg(ax)
    ax.view_init(elev=10, azim=45)
    assert (ax.elev, ax.azim) == (10, 45)
    assert svg(ax) != first
    ax.view_init()
    assert svg(ax) == first
    ax.set_proj_type("ortho")
    assert svg(ax) != first
    with pytest.raises(ValueError):
        ax.view_init(float("nan"))
    assert ax.elev == 30
    with pytest.raises(ValueError):
        ax.set_proj_type("fisheye")


def test_a_ball_is_round_in_an_equal_box(ax):
    u, v = nm.meshgrid(nm.linspace(0, 2 * nm.pi, 41), nm.linspace(0, nm.pi, 21))
    ax.plot_surface(nm.cos(u) * nm.sin(v), nm.sin(u) * nm.sin(v), nm.cos(v), color="red")
    ax.set(xlim=(-1, 1), ylim=(-1, 1), zlim=(-1, 1))
    ax.set_proj_type("ortho")
    ax.set_aspect("equal")
    ax.set_axis_off()
    left, top, right, bottom = pixels(ax).getbbox()
    assert abs((right - left) - (bottom - top)) <= 3
    with pytest.raises(ValueError):
        ax.set_box_aspect((1, 1, 0))


def test_the_poles_of_a_ball_are_lit_like_the_rest(ax):
    u, v = nm.meshgrid(nm.linspace(0, 2 * nm.pi, 25), nm.linspace(0, nm.pi, 25))
    ax.plot_surface(nm.cos(u) * nm.sin(v), nm.sin(u) * nm.sin(v), nm.cos(v), color="#c0c0c0")
    ax.view_init(90)
    ax.set_axis_off()
    image = pixels(ax)
    w, h = image.size
    middle, beside = image.getpixel((w // 2 + 3, h // 2 + 3)), image.getpixel((w // 2 + 20, h // 2 + 20))
    assert abs(middle[0] - beside[0]) < 25


def test_rows_and_columns(ax):
    x, y = grid(11)
    ax.view_init(90)  # seen from above no face is folded
    sheet = ax.plot_surface(x, y, x * y, label="_")
    assert faces(svg(ax)) == 100
    sheet.set_visible(False)
    ax.plot_surface(x, y, x * y, rstride=5, cstride=2)
    assert faces(svg(ax)) == 2 * 5
    ax.clear()
    ax.view_init(90)
    ax.plot_surface(x, y, x * y, rcount=5, ccount=5)
    assert faces(svg(ax)) == 25
    with pytest.raises(ValueError, match="not both"):
        ax.plot_surface(x, y, x, rcount=5, rstride=2)


def test_gaps_and_one_value_a_row(ax):
    z = nm.zeros((3, 4))
    z[1, 1] = nm.nan
    ax.plot_surface([0, 1, 2, 3], [0, 1, 2], z)
    assert ax.get_xlim() == (0, 3) and ax.get_ylim() == (0, 2)
    for bad in [([0, 1], [0, 1, 2], z), (nm.zeros((4, 3)), nm.zeros((4, 3)), z), ([0], [0], [0.0])]:
        with pytest.raises(ValueError):
            ax.plot_surface(*bad)


def test_colors(ax):
    x, y = grid(8)
    assert "#440154" in _hex(ax, lambda: ax.scatter([0, 1], [0, 1], [0, 1], c=[1, 2], cmap="viridis"))
    assert "#440154" in _hex(ax, lambda: ax.plot_surface(x, y, nm.maximum(x, 0), cmap="viridis", shade=False))
    assert "#ff0000" in _hex(ax, lambda: ax.plot_surface(x, y, x, color="red", shade=False, edgecolor="none"))
    assert "#0000ff" in _hex(ax, lambda: ax.plot_surface(x, y, x, edgecolor="blue", linewidth=0.5))
    with pytest.raises(ValueError):
        ax.plot_surface(x, y, x, cmap="viridis", color="red")
    with pytest.raises(ValueError):
        ax.plot_surface(x, y, x, cmap="no such map")
    # What failed left nothing behind.
    assert ax.figure._core.svg(None, None) == svg(ax)


def _hex(ax, draw):
    ax.clear()
    draw()
    return set(re.findall(r"#[0-9a-f]{6}", svg(ax)))


def test_boxes_stand_on_names(ax):
    ax.bar3d(["Київ", "Львів", "Київ"], ["2025", "2025", "2026"], 0, 0.5, 0.5, [3, 5, 4], color=["C0", "C1", "C2"])
    text = svg(ax)
    assert "Київ" in text and "2026" in text
    assert ax.get_zlim()[0] == 0


def test_lines_can_be_moved(ax):
    (line,) = ax.plot([0, 1], [0, 1], [0, 1])
    line.set_data_3d([0, 2], [0, 2], [0, 2])
    assert ax.get_zlim()[1] > 2
    with pytest.raises(ValueError):
        line.set_data_3d([0, 2], [0, 2], [0])


def test_ways_to_ask_for_space():
    made = [
        plt.subplots(subplot_kw={"projection": "3d"})[1],
        plt.axes(projection="3d"),
        plt.figure().add_subplot(1, 2, 2, projection="3d"),
    ]
    assert all(hasattr(ax, "plot_surface") and isinstance(ax, plt.Axes) for ax in made)
    assert not hasattr(plt.figure().add_subplot(), "plot_surface")
    with pytest.raises(ValueError, match="projection"):
        plt.figure().add_subplot(projection="polar")
    plt.close("all")


def test_clear_keeps_the_axes_in_space(ax):
    ax.view_init(5, 5)
    ax.clear()
    assert ax.elev == 30
    ax.plot([0, 1], [0, 1], [0, 1])
    assert svg(ax)


def test_what_is_not_there_says_so(ax):
    for call in [
        lambda: ax.bar([1], [1]),
        lambda: ax.hist([1, 2]),
        lambda: ax.plot([0], [0], [0], zdir="x"),
        lambda: ax.set_aspect(2),
    ]:
        with pytest.raises(NotImplementedError):
            call()
    for call in [
        lambda: ax.view_init(roll=10),
        lambda: ax.plot_surface(*grid(3), grid(3)[0], facecolors=["r"]),
        lambda: ax.scatter([0], [0], [0], cmap="viridis"),
    ]:
        with pytest.raises(TypeError):
            call()
