#!/bin/sh
# Tests the launcher's update switch-over, journal and rollback
# (dist/kindle/verso/verso.sh with dist/launcher/shared.sh) on a pretend Kindle: a
# storage root in a work folder, fake Kindle commands (nothing on this
# machine is paused or restarted), fake upstart jobs and fake Verso versions that do what each
# case needs: start, ask for the update, crash, panic, hang, lose power.
#
#   scripts/test-launcher.sh                 all cases, with /bin/sh
#   VERSO_TEST_SHELL="busybox sh" scripts/test-launcher.sh
#   STEP_EVERY=3 scripts/test-launcher.sh    every third power-loss point only
#   SWEEP=install STEP_FROM=17 STEP_EVERY=1000 KEEP=1 scripts/test-launcher.sh
#                                            one point of one sweep, files kept
#   scripts/test-launcher.sh LAUNCHER WORKDIR  (the Kindle run; no Kobo cases)
#
# The Kobo cases at the end run dist/kobo/verso/verso.sh the same way, with
# a pretend firmware under a sysroot (VERSO_SYSROOT) for each firmware line.
#
# Power loss: the launcher's mv, rm, cp, mkdir and sync go through counting
# wrappers; with CRASH_AT=N the Nth one kills the launcher's whole process
# group instead, the pretend /tmp is wiped, and the launcher runs again.
# Plain POSIX sh, so it also runs under the Kindle's busybox.
set -u

HERE="$(cd "$(dirname "$0")" && pwd)"
SELF="${HERE}/$(basename "$0")"
SH="${VERSO_TEST_SHELL:-/bin/sh}"
if [ -n "${VERSO_TEST_STAGE:-}" ]; then
    # Called by a fake Verso to stage version 2 (see stage_v2).
    W="${VERSO_TEST_DIR}"
else
    LAUNCHER="${1:-}"
    W="${2:-$(mktemp -d "${TMPDIR:-/tmp}/verso-launcher-test.XXXXXX")}"
    SCRIPTLET="${VERSO_TEST_SCRIPTLET:-${HERE}/../dist/kindle/documents/Verso.sh}"
    KPM_DIR="${VERSO_TEST_KPM_DIR:-${HERE}/../dist/kindle/kpm}"
fi
STEP_EVERY="${STEP_EVERY:-1}"
if [ -n "${KEEP:-}" ] || [ -n "${STEP_FROM:-}" ]; then
    JOBS=1
elif [ -z "${JOBS:-}" ]; then
    JOBS="$(nproc 2>/dev/null || echo 1)"
    case "${JOBS}" in '' | *[!0-9]*) JOBS=1 ;; esac
    [ "${JOBS}" -gt 8 ] && JOBS=8
fi
FAILED=0
CASES=0

mkdir -p "${W}"
W="$(cd "${W}" && pwd)"
if [ -z "${VERSO_TEST_STAGE:-}" ] && [ -z "${LAUNCHER}" ]; then
    # The launcher as installed: its device part with the shared part in.
    LAUNCHER="${W}/launcher.sh"
    bash "${HERE}/stage.sh" --launcher kindle >"${LAUNCHER}" || exit 1
    KOBO_LAUNCHER="${W}/launcher-kobo.sh"
    bash "${HERE}/stage.sh" --launcher kobo >"${KOBO_LAUNCHER}" || exit 1
fi
R="${W}/root"
# Kobo cases (and the fake Verso staging an update in one): components
# install under .adds on the pretend Kobo's storage.
[ -n "${VERSO_TEST_KOBO:-}" ] && R="${W}/onboard/.adds"
U="${R}/verso/update"
TAB="$(printf '\t')"

# --- Fixtures ------------------------------------------------------------------

# A fake Verso: records the run, prints a line to the log, then does the next
# thing queued for its version (queue-<v>), else its default (default-<v>):
# stage (stage version 2 and ask for the update, as Verso does), stage-module
# and stage-removal (stage a module install or removal that keeps the
# version), update (ask without staging), ok, goback, restart (Restart to apply, noting the
# protocol the launcher told it), passcode (the Kindle asks for its PIN), fail,
# unsupported, crash, panic, hang, powerloss or fbswitch (Kobo).
make_app() {
    printf '#!/bin/sh\n# Fake Verso %s (scripts/test-launcher.sh)\nV=%s\n' "$1" "$1"
    cat <<'EOF'
T="${VERSO_TEST_DIR}"
if [ "${1:-}" = "--version" ]; then
    echo "version-probe" >>"${T}/calls"
    echo "Verso ${V} (fake)"
    exit 0
fi
if [ "${1:-}" = "--restore-fb-grayscale" ]; then
    echo "restore-fb-grayscale ${2:-}" >>"${T}/calls"
    exit 0
fi
if [ "${1:-}" = "--restore-fb-rotate" ]; then
    echo "restore-fb-rotate ${2:-}" >>"${T}/calls"
    [ -n "${VERSO_TEST_KOBO:-}" ] && echo "${2:-}" >"${VERSO_FB_SYSFS}/rotate"
    exit 0
fi
if [ "${1:-}" = "--restore-fb-bpp" ]; then
    echo "restore-fb-bpp ${2:-}" >>"${T}/calls"
    [ -n "${VERSO_TEST_KOBO:-}" ] && echo "${2:-}" >"${VERSO_FB_SYSFS}/bits_per_pixel"
    exit 0
fi
# On Kobo, what the launcher passed on from Nickel and the firmware.
[ -n "${VERSO_TEST_KOBO:-}" ] &&
    env | grep -E '^(PRODUCT|PLATFORM|WIFI_MODULE|INTERFACE|LANG|DBUS_SESSION_BUS_ADDRESS|NICKEL_HOME)=' | sort >"${T}/env"
echo "${V}" >>"${T}/runs"
# Automatic Wi-Fi's launch state, as Verso notes it before its first switch.
[ -f "${T}/wifi-launch-state" ] && cp "${T}/wifi-launch-state" "${VERSO_TMP}/verso-wifi-restore"
b=""
if [ -s "${T}/queue-${V}" ]; then
    b="$(head -n 1 "${T}/queue-${V}")"
    sed -i 1d "${T}/queue-${V}"
fi
[ -n "${b}" ] || b="$(cat "${T}/default-${V}" 2>/dev/null)"
[ "${b}" = "silent_crash" ] || echo "fake Verso ${V} running"
# Once, with wait-services: started, wait (up to 5 s) for the launcher's
# stopper to stop Amazon's services, or to hang in a stop. pidof finds it
# meanwhile, unless verso-gone says it has quit already.
if [ -f "${T}/wait-services" ]; then
    rm -f "${T}/wait-services"
    [ -f "${T}/verso-gone" ] || : >"${T}/verso-running"
    l="${VERSO_STORAGE_ROOT}/verso/verso.log"
    p='launcher: (stopped|not stopping) Amazon'
    n0="$(grep -Ec "${p}" "${l}")"
    : >"${VERSO_STARTED_MARKER}"
    i=0
    while [ "${i}" -lt 50 ] && [ ! -f "${T}/stop-hung" ] && [ "$(grep -Ec "${p}" "${l}")" = "${n0}" ]; do
        usleep 100000 2>/dev/null || sleep 0.1 2>/dev/null || sleep 1
        i=$((i + 1))
    done
    rm -f "${T}/verso-running"
fi
case "${b:-ok}" in
    ok) : >"${VERSO_STARTED_MARKER}"; exit 0 ;;
    stage) VERSO_TEST_STAGE=1 ${VERSO_TEST_SHELL} "${VERSO_TEST_SCRIPT}"; : >"${VERSO_STARTED_MARKER}"; exit 85 ;;
    stage-module | stage-removal)
        VERSO_TEST_STAGE="${b#stage-}" ${VERSO_TEST_SHELL} "${VERSO_TEST_SCRIPT}"; : >"${VERSO_STARTED_MARKER}"; exit 85 ;;
    update) : >"${VERSO_STARTED_MARKER}"; exit 85 ;;
    goback) : >"${VERSO_STARTED_MARKER}"; exit 86 ;;
    restart) echo "${VERSO_LAUNCHER_PROTOCOL:-}" >>"${T}/protocol"; : >"${VERSO_STARTED_MARKER}"; exit 87 ;;
    passcode) : >"${VERSO_TMP}/verso-reopen"; : >"${VERSO_STARTED_MARKER}"; exit 89 ;;
    fail) echo "Error: opening the framebuffer" >&2; exit 3 ;;
    unsupported) echo "this Kindle isn't supported yet: 32 bpp" >&2; exit 88 ;;
    crash | silent_crash) kill -SEGV $$ ;;
    fbswitch)
        # Switches the Kobo framebuffer's depth and rotation, then crashes
        # before writing its markers.
        echo 8 >"${VERSO_FB_SYSFS}/bits_per_pixel"
        echo 0 >"${VERSO_FB_SYSFS}/rotate"
        kill -SEGV $$ ;;
    panic)
        echo "thread 'main' panicked at crates/verso/src/main.rs:12:5:" >&2
        echo 'called `Option::unwrap()` on a "None" value \ here' >&2
        kill -ABRT $$ ;;
    hang) exec sleep 600 ;;
    powerloss) kill -KILL 0 ;;
esac
EOF
}

# The fake Kindle commands, and the counting wrappers.
make_bin() {
    B="${W}/bin"
    rm -rf "${B}"
    mkdir -p "${B}"
    cat >"${B}/pidof" <<'EOF'
#!/bin/sh
if [ "$1" = "sh_integration_launcher" ] && [ -f "${VERSO_TEST_DIR}/sh-active" ]; then
    echo 4242
    exit 0
fi
if [ "$1" = "dropbear" ] && [ -f "${VERSO_TEST_DIR}/ssh-running" ]; then
    echo 4343
    exit 0
fi
if [ "$1" = "verso" ] && [ -f "${VERSO_TEST_DIR}/verso-running" ]; then
    echo 4444
    exit 0
fi
exit 1
EOF
    cat >"${B}/lipc-get-prop" <<'EOF'
#!/bin/sh
if [ "$1" = "com.lab126.appmgrd" ] && [ "$2" = "activeApp" ]; then
    if [ -f "${VERSO_TEST_DIR}/sh-active" ]; then
        echo com.notmarek.shell_integration.launcher
    else
        echo com.lab126.KPPMainApp
    fi
    exit 0
fi
# Queued replies for a property, one line per read; the last one stays.
q="${VERSO_TEST_DIR}/prop-$2"
if [ -s "${q}" ]; then
    head -n 1 "${q}"
    if [ "$(wc -l <"${q}")" -gt 1 ]; then
        tail -n +2 "${q}" >"${q}.new"
        cat "${q}.new" >"${q}"
    fi
    exit 0
fi
# deviced's settings exist only on a Voyage, given by queued replies.
[ "$1" = com.lab126.deviced ] && exit 1
echo active
EOF
    cat >"${B}/killall" <<'EOF'
#!/bin/sh
echo "killall $*" >>"${VERSO_TEST_DIR}/calls"
if [ -f "${VERSO_TEST_DIR}/no-status-bar" ]; then
    case " $* " in
        *" JunoStatusBarDriver "*) exit 1 ;;
    esac
fi
EOF
    chmod +x "${B}/killall"
    # Upstart's status, start -n and stop -n, with the job states in jobs
    # (see jobs_running). hang-stop-<job> makes its stop hang until the file
    # goes; fail-start-<job> makes its start fail, as a pre-start that refuses.
    cat >"${B}/status" <<'EOF'
#!/bin/sh
echo "status $*" >>"${VERSO_TEST_DIR}/calls"
s="$(sed -n "s|^$1 ||p" "${VERSO_TEST_DIR}/jobs" 2>/dev/null)"
case "${s}" in
    '') echo "status: Unknown job: $1" >&2; exit 1 ;;
    start/*) echo "$1 ${s}, process 1234" ;;
    *) echo "$1 ${s}" ;;
esac
EOF
    cat >"${B}/stop" <<'EOF'
#!/bin/sh
echo "stop $*" >>"${VERSO_TEST_DIR}/calls"
T="${VERSO_TEST_DIR}"
[ "$1" = -n ] && shift
if [ -f "${T}/hang-stop-$1" ]; then
    : >"${T}/stop-hung"
    n=0
    while [ -f "${T}/hang-stop-$1" ] && [ "${n}" -lt 300 ]; do
        usleep 100000 2>/dev/null || sleep 0.1 2>/dev/null || sleep 1
        n=$((n + 1))
    done
    rm -f "${T}/stop-hung"
    exit 1
fi
grep -q "^$1 start/" "${T}/jobs" || { echo "stop: Unknown instance: " >&2; exit 1; }
sed -i "s|^$1 .*|$1 stop/waiting|" "${T}/jobs"
echo "$1 stop/waiting"
EOF
    cat >"${B}/start" <<'EOF'
#!/bin/sh
echo "start $*" >>"${VERSO_TEST_DIR}/calls"
T="${VERSO_TEST_DIR}"
[ "$1" = -n ] && shift
[ -f "${T}/fail-start-$1" ] && { echo "start: Job failed to start" >&2; exit 1; }
grep -q "^$1 stop/" "${T}/jobs" || { echo "start: Job is already running: $1" >&2; exit 1; }
sed -i "s|^$1 .*|$1 start/running|" "${T}/jobs"
echo "$1 start/running, process 1234"
EOF
    chmod +x "${B}/status" "${B}/stop" "${B}/start"
    for c in lipc-set-prop eips eips_v2; do
        printf '#!/bin/sh\necho "%s $*" >>"${VERSO_TEST_DIR}/calls"\n' "${c}" >"${B}/${c}"
    done
    # powerd's unlock after the PIN dialog, unless no-unlock says it never came
    # (as the real one, only the event's arguments, and 0 when it came).
    cat >"${B}/lipc-wait-event" <<'EOF'
#!/bin/sh
echo "lipc-wait-event $*" >>"${VERSO_TEST_DIR}/calls"
if [ -f "${VERSO_TEST_DIR}/block-unlock" ]; then
    : >"${VERSO_TEST_DIR}/waiting"
    exec sleep 30
fi
[ -f "${VERSO_TEST_DIR}/no-unlock" ] && exit 255
echo 1
EOF
    cat >"${B}/dmesg" <<'EOF'
#!/bin/sh
[ -f "${VERSO_TEST_DIR}/fake-dmesg" ] && cat "${VERSO_TEST_DIR}/fake-dmesg"
EOF
    # /tmp's free space in KiB, from a file.
    cat >"${B}/df" <<'EOF'
#!/bin/sh
echo "Filesystem 1024-blocks Used Available Capacity Mounted on"
echo "tmpfs 65536 0 $(cat "${VERSO_TEST_DIR}/tmp-free" 2>/dev/null || echo 50000) 0% /var"
EOF
    # A firewall that keeps its rules in a file, one per line.
    cat >"${B}/iptables" <<'EOF'
#!/bin/sh
echo "iptables $*" >>"${VERSO_TEST_DIR}/calls"
f="${VERSO_TEST_DIR}/rules"
op="$1"
shift
touch "${f}"
case "${op}" in
    -A) echo "$*" >>"${f}" ;;
    -C) grep -qxF -- "$*" "${f}" ;;
    -D)
        grep -qxF -- "$*" "${f}" || exit 1
        awk -v r="$*" 'd || $0 != r { print; next } { d = 1 }' "${f}" >"${f}.new"
        cat "${f}.new" >"${f}"
        ;;
    *) exit 2 ;;
esac
EOF
    for c in mv rm cp mkdir sync; do
        real="$(command -v "${c}")"
        if [ "${c}" = sync ] && [ -z "${REAL_SYNC:-}" ]; then
            finish="exit 0" # Don't sync this machine's disks hundreds of times.
        else
            finish="exec ${real} \"\$@\""
        fi
        cat >"${B}/${c}" <<EOF
#!/bin/sh
if [ "\${COUNT_STEPS:-}" = 1 ] && [ -z "\${VERSO_TEST_STAGE:-}" ]; then
    count=0
    if [ "\${PPID}" = "\${VERSO_LAUNCHER_PID:-}" ]; then
        count=1
    else
        case "\$(tr '\\0' ' ' </proc/\${PPID}/cmdline 2>/dev/null)" in
            */verso-launcher-[0-9]*.sh*) count=1 ;;
        esac
    fi
    if [ "\${count}" = 1 ]; then
        T="\${VERSO_TEST_DIR}"
        read -r n <"\${T}/steps" 2>/dev/null || n=0
        n=\$((n + 1))
        echo "\${n}" >"\${T}/steps"
        if [ "\${n}" = "\${CRASH_AT:-}" ]; then
            echo "power loss before step \${n}: ${c} \$*" >>"\${T}/calls"
            kill -KILL 0
        fi
    fi
