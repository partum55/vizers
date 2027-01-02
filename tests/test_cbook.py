"""The helpers of `vizers.cbook` against those of matplotlib."""

import pathlib

import numpy as np
import pytest
from matplotlib import cbook as theirs
from mpl_toolkits.mplot3d.axes3d import get_test_data

import vizers
from vizers import cbook
from vizers.mplot3d import axes3d

rng = np.random.default_rng(7)
GROUPS = [rng.normal(size=40), rng.normal(2, 3, size=25), [1.0, 1.0, 1.0, 1.0, 9.0]]


def same(mine, others):
    assert len(mine) == len(others)
    for a, b in zip(mine, others, strict=True):
        assert set(a) == set(b)
        for key in b:
            if key == "label":
                assert a[key] == b[key]
            else:
                np.testing.assert_allclose(np.asarray(a[key]), b[key], err_msg=key)


@pytest.mark.parametrize(
    "given", [{}, {"whis": (5, 95)}, {"whis": 0.5, "labels": ["a", "b", "c"]}, {"autorange": True}]
)
def test_statistics_of_boxes(given):
    same(cbook.boxplot_stats(GROUPS, **given), theirs.boxplot_stats(GROUPS, **given))


def test_medians_drawn_again_are_near():
    (mine,), (other,) = (c.boxplot_stats(GROUPS[0], bootstrap=5000) for c in (cbook, theirs))
    assert mine["cilo"] == pytest.approx(other["cilo"], abs=0.1)
    assert mine["cihi"] == pytest.approx(other["cihi"], abs=0.1)


@pytest.mark.parametrize(
    "given", [{}, {"method": ("GaussianKDE", 0.4), "points": 30}, {"quantiles": [[0.1], [0.5], [0.9]]}]
)
def test_statistics_of_violins(given):
    same(cbook.violin_stats(GROUPS, **given), theirs.violin_stats(GROUPS, **given))


def test_a_density_of_your_own():
    (one,) = cbook.violin_stats([1.0, 2.0, float("nan")], lambda x, at: at * len(x), points=3)
    assert one["vals"].tolist() == [2.0, 3.0, 4.0]


def test_an_empty_group():
    assert np.isnan(cbook.boxplot_stats([[1, 2], []])[1]["med"])
    assert len(cbook.violin_stats([[1, 2], []])[1]["vals"]) == 0


def test_wrong_counts_are_refused():
    with pytest.raises(ValueError, match="3 groups and 1 labels"):
        cbook.boxplot_stats(GROUPS, labels=["a"])
    with pytest.raises(ValueError, match="quantiles for 1"):
        cbook.violin_stats(GROUPS, quantiles=[[0.5]])


def test_sample_data_of_an_installed_matplotlib():
    hills = "axes_grid/bivariate_normal.npy"
    np.testing.assert_allclose(np.asarray(cbook.get_sample_data(hills)), theirs.get_sample_data(hills), atol=1e-12)
    np.testing.assert_array_equal(
        np.asarray(cbook.get_sample_data("topobathy.npz")["topo"]), theirs.get_sample_data("topobathy.npz")["topo"]
    )
    for name in ("Stocks.csv", "s1045.ima.gz", "eeg.dat"):
        with cbook.get_sample_data(name) as mine, theirs.get_sample_data(name) as other:
            assert mine.read() == other.read()
    assert cbook.get_sample_data("eeg.dat", asfileobj=False) == theirs.get_sample_data("eeg.dat", asfileobj=False)
    assert pathlib.Path(vizers.get_data_path()).name == "mpl-data"


def test_sample_data_elsewhere(monkeypatch, tmp_path):
    monkeypatch.setenv("VIZERS_DATA_PATH", str(tmp_path))
    assert vizers.get_data_path() == str(tmp_path)
    with pytest.raises(FileNotFoundError, match="VIZERS_DATA_PATH"):
        cbook.get_sample_data("eeg.dat")
    (tmp_path / "sample_data").mkdir()
    (tmp_path / "sample_data/a.csv").write_text("1,2")
    with cbook.get_sample_data("a.csv") as file:
        assert file.read() == "1,2"
    assert cbook.get_sample_data("axes_grid/bivariate_normal.npy").shape == (15, 15)


def test_runs_steps_and_points_between():
    mask = [True, True, False, True, False, False, True]
    assert cbook.contiguous_regions(mask) == theirs.contiguous_regions(mask)
    assert cbook.contiguous_regions([]) == []
    x, y = np.arange(4.0), np.array([3.0, 1.0, 2.0, 5.0])
    for name in ("pts_to_prestep", "pts_to_poststep", "pts_to_midstep"):
        np.testing.assert_array_equal(np.asarray(getattr(cbook, name)(x, y, -y)), getattr(theirs, name)(x, y, -y))
    for rows in (y, np.column_stack([x, y])):
        mine = cbook.simple_linear_interpolation(rows, 4)
        np.testing.assert_allclose(np.asarray(mine), theirs.simple_linear_interpolation(rows, 4))


def test_lists_and_words():
    assert list(cbook.flatten(("a", [1, [2, None]], "bc"))) == ["a", 1, 2, None, "bc"]
    assert repr(cbook.silent_list("Line2D", [1, 2])) == "<a list of 2 Line2D objects>"
    for words in ("$x$", "a $b$ c", "3 \\$", "none"):
        assert cbook.is_math_text(words) == bool(theirs.is_math_text(words))
    assert cbook.strip_math("$\\mathdefault{10}$") == theirs.strip_math("$\\mathdefault{10}$") == "10"


def test_callbacks():
    said, calls = [], cbook.CallbackRegistry(["moved"])
    number = calls.connect("moved", said.append)
    calls.process("moved", 1)
    calls.disconnect(number)
    calls.process("moved", 2)
    assert said == [1]
    with pytest.raises(ValueError, match="there is no 'turned'"):
        calls.connect("turned", print)


def test_data_to_try_space_with():
    for mine, other in zip(axes3d.get_test_data(0.3), get_test_data(0.3), strict=True):
        np.testing.assert_allclose(np.asarray(mine), other, atol=1e-12)
