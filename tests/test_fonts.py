"""Fonts: those that are built in, files, what the settings say, and what is in a font."""

import io
import pathlib

import matplotlib
import matplotlib.font_manager
import matplotlib.ft2font
import numpy as np
import pytest

import vizers
import vizers.pyplot as plt
from vizers.font_manager import FontProperties, findfont, fontManager
from vizers.ft2font import FT2Font, Kerning

FONTS = pathlib.Path(__file__).parent.parent / "crates/vizers/fonts"


@pytest.fixture(autouse=True)
def _clean():
    yield
    plt.close("all")
    vizers.rcdefaults()


def drawn(**look):
    """The words as a file of lines, which is another one for other letters."""
    fig = plt.figure(figsize=(3, 1))
    fig.text(0.1, 0.5, "Графік Ag 12", **look)
    out = io.BytesIO()
    fig.savefig(out, format="svg")
    return out.getvalue()


def test_general_names_are_built_in():
    looks = [drawn(), drawn(family="serif"), drawn(family="monospace")]
    assert len(set(looks)) == 3
    assert drawn(family="DejaVu Serif") == drawn(family="STIX Two Text") == looks[1]
    assert drawn(family=["DejaVu Sans Mono"]) == looks[2]
    assert drawn(family="sans-serif") == drawn(family="Inter") == looks[0]


@pytest.mark.parametrize("family", ["sans-serif", "serif", "monospace"])
def test_each_has_a_bold_and_an_italic(family):
    looks = [
        {},
        {"weight": "bold"},
        {"style": "italic"},
        {"weight": 700, "style": "oblique"},
        {"variant": "small-caps"},
    ]
    assert len({drawn(family=family, **look) for look in looks}) == 5


def test_a_font_from_a_file():
    path = FONTS / "JetBrainsMono-Italic.ttf"
    alone = drawn(font=path)
    assert alone == drawn(fontproperties=FontProperties(fname=path)) == drawn(family="monospace", style="italic")
    fontManager.addfont(path)
    assert FontProperties(fname=path).get_name() == "JetBrains Mono"
    with pytest.raises(ValueError, match="no font could be read"):
        drawn(font=pathlib.Path("no such.ttf"))
    with pytest.raises(ValueError, match="not a font"):
        drawn(font=FONTS / "OFL.txt")


def test_what_the_computer_lacks_is_said():
    with pytest.warns(UserWarning, match='no font "Nobody has this"'):
        assert drawn(family="Nobody has this") == drawn()
    # The next name counts, and then nothing is wrong.
    assert drawn(family=["Nobody has this", "serif"]) == drawn(family="serif")
    with pytest.raises(ValueError, match="no font"):
        findfont("Nobody has this", fallback_to_default=False)


def test_settings_say_it_for_all_words():
    serif = drawn(family="serif")
    with plt.rc_context({"font.family": "serif"}):
        assert drawn() == serif
        assert drawn(family="sans-serif") != serif
        plt.style.use("dark")
        assert plt.rcParams["font.family"] == "serif"
    with plt.rc_context({"font.sans-serif": ["Nobody has this", "DejaVu Serif"]}):
        assert drawn() == serif
    with plt.rc_context({"font.weight": "bold", "font.style": "italic"}):
        assert drawn() == drawn(weight="bold", style="italic")
    with pytest.warns(UserWarning, match="font.sans-serif"):
        plt.rcParams["font.sans-serif"] = ["Nobody has this"]
    assert plt.rcParams["font.sans-serif"] == ["Nobody has this"]


def test_formulas_go_with_their_words():
    def formula(**look):
        fig = plt.figure(figsize=(3, 1))
        fig.text(0.1, 0.5, r"$\int x^2 + \alpha$", **look)
        out = io.BytesIO()
        fig.savefig(out, format="svg")
        return out.getvalue()

    plain, serif = formula(), formula(family="serif")
    assert plain != serif
    for name in ("cm", "stix", "dejavuserif"):
        assert formula(math_fontfamily=name) == serif
    assert formula(family="serif", math_fontfamily="stixsans") == plain
    assert formula(family="monospace") == plain
    with plt.rc_context({"mathtext.fontset": "cm"}):
        assert formula() == serif
    with plt.rc_context({"mathtext.fontset": "custom", "mathtext.rm": "serif"}):
        assert formula() == serif


