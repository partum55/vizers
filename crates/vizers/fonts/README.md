# Inter

Regular and SemiBold of [Inter](https://github.com/rsms/inter) 4.0, cut down to the letters, signs and features that charts
need. They are under the SIL Open Font License, see `OFL.txt`. Made from the original files with

```bash
uvx --from fonttools pyftsubset Inter-Regular.otf --no-hinting --desubroutinize \
  --layout-features=kern,mark,mkmk,ccmp,locl,tnum,calt --output-file=fonts/Inter-Regular.otf \
  --unicodes=U+0020-036F,U+0370-03FF,U+0400-052F,U+1E00-1EFF,U+2000-209F,U+20A0-20BF,U+2100-23FF,U+25A0-25FF
```
