#!/usr/bin/env python3
"""Format tags: a library of every format in Tiles and List (EPUB untagged),
and Settings → Library → Covers with its Formats on books switch. Uses the
original test fixtures; build the simulator first."""
import shutil

import sim

OUT = sim.out_dir('format-tags', clean=True)
FILES = ['library2.epub', 'text.pdf', 'comic.cbz', 'comic.cbt', 'tale.fb2', 'rich.md', 'prose.txt']


def main():
    books = OUT / 'books'
    books.mkdir(parents=True, exist_ok=True)
    for name in FILES:
        shutil.copyfile(sim.FIXTURES / name, books / name)
    s = sim.Screen(*sim.DEVICES['pw6'])
    open_library = sim.tap(sim.library_card_center(s.size, s.dpi))
    for view in ('tiles', 'list'):
        state = sim.state(OUT / f'state-{view}', books, {'library_view': view, 'text_files_min_kb': 0})
        sim.run(OUT / f'{view}.png', open_library, state, books, device='pw6', quiet=False)
    settings = sim.state(OUT / 'state-settings', books)
    sim.run(OUT / 'covers-settings.png', (), settings, books, device='pw6', screen='settings/covers', quiet=False)
    print(OUT)


if __name__ == '__main__':
    main()
