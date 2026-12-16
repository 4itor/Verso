#!/usr/bin/env python3
"""Settings captures: the list and every page on pw6 in portrait (each page
opened with `--screen settings/<page>`, over the list and its parents), the
list and Reading on a 6" Basic in landscape, where they stand in two
columns, Dark mode in landscape and with a hand-made mix (Custom), Full refresh
with both counts set on a 6" Basic, the
Top Drawer editor with 8 tiles shown and paged on a 6" Basic in landscape, and
Translate with DeepL without and with a key, and typing a key. Keyboard
layouts with two on. Progress sync Off (in PAGES) and On with checking
Manual, its Server page with a plain HTTP address and its warning, and Sync
options. Search (`--screen settings/search`): typing on pw6 with
one keyboard layout (no Globe key) and with two, the keyboard down, a result
opened with its row marked, and typing on a 6" Basic in landscape.

About this Kindle with fixed readings, in portrait and in two columns on a
6" Basic in landscape. Run `cargo build` first. Output and disposable state stay under
screenshots/settings-pages.
"""
import sim

OUT = sim.out_dir('settings-pages', clean=True)

PAGES = ['reading', 'display', 'library', 'dictionaries', 'wifi', 'updates', 'help', 'advanced',
         'dark-mode', 'sleep-screen', 'translate', 'library-folders', 'home', 'top-drawer', 'keyboard-layouts', 'progress-sync', 'interface', 'about', 'refresh']
# About's readings, fixed so captures match on any machine: a 256 MB Kindle
# on a kernel with no MemAvailable (hence the `(est.)` suffix), the longest
# firmware shape a Kindle reports, and a 3.2 GB card. The value goes in
# already cleaned, so no capture exercises parse_firmware itself.
ABOUT = {'VERSO_SIM_SYSINFO': 'mem_total=254828;mem_available=68920;mem_estimated=1;rss=22052;'
                              'uptime=147657;firmware=5.12.2.2 (379151 038);'
                              'storage_free=1932735283;storage_total=3435973836;'
                              'cpu_system=8;cpu_verso=3;load=0.24 1.04 0.92;address=192.168.1.23'}
# A new install's tiles; files without the key keep the old eight.
NEW_DRAWER = {'drawer_tiles': ['wifi', 'bluetooth', 'dark_mode', 'orientation', 'refresh', 'transfer', 'settings']}
# The Top Drawer editor at the limit: 8 shown with Bluetooth.
FULL_DRAWER = {'drawer_tiles': ['wifi', 'bluetooth', 'ssh', 'dark_mode', 'orientation', 'refresh', 'sleep',
                                'settings']}
# Translate's key field with DeepL and no key, on pw6 in portrait.
KEY_FIELD = (636, 645)

TWO_FOLDERS = ['/mnt/us/documents', '/mnt/us/books']
FOLDERS = [*TWO_FOLDERS, '/mnt/us/comics', '/mnt/us/documents/Calibre', '/mnt/us/papers']
DEEPL = {'translate_provider': 'deepl'}
KEY = {**DEEPL, 'deepl_api_key': '12345678-1234-1234-1234-1234567890ab:fx'}
TWO_LAYOUTS = {'keyboard_layouts': ['en', 'ru']}
# Sync On, checking Manual and sending Automatic, with a BookOrbit server over
# plain HTTP and a saved login.
SYNC_HTTP = {'progress_sync': {'on': True, 'check': 'manual', 'send': 'automatic', 'preset': 'book_orbit',
                               'address': 'http://192.168.1.20:3000', 'username': 'reader', 'key': '5f4dcc3b5aa765d61d8327deb882cf99'}}
# The same with CrossPoint Sync's built-in server.
SYNC_CROSSPOINT = {'progress_sync': {**SYNC_HTTP['progress_sync'], 'preset': 'crosspoint', 'address': ''}}


def result_center(device, index):
    """Search result `index` in one column, below the top bar."""
    w, _, dpi = sim.DEVICES[device]
    return w // 2, sim.mm(13.0, dpi) + sim.mm(2.0, dpi) + index * sim.mm(15.0, dpi) + sim.mm(15.0, dpi) // 2


def capture(name, page=None, device='pw6', orientation='portrait', settings=None, steps=(), env=None):
    """`page` (None: the list) with `settings`, then `steps`."""
    folders = FOLDERS if page == 'library-folders' else TWO_FOLDERS
    data = sim.state(OUT / 'state' / name, folders,
                     {'orientation': orientation, 'developer': True, **(settings or {})})
    screen = 'settings' if page is None else f'settings/{page}'
    sim.run(OUT / f'{name}.png', steps, data, device=device, screen=screen, quiet=False, env=env)


if __name__ == '__main__':
    capture('list')
    for page in PAGES:
        capture(page, page, settings=NEW_DRAWER if page == 'top-drawer' else None,
                env=ABOUT if page == 'about' else None)
    capture('about-basic-167-landscape', 'about', 'basic-167', 'landscape', env=ABOUT)
    capture('list-basic-167-landscape', None, 'basic-167', 'landscape')
    capture('reading-basic-167-landscape', 'reading', 'basic-167', 'landscape')
    capture('dark-mode-landscape', 'dark-mode', orientation='landscape')
    capture('refresh-basic-167', 'refresh', 'basic-167', settings={'page_flash': 6, 'screen_flash': 3})
    capture('top-drawer-full', 'top-drawer', settings=FULL_DRAWER)
    capture('top-drawer-basic-167-landscape', 'top-drawer', 'basic-167', 'landscape', NEW_DRAWER)
    capture('dark-mode-custom', 'dark-mode', settings={'dark_mode': True, 'dark_page_flash': 24,
                                                       'dark_pictures': 'full'})
    capture('translate-deepl', 'translate', settings=DEEPL)
    capture('translate-key', 'translate', settings=KEY)
    capture('translate-typing', 'translate', settings=DEEPL, steps=[*sim.tap(KEY_FIELD), '--text', 'abc-123'])
    capture('keyboard-layouts-two', 'keyboard-layouts', settings=TWO_LAYOUTS)
    capture('progress-sync-check-manual', 'progress-sync', settings=SYNC_HTTP)
    capture('sync-server-http', 'sync-server', settings=SYNC_HTTP)
    capture('sync-server-crosspoint', 'sync-server', settings=SYNC_CROSSPOINT)
    capture('sync-server-crosspoint-basic-167-landscape', 'sync-server', 'basic-167', 'landscape', SYNC_CROSSPOINT)
    capture('sync-options', 'sync-options', settings=SYNC_HTTP)
    capture('search-typing', 'search', steps=['--text', 'dark'])
    capture('search-typing-two-layouts', 'search', settings=TWO_LAYOUTS, steps=['--text', 'dark'])
    capture('search-done', 'search', steps=['--text', 'sleep', '--edit', 'submit'])
    capture('search-result', 'search', steps=['--text', 'sleep', '--edit', 'submit',
                                              *sim.tap(result_center('pw6', 1))])
    capture('search-basic-167-landscape', 'search', 'basic-167', 'landscape', steps=['--text', 'wifi'])
    print('captured', sorted(p.name for p in OUT.glob('*.png')))
