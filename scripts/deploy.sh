#!/usr/bin/env bash
# Builds Verso for the Kindle, copies it over SSH, starts it through the
# launcher (just like KUAL does), and streams its log. Ctrl-C stops Verso and
# returns the Kindle to its home screen.
#
#   scripts/deploy.sh                  build, copy, run (fast kindle-dev profile)
#   scripts/deploy.sh --no-run         build and copy only
#   scripts/deploy.sh --release        build with the full release profile (LTO)
#   RUST_LOG=debug scripts/deploy.sh   more detailed log
#
# The SSH host defaults to `kindle` (an SSH config alias); override with VERSO_KINDLE_HOST.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HOST="${VERSO_KINDLE_HOST:-kindle}"
APP=/mnt/us/verso
EXT=/mnt/us/extensions/verso
DOCS=/mnt/us/documents
PIDFILE=/tmp/verso-launcher.pid

RUN=yes
PROFILE=kindle-dev
for arg in "$@"; do
    case "$arg" in
        --no-run) RUN=no ;;
        --release) PROFILE=release ;;
        *) echo "usage: $0 [--no-run] [--release]" >&2; exit 2 ;;
    esac
done

cd "$ROOT"
echo "==> building ($PROFILE)"
if [ "$PROFILE" = release ]; then
    cargo kindle-build
else
    cargo kindle-dev
fi
scripts/build-ssh.sh
scripts/build-wordforms.sh
cargo build --quiet -p verso-update --bin verso-release
# The same component folders a release is made from, and
# the installed.json that describes them, marked as a development install.
scripts/stage.sh --profile "$PROFILE"
STAGE=target/package/stage
VERSION="$(cargo pkgid -p verso | sed 's/.*[#@]//')"
INSTALLED=target/package/installed-dev.json
HASHES="$(target/debug/verso-release installed --components dist/components.json --stage "$STAGE" \
    --version "$VERSION" --dev --out "$INSTALLED")"
hash_of() { awk -v id="$1" '$1 == id { print $2 }' <<<"$HASHES"; }

echo "==> stopping Verso if it's running"
ssh "$HOST" sh -s <<'EOF'
killall -TERM verso 2>/dev/null || true
i=0
while [ "$i" -lt 100 ]; do
    if ! pidof verso >/dev/null 2>&1 &&
        { [ ! -s /tmp/verso-launcher.pid ] || ! kill -0 "$(cat /tmp/verso-launcher.pid)" 2>/dev/null; }; then
        exit 0
    fi
    usleep 100000
    i=$((i + 1))
done
echo "Verso did not stop; deployment cancelled before copying files" >&2
exit 1
EOF

echo "==> copying to $HOST:$APP, $EXT and $DOCS"
# Each component's hash on the device, from its installed.json (written last
# by a deploy, an update or the release zip), read before it is removed. An
# update replaces components too, so this, not a marker of our own, says
# whether the large data components need copying.
DEVICE_HASHES="$(ssh "$HOST" "cat $APP/installed.json 2>/dev/null" | python3 -I -c '
import json, sys
try:
    for c in json.load(sys.stdin)["components"]:
        print(c["id"], c["hash"])
except Exception:
    pass
' || true)"
device_hash_of() { awk -v id="$1" '$1 == id { print $2 }' <<<"$DEVICE_HASHES"; }
# An update staged or downloaded earlier would replace this build on the next
# start, and an earlier update's previous files, trial or journal would "go
# back" over it. A development install starts clean.
U=$APP/update
ssh "$HOST" "mkdir -p $APP $EXT $DOCS && rm -f $APP/installed.json $APP/data/cre/.version $APP/wordforms/.version &&
    rm -rf $U/staged $U/download $U/previous $U/trial $U/rollback.json $U/rollback.json.new $U/journal-*"
tar -C "$STAGE/kual" --owner=0 --group=0 -cf - . | ssh "$HOST" "tar -xf - -C $EXT"
ssh "$HOST" "cat > $DOCS/.Verso.sh.tmp && chmod 755 $DOCS/.Verso.sh.tmp && mv -f $DOCS/.Verso.sh.tmp $DOCS/Verso.sh" <"$STAGE/scriptlet/Verso.sh"
tar -C "$STAGE/launcher" --owner=0 --group=0 -cf - . | ssh "$HOST" "tar -xf - -C $APP"
# crengine's style sheets and hyphenation patterns, only when they changed.
if [ "$(device_hash_of crengine-data)" != "$(hash_of crengine-data)" ]; then
    echo "==> copying crengine data"
    ssh "$HOST" "rm -rf $APP/data/cre && mkdir -p $APP/data/cre"
    tar -C "$STAGE/crengine-data" --owner=0 --group=0 -cf - . | ssh "$HOST" "tar -xf - -C $APP/data/cre"
fi
# Book fonts and their licence, separate from crengine data.
ssh "$HOST" "mkdir -p $APP/fonts"
tar -C "$STAGE/fonts" --owner=0 --group=0 -cf - . | ssh "$HOST" "tar -xf - -C $APP/fonts"
# The font packs a release offers (Settings → Updates & downloads → Downloads, plus the
# script fallback fonts), only when they changed. installed.json lists all of them.
for pack in serif sans scripts; do
    if [ "$(device_hash_of "fonts-$pack")" != "$(hash_of "fonts-$pack")" ]; then
        echo "==> copying the $pack font pack"
        ssh "$HOST" "rm -rf $APP/fonts/$pack && mkdir -p $APP/fonts/$pack"
        tar -C "$STAGE/fonts-$pack" --owner=0 --group=0 -cf - . | ssh "$HOST" "tar -xf - -C $APP/fonts/$pack"
    fi