fi
EOF
        if [ "${c}" = mv ]; then
            cat >>"${B}/${c}" <<'EOF'
if [ -f "${VERSO_TEST_DIR}/deny-docs-rename" ]; then
    mv_src=""
    mv_dst=""
    for mv_arg in "$@"; do
        case "${mv_arg}" in -*) continue ;; esac
        mv_src="${mv_dst}"
        mv_dst="${mv_arg}"
    done
    mv_s=0
    mv_d=0
    case "${mv_src}" in "${VERSO_STORAGE_ROOT}/documents/"*) mv_s=1 ;; esac
    case "${mv_dst}" in "${VERSO_STORAGE_ROOT}/documents/"*) mv_d=1 ;; esac
    if [ -n "${mv_src}" ] && [ "${mv_s}" != "${mv_d}" ]; then
        echo "mv: can't rename '${mv_src}': Operation not permitted" >&2
        exit 1
    fi
fi
EOF
        fi
        printf '%s\n' "${finish}" >>"${B}/${c}"
    done
    chmod 755 "${B}"/*
}

# The files of version 1 (0.1.0) or 2 (0.2.0) as installed under $1. Version
# 2 changes the app, the launcher, a font, the KUAL menu and the library
# scriptlet, removes a font, adds one, and turns the hyph folder into a file.
install_files() {
    d="$1"
    mkdir -p "${d}/verso/fonts" "${d}/verso/cre" "${d}/verso/tools" "${d}/extensions/verso" "${d}/documents"
    echo "user settings" >"${d}/verso/settings.json"
    echo "a book" >"${d}/documents/book.epub"
    echo "user font" >"${d}/verso/fonts/Mine.ttf"
    if [ -f "${HERE}/../dist/kindle/verso/tools/report.sh" ]; then
        cp "${HERE}/../dist/kindle/verso/tools/report.sh" "${d}/verso/tools/report.sh"
        chmod 755 "${d}/verso/tools/report.sh"
    fi
    if [ "$2" = 1 ]; then
        make_app 0.1.0 >"${d}/verso/verso"
        cp "${W}/launcher-1.sh" "${d}/verso/verso.sh"
        echo A1 >"${d}/verso/fonts/A.ttf"
        echo B1 >"${d}/verso/fonts/B.ttf"
        mkdir -p "${d}/verso/cre/hyph"
        echo pattern >"${d}/verso/cre/hyph/a.pat"
        echo menu1 >"${d}/extensions/verso/menu.json"
        echo scriptlet1 >"${d}/documents/Verso.sh"
        echo "installed 0.1.0" >"${d}/verso/installed.json"
    else
        make_app 0.2.0 >"${d}/verso/verso"
        cp "${W}/launcher-2.sh" "${d}/verso/verso.sh"
        echo A2 >"${d}/verso/fonts/A.ttf"
        echo C2 >"${d}/verso/fonts/C.ttf"
        echo hyph2 >"${d}/verso/cre/hyph"
        echo menu2 >"${d}/extensions/verso/menu.json"
        echo scriptlet2 >"${d}/documents/Verso.sh"
        echo "installed 0.2.0" >"${d}/verso/installed.json"
    fi
    chmod 755 "${d}/verso/verso" "${d}/verso/verso.sh" "${d}/documents/Verso.sh"
}

# Version 2, staged the way Verso stages it (crates/verso-update/src/stage.rs).
stage_v2() {
    s="${U}/staged"
    mkdir -p "${s}/app" "${s}/launcher" "${s}/fonts" "${s}/crengine-data" "${s}/kual" "${s}/scriptlet"
    make_app 0.2.0 >"${s}/app/verso"
    cp "${W}/launcher-2.sh" "${s}/launcher/verso.sh"
    echo scriptlet2 >"${s}/scriptlet/Verso.sh"
    chmod 755 "${s}/app/verso" "${s}/launcher/verso.sh" "${s}/scriptlet/Verso.sh"
    echo A2 >"${s}/fonts/A.ttf"
    echo C2 >"${s}/fonts/C.ttf"
    echo hyph2 >"${s}/crengine-data/hyph"
    echo menu2 >"${s}/kual/menu.json"
    echo "installed 0.2.0" >"${s}/installed.json"
    {
        printf 'verso-plan\t1\nversion\t0.2.0\nfrom\t0.1.0\n'
        printf 'remove\tverso/cre/hyph/a.pat\nremove\tverso/fonts/B.ttf\n'
        p="verso/update/staged"
        printf 'install\t%s/app/verso\tverso/verso\n' "${p}"
        printf 'replace\t%s/launcher/verso.sh\tverso/verso.sh\n' "${p}"
        printf 'install\t%s/fonts/A.ttf\tverso/fonts/A.ttf\n' "${p}"
        printf 'install\t%s/fonts/C.ttf\tverso/fonts/C.ttf\n' "${p}"
        printf 'install\t%s/crengine-data/hyph\tverso/cre/hyph\n' "${p}"
        printf 'replace\t%s/kual/menu.json\textensions/verso/menu.json\n' "${p}"
        printf 'replace\t%s/scriptlet/Verso.sh\tdocuments/Verso.sh\n' "${p}"
        printf 'install\t%s/installed.json\tverso/installed.json\n' "${p}"
    } >"${s}/plan.txt"
    echo '{"format":1}' >"${s}/staged.json"
}

# A module install on version 1, staged as Staged::install_module does: the
# version stays 0.1.0 and the module's file goes into a new folder.
stage_module() {
    s="${U}/staged"
    mkdir -p "${s}/fonts-serif"
    echo S1 >"${s}/fonts-serif/S.ttf"
    echo "installed 0.1.0 with serif" >"${s}/installed.json"
    {
        printf 'verso-plan\t1\nversion\t0.1.0\nfrom\t0.1.0\n'
        printf 'install\tverso/update/staged/fonts-serif/S.ttf\tverso/fonts/serif/S.ttf\n'
        printf 'install\tverso/update/staged/installed.json\tverso/installed.json\n'
    } >"${s}/plan.txt"
    echo '{"format":1}' >"${s}/staged.json"
}

# A module removal on version 1 (B.ttf standing in for its file), staged as
# Staged::remove_module does: only remove lines and the new installed.json.
stage_removal() {
    s="${U}/staged"
    mkdir -p "${s}"
    echo "installed 0.1.0 without B" >"${s}/installed.json"
    {
        printf 'verso-plan\t1\nversion\t0.1.0\nfrom\t0.1.0\n'
        printf 'remove\tverso/fonts/B.ttf\n'
        printf 'install\tverso/update/staged/installed.json\tverso/installed.json\n'
    } >"${s}/plan.txt"
    echo '{"format":1}' >"${s}/staged.json"
}

if [ -n "${VERSO_TEST_STAGE:-}" ]; then
    case "${VERSO_TEST_STAGE}" in
        module) stage_module ;;
        removal) stage_removal ;;
        *) stage_v2 ;;
    esac
    exit
fi

# Every file under $1 with its checksum, leaving out the log, update/ and reports/.
snapshot() {
    (
        cd "$1" || exit 1
        files="$(find . -type f ! -path './verso/update/*' ! -path './verso/reports/*' ! -name 'verso.log*' | sort)"
        [ -z "${files}" ] || printf '%s\n' "${files}" | xargs cksum
    )
}

# Amazon's upstart jobs on the pretend Kindle: five on the launcher's list,
# statusbar, stored (unless Stop the Kindle Store is off), and otav3, which
# isn't on it.
UPSTART_JOBS="webreader kfxreader todo archive scanner statusbar stored otav3"

# Every job running, as after a boot.
jobs_running() {
    for job in ${UPSTART_JOBS}; do
        echo "${job} start/running"
    done >"${W}/jobs"
}

# set_job JOB STATE: e.g. stop/waiting or start/pre-start.
set_job() {
    sed -i "s|^$1 .*|$1 $2|" "${W}/jobs"
}

# A Kindle without the statusbar job or JunoStatusBarDriver.
no_status_bar() {
    : >"${W}/no-status-bar"
    rm -f "${W}/upstart/statusbar.conf"
}

# A fresh pretend Kindle with version 1 installed; $1 = 2 for version 2
# installed by an update (previous/ holding version 1's files).
fresh() {
    rm -rf "${R}" "${W}/tmp" "${W}/runs" "${W}/calls" "${W}/protocol" "${W}/steps" "${W}/rules" "${W}/rules.new" "${W}/sh-active" "${W}/ssh-running" "${W}/verso-running" "${W}/wifi-launch-state" "${W}"/prop-* "${W}/fake-dmesg" "${W}/deny-docs-rename" "${W}"/queue-* \
        "${W}"/default-* "${W}/tmp-free" "${W}/sysfs" "${W}/prettyversion" "${W}/no-unlock" "${W}/no-status-bar" "${W}/block-unlock" "${W}/waiting" \
        "${W}/upstart" "${W}/jobs" "${W}"/hang-stop-* "${W}"/fail-start-* "${W}/stop-hung" "${W}/wait-services" "${W}/verso-gone" \
        "${W}/input-devices"
    mkdir -p "${R}" "${W}/tmp" "${W}/sysfs" "${W}/upstart"
    for job in ${UPSTART_JOBS}; do
        : >"${W}/upstart/${job}.conf"
    done
    jobs_running
    : >"${W}/runs"
    : >"${W}/calls"
    install_files "${R}" 1
    # A 4-byte stride, 3 visible rows of 6; the landscape mode comes first.
    printf 'abcdefghijklmnopqrstuvwx' >"${W}/fb"
    echo 4 >"${W}/sysfs/stride"
    echo 4,6 >"${W}/sysfs/virtual_size"
    echo 0,0 >"${W}/sysfs/pan"
    printf 'U:6x4p-0\nU:4x3p-0\n' >"${W}/sysfs/modes"
    echo boot-1 >"${W}/boot-id"
}

# Runs the installed launcher like KUAL does, in its own process group;
# CRASH_AT=$1 loses power at that step.
launch() {
    : >"${W}/steps"
    (
        COUNT_STEPS="${COUNT_STEPS:-}" CRASH_AT="${1:-}" VERSO_TEST_DIR="${W}" VERSO_TEST_SCRIPT="${SELF}" VERSO_TEST_SHELL="${SH}" \
            VERSO_STORAGE_ROOT="${R}" VERSO_TMP="${W}/tmp" VERSO_FB="${W}/fb" VERSO_FB_SYSFS="${W}/sysfs" VERSO_LAUNCHER_BIN="${W}/bin" \
            VERSO_UPSTART_DIR="${W}/upstart" VERSO_LAUNCHER_SHELL="${SH}" VERSO_START_TIMEOUT=2 VERSO_REFUSAL_WAIT=0 \
            VERSO_BOOT_ID="${W}/boot-id" VERSO_PRETTYVERSION="${W}/prettyversion" VERSO_INPUT_DEVICES="${W}/input-devices" \
            setsid ${SH} "${R}/verso/verso.sh" </dev/null >/dev/null 2>&1 &
        wait $!
    ) 2>/dev/null
}

# Runs the library scriptlet (documents/Verso.sh) like SH_Integration does.
# Verso.sh detaches and returns immediately; call wait_scriptlet to wait for
# the launched verso.sh to complete.
launch_scriptlet() {
    cp "${SCRIPTLET}" "${R}/documents/Verso.sh"
    chmod 755 "${R}/documents/Verso.sh"
    (
        VERSO_TEST_DIR="${W}" VERSO_TEST_SCRIPT="${SELF}" VERSO_TEST_SHELL="${SH}" \
            VERSO_STORAGE_ROOT="${R}" VERSO_TMP="${W}/tmp" VERSO_FB="${W}/fb" VERSO_FB_SYSFS="${W}/sysfs" VERSO_LAUNCHER_BIN="${W}/bin" \
            VERSO_UPSTART_DIR="${W}/upstart" VERSO_LAUNCHER_SHELL="${SH}" VERSO_START_TIMEOUT=2 VERSO_REFUSAL_WAIT=0 \
            ${SH} "${R}/documents/Verso.sh" </dev/null >/dev/null 2>&1
    )
}

# Waits until verso.sh started by launch_scriptlet has run and finished restoring.
wait_scriptlet() {
    want_runs="${1:-1}"
    i=0
    while [ "${i}" -lt 80 ]; do
        got_runs="$(wc -l <"${W}/runs" | tr -d ' ')"
        if [ "${got_runs}" -ge "${want_runs}" ] &&
            [ ! -e "${W}/tmp/verso-launcher.lock" ] &&
            [ ! -e "${W}/tmp/verso-launcher.pid" ] &&
            [ -z "$(ls "${W}/tmp"/verso-launcher-*.sh 2>/dev/null)" ]; then
            return 0
        fi
        usleep 100000 2>/dev/null || sleep 0.1 2>/dev/null || sleep 1
        i=$((i + 1))
    done
    return 1
}

# A reboot after a power loss: /tmp is empty again.
reboot() {
    echo boot-2 >"${W}/boot-id"
    rm -rf "${W}/tmp"
    mkdir -p "${W}/tmp"
    jobs_running
}

# --- Checks --------------------------------------------------------------------

fail() {
    echo "FAIL [${CASE}]: $*"
    FAILED=$((FAILED + 1))
}

begin() {
    CASE="$1"
    CASES=$((CASES + 1))
}

runs_are() {
    got="$(tr '\n' ' ' <"${W}/runs" | sed 's/ $//')"
    [ "${got}" = "$1" ] || fail "runs: expected '$1', got '${got}'"
}

installed_is() {
    snapshot "${R}" >"${W}/got.snap"
    if ! cmp -s "${W}/got.snap" "${W}/expect-$1.snap"; then
        fail "installed files aren't version $1:"
        diff "${W}/expect-$1.snap" "${W}/got.snap" | sed 's/^/    /' | head -n 20
    fi
}

absent() {
    for p in "$@"; do
        [ ! -e "${p}" ] || fail "${p#"${W}"/} should be gone"
    done
}

present() {
    for p in "$@"; do
        [ -e "${p}" ] || fail "${p#"${W}"/} is missing"
    done
}

no_update_state() {
    absent "${U}/journal-install" "${U}/journal-rollback" "${U}/journal-cleanup" "${U}/trial" \
        "${U}/staged" "${U}/rollback.json.new"
}

# The previous/ folder holds exactly version 1's replaced and removed files.
previous_is_v1() {
    present "${U}/previous/plan.txt"
    (
        cd "${U}/previous/files" 2>/dev/null || exit 0
        files="$(find . -type f | sort)"
        [ -z "${files}" ] || printf '%s\n' "${files}" | xargs cksum
    ) >"${W}/got-prev.snap"
    cmp -s "${W}/got-prev.snap" "${W}/expect-prev.snap" || {
        fail "previous/ isn't version 1's replaced files:"
        diff "${W}/expect-prev.snap" "${W}/got-prev.snap" | sed 's/^/    /' | head -n 20
    }
}

rollback_says() {
    f="${U}/rollback.json"
    [ -f "${f}" ] || {
        fail "no rollback.json"
        return
    }
    for want in "$@"; do
        grep -qF -- "${want}" "${f}" || fail "rollback.json lacks ${want}: $(cat "${f}")"
    done
}

ui_restored_once() {
    n="$(grep -c 'appmgrd start' "${W}/calls")"
    [ "${n}" = 1 ] || fail "the Kindle UI came back ${n} times"
    n="$(grep -c 'killall -STOP awesome' "${W}/calls")"
    [ "${n}" = 1 ] || fail "the Kindle UI was paused ${n} times"
    grep -q 'killall -CONT volumd' "${W}/calls" || fail "volumd wasn't resumed"
}

called() {
    grep -q -- "$1" "${W}/calls" || fail "no call matching '$1' in: $(tr '\n' ';' <"${W}/calls")"
}

not_called() {
    ! grep -q -- "$1" "${W}/calls" || fail "unexpected call matching '$1'"
}

logged() {
    grep -qF -- "$1" "${R}/verso/verso.log" || fail "the log lacks '$1'"
}

# Each job given was stopped once and started once.
services_once() {
    for job in "$@"; do
        n="$(grep -c "^stop -n ${job}$" "${W}/calls")"
        [ "${n}" = 1 ] || fail "${job} was stopped ${n} times"
        n="$(grep -c "^start -n ${job}$" "${W}/calls")"
        [ "${n}" = 1 ] || fail "${job} was started ${n} times"
    done
}

# --- Setup ---------------------------------------------------------------------

cp "${LAUNCHER}" "${W}/launcher-1.sh"
# Version 2's launcher says so in the log.
sed '/^trap restore EXIT$/a\
log "launcher version 2"' "${LAUNCHER}" >"${W}/launcher-2.sh"
grep -q 'launcher version 2' "${W}/launcher-2.sh" || {
    echo "couldn't make the second launcher" >&2
    exit 1
}
make_bin
fresh
snapshot "${R}" >"${W}/expect-1.snap"
rm -rf "${W}/v2" && install_files "${W}/v2" 2
snapshot "${W}/v2" >"${W}/expect-2.snap"
(
    mkdir -p "${W}/prev/verso/fonts" "${W}/prev/verso/cre/hyph" "${W}/prev/extensions/verso" "${W}/prev/documents"
    cd "${W}/prev" || exit 1
    make_app 0.1.0 >verso/verso
    cp "${W}/launcher-1.sh" verso/verso.sh
    echo scriptlet1 >documents/Verso.sh
    chmod 755 verso/verso verso/verso.sh documents/Verso.sh
    echo A1 >verso/fonts/A.ttf
    echo B1 >verso/fonts/B.ttf
    echo pattern >verso/cre/hyph/a.pat
    echo menu1 >extensions/verso/menu.json
    echo "installed 0.1.0" >verso/installed.json
    find . -type f | sort | xargs cksum
) >"${W}/expect-prev.snap"
rm -rf "${W}/prev" "${W}/v2"

echo "==> launcher tests in ${W} with ${SH}"

# --- Cases ---------------------------------------------------------------------

begin "plain start"
fresh
launch
runs_are "0.1.0"
installed_is 1
ui_restored_once
no_update_state
! grep -q 'iptables\|preventScreenSaver' "${W}/calls" || fail "touched the firewall or keep-awake"
grep -q "Verso ended: bye (code 0)" "${R}/verso/verso.log" || fail "clean exit not logged as bye"
grep -q "launched from an unknown source" "${R}/verso/verso.log" || fail "launch without a name not logged"
grep -q "active app at pause: com.lab126.KPPMainApp$" "${R}/verso/verso.log" || fail "the active app isn't logged"
! grep -q "has no end" "${R}/verso/verso.log" || fail "a first launch said the last session has no end"
absent "${R}/verso/running"
[ -z "$(ls "${R}/verso/reports"/crash-*.txt 2>/dev/null)" ] || fail "clean exit created a crash report"
# Only the visible screen was saved, and put back.
[ "$(cat "${W}/fb")" = abcdefghijkl ] || fail "screen not restored as saved: $(cat "${W}/fb")"
absent "${W}/tmp/verso-fb.dump"

# How much of the framebuffer is saved, for sysfs files as real screens give
# them: "name|saved bytes|stride|virtual_size|mode|modes". A mode of "none"
# leaves that file out, "empty" makes it empty; "\n" splits the modes' lines.
begin "saved screen size from sysfs"
while IFS='|' read -r name want stride vsize mode modes; do
    fresh
    echo "${stride}" >"${W}/sysfs/stride"
    echo "${vsize}" >"${W}/sysfs/virtual_size"
    rm -f "${W}/sysfs/modes"
    [ "${modes}" = none ] || printf '%b\n' "${modes}" >"${W}/sysfs/modes"
    case "${mode}" in none) ;; empty) : >"${W}/sysfs/mode" ;; *) echo "${mode}" >"${W}/sysfs/mode" ;; esac
    # One byte past the buffer: restore shrinks it to what was saved, so a
    # skipped save fails the "whole buffer" rows too.
    head -c $((stride * ${vsize#*,} + 1)) /dev/zero >"${W}/fb"
    launch
    [ "$(wc -c <"${W}/fb" | tr -d ' ')" = "${want}" ] || fail "${name}: saved $(wc -c <"${W}/fb") bytes, expected ${want}"
done <<'TABLE'
the active mode wins over modes|3000|1000|1000,4000|U:1000x3p-0|U:1000x2p-0
Paperwhite 2: padded stride, empty mode file|786432|768|768,4096|empty|U:758x1024p-0\nU:1024x758p-0
padded landscape: the widest mode that fits, not the first|782256|1032|1032,4096|empty|U:758x1024p-0\nU:1024x758p-0
a mode taller than the buffer is skipped|2000|1000|1000,3000|none|U:950x9000p-0\nU:900x2p-0
no mode files: the whole buffer|4000000|1000|1000,4000|none|none
modes that only give height 0: the whole buffer|4000000|1000|1000,4000|none|U:1000x0p-0
TABLE

begin "Amazon's screensaver unloaded while Verso runs"
fresh
echo "screensaver langpicker blankwindow usb" >"${W}/prop-load"
launch
got="$(grep -E 'blanket|awesome' "${W}/calls" | tr '\n' '|')"
[ "${got}" = "killall -STOP awesome|lipc-set-prop com.lab126.blanket unload screensaver|lipc-set-prop com.lab126.blanket load screensaver|killall -CONT awesome|" ] ||
    fail "screensaver calls out of order: ${got}"
absent "${W}/tmp/verso-screensaver-unloaded"
# Special Offers: the ad screensaver instead.
: >"${W}/calls"
echo "langpicker blankwindow ad_screensaver usb" >"${W}/prop-load"
launch
got="$(grep blanket "${W}/calls" | tr '\n' '|')"
[ "${got}" = "lipc-set-prop com.lab126.blanket unload ad_screensaver|lipc-set-prop com.lab126.blanket load ad_screensaver|" ] ||
    fail "ad screensaver calls: ${got}"
# A killed launcher left it unloaded: the next one loads it back.
: >"${W}/calls"
echo "langpicker blankwindow usb" >"${W}/prop-load"
echo screensaver >"${W}/tmp/verso-screensaver-unloaded"
launch
[ "$(grep -c blanket "${W}/calls")" = 1 ] && grep -q 'blanket load screensaver' "${W}/calls" ||
    fail "a screensaver left unloaded wasn't loaded back: $(grep blanket "${W}/calls")"
absent "${W}/tmp/verso-screensaver-unloaded"
# Not loaded and no marker (another hack's choice): left alone.
: >"${W}/calls"
launch
! grep -q blanket "${W}/calls" || fail "touched a screensaver Verso didn't unload"

begin "Voyage page-press buttons turned on, then put back"
fresh
echo 1 >"${W}/prop-fsrkeypadEnable"
echo 0 >"${W}/prop-fsrkeypadPrevEnable"
echo 1 >"${W}/prop-fsrkeypadNextEnable"
launch
got="$(grep -E 'deviced|awesome' "${W}/calls" | sed 's/lipc-set-prop -i com.lab126.deviced fsrkeypad//' | tr '\n' '|')"
[ "${got}" = "killall -STOP awesome|Enable 1|PrevEnable 1|NextEnable 1|killall -CONT awesome|Enable 1|PrevEnable 0|NextEnable 1|" ] ||
    fail "page-press calls: ${got}"
absent "${W}/tmp/verso-page-keys"
# A killed launcher left them on: the next one puts back what it noted.
: >"${W}/calls"
echo 0 0 0 >"${W}/tmp/verso-page-keys"
launch
got="$(grep deviced "${W}/calls" | tail -n 3 | sed 's/.* fsrkeypad//' | tr '\n' '|')"
[ "${got}" = "Enable 0|PrevEnable 0|NextEnable 0|" ] || fail "a killed launch's page-press state wasn't put back: ${got}"
absent "${W}/tmp/verso-page-keys"
# Other models have no such settings: left alone.
rm -f "${W}"/prop-fsrkeypad*
: >"${W}/calls"
launch
! grep -q deviced "${W}/calls" || fail "touched deviced on a model without page-press buttons"
# Values with spaces around them still read as the launch state.
printf ' 1 \n' >"${W}/prop-fsrkeypadEnable"
printf '0\r\n' >"${W}/prop-fsrkeypadPrevEnable"
printf '1 \n' >"${W}/prop-fsrkeypadNextEnable"
: >"${W}/calls"
launch
got="$(grep deviced "${W}/calls" | tail -n 3 | sed 's/.* fsrkeypad//' | tr '\n' '|')"
[ "${got}" = "Enable 1|PrevEnable 0|NextEnable 1|" ] || fail "page-press values with spaces weren't put back: ${got}"
# A Voyage whose settings don't read: turned on anyway, left on, and why logged.
rm -f "${W}"/prop-fsrkeypad*
printf 'I: Bus=0018\nN: Name="fsr_keypad"\nH: Handlers=kbd event2\n' >"${W}/input-devices"
: >"${W}/calls"
launch
got="$(grep deviced "${W}/calls" | sed 's/lipc-set-prop -i com.lab126.deviced fsrkeypad//' | tr '\n' '|')"
[ "${got}" = "Enable 1|PrevEnable 1|NextEnable 1|" ] || fail "unreadable Voyage page-press calls: ${got}"
grep -q 'launch state unknown (fsrkeypadEnable unreadable (exit 1))' "${R}/verso/verso.log" ||
    fail "didn't log why the page-press launch state is unknown"
absent "${W}/tmp/verso-page-keys"

begin "title bar shrunk below firmware 5.12.4"
fresh
mkdir -p "${R}/verso/bin"
cat >"${R}/verso/bin/verso-titlebar" <<'EOF'
#!/bin/sh
echo "titlebar $*" >>"${VERSO_TEST_DIR}/calls"
# Height: 41, or what a test left in titlebar-height (1 when a bar is still shrunk).
[ "$1" = shrink ] && { cat "${VERSO_TEST_DIR}/titlebar-height" 2>/dev/null || echo 41; }
[ "$1" = restore ] && [ -f "${VERSO_TEST_DIR}/titlebar-restore-fails" ] && exit 1
exit 0
EOF
chmod 755 "${R}/verso/bin/verso-titlebar"
echo "Kindle 5.12.2.2 (2955280010)" >"${W}/prettyversion"
launch
runs_are "0.1.0"
# Shrunk while awesome runs, restored after it runs again.
got="$(grep -E 'titlebar|awesome|appmgrd' "${W}/calls" | tr '\n' '|')"
[ "${got}" = "titlebar shrink|killall -STOP awesome|killall -CONT awesome|lipc-set-prop com.lab126.appmgrd start app://com.lab126.booklet.home|titlebar restore 41|" ] ||
    fail "title bar calls out of order: ${got}"
[ -z "$(ls "${W}/tmp"/verso-titlebar-* 2>/dev/null)" ] || fail "the tool's copy was left in /tmp"
absent "${W}/tmp/verso-title-bar-height"
for fw in 5.12.4 5.13.6; do
    : >"${W}/calls"
    echo "Kindle ${fw} (x)" >"${W}/prettyversion"
    launch
    ! grep -q titlebar "${W}/calls" || fail "title bar changed on ${fw}"
done

begin "title bar still shrunk by a launch that never restored it"
fresh
mkdir -p "${R}/verso/bin"
cat >"${R}/verso/bin/verso-titlebar" <<'EOF'
#!/bin/sh
echo "titlebar $*" >>"${VERSO_TEST_DIR}/calls"
[ "$1" = shrink ] && { cat "${VERSO_TEST_DIR}/titlebar-height" 2>/dev/null || echo 41; }
[ "$1" = restore ] && [ -f "${VERSO_TEST_DIR}/titlebar-restore-fails" ] && exit 1
exit 0
EOF
chmod 755 "${R}/verso/bin/verso-titlebar"
echo "Kindle 5.12.2.2 (2955280010)" >"${W}/prettyversion"
# The restore fails, as when the launcher is killed first: the height stays noted.
: >"${W}/titlebar-restore-fails"
launch
[ "$(cat "${W}/tmp/verso-title-bar-height")" = 41 ] || fail "real height not noted"
# The next launch finds the bar at 1 px and puts back the noted height.
rm -f "${W}/titlebar-restore-fails"
echo 1 >"${W}/titlebar-height"
: >"${W}/calls"
launch
grep -q '^titlebar restore 41$' "${W}/calls" || fail "not restored to the noted height: $(cat "${W}/calls")"
! grep -q '^titlebar restore 1$' "${W}/calls" || fail "restored to the shrunk height"
absent "${W}/tmp/verso-title-bar-height"
# With nothing noted, 1 px isn't a height to restore: leave the bar alone.
: >"${W}/calls"
launch
! grep -q '^titlebar restore' "${W}/calls" || fail "restored an unknown height: $(cat "${W}/calls")"
grep -q "height is unknown" "${R}/verso/verso.log" || fail "unknown height not logged"
absent "${W}/tmp/verso-title-bar-height"

begin "no room in /tmp to save the screen"
fresh
echo 16000 >"${W}/tmp-free"
launch
runs_are "0.1.0"
ui_restored_once
[ "$(cat "${W}/fb")" = abcdefghijklmnopqrstuvwx ] || fail "screen written back: $(cat "${W}/fb")"
grep -q "not saving the screen: 16000 KiB free" "${R}/verso/verso.log" || fail "skipped save not logged"

if [ -f "${SCRIPTLET}" ]; then
    begin "scriptlet headers and SH_Integration handoff"
    fresh
    # readScriptHeader in SH_Integration stops after 6 lines.
    hdr="$(head -n 6 "${SCRIPTLET}")"
    printf '%s\n' "${hdr}" | grep -qx "# Name: Verso" || fail "missing '# Name: Verso' in first 6 lines"
    printf '%s\n' "${hdr}" | grep -qx "# Author: Verso" || fail "missing '# Author: Verso' in first 6 lines"
    printf '%s\n' "${hdr}" | grep -qx "# DontUseFBInk" || fail "missing '# DontUseFBInk' in first 6 lines"
    printf '%s\n' "${hdr}" | grep -q "^# Icon: data:image/png;base64," || fail "missing '# Icon:' data URI in first 6 lines"
    : >"${W}/sh-active"
    launch_scriptlet || fail "Verso.sh exited non-zero"
    usleep 250000 2>/dev/null || sleep 0.25 2>/dev/null || sleep 1
    [ ! -s "${W}/calls" ] || fail "verso.sh paused Kindle UI before SH_Integration unloaded: $(cat "${W}/calls")"
    rm -f "${W}/sh-active"
    wait_scriptlet 1 || fail "scriptlet launch did not finish"
    runs_are "0.1.0"
    ui_restored_once
    absent "${W}/tmp/verso-launcher.lock" "${W}/tmp/verso-launcher.pid"
    [ -z "$(ls "${W}/tmp"/verso-launcher* 2>/dev/null)" ] || fail "leftover launcher tmp files: $(ls "${W}/tmp"/verso-launcher*)"
    grep -q "launched from library (waited [1-9][0-9]* of 50 times for Home)" "${R}/verso/verso.log" ||
        fail "library launch and its wait not logged: $(grep 'launched from' "${R}/verso/verso.log")"
    grep -A1 "launcher: request from library" "${R}/verso/verso.log" | grep -q "launched from library" ||
        fail "library request not logged before the launch: $(grep 'launcher:' "${R}/verso/verso.log")"

    begin "scriptlet repeated launches leave clean state"
    fresh
    for i in 1 2 3; do
        launch_scriptlet || fail "Verso.sh failed on run ${i}"
        wait_scriptlet "${i}" || fail "scriptlet run ${i} did not finish"
    done
    runs_are "0.1.0 0.1.0 0.1.0"
    [ "$(grep -c "launched from library (waited 0 of 50 times for Home)" "${R}/verso/verso.log")" = 3 ] ||
        fail "library launches not logged: $(grep 'launched from' "${R}/verso/verso.log")"
    [ "$(grep -c 'killall -STOP awesome' "${W}/calls")" = 3 ] || fail "expected 3 UI pauses"
    [ "$(grep -c 'appmgrd start' "${W}/calls")" = 3 ] || fail "expected 3 UI restores"
    [ "$(grep -c 'killall -CONT volumd' "${W}/calls")" = 3 ] || fail "expected 3 volumd resumes"
    absent "${W}/tmp/verso-launcher.lock" "${W}/tmp/verso-launcher.pid"
    [ -z "$(ls "${W}/tmp"/verso-launcher* 2>/dev/null)" ] || fail "leftover launcher tmp files: $(ls "${W}/tmp"/verso-launcher*)"
fi

if [ -d "${KPM_DIR}" ]; then
    # Builds an unpacked KPM package folder matching verso-<v>.kpkg layout.
    make_kpm_pkg() {
        pkg="$1"
        ver="$2"
        rm -rf "${pkg}"
        mkdir -p "${pkg}/payload/documents" "${pkg}/payload/extensions/verso" \
            "${pkg}/payload/verso/bin" "${pkg}/payload/verso/data/cre/hyph" \
            "${pkg}/payload/verso/fonts" "${pkg}/payload/verso/update" \
            "${pkg}/payload/verso/wordforms"
        cp "${KPM_DIR}/install.sh" "${KPM_DIR}/launch.sh" "${KPM_DIR}/uninstall.sh" "${pkg}/"
        chmod 755 "${pkg}/install.sh" "${pkg}/launch.sh" "${pkg}/uninstall.sh"
        if [ "${ver}" = 1 ]; then
            make_app 0.1.0 >"${pkg}/payload/verso/verso"
            cp "${W}/launcher-1.sh" "${pkg}/payload/verso/verso.sh"
            printf '#!/bin/sh\n# Name: Verso\n# v1\n' >"${pkg}/payload/documents/Verso.sh"
            echo "config v1" >"${pkg}/payload/extensions/verso/config.xml"
            echo "menu v1" >"${pkg}/payload/extensions/verso/menu.json"
            echo "mdns v1" >"${pkg}/payload/verso/bin/verso-mdns"
            echo "css v1" >"${pkg}/payload/verso/data/cre/epub.css"
            echo "pat v1" >"${pkg}/payload/verso/data/cre/hyph/en.pat"
            echo "literata v1" >"${pkg}/payload/verso/fonts/Literata-Regular.ttf"
            echo "old font v1" >"${pkg}/payload/verso/fonts/Old.ttf"
            echo "ru v1" >"${pkg}/payload/verso/wordforms/ru.vwf"
            echo '{"format":1,"version":"0.1.0","dev":false,"components":[]}' >"${pkg}/payload/verso/installed.json"
        else
            make_app 0.2.0 >"${pkg}/payload/verso/verso"
            cp "${W}/launcher-2.sh" "${pkg}/payload/verso/verso.sh"
            printf '#!/bin/sh\n# Name: Verso\n# v2\n' >"${pkg}/payload/documents/Verso.sh"
            echo "config v2" >"${pkg}/payload/extensions/verso/config.xml"
            echo "menu v2" >"${pkg}/payload/extensions/verso/menu.json"
            echo "mdns v2" >"${pkg}/payload/verso/bin/verso-mdns"
            echo "css v2" >"${pkg}/payload/verso/data/cre/epub.css"
            echo "pat v2" >"${pkg}/payload/verso/data/cre/hyph/en.pat"
            echo "literata v2" >"${pkg}/payload/verso/fonts/Literata-Regular.ttf"
            echo "new font v2" >"${pkg}/payload/verso/fonts/New.ttf"
            echo "ru v2" >"${pkg}/payload/verso/wordforms/ru.vwf"
            echo '{"format":1,"version":"0.2.0","dev":false,"components":[]}' >"${pkg}/payload/verso/installed.json"
        fi
        : >"${pkg}/payload/verso/update/hand-install"
        chmod 755 "${pkg}/payload/verso/verso" "${pkg}/payload/verso/verso.sh" \
            "${pkg}/payload/documents/Verso.sh" "${pkg}/payload/verso/bin/verso-mdns"
        (cd "${pkg}/payload" && find . -type f | sed 's|^\./||' | sort) >"${pkg}/files.txt"
    }

    # kpm_run PKG SCRIPT [ARG]: runs a package hook like KPM does.
    kpm_run() {
        (cd "$1" && VERSO_TEST_DIR="${W}" VERSO_LAUNCHER_BIN="${W}/bin" VERSO_STORAGE_ROOT="${R}" \
            ${SH} "./$2" ${3:+"$3"} >/dev/null 2>&1)
    }

    make_kpm_pkg "${W}/kpm-v1" 1
    make_kpm_pkg "${W}/kpm-v2" 2

    begin "kpm install.sh installs required files and preserves verso/data and verso/ssh"
    rm -rf "${R}" "${W}/tmp" "${W}/runs" "${W}/calls"
    mkdir -p "${R}/verso/data/books" "${R}/verso/ssh" "${R}/verso/fonts" \
        "${R}/documents" "${R}/extensions/other" "${W}/tmp"
    echo "user settings" >"${R}/verso/data/settings.json"
    echo "book state" >"${R}/verso/data/books/b1.json"
    echo "ssh-ed25519 AAAA" >"${R}/verso/ssh/authorized_keys"
    echo "user font" >"${R}/verso/fonts/User.ttf"
    echo "a book" >"${R}/documents/book.epub"
    echo "other ext" >"${R}/extensions/other/menu.json"
    kpm_run "${W}/kpm-v1" install.sh || fail "install.sh exited non-zero"
    present "${R}/verso/verso" "${R}/verso/verso.sh" "${R}/verso/installed.json" \
        "${R}/verso/update/hand-install" "${R}/documents/Verso.sh" \
        "${R}/extensions/verso/config.xml" "${R}/extensions/verso/menu.json" \
        "${R}/verso/bin/verso-mdns" "${R}/verso/data/cre/epub.css" \
        "${R}/verso/fonts/Literata-Regular.ttf" "${R}/verso/fonts/Old.ttf" \
        "${R}/verso/wordforms/ru.vwf"
    [ -x "${R}/verso/verso" ] && [ -x "${R}/verso/verso.sh" ] && [ -x "${R}/documents/Verso.sh" ] ||
        fail "installed executables lost +x bit"
    [ "$(cat "${R}/verso/data/settings.json")" = "user settings" ] || fail "settings.json modified"
    [ "$(cat "${R}/verso/data/books/b1.json")" = "book state" ] || fail "book state modified"
    [ "$(cat "${R}/verso/ssh/authorized_keys")" = "ssh-ed25519 AAAA" ] || fail "ssh keys modified"
    [ "$(cat "${R}/verso/fonts/User.ttf")" = "user font" ] || fail "user font modified"
    [ "$(cat "${R}/documents/book.epub")" = "a book" ] || fail "book modified"
    [ -z "$(find "${R}" -name '*.kpm-tmp')" ] || fail "staging files left: $(find "${R}" -name '*.kpm-tmp')"
    absent "${W}/kpm-v1/payload"

    begin "kpm upgrade replaces app files without touching verso/data or verso/ssh"
    kpm_run "${W}/kpm-v1" uninstall.sh upgrade || fail "uninstall.sh upgrade exited non-zero"
    kpm_run "${W}/kpm-v2" install.sh upgrade || fail "install.sh upgrade exited non-zero"
    present "${R}/verso/verso" "${R}/verso/verso.sh" "${R}/verso/installed.json" \
        "${R}/verso/update/hand-install" "${R}/documents/Verso.sh" \
        "${R}/extensions/verso/menu.json" "${R}/verso/fonts/New.ttf"
    absent "${R}/verso/fonts/Old.ttf"
    grep -q '"0.2.0"' "${R}/verso/installed.json" || fail "installed.json not updated to 0.2.0"
    grep -q '# v2' "${R}/documents/Verso.sh" || fail "Verso.sh not updated to v2"
    [ "$(cat "${R}/verso/data/cre/epub.css")" = "css v2" ] || fail "crengine-data not updated to v2"
    [ "$(cat "${R}/verso/data/settings.json")" = "user settings" ] || fail "settings.json touched by upgrade"
    [ "$(cat "${R}/verso/data/books/b1.json")" = "book state" ] || fail "book state touched by upgrade"
    [ "$(cat "${R}/verso/ssh/authorized_keys")" = "ssh-ed25519 AAAA" ] || fail "ssh keys touched by upgrade"
    [ "$(cat "${R}/verso/fonts/User.ttf")" = "user font" ] || fail "user font touched by upgrade"

    begin "kpm refuses to install or uninstall while Verso runs"
    : >"${W}/verso-running"
    ! kpm_run "${W}/kpm-v1" install.sh upgrade || fail "install.sh ran while Verso runs"
    ! kpm_run "${W}/kpm-v2" uninstall.sh || fail "uninstall.sh ran while Verso runs"
    rm -f "${W}/verso-running"
    grep -q '"0.2.0"' "${R}/verso/installed.json" || fail "installed.json changed while Verso runs"
    present "${R}/verso/verso" "${R}/documents/Verso.sh" "${R}/extensions/verso/menu.json"

    begin "kpm full uninstall removes app, KUAL, scriptlet and what updates added, keeping user data"
    mkdir -p "${R}/documents/Verso.sh.sdr" "${R}/verso/cache" "${R}/verso/update/staged"
    echo "thumb" >"${R}/documents/Verso.sh.sdr/icon.png"
    echo "cache" >"${R}/verso/cache/book.cr3"
    echo "plan" >"${R}/verso/update/staged/plan.txt"
    echo "log" >"${R}/verso/verso.log"
    # Files that updates and Downloads added, which no package lists.
    for f in bin/sftp-server tools/report.sh fonts/serif/Charis.ttf wordforms/de.vwf data/cre/hyph/de.pat \
        dictionaries/wordnet/wordnet.ifo licenses/OFL.txt; do
        mkdir -p "${R}/verso/${f%/*}"
        echo "added by an update" >"${R}/verso/${f}"
    done
    mkdir -p "${R}/verso/sleep" "${R}/verso/reports"
    echo "picture" >"${R}/verso/sleep/cat.png"
    echo "report" >"${R}/verso/reports/report-1.txt"
    kpm_run "${W}/kpm-v2" uninstall.sh || fail "uninstall.sh exited non-zero"
    absent "${R}/verso/verso" "${R}/verso/verso.sh" "${R}/verso/installed.json" \
        "${R}/verso/update" "${R}/verso/cache" "${R}/verso/verso.log" \
        "${R}/verso/bin" "${R}/verso/tools" "${R}/verso/fonts" "${R}/verso/wordforms" \
        "${R}/verso/data/cre" "${R}/verso/dictionaries" "${R}/verso/licenses" \
        "${R}/extensions/verso" "${R}/documents/Verso.sh" "${R}/documents/Verso.sh.sdr"
    present "${W}/kpm-v2/uninstall.sh" "${R}/verso/data/settings.json" "${R}/verso/data/books/b1.json" \
        "${R}/verso/ssh/authorized_keys" "${R}/verso/sleep/cat.png" "${R}/verso/reports/report-1.txt" \
        "${R}/documents/book.epub" "${R}/extensions/other/menu.json"
    [ "$(cat "${R}/verso/data/settings.json")" = "user settings" ] || fail "settings.json damaged on uninstall"
    [ "$(cat "${R}/verso/data/books/b1.json")" = "book state" ] || fail "book state damaged on uninstall"
    [ "$(cat "${R}/verso/ssh/authorized_keys")" = "ssh-ed25519 AAAA" ] || fail "ssh keys damaged on uninstall"

    begin "kpm launch.sh invokes verso.sh cleanly"
    fresh
    # Direct launch (e.g. kpm launch verso from search bar / SSH without SH_Integration).
    (
        cd "${W}/kpm-v1" || exit 1
        VERSO_TEST_DIR="${W}" VERSO_TEST_SCRIPT="${SELF}" VERSO_TEST_SHELL="${SH}" \
            VERSO_STORAGE_ROOT="${R}" VERSO_TMP="${W}/tmp" VERSO_FB="${W}/fb" VERSO_FB_SYSFS="${W}/sysfs" VERSO_LAUNCHER_BIN="${W}/bin" \
            VERSO_UPSTART_DIR="${W}/upstart" VERSO_LAUNCHER_SHELL="${SH}" VERSO_START_TIMEOUT=2 VERSO_REFUSAL_WAIT=0 \
            ${SH} ./launch.sh </dev/null >/dev/null 2>&1
    ) || fail "launch.sh exited non-zero"
    wait_scriptlet 1 || fail "launch.sh did not finish running verso.sh"
    runs_are "0.1.0"
    grep -q "launched from kpm" "${R}/verso/verso.log" || fail "KPM launch not logged"
    grep -q "launcher: request from kpm" "${R}/verso/verso.log" || fail "KPM request not logged"
    ui_restored_once
    # Launch while SH_Integration is active must wait until it unloads.
    : >"${W}/calls"
    : >"${W}/sh-active"
    (
        cd "${W}/kpm-v1" || exit 1
        VERSO_TEST_DIR="${W}" VERSO_TEST_SCRIPT="${SELF}" VERSO_TEST_SHELL="${SH}" \
            VERSO_STORAGE_ROOT="${R}" VERSO_TMP="${W}/tmp" VERSO_FB="${W}/fb" VERSO_FB_SYSFS="${W}/sysfs" VERSO_LAUNCHER_BIN="${W}/bin" \
            VERSO_UPSTART_DIR="${W}/upstart" VERSO_LAUNCHER_SHELL="${SH}" VERSO_START_TIMEOUT=2 VERSO_REFUSAL_WAIT=0 \
            ${SH} ./launch.sh </dev/null >/dev/null 2>&1
    ) || fail "launch.sh (sh-active) exited non-zero"
    usleep 250000 2>/dev/null || sleep 0.25 2>/dev/null || sleep 1
    [ ! -s "${W}/calls" ] || fail "launch.sh paused Kindle UI before SH_Integration unloaded: $(cat "${W}/calls")"
    rm -f "${W}/sh-active"
    wait_scriptlet 2 || fail "launch.sh (sh-active) did not finish"
    runs_are "0.1.0 0.1.0"
    ui_restored_once
    absent "${W}/tmp/verso-launcher.lock" "${W}/tmp/verso-launcher.pid"
    [ -z "$(ls "${W}/tmp"/verso-launcher* 2>/dev/null)" ] || fail "leftover launcher tmp files: $(ls "${W}/tmp"/verso-launcher*)"
    # Missing verso.sh fails cleanly.
    rm -f "${R}/verso/verso.sh"
    if (cd "${W}/kpm-v1" && VERSO_STORAGE_ROOT="${R}" ${SH} ./launch.sh </dev/null >/dev/null 2>&1); then
        fail "launch.sh should fail when verso.sh is missing"
    fi
    rm -rf "${W}/kpm-v1" "${W}/kpm-v2"
fi

begin "a session without an end is noted at the next launch"
fresh
echo powerloss >"${W}/queue-0.1.0"
launch
present "${R}/verso/running"
launch
grep -q "the last session, started 20.*Z, has no end; the Kindle hasn't restarted since" "${R}/verso/verso.log" ||
    fail "a killed launcher isn't noted"
echo powerloss >"${W}/queue-0.1.0"
launch
reboot
launch
grep -q "has no end; the Kindle has restarted since" "${R}/verso/verso.log" || fail "a restart isn't noted"
launch
[ "$(grep -c "has no end" "${R}/verso/verso.log")" = 2 ] || fail "a session that ended was noted too"

begin "crash report on signal exit"
fresh
echo crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
grep -q "launcher: env:" "${R}/verso/verso.log" || fail "launcher env line missing"
grep -q "Verso ended: crash (SIGSEGV, code 139)" "${R}/verso/verso.log" || fail "SIGSEGV not logged by name"
crash_file="$(ls "${R}/verso/reports"/crash-*.txt 2>/dev/null | head -n 1)"
[ -n "${crash_file}" ] || fail "no crash report created on SIGSEGV"
grep -q "Ended: crash (SIGSEGV, code 139)" "${crash_file}" || fail "crash report missing Ended line"
grep -q "== Device identity ==" "${crash_file}" || fail "crash report missing Device identity section"

begin "zero-output signal crash captures filtered dmesg without ld.so probe"
fresh
printf 'unrelated wifi message\nverso[42]: unhandled fault at 0x0\n' >"${W}/fake-dmesg"
echo silent_crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
grep -q "launcher: env:.*host libc:" "${R}/verso/verso.log" || fail "launcher env missing host libc label"
crash_file="$(ls "${R}/verso/reports"/crash-*.txt 2>/dev/null | head -n 1)"
[ -n "${crash_file}" ] || fail "no crash report created on silent SIGSEGV"
grep -q "0B logged" "${crash_file}" || fail "expected 0B logged marker"
grep -q "dmesg (filtered):" "${crash_file}" || fail "filtered dmesg missing"
grep -q "unhandled fault at 0x0" "${crash_file}" || fail "dmesg fault line missing"
! grep -q "unrelated wifi message" "${crash_file}" || fail "unrelated dmesg line leaked"
! grep -qE "ld\.so probe|LD_DEBUG" "${R}/verso/verso.log" "${crash_file}" || fail "ld.so probe ran unexpectedly"
! grep -q "version-probe" "${W}/calls" || fail "verso --version probe was invoked on crash"

begin "crash report on panic exit"
fresh
echo panic >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
grep -q "Verso ended: panic (SIGABRT, code 134)" "${R}/verso/verso.log" || fail "panic not classified"
crash_file="$(ls "${R}/verso/reports"/crash-*.txt 2>/dev/null | head -n 1)"
[ -n "${crash_file}" ] || fail "no crash report created on panic"
grep -q "Ended: panic (SIGABRT, code 134)" "${crash_file}" || fail "panic report missing Ended line"
grep -q "panicked at" "${crash_file}" || fail "panic report missing panic message"

begin "crash report rotation keeps newest 5"
fresh
for i in 1 2 3 4 5 6 7; do
    echo crash >"${W}/queue-0.1.0"
    launch
done
n_reports="$(ls "${R}/verso/reports"/crash-*.txt 2>/dev/null | wc -l | tr -d ' ')"
[ "${n_reports}" = 5 ] || fail "expected 5 crash reports after 7 crashes, got ${n_reports}"

begin "unsupported screen: problem report, then the Kindle UI"
fresh
echo unsupported >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
grep -q "Verso ended: unsupported (code 88)" "${R}/verso/verso.log" || fail "unsupported exit not logged"
report_file="$(ls "${R}/verso/reports"/report-*.txt 2>/dev/null | head -n 1)"
[ -n "${report_file}" ] || fail "no problem report written"
grep -q "isn't supported yet: 32 bpp" "${report_file}" || fail "report lacks Verso's reason"
[ -z "$(ls "${R}/verso/reports"/crash-*.txt 2>/dev/null)" ] || fail "unsupported exit counted as a crash"

begin "Wi-Fi transfer left on"
fresh
# Port 80 opened twice (a rule piled up), also the way older Kindles take it
# (-m state), and SSH's port 22, which stays.
open80="INPUT -p tcp --dport 80 -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT"
printf '%s\n' "${open80}" "OUTPUT -p tcp --sport 80 -m conntrack --ctstate ESTABLISHED -j ACCEPT" "${open80}" \
    "INPUT -p tcp --dport 80 -m state --state NEW,ESTABLISHED -j ACCEPT" \
    "OUTPUT -p tcp --sport 80 -m state --state ESTABLISHED -j ACCEPT" \
    "INPUT -p tcp --dport 22 -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT" \
    "INPUT -p udp --dport 8134 -j ACCEPT" >"${W}/rules"
: >"${W}/tmp/verso-transfer-firewall"
# A calibre search's UDP port, left open the same way.
: >"${W}/tmp/verso-calibre-firewall"
echo crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
absent "${W}/tmp/verso-transfer-firewall"
absent "${W}/tmp/verso-calibre-firewall"
! grep -q 'preventScreenSaver' "${W}/calls" || fail "touched keep-awake"
[ "$(cat "${W}/rules")" = "INPUT -p tcp --dport 22 -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT" ] ||
    fail "firewall rules left: $(cat "${W}/rules")"

begin "Amazon's auto brightness: paused while Verso runs, back on after a crash"
fresh
echo 1 >"${W}/prop-flAuto"
echo crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
absent "${W}/tmp/verso-auto-light"
[ "$(grep flAuto "${W}/calls" | tr '\n' '|')" = \
    "lipc-set-prop com.lab126.powerd flAuto 0|lipc-set-prop com.lab126.powerd flAuto 1|" ] ||
    fail "flAuto not paused and restored: $(cat "${W}/calls")"

begin "Amazon's auto brightness: off or missing, untouched"
fresh
echo 0 >"${W}/prop-flAuto"
launch
runs_are "0.1.0"
! grep -q flAuto "${W}/calls" || fail "flAuto touched: $(cat "${W}/calls")"

begin "Amazon's auto brightness: off at launch, back off after Verso's Auto turned it on"
fresh
printf '0\n1\n' >"${W}/prop-flAuto"
launch
runs_are "0.1.0"
absent "${W}/tmp/verso-auto-light"
[ "$(grep flAuto "${W}/calls" | tr '\n' '|')" = "lipc-set-prop com.lab126.powerd flAuto 0|" ] ||
    fail "flAuto not turned back off: $(cat "${W}/calls")"

# A killed launch left Verso's own flAuto and its marker: the marker wins.
# An empty one, from a launcher up to 0.6.1, means on.
begin "Amazon's auto brightness: a killed launcher's marker still has the launch state"
for case in "0:1:0 0" ":0:1" "1:1:0 1"; do
    marker="${case%%:*}" rest="${case#*:}"
    fresh
    echo "${rest%%:*}" >"${W}/prop-flAuto"
    printf '%s' "${marker}" >"${W}/tmp/verso-auto-light"
    launch
    runs_are "0.1.0"
    absent "${W}/tmp/verso-auto-light"
    got="$(sed -n 's/^lipc-set-prop com.lab126.powerd flAuto //p' "${W}/calls" | tr '\n' ' ')"
    [ "${got% }" = "${rest#*:}" ] || fail "marker '${marker}': flAuto set to '${got}', not '${rest#*:}'"
done

begin "Automatic Wi-Fi: a crash restores the launch state"
fresh
echo "1 1" >"${W}/wifi-launch-state"
echo crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
absent "${W}/tmp/verso-wifi-restore"
[ "$(grep -E 'wirelessEnable|wifid' "${W}/calls" | tr '\n' '|')" = \
    "lipc-set-prop -i com.lab126.cmd wirelessEnable 1|lipc-set-prop -i com.lab126.wifid enable 1|" ] ||
    fail "Wi-Fi not restored in order: $(cat "${W}/calls")"
grep -q "restored Wi-Fi to its launch state" "${R}/verso/verso.log" || fail "restore not logged"

begin "Automatic Wi-Fi: going back to airplane mode keeps Bluetooth on"
fresh
echo "0 0" >"${W}/wifi-launch-state"
echo 1 >"${W}/prop-wirelessEnable"
# On before the switch, still on just after it, then taken down.
printf '1\n1\n0\n' >"${W}/prop-BTstate"
launch
runs_are "0.1.0"
[ "$(grep -E 'wirelessEnable|wifid|BTenable' "${W}/calls" | tr '\n' '|')" = \
    "lipc-set-prop -i com.lab126.wifid enable 0|lipc-set-prop -i com.lab126.cmd wirelessEnable 0|lipc-set-prop com.lab126.btfd BTenable 1:1|" ] ||
    fail "Bluetooth not brought back: $(cat "${W}/calls")"
[ "$(cat "${W}/prop-BTstate")" = 0 ] || fail "didn't wait for Bluetooth to go down"

begin "Automatic Wi-Fi: a running SSH server keeps Wi-Fi on"
fresh
echo "0 0" >"${W}/wifi-launch-state"
: >"${W}/ssh-running"
launch
runs_are "0.1.0"
absent "${W}/tmp/verso-wifi-restore"
! grep -qE 'wirelessEnable|wifid' "${W}/calls" || fail "Wi-Fi switched: $(cat "${W}/calls")"
grep -q "an SSH server is running; leaving Wi-Fi" "${R}/verso/verso.log" || fail "kept Wi-Fi not logged"

begin "Automatic Wi-Fi: with SSH running, Wi-Fi is still turned back on"
fresh
echo "1 1" >"${W}/wifi-launch-state"
: >"${W}/ssh-running"
launch
runs_are "0.1.0"
grep -q "restored Wi-Fi to its launch state" "${R}/verso/verso.log" || fail "not restored"

begin "Automatic Wi-Fi: no marker, no change"
fresh
launch
runs_are "0.1.0"
! grep -qE 'wirelessEnable|wifid' "${W}/calls" || fail "Wi-Fi switched: $(cat "${W}/calls")"

begin "Automatic Wi-Fi: a killed launcher's marker is restored before Verso runs"
fresh
echo "0 1" >"${W}/tmp/verso-wifi-restore"
launch
runs_are "0.1.0"
[ "$(grep -E 'wirelessEnable|wifid' "${W}/calls" | tr '\n' '|')" = \
    "lipc-set-prop -i com.lab126.wifid enable 1|lipc-set-prop -i com.lab126.cmd wirelessEnable 0|" ] ||
    fail "Wi-Fi not restored in order: $(cat "${W}/calls")"
restored="$(grep -n 'restored Wi-Fi' "${R}/verso/verso.log" | head -n 1 | cut -d: -f1)"
started="$(grep -n 'starting Verso' "${R}/verso/verso.log" | head -n 1 | cut -d: -f1)"
[ -n "${restored}" ] && [ "${restored}" -lt "${started}" ] || fail "not restored before Verso started"

begin "driver night mode left on"
fresh
echo 1 >"${W}/tmp/verso-fb-grayscale"
echo crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
absent "${W}/tmp/verso-fb-grayscale"
grep -q '^restore-fb-grayscale 1$' "${W}/calls" || fail "grayscale not restored: $(cat "${W}/calls")"
restore_line="$(grep -n '^restore-fb-grayscale 1$' "${W}/calls" | head -n 1 | cut -d: -f1)"
cont_line="$(grep -n '^killall -CONT awesome$' "${W}/calls" | head -n 1 | cut -d: -f1)"
[ "${restore_line}" -lt "${cont_line}" ] || fail "grayscale restored after awesome resumed"

begin "framebuffer rotation left turned"
fresh
echo 0 >"${W}/tmp/verso-fb-rotate"
echo crash >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
ui_restored_once
absent "${W}/tmp/verso-fb-rotate"
grep -q '^restore-fb-rotate 0$' "${W}/calls" || fail "rotation not restored: $(cat "${W}/calls")"
restore_line="$(grep -n '^restore-fb-rotate 0$' "${W}/calls" | head -n 1 | cut -d: -f1)"
cont_line="$(grep -n '^killall -CONT awesome$' "${W}/calls" | head -n 1 | cut -d: -f1)"
[ "${restore_line}" -lt "${cont_line}" ] || fail "rotation restored after awesome resumed"

begin "update"
fresh
echo stage >"${W}/queue-0.1.0"
launch
runs_are "0.1.0 0.2.0"
installed_is 2
previous_is_v1
no_update_state
absent "${U}/rollback.json"
ui_restored_once
grep -q "installed Verso 0.2.0" "${R}/verso/verso.log" || fail "no 'installed' line in the log"
grep -q "launcher version 2" "${R}/verso/verso.log" && fail "the new launcher ran in the same session"
# The next start runs the new launcher, and nothing more is installed.
: >"${W}/runs"
launch
runs_are "0.2.0"
grep -q "launcher version 2" "${R}/verso/verso.log" || fail "the new launcher didn't take over"
installed_is 2
previous_is_v1

begin "staged update left over"
fresh
stage_v2
launch
runs_are "0.2.0"
installed_is 2
no_update_state

begin "a staged update with a file missing isn't installed"
# A power loss after staging lost a file whose folder wasn't synced.
fresh
stage_v2
rm "${U}/staged/crengine-data/hyph"
launch
runs_are "0.1.0"
installed_is 1
no_update_state
absent "${U}/previous"
grep -q "the staged update is missing" "${R}/verso/verso.log" || fail "no 'missing' line in the log"

begin "an update that can't go on trial is undone"
fresh
echo stage >"${W}/queue-0.1.0"
mkdir -p "${U}/trial.tmp" # writing the trial fails
launch
runs_are "0.1.0 0.1.0"
installed_is 1
no_update_state
absent "${U}/previous" "${U}/trial.tmp"
rollback_says '"reason":"install"' '"from":"0.2.0"'

begin "stale launcher lock and PID file"
# A killed launcher's PID, now some other process's, and a recovery folder
# left by a launcher killed while it cleaned up.
fresh
sleep 30 &
other=$!
echo "${other}" >"${W}/tmp/verso-launcher.lock"
echo "${other}" >"${W}/tmp/verso-launcher.pid"
mkdir "${W}/tmp/verso-launcher.lock.recovery"
touch -t 202001010000 "${W}/tmp/verso-launcher.lock.recovery"
launch
kill "${other}" 2>/dev/null
wait "${other}" 2>/dev/null
runs_are "0.1.0"
absent "${W}/tmp/verso-launcher.lock" "${W}/tmp/verso-launcher.lock.recovery" "${W}/tmp/verso-launcher.pid"

begin "crash before the marker"
fresh
echo stage >"${W}/queue-0.1.0"
echo crash >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
no_update_state
absent "${U}/previous"
rollback_says '"from":"0.2.0"' '"to":"0.1.0"' '"reason":"exit"' '"status":139' 'fake Verso 0.2.0 running'
ui_restored_once

begin "rollback removes first-time scriptlet addition"
fresh
rm -f "${R}/documents/Verso.sh"
echo stage >"${W}/queue-0.1.0"
echo crash >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
absent "${R}/documents/Verso.sh" "${U}/previous"
no_update_state
rollback_says '"from":"0.2.0"' '"to":"0.1.0"' '"reason":"exit"'
[ "$(cat "${R}/verso/installed.json")" = "installed 0.1.0" ] || fail "installed.json wasn't restored"
present "${R}/documents/book.epub"

begin "panic"
fresh
echo stage >"${W}/queue-0.1.0"
echo panic >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
rollback_says '"status":134' "panicked at crates/verso/src/main.rs:12:5:" '\"None\" value \\ here'

begin "error exit"
fresh
echo stage >"${W}/queue-0.1.0"
echo fail >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
rollback_says '"status":3' 'opening the framebuffer'

begin "hang"
fresh
echo stage >"${W}/queue-0.1.0"
echo hang >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
no_update_state
rollback_says '"reason":"hang"'
ui_restored_once

begin "power loss twice on trial"
fresh
echo stage >"${W}/queue-0.1.0"
echo powerloss >"${W}/default-0.2.0"
launch
reboot
[ "$(cat "${U}/trial" 2>/dev/null)" = 1 ] || fail "first attempt not counted"
launch
reboot
[ "$(cat "${U}/trial" 2>/dev/null)" = 2 ] || fail "second attempt not counted"
launch
runs_are "0.1.0 0.2.0 0.2.0 0.1.0"
installed_is 1
no_update_state
rollback_says '"reason":"interrupted"' '"from":"0.2.0"'

begin "power loss once on trial"
fresh
echo stage >"${W}/queue-0.1.0"
echo powerloss >"${W}/queue-0.2.0"
launch
reboot
launch
runs_are "0.1.0 0.2.0 0.2.0"
installed_is 2
no_update_state
previous_is_v1

begin "go back"
fresh
echo stage >"${W}/queue-0.1.0"
echo goback >"${W}/queue-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
no_update_state
absent "${U}/previous"
rollback_says '"reason":"requested"' '"from":"0.2.0"' '"to":"0.1.0"'
ui_restored_once
# Nothing left to go back to: Verso exits and the Kindle UI comes back.
: >"${W}/runs"
: >"${W}/calls"
echo goback >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
installed_is 1
ui_restored_once

begin "restart to apply"
fresh
printf 'restart\nrestart\n' >"${W}/queue-0.1.0"
launch
runs_are "0.1.0 0.1.0 0.1.0"
installed_is 1
no_update_state
ui_restored_once
[ "$(tr '\n' ' ' <"${W}/protocol")" = "4 4 " ] || fail "protocol told: $(cat "${W}/protocol")"
grep -q "restarting Verso" "${R}/verso/verso.log" || fail "no 'restarting' line in the log"

begin "passcode: the Kindle's PIN dialog, then Verso again"
fresh
for _ in 1 2 3 4 5 6 7 8; do echo passcode; done >"${W}/queue-0.1.0"
echo 1 >"${W}/tmp/verso-fb-rotate"
: >"${W}/wait-services"
launch
# The PIN dialogs start no job: each is stopped once and started at the end.
services_once kfxreader todo archive scanner statusbar
home_line="$(grep -n 'appmgrd start' "${W}/calls" | head -n 1 | cut -d: -f1)"
start_line="$(grep -n '^start ' "${W}/calls" | head -n 1 | cut -d: -f1)"
[ "${start_line}" -gt "${home_line}" ] || fail "a job started before the final restore"
# Not counted as restarts: an unlock each.
runs_are "0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0"
[ "$(grep -c 'appmgrd start' "${W}/calls")" = 1 ] || fail "Home started on a passcode handover"
[ "$(grep -c 'killall -STOP awesome' "${W}/calls")" = 9 ] || fail "the Kindle UI wasn't paused again after each unlock"
[ "$(grep -c 'killall -CONT awesome' "${W}/calls")" = 9 ] || fail "the Kindle UI didn't draw for each PIN dialog"
[ "$(grep -c 'disableEnablePillow enable' "${W}/calls")" = 9 ] || fail "pillow wasn't enabled for each PIN dialog"
grep -q '^restore-fb-rotate 1$' "${W}/calls" || fail "the PIN dialog came up on a turned framebuffer"
wait_line="$(grep -n '^lipc-wait-event' "${W}/calls" | head -n 1 | cut -d: -f1)"
cont_line="$(grep -n '^killall -CONT awesome$' "${W}/calls" | head -n 1 | cut -d: -f1)"
[ "${wait_line}" -lt "${cont_line}" ] || fail "listened for the unlock only after the PIN dialog could show"
grep -q "passcode: unlocked; starting Verso again" "${R}/verso/verso.log" || fail "no unlock line in the log"
grep -q "Verso ended: bye (code 89)" "${R}/verso/verso.log" || fail "a passcode exit not logged as bye"
[ "$(cat "${W}/fb")" = abcdefghijkl ] || fail "screen not restored as saved: $(cat "${W}/fb")"
absent "${W}/tmp/verso-reopen"

begin "passcode: no unlock, the Kindle UI stays"
fresh
echo passcode >"${W}/queue-0.1.0"
: >"${W}/no-unlock"
launch
runs_are "0.1.0"
ui_restored_once
grep -q "lost track of the unlock (code 255)" "${R}/verso/verso.log" || fail "no line about the missing unlock"
absent "${W}/tmp/verso-reopen"

begin "passcode: unlock on a Kindle without the statusbar job or JunoStatusBarDriver"
fresh
echo passcode >"${W}/queue-0.1.0"
no_status_bar
launch
[ "$(grep -c 'killall -STOP JunoStatusBarDriver' "${W}/calls")" = 2 ] || fail "the status bar process wasn't paused for each start"
! grep -q ' statusbar$' "${W}/calls" || fail "a statusbar job that doesn't exist was asked about"
runs_are "0.1.0 0.1.0"
[ "$(grep -c 'appmgrd start' "${W}/calls")" = 1 ] || fail "Home started on a passcode handover"
[ "$(grep -c 'killall -STOP awesome' "${W}/calls")" = 2 ] || fail "the Kindle UI wasn't paused again after unlock"
[ "$(grep -c 'killall -CONT awesome' "${W}/calls")" = 2 ] || fail "the Kindle UI didn't draw for the PIN dialog"
grep -q 'killall -CONT volumd' "${W}/calls" || fail "volumd wasn't resumed"
grep -q "passcode: unlocked; starting Verso again" "${R}/verso/verso.log" || fail "no unlock line without status bar"

begin "passcode: SIGTERM while waiting for unlock cleans up"
fresh
echo passcode >"${W}/queue-0.1.0"
: >"${W}/block-unlock"
: >"${W}/tmp/verso-reopen"
launch &
launch_pid=$!
i=0
while [ ! -f "${W}/waiting" ] && [ "${i}" -lt 50 ]; do
    usleep 100000 2>/dev/null || sleep 0.1 2>/dev/null || sleep 1
    i=$((i + 1))
done
[ -f "${W}/waiting" ] || fail "never reached lipc-wait-event"
term_pid="$(cat "${W}/tmp/verso-launcher.pid" 2>/dev/null)"
[ -n "${term_pid}" ] || fail "no launcher pid while waiting"
kill -TERM "${term_pid}"
wait "${launch_pid}" 2>/dev/null || true
absent "${W}/tmp/verso-reopen" "${W}/tmp/verso-launcher.pid" "${W}/tmp/verso-launcher.lock"
ui_restored_once

begin "Amazon's services stopped while Verso runs"
fresh
set_job webreader stop/waiting
set_job archive start/pre-start
: >"${W}/wait-services"
launch
runs_are "0.1.0"
ui_restored_once
services_once kfxreader todo scanner statusbar
# A job that was off, one starting, and one off the list are never touched.
! grep -qE '^(stop|start) .*(webreader|archive)$' "${W}/calls" || fail "touched a job that wasn't running"
! grep -q 'otav3' "${W}/calls" || fail "asked about a job off the list"
! grep -q 'JunoStatusBarDriver' "${W}/calls" || fail "paused the status bar's process as well as its job"
cp "${W}/jobs" "${W}/jobs.got"
jobs_running
set_job webreader stop/waiting
set_job archive start/pre-start
cmp -s "${W}/jobs" "${W}/jobs.got" || fail "jobs not as they were: $(tr '\n' ';' <"${W}/jobs.got")"
logged "stopped Amazon's services: kfxreader todo scanner"
logged "started Amazon's services again: kfxreader scanner todo"
logged "left Amazon's archive alone: archive start/pre-start, process 1234"
absent "${W}/tmp/verso-services-stopped" "${W}/tmp/verso-statusbar-stopped"
# The status bar after awesome resumes; the others before volumd resumes.
awesome_line="$(grep -n 'killall -CONT awesome' "${W}/calls" | cut -d: -f1)"
bar_line="$(grep -n '^start -n statusbar$' "${W}/calls" | cut -d: -f1)"
last_start="$(grep -n '^start ' "${W}/calls" | tail -n 1 | cut -d: -f1)"
volumd_line="$(grep -n 'killall -CONT volumd' "${W}/calls" | cut -d: -f1)"
[ "${bar_line}" -gt "${awesome_line}" ] || fail "the status bar started before awesome resumed"
[ "${last_start}" -lt "${volumd_line}" ] || fail "a job started after volumd resumed"

begin "Amazon's services: the status bar still starting is stopped all the same"
for state in start/pre-start start/post-start; do
    fresh
    set_job statusbar "${state}"
    launch
    runs_are "0.1.0"
    services_once statusbar
    not_called 'JunoStatusBarDriver'
    absent "${W}/tmp/verso-statusbar-stopped"
done

begin "Amazon's services: none stopped once Verso has quit"
fresh
: >"${W}/wait-services"
: >"${W}/verso-gone"
launch
runs_are "0.1.0"
ui_restored_once
[ "$(grep '^stop ' "${W}/calls")" = "stop -n statusbar" ] || fail "stopped a job after Verso quit: $(grep '^stop ' "${W}/calls" | tr '\n' ';')"
logged "not stopping Amazon's services: Verso has exited"
absent "${W}/tmp/verso-services-stopped"

begin "Amazon's services: a killed launcher's marker"
fresh
printf 'todo
notajob
todo
' >"${W}/tmp/verso-services-stopped"
: >"${W}/tmp/verso-statusbar-stopped"
set_job todo stop/waiting
set_job statusbar stop/waiting
launch
runs_are "0.1.0"
[ "$(grep -c '^start -n todo$' "${W}/calls")" = 1 ] || fail "todo wasn't started once"
[ "$(grep -c '^start -n statusbar$' "${W}/calls")" = 1 ] || fail "statusbar wasn't started once"
! grep -q 'notajob' "${W}/calls" || fail "started a job off the list"
! grep -q 'JunoStatusBarDriver' "${W}/calls" || fail "paused the status bar's process while its job was stopped"
logged "not starting notajob"
absent "${W}/tmp/verso-services-stopped" "${W}/tmp/verso-statusbar-stopped"

begin "Amazon's services: the Kindle Store with Stop the Kindle Store on"
# On explicitly, by default (key missing), and with no settings file.
for s in '{"font_size":20,"stop_kindle_store":true}' '{"font_size":20}' none; do
    fresh
    if [ "${s}" != none ]; then
        mkdir -p "${R}/verso/data"
        echo "${s}" >"${R}/verso/data/settings.json"
    fi
    touch -t 200001010000 "${W}/tmp/stored_begin_time"
    : >"${W}/wait-services"
    launch
    runs_are "0.1.0"
    services_once webreader kfxreader todo archive scanner statusbar stored
    logged "stopped Amazon's services: webreader kfxreader todo archive scanner stored"
    absent "${W}/tmp/verso-services-stopped"
done
# A store started under 10 s ago, or with no begin time, is left running:
# its respawn count must stay at zero.
for began in now none; do
    fresh
    mkdir -p "${R}/verso/data"
    printf '{\n  "stop_kindle_store": true\n}\n' >"${R}/verso/data/settings.json"
    [ "${began}" = none ] || : >"${W}/tmp/stored_begin_time"
    : >"${W}/wait-services"
    launch
    not_called '^stop -n stored$'
    if [ "${began}" = none ]; then
        logged "left Amazon's stored running: it started at an unknown time"
    else
        logged "left Amazon's stored running: it started less than 10 s ago"
    fi
done
# With the setting off, in either spacing Verso might write, it's never touched.
for s in '{"stop_kindle_store":false}' '{\n  "stop_kindle_store": false\n}'; do
    fresh
    mkdir -p "${R}/verso/data"
    printf "${s}\n" >"${R}/verso/data/settings.json"
    touch -t 200001010000 "${W}/tmp/stored_begin_time"
    : >"${W}/wait-services"
    launch
    not_called 'stored'
done
# A launch with the setting on was killed: the next one starts the store again
# though the setting is off now.
fresh
mkdir -p "${R}/verso/data"
echo '{"stop_kindle_store":false}' >"${R}/verso/data/settings.json"
echo stored >"${W}/tmp/verso-services-stopped"
set_job stored stop/waiting
launch
[ "$(grep -c '^start -n stored$' "${W}/calls")" = 1 ] || fail "stored wasn't started once"
absent "${W}/tmp/verso-services-stopped"

begin "Amazon's services: a stop that never returns"
fresh
: >"${W}/hang-stop-kfxreader"
: >"${W}/wait-services"
launch
runs_are "0.1.0"
ui_restored_once
present "${W}/stop-hung"
called '^stop -n kfxreader$'
absent "${W}/tmp/verso-services-stopped"
rm -f "${W}/hang-stop-kfxreader"

begin "Amazon's services: a start that fails"
fresh
: >"${W}/fail-start-kfxreader"
: >"${W}/wait-services"
launch
runs_are "0.1.0"
ui_restored_once
logged "couldn't start Amazon's kfxreader again"
called '^start -n scanner$'
called '^start -n todo$'
absent "${W}/tmp/verso-services-stopped"

begin "Amazon's services: once per launch through an install, a go back and a restart"
fresh
: >"${W}/wait-services"
echo stage >"${W}/queue-0.1.0"
printf 'restart\ngoback\n' >"${W}/queue-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.2.0 0.1.0"
installed_is 1
services_once kfxreader todo archive scanner statusbar

begin "a refused second launch"
fresh
: >"${W}/verso-running"
launch
runs_are ""
[ ! -s "${W}/calls" ] || fail "a refused launch called: $(tr '\n' ';' <"${W}/calls")"
grep -q "Verso is already running" "${R}/verso/verso.log" || fail "the refusal isn't logged"

begin "restart doesn't loop"
fresh
echo restart >"${W}/default-0.1.0"
launch
runs_are "0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0 0.1.0"
installed_is 1
ui_restored_once

begin "restart after an update"
fresh
echo stage >"${W}/queue-0.1.0"
echo restart >"${W}/queue-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.2.0"
installed_is 2
no_update_state
previous_is_v1
absent "${U}/rollback.json"
ui_restored_once

# Version 1's files apart from installed.json and the given paths.
others_are_v1() {
    snapshot "${R}" | grep -v -e ' ./verso/installed.json$' "$@" >"${W}/got.snap"
    grep -v -e ' ./verso/installed.json$' "$@" "${W}/expect-1.snap" >"${W}/want.snap"
    cmp -s "${W}/want.snap" "${W}/got.snap" || {
        fail "other files changed:"
        diff "${W}/want.snap" "${W}/got.snap" | sed 's/^/    /' | head -n 20
    }
}

begin "module install keeps the version"
fresh
echo stage-module >"${W}/queue-0.1.0"
launch
runs_are "0.1.0 0.1.0"
no_update_state
absent "${U}/rollback.json"
[ "$(cat "${R}/verso/fonts/serif/S.ttf" 2>/dev/null)" = S1 ] || fail "the module's file isn't installed"
[ "$(cat "${R}/verso/installed.json")" = "installed 0.1.0 with serif" ] || fail "installed.json wasn't switched"
others_are_v1 -e ' ./verso/fonts/serif/S.ttf$'
grep -q "installed Verso 0.1.0" "${R}/verso/verso.log" || fail "no 'installed' line in the log"
ui_restored_once

begin "module removal keeps the version"
fresh
echo stage-removal >"${W}/queue-0.1.0"
launch
runs_are "0.1.0 0.1.0"
no_update_state
absent "${U}/rollback.json" "${R}/verso/fonts/B.ttf"
[ "$(cat "${U}/previous/files/verso/fonts/B.ttf" 2>/dev/null)" = B1 ] || fail "the removed file isn't kept in previous/"
[ "$(cat "${R}/verso/installed.json")" = "installed 0.1.0 without B" ] || fail "installed.json wasn't switched"
others_are_v1 -e ' ./verso/fonts/B.ttf$'

for kind in module removal; do
    begin "a ${kind} that doesn't start is undone"
    fresh
    printf 'stage-%s\ncrash\n' "${kind}" >"${W}/queue-0.1.0"
    launch
    runs_are "0.1.0 0.1.0 0.1.0"
    installed_is 1
    no_update_state
    absent "${U}/previous"
    rollback_says '"from":"0.1.0"' '"to":"0.1.0"' '"reason":"exit"' '"status":139'
    ui_restored_once
done

begin "update code with nothing staged"
fresh
echo update >"${W}/queue-0.1.0"
launch
runs_are "0.1.0"
installed_is 1
ui_restored_once

begin "unreadable plan"
fresh
stage_v2
printf 'verso-plan\t9\n' >"${U}/staged/plan.txt"
launch
runs_are "0.1.0"
installed_is 1
absent "${U}/staged"

begin "hand install clears old update state, but keeps the kept releases and the file record"
fresh
stage_v2
mkdir -p "${U}/release/0.2.0"
echo manifest >"${U}/release/0.2.0/latest.json"
echo '{"format":1}' >"${U}/from-files.json"
mkdir -p "${U}/previous" "${U}/download"
printf 'verso-plan\t1\nversion\t0.1.0\nfrom\t0.0.9\n' >"${U}/previous/plan.txt"
printf '2\n' >"${U}/trial"
printf '{"format":1,"from":"0.2.0","to":"0.1.0","reason":"hang","status":null,"time":0,"log":[]}\n' >"${U}/rollback.json"
: >"${U}/journal-install"
: >"${U}/hand-install"
launch
runs_are "0.1.0"
installed_is 1
no_update_state
absent "${U}/previous" "${U}/download" "${U}/rollback.json" "${U}/hand-install"
present "${U}/release/0.2.0/latest.json" "${U}/from-files.json"
ui_restored_once

if [ "$(id -u)" != 0 ]; then
    begin "install fails halfway"
    fresh
    echo stage >"${W}/queue-0.1.0"
    chmod 555 "${R}/extensions/verso"
    launch
    chmod 755 "${R}/extensions/verso"
    runs_are "0.1.0 0.1.0"
    installed_is 1
    no_update_state
    absent "${U}/previous"
    rollback_says '"reason":"install"' '"from":"0.2.0"'

    begin "install fails before replacing directory with file"
    fresh
    echo stage >"${W}/queue-0.1.0"
    chmod 555 "${R}/verso/cre"
    launch
    chmod 755 "${R}/verso/cre"
    runs_are "0.1.0 0.1.0"
    installed_is 1
    no_update_state
    absent "${U}/previous"
    rollback_says '"reason":"install"' '"from":"0.2.0"'

    begin "going back fails: Verso doesn't start until it can"
    fresh
    echo stage >"${W}/queue-0.1.0"
    launch
    installed_is 2
    : >"${W}/runs"
    : >"${W}/calls"
    : >"${U}/journal-rollback" # going back was under way
    chmod 555 "${R}/extensions/verso"
    launch
    runs_are ""
    present "${U}/journal-rollback"
    grep -q "^eips_v2 text --scale 5 -x 60 -y 160 Verso could not finish$" "${W}/calls" || fail "the screen didn't say why"
    ls "${R}/verso/reports/"*report* >/dev/null 2>&1 || fail "no problem report"
    ui_restored_once
    chmod 755 "${R}/extensions/verso"
    : >"${W}/calls"
    launch
    runs_are "0.1.0"
    installed_is 1
    no_update_state
    absent "${U}/previous"
    grep -q "^eips" "${W}/calls" && fail "the message came up again"
else
    echo "    (skipping permission failure cases: root ignores folder permissions)"
fi

begin "fscrypt EPERM across documents/: update, crash rollback and go back"
# Kernel 4.9 rejects rename(2) across encrypted documents/ and unencrypted verso/ with EPERM.
fresh
: >"${W}/deny-docs-rename"
echo stage >"${W}/queue-0.1.0"
launch
runs_are "0.1.0 0.2.0"
installed_is 2
previous_is_v1
no_update_state
! grep -q "Operation not permitted" "${R}/verso/verso.log" || fail "cross-docs rename failed on update"
absent "${R}/documents/.Verso.sh.tmp"

fresh
: >"${W}/deny-docs-rename"
echo stage >"${W}/queue-0.1.0"
echo crash >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
no_update_state
absent "${U}/previous" "${R}/documents/.Verso.sh.tmp"
! grep -q "Operation not permitted" "${R}/verso/verso.log" || fail "cross-docs rename failed on crash rollback"

fresh
: >"${W}/deny-docs-rename"
echo stage >"${W}/queue-0.1.0"
echo goback >"${W}/queue-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
installed_is 1
no_update_state
absent "${U}/previous" "${R}/documents/.Verso.sh.tmp"
! grep -q "Operation not permitted" "${R}/verso/verso.log" || fail "cross-docs rename failed on go back"

fresh
: >"${W}/deny-docs-rename"
rm -f "${R}/documents/Verso.sh"
echo stage >"${W}/queue-0.1.0"
echo crash >"${W}/default-0.2.0"
launch
runs_are "0.1.0 0.2.0 0.1.0"
absent "${R}/documents/Verso.sh" "${R}/documents/.Verso.sh.tmp" "${U}/previous"
no_update_state
! grep -q "Operation not permitted" "${R}/verso/verso.log" || fail "cross-docs rename failed on first-time scriptlet rollback"

# Power loss before every step of a job, then a normal start: the job is
# finished (or undone) and nothing is lost.
sweep_step() {
    name="$1"
    setup="$2"
    verify="$3"
    n="$4"
    total="$5"
    begin "power loss: ${name}, before step ${n} of ${total}"
    fresh
    ${setup}
    COUNT_STEPS=1 launch "${n}"
    # KUAL and the library scriptlet can always start the launcher, which finishes the job.
    present "${R}/verso/verso.sh" "${R}/extensions/verso/menu.json" "${R}/documents/Verso.sh"
    reboot
    launch
    ${verify}
}

sweep() {
    name="$1"
    setup="$2"
    verify="$3"
    case "${name}" in *"${SWEEP:-}"*) ;; *) return ;; esac
    fresh
    ${setup}
    COUNT_STEPS=1 launch
    total="$(cat "${W}/steps")"
    if [ "${total:-0}" -lt 5 ]; then
        begin "power loss: ${name}"
        fail "only ${total:-0} launcher steps were counted; can this shell's mv be wrapped?"
        return
    fi
    if [ "${JOBS}" -le 1 ]; then
        n="${STEP_FROM:-1}"
        while [ "${n}" -le "$((total + 1))" ]; do
            sweep_step "${name}" "${setup}" "${verify}" "${n}" "${total}"
            n=$((n + STEP_EVERY))
        done
    else
        w_parent="${W}"
        pids=""
        j=0
        while [ "${j}" -lt "${JOBS}" ]; do
            (
                W="${w_parent}/w-${j}"
                R="${W}/root"
                U="${R}/verso/update"
                mkdir -p "${W}"
                cp "${w_parent}/launcher-1.sh" "${w_parent}/launcher-2.sh" \
                    "${w_parent}/expect-1.snap" "${w_parent}/expect-2.snap" \
                    "${w_parent}/expect-prev.snap" "${W}/"
                make_bin
                CASES=0
                FAILED=0
                n=$((1 + j * STEP_EVERY))
                stride=$((JOBS * STEP_EVERY))
                while [ "${n}" -le "$((total + 1))" ]; do
                    sweep_step "${name}" "${setup}" "${verify}" "${n}" "${total}"
                    n=$((n + stride))
                done
                printf '%s %s\n' "${CASES}" "${FAILED}" >"${w_parent}/res-${j}"
            ) >"${w_parent}/out-${j}" 2>&1 &
            pids="${pids} $!"
            j=$((j + 1))
        done
        for p in ${pids}; do
            wait "${p}"
        done
        j=0
        while [ "${j}" -lt "${JOBS}" ]; do
            [ -s "${w_parent}/out-${j}" ] && cat "${w_parent}/out-${j}"
            if read -r c f <"${w_parent}/res-${j}" 2>/dev/null; then
                CASES=$((CASES + c))
                FAILED=$((FAILED + f))
            else
                fail "worker ${j} exited without reporting results"
            fi
            j=$((j + 1))
        done
        rm -rf "${w_parent}"/w-* "${w_parent}"/res-* "${w_parent}"/out-*
    fi
    echo "    ${name}: ${total} steps"
}

setup_update() {
    echo stage >"${W}/queue-0.1.0"
}
verify_update() {
    installed_is 2
    no_update_state
    previous_is_v1
    tail -n 1 "${W}/runs" | grep -qx "0.2.0" || fail "0.2.0 didn't run last: $(tr '\n' ' ' <"${W}/runs")"
}
sweep "install" setup_update verify_update

setup_crash() {
    setup_update
    echo crash >"${W}/default-0.2.0"
}
verify_crash() {
    installed_is 1
    no_update_state
    absent "${U}/previous"
    rollback_says '"from":"0.2.0"' '"to":"0.1.0"'
    tail -n 1 "${W}/runs" | grep -qx "0.1.0" || fail "0.1.0 didn't run last: $(tr '\n' ' ' <"${W}/runs")"
}
sweep "rollback after a crash" setup_crash verify_crash

setup_go_back() {
    setup_update
    echo goback >"${W}/default-0.2.0"
}
verify_go_back() {
    installed_is 1
    no_update_state
    absent "${U}/previous"
    rollback_says '"from":"0.2.0"'
}
sweep "go back" setup_go_back verify_go_back

# --- Kobo ----------------------------------------------------------------------
#
# The Kobo launcher on a pretend Kobo: storage in onboard/ (components in
# onboard/.adds), the firmware's files under sys/ (VERSO_SYSROOT), and fake
# Kobo commands in kbin/. Nickel runs while the nickel-running flag exists;
# killall clears it, unless nickel-ignores-term (SIGTERM only) or
# nickel-hangs (any signal) exists. Nickel's sys/proc/1234/status says what
# it ignores. Only when this script assembled the launchers.

# The fake Kobo commands, with make_bin's counting file tools.
make_kobo_bin() {
    KB="${W}/kbin"
    rm -rf "${KB}"
    mkdir -p "${KB}"
    for c in mv rm cp mkdir sync iptables; do
        cp "${W}/bin/${c}" "${KB}/${c}"
    done
    cat >"${KB}/pidof" <<'EOF'
#!/bin/sh
case "$1" in
    nickel) [ -f "${VERSO_TEST_DIR}/nickel-running" ] && echo 1234 && exit 0 ;;
    udevd) echo 1300 && exit 0 ;;
    verso) [ -f "${VERSO_TEST_DIR}/verso-running" ] && echo 4444 && exit 0 ;;
esac
exit 1
EOF
    cat >"${KB}/killall" <<'EOF'
#!/bin/sh
echo "killall $*" >>"${VERSO_TEST_DIR}/calls"
sig=TERM
for a in "$@"; do
    case "${a}" in
        -KILL) sig=KILL ;;
        nickel)
            [ -f "${VERSO_TEST_DIR}/nickel-hangs" ] && continue
            [ "${sig}" = TERM ] && [ -f "${VERSO_TEST_DIR}/nickel-ignores-term" ] && continue
            rm -f "${VERSO_TEST_DIR}/nickel-running"
            ;;
    esac
done
exit 0
EOF
    for c in rmmod umount udevadm reboot mkfifo animator.sh; do
        printf '#!/bin/sh\necho "%s $*" >>"${VERSO_TEST_DIR}/calls"\n' "${c}" >"${KB}/${c}"
    done
    printf '#!/bin/sh\nexit 0\n' >"${KB}/usleep"
    printf '#!/bin/sh\nexit 1\n' >"${KB}/ntx_hwconfig"
    chmod 755 "${KB}"/*
}

# A fresh pretend Kobo on firmware line $1 (4, 5 or 6) with Nickel running
# and version 1 installed.
kobo_fresh() {
    fresh
    rm -rf "${W}/sys" "${W}/onboard/.kobo" "${W}/env" "${W}/nickel-running" "${W}/nickel-ignores-term" \
        "${W}/nickel-hangs"
    S="${W}/sys"
    mkdir -p "${S}/proc/1234" "${S}/proc/1300" "${S}/etc/init.d" "${S}/etc/images" "${S}/usr/local/Kobo" \
        "${W}/onboard/.kobo/Kobo"
    printf 'WIFI_MODULE=sdio_wifi_pwr\000LANG=de_DE.UTF-8\000INTERFACE=eth0\000HOME=/\000' >"${S}/proc/1234/environ"
    printf 'PRODUCT=nova\000PLATFORM=mx6sll-ntx\000' >"${S}/proc/1300/environ"
    printf 'sdio_wifi_pwr 16384 0 - Live 0x0\nsdio_bt_pwr 16384 0 - Live 0x0\n' >"${S}/proc/modules"
    printf 'State:\tS (sleeping)\nSigIgn:\t0000000000000000\n' >"${S}/proc/1234/status"
    # rc.local mentions pulseaudio, as FW 5's does.
    for f in usr/local/Kobo/hindenburg usr/local/Kobo/nickel etc/init.d/z-nickel-hardware-status etc/rc.local; do
        printf '#!/bin/sh\n# pulseaudio\necho "%s $*" >>"${VERSO_TEST_DIR}/calls"\ngrep "^SigIgn:" /proc/$$/status >"${VERSO_TEST_DIR}/sigign-%s"\n' \
            "${f##*/}" "${f##*/}" >"${S}/${f}"
        chmod 755 "${S}/${f}"
    done
    [ "$1" -ge 5 ] && : >"${S}/etc/init.d/display-init.sh"
    [ "$1" = 4 ] && rm -f "${S}/etc/init.d/z-nickel-hardware-status"
    if [ "$1" = 6 ]; then
        mkdir -p "${S}/run/kobo/udev"
        : >"${S}/run/kobo/udev/fifo"
    fi
    : >"${S}/etc/images/nova-on-1.raw.gz"
    printf '[PowerOptions]\nAutoOffMinutes=60\n\n[FeatureSettings]\nFullBookPageRefresh=6\n' >"${W}/onboard/.kobo/Kobo/Kobo eReader.conf"
    echo 32 >"${W}/sysfs/bits_per_pixel"
    echo 3 >"${W}/sysfs/rotate"
    mkdir -p "${R}/verso/tools"
    printf '#!/bin/sh\necho "wifi-off ${WIFI_MODULE}" >>"${VERSO_TEST_DIR}/calls"\n' >"${R}/verso/tools/wifi-off.sh"
    : >"${W}/nickel-running"
}

