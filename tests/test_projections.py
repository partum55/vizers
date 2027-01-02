"""Maps of the earth, and projections of your own: the names of `matplotlib.projections`."""

import io
import warnings

import numpy as np
import pytest

import vizers.pyplot as plt
from vizers import axis, projections, spines
from vizers.axes import Axes
from vizers.patches import Circle
from vizers.projections import geo, polar
from vizers.ticker import FixedLocator
from vizers.transforms import Affine2D, BboxTransformTo, Transform

MAPS = ["aitoff", "hammer", "lambert", "mollweide"]


@pytest.fixture(autouse=True)
def close():
    yield
    plt.close("all")


def svg(fig):
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    return out.getvalue()


@pytest.mark.parametrize("name", MAPS)
def test_places_on_a_map_are_those_of_matplotlib(name):
    import matplotlib.projections.geo as theirs

    places = np.array([[lon, lat] for lon in (-2.5, -1, 0, 0.7, 3) for lat in (-1.2, -0.4, 0, 0.9)], dtype=float)
    kind = f"{name.capitalize()}Transform"
    rest = (0.3, 0.2) if name == "lambert" else ()
    ours = getattr(getattr(geo, f"{name.capitalize()}Axes"), kind)(*rest, 60)
    wanted = getattr(getattr(theirs, f"{name.capitalize()}Axes"), kind)(*rest, 60).transform(places)
    found = np.asarray(ours.transform(places))
    assert found == pytest.approx(wanted, abs=2e-3)
    assert np.asarray(ours.inverted().transform(found)) == pytest.approx(places, abs=1e-3)


@pytest.mark.parametrize("name", MAPS)
def test_a_map(name):
    ax = plt.figure().add_subplot(projection=name)
    assert ax.name == name and isinstance(ax, projections.get_projection_class(name)) and list(ax.spines) == ["geo"]
    assert ax.get_xlim() == pytest.approx((-np.pi, np.pi)) and ax.get_ylim() == pytest.approx((-np.pi / 2, np.pi / 2))
    ax.plot([-1, 1], [0.5, 0.5])
    usual = svg(ax.figure)
    ax.set_longitude_grid(60)
    ax.set_latitude_grid(45)
    assert np.degrees(ax.get_xticks()) == pytest.approx([-120, -60, 0, 60, 120])
    fewer = svg(ax.figure)
    ax.set_longitude_grid_ends(30)
    assert len({usual, fewer, svg(ax.figure)}) == 3
    for call in (ax.set_xlim, ax.set_ylim):
        with pytest.raises(TypeError):
            call(0, 1)
    with pytest.raises(NotImplementedError):
        ax.set_yscale("log")
    assert ax.format_coord(np.radians(24), np.radians(-50)) == "50°S, 24°E"
    ax.clear()
    assert ax.get_xlim() == pytest.approx((-np.pi, np.pi))


def test_a_map_from_above_a_place():
    ax = plt.figure().add_subplot(projection="lambert", center_longitude=0.4, center_latitude=0.9)
    x, y = ax.transAxes.inverted().transform(ax.transData.transform((0.4, 0.9)))
    assert (x, y) == pytest.approx((0.5, 0.5))


def test_the_names_of_projections():
    assert projections.get_projection_names() == sorted([*MAPS, "3d", "polar", "rectilinear"])
    assert projections.get_projection_class() is Axes and polar.PolarAxes is projections.PolarAxes
    with pytest.raises(ValueError):
        projections.get_projection_class("globe")
    with pytest.raises(TypeError):
        projections.register_projection(type("Plain", (), {"name": "plain"}))


def test_polar_places():
    there = polar.PolarTransform()
    assert np.asarray(there.transform([[np.pi / 2, 2.0]]))[0] == pytest.approx([0, 2], abs=1e-12)
    assert np.asarray(there.inverted().transform([[0.0, 2.0]]))[0] == pytest.approx([np.pi / 2, 2])


