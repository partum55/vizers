import io
import pathlib
import subprocess
import sys
import xml.etree.ElementTree as ET

import numers as nm
import numpy as np
import pytest
from PIL import Image

import vizers
import vizers.pyplot as plt


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    plt.style.use("simple")


def pixels(fig, **kwargs):
    out = io.BytesIO()
    fig.savefig(out, **kwargs)
    return Image.open(out)


def svg(fig, **kwargs):
    out = io.BytesIO()
    fig.savefig(out, format="svg", **kwargs)
    return ET.fromstring(out.getvalue())


def words(fig, **kwargs):
    return [e.get("aria-label") for e in svg(fig, **kwargs).iter() if e.get("aria-label")]


def colors(fig, **kwargs):
    image = pixels(fig, dpi=72, **kwargs).convert("RGBA")
    return {c for _, c in image.getcolors(1 << 24)}


def test_a_png_is_transparent_unless_asked():
    fig, ax = plt.subplots(figsize=(4, 3))
    ax.plot([1, 2], [3, 4])
    image = pixels(fig)
    assert image.mode == "RGBA" and image.size == (800, 600)
    assert image.getpixel((0, 0))[3] == 0
    assert round(image.info["dpi"][0]) == 200
    assert pixels(fig, transparent=False).getpixel((0, 0)) == (255, 255, 255, 255)
    assert pixels(fig, facecolor="#102030").getpixel((0, 0)) == (16, 32, 48, 255)
    assert pixels(fig, style="dark", transparent=False).getpixel((0, 0)) == (0x16, 0x18, 0x1D, 255)


def test_files(tmp_path):
    fig, ax = plt.subplots()
    ax.bar(["Львів"], [1])
    for name in ("a.png", "b.svg"):
        fig.savefig(tmp_path / name)
    assert (tmp_path / "a.png").read_bytes().startswith(b"\x89PNG")
    assert "Львів" in (tmp_path / "b.svg").read_text("utf-8")
    fig.savefig(str(tmp_path / "bare"))
    assert (tmp_path / "bare.png").exists()
    with pytest.raises(ValueError, match="does not write"):
        fig.savefig(tmp_path / "c.docx")
    with pytest.raises(OSError):
        fig.savefig(tmp_path / "no" / "such.png")


def test_words_are_escaped_and_cyrillic():
    fig, ax = plt.subplots()
    ax.plot([1, 2], label="<A> & «Б»")
    ax.set_title("Їжак, ґанок і Є")
    ax.legend()
    assert {"<A> & «Б»", "Їжак, ґанок і Є"} <= set(words(fig))


def test_styles():
    assert plt.style.available == ["simple", "dark", "mono", "minimal"]
    for name in plt.style.available:
        fig, ax = plt.subplots(style=name)
        ax.bar([1], [1])
        assert pixels(fig).size[0] == 1280
    plt.style.use("mono")
    fig, ax = plt.subplots()
    ax.bar([1], [1])
    assert (0x19, 0x19, 0x19, 255) in colors(fig)
    with plt.style.context("dark"):
        inside = plt.figure()
    assert inside._core.style == "dark" and plt.figure()._core.style == "mono"
    with pytest.raises(ValueError, match="minimal"):
        plt.style.use("gothic")


def test_a_style_of_your_own():
    style = {"base": "dark", "colors": ["#0057b7", "#ffd700"], "bar_width": 0.9, "grid": None}
    fig, ax = plt.subplots(style=style)
    ax.bar([1, 2], [1, 2])
    ax.bar([3, 4], [1, 2])
    assert {(0, 0x57, 0xB7, 255), (0xFF, 0xD7, 0, 255)} <= colors(fig)
    with pytest.raises(ValueError, match="sparkle"):
        plt.figure(style={"sparkle": 1})


def test_own_colours_leave_the_cycle_alone():
    fig, ax = plt.subplots()
    ax.bar([1], [1], color="#123456")
    ax.bar([2], [1])
    assert {(0x12, 0x34, 0x56, 255), (0x2A, 0x78, 0xD6, 255)} <= colors(fig)


def test_minimal_writes_the_values():
    fig, ax = plt.subplots(style="minimal")
    ax.bar(["K", "L"], [21, 29.5])
    assert {"21", "29.5", "K", "L"} == set(words(fig))
    fig, ax = plt.subplots(style="minimal")
    ax.plot([1, 12], [12, 64], label="A")
    ax.legend()
    assert {"A 64", "12", "1"} == set(words(fig))