# Runs the installed Kobo launcher like NickelMenu does.
kobo_launch() {
    (
        VERSO_TEST_KOBO=1 VERSO_TEST_DIR="${W}" VERSO_TEST_SCRIPT="${SELF}" VERSO_TEST_SHELL="${SH}" \
            VERSO_STORAGE_ROOT="${W}/onboard" VERSO_SYSROOT="${W}/sys" VERSO_TMP="${W}/tmp" \
            VERSO_FB_SYSFS="${W}/sysfs" VERSO_LAUNCHER_BIN="${W}/kbin" VERSO_LAUNCHER_SHELL="${SH}" \
            VERSO_START_TIMEOUT=2 VERSO_REFUSAL_WAIT=0 VERSO_BOOT_ID="${W}/boot-id" \
            setsid ${SH} "${R}/verso/verso.sh" nickelmenu </dev/null >/dev/null 2>&1 &
        wait $!
    ) 2>/dev/null
}

# Waits up to 5 s for a call the launcher started in the background.
wait_call() {
    n=0
    while ! grep -q -- "$1" "${W}/calls"; do
        [ "${n}" -ge 50 ] && return 1
        sleep 0.1
        n=$((n + 1))
    done
}

# Nickel was stopped (Bluetooth first), Verso got Nickel's environment, and
# Wi-Fi was turned off before Nickel came back.
nickel_stopped() {
    called '^rmmod sdio_bt_pwr'
    called '^killall -q -TERM nickel hindenburg'
    logged "Nickel stopped after"
    for v in LANG=de_DE.UTF-8 WIFI_MODULE=sdio_wifi_pwr INTERFACE=eth0 PRODUCT=nova PLATFORM=mx6sll-ntx; do
        grep -qx "${v}" "${W}/env" 2>/dev/null || fail "Verso didn't get ${v}"
    done
    called '^wifi-off sdio_wifi_pwr'
}

