"""rcParams, and styles of one's own."""

import io

import matplotlib
import matplotlib.pyplot as mplt
import numpy as np
import pytest
from PIL import Image

import vizers
import vizers.pyplot as plt

RED, BLUE = (255, 0, 0), (0, 0, 255)


@pytest.fixture(autouse=True)
def fresh():
    plt.rcdefaults()
    yield
    plt.close("all")
    plt.rcdefaults()


def colors(fig, **how):
    out = io.BytesIO()
    fig.savefig(out, **how)
    return {c[:3] for _, c in Image.open(out).convert("RGBA").getcolors(1 << 24) if c[3] == 255}


def test_settings_are_for_new_figures():
    plt.rcParams["figure.figsize"] = [3, 2]
    plt.rcParams.update({"figure.dpi": 50, "savefig.facecolor": "blue", "axes.prop_cycle": vizers.cycler(color=["r"])})
    fig, ax = plt.subplots()
    ax.bar([1], [1])
    assert (fig.get_size_inches(), fig.dpi) == ((3, 2), 50)
    assert {RED, BLUE} <= colors(fig)
    assert BLUE not in colors(fig, facecolor="white")
    plt.rcdefaults()
    assert plt.figure().get_size_inches() == (6.4, 4.0) and RED in colors(fig)


def test_reading_settings():
    params = plt.rcParams
    assert params["font.size"] == 13 and params["figure.figsize"] == [6.4, 4.0]
    params["axes.titlesize"] = "x-large"
    assert params["axes.titlesize"] == "x-large" and plt.rcParamsDefault["axes.titlesize"] == 17
    assert len(params["axes.prop_cycle"]) == 8 and "#2a78d6" in params["axes.prop_cycle"].by_key()["color"]
    assert set(params.find_all("^figure")) >= {"figure.dpi", "figure.figsize"}
    assert params.get("no.such") is None and "font.size" in params and params.copy() == params
    assert set(params) <= set(plt.rcParams.keys())
    with pytest.raises(TypeError):
        del params["font.size"]


def test_every_setting_of_matplotlib_is_known():
    theirs = matplotlib.rcParamsDefault
    unknown = [key for key in theirs if not key.startswith("_") and key not in plt.rcParams]
    assert not unknown
    # What matplotlib has anyway can be set, or vizers says that it lacks it. No name is unknown or ignored in silence.
    for key in theirs:
        if key in ("backend", "axes.prop_cycle"):
            continue
        try:
            plt.rcParams[key] = theirs[key]
        except NotImplementedError as e:
            assert key.split(".")[0] in str(e), key


def test_what_is_wrong_is_said():
    with pytest.raises(KeyError, match="font.sizes"):
        plt.rcParams["font.sizes"] = 3
    with pytest.raises(NotImplementedError, match="text.usetex"):
        plt.rc("text", usetex=True)
    with pytest.raises(ValueError, match="font.size"):
        plt.rcParams["font.size"] = "wide"
    with pytest.raises(ValueError):
        plt.rcParams.update({"font.size": 20, "figure.dpi": 0})
    assert plt.rcParams["font.size"] == 13  # all or nothing


def test_rc_and_its_context():
    plt.rc(("xtick", "ytick"), labelsize=8)
    assert plt.rcParams["ytick.labelsize"] == 8
    with plt.rc_context({"lines.linewidth": 7}):
        plt.rc("lines", ls="--")
        assert plt.rcParams["lines.linestyle"] == "--"
    assert plt.rcParams["lines.linewidth"] == 2.4 and plt.rcParams["lines.linestyle"] == "-"

    @plt.rc_context({"font.size": 30})
    def size():
        return plt.rcParams["font.size"]

    assert size() == 30 and plt.rcParams["font.size"] == 13


def test_lines_take_what_was_set_after_their_figure():
    fig, ax = plt.subplots(dpi=100)
    with plt.rc_context({"lines.linewidth": 40}):
        ax.plot([0, 1], [0, 0], color="red")
    out = io.BytesIO()
    fig.savefig(out)
    image = np.asarray(Image.open(out).convert("RGBA"))
    assert ((image[:, :, :3] == RED).all(2) & (image[:, :, 3] == 255)).any(1).sum() > 40


def test_cycles_are_those_of_cycler():
    from cycler import cycler as theirs

    ours = vizers.cycler
    color, dash = {"color": ["r", "g"]}, {"linestyle": ["-", ":"]}
    for make in (ours, theirs):
        a, b = make(**color), make(**dash)
        assert list(a + b) == [{"color": "r", "linestyle": "-"}, {"color": "g", "linestyle": ":"}]
        assert len(a * b) == 4 and list(a * b)[1] == {"color": "r", "linestyle": ":"}
        assert list(a * 2)[3] == {"color": "g"} and list(a[:1]) == [{"color": "r"}]
        assert a.concat(a).by_key() == {"color": ["r", "g", "r", "g"]}
        plt.rcParams["axes.prop_cycle"] = a + b
        assert plt.rcParams["axes.prop_cycle"] == a + b
    for wrong in (lambda: ours(**color) + ours(**color), lambda: ours(color="rg", lw=[1]), lambda: ours()):
        with pytest.raises((ValueError, TypeError)):
            wrong()
    with pytest.raises(NotImplementedError, match="linewidth"):
        plt.rcParams["axes.prop_cycle"] = ours(linewidth=[1, 2])


STYLE = """
# For papers
base: mono
figure.figsize: 3.5, 2.6
axes.prop_cycle: cycler('color', ['ff0000', '0000ff'])
text.usetex: True   # which vizers does not have
"""


