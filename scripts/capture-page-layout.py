#!/usr/bin/env python3
"""Simulator screenshots of the Page layout screen and the reader bars.

Run cargo build first. Outputs live in gitignored screenshots/page-layout/.
Coordinates assume the 1272 x 1696 simulator screen, turned for landscape.
Between them, the layouts show every bar item somewhere: A and B in the
sketch and on the page, the rest (and every item's value) in the picker.
The state seeds a reading speed (20 characters a second) and the simulator
reports an 82% battery, so time left and the battery show values.
The stale scenes try a bigger size in the Text sheet of a multi-section
book, which previews in partial layout: the bars hide page numbers and
counts until the full layout after closing.
The notes scene leaves a chapter's EPUB3 footnotes section out of progress:
a page inside it shows its place in brackets and the main text's percentage.
"""
import sys

import sim

OUT = sim.out_dir('page-layout')

# Home → Library → book → menu → Text or Layout, per orientation.
_PW6_PORTRAIT = sim.Screen(*sim.DEVICES['pw6'])
_PW6_LANDSCAPE = sim.Screen(sim.DEVICES['pw6'][1], sim.DEVICES['pw6'][0], sim.DEVICES['pw6'][2])
_BASIC_PORTRAIT = sim.Screen(*sim.DEVICES['basic-167'])
STEPS = {
    'portrait': {
        'screen': _PW6_PORTRAIT,
        'open': ['--tap', '636,1560', '--tap', '165,500'],
        'menu': ['--tap', '636,848'],
        'text': _PW6_PORTRAIT.menu_button(2),
        'layout': _PW6_PORTRAIT.menu_button(3),
    },
    'landscape': {
        'screen': _PW6_LANDSCAPE,
        'open': ['--tap', '848,1135', '--tap', '165,500'],
        'menu': ['--tap', '848,636'],
        'text': _PW6_LANDSCAPE.menu_button(2),
        'layout': _PW6_LANDSCAPE.menu_button(3),
    },
}


def bar(on, left=None, centre=None, right=None):
    return {'on': on, 'slots': [left, centre, right]}


LAYOUTS = {
    'default': None,
    'a': {
        'top': bar(True, 'chapter_title', 'page_in_chapter', 'percent'),
        'bottom': bar(True, 'chapter_pages_left', 'time_left_chapter', 'page_total'),
        'progress': 'bottom',
    },
    'b': {
        'top': bar(True, 'book_title', 'clock_24h', 'battery'),
        'bottom': bar(True, 'author', 'clock_12h', 'time_left_book'),
        'progress': 'top',
    },
    'to-footer': {'text_to_footer': True},
    # Margin extremes, a lone centre item and the bottom bar off.
    'c': {
        'top': bar(True, None, 'pages_left', None),
        'bottom': bar(False, 'chapter_pages_left', None, 'percent'),
        'margins': {'sides': 2, 'top': 20, 'bottom': 2},
    },
    'off': {'top': bar(False), 'bottom': bar(False), 'progress': 'off'},
    # Without chapter marks the line's strip is only the line.
    'no-marks': {'chapter_marks': False},
    # The line alone: the old way (a bar with empty slots), and in its own strip.
    'empty-bar': {'top': bar(False), 'bottom': bar(True), 'progress': 'bottom', 'standalone_line': True},
    'line-bottom': {'top': bar(False), 'bottom': bar(False), 'progress': 'bottom', 'standalone_line': True},
    'line-top': {'top': bar(False), 'bottom': bar(False), 'progress': 'top', 'standalone_line': True},
}

# The bottom bar's centre slot in the sketch, for the picker.
CENTRE_SLOT = {'portrait': '636,956', 'landscape': '848,691'}