done
# The Russian word-form pack with its attribution and licence, only when one
# of them changed. Unpacked next to the folder and moved in, so a broken
# transfer never leaves half a pack; other packs in the folder are kept.
if [ "$(device_hash_of wordforms-ru)" != "$(hash_of wordforms-ru)" ]; then
    echo "==> copying word forms"
    tar -C "$STAGE/wordforms-ru" --owner=0 --group=0 -cf - . |
        ssh "$HOST" "rm -rf $APP/wordforms.new && mkdir -p $APP/wordforms.new $APP/wordforms &&
            tar -xf - -C $APP/wordforms.new && for f in $APP/wordforms.new/*; do mv -f \$f $APP/wordforms/; done &&
            rmdir $APP/wordforms.new"
fi
# The SSH server (Settings → Developer), its mDNS responder and the keys
# folder. Unpacked next to bin/; only files whose bytes changed are replaced.
# Never rename over a running binary: on the Kindle's /mnt/us (fsp) it crashes
# on its next page-in, and dropbear re-execs its own file for every connection,
# so SSH dies mid-deploy. A changed file's old copy is moved aside, like an
# update does, into update/deploy-old/ (where Verso's runs_replaced sees a
# process still on it and restarts it). Old copies are deleted at the next
# deploy unless a process still runs one (/proc/*/exe), so a server that
# wasn't restarted keeps its file.
SWAP_TOOLS='cd $APP && OLD=$APP/update/deploy-old && mkdir -p $OLD bin ssh && rm -rf bin.new && mkdir bin.new &&
    tar -xf - -C bin.new &&
    RUNNING=$(for p in /proc/[0-9]*/exe; do readlink $p; done 2>/dev/null; true) &&
    for o in $OLD/*; do
        [ -f $o ] || continue
        printf "%s\n" "$RUNNING" | grep -qxF "$o" || rm -f $o
    done &&
    CHANGED= &&
    for f in bin.new/*; do
        [ -f $f ] || continue
        n=${f##*/}
        if cmp -s $f bin/$n; then rm -f $f; continue; fi
        if [ -e bin/$n ]; then
            d=$OLD/$n.$$; i=0
            while [ -e $d ]; do i=$((i+1)); d=$OLD/$n.$$.$i; done
            mv -f bin/$n $d
        fi &&
        mv -f $f bin/$n && CHANGED="$CHANGED $n"
    done &&
    rmdir bin.new && echo "$CHANGED"'
changed=$(tar -C "$STAGE/tools" --owner=0 --group=0 -cf - . | ssh "$HOST" "APP=$APP; $SWAP_TOOLS")
case " $changed " in
    *" dropbear "* | *" verso-mdns "*)
        echo "==> changed:$changed"
        echo "    a running SSH server or mDNS responder still runs its old copy; Verso restarts it at its next launch (with --no-run: start Verso, or toggle SSH in its Top Drawer)" ;;
esac
# The licence, notices and user guide that ship with the app.
tar -C "$STAGE/app" --owner=0 --group=0 -cf - LICENSE NOTICE.md guide | ssh "$HOST" "mkdir -p $APP/guide && tar -xf - -C $APP"
# Copy under a temporary name first, so a broken transfer never leaves half a binary.
ssh "$HOST" "cat > $APP/verso.new && chmod 755 $APP/verso.new && mv -f $APP/verso.new $APP/verso" <"$STAGE/app/verso"
# Removed before copying and written last, so it never describes files that
# weren't copied.
ssh "$HOST" "cat > $APP/installed.json.new && mv -f $APP/installed.json.new $APP/installed.json" <"$INSTALLED"

if [ "$RUN" = no ]; then
    echo "==> copied; start it from the Kindle library (Verso) or KUAL → Verso → Start Verso"
    exit 0
fi

stop() {
    echo
    echo "==> stopping Verso"
    ssh "$HOST" 'killall -TERM verso 2>/dev/null' || true
}
trap stop INT

echo "==> running (Ctrl-C to stop)"
# Start the launcher detached (like KUAL), then follow the log until it's done.
ssh "$HOST" sh -s <<EOF || true
LOG=$APP/verso.log
N=\$(cat \$LOG 2>/dev/null | wc -l)
RUST_LOG='${RUST_LOG:-info}' setsid sh $APP/verso.sh deploy </dev/null >/dev/null 2>&1 &
# The launcher writes its pidfile after its checks, which can take a while.
i=0
while [ ! -f $PIDFILE ] && [ \$i -lt 100 ]; do usleep 100000; i=\$((i + 1)); done
sleep 1
# The launcher may have started a fresh log.
[ "\$(cat \$LOG 2>/dev/null | wc -l)" -lt "\$N" ] && N=0
tail -n +\$((N + 1)) -f \$LOG &
T=\$!
while [ -f $PIDFILE ]; do sleep 1; done
sleep 1
kill \$T
EOF
echo "==> Verso has exited"
