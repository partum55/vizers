"""Fonts, with the names of `matplotlib.font_manager`.

Inter, STIX Two Text and JetBrains Mono are built in: these are `sans-serif`, `serif` and `monospace`. Others are found by their
names if the computer has them, or read from a file: `FontProperties(fname="Lobster.ttf")`, `fontManager.addfont("Lobster.ttf")`.
"""

import dataclasses
import os
import pathlib
import re
import tempfile

from . import _vizers
from ._settings import rcParams
from .ft2font import FT2Font

__all__ = [
    "FontEntry", "FontManager", "FontProperties", "findSystemFonts", "findfont", "fontManager", "font_scalings", "get_font",
    "get_font_names", "get_fontext_synonyms", "stretch_dict", "weight_dict",
]  # fmt: skip

font_scalings = {
    "xx-small": 0.579, "x-small": 0.694, "small": 0.833, "medium": 1.0, "large": 1.200, "x-large": 1.440, "xx-large": 1.728,
    "larger": 1.2, "smaller": 0.833, None: 1.0,
}  # fmt: skip
stretch_dict = {
    "ultra-condensed": 100, "extra-condensed": 200, "condensed": 300, "semi-condensed": 400, "normal": 500, "semi-expanded": 600,
    "semi-extended": 600, "expanded": 700, "extended": 700, "extra-expanded": 800, "extra-extended": 800, "ultra-expanded": 900,
    "ultra-extended": 900,
}  # fmt: skip
weight_dict = {
    "ultralight": 100, "light": 200, "normal": 400, "regular": 400, "book": 400, "medium": 500, "roman": 500, "semibold": 600,
    "demibold": 600, "demi": 600, "bold": 700, "heavy": 800, "extra bold": 800, "black": 900,
}  # fmt: skip

_MATH = ("dejavusans", "dejavuserif", "cm", "stix", "stixsans", "custom")


