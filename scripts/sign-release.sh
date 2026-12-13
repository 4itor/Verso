#!/usr/bin/env bash
# Signs a packaged release's latest.json with minisign, embeds the signature
# in the first-install zip, then checks the signature, every archive and the
# zip with the release keys built into Verso
# (crates/verso-update/keys/). A Kobo release in its kobo/ folder
# (scripts/package.sh --kobo) is signed with it, under one password prompt,
# with its own trusted comment.
#
#   scripts/sign-release.sh            the version in Cargo.toml
#   scripts/sign-release.sh 0.3.0      another packaged version
#
# VERSO_SIGNING_KEY picks the secret key (default ~/.minisign/verso-main.key),
# for example the backup key.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
die() {
    echo "sign-release.sh: $*" >&2
    exit 1
}
VERSION="${1:-$(cargo pkgid -p verso | sed 's/.*[#@]//')}"
OUT="target/package/$VERSION"
KEY="${VERSO_SIGNING_KEY:-$HOME/.minisign/verso-main.key}"
[ -f "$OUT/latest.json" ] || die "no $OUT/latest.json; run scripts/package.sh first"
DIRS=("$OUT")
if [ -d "$OUT/kobo" ]; then
    [ -f "$OUT/kobo/latest.json" ] || die "no $OUT/kobo/latest.json; run scripts/package.sh --kobo again"
    DIRS+=("$OUT/kobo")
fi
[ -f "$KEY" ] || die "no secret key at $KEY"

cargo build --release --locked --quiet -p verso-update --bin verso-release
TOOL=target/release/verso-release
# The signed comment names the version and the platform, so a manifest can't
# be relabelled as another release or served to the other platform.
TODO=()
KINDLE_COMMENT="$("$TOOL" trusted-comment --manifest "$OUT/latest.json")"
for d in "${DIRS[@]}"; do
    # Compared as Kindle comments, which name only the version.
    [ "$("$TOOL" trusted-comment --manifest "$d/latest.json")" = "$KINDLE_COMMENT" ] ||
        die "$d/latest.json is for another version than $OUT/latest.json; package both again"
    platform=()
    [ "$d" = "$OUT/kobo" ] && platform=(--kobo)
    # A release that already verifies, signature in its zip too (a publish
    # retry), keeps its signature: signing again needn't give the same bytes.
    if "$TOOL" verify --release "$d" "${platform[@]}" >/dev/null 2>&1; then
        echo "$d is already signed and verifies" >&2
    else
        rm -f "$d/latest.json.minisig"
        TODO+=("$d")
    fi
done
[ "${#TODO[@]}" -gt 0 ] || exit 0
# One comment per minisign call, so a call per manifest. minisign reads the
# password from stdin when it isn't a terminal, so an encrypted key (its KDF
# is "Sc") is asked for once and given to each call.
PASSWORD=""
ENCRYPTED=0
if [ "$(sed -n 2p "$KEY" | base64 -d 2>/dev/null | head -c 4 | tail -c 2 | tr -cd A-Za-z)" = Sc ]; then
    ENCRYPTED=1
    read -rsp "Password for $KEY: " PASSWORD </dev/tty
    echo >&2
fi
for d in "${TODO[@]}"; do
    platform=()
    [ "$d" = "$OUT/kobo" ] && platform=(--kobo)
    comment="$("$TOOL" trusted-comment --manifest "$d/latest.json" "${platform[@]}")"
    if [ "$ENCRYPTED" = 1 ]; then
        # Its own "Password:" prompt is noise here; its errors are shown.
        if ! err="$(printf '%s\n' "$PASSWORD" | minisign -S -s "$KEY" -t "$comment" -m "$d/latest.json" 2>&1 >/dev/null)"; then
            die "minisign failed for $d/latest.json: $err"
        fi
    else
        minisign -S -s "$KEY" -t "$comment" -m "$d/latest.json"
    fi
done
# The zip carries the manifest; the signature goes in beside it, so the zip
# alone proves its release. verify checks it.
for d in "${TODO[@]}"; do
    platform=()
    [ "$d" = "$OUT/kobo" ] && platform=(--kobo)
    "$TOOL" embed-signature --release "$d" "${platform[@]}"
    "$TOOL" verify --release "$d" "${platform[@]}"
done
