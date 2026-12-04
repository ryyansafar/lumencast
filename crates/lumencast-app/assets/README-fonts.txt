Fonts bundled into the Lumencast editor (include_bytes! in src/theme.rs):

- Inter-opsz-wght.ttf: "Inter[opsz,wght].ttf" from https://github.com/google/fonts/tree/main/ofl/inter
  Version 4.001 (variable optical size and weight; the editor uses the 400, 500 and 600 weights at opsz 14).
  Licence: SIL OFL 1.1, see OFL-Inter.txt.
- GeistMono-wght.ttf: "GeistMono[wght].ttf" from https://github.com/google/fonts/tree/main/ofl/geistmono
  Version 1.701 (variable weight; the editor uses the 400 instance). Licence: SIL OFL 1.1, see OFL-GeistMono.txt.
- Unbounded-wght.ttf: "Unbounded[wght].ttf" from https://github.com/google/fonts/tree/main/ofl/unbounded
  Version 1.701 (variable weight; the editor uses the 600 instance). Licence: SIL OFL 1.1, see OFL-Unbounded.txt.
- phosphor-subset.ttf: Phosphor Icons Regular subset, remapped to U+F000..U+F01D so it does not collide with Inter's private-use alternate glyphs. Licence: MIT, see LICENSE-phosphor.txt.

The files are unmodified copies (apart from the remapped Phosphor subset) and renamed only to avoid brackets in paths.
