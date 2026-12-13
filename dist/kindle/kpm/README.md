# KPM (Kindle Package Manager) packaging

Verso releases include `verso-<version>.kpkg` alongside `verso-<version>.zip`,
built by `verso-release pack --kpm dist/kindle/kpm` (invoked from
`scripts/package.sh`).

## Package layout (KPM manifest v2)

`verso-<version>.kpkg` is a reproducible gzip-compressed tar archive containing:

- `manifest.json` — KPM v2 metadata (`id: "verso"`, `supported_platforms: ["kindlehf"]`,
  `version: [major, minor, patch]`).
- `files.txt` — sorted list of every relative path installed under `/mnt/us`.
- `install.sh` — installs `payload/` into `/mnt/us` (each file staged as a
  `.<name>.kpm-tmp` dotfile, then renamed), writes `verso/update/hand-install`
  and, after a `sync`, `verso/installed.json` last, and preserves
  pre-existing user files under `verso/data/` and `verso/ssh/`. Then it deletes
  `payload/`, since KPM keeps the unpacked package in
  `/mnt/us/kmc/kpm/packages/verso/` for the hooks. Refuses while `verso` is
  running.
- `launch.sh` — invokes `/mnt/us/verso/verso.sh` in a detached session
  (waiting for `SH_Integration` to unload if launched through it).
- `uninstall.sh` — handles `$1 = "upgrade"` and full uninstall, removing
  Verso's installed files, KUAL entry and `documents/Verso.sh`. A full
  uninstall also clears the app-managed folders (`bin/`, `tools/`, `fonts/`,
  `wordforms/`, `data/cre/`, `dictionaries/`, `licenses/`), so files added by
  OTA updates or Downloads go too, while `verso/data/`, `verso/ssh/`,
  `verso/sleep/` and `verso/reports/` stay. Refuses while `verso` is running.
- `payload/` — the same required components, `verso/installed.json` and
  `verso/update/hand-install` shipped in `verso-<version>.zip`.

> **Pre-release versions:** KPM v2's `version` field is strictly a 3-integer
> array `[major, minor, patch]` with no pre-release suffix. For pre-releases
> such as `0.1.0-beta.3`, `manifest.json` encodes `[0, 1, 0]` while
> `payload/verso/installed.json` keeps the exact `"0.1.0-beta.3"` string for
> Verso's in-app updater. Because KPM rejects duplicate `[major, minor, patch]`
> tuples in a repository, publish stable releases (or distinct tuples) to KPM
> repositories.

## Repository manifest (`kpm.json`)

`kpm install` takes a package ID or a `file://` path, not an `https://` URL,
so a download needs a repository. `verso-release pack --kpm` writes
`kpm.json` beside the `.kpkg` for every plain version (not pre-releases): a
KPM v2 repository with the one package `verso` and this release's `.kpkg`
as its only artifact, under a relative URL. KPM resolves a relative URL
against the repository's own, so the file must sit beside the `.kpkg`.

`.github/workflows/updates-mirror.yml` uploads it, uncached, to
`https://updates.verso-reader.app/kpm.json` after the archives. Users add it
once and install by name, from kTerm or SSH (the search bar's `;kpm`
silently drops arguments containing `.` or `:`, so it can't add the
repository; `;kpm install verso` and `;kpm launch verso` work there):

```sh
kpm add-repo https://updates.verso-reader.app/kpm.json
kpm install verso
kpm launch verso
```

`kpm upgrade` then moves a KPM install to the newest release. An install from
a `file://` path belongs to no repository, so `kpm upgrade` skips it; Verso's
own updates cover it either way.

### Submitting to `KindleModding/repo`

The official KMC repository is preloaded with KPM, so a package listed there
installs with `kpm install verso` alone. It keeps `.kpkg` files under
`packages/<id>/artifacts/` with relative URLs in `manifest.v2.json`, so each
release would be a pull request there:

```sh
python3 kpm-helper.py repo add /path/to/KindleModding-repo target/package/<version>/verso-<version>.kpkg
```
