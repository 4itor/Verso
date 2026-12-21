#!/usr/bin/env python3
"""Simulator screenshots of the Top Drawer, the Reader Menu and the Text sheet.

Run cargo build first. Outputs live in gitignored screenshots/top-drawer/.
Coordinates assume the 1272 x 1696 simulator screen (turned for landscape)
and the 600 x 800, 167 dpi small screen. The simulator reports an 82%
battery; its Wi-Fi starts on (Auto: on until the grace ends), Bluetooth and SSH
off, and its switches finish at once, so pending tiles are covered by unit
tests, not here.
"""
import sim

OUT = sim.out_dir('top-drawer')

SMALL = {'VERSO_SIM_SIZE': '600x800', 'VERSO_SIM_DPI': '167'}

# The new-install tiles (7 with Bluetooth, which the simulator has: 4 + 3
# in portrait, one row in landscape) and the set from before they could be
# chosen, which files without the key keep (SSH third: 4 + 4).
TILES = ['wifi', 'bluetooth', 'dark_mode', 'orientation', 'refresh', 'transfer', 'settings']
OLD_TILES = ['wifi', 'bluetooth', 'ssh', 'dark_mode', 'orientation', 'refresh', 'transfer', 'settings']
OLD = {'drawer_tiles': OLD_TILES}
# With the Page turn animation tile, on a Kindle whose display can (4 + 4).
ANIMATION = {'drawer_tiles': [*TILES[:5], 'page_animation', *TILES[5:]]}
# With the Swap page buttons tile, on a Kindle with page buttons (4 + 4).
SWAP = {'drawer_tiles': [*TILES[:5], 'swap_page_buttons', *TILES[5:]]}
# With the Sync tile, progress sync on (Manual) with a login. Nothing is
# pending and no book is open, so the tap answers Synced without a request (4 + 4).
SYNC = {'drawer_tiles': [*TILES[:5], 'sync', *TILES[5:]],
        'progress_sync': {'on': True, 'check': 'manual', 'send': 'manual', 'preset': 'other',
                          'address': 'http://127.0.0.1:9', 'username': 'reader', 'key': '5f4dcc3b5aa765d61d8327deb882cf99'}}
# With the About tile, opt-in, saved by its first name (4 + 4).
ABOUT = {'drawer_tiles': [*TILES[:5], 'system_info', *TILES[5:]]}
# With the Screenshot tile, opt-in, put before Transfer so every other tap
# coordinate in this script stays put.
SHOT = {'drawer_tiles': [*TILES[:5], 'screenshot', *TILES[5:]]}
# About's readings fixed, as in capture-settings-pages.py, so the page it opens
# looks the same on any machine.
SYSINFO = {'VERSO_SIM_SYSINFO': 'mem_total=254828;mem_available=68920;mem_estimated=1;rss=22052;'
                                'uptime=147657;firmware=5.12.2.2 (379151 038);'
                                'storage_free=1932735283;storage_total=3435973836;'
                                'cpu_system=8;cpu_verso=3;load=0.24 1.04 0.92'}
# Every tile the simulator shows, the most there can be: 4 + 4 + 4 upright,
# 6 + 6 in landscape.
TWELVE = {'drawer_tiles': [*OLD_TILES[:-1], 'sleep', 'exit', 'report', 'system_info', 'settings']}
# A trimmed set: 3 + 2 in portrait, a shorter drawer.
FIVE = {'drawer_tiles': ['wifi', 'dark_mode', 'ssh', 'exit', 'settings']}

# Per screen: the top-edge swipe, the battery slot, Home → Library → book,
# the menu's buttons and the drawer's tiles ('ssh' with OLD).
P = {
    'swipe': ['--swipe', '636,20,636,900'],
    'battery': ['--tap', '532,77'],
    'library': ['--tap', '636,1560'],
    'open': ['--tap', '636,1560', '--tap', '165,500'],
    'next_page': ['--swipe', '1000,700,300,700'],
    'menu': ['--tap', '636,848'],
    'sun': ['--tap', '1001,77'],
    'quick': ['--tap', '1133,77'],
    'search': ['--tap', '895,77'],
    'drawer_back': ['--tap', '88,70'],
    'drawer_search': ['--tap', '874,70'],
    'text': ['--tap', '782,1584'],
    'layout': ['--tap', '1077,1584'],
    'text_next': ['--tap', '1166,1615'],
    'back': ['--tap', '80,77'],
    # The rotation panel's left arrow (to Landscape), on Home/Library and in a book.
    'to_landscape': ['--tap', '530,521'],
    'book_to_landscape': ['--tap', '530,555'],
    'tiles': {'wifi': '196,431', 'bluetooth': '489,431', 'dark': '782,431', 'orientation': '1075,431',
              'refresh': '243,613', 'transfer': '635,613', 'settings': '1028,613', 'ssh': '782,431'},
    'book_tiles': {'wifi': '196,465', 'bluetooth': '489,465', 'dark': '782,465', 'orientation': '1075,465',
                   'refresh': '243,647', 'transfer': '635,647', 'settings': '1028,647', 'ssh': '782,465'},
}
L = {
    'swipe': ['--swipe', '848,20,848,700'],
    'open': ['--tap', '848,1135', '--tap', '165,500'],
    'next_page': ['--swipe', '1300,600,400,600'],
    'menu': ['--tap', '848,636'],
    'text': ['--tap', '1047,1169'],
    'layout': ['--tap', '1448,1169'],
    # The rotation panel's right arrow in a book (to Portrait).
    'book_to_portrait': ['--tap', '954,387'],
    'tiles': {'wifi': '164,317', 'bluetooth': '392,317', 'dark': '620,317', 'orientation': '848,317',
              'refresh': '1076,317', 'transfer': '1304,317', 'settings': '1532,317'},
    'book_tiles': {'wifi': '164,334', 'bluetooth': '392,334', 'dark': '620,334', 'orientation': '848,334',
                   'refresh': '1076,334', 'transfer': '1304,334', 'settings': '1532,334'},
}