class FontProperties:
    """What letters are like: what is `None` is as the settings have it."""

    def __init__(
        self,
        family=None,
        style=None,
        variant=None,
        weight=None,
        stretch=None,
        size=None,
        fname=None,
        math_fontfamily=None,
    ):
        if (
            isinstance(family, str)
            and not any((style, variant, weight, stretch, size, fname))
            and re.search("[:-]", family)
        ):
            self.__init__()
            self.set_fontconfig_pattern(family)
            return
        self.set_family(family)
        self.set_style(style)
        self.set_variant(variant)
        self.set_weight(weight)
        self.set_stretch(stretch)
        self.set_size(size)
        self.set_file(fname)
        self.set_math_fontfamily(math_fontfamily)

    @classmethod
    def _from_any(cls, font):
        if font is None:
            return cls()
        if isinstance(font, cls):
            return font
        if isinstance(font, os.PathLike):
            return cls(fname=font)
        if isinstance(font, str):
            return cls(font)
        if hasattr(font, "get_file"):  # one of matplotlib
            return cls(
                font.get_family(),
                font.get_style(),
                font.get_variant(),
                font.get_weight(),
                None,
                font.get_size(),
                font.get_file(),
            )
        names = {"fontfamily": "family", "fontname": "family", "name": "family", "fontstyle": "style", "slant": "style"}
        names |= {"fontvariant": "variant", "fontweight": "weight", "fontstretch": "stretch", "fontsize": "size"}
        return cls(**{names.get(k, k): v for k, v in font.items()})

    def _asked(self):
        """What is not left to the settings, by the names that words take."""
        asked = {
            "fontfamily": self._family,
            "fontstyle": self._style,
            "fontvariant": self._variant,
            "fontweight": self._weight,
            "fontstretch": self._stretch,
            "fontsize": self._size,
            "font_file": self._file,
            "math_fontfamily": self._math,
        }
        if self._file is not None:
            del asked["fontfamily"]
        return {k: v for k, v in asked.items() if v is not None}

    def set_family(self, family):
        """One name, or several of which the first that is there counts."""
        self._family = None if family is None else [family] if isinstance(family, str) else list(family)

    set_name = set_family

    def get_family(self):
        family = rcParams["font.family"] if self._family is None else self._family
        return [family] if isinstance(family, str) else list(family)

    def get_name(self):
        """The name of the font that is found for it."""
        return _find(self).about()[0]

    def set_style(self, style):
        if style not in (None, "normal", "italic", "oblique"):
            raise ValueError("style is 'normal', 'italic' or 'oblique'")
        self._style = style

    def get_style(self):
        return self._style or rcParams["font.style"]

    set_slant, get_slant = set_style, get_style

    def set_variant(self, variant):
        if variant not in (None, "normal", "small-caps"):
            raise ValueError("variant is 'normal' or 'small-caps'")
        self._variant = variant

    def get_variant(self):
        return self._variant or rcParams["font.variant"]

    def set_weight(self, weight):
        if isinstance(weight, str) and weight not in weight_dict:
            weight = int(weight)
        if not (weight is None or isinstance(weight, str) or 0 <= weight <= 1000):
            raise ValueError("weight is a name, or a number from 0 to 1000")
        self._weight = weight

    def get_weight(self):
        return rcParams["font.weight"] if self._weight is None else self._weight

    def set_stretch(self, stretch):
        if isinstance(stretch, str) and stretch not in stretch_dict:
            stretch = int(stretch)
        self._stretch = stretch

    def get_stretch(self):
        return "normal" if self._stretch is None else self._stretch

    def set_size(self, size):
        if size is not None and not isinstance(size, str):
            size = float(size)
            if size < 1:
                size = 1.0
        elif isinstance(size, str) and size not in font_scalings:
            size = float(size)
        self._size = size

    def get_size(self):
        """Points."""
        if self._size is None or isinstance(self._size, str):
            return float(rcParams["font.size"]) * font_scalings[self._size]
        return self._size

    get_size_in_points = get_size

    def set_file(self, file):
        self._file = None if file is None else os.fspath(file)

    def get_file(self):
        return self._file

    def set_math_fontfamily(self, fontfamily):
        if fontfamily is not None and fontfamily not in _MATH:
            raise ValueError(f"math_fontfamily is one of {', '.join(map(repr, _MATH))}")
        self._math = fontfamily

    def get_math_fontfamily(self):
        return self._math or rcParams["mathtext.fontset"]

    def set_fontconfig_pattern(self, pattern):
        """A short form: "serif:italic:bold", "Arial-12"."""
        names, *parts = re.split(r"(?<!\\):", pattern)
        size = re.fullmatch(r"(.*?)(?<!\\)-([\d.]+)", names)
        if size:
            names = size[1]
            self.set_size(float(size[2]))
        names = [re.sub(r"\\([\\:,-])", r"\1", n).strip() for n in re.split(r"(?<!\\),", names)]
        if any(names):
            self.set_family([n for n in names if n])
        for part in parts:
            key, _, value = part.partition("=")
            if not value:
                key, value = next((k for k, known in _WORDS.items() if part in known), "nothing"), part
            if key == "nothing":
                raise ValueError(f"{part!r} says nothing of a font in {pattern!r}")
            value = value.replace("-", " ") if key == "weight" and value.startswith("extra") else value
            value = {"thin": "light", "extra light": "light", "extralight": "light", "extrabold": "extra bold"}.get(
                value, value
            )
            {
                "family": self.set_family, "style": self.set_style, "slant": self.set_style, "weight": self.set_weight,
                "size": self.set_size, "file": self.set_file, "variant": self.set_variant, "stretch": self.set_stretch,
                "width": self.set_stretch,
            }[key](value)  # fmt: skip

    def get_fontconfig_pattern(self):
        escape = lambda t: re.sub(r"([\\:,-])", r"\\\1", str(t))
        kinds = {"style": self._style, "variant": self._variant, "weight": self._weight, "stretch": self._stretch}
        kinds |= {"file": self._file, "size": self._size}
        names = ",".join(map(escape, self.get_family()))
        return names + "".join(f":{k}={escape(v)}" for k, v in kinds.items() if v is not None)

    def copy(self):
        new = FontProperties()
        vars(new).update(vars(self))
        return new

    def __eq__(self, other):
        return isinstance(other, FontProperties) and vars(self) == vars(other)

    def __hash__(self):
        return hash(str(sorted(vars(self).items())))

    def __str__(self):
        return self.get_fontconfig_pattern()

    def __repr__(self):
        return f"FontProperties({self.get_fontconfig_pattern()!r})"


