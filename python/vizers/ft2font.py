"""What is in the file of a font, with the names of `matplotlib.ft2font`. vizers has no FreeType: it reads fonts in Rust, and
draws letters as outlines, without hinting. So there is no bitmap of them here."""

import enum
import os

from . import _vizers
from ._data import numbers

__all__ = ["FT2Font", "FaceFlags", "Glyph", "Kerning", "LoadFlags", "StyleFlags"]


class StyleFlags(enum.Flag):
    NORMAL = 0
    ITALIC = 1
    BOLD = 2


class FaceFlags(enum.Flag):
    SCALABLE = 1 << 0
    FIXED_SIZES = 1 << 1
    FIXED_WIDTH = 1 << 2
    SFNT = 1 << 3
    HORIZONTAL = 1 << 4
    VERTICAL = 1 << 5
    KERNING = 1 << 6
    FAST_GLYPHS = 1 << 7
    MULTIPLE_MASTERS = 1 << 8
    GLYPH_NAMES = 1 << 9
    EXTERNAL_STREAM = 1 << 10
    HINTER = 1 << 11
    CID_KEYED = 1 << 12
    TRICKY = 1 << 13
    COLOR = 1 << 14
    VARIATION = 1 << 15
    SVG = 1 << 16
    SBIX = 1 << 17
    SBIX_OVERLAY = 1 << 18


class Kerning(enum.Enum):
    DEFAULT = 0
    UNFITTED = 1
    UNSCALED = 2


class LoadFlags(enum.Flag):
    DEFAULT = 0
    NO_SCALE = 1
    NO_HINTING = 2


class Glyph:
    """One letter of a font. Lengths are in units of the font, or in a 64th of a pixel once the font has a size."""

    def __init__(self, width, places, scale):
        xs, ys = [x * scale for x, _ in places] or [0.0], [y * scale for _, y in places] or [0.0]
        self.bbox = round(min(xs)), round(min(ys)), round(max(xs)), round(max(ys))
        self.width, self.height = self.bbox[2] - self.bbox[0], self.bbox[3] - self.bbox[1]
        self.horiBearingX, self.horiBearingY, self.horiAdvance = self.bbox[0], self.bbox[3], round(width * scale)
        self.linearHoriAdvance = round(width * scale * 1024)


class FT2Font:
    """The font of a file."""

    def __init__(self, filename, hinting_factor=None, *, face_index=0, _fallback_list=None, _kerning_factor=None):
        if face_index:
            raise NotImplementedError("vizers reads the first font of a file")
        self._font, self.fname, self.face_index = _vizers.Font(os.fspath(filename)), filename, 0
        self.family_name, self.style_name, self.postscript_name, weight, italic, fixed = self._font.about()
        per_em, over, under, line, widest, bounds, rule = self._font.measures()
        self.units_per_EM, self.ascender, self.descender = round(per_em), round(over), round(under)
        self.height = self.max_advance_height = round(line)
        self.max_advance_width, self.bbox = round(widest), tuple(map(round, bounds))
        # The middle of the line, where the font gives its top.
        self.underline_position, self.underline_thickness = round(rule[0] - rule[1] / 2), round(rule[1])
        self.num_glyphs, self.num_named_instances, kerned = self._font.counts()
        self.num_faces, self.num_fixed_sizes, self.num_charmaps, self.scalable = 1, 0, 1, True
        self.style_flags = StyleFlags(1 * italic + 2 * (weight >= 600))
        flags = (
            FaceFlags.SCALABLE
            | FaceFlags.SFNT
            | FaceFlags.HORIZONTAL
            | FaceFlags.GLYPH_NAMES
            | FaceFlags.EXTERNAL_STREAM
        )
        for there, flag in ((fixed, FaceFlags.FIXED_WIDTH), (kerned, FaceFlags.KERNING)):
            flags |= flag if there else FaceFlags(0)
        if self.num_named_instances:
            flags |= FaceFlags.VARIATION | FaceFlags.MULTIPLE_MASTERS
        self.face_flags = flags
        self._scale = None  # a 64th of a pixel for each unit
        self._glyph = None

    def set_size(self, ptsize, dpi):
        self._scale = ptsize * dpi / 72 * 64 / self.units_per_EM

    def set_charmap(self, i):
        if i != 0:
            raise ValueError("vizers reads fonts by Unicode, which is their charmap 0")

    def get_charmap(self):
        """The number of the glyph of each character."""
        return dict(self._font.letters())

    def get_char_index(self, codepoint):
        return self.get_charmap().get(codepoint, 0)

    def get_glyph_name(self, index):
        name = self._font.glyph_name(index)
        if name is None:
            raise ValueError(f"the font has no glyph {index}")
        return name

    def get_name_index(self, name):
        return next((i for i in range(self.num_glyphs) if self._font.glyph_name(i) == name), 0)

    def load_glyph(self, glyph_index, flags=None):
        self._glyph = self._font.glyph(glyph_index)
        return Glyph(self._glyph[0], self._glyph[1][0], self._scale or 1.0)

    def load_char(self, charcode, flags=None):
        return self.load_glyph(self.get_char_index(charcode), flags)

    def get_path(self):
        """Places and codes of the outline of the glyph that was loaded last."""
        if self._glyph is None:
            raise RuntimeError("load a glyph first")
        places, codes = self._glyph[1]
        scale = (self._scale or 64.0) / 64
        return numbers([v * scale for p in places for v in p]).reshape(len(places), 2), codes

    def get_kerning(self, left, right, mode=Kerning.DEFAULT):
        """How much closer two glyphs stand. Without a size there is only `Kerning.UNSCALED`."""
        units = self._font.kerning(left, right)
        if Kerning(mode) is Kerning.UNSCALED:
            return units
        scaled = units * (self._scale or 0.0)
        return round(scaled / 64) * 64 if Kerning(mode) is Kerning.DEFAULT else round(scaled)

    def get_num_glyphs(self):
        return self.num_glyphs

    def get_sfnt_table(self, name):
        raise NotImplementedError("vizers does not give the tables of a font as they are: fontTools does")

    get_sfnt = get_sfnt_table
