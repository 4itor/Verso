#!/usr/bin/env bash
# Maps a packaged release to the flat asset list of a GitHub Release and back.
# package.sh writes the Kindle's release in target/package/<version>/ and the
# Kobo's in its kobo/ folder, where the update mirror serves them too
# (<releases>/latest.json and <releases>/kobo/latest.json). A GitHub Release
# has no folders, so the Kobo's files must be named apart: its archives are
# already kobo-<id>-<version>.tar.gz and its zip verso-<version>-kobo.zip,
# and only its manifest and signature are renamed, to kobo-latest.json and
# kobo-latest.json.minisig. The Kindle's names never change: existing
# devices fetch them by name from the mirror.
#
#   scripts/release-assets.sh flat PACKAGE DEST   copy PACKAGE's files into DEST
#                                                 (new or empty) under their
#                                                 asset names
#   scripts/release-assets.sh split DIR           move the Kobo assets in DIR
#                                                 to DIR/kobo/ under their
#                                                 package names
#   scripts/release-assets.sh body NOTES DIR      print the GitHub Release text:
#                                                 NOTES, the optional
#                                                 <version>.github.md beside
#                                                 it (thanks to reporters;
#                                                 never shown on a device),
#                                                 a Kobo line when DIR
#                                                 (either layout) has a Kobo
#                                                 release, the install guide
#                                                 and the sponsors link
set -euo pipefail

die() {
    echo "release-assets.sh: $*" >&2
    exit 1
}

# is_kobo NAME: the asset belongs to the Kobo's release.
is_kobo() {
    case "$1" in
    kobo-* | *-kobo.zip) return 0 ;;
    *) return 1 ;;
    esac
}

flat() {
    local pkg="$1" dest="$2" path f
    [ -f "$pkg/latest.json" ] || die "$pkg has no latest.json"
    mkdir -p "$dest"
    [ -z "$(ls -A "$dest")" ] || die "$dest isn't empty"
    for path in "$pkg"/*; do
        f="${path##*/}"
        if [ -d "$path" ]; then
            [ "$f" = kobo ] || die "$path: the only folder a release has is kobo/"
            continue
        fi
        ! is_kobo "$f" || die "$path: a Kobo name outside kobo/"
        cp "$path" "$dest/$f"
    done
    [ -d "$pkg/kobo" ] || return 0
    [ -f "$pkg/kobo/latest.json" ] || die "$pkg/kobo has no latest.json"
    for path in "$pkg/kobo"/*; do
        f="${path##*/}"
        [ -f "$path" ] || die "$path: kobo/ holds only files"
        case "$f" in latest.json | latest.json.minisig) f="kobo-$f" ;; esac
        is_kobo "$f" || die "$path would take a Kindle asset's name (Kobo files are kobo-* or *-kobo.zip)"
        cp "$path" "$dest/$f"
    done
}

split() {
    local dir="$1" path f
    for path in "$dir"/*; do
        f="${path##*/}"
        [ -f "$path" ] && is_kobo "$f" || continue
        case "$f" in kobo-latest.json | kobo-latest.json.minisig) f="${f#kobo-}" ;; esac
        mkdir -p "$dir/kobo"
        mv "$path" "$dir/kobo/$f"
    done
    [ ! -d "$dir/kobo" ] || [ -f "$dir/kobo/latest.json" ] || die "$dir has Kobo files but no kobo-latest.json"
}

body() {
    local notes="$1" dir="$2" zip
    [ -s "$notes" ] || die "missing release notes: $notes"
    cat "$notes"
    [ ! -s "${notes%.txt}.github.md" ] || { echo; cat "${notes%.txt}.github.md"; }
    for zip in "$dir"/verso-*-kobo.zip "$dir"/kobo/verso-*-kobo.zip; do
        [ -f "$zip" ] || continue
        printf '\nKobo (experimental): %s\n' "${zip##*/}"
        break
    done
    printf '\nInstall guide: https://verso-reader.app/install\n'
    # The website's release notes drop this line and the one above by their labels.
    printf '\nSupport Verso: https://github.com/sponsors/ShaderCompilation\n'
}

case "${1:-}" in
flat) [ $# -eq 3 ] || die "usage: $0 flat PACKAGE DEST"; flat "$2" "$3" ;;
split) [ $# -eq 2 ] || die "usage: $0 split DIR"; split "$2" ;;
body) [ $# -eq 3 ] || die "usage: $0 body NOTES DIR"; body "$2" "$3" ;;
*) echo "usage: $0 flat PACKAGE DEST | split DIR | body NOTES DIR" >&2; exit 2 ;;
esac