class Lean(Axes):
    """`x` leans to the right with the height."""

    name = "test_lean"

    def _set_lim_and_transforms(self):
        super()._set_lim_and_transforms()
        self.transData = self.transScale + self.transLimits + Affine2D().skew_deg(30, 0) + self.transAxes


class Square(Transform):
    def transform_non_affine(self, values):
        x, y = np.asarray(values).T
        return np.column_stack([x, y**2])

    def inverted(self):
        return Root()


class Root(Transform):
    def transform_non_affine(self, values):
        x, y = np.asarray(values).T
        return np.column_stack([x, np.sqrt(np.maximum(y, 0))])

    def inverted(self):
        return Square()


class Disc(Axes):
    name = "test_disc"

    def _set_lim_and_transforms(self):
        self.transAxes = BboxTransformTo(self.bbox)
        self.transData = Square() + self.transAxes

    def _gen_axes_patch(self):
        return Circle((0.5, 0.5), 0.5)

    def _gen_axes_spines(self):
        return {"edge": spines.Spine.circular_spine(self, (0.5, 0.5), 0.5)}


def test_a_projection_that_leans():
    projections.register_projection(Lean)
    fig, ax = plt.subplots(subplot_kw={"projection": "test_lean"})
    ax.set(xlim=(0, 10), ylim=(0, 1))
    ax.plot([2, 2], [0, 1])
    (x0, _), (x1, _) = ax.transAxes.inverted().transform(ax.transData.transform([(2, 0), (2, 1)]))
    assert (x0, x1) == pytest.approx((0.2, 0.2 + np.tan(np.radians(30))))
    assert svg(fig)


def test_a_projection_with_an_edge():
    projections.register_projection(Disc)
    ax = plt.figure().add_subplot(projection="test_disc")
    assert list(ax.spines) == ["edge"]
    ax.set(xlim=(0, 1), ylim=(0, 1), aspect=1)
    ax.xaxis.set_major_locator(FixedLocator([0.5]))
    ax.plot([0.2, 0.8], [0.5, 0.5])
    assert ax.transAxes.inverted().transform(ax.transData.transform((0.5, 0.5))) == pytest.approx((0.5, 0.25))
    assert svg(ax.figure)


def test_a_drawing_of_ones_own_is_refused_aloud():
    class Mine(axis.XAxis):
        pass

    class Own(Lean):
        name = "test_own"

        def _init_axis(self):
            self.xaxis, self.yaxis = Mine(self), axis.YAxis(self)

    projections.register_projection(Own)
    with pytest.warns(UserWarning, match="Mine"):
        plt.figure().add_subplot(projection="test_own")
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        projections.register_projection(Lean)
        plt.figure().add_subplot(projection="test_lean")


def test_the_ground_has_the_shape_of_the_chart():
    fig = plt.figure()
    earth = fig.add_subplot(projection="hammer")
    left, right, bottom, top = (earth.patch.get_window_extent().extents[i] for i in (0, 2, 1, 3))
    place = earth.get_window_extent()
    assert (left, right, bottom, top) == pytest.approx((place.x0, place.x1, place.y0, place.y1))
    corner, middle = (place.x0 + 2, place.y0 + 2), (left + right, bottom + top)
    assert not earth.patch.contains_point(corner)
    assert earth.patch.contains_point(tuple(v / 2 for v in middle))


@pytest.mark.parametrize("size", [(6, 6), (6.5875, 6.2125), (5, 4), (7.3, 3.1)])
def test_the_ends_of_a_leaning_chart_have_their_numbers(size):
    projections.register_projection(Lean)
    fig, ax = plt.subplots(subplot_kw={"projection": "test_lean"}, figsize=size)
    ax.plot([-20, 0, 10], [200, 500, 900])
    ax.set_ylim(1050, 100)
    ax.set_xlim(-50, 50)
    ax.grid(False)
    ax.set_yticks([200, 500])
    without = svg(fig)
    ax.set_yticks([100, 200, 500])
    assert len(svg(fig)) > len(without)
