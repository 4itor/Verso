#!/usr/bin/env python3
"""Simulator screenshots, and an end-to-end check, of updating from a file
(Settings → Updates & downloads, "Updating without Wi-Fi"). Kindle (pw6,
portrait): Home with the "from a file" notice, the Updates & downloads page
with the file's card and the files Verso refused, the offer sheet with its
part ("Also installs: Serif fonts"), and the blocked sheet when the part file
is missing. Kobo (clara-bw): the notice, and the same install and clean-up.

Run cargo build first (it builds verso-release too); needs minisign. Each
device gets a signed 0.6.1 release zip and its serif fonts part file on its
"drive", and an older install recorded in installed.json. Tapping Update
must stage the release and exit with 85 for the launcher; the script checks
what was staged and recorded, then plays the launcher (puts the staged
installed.json in place, drops staged/) and starts again: the files the
update used must be deleted, and nothing else. Nothing is online (Wi-Fi off,
VERSO_UPDATE_URL points nowhere). Outputs live in gitignored
screenshots/offline-updates/.
"""
import json
from pathlib import Path
import random
import re
import shutil
import subprocess
import zipfile

import sim

OUT = sim.out_dir('offline-updates', clean=True)
RELEASE = sim.ROOT / 'target/debug/verso-release'
APP_VERSION = re.search(r'^version = "(.+)"', (sim.ROOT / 'Cargo.toml').read_text(), re.M).group(1)
NEW = '0.6.1'
COMPONENTS = [
    {'id': 'app', 'install': 'verso', 'required': True, 'description': 'Verso'},
    {'id': 'fonts-serif', 'install': 'verso/fonts/serif', 'required': False,
     'name': 'Serif fonts', 'description': 'Charis, Source Serif 4, EB Garamond and Libron'},
    # Never installed on the old version: the Downloads scene installs it from its file.
    {'id': 'fonts-sans', 'install': 'verso/fonts/sans', 'required': False,
     'name': 'Sans-serif font', 'description': 'Atkinson Hyperlegible Next'},
]
OLD_COMPONENTS = [c for c in COMPONENTS if c['id'] != 'fonts-sans']
KINDLE, KOBO = 'pw6', 'clara-bw'
PART = 'fonts-serif-{}.tar.gz'
FAILED = []


def check(ok, what):
    print(('ok    ' if ok else 'FAIL  ') + what)
    if not ok:
        FAILED.append(what)


def minisign(*args):
    subprocess.run(['minisign', *map(str, args)], check=True, stdout=subprocess.DEVNULL)


def make_key(folder):
    folder.mkdir(parents=True, exist_ok=True)
    minisign('-G', '-W', '-f', '-p', folder / 'test.pub', '-s', folder / 'test.key')
    return folder / 'test.pub', folder / 'test.key'


def stage(folder, app_build, fonts_seed, components=COMPONENTS):
    """A fake stage: the app is a text file, the fonts random bytes."""
    root = folder / 'stage'
    for c in components:
        (root / c['id']).mkdir(parents=True)
    (root / 'app/verso').write_text(f'app build {app_build}\n')
    (root / 'fonts-serif/serif.bin').write_bytes(random.Random(fonts_seed).randbytes(4_800_000))
    if components is COMPONENTS:
        (root / 'fonts-sans/sans.bin').write_bytes(random.Random(fonts_seed + 100).randbytes(1_500_000))
    sim.write_json(folder / 'components.json', components)
    (folder / 'notes.txt').write_text('Updating from a file works without Wi-Fi.\n')
    return root


def release(folder, version, key, *, kobo=False, build=2, seed=2):
    """A signed release (embedded signature too) in folder/release."""
    pub, secret = key
    out = folder / 'release'
    root = stage(folder, build, seed)
    subprocess.run([RELEASE, 'pack', '--components', folder / 'components.json', '--stage', root, '--out', out,
                    '--version', version, '--released', '2026-12-01', '--notes', folder / 'notes.txt',
                    *(['--kobo'] if kobo else [])], check=True, stdout=subprocess.DEVNULL)
    flag = ['--kobo'] if kobo else []
    comment = subprocess.run([RELEASE, 'trusted-comment', '--manifest', out / 'latest.json', *flag],
                             check=True, capture_output=True, text=True).stdout.strip()
    minisign('-S', '-s', secret, '-t', comment, '-m', out / 'latest.json')
    subprocess.run([RELEASE, 'embed-signature', '--release', out, *flag, '--key', pub],
                   check=True, stdout=subprocess.DEVNULL)
    return out


