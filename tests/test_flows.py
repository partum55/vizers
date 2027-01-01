"""Streams, triangles and signals, against matplotlib."""

import io

import matplotlib as mpl
import matplotlib.pyplot as mplt
import matplotlib.tri as mtri
import numpy as np
import pytest
from matplotlib import mlab
from PIL import Image

import vizers.pyplot as plt
from vizers.tri import Triangulation

mpl.use("Agg")

Y, X = np.mgrid[-3:3:40j, -3:3:50j]
FIELDS = {
    "a saddle": (-1 - X**2 + Y, 1 + X - Y**2),
    "round": (-Y, X + 0.2),
    "all one way": (np.ones_like(X), np.zeros_like(X)),
    "with gaps": (np.where(np.hypot(X, Y) < 1, np.nan, -Y), X),
}
RNG = np.random.default_rng(11)
SIGNAL = np.sin(np.arange(1500) * 0.3) + RNG.normal(0, 0.4, 1500)
OTHER = np.roll(SIGNAL, 7) + RNG.normal(0, 0.8, 1500)
PX, PY = RNG.uniform(0, 10, 90), RNG.uniform(0, 7, 90)
PZ = np.sin(PX / 2) * PY


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    mplt.close("all")


def both(draw):
    """What the same call gives in vizers and in matplotlib."""
    return draw(plt.figure().add_subplot()), draw(mplt.figure().add_subplot())


def close(ours, theirs, **how):
    np.testing.assert_allclose(np.asarray(ours), np.asarray(theirs), **how)


# ------------------------------------------------------------------------------------------------------------- streams


@pytest.mark.parametrize(
    "given",
    [
        {},
        {"density": 0.5},
        {"density": [0.4, 1.5], "minlength": 0.3},
        {"integration_direction": "forward", "maxlength": 1.0},
        {"start_points": [[0, 1], [1, -1], [-2, 2]], "broken_streamlines": False},
        {"integration_max_step_scale": 2.0, "integration_max_error_scale": 3.0},
    ],
    ids=range(6),
)
@pytest.mark.parametrize("field", FIELDS)
def test_streams_go_where_those_of_matplotlib_go(field, given):
    u, v = FIELDS[field]
    with np.errstate(all="ignore"):
        ours, theirs = both(lambda ax: ax.streamplot(X, Y, u, v, **given).lines.get_segments())
    assert len(ours) == len(theirs)
    # Lines that go one way only begin at their starting point here, and a step later there.
    later = int(given.get("integration_direction") == "forward")
    for a, b in zip(ours, theirs):
        close(a[later:], b, atol=1e-7)


def test_colours_and_widths_along_streams():
    u, v = FIELDS["a saddle"]
    fig, ax = plt.subplots()
    speed = np.hypot(u, v)
    found = ax.streamplot(X[0], Y[:, 0], u, v, color=speed, linewidth=speed / 3, cmap="viridis")
    assert found.lines.get_clim() == pytest.approx((speed.min(), speed.max()))
    fig.colorbar(found.lines)
    fig.savefig(io.BytesIO())
    # One colour has no numbers, and so no colour bar.
    plain = ax.streamplot(X[0], Y[:, 0], u, v, color="red")
    with pytest.raises(ValueError, match="no numbers"):
        fig.colorbar(plain.lines)
    with pytest.raises(ValueError, match="same grid"):
        ax.streamplot(X[0], Y[:, 0], u, v, color=speed[1:])
    with pytest.raises(ValueError, match="equal steps"):
        ax.streamplot(X[0] ** 3, Y[:, 0], u, v)
    with pytest.raises(NotImplementedError):
        ax.streamplot(X[0], Y[:, 0], u, v, arrowstyle="fancy")


# ----------------------------------------------------------------------------------------------------------- triangles


def corners(found):
    return sorted(tuple(sorted(t)) for t in np.asarray(found.triangles).tolist())


