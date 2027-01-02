"""Places given in other coordinates, and what things are cut to: each against what matplotlib says of the same."""

import io

import matplotlib
import numpy as np
import pytest

matplotlib.use("Agg")

import matplotlib.path as their_path
import matplotlib.pyplot as theirs
import matplotlib.transforms as their_transforms
from PIL import Image

import vizers.pyplot as plt
from vizers import patches, path, transforms

POINTS = np.array([[0.0, 0.0], [1.0, 2.0], [-3.0, 0.5]])


def pixels(fig):
    out = io.BytesIO()
    fig.savefig(out, format="png", facecolor="white", dpi=100)
    return np.asarray(Image.open(out).convert("RGB")).astype(int)


def both(build):
    """What `build` returns with the modules of vizers and with those of matplotlib."""
    return build(transforms, path), build(their_transforms, their_path)


@pytest.mark.parametrize(
    "build",
    [
        lambda t: t.Affine2D().scale(2, 3).translate(1, -1),
        lambda t: t.Affine2D().rotate_deg(30).skew_deg(10, 5),
        lambda t: t.Affine2D().rotate_deg_around(1, 2, 45) + t.Affine2D().scale(0.5),
        lambda t: (t.Affine2D().scale(2) + t.Affine2D().translate(3, 4)).inverted(),
        lambda t: t.blended_transform_factory(t.Affine2D().scale(2), t.Affine2D().translate(0, 5)),
        lambda t: t.BboxTransform(t.Bbox.unit(), t.Bbox.from_bounds(1, 2, 3, 4)),
        lambda t: t.BboxTransformFrom(t.Bbox.from_extents(1, 2, 5, 4)),
        lambda t: t.IdentityTransform(),
    ],
)
def test_steps_lead_where_those_of_matplotlib_do(build):
    ours, want = build(transforms), build(their_transforms)
    assert np.allclose(np.asarray(ours.transform(POINTS)), want.transform(POINTS))
    assert np.allclose(np.asarray(ours.inverted().transform(POINTS)), want.inverted().transform(POINTS))


def test_a_transform_changed_later_moves_what_follows_it():
    step = transforms.Affine2D()
    whole = step + transforms.Affine2D().translate(10, 0)
    frozen = whole.frozen()
    step.scale(2)
    assert np.allclose(np.asarray(whole.transform([1, 1])), [12, 2])
    assert np.allclose(np.asarray(frozen.transform([1, 1])), [11, 1])


def test_boxes():
    def of(t, _):
        a, b = t.Bbox([[0, 0], [4, 2]]), t.Bbox.from_bounds(1, 1, 5, 5)
        return [
            t.Bbox.union([a, b]).extents,
            t.Bbox.intersection(a, b).extents,
            a.expanded(2, 1).extents,
            a.padded(1).extents,
            a.shrunk(0.5, 0.5).extents,
            a.anchored("NE", b).extents,
            a.translated(1, 2).extents,
            a.transformed(t.Affine2D().scale(-1, 3)).extents,
            [a.contains(1, 1), a.contains(9, 1), a.overlaps(b), a.width, a.height, a.x0, a.ymax],
        ]

    for ours, want in zip(*both(of), strict=True):
        assert np.allclose(np.asarray(ours, float), np.asarray(want, float))


@pytest.mark.parametrize("scale", ["linear", "log"])
def test_places_of_a_chart(scale):
    fig, ax = plt.subplots()
    ax.set(xlim=(1, 100), ylim=(-1, 3), xscale=scale)
    points = np.array([[1, -1], [10, 1], [100, 3]])
    box = ax.get_window_extent()
    seen = np.asarray(ax.transData.transform(points))
    assert np.allclose(seen[0], [box.x0, box.y0]) and np.allclose(seen[2], [box.x1, box.y1])
    share = np.asarray(ax.transAxes.inverted().transform(seen))
    assert np.allclose(share, [[0, 0], [0.5 if scale == "log" else 1 / 11, 0.5], [1, 1]])
    assert np.allclose(np.asarray(ax.transData.inverted().transform(seen)), points)
    size = np.asarray(fig.get_size_inches()) * fig.dpi
    assert np.allclose(np.asarray(fig.transFigure.transform([[1, 1]])), [size])
    assert np.allclose(np.asarray(fig.dpi_scale_trans.transform([1, 2])), [fig.dpi, 2 * fig.dpi])


