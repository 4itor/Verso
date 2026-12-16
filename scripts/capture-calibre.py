#!/usr/bin/env python3
"""Simulator screenshots of the Calibre screen in each state, its settings
page, and the way in from Settings → Library.

Run cargo build first. Outputs live in gitignored screenshots/calibre/.
VERSO_SIM_CALIBRE shows a state without connecting (see screens/calibre.rs):
`phase=` picks it, and `activity` fills the list with what calibre sent.
"""
import sim

OUT = sim.out_dir('calibre')

CALIBRE = {
    'searching': 'phase=searching',
    'connecting': 'phase=connecting',
    'connected': 'phase=connected',
    'connected-activity': 'phase=connected,activity',
    'not-found': 'phase=not-found',
    'failed-wifi': 'phase=no-wifi',
    'failed-address': 'phase=address',
    'failed-connect': 'phase=connect',
    'failed-library': 'phase=library',
    'lost-activity': 'phase=lost,activity',
    'ended': 'phase=ended,activity',
    'wrong-password': 'phase=password',
    'busy': 'phase=busy',
}

SETTINGS = {
    'settings-calibre': ['--screen', 'settings/calibre'],
    'settings-calibre-folder': ['--screen', 'settings/calibre-folder'],
    'entry-settings-library': ['--screen', 'settings/library'],
}


def main():
    books = sim.books(OUT / 'books', 'search.epub')
    for name, options in CALIBRE.items():
        capture(f'portrait-{name}', 'portrait', options, ['--screen', 'calibre'], books)
    for name in ['connected-activity', 'not-found']:
        capture(f'landscape-{name}', 'landscape', CALIBRE[name], ['--screen', 'calibre'], books)
    for name, steps in SETTINGS.items():
        capture(name, 'portrait', '', steps, books)
    print(OUT)


def capture(name, orientation, options, steps, books):
    state = sim.state(OUT / 'state' / name, books, {'orientation': orientation})
    sim.run(OUT / (name + '.png'), steps, state, books, env={'VERSO_SIM_CALIBRE': options})


if __name__ == '__main__':
    main()