_WORDS = {
    "weight": {*weight_dict, "thin", "extra-light", "extralight", "extrabold", "extra-bold"},
    "style": {"italic", "oblique", "roman"} - set(weight_dict),
    "stretch": set(stretch_dict) - {"normal"},
    "variant": {"small-caps"},
}


@dataclasses.dataclass(frozen=True)
class FontEntry:
    """A font that there is. Those that are built in have a file once `findfont` was asked for it."""

    fname: str = ""
    name: str = ""
    style: str = "normal"
    variant: str = "normal"
    weight: str | int = "normal"
    stretch: str = "normal"
    size: str = "medium"


def _find(prop):
    prop = FontProperties._from_any(prop)
    if prop.get_file() is not None:
        return _vizers.Font(prop.get_file())
    names = []
    for name in prop.get_family():
        # The lists of the settings say what a general name is.
        known = rcParams[f"font.{name}"] if name in ("serif", "sans-serif", "monospace") else name
        names += [known] if isinstance(known, str) else known
    weight = prop.get_weight()
    return _vizers.Font.find(names, float(weight_dict.get(weight, weight)), prop.get_style() != "normal")


def _file_of(font):
    """The file of a font. One that is built in is put into the folder for what programs do not need to keep."""
    if font.file is not None:
        return str(font.file)
    data = font.data()
    folder = pathlib.Path(tempfile.gettempdir(), f"vizers-{_vizers.__version__}-fonts")
    path = folder / (font.about()[2] + (".otf" if data.startswith(b"OTTO") else ".ttf"))
    if not path.exists() or path.stat().st_size != len(data):
        folder.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=folder, delete=False) as part:
            part.write(data)
        os.replace(part.name, path)  # at once, as another program may do the same
    return str(path)


class FontManager:
    """The fonts that there are."""

    default_size = None

    @property
    def ttflist(self):
        width = {100.0: "normal", 75.0: "condensed", 87.5: "semi-condensed", 112.5: "semi-expanded", 125.0: "expanded"}
        return [
            FontEntry(
                str(file or ""),
                family,
                "italic" if italic else "normal",
                "normal",
                weight,
                width.get(wide, "normal"),
                "scalable",
            )
            for family, _, _, weight, italic, wide, file in _vizers.known_fonts()
        ]

    def addfont(self, path):
        """Reads a font, which from now on is found by its name."""
        _vizers.Font(os.fspath(path))

    def get_font_names(self):
        return sorted({entry.name for entry in self.ttflist})

    def findfont(self, prop, fontext="ttf", directory=None, fallback_to_default=True, rebuild_if_missing=True):
        """The path of the font that is nearest to what is asked for."""
        if fontext not in ("ttf", "otf"):
            raise NotImplementedError("vizers reads TrueType and OpenType")
        if directory is not None:
            raise NotImplementedError("vizers looks for fonts where the computer has them: read others with addfont")
        if fallback_to_default:
            return _file_of(_find(prop))
        import warnings

        with warnings.catch_warnings():
            warnings.simplefilter("error")
            try:
                return _file_of(_find(prop))
            except UserWarning as e:
                raise ValueError(str(e)) from None

    @staticmethod
    def get_default_size():
        return rcParams["font.size"]

    @staticmethod
    def get_default_weight():
        return rcParams["font.weight"]


fontManager = FontManager()
findfont = fontManager.findfont
get_font_names = fontManager.get_font_names


def get_fontext_synonyms(fontext):
    return {"afm": ["afm"], "otf": ["otf", "ttc", "ttf"], "ttc": ["otf", "ttc", "ttf"], "ttf": ["otf", "ttc", "ttf"]}[
        fontext
    ]


def findSystemFonts(fontpaths=None, fontext="ttf"):
    """The files of the fonts of the computer, or of some folders."""
    ends = tuple("." + end for end in get_fontext_synonyms(fontext))
    if fontpaths is None:
        found = (str(font[-1]) for font in _vizers.known_fonts() if font[-1] is not None)
    else:
        folders = [fontpaths] if isinstance(fontpaths, str) else fontpaths
        found = (str(file) for folder in folders for file in pathlib.Path(folder).rglob("*"))
    return sorted({file for file in found if file.lower().endswith(ends)})


def get_font(font_filepaths, hinting_factor=None):
    path = font_filepaths if isinstance(font_filepaths, (str, bytes, os.PathLike)) else font_filepaths[0]
    return FT2Font(path)
