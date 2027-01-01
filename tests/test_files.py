"""The files that a figure is written to, as other programs see them."""

import io
import re
import zlib

import numpy as np
import pytest
from PIL import Image

import vizers.pyplot as plt
from vizers.backends.backend_pdf import PdfPages


@pytest.fixture
def fig():
    fig, ax = plt.subplots(figsize=(4, 3))
    ax.plot([1, 2, 3], [3, 1, 2], marker="o", label="Ціна, грн", alpha=0.5)
    ax.bar([1, 2], [1, 2], label=r"$\alpha^2$")
    ax.set_title("Офіс у Львові")
    ax.legend()
    yield fig
    plt.close("all")


def written(fig, kind, **how):
    out = io.BytesIO()
    fig.savefig(out, format=kind, **how)
    return out.getvalue()


def streams(pdf):
    for data in re.findall(rb"stream\n(.*?)\nendstream", pdf, re.DOTALL):
        try:
            yield zlib.decompress(data)
        except zlib.error:
            yield data


def words(pdf):
    """What copying all text out of a PDF gives: the letters of each font by their codes."""
    maps = [
        {int(a, 16): bytes.fromhex(b.decode()).decode("utf-16-be") for a, b in re.findall(rb"<(\w+)> <(\w+)>", data)}
        for data in streams(pdf)
        if b"beginbfchar" in data
    ]
    return "".join("".join(m.values()) for m in maps)


def test_words_in_a_pdf_are_words(fig):
    pdf = written(fig, "pdf")
    assert pdf.startswith(b"%PDF-1.") and pdf.rstrip().endswith(b"%%EOF")
    letters = words(pdf)
    assert set("ОфісуЛьвові") <= set(letters) and set("Ціна, грн".replace(" ", "")) <= set(letters)
    assert b"/FontFile3" in pdf and len(pdf) < 60_000
    assert pdf == written(fig, "pdf")  # nothing in it changes from one time to the next


def test_what_a_file_says_of_itself(fig):
    about = {"Title": "Звіт", "Author": "N", "Subject": None}
    assert Image.open(io.BytesIO(written(fig, "png", metadata=about))).text["Title"] == "Звіт"
    assert "Звіт" in written(fig, "svg", metadata={"Title": "Звіт"}).decode()
    assert "Звіт".encode("utf-16-be") in written(fig, "pdf", metadata=about) or b"/Title" in written(
        fig, "pdf", metadata=about
    )
    with pytest.raises(ValueError, match="of themselves"):
        written(fig, "jpg", metadata=about)


@pytest.mark.parametrize("kind", ["png", "jpg", "jpeg", "tif", "tiff", "webp", "gif"])
def test_pictures_open_and_agree(fig, kind):
    image = Image.open(io.BytesIO(written(fig, kind, dpi=100, facecolor="white")))
    plain = Image.open(io.BytesIO(written(fig, "png", dpi=100, facecolor="white")))
    assert image.size == (400, 300)
    ours, theirs = (np.asarray(i.convert("RGB"), float) for i in (image, plain))
    assert abs(ours - theirs).mean() < 2
    if kind in ("tiff", "webp"):
        assert Image.open(io.BytesIO(written(fig, kind))).convert("RGBA").getpixel((0, 0))[3] == 0


def test_the_other_formats(fig):
    assert written(fig, "eps").startswith(b"%!PS-Adobe-3.0 EPSF-3.0")
    assert written(fig, "ps").startswith(b"%!PS-Adobe-3.0\n")
    assert zlib.decompress(written(fig, "svgz"), 31).startswith(b"<svg")
    assert len(written(fig, "raw", dpi=100)) == 400 * 300 * 4 == len(written(fig, "rgba", dpi=100))
    assert len(written(fig, "jpg", pil_kwargs={"quality": 30})) < len(written(fig, "jpg"))
    with pytest.raises(ValueError, match="includegraphics"):
        written(fig, "pgf")
    with pytest.raises(ValueError, match="webp"):
        written(fig, "bmp")
    with pytest.raises(TypeError, match="progressive"):
        written(fig, "jpg", pil_kwargs={"progressive": True})


def test_a_file_without_an_ending(fig, tmp_path):
    with plt.rc_context({"savefig.format": "svg", "savefig.dpi": 50}):
        fig.savefig(tmp_path / "a")
        fig.savefig(tmp_path / "b.png")
    assert (tmp_path / "a.svg").exists() and Image.open(tmp_path / "b.png").size == (200, 150)
    fig.savefig(tmp_path / "v1.2", format="png")
    assert (tmp_path / "v1.2").read_bytes().startswith(b"\x89PNG")


def test_pages(fig, tmp_path):
    with PdfPages(tmp_path / "pages.pdf", metadata={"Title": "T"}) as pdf:
        pdf.savefig(fig)
        fig.axes[0].set_title("Друга")
        pdf.savefig(fig, style="dark", transparent=False)
        pdf.savefig()
        assert pdf.get_pagecount() == 3
    data = (tmp_path / "pages.pdf").read_bytes()
    assert len(re.findall(rb"/Type\s*/Page\b", data)) == 3
    with PdfPages(tmp_path / "none.pdf"):
        pass
    assert not (tmp_path / "none.pdf").exists()
