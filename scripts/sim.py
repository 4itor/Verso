"""Shared helpers for the simulator capture scripts (`scripts/capture-*.py`).

Each scene runs the debug simulator headless (`--screenshot`) with its own
data folder, so captures never touch real state:

    import sim
    out = sim.out_dir('home')
    data = sim.state(out / 'state/home', books, {'orientation': 'landscape'})
    sim.run(out / 'home.png', sim.tap(sim.library_card_center((1696, 1272), 300)), data, books)

Taps are worked out from the theme's millimetre sizes (`ui/theme.rs`), so a
scene plays on every screen. When a layout changes, fix the position here
once. Run `cargo build` first.

Two environment variables, read at import (set them before running a
capture script), keep runs apart and in one language:

- SIM_OUT_ROOT: the output root out_dir writes under. A relative path
  goes under screenshots/ (SIM_OUT_ROOT=before-1 writes to
  screenshots/before-1/) unless it already starts with screenshots/,
  which is taken from the repository root; an absolute path is used
  as-is. Unset, the root is screenshots/. compare(a, b) (or
  python3 scripts/sim.py a b) lists the PNGs that differ between two
  roots, resolved the same way.
- SIM_LANGUAGE: the interface language for every scene, e.g.
  SIM_LANGUAGE=en-XA for the pseudo-language (developer mode is set
  with it). run() writes it into each data folder's settings.json
  before launching, so a script that rewrites that file between runs
  still captures in the language; run(..., language=None) forces no
  saved language for that scene.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import threading
from urllib.parse import parse_qs, urlsplit

ROOT = Path(__file__).resolve().parents[1]
VERSO = ROOT / 'target/debug/verso'
FIXTURES = ROOT / 'crates/verso/tests/fixtures'

# The simulator's `--device` presets: portrait width, height and dpi.
DEVICES = {
    'basic-167': (600, 800, 167),
    'basic-300': (1072, 1448, 300),
    'pw6': (1272, 1696, 300),
    'colorsoft': (1264, 1680, 300),
    'scribe': (1860, 2480, 300),
}


def mm(v, dpi):
    return round(v * dpi / 25.4)


class Screen:
    """Sizes for one device and orientation, in pixels, and its gestures."""

    def __init__(self, w, h, dpi):
        self.w, self.h, self.dpi = w, h, dpi
        self.size = (w, h)

    def mm(self, v):
        return mm(v, self.dpi)

    def tap(self, x, y):
        return ['--tap', f'{round(x)},{round(y)}']

    def long_press(self, x, y):
        return ['--long-press', f'{round(x)},{round(y)}']

    def swipe(self, x1, y1, x2, y2):
        return ['--swipe', f'{round(x1)},{round(y1)},{round(x2)},{round(y2)}']

    def image_viewer_bar(self):
        """The image viewer's bar buttons ('out', 'in', 'rotate', 'trim',
        'close'), as taps. Trim is shown only for pictures with blank
        margins; without it, Rotate takes its place."""
        y = self.h - self.mm(14) / 2
        size, gap, margin = self.mm(10), self.mm(2), self.mm(5)
        close = self.w - margin - size / 2
        trim = close - gap - size
        return {'out': self.tap(margin + size / 2, y), 'in': self.tap(margin + size + self.mm(14) + size / 2, y),
                'rotate': self.tap(trim - gap - size, y), 'trim': self.tap(trim, y), 'close': self.tap(close, y)}

    def open_book(self):
        """Home's Library card, then the first book in the grid."""
        return [*tap(library_card_center(self.size, self.dpi)), *self.tap(self.mm(5) + self.mm(9), self.mm(42))]

    def menu_button(self, index):
        """Reader Menu's 2+2 joined bottom row: 0=Contents, 1=Notes, 2=Aa, 3=Layout."""
        m = self.mm(5.0)
        wide = self.w > self.h
        narrow = self.w < self.mm(100.0)
        gap = self.mm(2.0 if narrow else 2.6)
        aa_w = self.mm(14.0 if narrow else 17.5)
        layout_w = self.mm(12.0 if narrow else 21.5)
        left_w = self.w - 2 * m - gap - (aa_w + layout_w)
        y = self.h - self.mm(3.7 if wide else 4.5) - self.mm(10.0) / 2
        xs = [
            m + left_w / 4,
            m + 3 * left_w / 4,
            m + left_w + gap + aa_w / 2,
            m + left_w + gap + aa_w + layout_w / 2,
        ]
        return self.tap(xs[index], y)

    def passage_highlight(self, top, bottom, hold=False):
        """The passage bar's Highlight cell for a selection spanning `top` to
        `bottom`: the bar sits below it, or above when it doesn't fit.
        `hold` long-presses it, which opens the style picker."""
        h, clearance = self.mm(11.5), self.mm(4.5)
        y = bottom + clearance if bottom + clearance + h <= self.h - self.mm(5) else top - clearance - h
        width = min(self.w - 2 * self.mm(5), self.mm(115))
        return (self.long_press if hold else self.tap)(self.mm(5) + width / 14, y + h / 2)

    def notes_row(self, index, chips=False):
        """Row `index` (15 mm each) of the Notes list, under the filter and,
        on colour screens (`chips`), the colour chips."""
        top = self.mm(13) + self.mm(2) + self.mm(9) + self.mm(3) + self.mm(9)
        if chips:
            top += self.mm(2) + self.mm(9)
        return self.tap(self.w / 2, top + self.mm(3) + self.mm(15) * index + self.mm(15) / 2)

    def notes_chip(self, index):
        """Notes' colour chip `index` (yellow, orange, blue, pink, green)."""
        y = self.mm(13) + self.mm(2) + self.mm(9) + self.mm(3) + self.mm(9) + self.mm(2) + self.mm(9) / 2
        return self._columns(index, 5, y)

    def detail_row(self, row, index):
        """A highlight's details: `row` 0 is the style row (fill, underline,
        strikethrough, in the row's left half), 1 the colour row on colour
        screens."""
        pager = self.h - self.mm(11)
        gap, target = self.mm(3), self.mm(9)
        styles = pager - 3 * (target + gap)
        y = styles - row * (target + gap) + target / 2
        if row:
            return self._columns(index, 5, y)
        half = (self.w - 2 * self.mm(5) - gap) / 2
        return self.tap(self.mm(5) + half * (2 * index + 1) / 6, y)

    def detail_adjust(self):
        """A highlight's details: the Adjust button, right of the styles."""
        pager = self.h - self.mm(11)
        gap, target = self.mm(3), self.mm(9)
        y = pager - 3 * (target + gap) + target / 2
        return self.tap(self.w - self.mm(5) - (self.w - 2 * self.mm(5) - gap) / 4, y)

    def _columns(self, index, count, y):
        m = self.mm(5)
        return self.tap(m + (self.w - 2 * m) * (2 * index + 1) / (2 * count), y)

    def _text_sheet_top(self):
        wide = self.w > self.h
        top_pad = self.mm(1.5 if wide else 2.0)
        bottom_pad = self.mm(2.5 if wide else 3.0)
        head_h = self.mm(10.0)
        head_gap = self.mm(1.2 if wide else 1.6)
        body_gap = self.mm(1.2 if wide else 1.6)
        caption_h = math.ceil((6.5 * self.dpi / 72.0) * 1.2)
        caption_gap = self.mm(0.7)
        ctl_h = self.mm(10.0)
        field_h = caption_h + caption_gap + ctl_h
        toggle_h = max(self.mm(9.0), self.mm(9.5))
        div_gap = self.mm(0.6 if wide else 0.8)
        hairline = max(1, self.mm(0.25))
        if wide:
            text_h = (top_pad + head_h + head_gap + field_h + body_gap + field_h
                      + body_gap + hairline + div_gap + toggle_h + bottom_pad)
        else:
            text_h = (top_pad + head_h + head_gap + ctl_h + body_gap + field_h
                      + body_gap + field_h + body_gap + hairline + div_gap + toggle_h + bottom_pad)
        return self.h - text_h

    def text_sheet_tab(self, index):
        """TextSheet header tab (on the Text tab): 0=Text, 1=Format."""
        wide = self.w > self.h
        m = self.mm(5.0)
        top_pad = self.mm(1.5 if wide else 2.0)
        head_h = self.mm(10.0)
        close_x = self.w - m - self.mm(9.0)
        tabs_w = min(close_x - m - self.mm(3.0), self.mm(60.0))
        return self.tap(m + tabs_w * (2 * index + 1) / 4, self._text_sheet_top() + top_pad + head_h / 2)

    def text_sheet_size(self, more=True):
        """TextSheet Size stepper's + side, or its − side (on the Text tab)."""
        wide = self.w > self.h
        m = self.mm(5.0)
        cw = self.w - 2 * m
        y = self._text_sheet_top() + self.mm(1.5 if wide else 2.0) + self.mm(10.0) + self.mm(1.2 if wide else 1.6)
        if wide:
            col_w = (cw - 2 * self.mm(2.8)) / 3
            x = m + col_w + self.mm(2.8)
        else:
            y += self.mm(10.0) + self.mm(1.6)
            col_w = (cw - self.mm(3.2)) / 2
            x = m
        y += math.ceil((6.5 * self.dpi / 72.0) * 1.2) + self.mm(0.7) + self.mm(10.0) / 2
        side = self.mm(4.5)  # inside the stepper's ~9.5 mm end buttons
        return self.tap(x + col_w - side if more else x + side, y)

    def text_sheet_font(self):
        """TextSheet Font pill button (on the Text tab)."""
        wide = self.w > self.h
        m = self.mm(5.0)
        cw = self.w - 2 * m
        top_pad = self.mm(1.5 if wide else 2.0)
        head_h = self.mm(10.0)
        head_gap = self.mm(1.2 if wide else 1.6)
        ctl_h = self.mm(10.0)
        y = self._text_sheet_top() + top_pad + head_h + head_gap
        if wide:
            caption_h = math.ceil((6.5 * self.dpi / 72.0) * 1.2)
            col_w = (cw - 2 * self.mm(2.8)) / 3
            return self.tap(m + col_w / 2, y + caption_h + self.mm(0.7) + ctl_h / 2)
        return self.tap(m + cw / 2, y + ctl_h / 2)


