#!/usr/bin/env python3
"""Simulator screenshots of Settings → Updates & downloads → Downloads (portrait): the list with one
module installed and one available, the install sheet for a font pack, and
"Update Verso first" while a newer release is out. Then the hints that lead
to a download, with the packs on offer: the font list's "More fonts…" row
(open the book, Text → Font, back around to the last page), Settings →
Dictionaries with a Russian set and the "Russian word forms" row offering
its download, and the lookup card under a Russian word no dictionary knows,
with its "Download" button.

Run cargo build first (it builds verso-release too); needs minisign. Each
scene packs a small release with `verso-release`, signs it with a throwaway
key, serves it locally (VERSO_UPDATE_URL, trusted through VERSO_UPDATE_KEY)
and records the app (and, for the Downloads scenes, Russian word forms) as
installed. The hint scenes pretend to run under the launcher
(VERSO_LAUNCHER_PROTOCOL=1), which offers what isn't installed. Outputs
live in gitignored screenshots/downloads/.
"""
import functools
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import re
import shutil
import subprocess
import threading

import sim

OUT = sim.out_dir('downloads', clean=True)
RELEASE = sim.ROOT / 'target/debug/verso-release'
APP_VERSION = re.search(r'^version = "(.+)"', (sim.ROOT / 'Cargo.toml').read_text(), re.M).group(1)
COMPONENTS = [
    {'id': 'app', 'install': 'verso', 'required': True, 'description': 'Verso'},
    {'id': 'wordforms-ru', 'install': 'verso/wordforms', 'required': False,
     'name': 'Russian word forms', 'description': 'Dictionary lookup of inflected words'},
    {'id': 'fonts-serif', 'install': 'verso/fonts/serif', 'required': False,
     'name': 'Serif fonts', 'description': 'Charis, Source Serif 4, EB Garamond and Libron'},
    {'id': 'fonts-sans', 'install': 'verso/fonts/sans', 'required': False,
     'name': 'Sans-serif font', 'description': 'Atkinson Hyperlegible Next'},
]
# Module sizes, in random (incompressible) bytes, for realistic download sizes.
SIZES = {'wordforms-ru': 2_800_000, 'fonts-serif': 4_800_000, 'fonts-sans': 1_500_000}


def release(folder, version, app_build):
    """A signed release in folder/release; `app_build` changes the app's bytes."""
    stage, out, keys = folder / 'stage', folder / 'release', folder / 'keys'
    for c in COMPONENTS:
        (stage / c['id']).mkdir(parents=True)
    (stage / 'app/verso').write_text(f'app build {app_build}\n')
    rng = __import__('random').Random(7)
    for module, size in SIZES.items():
        (stage / module / 'data.bin').write_bytes(rng.randbytes(size))
    sim.write_json(folder / 'components.json', COMPONENTS)
    (folder / 'notes.txt').write_text('Faster page turns.\n')
    subprocess.run([RELEASE, 'pack', '--components', folder / 'components.json', '--stage', stage, '--out', out,
                    '--version', version, '--released', '2026-12-01', '--notes', folder / 'notes.txt'],
                   check=True, stdout=subprocess.DEVNULL)
    keys.mkdir()
    subprocess.run(['minisign', '-G', '-W', '-f', '-p', keys / 'test.pub', '-s', keys / 'test.key'],
                   check=True, stdout=subprocess.DEVNULL)
    subprocess.run(['minisign', '-S', '-s', keys / 'test.key', '-m', out / 'latest.json', '-t', f'verso {version}'],
                   check=True, stdout=subprocess.DEVNULL)
    return out, keys / 'test.pub'