def test_data_moves_with_its_transform():
    def drawn(x, y, **more):
        fig, ax = plt.subplots()
        ax.set(xlim=(0, 10), ylim=(0, 10))
        ax.plot(x, y, **({"transform": more["by"](ax)} if more else {}))
        return pixels(fig)

    want = drawn([2, 6], [3, 9])
    by = lambda ax: transforms.Affine2D().scale(2, 3) + ax.transData
    assert np.abs(drawn([1, 3], [1, 3], by=by) - want).max() <= 2
    assert np.abs(drawn([0.2, 0.6], [0.3, 0.9], by=lambda ax: ax.transAxes) - want).max() <= 2
    assert (drawn([1, 3], [1, 3]) != want).any()


def test_limits_count_data_where_it_ends_up():
    limits = []
    for lib, t in (plt, transforms), (theirs, their_transforms):
        _, ax = lib.subplots()
        ax.plot([0, 1], [0, 1], transform=t.Affine2D().scale(5, 2) + ax.transData)
        ax.plot([0, 90], [0, 90], transform=ax.transAxes)
        limits.append([*ax.get_xlim(), *ax.get_ylim()])
    assert np.allclose(limits[0], limits[1], atol=0.3)


def test_things_are_cut_to_a_shape():
    fig, ax = plt.subplots()
    ax.set_axis_off()
    image = ax.imshow(np.zeros((10, 10)), cmap="gray", extent=(-1, 1, -1, 1))
    whole = (pixels(fig).sum(2) < 100).sum()
    image.set_clip_path(patches.Circle((0, 0), 1, transform=ax.transData))
    assert (pixels(fig).sum(2) < 100).sum() / whole == pytest.approx(np.pi / 4, abs=0.02)
    image.set_clip_path(None)
    image.set_clip_box(transforms.TransformedBbox(transforms.Bbox([[0, 0], [0.5, 1]]), ax.transAxes))
    assert (pixels(fig).sum(2) < 100).sum() / whole == pytest.approx(0.5, abs=0.02)


@pytest.mark.parametrize("format", ["svg", "pdf", "eps"])
def test_cuts_and_turns_go_to_every_format(format):
    fig, ax = plt.subplots()
    turn = transforms.Affine2D().rotate_deg(30) + ax.transData
    image = ax.imshow(np.arange(4).reshape(2, 2), extent=(0, 1, 0, 1), transform=turn)
    image.set_clip_path(patches.Circle((0, 0), 1, transform=ax.transData))
    out = io.BytesIO()
    fig.savefig(out, format=format)
    assert len(out.getvalue()) > 500


def outlines(t, p):
    return [
        p.Path([[0, 0], [1, 0], [1, 1]]),
        p.Path([[0, 0], [1, 0], [1, 1], [0, 0]], closed=True),
        p.Path([[0, 0], [1, 2], [2, 0], [3, 1], [4, 0]], [1, 3, 3, 2, 2]),
        p.Path.unit_circle(),
        p.Path.unit_regular_star(5),
        p.Path.arc(20, 200),
        p.Path.wedge(-30, 80),
        p.Path.arc(0, 360, 5),
        p.Path.unit_circle_righthalf(),
        p.Path.make_compound_path(p.Path.unit_rectangle(), p.Path.unit_circle()),
    ]


@pytest.mark.parametrize("at", range(10))
def test_paths(at):
    ours, want = (all_[at] for all_ in both(outlines))
    assert np.allclose(np.asarray(ours.vertices), want.vertices, atol=2e-3)
    assert (ours.codes is None) == (want.codes is None)
    if want.codes is not None:
        assert list(np.asarray(ours.codes)) == list(want.codes)
    assert np.allclose(np.asarray(ours.get_extents().extents), want.get_extents().extents, atol=1e-3)
    spots = np.random.default_rng(1).uniform(-1.5, 1.5, (200, 2))
    # Near a curve matplotlib is off: it takes a few lines for it.
    assert (np.asarray(ours.contains_points(spots)) != want.contains_points(spots)).mean() <= 0.03