def test_triangles_are_those_of_matplotlib():
    ours, theirs = Triangulation(PX, PY), mtri.Triangulation(PX, PY)
    assert corners(ours) == corners(theirs)
    assert sorted(map(sorted, ours.edges.tolist())) == sorted(map(sorted, theirs.edges.tolist()))
    # The neighbours are beside the same sides.
    given = Triangulation(PX, PY, theirs.triangles)
    close(given.triangles, mtri.Triangulation(PX, PY, theirs.triangles).triangles)
    close(given.neighbors, mtri.Triangulation(PX, PY, theirs.triangles).neighbors)
    mask = np.arange(len(theirs.triangles)) % 3 == 0
    given.set_mask(mask)
    close(given.get_masked_triangles(), theirs.triangles[~mask])
    with pytest.raises(ValueError):
        Triangulation([0, 1, 2], [0, 1, 2])  # all on one line
    with pytest.raises(ValueError):
        Triangulation([0, 1, 2], [0, 1, 0], [[0, 1, 5]])


def lines_by_level(found):
    """All ends of contour lines, sorted, for each level."""
    return [np.array(sorted(map(tuple, np.round(path.vertices, 6)))) for path in found.get_paths()]


@pytest.mark.parametrize("filled", [False, True])
def test_contours_have_the_levels_of_matplotlib(filled):
    name = "tricontourf" if filled else "tricontour"
    ours, theirs = both(lambda ax: getattr(ax, name)(PX, PY, PZ))
    close(ours.levels, theirs.levels)
    ours, theirs = both(lambda ax: getattr(ax, name)(PX, PY, PZ, [-3, 0, 2.5]))
    close(ours.levels, theirs.levels)


def picture(fig, **given):
    out = io.BytesIO()
    fig.savefig(out, **given)
    return np.asarray(Image.open(out).convert("RGBA")).astype(int)


def bare(module, size=4):
    """A chart without anything around it. That of vizers has 8 points of room."""
    room = 16 / 72 if module is plt else 0
    fig = module.figure(figsize=(size + room, size + room))
    ax = fig.add_subplot() if room else fig.add_axes([0, 0, 1, 1])
    ax.axis("off")
    return fig, ax


CORNERS = mtri.Triangulation(PX, PY).triangles
SPAN = (1, 9), (1, 6)
COLOURS = {
    "flat": (lambda ax: ax.tripcolor(PX, PY, PZ, cmap="viridis"), SPAN),
    "gouraud": (lambda ax: ax.tripcolor(PX, PY, PZ, cmap="viridis", shading="gouraud"), SPAN),
    "faces": (
        lambda ax: ax.tripcolor(PX, PY, CORNERS, facecolors=np.arange(len(CORNERS)), cmap="viridis"),
        SPAN,
    ),
    "tricontourf": (lambda ax: ax.tricontourf(PX, PY, PZ, 6, cmap="viridis"), SPAN),
    "pcolormesh": (
        lambda ax: ax.pcolormesh(X[::8, ::8], Y[::8, ::8], (X * Y)[::8, ::8], cmap="viridis", shading="gouraud"),
        ((-2.9, 1.5), (-2.9, 1)),
    ),
}


@pytest.mark.parametrize("name", COLOURS)
def test_colours_are_where_matplotlib_has_them(name):
    draw, span = COLOURS[name]
    images = []
    for module in (plt, mplt):
        fig, ax = bare(module)
        draw(ax)
        ax.set_xlim(*span[0])
        ax.set_ylim(*span[1])
        edge = round(8 * 100 / 72) if module is plt else 0
        background = {"transparent": False} if module is plt else {"facecolor": "white"}
        images.append(picture(fig, dpi=100, **background)[edge : edge + 400, edge : edge + 400, :3])
    off = np.abs(images[0] - images[1]).max(axis=-1)
    # Edges are smooth in one and not in the other.
    assert np.median(off) <= 3
    assert (off > 24).mean() < 0.06


def test_lines_and_points_of_triangles_are_one_series():
    ax = plt.figure().add_subplot()
    lines = ax.triplot(PX, PY, "o-")
    assert len(lines) == 2
    assert len(ax.triplot(Triangulation(PX, PY), color="red")) == 1
    after = ax.plot([1, 2], [1, 2])[0]
    assert ax.figure._core.data(0, lines[1]._index)[0] == pytest.approx(PX)
    assert after._index == 3
    with pytest.raises(TypeError):
        ax.triplot(PX)
    with pytest.raises(ValueError, match="numbers for"):
        ax.tripcolor(PX, PY, PZ[1:])
    with pytest.raises(ValueError):
        ax.tripcolor(PX, PY, PZ, shading="smooth")