# FW 4: Nickel, hindenburg and udev's replay, with a new hardware FIFO.
nickel_started_fw4() {
    wait_call '^nickel -platform kobo -skipFontLoad' || fail "Nickel wasn't started"
    wait_call '^hindenburg' || fail "hindenburg wasn't started"
    wait_call '^udevadm trigger' || fail "udev wasn't replayed"
    called "^mkfifo ${W}/tmp/nickel-hardware-status"
    n="$(grep -c '^nickel ' "${W}/calls")"
    [ "${n}" = 1 ] || fail "Nickel started ${n} times"
    # The restore ignores TERM; what it starts must not inherit that.
    for p in nickel hindenburg; do
        ign="$(sed 's/^SigIgn:[[:space:]]*//' "${W}/sigign-${p}" 2>/dev/null)"
        [ -n "${ign}" ] || fail "${p} didn't record its SigIgn"
        [ $((0x${ign#????????} & 0x4000)) = 0 ] || fail "${p} was started ignoring SIGTERM (SigIgn ${ign})"
    done
}

if [ -n "${KOBO_LAUNCHER:-}" ]; then
    R="${W}/onboard/.adds"
    U="${R}/verso/update"
    conf="${W}/onboard/.kobo/Kobo/Kobo eReader.conf"
    exclude='ExcludeSyncFolders=(\\.(?!kobo|adobe).+|([^.][^/]*/)+\\..+)'
    cp "${KOBO_LAUNCHER}" "${W}/launcher-1.sh"
    sed '/^trap restore EXIT$/a\
log "launcher version 2"' "${KOBO_LAUNCHER}" >"${W}/launcher-2.sh"
    grep -q 'launcher version 2' "${W}/launcher-2.sh" || {
        echo "couldn't make the second Kobo launcher" >&2
        exit 1
    }
    make_kobo_bin
    kobo_fresh 4
    snapshot "${R}" >"${W}/expect-1.snap"

    begin "kobo: firmware 4"
    kobo_fresh 4
    kobo_launch
    runs_are "0.1.0"
    nickel_stopped
    not_called 'pulseaudio'
    nickel_started_fw4
    not_called '^reboot'
    logged "firmware 4.x, product nova, platform mx6sll-ntx"
    logged "launched from nickelmenu"
    installed_is 1
    no_update_state

    begin "kobo: firmware 5"
    kobo_fresh 5
    kobo_launch
    runs_are "0.1.0"
    nickel_stopped
    called '^killall -q -TERM nickel .* pulseaudio speech-dispatcher$'
    wait_call '^rc.local' || fail "rc.local wasn't run"
    wait_call "^animator.sh ${W}/sys/etc/images/nova-on-1.raw.gz" || fail "the boot animation wasn't shown"
    called '^z-nickel-hardware-status'
    called '^killall -q pulseaudio$'
    not_called '^nickel '
    not_called '^mkfifo'
    not_called '^reboot'

    # rc.local's shebang has -e: a failing line (its "killall animator.sh"
    # without an animation) mustn't keep Nickel from starting.
    begin "kobo: firmware 5, rc.local with a failing line"
    kobo_fresh 5
    printf '#!/bin/sh -e\necho "rc.local" >>"${VERSO_TEST_DIR}/calls"\nfalse\necho "rc.local-went-on" >>"${VERSO_TEST_DIR}/calls"\n' >"${S}/etc/rc.local"
    kobo_launch
    wait_call '^rc.local-went-on' || fail "a failing line stopped rc.local"

    # Tolino's 5.12: hwdetect and utils.sh without get_product_name, nothing
    # in udev's environment; hwdetect.sh knows the product and the SoC.
    begin "kobo: Tolino 5.12 product and platform"
    kobo_fresh 5
    : >"${S}/proc/1300/environ"
    mkdir -p "${S}/usr/bin" "${S}/usr/libexec/platform"
    : >"${S}/usr/bin/hwdetect"
    : >"${S}/usr/libexec/platform/utils.sh"
    printf '#!/bin/sh\n[ "$1" = --platform ] && echo mt8113t-ntx || echo monzaTolino\n' >"${S}/usr/bin/hwdetect.sh"
    chmod 755 "${S}/usr/bin/hwdetect.sh"
    : >"${S}/etc/images/monzaTolino-on-1.raw.gz"
    kobo_launch
    logged "product monzaTolino, platform mt8113t-ntx"
    wait_call "^animator.sh ${W}/sys/etc/images/monzaTolino-on-1.raw.gz" || fail "the boot animation wasn't shown"

    # Nothing of Verso keeps running under Nickel: its Dropbear goes (the
    # pidfile is KOReader's too, so a foreign one stays).
    begin "kobo: SSH server left on"
    kobo_fresh 5
    mkdir -p "${W}/tmp/verso-ssh" "${S}/proc/4194303"
    echo 4194303 >"${W}/tmp/dropbear_koreader.pid"
    echo dropbear >"${S}/proc/4194303/comm"
    printf '%s\0-F\0' "${R}/verso/bin/dropbear" >"${S}/proc/4194303/cmdline"
    kobo_launch
    absent "${W}/tmp/dropbear_koreader.pid"
    absent "${W}/tmp/verso-ssh"
    logged "stopping the SSH server"
    kobo_fresh 5
    mkdir -p "${S}/proc/4194303"
    echo 4194303 >"${W}/tmp/dropbear_koreader.pid"
    echo dropbear >"${S}/proc/4194303/comm"
    printf '%s\0-F\0' "/mnt/onboard/.adds/koreader/dropbear" >"${S}/proc/4194303/cmdline"
    kobo_launch
    [ -f "${W}/tmp/dropbear_koreader.pid" ] || fail "stopped KOReader's SSH server"

    begin "kobo: firmware 6"
    kobo_fresh 6
    kobo_launch
    runs_are "0.1.0"
    nickel_stopped
    called '^reboot'
    sleep 0.3
    not_called '^nickel '
    not_called '^rc.local'
    logged "firmware 6.x"

    begin "kobo: Nickel not running"
    kobo_fresh 4
    rm -f "${W}/nickel-running"
    kobo_launch
    runs_are "0.1.0"
    not_called '^killall -q -TERM nickel'
    sleep 0.3
    not_called '^nickel '
    not_called '^reboot'
    logged "leaving it stopped"

    begin "kobo: Nickel ignores SIGTERM"
    kobo_fresh 4
    : >"${W}/nickel-ignores-term"
    printf 'State:\tS (sleeping)\nSigIgn:\t0000000000004007\n' >"${S}/proc/1234/status"
    kobo_launch
    runs_are "0.1.0"
    called '^killall -q -KILL nickel$'
    logged "nickel (1234) ignores SIGTERM; stopping it with SIGKILL"
    nickel_started_fw4

    begin "kobo: Nickel won't stop"
    kobo_fresh 4
    : >"${W}/nickel-hangs"
    printf 'State:\tD (disk sleep)\nSigIgn:\t0000000000000000\n' >"${S}/proc/1234/status"
    : >"${W}/tmp/nickel-hardware-status"
    ! kobo_launch || fail "launcher succeeded when Nickel stayed alive"
    runs_are ""
    called '^killall -q -TERM nickel'
    not_called '^killall -q -KILL'
    not_called '^nickel '
    not_called '^hindenburg'
    not_called '^reboot'
    not_called '^wifi-off'
    present "${W}/tmp/nickel-hardware-status"
    absent "${W}/tmp/verso-launcher.lock" "${W}/tmp/verso-launcher.pid" "${R}/verso/running"
    logged "Nickel is still running after 4 s; not starting Verso (pid 1234, state D (disk sleep), SigIgn 0000000000000000)"
    logged "Nickel is still running; not starting another"
    kobo_fresh 6
    : >"${W}/nickel-hangs"
    ! kobo_launch || fail "FW 6 launcher succeeded when Nickel stayed alive"
    runs_are ""
    not_called '^reboot'

    begin "kobo: crash"
    kobo_fresh 4
    echo crash >"${W}/default-0.1.0"
    kobo_launch
    runs_are "0.1.0"
    nickel_started_fw4

    begin "kobo: Wi-Fi transfer left on"
    kobo_fresh 4
    printf '%s\n' "${open80}" "OUTPUT -p tcp --sport 80 -m conntrack --ctstate ESTABLISHED -j ACCEPT" \
        "INPUT -p tcp --dport 22 -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT" \
        "INPUT -p udp --dport 8134 -j ACCEPT" >"${W}/rules"
    : >"${W}/tmp/verso-transfer-firewall"
    : >"${W}/tmp/verso-calibre-firewall"
    echo crash >"${W}/default-0.1.0"
    kobo_launch
    absent "${W}/tmp/verso-transfer-firewall"
    absent "${W}/tmp/verso-calibre-firewall"
    logged "closed UDP port 8134"
    [ "$(cat "${W}/rules")" = "INPUT -p tcp --dport 22 -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT" ] ||
        fail "firewall rules left: $(cat "${W}/rules")"
    logged "closed port 80"
    # Nothing added (INPUT let everything in): nothing to remove, nothing logged.
    kobo_fresh 4
    : >"${W}/tmp/verso-transfer-firewall"
    kobo_launch
    absent "${W}/tmp/verso-transfer-firewall"
    ! grep -qF "closed port 80" "${R}/verso/verso.log" || fail "logged a port it didn't close"

    begin "kobo: update rollback"
    kobo_fresh 4
    echo stage >"${W}/queue-0.1.0"
    echo crash >"${W}/default-0.2.0"
    kobo_launch
    installed_is 1
    no_update_state
    absent "${U}/previous"
    rollback_says '"from":"0.2.0"' '"to":"0.1.0"'
    tail -n 1 "${W}/runs" | grep -qx "0.1.0" || fail "0.1.0 didn't run last: $(tr '\n' ' ' <"${W}/runs")"
    nickel_started_fw4

    begin "kobo: ExcludeSyncFolders added"
    kobo_fresh 4
    kobo_launch
    printf '[PowerOptions]\nAutoOffMinutes=60\n\n[FeatureSettings]\n%s\nFullBookPageRefresh=6\n' "${exclude}" >"${W}/expect.conf"
    cmp -s "${conf}" "${W}/expect.conf" || fail "Kobo eReader.conf: $(cat "${conf}")"
    # Without a [FeatureSettings] section, the launcher adds one.
    kobo_fresh 4
    printf '[PowerOptions]\nAutoOffMinutes=60\n' >"${conf}"
    kobo_launch
    printf '[PowerOptions]\nAutoOffMinutes=60\n\n[FeatureSettings]\n%s\n' "${exclude}" >"${W}/expect.conf"
    cmp -s "${conf}" "${W}/expect.conf" || fail "Kobo eReader.conf without the section: $(cat "${conf}")"

    begin "kobo: ExcludeSyncFolders already there"
    kobo_fresh 4
    printf '[FeatureSettings]\nExcludeSyncFolders=mine\n' >"${conf}"
    cp "${conf}" "${W}/expect.conf"
    kobo_launch
    cmp -s "${conf}" "${W}/expect.conf" || fail "changed the user's ExcludeSyncFolders: $(cat "${conf}")"

    begin "kobo: framebuffer put back without markers"
    kobo_fresh 4
    echo fbswitch >"${W}/default-0.1.0"
    kobo_launch
    called '^restore-fb-rotate 3$'
    called '^restore-fb-bpp 32$'
    [ "$(cat "${W}/sysfs/bits_per_pixel")" = 32 ] || fail "the framebuffer stayed at $(cat "${W}/sysfs/bits_per_pixel") bpp"

    begin "kobo: a killed session's marker wins"
    kobo_fresh 4
    # The last session switched to 8 bpp and was killed before restoring.
    echo 8 >"${W}/sysfs/bits_per_pixel"
    echo 16 >"${W}/tmp/verso-fb-bpp"
    kobo_launch
    n="$(grep -c '^restore-fb-bpp' "${W}/calls")"
    [ "${n}" = 1 ] || fail "the depth was restored ${n} times"
    called '^restore-fb-bpp 16$'
    absent "${W}/tmp/verso-fb-bpp"
    nickel_started_fw4
fi

echo "==> ${CASES} cases, ${FAILED} failures"
if [ "${FAILED}" = 0 ] && [ -z "${KEEP:-}" ]; then
    rm -rf "${W}"
fi
[ "${FAILED}" = 0 ]