def device(name, kobo, key, other_key):
    """A pretend device in OUT/state/<name> with the old install recorded, and
    its drive holding the new release's zip and fonts part file, plus (Kindle)
    the zips Verso must refuse. Returns (data, root, drive, release folder)."""
    folder = OUT / 'state' / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    root = folder / 'drive/.adds' if kobo else folder / 'drive'
    drive = root.parent if kobo else root
    (root / 'verso').mkdir(parents=True)
    old = stage(folder / 'old', 1, 1, OLD_COMPONENTS)
    subprocess.run([RELEASE, 'installed', '--components', folder / 'old/components.json', '--stage', old,
                    '--version', APP_VERSION, '--out', root / 'verso/installed.json'],
                   check=True, stdout=subprocess.DEVNULL)
    new = release(folder / 'new', NEW, key, kobo=kobo)
    prefix = 'kobo-' if kobo else ''
    zip_name = f'verso-{NEW}-kobo.zip' if kobo else f'verso-{NEW}.zip'
    shutil.copy2(new / zip_name, drive / zip_name)
    shutil.copy2(new / (prefix + PART.format(NEW)), drive / (prefix + PART.format(NEW)))
    # The other platform's zip lies on the drive too, and must be ignored.
    other = release(folder / 'other', NEW, key, kobo=not kobo)
    other_zip = f'verso-{NEW}.zip' if kobo else f'verso-{NEW}-kobo.zip'
    shutil.copy2(other / other_zip, drive / other_zip)
    if not kobo:
        with zipfile.ZipFile(drive / 'verso-0.5.0.zip', 'w') as z:
            z.writestr('verso/verso', 'not a release')
        newer = release(folder / 'foreign', '0.7.0', other_key)
        shutil.copy2(newer / 'verso-0.7.0.zip', drive / 'verso-0.7.0.zip')
    data = sim.state(folder / 'data')
    return data, root, drive, new


def env(root, key):
    return {'VERSO_UPDATE_KEY': str(key[0]), 'VERSO_LAUNCHER_PROTOCOL': '4', 'VERSO_SIM_NO_NETWORK': '1',
            'VERSO_UPDATE_URL': 'http://127.0.0.1:9/', 'VERSO_STORAGE_ROOT': str(root)}


