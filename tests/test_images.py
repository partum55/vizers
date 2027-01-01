"""Pictures as files and as numbers, against matplotlib and Pillow."""

import io

import matplotlib as mpl
import matplotlib.image as mimage
import matplotlib.pyplot as mplt
import numpy as np
import pytest
from PIL import Image

import vizers.pyplot as plt
from vizers import image

mpl.use("Agg")

RNG = np.random.default_rng(2)
RGBA = RNG.integers(0, 256, (7, 5, 4), dtype=np.uint8)
MATRIX = RNG.normal(0, 3, (6, 9))


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    mplt.close("all")


def same(ours, theirs, atol=0):
    ours = np.asarray(ours)
    assert (ours.shape, ours.dtype) == (theirs.shape, theirs.dtype)
    np.testing.assert_allclose(ours.astype(float), theirs.astype(float), atol=atol)


PICTURES = {
    "rgba.png": Image.fromarray(RGBA),
    "rgb.png": Image.fromarray(RGBA[..., :3]),
    "grey.png": Image.fromarray(RGBA[..., 0]),
    "grey with alpha.png": Image.fromarray(RGBA[..., :2], "LA"),
    "palette.png": Image.fromarray(RGBA[..., :3]).quantize(7),
    "one bit.png": Image.fromarray(RGBA[..., 0] > 99),
    "fine.png": Image.fromarray(RNG.integers(0, 65536, (4, 6), dtype=np.uint16)),
    "rgb.webp": Image.fromarray(RGBA[..., :3]),
    "rgba.webp": Image.fromarray(RGBA),
}


@pytest.mark.parametrize("name", PICTURES)
def test_files_are_read_as_matplotlib_reads_them(tmp_path, name):
    path = tmp_path / name
    PICTURES[name].save(path, **({"lossless": True, "exact": True} if name.endswith("webp") else {}))
    theirs = mimage.imread(path)
    same(image.imread(path), theirs)
    with path.open("rb") as file:
        same(plt.imread(file), theirs)


@pytest.mark.parametrize("mode", ["RGB", "L"])
def test_photographs(tmp_path, mode):
    y, x = np.mgrid[:40, :60]
    smooth = np.stack([4 * x, 6 * y, 120 + x - y], axis=-1).astype(np.uint8)
    path = tmp_path / "photo.jpg"
    Image.fromarray(smooth).convert(mode).save(path, quality=95)
    same(image.imread(path), np.asarray(Image.open(path)), atol=3)


def test_what_is_no_picture(tmp_path):
    (tmp_path / "words.png").write_text("nothing")
    with pytest.raises(ValueError, match="PNG, JPEG"):
        image.imread(tmp_path / "words.png")
    with pytest.raises(FileNotFoundError):
        image.imread(tmp_path / "nowhere.png")
    with pytest.raises(ValueError, match="open the address"):
        image.imread("https://example.com/a.png")


@pytest.mark.parametrize(
    "given", [{}, {"cmap": "jet"}, {"vmin": -1, "vmax": 2, "origin": "lower"}, {"cmap": "tab10"}], ids=range(4)
)
def test_numbers_are_written_as_matplotlib_writes_them(given):
    given = {"cmap": "viridis"} | given
    ours, theirs = io.BytesIO(), io.BytesIO()
    plt.imsave(ours, MATRIX, **given)
    mimage.imsave(theirs, MATRIX, **given)
    read = [np.asarray(Image.open(f)).astype(int) for f in (ours, theirs)]
    np.testing.assert_allclose(*read, atol=1)


@pytest.mark.parametrize("kind", ["png", "tiff", "webp"])
@pytest.mark.parametrize("parts", [3, 4])
def test_colours_are_written(tmp_path, kind, parts):
    path = tmp_path / f"out.{kind}"
    for data in (RGBA[..., :parts], RGBA[..., :parts] / 255):
        plt.imsave(path, data, dpi=50)
        found = np.asarray(Image.open(path).convert("RGBA"))
        np.testing.assert_array_equal(found[..., :parts], RGBA[..., :parts])
    plt.imsave(tmp_path / "out.jpg", data, pil_kwargs={"quality": 50})
    plt.imsave(tmp_path / "out.pdf", data)
    with pytest.raises(TypeError):
        plt.imsave(path, np.ones((2, 2, 2)))


def test_a_picture_behind_the_charts():
    for resize in (False, True):
        images = []
        for module in (plt, mplt):
            fig = module.figure(figsize=(1, 1), dpi=100)
            fig.figimage(MATRIX, xo=0 if resize else 10, yo=0 if resize else 20, cmap="viridis", resize=resize)
            out = io.BytesIO()
            fig.savefig(out, dpi=100, facecolor="white")
            images.append(np.asarray(Image.open(out).convert("RGB")).astype(int))
        np.testing.assert_allclose(*images, atol=1)
        assert images[0].shape == ((6, 9, 3) if resize else (100, 100, 3))
    fig = plt.figure(figsize=(1, 1), dpi=100)
    fig.figimage(np.zeros((100, 100, 3)), alpha=0.5)
    out = io.BytesIO()
    fig.savefig(out, dpi=100)
    assert np.asarray(Image.open(out))[50, 50].tolist() == [0, 0, 0, 128]
