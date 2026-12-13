#!/bin/sh
# KPM install hook (called with no args on fresh install, or "upgrade" on
# upgrade). Runs relative to the unpacked KPM package folder.
#
# Copies every file listed in files.txt from ./payload/ into the Kindle's
# storage root, writing verso/installed.json last and ensuring
# verso/update/hand-install is present so verso.sh clears stale OTA state.
# Pre-existing user data under verso/data/ and keys under verso/ssh/ are left
# untouched. Refuses while Verso runs: it would replace files in use.
#
# On success it deletes ./payload/: KPM keeps this folder (under
# /mnt/us/kmc/kpm/packages/verso/) for the hooks only, so the payload would be
# a second copy of the app on the user's storage. A failed install keeps it;
# KPM then deletes the whole folder.
#
# For tests only: VERSO_STORAGE_ROOT replaces /mnt/us and VERSO_LAUNCHER_BIN
# holds fake Kindle commands.
set -eu

if [ -n "${VERSO_LAUNCHER_BIN:-}" ]; then
    PATH="${VERSO_LAUNCHER_BIN}:${PATH}"
    pidof() { "${VERSO_LAUNCHER_BIN}/pidof" "$@"; }
fi
if pidof verso >/dev/null 2>&1; then
    echo "verso install: Verso is running; close it and try again" >&2
    exit 1
fi

ROOT="${VERSO_STORAGE_ROOT:-/mnt/us}"
PKG_DIR="$(cd "$(dirname "$0")" && pwd)"
MODE="${1:-install}"
LIST="${PKG_DIR}/files.txt"
PAYLOAD="${PKG_DIR}/payload"

if [ ! -f "${LIST}" ] || [ ! -d "${PAYLOAD}" ]; then
    echo "verso install: package payload is incomplete" >&2
    exit 1
fi

is_safe_rel() {
    case "$1" in
        "" | /* | .. | ../* | */.. | */../* | . | ./* | */. | */./*) return 1 ;;
    esac
    return 0
}

install_one() {
    rel="$1"
    if ! is_safe_rel "${rel}"; then
        echo "verso install: refusing unsafe path: ${rel}" >&2
        exit 1
    fi
    src="${PAYLOAD}/${rel}"
    dst="${ROOT}/${rel}"
    if [ ! -f "${src}" ]; then
        echo "verso install: missing payload file: ${rel}" >&2
        exit 1
    fi
    mkdir -p "${dst%/*}"
    # A dotfile in the same folder: the library doesn't list it, and the
    # rename stays inside documents/'s encryption policy (kindle-notes.md).
    tmp="${dst%/*}/.${dst##*/}.kpm-tmp"
    cp -f "${src}" "${tmp}"
    if [ -x "${src}" ]; then
        chmod 755 "${tmp}" 2>/dev/null || true
    else
        chmod 644 "${tmp}" 2>/dev/null || true
    fi
    mv -f "${tmp}" "${dst}"
}

if [ "${MODE}" = "upgrade" ]; then
    echo "Upgrading Verso in ${ROOT}"
else
    echo "Installing Verso into ${ROOT}"
fi

HAS_INSTALLED_JSON=0
while IFS= read -r rel; do
    [ -n "${rel}" ] || continue
    if [ "${rel}" = "verso/installed.json" ]; then
        HAS_INSTALLED_JSON=1
        continue
    fi
    install_one "${rel}"
done <"${LIST}"

# Ensure hand-install marker is present so verso.sh resets any stale OTA state.
if [ ! -f "${ROOT}/verso/update/hand-install" ]; then
    mkdir -p "${ROOT}/verso/update"
    : >"${ROOT}/verso/update/hand-install"
fi

# Write installed.json last, after everything else is on disk, so it never
# describes a partial install.
sync
if [ "${HAS_INSTALLED_JSON}" = 1 ]; then
    install_one "verso/installed.json"
    sync
fi

rm -rf "${PAYLOAD}"

echo "Verso installed."
exit 0