def home_notice(s):
    """Home's update notice bar, above the Library card (portrait)."""
    x, y = sim.library_card_center(s.size, s.dpi)
    card_h = max(s.mm(9), min(s.mm(13.2), s.h // 8))
    return s.tap(s.w / 2, y - card_h / 2 - s.mm(1.5) - s.mm(8.2) / 2)


def sheet_update(s):
    """The offer sheet's Update button: the top of its two bottom rows."""
    return s.tap(s.w / 2, s.h - s.mm(5) - s.mm(10) - s.mm(3) - s.mm(10) / 2)


def open_sheet(s):
    # Taps run before the scan's result is in, so settle first.
    return ['--settle', *home_notice(s), '--settle']


def read(path):
    path = Path(path)
    return path.read_bytes() if path.is_file() else None


def staged_update(name, kobo, key, other_key, shots):
    """Tap Update on the offer sheet of a fresh device; the app must exit 85
    with the update staged and recorded. Returns the device."""
    data, root, drive, new = device(name, kobo, key, other_key)
    e = env(root, key)
    dev = KOBO if kobo else KINDLE
    s = sim.Screen(*(1072, 1448, 300) if kobo else sim.DEVICES[KINDLE])
    zip_name = f'verso-{NEW}-kobo.zip' if kobo else f'verso-{NEW}.zip'
    part_name = ('kobo-' if kobo else '') + PART.format(NEW)
    other_zip = f'verso-{NEW}.zip' if kobo else f'verso-{NEW}-kobo.zip'
    books = sim.books(OUT / 'books', 'reader.epub', 'library2.epub', 'library3.epub')
    label = 'Kobo' if kobo else 'Kindle'
    sim.run(OUT / f'{name}-home.png', [], data, books, device=dev, screen='home', env=e, quiet=False)
    if shots:
        sim.run(OUT / f'{name}-updates.png', [], data, books, device=dev, screen='settings/updates', env=e, quiet=False)
        sim.run(OUT / f'{name}-sheet.png', open_sheet(s), data, books, device=dev, screen='home', env=e, quiet=False)
        # The part file is gone: the installed serif fonts can't be updated, so the update is blocked.
        held = drive / (part_name + '.held')
        (drive / part_name).rename(held)
        sim.run(OUT / f'{name}-sheet-blocked.png', open_sheet(s), data, books, device=dev, screen='home', env=e,
                quiet=False)
        held.rename(drive / part_name)
    else:
        sim.run(OUT / f'{name}-sheet.png', open_sheet(s), data, books, device=dev, screen='home', env=e, quiet=False)

    before = read(root / 'verso/update/state.json')
    stats = {n: (drive / n).stat() for n in (zip_name, part_name)}
    sim.run(OUT / f'{name}-install.png', [*open_sheet(s), *sheet_update(s), '--settle'], data, books, device=dev,
            screen='home', env=e, codes=(85,), quiet=False)
    check(True, f'{label}: Update on the offer sheet exits with 85')
    staged = sim.read_json(root / 'verso/update/staged/staged.json')
    ids = [c['id'] for c in staged['components']]
    check(staged['version'] == NEW and sorted(ids) == ['app', 'fonts-serif'],
          f'{label}: staged.json is {NEW} with app and fonts-serif (got {staged["version"]} {ids})')
    record = sim.read_json(root / 'verso/update/from-files.json')
    check(record['version'] == NEW and sorted(c['id'] for c in record['components']) == ['app', 'fonts-serif'],
          f'{label}: from-files.json has version {NEW} and both staged components')
    wanted = {n: ('top', stats[n].st_size, int(stats[n].st_mtime)) for n in (zip_name, part_name)}
    got = {f['name']: (f['folder'], f['size'], f['mtime']) for f in record['files']}
    check(got == wanted, f'{label}: from-files.json names the zip and the part file, folder top, size, mtime '
                         f'(got {got}, wanted {wanted})')
    for n in ('latest.json', 'latest.json.minisig'):
        check(read(root / f'verso/update/release/{NEW}/{n}') == read(new / n),
              f'{label}: verso/update/release/{NEW}/{n} equals the release\'s')
    check(read(root / 'verso/update/state.json') == before,
          f'{label}: state.json unchanged by staging ({"absent" if before is None else "present"} before)')
    check(all((drive / n).exists() for n in stats), f'{label}: the files are still there while the update is staged')
    return data, root, drive, new, e, dev, s, books, staged, [zip_name, part_name], other_zip


def launcher_then_settings(name, kobo, play, shots):
    """Plays the launcher (the staged installed.json in place, staged/ gone, no
    trial) and starts again: the files the update used are deleted."""
    data, root, drive, new, e, dev, s, books, staged, used, other_zip = play
    label = 'Kobo' if kobo else 'Kindle'
    sim.write_json(root / 'verso/installed.json', staged['installed'])
    shutil.rmtree(root / 'verso/update/staged')
    shutil.rmtree(root / 'verso/update/trial', ignore_errors=True)
    kept = {p.name: p.read_bytes() for p in drive.iterdir() if p.is_file() and p.name not in used}
    before = read(root / 'verso/update/state.json')
    sim.run(OUT / f'{name}-after-install.png', ['--settle'], data, books, device=dev, screen='settings/updates', env=e,
            quiet=False)
    check(not any((drive / n).exists() for n in used), f'{label}: the zip and the part file are gone')
    check(not (root / 'verso/update/from-files.json').exists(), f'{label}: from-files.json is gone')
    check((root / f'verso/update/release/{NEW}').is_dir(), f'{label}: verso/update/release/{NEW}/ is kept')
    check(read(root / 'verso/update/state.json') == before,
          f'{label}: state.json unchanged by the settle ({"absent" if before is None else "present"} before)')
    check(kept == {p.name: p.read_bytes() for p in drive.iterdir() if p.is_file()},
          f'{label}: the other files on the drive are untouched ({sorted(kept)})')


def install_button(row):
    """The Install button of Downloads' list row `row` (portrait; row 0 is Get dictionaries)."""
    s = sim.Screen(*sim.DEVICES[KINDLE])
    return s.tap(s.w - s.mm(5) - s.mm(26) / 2, s.mm(13) + s.mm(5) + row * s.mm(15) + s.mm(15) / 2)


def downloads_row():
    """The Downloads row of Settings → Updates & downloads after the install
    (no offer card, two refused lines), measured on kindle-after-install.png.
    Going through Settings, after the start-up scan, is how a reader gets
    there: opened cold, Downloads runs its online check before the scan has
    found the kept release, and shows a Wi-Fi line no reader would see."""
    s = sim.Screen(*sim.DEVICES[KINDLE])
    return ['--settle', *s.tap(s.w / 2, 978), '--settle']


def sheet_install(s):
    """The module sheet's confirm button: right half of the bottom row."""
    return s.tap(s.w - s.mm(5) - (s.w - s.mm(10) - s.mm(3)) / 4, s.h - s.mm(10))


def downloads_from_file(play):
    """After the install (the kept release of the installed version is in
    place): a part file of a component that isn't installed makes its Downloads
    row install from the file. Install exits with 85 and stages only that
    module, keeping the version; then the launcher plays and the file goes."""
    data, root, drive, new, e, dev, s, books, *_ = play
    sans = PART.format(NEW).replace('fonts-serif', 'fonts-sans')
    shutil.copy2(new / sans, drive / sans)
    stat = (drive / sans).stat()
    before = read(root / 'verso/update/state.json')
    others = {p.name: p.read_bytes() for p in drive.iterdir() if p.is_file() and p.name != sans}
    row = install_button(2)
    sim.run(OUT / 'kindle-downloads-from-file.png', downloads_row(), data, books, device=dev,
            screen='settings/updates', env=e, quiet=False)
    sim.run(OUT / 'kindle-downloads-from-file-sheet.png', [*downloads_row(), *row, '--settle'], data, books, device=dev,
            screen='settings/updates', env=e, quiet=False)
    sim.run(OUT / 'kindle-downloads-from-file-install.png',
            [*downloads_row(), *row, '--settle', *sheet_install(s), '--settle'],
            data, books, device=dev, screen='settings/updates', env=e, codes=(85,), quiet=False)
    check(True, 'Kindle: Install on the Downloads row from a file exits with 85')
    staged = sim.read_json(root / 'verso/update/staged/staged.json')
    ids = [c['id'] for c in staged['components']]
    installed = [c['id'] for c in staged['installed']['components']]
    check(ids == ['fonts-sans'] and staged['version'] == NEW and staged.get('from') == NEW
          and sorted(installed) == ['app', 'fonts-sans', 'fonts-serif'],
          f'Kindle: staged.json installs fonts-sans alone, version kept at {NEW} (got {ids}, {staged["version"]}, '
          f'from {staged.get("from")}, installed {installed})')
    record = sim.read_json(root / 'verso/update/from-files.json')
    got = [(f['name'], f['folder'], f['size'], f['mtime']) for f in record['files']]
    check([c['id'] for c in record['components']] == ['fonts-sans'] and got == [(sans, 'top', stat.st_size, int(stat.st_mtime))],
          f'Kindle: from-files.json names only the part file (got {record["components"]}, {got})')
    check((drive / sans).exists() and read(root / 'verso/update/state.json') == before,
          'Kindle: the file is kept while staged, and no check touched state.json')
    sim.write_json(root / 'verso/installed.json', staged['installed'])
    shutil.rmtree(root / 'verso/update/staged')
    shutil.rmtree(root / 'verso/update/trial', ignore_errors=True)
    sim.run(OUT / 'kindle-downloads-after-install.png', downloads_row(), data, books, device=dev,
            screen='settings/updates', env=e, quiet=False)
    check(not (drive / sans).exists(), 'Kindle: the part file is deleted on the next start')
    check(not (root / 'verso/update/from-files.json').exists(), 'Kindle: from-files.json is gone')
    check(others == {p.name: p.read_bytes() for p in drive.iterdir() if p.is_file()},
          'Kindle: the other files on the drive are untouched')


def main():
    keys = OUT / 'state/keys'
    key, other_key = make_key(keys / 'main'), make_key(keys / 'other')
    play = staged_update('kindle', False, key, other_key, shots=True)
    launcher_then_settings('kindle', False, play, True)
    downloads_from_file(play)
    play = staged_update('kobo', True, key, other_key, shots=False)
    launcher_then_settings('kobo', True, play, False)
    print(OUT)
    if FAILED:
        raise SystemExit(f'{len(FAILED)} check(s) failed')


if __name__ == '__main__':
    main()