def tap(screen, name, book=False):
    key = 'book_tiles' if book else 'tiles'
    return ['--tap', screen[key][name]]


def main():
    books = sim.books(OUT / 'books', 'search.epub')
    land = {'orientation': 'landscape'}
    book = [*P['open'], *P['next_page']]
    menu = [*book, *P['menu']]
    in_drawer = [*book, *P['swipe']]
    scenes = {
        # Portrait: Home, Library and a book.
        'portrait-home': ({}, P['swipe']),
        'portrait-home-battery': ({}, P['battery']),
        'portrait-home-wifi-off': ({'wifi_auto': False}, [*P['swipe'], *tap(P, 'wifi')]),
        # Automatic Wi-Fi: the first tap holds it on, the second goes back to Auto (off).
        'portrait-home-wifi-on': ({}, [*P['swipe'], *tap(P, 'wifi')]),
        'portrait-home-wifi-auto': ({}, [*P['swipe'], *tap(P, 'wifi'), *tap(P, 'wifi')]),
        'portrait-home-bluetooth': ({}, [*P['swipe'], *tap(P, 'bluetooth')]),
        'portrait-home-ssh': (OLD, [*P['swipe'], *tap(P, 'ssh')]),
        'portrait-home-five': (FIVE, P['swipe']),
        'portrait-home-twelve': (TWELVE, P['swipe']),
        'landscape-home-twelve': ({**TWELVE, **land}, L['swipe']),
        'small-home-twelve': (TWELVE, ['--swipe', '300,10,300,500'], SMALL),
        'portrait-library': ({}, [*P['library'], *P['swipe']]),
        'portrait-reader': ({}, in_drawer),
        'portrait-reader-ssh': (OLD, [*in_drawer, *tap(P, 'ssh', True)]),
        'portrait-reader-back': ({}, [*in_drawer, *P['drawer_back']]),
        'portrait-reader-search': ({}, [*in_drawer, *P['drawer_search']]),
        'portrait-reader-closed': ({}, [*in_drawer, '--tap', '636,1300']),
        'portrait-menu': ({}, menu),
        'portrait-menu-sun': ({}, [*menu, *P['sun']]),
        'portrait-menu-battery': ({}, [*menu, *P['quick']]),
        'portrait-menu-search': ({}, [*menu, *P['search']]),
        'portrait-text': ({}, [*menu, *P['text']]),
        'portrait-text-page-2': ({}, [*menu, *P['text'], *P['text_next']]),
        'portrait-layout': ({}, [*menu, *P['layout']]),
        'portrait-layout-closed': ({}, [*menu, *P['layout'], *P['back']]),
        'portrait-reader-settings': ({}, [*in_drawer, *tap(P, 'settings', True)]),
        'portrait-reader-settings-back': ({}, [*in_drawer, *tap(P, 'settings', True), *P['back']]),
        'portrait-reader-transfer': ({}, [*in_drawer, *tap(P, 'transfer', True)]),
        # Turning in place: the book and the Library folder come back.
        'portrait-reader-turned': ({}, [*in_drawer, *tap(P, 'orientation', True), *P['book_to_landscape']]),
        'portrait-reader-turned-back': ({}, [*in_drawer, *tap(P, 'orientation', True), *P['book_to_landscape'],
                                             *L['swipe'], *tap(L, 'orientation', True), *L['book_to_portrait']]),
        'portrait-library-turned': ({}, [*P['library'], *P['swipe'], *tap(P, 'orientation'), *P['to_landscape']]),
        # Dark mode: switched via the tile and shown in both orientations on 7" and 6".
        'dark-portrait-home': ({'dark_mode': True}, P['swipe']),
        'dark-landscape-home': ({'dark_mode': True, **land}, L['swipe']),
        'dark-portrait-switched-reader': ({}, [*in_drawer, *tap(P, 'dark', True)]),
        'dark-small-home': ({'dark_mode': True}, ['--swipe', '300,10,300,500'], SMALL),
        'dark-small-landscape-home': ({'dark_mode': True, **land}, ['--swipe', '400,10,400,400'], SMALL),
        # Landscape.
        'landscape-home': (land, L['swipe']),
        'landscape-reader': (land, [*L['open'], *L['next_page'], *L['swipe']]),
        'landscape-menu': (land, [*L['open'], *L['next_page'], *L['menu']]),
        'landscape-text': (land, [*L['open'], *L['next_page'], *L['menu'], *L['text']]),
        'landscape-layout': (land, [*L['open'], *L['next_page'], *L['menu'], *L['layout']]),
        # 6" small screen: the tiles wrap to 4 + 3 in both orientations.
        'small-home': ({}, ['--swipe', '300,10,300,500'], SMALL),
        'small-reader': ({}, ['--tap', '300,740', '--tap', '90,260', '--swipe', '300,10,300,500'], SMALL),
        'small-landscape-home': (land, ['--swipe', '400,10,400,400'], SMALL),
    }
    states = {}
    for name, (settings, steps, *env) in scenes.items():
        states[name] = capture(name, settings, steps, books, env[0] if env else {})
    # Page turn animation: off, then switched on from its tile (6th: second row, second column).
    for name, steps in [('pw6-animation', P['swipe']), ('pw6-animation-on', [*P['swipe'], '--tap', '489,613'])]:
        states[name] = capture(name, ANIMATION, steps, books, {}, device='pw6')
    # Swap page buttons, the same place on the Oasis 3.
    for name, steps in [('oasis3-swap', P['swipe']), ('oasis3-swap-on', [*P['swipe'], '--tap', '489,613'])]:
        states[name] = capture(name, SWAP, steps, books, {}, device='oasis3')
    # Sync, the same place: the tile, then its result.
    for name, steps in [('portrait-home-sync', P['swipe']), ('portrait-home-sync-tapped', [*P['swipe'], '--tap', '489,613'])]:
        states[name] = capture(name, SYNC, steps, books, {})
    # About, the same place: the tile over a book, then the page it opens there.
    for name, steps in [('portrait-reader-about', in_drawer), ('portrait-reader-about-tapped', [*in_drawer, '--tap', '489,647'])]:
        states[name] = capture(name, ABOUT, steps, books, SYSINFO)
    # Screenshot, the same place: the tile, then a tap on it. The headless run
    # waits out the 3-second countdown (App::busy), so the shot is really taken
    # and saved; the countdown toast has gone by the time the run captures.
    states['portrait-home-screenshot'] = capture('portrait-home-screenshot', SHOT, P['swipe'], books, {})
    states['portrait-home-screenshot-taken'] = capture(
        'portrait-home-screenshot-taken', SHOT, [*P['swipe'], '--tap', '489,613'], books, {})
    # Auto brightness on the Colorsoft (it has the sensor): the Light row's
    # Auto button, filled and checked. The headless backend sends one fixed dark reading,
    # so the level steps toward dark's target. Portrait and landscape (both
    # sliders on one row there).
    auto = {'auto_brightness': True}
    states['colorsoft-auto'] = capture('colorsoft-auto', auto, P['swipe'], books, {}, device='colorsoft')
    states['colorsoft-auto-landscape'] = capture(
        'colorsoft-auto-landscape', {**auto, **land}, L['swipe'], books, {}, device='colorsoft')
    check(states)
    print(OUT)


def capture(name, settings, steps, books, extra_env, device=None):
    state = sim.state(OUT / 'state' / name, books, {'drawer_tiles': TILES, **settings})
    return sim.run(OUT / (name + '.png'), steps, state, books, device=device, env=extra_env)


def check(states):
    """What the drawer saved, beyond what the pictures show."""
    def settings(name):
        return sim.read_json(states[name] / 'settings.json')
    assert settings('portrait-reader-turned')['orientation'] == 'landscape'
    assert settings('portrait-reader-turned-back').get('orientation', 'portrait') == 'portrait'
    assert settings('portrait-library-turned')['orientation'] == 'landscape'
    assert settings('dark-portrait-switched-reader')['dark_mode'] is True
    assert settings('pw6-animation-on')['page_animation'] is True
    taken = list((states['portrait-home-screenshot-taken'] / 'screenshots').glob('*.png'))
    assert len(taken) == 1, taken
    assert settings('oasis3-swap-on')['swap_page_buttons'] is True
    assert settings('colorsoft-auto')['auto_brightness'] is True


if __name__ == '__main__':
    main()
