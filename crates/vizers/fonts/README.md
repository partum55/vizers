# Fonts

All are under the SIL Open Font License, see `OFL.txt`, which has the notice of each. They are cut down to what charts need with `pyftsubset` of fontTools.

## Inter

Regular, SemiBold and their italics of [Inter](https://github.com/rsms/inter) 4.0. The italics are also the variables of
formulas.

```bash
uvx --from fonttools pyftsubset Inter-Regular.otf --no-hinting --desubroutinize \
  --layout-features=kern,mark,mkmk,ccmp,locl,tnum,calt --output-file=fonts/Inter-Regular.otf \
  --unicodes=U+0020-036F,U+0370-03FF,U+0400-052F,U+1E00-1EFF,U+2000-209F,U+20A0-20BF,U+2100-23FF,U+25A0-25FF
```

For the italics the letters are `U+0020-036F,U+0370-03FF,U+0400-045F,U+0490-04FF,U+2010-2044,U+2070-209F,U+20A0-20BF,U+2116,
U+2122,U+2212`.

## Noto Sans Math

The signs of formulas, with their larger forms and the `MATH` table that says how to set them, from
[Noto Sans Math](https://github.com/notofonts/math) 3.000. It also lends Inter the signs that Inter lacks.

```bash
uvx --from fonttools pyftsubset NotoSansMath-Regular.otf --no-hinting --layout-features= \
  --output-file=fonts/NotoSansMath-Regular.otf \
  --unicodes=U+0020-007E,U+00A0-00FF,U+0131,U+0237,U+0300-036F,U+2010-2044,U+2057,U+20D0-20EF,U+2100-214F,U+2190-23FF,\
U+25A0-25FF,U+2605-2606,U+2621,U+2660-266F,U+2713,U+2720,U+27C0-27EF,U+27F0-27FF,U+2900-297F,U+2980-2AFF,\
U+1D49C-1D4CF,U+1D504-1D56B,U+1D670-1D6A3,U+1D7D8-1D7E1,U+1D7F6-1D7FF
```

## STIX Two Text and JetBrains Mono

Regular, Bold and their italics of [STIX Two Text](https://github.com/stipub/stixfonts) and of
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), as `serif` and `monospace`. Both are made from the variable fonts that
[google/fonts](https://github.com/google/fonts) has, at the weights 400 and 700:

```bash
uvx --from fonttools fonttools varLib.instancer STIXTwoText.ttf wght=400 -o STIXTwoText-Regular.ttf --update-name-table
uvx --from fonttools pyftsubset STIXTwoText-Regular.ttf --no-hinting --desubroutinize \
  --layout-features=kern,mark,mkmk,ccmp,locl,tnum --output-file=fonts/STIXTwoText-Regular.ttf \
  --unicodes=U+0020-036F,U+0370-03FF,U+0400-045F,U+0490-04FF,U+2010-2044,U+2070-209F,U+20A0-20BF,U+2116,U+2122,U+2190-2199,\
U+2202,U+2206,U+2211-2212,U+221A,U+221E,U+2248,U+2260,U+2264-2265,U+25A0-25CF
```

## STIX Two Math

The signs of formulas beside letters with serifs, from `ofl/stixtwomath` of google/fonts, with the same signs as Noto Sans Math and
the same options.