def device_screens(devices=('pw6', 'basic-167')):
    """(device, orientation, Screen) for each device in both orientations."""
    for device in devices:
        w, h, dpi = DEVICES[device]
        yield device, 'portrait', Screen(w, h, dpi)
        yield device, 'landscape', Screen(h, w, dpi)


def tap(point):
    return ['--tap', f'{round(point[0])},{round(point[1])}']


def hold(point):
    return ['--long-press', f'{round(point[0])},{round(point[1])}']


# Positions on Home and in Library, by screen size (w, h) and dpi.

def library_card_center(size, dpi):
    """Home's Library card, the left of the two bottom cards."""
    w, h = size
    margin, target = mm(5.0, dpi), mm(9.0, dpi)
    card_h = max(target, min(mm(13.2, dpi), h // 8))
    card_w = (w - 2 * margin - mm(3.0, dpi)) // 2
    return margin + card_w // 2, h - margin - card_h // 2


def stats_card_center(size, dpi):
    """Home's Reading stats card, beside the Library card."""
    x, y = library_card_center(size, dpi)
    return size[0] - x, y


def grid_cell_center(size, dpi, col, row, search=False):
    """A Library grid cell; `search` for the grid under the search bar."""
    w, h = size
    margin, top_bar, target = mm(5.0, dpi), mm(13.0, dpi), mm(9.0, dpi)
    cols, rows = (6, 2) if w > h else ((3, 3) if w < mm(100.0, dpi) else (4, 3))
    gap_x = mm(2.6 if cols == 6 else (2.8 if cols == 3 else 3.4), dpi)
    gap_y = mm(2.0, dpi)
    if search:
        y, gap = top_bar + mm(2.0, dpi), mm(2.0, dpi)
        header_y = y + target + mm(1.8, dpi) if w > h else y + 2 * target + gap + mm(1.7, dpi)
        grid_top = header_y + mm(7.0, dpi) + mm(1.8, dpi)
    else:
        grid_top = top_bar + mm(2.2, dpi) + mm(11.0, dpi) + mm(2.9, dpi)
    cell_w = (w - 2 * margin - gap_x * (cols - 1)) // cols
    cell_h = (max(target, h - margin - grid_top) - gap_y * (rows - 1)) // rows
    return margin + col * (cell_w + gap_x) + cell_w // 2, grid_top + row * (cell_h + gap_y) + cell_h // 2


def library_sort_center(size, dpi):
    """The sort button in the header of a Library folder that fits one page
    (with more, the pager pushes it and New folder left)."""
    w, _ = size
    margin, target, icon = mm(5.0, dpi), mm(9.0, dpi), mm(5.0, dpi)
    return w - margin - icon // 2 - target, mm(13.0, dpi) + mm(2.2, dpi) + mm(5.7, dpi)


def _exit_cx(w, dpi):
    return w - mm(5.0, dpi) - mm(5.0, dpi) // 2, mm(10.0 if w < mm(100.0, dpi) else 10.5, dpi)


def settings_button_center(size, dpi):
    exit_cx, exit_step = _exit_cx(size[0], dpi)
    return exit_cx - exit_step, mm(13.0, dpi) // 2


def search_button_center(size, dpi):
    exit_cx, exit_step = _exit_cx(size[0], dpi)
    group_step = mm(10.0 if size[0] < mm(100.0, dpi) else 12.2, dpi)
    return exit_cx - exit_step - mm(9.0, dpi) - group_step - mm(9.0, dpi), mm(13.0, dpi) // 2


def settings_row_center(size, dpi, index):
    """Row `index` of Settings' list: Reading, Display, Library, Dictionaries
    & translation, Wi-Fi & transfer, Updates & downloads, Help, Advanced. One
    column where eight rows of 12 mm fit, else two of four."""
    w, h = size
    top = mm(13.0, dpi) + mm(2.0, dpi)
    area_h = h - mm(5.0, dpi) - top
    per = 8 if area_h // 8 >= mm(12.0, dpi) else 4
    row_h = min(area_h // per, mm(15.0, dpi))
    column = index // per
    x = w // 2 if per == 8 else (w // 2) * column + w // 4
    return x, top + (index % per) * row_h + row_h // 2


def menu_point(size, dpi, anchor, count, index):
    """Item `index` of a `count`-item PopupMenu opened at `anchor` (column-major)."""
    w, h = size
    margin, top = mm(5.0, dpi), mm(13.0, dpi)
    available = h - top - 2 * margin - 2 * mm(1.0, dpi)
    columns = 2 if available // count < mm(9.0, dpi) else 1
    rows = (count + columns - 1) // columns
    row = min(mm(12.0, dpi), available // rows)
    height = row * rows + 2 * mm(1.0, dpi)
    width = min(mm(70.0 * columns, dpi), w - 2 * margin)
    x, y = anchor
    centered = max(margin, min(x - width // 2, w - margin - width))
    below, above = y + mm(2.0, dpi), y - mm(2.0, dpi) - height
    if below + height <= h - margin:
        mx, my = centered, below
    elif above >= top + margin:
        mx, my = centered, above
    else:
        right = x + mm(2.0, dpi)
        mx = max(margin, min(right if right + width <= w - margin else x - mm(2.0, dpi) - width, w - margin - width))
        my = max(top + margin, min(y - height // 2, max(top + margin, h - margin - height)))
    col_w = (width - 2 * mm(0.35, dpi)) // columns
    return mx + mm(0.35, dpi) + (index // rows) * col_w + col_w // 2, my + mm(1.0, dpi) + (index % rows) * row + row // 2


# Folders, state and running.

# language=_UNSET on the helpers below means "the capture language"
# (SIM_LANGUAGE); an explicit code overrides it, and None forces no
# saved language.
_UNSET = object()
LANGUAGE = (os.environ.get('SIM_LANGUAGE') or '').strip() or None


def _capture_root(value):
    """An output root: a relative path under screenshots/ (unless it
    already starts with screenshots/, taken from the repository root),
    or an absolute path; no value is screenshots/ itself."""
    if value is None or not str(value).strip():
        return ROOT / 'screenshots'
    root = Path(str(value).strip()).expanduser()
    if root.is_absolute():
        return root
    if root.parts[:1] == ('screenshots',):
        return ROOT / root
    return ROOT / 'screenshots' / root


OUT_ROOT = _capture_root(os.environ.get('SIM_OUT_ROOT'))


def with_language(settings=None, language=_UNSET):
    """A copy of the settings dict with the capture language applied:
    'language' in settings.json, plus developer mode for the
    pseudo-language 'en-XA', which needs it (the app matches that code
    exactly, so any casing of it is canonicalised to 'en-XA'). With no
    capture language and no explicit argument, a language the settings
    themselves carry is kept; an explicit language=None drops it."""
    result = dict(settings or {})
    code = LANGUAGE if language is _UNSET else language
    if code is None and language is _UNSET:
        code = result.get('language')
    code = str(code).strip() if code else None
    if code and code.lower() == 'en-xa':
        code = 'en-XA'
    if code:
        result['language'] = code
        if code == 'en-XA':
            result['developer'] = True
    elif language is not _UNSET:
        result.pop('language', None)
    return result


def apply_language(data, language=_UNSET):
    """Write the capture language into data/settings.json (a fresh file
    if none is there) and return data. Leaves the file alone when no
    language applies, so a scene keeps the settings it was given."""
    if language is _UNSET and LANGUAGE is None:
        return data
    path = Path(data) / 'settings.json'
    settings = read_json(path) if path.is_file() else {}
    path.parent.mkdir(parents=True, exist_ok=True)
    write_json(path, with_language(settings, language))
    return data


def out_dir(name, clean=False):
    """The output root's <name>/ (gitignored by default), emptied first
    if 'clean'."""
    out = OUT_ROOT / name
    if clean:
        shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True, exist_ok=True)
    return out


def compare(left, right):
    """The capture PNGs that differ between output roots left and right
    (resolved like SIM_OUT_ROOT), as sorted paths relative to the roots.
    A PNG missing on one side counts as differing; the list is empty
    when the roots hold identical captures. PNGs inside a capture's
    state (state, state-*, *-state, cache) are skipped: generated covers
    and caches there are keyed by the root's absolute path, so they
    differ between any two roots even when every capture is identical."""
    def pngs(root):
        root = _capture_root(root)
        if not root.is_dir():
            return {}
        found = {}
        for p in root.rglob('*.[pP][nN][gG]'):
            parts = p.relative_to(root).parts
            if any(part in ('state', 'cache') or part.startswith('state-') or part.endswith('-state')
                   for part in parts[:-1]):
                continue
            found[p.relative_to(root).as_posix()] = p
        return found

    a, b = pngs(left), pngs(right)
    return [name for name in sorted(set(a) | set(b))
            if name not in a or name not in b or a[name].read_bytes() != b[name].read_bytes()]


def books(folder, *fixtures):
    """A folder holding copies of the named fixture EPUBs."""
    folder.mkdir(parents=True, exist_ok=True)
    for name in fixtures:
        shutil.copyfile(FIXTURES / name, folder / name)
    return folder


def epub(path, title, author='Verso', series=None, index=None, subjects=(), chars=0, language='en', body=None,
         toc=None):
    """A small original text-only EPUB with the given metadata (Calibre's
    series fields when `series` is set, a dc:subject for each of `subjects`),
    padded to about `chars` characters of text for its length. `toc` is a
    list of (level, title, id) for a nested NCX pointing at ids in `body`.
    A list `body` makes one spine section per entry (text.xhtml, text1.xhtml,
    …; a toc id may name its file as 'text1.xhtml#id'), each padded to
    `chars` and stored uncompressed: crengine caches, and so lays out in
    part, only multi-section files of 30 KB or more."""
    from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo
    from xml.sax.saxutils import escape
    path.parent.mkdir(parents=True, exist_ok=True)
    meta = (f'<dc:title>{escape(title)}</dc:title><dc:creator>{escape(author)}</dc:creator>'
            f'<dc:language>{language}</dc:language><dc:identifier id="id">verso-{abs(hash((title, author)))}</dc:identifier>')
    meta += ''.join(f'<dc:subject>{escape(s)}</dc:subject>' for s in subjects)
    if series:
        meta += f'<meta name="calibre:series" content="{escape(series)}"/>'
        if index is not None:
            meta += f'<meta name="calibre:series_index" content="{index}"/>'
    content = body if body is not None else f'<h1>{escape(title)}</h1><p>An original little book for captures.</p>'
    sections = content if isinstance(content, list) else [content]
    files = ['text.xhtml', *(f'text{i}.xhtml' for i in range(1, len(sections)))]
    entries = {
        'mimetype': b'application/epub+zip',
        'META-INF/container.xml': b'<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>'
                                  b'<rootfile full-path="OPS/book.opf" media-type="application/oebps-package+xml"/>'
                                  b'</rootfiles></container>',
        'OPS/book.opf': (f'<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id">'
                         f'<metadata xmlns:dc="http://purl.org/dc/elements/1.1/" '
                         f'xmlns:opf="http://www.idpf.org/2007/opf">{meta}</metadata>'
                         f'<manifest>'
                         + ''.join(f'<item id="s{i}" href="{f}" media-type="application/xhtml+xml"/>'
                                   for i, f in enumerate(files))
                         + ('<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>' if toc else '')
                         + f'</manifest><spine{" toc=\"ncx\"" if toc else ""}>'
                         + ''.join(f'<itemref idref="s{i}"/>' for i in range(len(files)))
                         + '</spine></package>')
        .encode(),
    }
    for f, section in zip(files, sections):
        entries[f'OPS/{f}'] = (f'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{escape(title)}</title></head>'
                               f'<body>{section}{_padding(chars)}</body></html>').encode()
    if toc:
        points, depth = '', 0
        for n, (level, label, anchor) in enumerate(toc):
            points += '</navPoint>' * (depth - level + 1)
            points += (f'<navPoint id="p{n}" playOrder="{n + 1}"><navLabel><text>{escape(label)}</text></navLabel>'
                       f'<content src="{anchor if "#" in anchor else "text.xhtml#" + anchor}"/>')
            depth = level
        points += '</navPoint>' * depth
        entries['OPS/toc.ncx'] = ('<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><head/>'
                                  f'<docTitle><text>{escape(title)}</text></docTitle><navMap>{points}</navMap></ncx>').encode()
    with ZipFile(path, 'w') as archive:
        for name, data in entries.items():
            info = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.compress_type = 0 if name == 'mimetype' or len(files) > 1 else ZIP_DEFLATED
            archive.writestr(info, data)
    return path


def _padding(chars):
    """About `chars` characters of original filler text, in paragraphs."""
    paragraph = '<p>' + 'The lamps along the quay came on one by one as the tide turned. ' * 16 + '</p>'
    return paragraph * (chars // (len(paragraph) - 7))


def state(path, library=None, settings=None, files=None):
    """A fresh data folder. `library` (a folder or a list) goes into
    settings.json's library_folders; `files` maps file names to JSON.
    First-time setup counts as done unless `settings` says otherwise.
    The capture language (SIM_LANGUAGE) is applied on top of it;
    `run()` applies it again at launch."""
    shutil.rmtree(path, ignore_errors=True)
    path.mkdir(parents=True)
    folders = [str(f) for f in (library if isinstance(library, (list, tuple)) else [library]) if f]
    write_json(path / 'settings.json', {'setup_done': True,
                                        **({'library_folders': folders} if library is not None else {}),
                                        **with_language(settings)})
    for name, value in (files or {}).items():
        write_json(path / name, value)
    return path


def run(png, steps=(), data=None, library=None, *, size=None, device=None, screen=None, env=None,
        timeout=120, quiet=True, codes=(0,), language=_UNSET):
    """One headless simulator run: `steps` then a screenshot to `png`.
    `size` is ((w, h), dpi); `device` a DEVICES preset; `library` sets
    VERSO_BOOKS (a folder or a list). `language` defaults to the capture
    language (SIM_LANGUAGE) and is written into `data`'s settings.json
    before launching, `language=None` forcing no saved language; it
    needs a data folder. Returns `data`."""
    if language is not _UNSET or LANGUAGE is not None:
        if not data:
            raise ValueError('sim.run: a language needs a data folder to write it into (pass data=...)')
        apply_language(data, language)
    full = {k: v for k, v in os.environ.items() if not k.startswith('VERSO_')}
    full.update(VERSO_SIM_BATTERY='82', RUST_LOG='error')
    if data:
        full['VERSO_DATA'] = str(data)
    if library:
        full['VERSO_BOOKS'] = os.pathsep.join(map(str, library if isinstance(library, (list, tuple)) else [library]))
    if size:
        (w, h), dpi = size
        full.update(VERSO_SIM_SIZE=f'{w}x{h}', VERSO_SIM_DPI=str(dpi))
    full.update(env or {})
    args = [str(VERSO), *(['--device', device] if device else []), '--screenshot', str(png), *map(str, steps),
            *(['--screen', screen] if screen else [])]
    code = subprocess.run(args, env=full, cwd=ROOT, timeout=timeout,
                          stderr=subprocess.DEVNULL if quiet else None).returncode
    assert code in codes, f'{Path(png).name}: exit code {code}'
    return data


def wikipedia():
    """A local Wikipedia with original text: "mercury" has 10 matches,
    "nothing" none, and any other word redirects to an article. Returns the
    value for VERSO_WIKIPEDIA_URL."""
    text = 'This is original sample text for the captures, with sentences long enough to wrap on every screen. ' * 5

    def answer(language, query):
        words = query.get('srsearch')
        if words:
            titles = ['Greeting', f'{words} (song)', 'Salutation', 'Good morning']
            if words == 'mercury':
                titles = [f'Mercury ({kind})' for kind in (
                    'planet', 'element', 'mythology', 'band', 'album', 'car', 'newspaper', 'river', 'surname', 'film')]
            hits = [{'title': t, 'snippet': f'A line of the article about {t}, which is cut short'} for t in titles]
            if words != 'mercury':
                hits[0]['redirecttitle'] = words
            return {'search': [] if words == 'nothing' else hits}
        title = query['titles']
        extract = f'{title} is an article. {text}\n{text}\n\n\n== History ==\n=== Origins ===\n{text}\n== Uses ==\n{text}'
        return {'pages': [{'title': title, 'extract': extract,
                           'canonicalurl': f'https://{language}.wikipedia.org/wiki/{title.replace(" ", "_")}'}]}

    return _serve(lambda language, query: {'query': answer(language, query)}) + '/{lang}'


def translator():
    """A local Google Translate with original text, which finds everything to
    be English: "busy" is refused, "flaky" (which is Portuguese) every other
    time, and passages get several pages. Returns the value for VERSO_TRANSLATE_URL."""
    text = 'Dies ist ein eigener Beispieltext für die Aufnahmen, mit Sätzen, die auf jedem Bildschirm umbrechen. '
    asked = []

    def answer(_, query):
        words = query['q']
        asked.append(words)
        if words == 'busy' or words == 'flaky' and asked.count(words) % 2:
            return None
        answer = '\n'.join([text * 4] * 5) if len(words) > 60 else 'Übersetzung'
        return [[[answer, words]], None, 'pt' if words == 'flaky' else 'en']

    return _serve(answer) + '/translate'


def _serve(answer):
    """Serves `answer(path, parameters)` as JSON, or error 429 for None, and
    returns the server's address."""
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self, form=''):
            url = urlsplit(self.path)
            query = {k: v[0] for k, v in parse_qs(url.query + '&' + form).items()}
            reply = answer(url.path.strip('/'), query)
            body = json.dumps(reply).encode()
            self.send_response(429 if reply is None else 200)
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            self.do_GET(self.rfile.read(int(self.headers['Content-Length'])).decode())

        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f'http://127.0.0.1:{server.server_port}'


def opds_catalogs():
    """Serve the OPDS fixtures (`crates/verso/tests/fixtures/opds/`) on
    localhost, and return a catalogue saved in a capture's `catalogs.json`
    whose address is the first catalog's root. The fixtures are written for
    their own servers' addresses (Calibre's `192.168.1.20:8080`, Gutenberg's
    `www.gutenberg.org`), so each is served with its links rewritten onto
    this server: a named fixture is its own root (`/calibre.opds.xml` for
    calibre, likewise the others), and a link naming another fixture's root
    points at that fixture, so paging and sections walk between them. Search
    templates resolve the same way, and a query is answered with the
    Gutenberg search fixture. Returns the dict for `state(..., files=...)`'s
    `catalogs.json`."""
    import re
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    FIXTURES_OPDS = FIXTURES / 'opds'
    # The fixture servers' own addresses, as their links spell them.
    ORIGINS = [
        'http://192.168.1.20:8080',
        'http://192.168.1.30:8083',
        'https://www.gutenberg.org',
        'https://standardebooks.org',
    ]
    # A fixture's own root path, as other fixtures link to it.
    ROOTS = {
        'calibre.opds.xml': '/opds',
        'calibre-web.opds.xml': '/opds',
        'cops.opds.xml': '/feed.php',
        'kavita.opds.xml': '/api/opds/example-key',
        'gutenberg-book.opds.xml': '/ebooks/84.opds',
        'gutenberg-search.opds.xml': '/ebooks/search.opds/',
        'standard-ebooks.opds.xml': '/feeds/opds',
    }

    def rewritten(name, base):
        text = (FIXTURES_OPDS / name).read_bytes().decode('utf-8', 'replace')
        for origin in ORIGINS:
            text = text.replace(origin, base)
        for fixture, root in ROOTS.items():
            if fixture != name:
                text = text.replace(root, '/' + fixture)
        # A remaining bare root (this fixture's own, or an unknown one):
        # its own root serves itself.
        text = text.replace('"/opds"', '"/' + name + '"').replace("'/opds'", "'/" + name + "'")
        text = text.replace('href="/opds"', 'href="/' + name + '"').replace('href="/opds/', 'href="/' + name + '/')
        return text.encode()

    def capture_feed(base):
        """A one-book feed for the book-sheet capture: a real cover link
        and EPUB/PDF acquisitions on this server."""
        return (
            '<feed xmlns="http://www.w3.org/2005/Atom">'
            '<title>Capture catalogue</title><id>urn:capture</id>'
            '<updated>2026-01-01T00:00:00Z</updated>'
            '<entry><title>The Capture Book</title><id>capture-book-1</id>'
            '<author><name>Capture Author</name></author>'
            '<summary type="text">A short original summary for the capture.</summary>'
            f'<link rel="http://opds-spec.org/acquisition" type="application/epub+zip" length="1048576" href="{base}/book.epub"/>'
            f'<link rel="http://opds-spec.org/acquisition" type="application/pdf" length="2097152" href="{base}/book.pdf"/>'
            f'<link rel="http://opds-spec.org/image/thumbnail" type="image/png" href="{base}/cover.png"/>'
            f'<link rel="http://opds-spec.org/image" type="image/png" href="{base}/cover.png"/>'
            '</entry></feed>'
        ).encode()

    def cover_png():
        """A small original 288x432 PNG cover (a dark banded pattern)."""
        import zlib
        w, h = 288, 432
        raw = bytearray()
        for y in range(h):
            raw.append(0)
            for x in range(w):
                if y < h // 3:
                    raw += bytes((230, 40, 40))
                elif y < 2 * h // 3:
                    raw += bytes((40, 230, 40))
                else:
                    raw += bytes((40, 40, 230))
        def chunk(tag, data):
            c = struct.pack('>I', len(data)) + tag + data
            return c + struct.pack('>I', zlib.crc32(tag + data) & 0xffffffff)
        return (b'\x89PNG\r\n\x1a\n'
                + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                + chunk(b'IDAT', zlib.compress(bytes(raw)))
                + chunk(b'IEND', b''))

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            base = f'http://127.0.0.1:{self.server.server_port}'
            path = urlsplit(self.path).path
            if path == '/capture-sheet.xml':
                body = capture_feed(base)
                self.send_response(200)
                self.send_header('Content-Type', 'application/atom+xml;profile=opds-catalog')
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
            if path == '/cover.png':
                body = cover_png()
                self.send_response(200)
                self.send_header('Content-Type', 'image/png')
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
            if path in ('/book.epub', '/book.pdf'):
                # Half the book, then a stall, so a capture taken after
                # --settle shows the download in progress.
                total = 1048576 if path.endswith('epub') else 2097152
                self.send_response(200)
                self.send_header('Content-Type', 'application/epub+zip' if path.endswith('epub') else 'application/pdf')
                self.send_header('Content-Length', str(total))
                self.end_headers()
                try:
                    self.wfile.write(b'\x00' * (total // 2))
                    self.wfile.flush()
                    import time
                    time.sleep(120)
                except (BrokenPipeError, ConnectionResetError):
                    pass
                return
            name = path.strip('/').split('/')[0]
            if name not in ROOTS:
                name = 'gutenberg-search.opds.xml' if 'search' in path else 'calibre.opds.xml'
            body = rewritten(name, base)
            self.send_response(200)
            self.send_header('Content-Type', 'application/atom+xml;profile=opds-catalog')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    root = f'http://127.0.0.1:{server.server_port}/calibre.opds.xml'
    return {'version': 1, 'catalogs': [{
        'id': 'sim-calibre', 'name': 'Sim catalogue', 'url': root,
        'username': '', 'password': '', 'preset': 'calibre',
    }]}


def kosync(record, delay=0.0):
    """A local kosync server whose every book has `record` (progress,
    percentage, device, device_id; `age` seconds old), answered after
    `delay` seconds; pushes are accepted. Returns the progress_sync settings
    that point at it, with sync On and both directions Automatic."""
    import hashlib
    import time

    class Handler(BaseHTTPRequestHandler):
        def reply(self, value):
            body = json.dumps(value).encode()
            self.send_response(200)
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            time.sleep(delay)
            if self.path.endswith('/users/auth'):
                return self.reply({'authorized': 'OK'})
            fields = {k: v for k, v in record.items() if k != 'age'}
            self.reply({**fields, 'document': self.path.rsplit('/', 1)[1],
                        'timestamp': int(time.time()) - record.get('age', 0)})

        def do_PUT(self):
            self.rfile.read(int(self.headers['Content-Length']))
            self.reply({'document': 'any', 'timestamp': int(time.time())})

        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return {'on': True, 'check': 'automatic', 'send': 'automatic', 'preset': 'other', 'address': f'http://127.0.0.1:{server.server_port}',
            'username': 'reader', 'key': hashlib.md5(b'password').hexdigest()}


def read_json(path):
    return json.loads(Path(path).read_text())


def write_json(path, value):
    Path(path).write_text(json.dumps(value, ensure_ascii=False))


def dictionary(root, name, words):
    """An original StarDict (XDXF) dictionary in root/dictionaries/<name>;
    `words` is a list of (headword, definition markup)."""
    folder = root / 'dictionaries' / name
    folder.mkdir(parents=True, exist_ok=True)
    data, index = b'', b''
    for word, text in words:
        value = text.encode()
        index += word.encode() + b'\0' + struct.pack('>II', len(data), len(value))
        data += value
    (folder / 'test.ifo').write_text("StarDict's dict ifo file\nversion=3.0.0\n" +
                                     f'bookname={name}\nwordcount={len(words)}\nidxfilesize={len(index)}\n'
                                     'idxoffsetbits=32\nsametypesequence=x\n')
    (folder / 'test.idx').write_bytes(index)
    (folder / 'test.dict').write_bytes(data)


def dictionary_catalog(folder, sizes=None, generated='2026-12-01'):
    """The packs of dist/dictionaries/packs.toml as a dictionary catalog in
    `folder`, signed with a throwaway key (needs minisign). `sizes` maps
    pack ids to download sizes; others get a few MB. Archives are named but
    not made. Returns the catalog and the key's path, for
    VERSO_DICTIONARY_KEY; serve it with `serve_dictionaries`."""
    import hashlib
    import tomllib
    spec = tomllib.loads((ROOT / 'dist/dictionaries/packs.toml').read_text())
    packs = []
    for p in spec['packs']:
        source = spec['sources'][p['source']]
        download = (sizes or {}).get(p['id'], 3_000_000 + len(p['id']) * 611_000)
        sha = hashlib.sha256(p['id'].encode()).hexdigest()
        packs.append({'id': p['id'], 'version': sha[:16], 'name': p['name'], 'description': p['description'],
                      'kind': p.get('kind', 'dictionary'), 'languages': {'from': p['from'], 'to': p['to']},
                      'variant': p.get('variant', 'full'), 'download': download, 'unpacked': download * 3,
                      'sha256': sha, 'archive': f"{p['id']}-{sha[:16]}.tar.gz", 'index_format': 2,
                      'licence': spec['licences'][source['licence']]['name'], 'attribution': source['attribution'],
                      'source_url': source['home'], 'min_app': '0.0.1'})
    catalog = {'format': 1, 'generated': generated, 'packs': sorted(packs, key=lambda p: p['id'])}
    folder.mkdir(parents=True, exist_ok=True)
    write_json(folder / 'catalog.json', catalog)
    key, secret = folder / 'catalog.pub', folder / 'catalog.key'
    subprocess.run(['minisign', '-G', '-W', '-f', '-p', key, '-s', secret], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(['minisign', '-S', '-s', secret, '-m', folder / 'catalog.json', '-t',
                    f'verso-dictionaries {generated}'], check=True, stdout=subprocess.DEVNULL)
    return catalog, key


def serve_dictionaries(folder, catalog, stall=None, part=0.4):
    """Serves `folder`'s catalog.json and signature, and archives of
    `catalog`'s packs (zeros, so they fail the hash check); pack `stall`'s
    archive stops after `part` of it, so its row stays downloading. Returns
    the value for VERSO_DICTIONARY_URL."""
    import time
    sizes = {p['archive']: (p['id'], p['download']) for p in catalog['packs']}

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            name = urlsplit(self.path).path.strip('/')
            if name in ('catalog.json', 'catalog.json.minisig'):
                body = (Path(folder) / name).read_bytes()
                self.send_response(200)
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
            if name not in sizes:
                self.send_response(404)
                self.end_headers()
                return
            pack, size = sizes[name]
            self.send_response(200)
            self.send_header('Content-Length', str(size))
            self.end_headers()
            sent = int(size * part) if pack == stall else size
            for start in range(0, sent, 1 << 20):
                self.wfile.write(bytes(min(1 << 20, sent - start)))
            self.wfile.flush()
            if sent < size:
                time.sleep(120)

        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f'http://127.0.0.1:{server.server_port}/catalog.json'


# ---- The Wi-Fi transfer page in a browser ----

class WebApp:
    """The Wi-Fi transfer page, served by a headless simulator held open
    (`--hold`) on the Wi-Fi transfer screen, for browser captures:

        data = sim.state(out / 'state/web', books)
        sim.screenshots(data, ['Screenshot 2026-12-09 14.32.10.png'])
        with sim.WebApp(data, books) as app, sim.Chrome() as page:
            ann = app.books()[0]['annotation_id']
            sim.highlights(data, ann, [{'quotation': 'A line worth keeping'}])
            page.goto(app.url, 390)
            page.shot(out / 'books-390.png')

    `transfer` is VERSO_SIM_TRANSFER (`code=none`: no sign-in). The
    annotation identity comes from the library the simulator scanned."""

    def __init__(self, data, library, port=18080, transfer='code=none'):
        self.data, self.library, self.port, self.transfer = Path(data), library, port, transfer
        self.url = f'http://127.0.0.1:{port}/'
        self.proc = None

    def __enter__(self):
        import time
        import urllib.request
        if LANGUAGE is not None:
            apply_language(self.data)
        env = {k: v for k, v in os.environ.items() if not k.startswith('VERSO_')}
        env.update(VERSO_SIM_BATTERY='82', RUST_LOG='error', VERSO_DATA=str(self.data),
                   VERSO_SIM_TRANSFER=self.transfer, VERSO_TRANSFER_PORT=str(self.port))
        if self.library:
            lib = self.library
            env['VERSO_BOOKS'] = os.pathsep.join(map(str, lib if isinstance(lib, (list, tuple)) else [lib]))
        self.proc = subprocess.Popen([str(VERSO), '--screenshot', str(self.data / 'kindle.png'), '--screen',
                                      'transfer', '--hold'], env=env, cwd=ROOT, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 60
        while True:
            assert self.proc.poll() is None, f'simulator exited with {self.proc.returncode}'
            try:
                urllib.request.urlopen(self.url, timeout=1).read()
                break
            except OSError:
                assert time.monotonic() < deadline, 'the transfer page never answered'
                time.sleep(0.2)
        # The first listing waits for the library scan.
        while not self.books() and self.library and time.monotonic() < deadline:
            time.sleep(0.2)
        return self

    def __exit__(self, *exc):
        self.proc.terminate()
        self.proc.wait(timeout=20)

    def api(self, path):
        import urllib.request
        request = urllib.request.Request(self.url + path.lstrip('/'), headers={'X-Verso-Request': '1'})
        with urllib.request.urlopen(request, timeout=10) as response:
            return json.loads(response.read())

    def books(self):
        """The library's books from library.json (with `annotation_id`)."""
        path = self.data / 'library.json'
        return read_json(path)['books'] if path.exists() else []


def screenshots(data, names, source=FIXTURES / 'markdown-cover.png'):
    """Puts a copy of `source` in the Screenshots folder under each name."""
    folder = Path(data) / 'screenshots'
    folder.mkdir(parents=True, exist_ok=True)
    for name in names:
        shutil.copyfile(source, folder / name)


def highlights(data, book, records):
    """Writes annotation records and their manifest for the book whose
    annotation identity is `book`, replacing any before. Each record is a
    dict of the fields that differ from a plain yellow highlight:
    `quotation`, `note`, `chapter`, `created`, `style`, `color`, `kind`."""
    folder = Path(data) / 'annotations'
    folder.mkdir(parents=True, exist_ok=True)
    ids = []
    for i, fields in enumerate(records):
        rid = f'{book}-{i}'
        record = {'version': 1, 'id': rid, 'book': book, 'fingerprint': '',
                  'range': {'start': f'/body/p[{i + 1}]', 'end': f'/body/p[{i + 1}].10'},
                  'quotation': '', 'created': '2026-12-01 09:00:00', 'chapter': '', 'note': None,
                  'provenance': None, **fields}
        write_json(folder / f'{rid}.json', record)
        ids.append(rid)
    write_json(folder / f'book-{book}.json', {'version': 1, 'records': ids, 'sources': []})


CHROME = next((c for c in ('google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser')
               if shutil.which(c)), None)


class Chrome:
    """Headless Chrome driven over the DevTools protocol on a pipe
    (`--remote-debugging-pipe`: no WebSocket library needed), one tab.
    `goto(url, width)` loads a page at a CSS width (a phone below 600 px),
    `js(expr)` evaluates (awaiting promises), `click(selector)`,
    `wait(expr)` polls until truthy, and `shot(png)` saves the viewport
    (`full=True`: the whole page)."""

    def __init__(self):
        import tempfile
        assert CHROME, 'no Chrome or Chromium on PATH'
        self.profile = tempfile.TemporaryDirectory(prefix='verso-chrome-')
        to_chrome, self._out = os.pipe()
        self._in, from_chrome = os.pipe()
        # Chrome reads commands on fd 3 and writes replies on fd 4.
        self.proc = subprocess.Popen(
            ['sh', '-c', f'exec "$@" 3<&{to_chrome} 4>&{from_chrome}', 'chrome', CHROME, '--headless=new',
             '--remote-debugging-pipe', '--no-first-run', '--no-default-browser-check', '--hide-scrollbars',
             '--disable-gpu', f'--user-data-dir={self.profile.name}', 'about:blank'],
            pass_fds=(to_chrome, from_chrome), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(to_chrome)
        os.close(from_chrome)
        self._buf, self._next, self.session = b'', 0, None
        self.width, self.height = 1100, 800

    def __enter__(self):
        target = self.send('Target.createTarget', url='about:blank')['targetId']
        self.session = self.send('Target.attachToTarget', targetId=target, flatten=True)['sessionId']
        self.send('Page.enable')
        return self

    def __exit__(self, *exc):
        try:
            self.send('Browser.close', session=False)
        except Exception:
            pass
        try:
            self.proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.proc.kill()
        os.close(self._in)
        os.close(self._out)
        self.profile.cleanup()

    def _read(self):
        while b'\0' not in self._buf:
            chunk = os.read(self._in, 1 << 16)
            assert chunk, 'Chrome closed the pipe'
            self._buf += chunk
        message, self._buf = self._buf.split(b'\0', 1)
        return json.loads(message)

    def send(self, method, session=True, **params):
        self._next += 1
        message = {'id': self._next, 'method': method, 'params': params}
        if session and self.session:
            message['sessionId'] = self.session
        os.write(self._out, json.dumps(message).encode() + b'\0')
        while True:
            reply = self._read()
            if reply.get('id') == self._next:
                assert 'error' not in reply, f'{method}: {reply["error"]}'
                return reply.get('result', {})

    def size(self, width, height=None):
        """The viewport in CSS pixels; a phone (2x, touch) below 600 px."""
        phone = width < 600
        self.width, self.height = width, height or (844 if phone else 800)
        self.send('Emulation.setDeviceMetricsOverride', width=self.width, height=self.height,
                  deviceScaleFactor=2 if phone else 1, mobile=phone)
        self.send('Emulation.setTouchEmulationEnabled', enabled=phone)
        # A phone reports a coarse pointer, so (pointer: coarse) CSS applies.
        self.send('Emulation.setEmulatedMedia',
                  features=[{'name': 'pointer', 'value': 'coarse'}] if phone else [])

    def goto(self, url, width=None):
        if width:
            self.size(width)
        self.send('Page.navigate', url=url)
        self.wait('document.readyState === "complete"')

    def js(self, expression):
        result = self.send('Runtime.evaluate', expression=expression, awaitPromise=True, returnByValue=True)
        assert 'exceptionDetails' not in result, f'{expression}: {result["exceptionDetails"]}'
        return result['result'].get('value')

    def wait(self, expression, timeout=10):
        import time
        deadline = time.monotonic() + timeout
        while not self.js(f'!!({expression})'):
            assert time.monotonic() < deadline, f'timed out waiting for {expression}'
            time.sleep(0.1)
        time.sleep(0.15)  # A frame for layout and images.

    def click(self, selector):
        self.wait(f'document.querySelector({json.dumps(selector)})')
        self.js(f'document.querySelector({json.dumps(selector)}).click()')

    def shot(self, png, full=False):
        params = {'format': 'png'}
        if full:
            height = self.js('document.documentElement.scrollHeight')
            params.update(captureBeyondViewport=True,
                          clip={'x': 0, 'y': 0, 'width': self.width, 'height': height, 'scale': 1})
        import base64
        Path(png).parent.mkdir(parents=True, exist_ok=True)
        Path(png).write_bytes(base64.b64decode(self.send('Page.captureScreenshot', **params)['data']))


if __name__ == '__main__':
    if len(sys.argv) != 3:
        print('usage: python3 scripts/sim.py <root-a> <root-b>  # list PNGs that differ', file=sys.stderr)
        sys.exit(2)
    for value in sys.argv[1:]:
        if not _capture_root(value).is_dir():
            print(f'sim.py: no such capture root: {value} (resolved {_capture_root(value)})', file=sys.stderr)
            sys.exit(2)
    differing = compare(sys.argv[1], sys.argv[2])
    for name in differing:
        print(name)
    sys.exit(1 if differing else 0)