# ------------------------------------------------------------------------------------------------------------- signals

SPECTRA = [
    {},
    {"NFFT": 200, "Fs": 50, "noverlap": 90},
    {"NFFT": 128, "noverlap": 32, "pad_to": 300, "sides": "twosided"},
    {"NFFT": 127, "noverlap": 0, "sides": "twosided", "detrend": "mean"},
    {"detrend": "linear", "scale_by_freq": False, "window": mlab.window_none},
    {"window": np.hamming(256), "Fc": 100},
]


@pytest.mark.parametrize("given", SPECTRA, ids=range(len(SPECTRA)))
@pytest.mark.parametrize("name", ["psd", "csd", "cohere", "specgram"])
def test_spectra_of_pieces(name, given):
    signals = (SIGNAL, OTHER) if name in ("csd", "cohere") else (SIGNAL,)
    ours, theirs = both(lambda ax: getattr(ax, name)(*signals, **given))
    n = 3 if name == "specgram" else 2
    for a, b in zip(ours[:n], theirs[:n]):
        a, b = np.array(a), np.array(b)
        if name == "cohere" and given.get("detrend") in ("mean", "linear"):
            a[len(a) // 2 * (a[0] < 0)] = b[
                len(a) // 2 * (b[0] < 0)
            ]  # without a mean there is nothing at zero to compare
        close(a, b, rtol=1e-7, atol=1e-10)


@pytest.mark.parametrize("mode", ["psd", "magnitude", "angle", "phase"])
def test_modes_of_a_specgram(mode):
    ours, theirs = both(lambda ax: ax.specgram(SIGNAL, NFFT=64, noverlap=32, mode=mode))
    close(ours[0], theirs[0], atol=1e-8)
    assert ours[3].get_clim() == pytest.approx(theirs[3].get_clim())


@pytest.mark.parametrize("name", ["magnitude_spectrum", "angle_spectrum", "phase_spectrum"])
@pytest.mark.parametrize("given", [{}, {"Fs": 10, "pad_to": 2000}, {"sides": "twosided"}], ids=range(3))
def test_spectra_of_whole_signals(name, given):
    ours, theirs = both(lambda ax: getattr(ax, name)(SIGNAL[:601], **given))
    close(ours[1], theirs[1])
    off = np.asarray(ours[0]) - theirs[0]
    if name == "angle_spectrum":
        off = (off + np.pi) % (2 * np.pi) - np.pi  # half a turn is as far both ways
    close(off, 0, atol=1e-8)
    close(ours[2].get_ydata(), ours[0])


@pytest.mark.parametrize(
    "given", [{}, {"maxlags": None}, {"normed": False, "maxlags": 30}, {"detrend": mlab.detrend_mean}]
)
def test_signals_that_are_moved(given):
    for draw in (lambda ax: ax.xcorr(SIGNAL, OTHER, **given), lambda ax: ax.acorr(SIGNAL, **given)):
        ours, theirs = both(draw)
        close(ours[0], theirs[0])
        close(ours[1], theirs[1], atol=1e-9)


def test_signals_that_make_no_sense():
    ax = plt.figure().add_subplot()
    with pytest.raises(ValueError):
        ax.psd(SIGNAL, NFFT=64, noverlap=64)
    with pytest.raises(ValueError):
        ax.cohere(SIGNAL[:300], OTHER[:300])
    with pytest.raises(ValueError):
        ax.specgram(SIGNAL, mode="angle", scale="dB")
    with pytest.raises(ValueError):
        ax.specgram(SIGNAL, mode="complex")
    with pytest.raises(ValueError):
        ax.xcorr(SIGNAL, OTHER[1:])
    with pytest.raises(NotImplementedError):
        ax.psd(SIGNAL + 1j)
