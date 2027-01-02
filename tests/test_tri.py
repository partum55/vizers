"""What lies between values at the points of triangles, and triangles made finer, against matplotlib."""

import matplotlib.tri as mtri
import numpy as np
import pytest

from vizers import tri

RNG = np.random.default_rng(3)
X, Y = RNG.uniform(-2, 2, 60), 10 * RNG.uniform(-1, 1, 60)
Z = X * np.exp(-(X**2) - (Y / 5) ** 2)
GRID = np.meshgrid(np.linspace(-2.2, 2.2, 23), np.linspace(-11, 11, 19))


def both(mask=False):
    """The same triangles of vizers and of matplotlib."""
    theirs = mtri.Triangulation(X, Y)
    if mask:
        theirs.set_mask(np.arange(len(theirs.triangles)) % 7 == 0)
    return tri.Triangulation(X, Y, theirs.triangles, theirs.mask), theirs


def same(ours, theirs, near=1e-6):
    ours = np.ma.masked_invalid(np.asarray(ours.filled(np.nan) if hasattr(ours, "filled") else ours, dtype=float))
    theirs = np.ma.masked_invalid(np.ma.filled(np.ma.asarray(theirs, dtype=float), np.nan))
    assert ours.shape == theirs.shape
    assert (np.ma.getmaskarray(ours) == np.ma.getmaskarray(theirs)).all()
    np.testing.assert_allclose(ours.compressed(), theirs.compressed(), atol=near)


@pytest.mark.parametrize("mask", [False, True])
def test_heights_between_points(mask):
    ours, theirs = both(mask)
    steep = np.sin(X), np.cos(Y)
    for make in (
        lambda m, t: m.LinearTriInterpolator(t, Z),
        lambda m, t: m.CubicTriInterpolator(t, Z),
        lambda m, t: m.CubicTriInterpolator(t, Z, kind="geom"),
        lambda m, t: m.CubicTriInterpolator(t, Z, kind="user", dz=steep),
    ):
        a, b = make(tri, ours), make(mtri, theirs)
        same(a(*GRID), b(*GRID))
        for p, q in zip(a.gradient(*GRID), b.gradient(*GRID)):
            same(p, q, 1e-5)


def test_smooth_heights_go_through_the_points():
    ours, _ = both()
    found = tri.CubicTriInterpolator(ours, Z)(X * (1 - 1e-9), Y * (1 - 1e-9))
    same(found, Z)
    with pytest.raises(ValueError):
        tri.CubicTriInterpolator(ours, Z, kind="user")
    with pytest.raises(ValueError):
        tri.CubicTriInterpolator(ours, Z, kind="magic")
    with pytest.raises(ValueError):
        tri.LinearTriInterpolator(ours, Z[:-1])


def test_the_triangle_of_a_point():
    ours, theirs = both(True)
    a, b = ours.get_trifinder()(*GRID), theirs.get_trifinder()(*GRID)
    assert a.tolist() == b.tolist()
    assert ours.get_trifinder()(50.0, 50.0) == -1


def test_finer_triangles():
    ours, theirs = both()
    a, owners = tri.UniformTriRefiner(ours).refine_triangulation(return_tri_index=True, subdiv=2)
    b, their_owners = mtri.UniformTriRefiner(theirs).refine_triangulation(return_tri_index=True, subdiv=2)
    same(a.x, b.x, 1e-12)
    assert a.triangles.tolist() == b.triangles.tolist()
    assert owners.tolist() == their_owners.tolist()
    a, z = tri.UniformTriRefiner(ours).refine_field(Z, subdiv=3)
    b, their_z = mtri.UniformTriRefiner(theirs).refine_field(Z, subdiv=3)
    assert len(a.triangles) == 64 * len(ours.triangles)
    same(z, their_z)
    masked, _ = both(True)
    finer = tri.UniformTriRefiner(masked).refine_triangulation(subdiv=1)
    assert finer.mask.sum() == 4 * masked.mask.sum()


@pytest.mark.parametrize("mask", [False, True])
def test_thin_triangles_at_the_border(mask):
    ours, theirs = map(lambda p: p[0](p[1]), zip((tri.TriAnalyzer, mtri.TriAnalyzer), both(mask)))
    same(ours.scale_factors, theirs.scale_factors, 1e-12)
    for rescale in (True, False):
        same(ours.circle_ratios(rescale), theirs.circle_ratios(rescale), 1e-9)
        for least in (0.01, 0.1, 0.3):
            assert ours.get_flat_tri_mask(least, rescale).tolist() == theirs.get_flat_tri_mask(least, rescale).tolist()


def test_planes_of_triangles():
    ours, theirs = both()
    same(ours.calculate_plane_coefficients(Z), theirs.calculate_plane_coefficients(Z), 1e-7)