def test_the_legend():
    fig, ax = plt.subplots()
    ax.plot([1, 2], label="one")
    ax.plot([2, 1], label="_hidden")
    assert "one" not in words(fig)
    ax.legend()
    assert "one" in words(fig) and "_hidden" not in words(fig)
    with pytest.raises(ValueError, match="nowhere"):
        ax.legend(loc="nowhere")


def test_a_grid_of_charts():
    fig, axes = plt.subplots(2, 3)
    assert axes.shape == (2, 3) and len(axes) == 2 and axes.size == 6
    assert axes[1, 2] is axes[1][2] is list(axes.flat)[5] is axes.ravel()[-1]
    assert axes[:, 0].shape == (2,) and axes[0, 1:].shape == (2,) and axes[:, 1:].shape == (2, 2)
    assert plt.subplots(3, 1)[1].shape == (3,)
    assert plt.subplots(squeeze=False)[1].shape == (1, 1)
    with pytest.raises(ValueError):
        fig.add_subplot(2, 2, 5)


def test_shared_axes():
    fig, (a, b) = plt.subplots(2, 1, sharex=True)
    a.plot([0, 100], [0, 1])
    b.plot([0, 1], [0, 1])
    assert a.get_xlim() == b.get_xlim()
    assert words(fig).count("100") == 1


@pytest.mark.parametrize("bins", [1, 7, [0.0, 0.5, 2.0], np.linspace(-2, 2, 9)])
@pytest.mark.parametrize("density", [False, True])
def test_histograms_are_numpys(bins, density):
    data = np.random.default_rng(3).normal(size=1000)
    counts, edges, _ = plt.hist(data, bins, density=density)
    expected = np.histogram(data, bins, density=density)
    np.testing.assert_allclose(np.asarray(counts), expected[0], rtol=1e-12)
    np.testing.assert_allclose(np.asarray(edges), expected[1], rtol=1e-12)


@pytest.mark.parametrize(
    "data",
    [
        [1, 2, 3],
        (1.0, 2.0, 3.0),
        range(1, 4),
        iter([1, 2, 3]),
        np.array([1, 2, 3], dtype=np.int8),
        np.array([1, 9, 2, 9, 3], dtype=np.float32)[::2],
        nm.array([1, 2, 3]),
    ],
)
def test_data_of_all_kinds(data):
    fig, ax = plt.subplots()
    ax.plot(data)
    other, ax = plt.subplots()
    ax.plot([1, 2, 3])
    assert pixels(fig).tobytes() == pixels(other).tobytes()


def test_wrong_arguments():
    ax = plt.subplots()[1]
    with pytest.raises(ValueError, match="3.*2"):
        ax.plot([1, 2, 3], [1, 2])
    with pytest.raises(ValueError, match="bluish"):
        ax.plot([1, 2], color="bluish")
    with pytest.raises(TypeError, match="sparkle"):
        ax.plot([1, 2], sparkle=True)
    with pytest.raises(TypeError, match="one string"):
        ax.plot("abc")
    with pytest.raises(ValueError):
        ax.scatter([1, 2, 3], [1, 2, 3], s=[1, 2])
    with pytest.raises(ValueError):
        ax.hist([1, 2], bins=0)
    with pytest.raises(ValueError):
        plt.figure(figsize=(0, 1))


def test_what_was_refused_is_not_drawn():
    fig, ax = plt.subplots()
    empty = pixels(fig).tobytes()
    with pytest.raises(ValueError):
        ax.bar([1, 2], [1, 2], color=["r", "bluish"])
    with pytest.raises(ValueError):
        ax.plot([1, 2], color="bluish")
    ax.set_xlim(0, 1)
    ax.set_ylim(0, 1)
    assert pixels(fig).tobytes() == empty


def test_long_lines():
    x = np.linspace(0, 100, 200_000)
    fig, ax = plt.subplots()
    ax.plot(x, np.sin(x))
    assert pixels(fig).size == (1280, 800)


def test_a_notebook_gets_a_picture_on_a_slide():
    fig = plt.subplots(style="dark")[0]
    assert Image.open(io.BytesIO(fig._repr_png_())).getpixel((0, 0)) == (0x16, 0x18, 0x1D, 255)


def test_importing_does_not_need_numpy():
    code = "import sys, vizers.pyplot as plt; plt.plot([1, 2]); assert 'numpy' not in sys.modules"
    subprocess.run([sys.executable, "-c", code], check=True)


def test_version():
    text = (pathlib.Path(__file__).parent.parent / "pyproject.toml").read_text("utf-8")
    assert f'version = "{vizers.__version__}"' in text
