#!/usr/bin/env python3
"""Browse by captures, portrait: the Authors top level in Tiles and List, one
author with a series sub-folder, the Series top level in each folder preview
(the books have no covers, so their title cards), Search opened inside that author, the Genres
and Status top levels and the Browse by menu; on a 6" screen, where the header
is narrowest, the All books view and the menu opened from it.

Builds original text-only EPUBs with messy genre tags; no third-party
content. Run `cargo build` first. Output and disposable state stay under
screenshots/browse-by.
"""
import shutil

import sim
from sim import library_card_center

OUT = sim.out_dir('browse-by')
SIZE = (1272, 1696)
DPI = 300

# Title, author, series, number, subjects.
BOOKS = [
    ('The Glass Orchard', 'Mara Ellison', 'Orchard Cycle', 1, ['Fiction / Fantasy / Epic']),
    ('Seeds of Winter', 'Mara Ellison', 'Orchard Cycle', 2, ['Fantasy', 'Retail']),
    ('The Last Harvest', 'Mara Ellison', 'Orchard Cycle', 3, ['fantasy']),
    ('Letters to the Lighthouse', 'Mara Ellison', None, None, ['Fiction - Literary']),
    ('A Map of Quiet Rivers', 'Tobias Wren', None, None, ['Travel', 'FIC019000']),
    ('Lanterns over the Salt Flats', 'Calloway, Ines', None, None, ['Science fiction']),
    ('The Cartographer’s Daughter', 'Ines Calloway', None, None, ['Sci-Fi', 'Epub3']),
    ('North of Nowhere', 'Ada Pell', 'Compass', 1, ['Thrillers']),
    ('South of Somewhere', 'Ada Pell', 'Compass', 2, ['Thriller', 'England--Fiction']),
    ('Paper Boats', 'Jun Okafor', None, None, ['Poetry']),
    ('Low Tide', 'Jun Okafor', None, None, ['poetry']),
    ('The Weight of Feathers', 'Lena Marsh', None, None, ['Horror tales']),
    ('Small Hours', 'Oskar Lind', None, None, ['Horror']),
    ('Tidewater', 'Priya Raman', None, None, ['Literary fiction']),
    ('Velvet and Iron', 'Ruth Abara', 'The Foundry', 1, ['Fiction / Science Fiction / Steampunk']),
    ('Untitled Notes', '', None, None, []),
]


def library(root):
    for title, author, series, index, subjects in BOOKS:
        sim.epub(root / f'{title}.epub', title, author, series, index, subjects)


def capture(name, navigation, steps=(), view='tiles', size=SIZE, dpi=DPI, settings=None):
    root = OUT / 'Library'
    case = sim.state(OUT / 'state' / name, root, {'library_view': view, **(settings or {})},
                     {'library-navigation.json': navigation})
    sim.run(OUT / f'{name}.png', [*sim.tap(library_card_center(size, dpi)), *steps], case, size=(size, dpi),
            quiet=False)


def browse_center(size, dpi, paged=False):
    """Browse by in the header of a view of groups, where Sort takes New
    folder's place: at the right on one page, else left of the pager."""
    w, _ = size
    margin, target, icon = sim.mm(5.0, dpi), sim.mm(9.0, dpi), sim.mm(5.0, dpi)
    right = w - margin - (sim.mm(25.4, dpi) + sim.mm(6.0, dpi) if paged else 0)
    sort_x = right - icon // 2 - target // 2
    return sort_x - sim.mm(1.5, dpi) - sim.mm(10.0, dpi), sim.mm(13.0, dpi) + sim.mm(2.2, dpi) + sim.mm(5.7, dpi)


if __name__ == '__main__':
    shutil.rmtree(OUT, ignore_errors=True)
    OUT.mkdir(parents=True)
    library(OUT / 'Library')
    capture('authors', {'browse': 'authors'})
    capture('authors-list', {'browse': 'authors'}, view='list')
    capture('author-series', {'browse': 'authors', 'group': 'mara ellison'})
    capture('author-search', {'browse': 'authors', 'group': 'mara ellison'},
            sim.tap(sim.search_button_center(SIZE, DPI)))
    capture('genres', {'browse': 'genres'})
    # The books have no covers: series tiles show their title cards.
    for mode in ('stack', 'latest'):
        capture(f'series-{mode}', {'browse': 'series'}, settings={'folder_preview': mode})
    capture('status', {'browse': 'status'})
    capture('browse-menu', {'browse': 'authors'}, sim.tap(browse_center(SIZE, DPI)))
    small, small_dpi = sim.DEVICES['basic-167'][:2], sim.DEVICES['basic-167'][2]
    capture('all-books-6in', {'browse': 'books'}, size=small, dpi=small_dpi)
    capture('browse-menu-6in', {'browse': 'books'}, sim.tap(browse_center(small, small_dpi, paged=True)),
            size=small, dpi=small_dpi)
    print('captured', sorted(p.name for p in OUT.glob('*.png')))