def main():
    only = sys.argv[1:]  # Optional: capture only names containing one of these.
    books = sim.books(OUT / 'books', 'search.epub')
    for orientation, s in STEPS.items():
        scr = s['screen']
        opened = [*s['open'], '--swipe', '1000,700,300,700']  # page 2: a chapter title and progress
        text = [*opened, *s['menu'], *s['text']]
        layout = [*opened, *s['menu'], *s['layout']]
        scenes = {
            'sheet': (None, text),
            'format': (None, [*text, *scr.text_sheet_tab(1)]),
            'font': (None, [*text, *scr.text_sheet_font()]),
            'picker': (None, [*layout, '--tap', CENTRE_SLOT[orientation]]),
        }
        for name, page_layout in LAYOUTS.items():
            scenes['layout-' + name] = (page_layout, layout)
            scenes['reader-' + name] = (page_layout, opened)
        if orientation == 'landscape':
            # Two pages in landscape: the reading page and the Layout editor
            # with the switch on. Portrait is unchanged, so no portrait scenes.
            two_pages = {'two_pages': True}
            scenes['layout-two-pages'] = (two_pages, layout)
            scenes['reader-two-pages'] = (two_pages, opened)
        for name, (page_layout, steps) in scenes.items():
            if only and not any(o in f'{orientation}-{name}' for o in only):
                continue
            capture(f'{orientation}-{name}', orientation, page_layout, steps, books)
    # 6" Basic portrait: Text, Format, Font sheets and Page layout.
    basic = _BASIC_PORTRAIT
    basic_opened = [*basic.open_book(), *basic.swipe(basic.w * 0.8, basic.h / 2, basic.w * 0.2, basic.h / 2)]
    basic_menu = [*basic_opened, *basic.tap(basic.w / 2, basic.h / 2)]
    basic_text = [*basic_menu, *basic.menu_button(2)]
    basic_layout = [*basic_menu, *basic.menu_button(3)]
    for name, steps in {
        'basic-portrait-sheet': basic_text,
        'basic-portrait-format': [*basic_text, *basic.text_sheet_tab(1)],
        'basic-portrait-font': [*basic_text, *basic.text_sheet_font()],
        'basic-portrait-layout-default': basic_layout,
    }.items():
        if only and not any(o in name for o in only):
            continue
        capture(name, 'portrait', None, steps, books, device='basic-167')
    # Portrait: the Text sheet open over a top bar of stale and kept items,
    # then after A+ previews.
    s = STEPS['portrait']
    stale_layout = {'top': bar(True, 'chapter_pages_left', 'page_total', 'battery'), 'bottom': bar(False)}
    if not only or any(o in 'portrait-stale-before' for o in only):
        toc = [(1, f'Chapter {n}', f'text{n - 1}.xhtml#c' if n > 1 else 'text.xhtml#c') for n in range(1, 7)]
        chapters = [f'<h1 id="c">Chapter {n}</h1>' for n in range(1, 7)]
        stale_books = OUT / 'stale-books'
        sim.epub(stale_books / 'harbour.epub', 'The Harbour Lights', 'A. Verso', chars=6000, body=chapters, toc=toc)
        text = [*s['open'], '--swipe', '1000,700,300,700', *s['menu'], *s['text']]
        capture('portrait-stale-before', 'portrait', stale_layout, text, stale_books)
        capture('portrait-stale', 'portrait', stale_layout, [*text, *s['screen'].text_sheet_size(), '--settle'],
                stale_books)
    # Portrait: a page in a hidden notes section (the third of eight).
    notes_layout = {'top': bar(False), 'bottom': bar(True, 'page_in_chapter', 'percent', 'page_total'),
                    'progress': 'bottom'}
    notes_books = notes_book()
    if not only or any(o in 'portrait-notes-hidden' for o in only):
        steps = [*s['open'], *[step for _ in range(6) for step in ('--swipe', '1000,700,300,700')]]
        capture('portrait-notes-hidden', 'portrait', notes_layout, steps, notes_books, hide_notes=True)
    print(OUT)


def notes_book():
    """Two chapters; the first ends in a few pages of EPUB3 footnotes."""
    folder = OUT / 'notes-books'
    para = '<p>' + 'The lamps along the quay came on one by one as the tide turned. ' * 16 + '</p>'
    notes = ''.join(f'<p>{n}. A note on the crossing, the harbour master and the long winter of the strike. '
                    f'{"The ledger gives the tides for each morning watch. " * 6}</p>' for n in range(1, 25))
    chapters = [
        f'<h1 id="c">Chapter 1</h1>{para * 4}'
        f'<section xmlns:epub="http://www.idpf.org/2007/ops" epub:type="footnotes"><h2>Notes</h2>{notes}</section>',
        f'<h1 id="c">Chapter 2</h1>{para * 12}',
    ]
    toc = [(1, 'Chapter 1', 'text.xhtml#c'), (1, 'Chapter 2', 'text1.xhtml#c')]
    sim.epub(folder / 'notes.epub', 'The Harbour Notes', 'A. Verso', body=chapters, toc=toc)
    return folder


def capture(name, orientation, page_layout, steps, books, *, device=None, hide_notes=False):
    settings = {'orientation': orientation, **({'page_layout': page_layout} if page_layout else {}),
                **({'hide_notes': True} if hide_notes else {})}
    # A reading speed carried over from earlier books, so time left shows.
    state = sim.state(OUT / 'state' / name, books, settings,
                      {'reading-speed.json': {'chars_per_sec': 20.0, 'samples': 30}})
    sim.run(OUT / (name + '.png'), steps, state, books, device=device)


if __name__ == '__main__':
    main()
