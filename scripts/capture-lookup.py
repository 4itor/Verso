#!/usr/bin/env python3
"""Longest-match lookup captures: a long-press on a Chinese character whose
dictionary word is two characters (the highlight shrinks from the run to the
word), and on the first word of an English phrase the dictionary has (the
highlight grows to the phrase). Uses lookup.epub; run `cargo build` first.

    scripts/capture-lookup.py

Then Aa on the English card, with the text at Automatic and after three steps
up, and the same setting in Dictionaries → Lookup card.

Writes screenshots/lookup/{page,chinese,english,size,size-larger,
size-settings}.png on the PW6. The presses are at 中 and at "in" of the fixture's page in the default text
settings: check page.png when those change.
"""
import sim

out = sim.out_dir('lookup', clean=True)
library = sim.books(out / 'books', 'lookup.epub')
screen = sim.Screen(*sim.DEVICES['pw6'])
data = sim.state(out / 'state', library)
sim.dictionary(data, 'Chinese sample', sorted([
    ('中', '<k>中</k> zhōng — middle'),
    ('中文', '<k>中文</k> Zhōngwén — Chinese (language)'),
]))
sim.dictionary(data, 'English sample', sorted([
    ('in spite of', '<k>in spite of</k> without being prevented by'),
    ('in', '<k>in</k> inside'),
]))
sim.run(out / 'page.png', screen.open_book(), data, library, device='pw6')
for name, (x, y) in (('chinese', (147, 65)), ('english', (785, 372))):
    sim.run(out / f'{name}.png', [*screen.open_book(), *screen.long_press(x, y), '--settle'], data, library,
            device='pw6')

# The expanded card: its header, its action strip and its switcher.
mm, card_y = screen.mm, screen.h - screen.h * 4 // 5
lookup = [*screen.open_book(), *screen.long_press(785, 372), '--settle']
aa = screen.tap(screen.w - mm(25.5), card_y + mm(6))
larger = screen.tap(mm(5) + (screen.w - mm(11.5)) * 3 / 5 - mm(6), screen.h - mm(6.8))
manage = screen.long_press(screen.w / 2, card_y + mm(24.2))
back, card_row = screen.tap(mm(7), mm(6.5)), screen.tap(screen.w / 2, mm(83.5))
for name, steps in (
    ('size', [*lookup, *aa]),
    ('size-larger', [*lookup, *aa, *larger * 3]),
    ('size-settings', [*lookup, *manage, '--settle', *back, *card_row]),
):
    sim.run(out / f'{name}.png', [*steps, '--settle'], data, library, device='pw6')