def test_a_style_in_a_file(tmp_path, monkeypatch):
    (tmp_path / "paper.mplstyle").write_text(STYLE, encoding="utf-8")
    with pytest.raises(OSError):
        plt.style.use(tmp_path / "other.mplstyle")
    with pytest.raises(ValueError, match="minimal"):
        plt.style.use("paper")
    monkeypatch.setenv("VIZERS_STYLES", str(tmp_path))
    assert "paper" in plt.style.available and tmp_path in plt.style.folders()
    with pytest.warns(UserWarning, match="usetex"):
        assert plt.style.library["paper"]["figure.figsize"] == [3.5, 2.6]
    for way in ("paper", tmp_path / "paper.mplstyle", str(tmp_path / "paper.mplstyle")):
        with pytest.warns(UserWarning, match="usetex"):
            fig, ax = plt.subplots(style=way)
        ax.bar([0, 1], [1, 2], color=["C0", "C1"])
        assert fig.get_size_inches() == (3.5, 2.6) and {RED, BLUE} <= colors(fig)
    with pytest.warns(UserWarning, match="usetex"):
        assert plt.figure(style="paper").get_size_inches() == (3.5, 2.6)
    assert plt.figure().get_size_inches() == (6.4, 4.0)


def test_a_file_of_settings(tmp_path):
    path = tmp_path / "matplotlibrc"
    path.write_text("font.size: 20\n", encoding="utf-8")
    vizers.rc_file(path)
    assert plt.rcParams["font.size"] == 20 == vizers.rc_params_from_file(path)["font.size"]
    with plt.rc_context(fname=path, rc={"font.size": 5}):
        assert plt.rcParams["font.size"] == 5
    path.write_text("font.size 20\n", encoding="utf-8")
    with pytest.raises(ValueError, match="line 1"):
        vizers.rc_file(path)


def test_styles_follow_each_other():
    plt.style.use(["dark", {"lines.linewidth": 4}])
    assert plt.figure()._core.style == "dark" and plt.rcParams["lines.linewidth"] == 4
    plt.style.use("dark_background")
    assert plt.rcParams["lines.linewidth"] == 4 and plt.rcParams["paper"] == "#16181d"
    plt.style.use("default")
    assert plt.rcParams == plt.rcParamsDefault
    with plt.style.context("mono", after_reset=True):
        assert plt.figure()._core.style == "mono"


def test_the_frame():
    fig, ax = plt.subplots()
    assert [s.get_visible() for s in ax.spines.values()] == [False, False, True, False]  # the third is the one below
    plain = colors(fig)
    plt.rcParams.update({"axes.edgecolor": "red", "axes.linewidth": 3, "axes.facecolor": "blue"})
    fig, ax = plt.subplots()
    assert {RED, BLUE} <= colors(fig) and RED not in plain
    ax.spines[:].set_visible(False)
    assert RED not in colors(fig) and not ax.get_frame_on()
    ax.set_frame_on(True)
    assert RED in colors(fig) and ax.spines.top.get_visible()


def test_pictures_are_read_and_written(tmp_path):
    data = np.random.default_rng(0).random((5, 7))
    for cmap in ("viridis", "hot", "pink"):
        plt.imsave(tmp_path / "a.png", data, cmap=cmap, vmin=0.2, vmax=0.8)
        mplt.imsave(tmp_path / "b.png", data, cmap=cmap, vmin=0.2, vmax=0.8)
        ours, theirs = (np.asarray(mplt.imread(tmp_path / name)) for name in ("a.png", "b.png"))
        assert abs(ours - theirs).max() <= 2 / 255
    assert np.allclose(np.asarray(plt.imread(tmp_path / "b.png")), theirs)
    for mode, shape in (("L", (5, 7)), ("RGB", (5, 7, 3)), ("RGBA", (5, 7, 4)), ("P", (5, 7, 4))):
        Image.fromarray((data * 255).astype(np.uint8)).convert(mode).save(tmp_path / "c.png")
        assert tuple(plt.imread(tmp_path / "c.png").shape) == shape
    for name in ("d.webp", "d.jpg", "d.tiff"):
        plt.imsave(tmp_path / name, data, origin="lower")
        assert np.asarray(plt.imread(tmp_path / name)).shape[:2] == (5, 7)
    plt.imsave(tmp_path / "d.pdf", data)
    assert (tmp_path / "d.pdf").read_bytes().startswith(b"%PDF")


@pytest.mark.parametrize("name", sorted({*matplotlib.style.library} - {"_classic_test_patch"}))
def test_styles_of_matplotlib_have_their_colours(name):
    """Code that asks for `ggplot` gets what one knows it by, not the same picture."""
    with plt.style.context(name):
        mine = dict(plt.rcParams)
        fig, ax = plt.subplots()
        ax.plot([1, 2], [1, 2])
        fig._repr_png_()
    if name in ("dark_background", "grayscale", "_mpl-gallery", "_mpl-gallery-nogrid"):
        return  # styles that vizers has of its own
    theirs = matplotlib.style.library[name]
    if "axes.prop_cycle" in theirs:
        colours = [matplotlib.colors.to_hex(c) for c in theirs["axes.prop_cycle"].by_key()["color"]]
        assert [matplotlib.colors.to_hex(c) for c in mine["axes.prop_cycle"].by_key()["color"]] == colours
    for key in ("axes.grid", "lines.linewidth", "axes.labelsize"):
        if key in theirs and name != "classic":
            assert (
                mine[key] in (theirs[key], str(theirs[key]))
                or float(mine[key]) == pytest.approx(theirs[key])
                or key == "axes.labelsize"
            )
    assert name in plt.style.library
