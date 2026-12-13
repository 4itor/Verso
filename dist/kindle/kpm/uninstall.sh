#!/bin/sh
# KPM uninstall hook (called with no args on full uninstall, or "upgrade"
# before the new version's install.sh upgrade). Runs relative to the unpacked
# KPM package folder.
#
# Removes Verso's installed app, launcher, KUAL and scriptlet files while
# preserving user data under verso/data/ (books state, highlights, settings,
# dictionaries), verso/ssh/, verso/sleep/ and verso/reports/. A full
# uninstall also clears the folders the app manages, with files that updates
# and Downloads added since this package. Never removes the unpacked KPM
# package folder itself (./); KPM deletes it after this script returns 0.
# Refuses while Verso runs.
#
# For tests only: VERSO_STORAGE_ROOT replaces /mnt/us and VERSO_LAUNCHER_BIN
# holds fake Kindle commands.
set -eu

if [ -n "${VERSO_LAUNCHER_BIN:-}" ]; then
    PATH="${VERSO_LAUNCHER_BIN}:${PATH}"
    pidof() { "${VERSO_LAUNCHER_BIN}/pidof" "$@"; }
fi
if pidof verso >/dev/null 2>&1; then
    echo "verso uninstall: Verso is running; close it and try again" >&2
    exit 1
fi

ROOT="${VERSO_STORAGE_ROOT:-/mnt/us}"
PKG_DIR="$(cd "$(dirname "$0")" && pwd)"
MODE="${1:-}"
LIST="${PKG_DIR}/files.txt"

is_safe_rel() {
    case "$1" in
        "" | /* | .. | ../* | */.. | */../* | . | ./* | */. | */./*) return 1 ;;
    esac
    return 0
}

prune_parents() {
    dir="$1"
    while [ -n "${dir}" ] &&
        [ "${dir}" != "${ROOT}" ] &&
        [ "${dir}" != "${ROOT}/documents" ] &&
        [ "${dir}" != "${ROOT}/extensions" ]; do
        rmdir "${dir}" 2>/dev/null || break
        next="${dir%/*}"
        [ "${next}" != "${dir}" ] || break
        dir="${next}"
    done
}

if [ "${MODE}" = "upgrade" ]; then
    echo "Preparing Verso upgrade in ${ROOT}"
else
    echo "Uninstalling Verso from ${ROOT} (preserving verso/data/, ssh/, sleep/ and reports/)"
fi

if [ -f "${LIST}" ]; then
    while IFS= read -r rel; do
        [ -n "${rel}" ] || continue
        is_safe_rel "${rel}" || continue
        dst="${ROOT}/${rel}"
        if [ "${rel}" = "documents/Verso.sh" ]; then
            # install.sh deleted the payload, so the header tells ours apart.
            if grep -q '^# Name: Verso$' "${dst}" 2>/dev/null; then
                rm -f "${dst}"
            fi
        else
            rm -f "${dst}"
        fi
        prune_parents "${dst%/*}"
    done <"${LIST}"
fi

if [ "${MODE}" != "upgrade" ]; then
    if [ ! -e "${ROOT}/documents/Verso.sh" ]; then
        rm -rf "${ROOT}/documents/Verso.sh.sdr"
    fi
    rm -f "${ROOT}/verso/installed.json" "${ROOT}/verso/verso.log" "${ROOT}/verso/verso.log.old" \
        "${ROOT}/verso/running"
    rm -rf "${ROOT}/verso/update" "${ROOT}/verso/cache"
    # App-managed folders (dist/components.json, dictionary packs, licenses).
    for dir in bin tools fonts wordforms data/cre dictionaries licenses; do
        rm -rf "${ROOT:?}/verso/${dir}"
    done
    rmdir "${ROOT}/extensions/verso" 2>/dev/null || true
    rmdir "${ROOT}/verso/data" 2>/dev/null || true
    rmdir "${ROOT}/verso" 2>/dev/null || true
fi

exit 0