def test_a_pdf_has_the_fonts_that_it_needs():
    fig = plt.figure()
    for i, family in enumerate(["sans-serif", "serif", "monospace"]):
        fig.text(0.1, 0.2 * i + 0.1, "Їжак", family=family)
    out = io.BytesIO()
    fig.savefig(out, format="pdf")
    for name in (b"+Inter-Regular", b"+STIXTwoText", b"+JetBrainsMono", b"/CIDFontType2", b"/CIDFontType0"):
        assert name in out.getvalue()


@pytest.mark.parametrize(
    "pattern, family, style, weight, size",
    [
        ("serif:italic:bold", ["serif"], "italic", "bold", 10.0),
        ("Liberation Sans-14:light", ["Liberation Sans"], "normal", "light", 14.0),
        ("monospace:weight=600:size=8", ["monospace"], "normal", 600, 8.0),
    ],
)
def test_patterns_mean_what_they_do_in_matplotlib(pattern, family, style, weight, size):
    for cls in (FontProperties, matplotlib.font_manager.FontProperties):
        found = cls(pattern)
        assert found.get_family() == family and found.get_style() == style
        if size != 10.0:
            assert found.get_size() == size
        assert found.get_weight() == weight or int(found.get_weight()) == weight
    assert FontProperties(FontProperties(pattern).get_fontconfig_pattern()) == FontProperties(pattern)


def test_a_font_is_found_as_a_file():
    path = pathlib.Path(findfont(FontProperties(family="serif", weight="bold")))
    assert path.read_bytes() == (FONTS / "STIXTwoText-Bold.ttf").read_bytes()
    assert {"Inter", "STIX Two Text", "JetBrains Mono"} <= set(fontManager.get_font_names())


@pytest.mark.parametrize("name", ["DejaVuSans.ttf", "DejaVuSansMono-BoldOblique.ttf", "cmr10.ttf"])
def test_what_is_in_a_font_is_what_freetype_says(name):
    path = pathlib.Path(matplotlib.get_data_path(), "fonts/ttf", name)
    ours, theirs = FT2Font(path), matplotlib.ft2font.FT2Font(path)
    for key in ("family_name", "style_name", "postscript_name", "units_per_EM", "ascender", "descender", "height", "num_glyphs",
                "bbox", "max_advance_width", "underline_position", "underline_thickness", "num_faces"):  # fmt: skip
        assert getattr(ours, key) == getattr(theirs, key), key
    assert ours.style_flags.value == theirs.style_flags.value
    ours_map = ours.get_charmap()
    both = ours_map.keys() & theirs.get_charmap().keys()
    assert len(both) > 100 and all(ours_map[c] == theirs.get_charmap()[c] for c in both)
    a, v = (ours.get_char_index(ord(c)) for c in "AV")
    unscaled = matplotlib.ft2font.Kerning.UNSCALED
    assert ours.get_kerning(a, v, Kerning.UNSCALED) == theirs.get_kerning(a, v, unscaled)
    assert ours.get_glyph_name(a) == theirs.get_glyph_name(a)
    glyphs = []
    for font, flags in ((ours, None), (theirs, matplotlib.ft2font.LoadFlags.NO_HINTING)):
        font.set_size(100, 72)
        glyphs.append(font.load_char(ord("g"), flags=flags))
    assert np.allclose(glyphs[0].bbox, glyphs[1].bbox, atol=2)
    assert abs(glyphs[0].horiAdvance - glyphs[1].horiAdvance) <= 2


def test_getters_give_what_letters_have():
    _, ax = plt.subplots()
    text = ax.text(0, 0, "a", family="serif", variant="small-caps")
    found = text.get_fontproperties()
    assert found.get_family() == ["serif"] and found.get_variant() == text.get_fontvariant() == "small-caps"
    assert text.get_fontname() == "STIX Two Text"
    text.set_math_fontfamily("cm")
    assert text.get_math_fontfamily() == "cm"
    with pytest.raises(NotImplementedError, match="wide and narrow"):
        ax.text(0, 0, "a", stretch="condensed")
