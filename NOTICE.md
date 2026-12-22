# Third-party notices

Verso is licensed under the GNU Affero General Public License, version 3 or
(at your option) any later version. See [LICENSE](LICENSE).

Verso builds on the software, fonts, icons and data below. Each keeps its own
license; the full text of each is in its own folder, as noted. Releases ship
the license texts of the parts they include: `LICENSE` and this file in
`verso/`, those of the code, interface fonts, icons and data built into the
app in `verso/licenses/`, and the others next to the files they cover.

## Code

| Part | Where | License |
| --- | --- | --- |
| crengine (KOReader's fork), the EPUB layout engine | `third_party/crengine` | GPL-2.0-or-later |
| FBInk, e-ink drawing on the Kindle | `third_party/FBInk` | GPL-3.0-or-later |
| LunaSVG and plutovg, SVG drawing | `crates/crengine-sys/lunasvg/` (`LICENSE`) | MIT |
| plutovg's rasterizer and stroker, taken from FreeType | `crates/crengine-sys/lunasvg/3rdparty/plutovg/FTL.TXT` | FreeType License |
| KOReader's LunaSVG extensions (`xtended/`, `extended.patch`), from koreader-base | `crates/crengine-sys/lunasvg/` | AGPL-3.0 |
| KOReader's Kobo start, restart and Wi-Fi scripts (`platform/kobo/koreader.sh`, `nickel.sh`, `enable-wifi.sh`, `obtain-ip.sh`, `disable-wifi.sh`), ported into the Kobo launcher and Wi-Fi scripts | `dist/kobo/verso/verso.sh`, `dist/kobo/verso/tools/wifi-on.sh`, `dist/kobo/verso/tools/wifi-off.sh` | AGPL-3.0-or-later |
| FreeType | `third_party/freetype` | FreeType License or GPL-2.0 |
| FriBidi, and the Unicode tables built from its data files in `crates/crengine-sys/config/fribidi/` | `third_party/fribidi` | LGPL-2.1-or-later |
| HarfBuzz | `third_party/harfbuzz` | "Old MIT" |
| libunibreak | `third_party/libunibreak` | zlib-style license |
| zlib | `third_party/zlib` | zlib License |
| libpng | `third_party/libpng` | PNG Reference Library License v2 |
| libjpeg-turbo | `third_party/libjpeg-turbo` | IJG License and BSD-3-Clause |
| utf8proc | `third_party/utf8proc` | MIT |
| xxHash | `third_party/xxhash` | BSD-2-Clause |
| MuPDF, the PDF and comic renderer | `third_party/mupdf` | AGPL-3.0-or-later |
| jbig2dec, JBIG2 images in PDFs | `third_party/mupdf/thirdparty/jbig2dec` | AGPL-3.0-or-later |
| OpenJPEG, JPEG 2000 images in PDFs | `third_party/mupdf/thirdparty/openjpeg` (`LICENSE`) | BSD-2-Clause |
| libwebp (the decoder), WebP images in comics | `third_party/libwebp` (`COPYING`, `PATENTS`) | BSD-3-Clause |
| Hunspell, stemming for installed dictionaries | `third_party/hunspell` | MPL-1.1, GPL-2.0-or-later or LGPL-2.1-or-later |
| Dropbear, the SSH server of the developer toggle | `third_party/dropbear` | MIT-style (`LICENSE`) |
| OpenSSH (`sftp-server` only) | `third_party/openssh-portable` | BSD-style (`LICENCE`) |

The Rust crates Verso depends on come from crates.io under their own licenses
(mostly MIT and Apache-2.0); `Cargo.lock` lists them.

crengine-sys and mupdf-sys build the first group from source; `third_party/` holds
unmodified git submodules. Fixes to library code are applied to a copy at build
time (see `crates/crengine-sys/build.rs` and `crates/mupdf-sys/build.rs`).

## Fonts

| Font | Where | License |
| --- | --- | --- |
| Inter (the interface) | `assets/fonts/Inter-*`, `Inter-LICENSE.txt` | SIL Open Font License 1.1 |
| Literata (books) | `assets/fonts/Literata-*`, `Literata-LICENSE.txt` | SIL Open Font License 1.1 |
| URW base 14 fonts (built into MuPDF for PDFs that don't embed theirs) | `third_party/mupdf/resources/fonts/urw/` (`OFL.txt`) | SIL Open Font License 1.1 |
| Noto Sans (a subset, for phonetic letters and marks) | `assets/fonts/NotoSans-IPA.ttf`, `NotoSans-LICENSE.txt` | SIL Open Font License 1.1 |
| Charis (serif font pack, a download) | `assets/font-packs/serif/Charis-*` | SIL Open Font License 1.1 |
| Source Serif 4 (serif font pack, a download) | `assets/font-packs/serif/SourceSerif4-*` | SIL Open Font License 1.1 |
| EB Garamond (serif font pack, a download) | `assets/font-packs/serif/EBGaramond-*` | SIL Open Font License 1.1 |
| Atkinson Hyperlegible Next (sans-serif font pack, a download) | `assets/font-packs/sans/AtkinsonHyperlegibleNext-*` | SIL Open Font License 1.1 |
| Noto Serif (scripts font pack, a download) | `assets/font-packs/scripts/NotoSerif*`, `NotoSerif-LICENSE.txt` | SIL Open Font License 1.1 |
| Padauk (scripts font pack, a download) | `assets/font-packs/scripts/Padauk-*`, `Padauk-LICENSE.txt` | SIL Open Font License 1.1 |
| Noto Sans and Noto Sans CJK script fonts (desktop simulator only, not in releases) | `assets/fonts/sim-scripts/Noto*`, `Noto-LICENSE.txt` | SIL Open Font License 1.1 |
| RIT Meera New, Malayalam (desktop simulator only, not in releases) | `assets/fonts/sim-scripts/RIT-MeeraNew.otf`, `RIT-MeeraNew-LICENSE.txt` | SIL Open Font License 1.1 |

## Icons

The icons in `assets/icons/` come from [Lucide](https://lucide.dev), lightly
adapted, under the ISC License. See `assets/icons/LICENSE.txt`.

## Data

| Data | Where | License |
| --- | --- | --- |
| WordNet 3.0 exceptions, used for English base forms | `assets/wordforms/english-exceptions.txt`, `WordNet-LICENSE.txt` | WordNet License (Princeton University) |
| Hyphenation patterns (crengine's, converted mostly from the TeX `hyph-utf8` patterns) | `third_party/crengine/cr3gui/data/hyph/` | Per file, as named with its source and authors in its header comment |
| OpenCorpora morphological dictionary, source of the Russian word-form pack `ru.vwf` | `assets/wordforms/opencorpora/` (`ATTRIBUTION.txt`, `LICENSE-CC-BY-SA-3.0.txt`) | CC BY-SA 3.0 |

The test books in `crates/verso/tests/fixtures/` are original, generated by
the scripts in `scripts/`, and licensed with Verso.