def serve(folder):
    class Quiet(SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(Quiet, directory=str(folder)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f'http://127.0.0.1:{server.server_port}/'


def installed(device, manifest, ids):
    """installed.json for this build with `ids` of the device's release (`manifest`)."""
    components = [{'id': c['id'], 'hash': c['hash'], 'install': c['install'], 'files': [f['path'] for f in c['files']]}
                  for c in manifest['components'] if c['id'] in ids]
    path = device / 'verso/installed.json'
    path.parent.mkdir(parents=True, exist_ok=True)
    sim.write_json(path, {'format': 1, 'version': APP_VERSION, 'components': components})


def scene(name, version, steps=(), *, screen='downloads', modules=('wordforms-ru',), library=None, settings=None,
          files=None, words=None):
    """`screen` with a release `version` served; the device has this build and
    the `modules` installed. `library` is a books folder, `files` JSON for the
    data folder, `words` a small dictionary's (headword, markup) pairs."""
    folder = OUT / 'state' / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    out, key = release(folder, version, 'next' if version != APP_VERSION else 'this')
    # The device runs the served release's sibling built from this build's app.
    mine = out if version == APP_VERSION else release(folder / 'mine', APP_VERSION, 'this')[0]
    data = sim.state(folder / 'data', library, settings, files)
    if words:
        sim.dictionary(data, 'Sample', words)
    device = folder / 'device'
    installed(device, json.loads((mine / 'latest.json').read_text()), ['app', *modules])
    env = {'VERSO_UPDATE_URL': serve(out), 'VERSO_UPDATE_KEY': str(key), 'VERSO_LAUNCHER_PROTOCOL': '1',
           'VERSO_STORAGE_ROOT': str(device)}
    if 'wordforms-ru' not in modules:
        # The simulator reads the built pack from target/; this folder has none.
        env['VERSO_WORDFORMS'] = str(folder / 'wordforms')
    sim.run(OUT / f'{name}.png', steps, data, library, device=DEVICE, screen=screen, env=env)


DEVICE = 'pw6'


def install_button(row):
    """The Install or Remove button of list row `row` (portrait, no notice above)."""
    w, h, dpi = sim.DEVICES[DEVICE]
    s = sim.Screen(w, h, dpi)
    top = s.mm(13) + s.mm(5)
    return s.tap(w - s.mm(5) - s.mm(26) / 2, top + row * s.mm(15) + s.mm(15) / 2)


def font_list_last_page(s):
    """The reader's Text sheet's Font row, then the font list's previous arrow,
    which wraps around to the last page (where More fonts… is)."""
    margin = s.mm(5)
    menu_text = s.tap(margin + 2.5 * (s.w - 2 * margin) / 4, s.h - margin - s.mm(10) / 2)
    font_row = s.tap(s.w - margin - s.mm(10), s.h - s.mm(83) + s.mm(13) + s.mm(11.5) / 2)
    previous = s.tap(margin + s.mm(9) / 2, s.h - s.mm(11) / 2)
    return [*s.open_book(), *s.tap(s.w / 2, s.h / 2), *menu_text, *font_row, *previous]


def main():
    scene('portrait-list', APP_VERSION)
    scene('portrait-install-sheet', APP_VERSION, install_button(1))
    scene('portrait-update-first', '99.0.0')
    s = sim.Screen(*sim.DEVICES[DEVICE])
    book = sim.books(OUT / 'book', 'selection.epub')
    # Nothing but the app is installed, so both font packs are on offer.
    scene('portrait-font-list-more', APP_VERSION, font_list_last_page(s), screen='home', modules=(), library=book)
    # A set for Russian, and no Russian word forms installed.
    russian = {'dictionaries.json': {'sets': [
        {'id': 'default', 'name': 'Default', 'languages': [], 'dictionaries': []},
        {'id': 'ru', 'name': 'English and Russian', 'languages': ['en', 'ru'],
         'dictionaries': [{'id': 'Sample/test.ifo', 'disabled': False}]}]},
        'dictionary-folders.json': {'version': 1, 'folders': []}}
    scene('portrait-dictionaries-offer', APP_VERSION, sim.tap(sim.settings_row_center(s.size, s.dpi, 0)),
          screen='settings/dictionaries', modules=(), files=russian)
    # Holding "Привет" looks it up: the dictionary has no Russian entries.
    hello = [*s.open_book(), *s.long_press(s.mm(14), s.mm(11))]
    scene('portrait-lookup-russian-miss', APP_VERSION, hello, screen='home', modules=(), library=book,
          settings={'footer': False}, files=russian,
          words=[('hello', '<ar><k>hello</k><def>An original test definition.</def></ar>')])
    print(OUT)


if __name__ == '__main__':
    main()
