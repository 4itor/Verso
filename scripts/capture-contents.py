#!/usr/bin/env python3
"""Contents with folding sections: a long three-level table opened inside a
part (folded to the top level, the current part unfolded and marked), another
part unfolded with its ▸, and the same on a 6" screen; a part left out of
progress (dimmed) with its long-press menu open; the back pill with its ×
after a jump.

Run cargo build first. Outputs go to gitignored screenshots/contents/.

    python3 scripts/capture-contents.py
"""
import shutil
from pathlib import Path
import sim

OUT = sim.out_dir('contents', clean=True)


def book():
    """8 parts of 6 chapters of 3 sections: a 200-entry table and its text."""
    text = '<p>' + 'The lamps along the quay came on one by one as the tide turned. ' * 6 + '</p>'
    html, toc = '', []
    for p in range(1, 9):
        toc.append((1, f'Part {p} · The Harbour Years', f'p{p}'))
        html += f'<h1 id="p{p}">Part {p}</h1>{text}'
        for c in range(1, 7):
            toc.append((2, f'{p}.{c} Notes on the Crossing', f'p{p}c{c}'))
            html += f'<h2 id="p{p}c{c}">{p}.{c}</h2>{text}'
            for s in range(1, 4):
                toc.append((3, f'{p}.{c}.{s} Morning Watch', f'p{p}c{c}s{s}'))
                html += f'<h3 id="p{p}c{c}s{s}">{p}.{c}.{s}</h3>{text * 2}'
    return html, toc


def main():
    library = OUT / 'books'
    html, toc = book()
    sim.epub(library / 'harbour.epub', 'The Harbour Years', body=html, toc=toc)
    for device in ('pw6', 'basic-167'):
        s = sim.Screen(*sim.DEVICES[device])
        # Into the book a little, then the menu and Contents.
        forward = [step for _ in range(40) for step in s.swipe(s.w * 0.8, s.h / 2, s.w * 0.2, s.h / 2)]
        opened = [*s.open_book(), *forward, *s.tap(s.w / 2, s.h / 2), *s.menu_button(0)]
        row = lambda k: s.mm(13) + s.mm(2) + k * s.mm(12) + s.mm(12) / 2
        state = lambda name: sim.state(OUT / 'state' / f'{device}-{name}', library)
        sim.run(OUT / f'{device}-folded.png', opened, state('folded'), library, device=device)
        # Part 1's chapters fill the first page: the second page starts with Part 2's.
        sim.run(OUT / f'{device}-unfold.png', [*opened, *s.tap(s.mm(5), row(1))], state('unfold'), library,
                device=device)
        # Jump to Part 2: the back pill, its × at the right end.
        jumped = [*opened, *s.tap(s.w / 2, row(1))]
        sim.run(OUT / f'{device}-back-pill.png', jumped, state('back-pill'), library, device=device)
        if device == 'pw6':
            # Leave Part 3 out (the menu's one item sits just under the finger),
            # then long-press it again: dimmed, with Count in progress offered.
            x, y = s.w / 2, row(2)
            left_out = [*opened, *s.long_press(x, y), *s.tap(x, y + s.mm(9)), *s.long_press(x, y)]
            sim.run(OUT / f'{device}-left-out.png', left_out, state('left-out'), library, device=device)

    # Book pages on the publisher page-list fixture (portrait).
    fixture_dir = OUT / 'page-list-books'
    fixture_dir.mkdir(parents=True, exist_ok=True)
    fixture = Path(__file__).resolve().parent.parent / 'crates/verso/tests/fixtures/page-list.epub'
    shutil.copyfile(fixture, fixture_dir / fixture.name)
    s = sim.Screen(*sim.DEVICES['pw6'])
    forward = [step for _ in range(4) for step in s.swipe(s.w * 0.8, s.h / 2, s.w * 0.2, s.h / 2)]
    opened = [*s.open_book(), *forward, *s.tap(s.w / 2, s.h / 2), *s.menu_button(0)]
    book_state = sim.state(OUT / 'state' / 'pw6-book-pages', fixture_dir, settings={'page_numbers': 'book'})
    sim.run(OUT / 'pw6-book-pages.png', opened, book_state, fixture_dir, device='pw6')

    # Contents with the "Leave notes out of progress" toggle (book with marked notes).
    notes_dir = OUT / 'notes-books'
    notes_dir.mkdir(parents=True, exist_ok=True)
    notes_fixture = Path(__file__).resolve().parent.parent / 'crates/verso/tests/fixtures/footnotes.epub'
    shutil.copyfile(notes_fixture, notes_dir / notes_fixture.name)
    opened_notes = [*s.open_book(), *s.tap(s.w / 2, s.h / 2), *s.menu_button(0)]
    notes_state = sim.state(OUT / 'state' / 'pw6-notes-toggle', notes_dir)
    sim.run(OUT / 'pw6-notes-toggle.png', opened_notes, notes_state, notes_dir, device='pw6')


if __name__ == '__main__':
    main()
