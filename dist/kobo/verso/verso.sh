#!/bin/sh
# Verso launcher for Kobo. Stops Kobo's own UI (Nickel), runs Verso, and
# always brings Nickel back afterwards, even if Verso crashes or is killed.
# Like the Kindle's, it switches in updates Verso staged and goes back from
# a new version that fails to start (the shared part).
#
# Started from NickelMenu (.adds/nm/verso, which passes "nickelmenu"), KFMon
# (opening Verso.png in the library; .adds/kfmon/config/verso.ini) or over
# SSH. Installed at /mnt/onboard/.adds/verso/verso.sh.
#
# Stopping Nickel, the environment taken from it, the Bluetooth switch and
# restarting Nickel for each firmware line are ported from KOReader's
# platform/kobo/koreader.sh and nickel.sh (Copyright (C) the KOReader
# contributors, AGPL-3.0-or-later, https://github.com/koreader/koreader),
# under the same licence as Verso.
#
# This is the Kobo part: scripts/stage.sh --launcher kobo adds the part every
# launcher shares (dist/launcher/shared.sh) where it says so below.
#
# For scripts/test-launcher.sh only: VERSO_STORAGE_ROOT replaces /mnt/onboard,
# VERSO_TMP replaces /tmp, VERSO_FB_SYSFS /sys/class/graphics/fb0,
# VERSO_SYSROOT goes before the firmware's own paths (/etc, /run, /proc of
# other processes, /usr, /bin, /dev) and VERSO_LAUNCHER_BIN holds fake Kobo
# commands and counting file tools; shared.sh lists its own.

export PATH="/usr/sbin:/usr/bin:/sbin:/bin:${PATH}"
if [ -n "${VERSO_LAUNCHER_BIN}" ]; then
    PATH="${VERSO_LAUNCHER_BIN}:${PATH}"
    # Busybox may run its own applets before anything in PATH; functions
    # come first.
    for c in pidof killall mv rm cp mkdir sync reboot mkfifo rmmod umount udevadm usleep; do
        if [ -x "${VERSO_LAUNCHER_BIN}/${c}" ]; then
            eval "${c}() { \"\${VERSO_LAUNCHER_BIN}/${c}\" \"\$@\"; }"
        fi
    done
fi

ONBOARD="${VERSO_STORAGE_ROOT:-/mnt/onboard}"
# Components install under .adds, so Verso lives in .adds/verso.
ROOT="${ONBOARD}/.adds"
TMP="${VERSO_TMP:-/tmp}"
SYS="${VERSO_SYSROOT:-}"
FB_SYSFS="${VERSO_FB_SYSFS:-/sys/class/graphics/fb0}"
DEVICE=Kobo

# @include shared.sh

# Since FW 4.17 Nickel imports the pictures in dot folders too, which would
# fill its library with Verso's covers and sleep pictures. This keeps it out
# of every dot folder but .kobo and .adobe; KFMon's installer writes the same.
KOBO_CONF="${ONBOARD}/.kobo/Kobo/Kobo eReader.conf"
EXCLUDE_SYNC='ExcludeSyncFolders=(\\.(?!kobo|adobe).+|([^.][^/]*/)+\\..+)'
# Nickel's FIFO for hardware events on FW 4 and 5. Without a reader, udev and
# udhcpc scripts hang opening it.
HARDWARE_FIFO="${TMP}/nickel-hardware-status"
# Wi-Fi transfer's marker while it may have port 80 open in the firewall.
TRANSFER_FIREWALL="${TMP}/verso-transfer-firewall"
# Calibre's search opens UDP port 8134 with this marker
# (crates/verso/src/calibre/connection.rs).
CALIBRE_FIREWALL="${TMP}/verso-calibre-firewall"
TRANSFER_PORT=80

run_from_tmp "$@"

take_lock || exit 0
trap release_lock EXIT

# Only one Verso at a time, including a process from an older launcher.
if pidof verso >/dev/null 2>&1 || launcher_alive "$(cat "${PIDFILE}" 2>/dev/null)"; then
    log "Verso is already running"
    exit 0
fi
# Don't fight another app for the screen.
if pidof reader.lua >/dev/null 2>&1; then
    log "KOReader is running; close it before starting Verso"
    exit 1
fi
echo $$ >"${PIDFILE}"

rotate_log

NICKEL_STOPPED=no
FIRMWARE=""
FOUND_ROTATE=""
FOUND_BPP=""
VERSO_PID=""
WATCHER=""

# 4, 5 or 6. FW 5 and 6 (Yocto) have display-init.sh; FW 6 dropped
# z-nickel-hardware-status, and Nickel reads udev's FIFO in /run instead.
firmware_line() {
    if [ ! -e "${SYS}/etc/init.d/display-init.sh" ]; then
        echo 4
    elif [ -e "${SYS}/run/kobo/udev/fifo" ] || [ ! -e "${SYS}/etc/init.d/z-nickel-hardware-status" ]; then
        echo 6
    else
        echo 5
    fi
}

# env_of PID NAMES: the NAME=value lines of a process's environment whose
# name matches the extended regex NAMES.
env_of() {
    [ -n "$1" ] || return 0
    tr '\0' '\n' <"${SYS}/proc/$1/environ" 2>/dev/null | grep -E "^($2)="
}

# Nickel's environment, set by rcS after the launchers started: Wi-Fi needs
# WIFI_MODULE and INTERFACE, and Nickel needs the rest when it's restarted.
take_nickel_env() {
    vars="$(env_of "$1" 'DBUS_SESSION_BUS_ADDRESS|NICKEL_HOME|WIFI_MODULE|LANG|INTERFACE')"
    while IFS= read -r var; do
        [ -n "${var}" ] && export "${var}"
    done <<EOF
${vars}
EOF
}

# PRODUCT (the codename) and PLATFORM (the SoC, which names the Wi-Fi driver
# folder): from rcS's environment when we have it, else as each firmware
# line finds them.
find_product() {
    udevd="$(pidof udevd 2>/dev/null)"
    udevd="${udevd%% *}"
    if [ -z "${PRODUCT}" ]; then
        PRODUCT="$(env_of "${udevd}" PRODUCT | sed 's/^PRODUCT=//')"
    fi
    if [ -z "${PRODUCT}" ] && [ -x "${SYS}/bin/kobo_config.sh" ]; then
        PRODUCT="$("${SYS}/bin/kobo_config.sh" 2>/dev/null)"
    fi
    if [ -z "${PRODUCT}" ]; then
        # FW 5.18 and later have a hwdetect binary and utils.sh to ask it.
        if [ -e "${SYS}/usr/bin/hwdetect" ]; then
            PRODUCT="$(. "${SYS}/usr/libexec/platform/utils.sh" 2>/dev/null && get_product_name 2>/dev/null)"
        fi
        # Tolino's 5.12 has the binary but no get_product_name; its script
        # answers on every firmware without one.
        [ -n "${PRODUCT}" ] || PRODUCT="$("${SYS}/usr/bin/hwdetect.sh" 2>/dev/null)"
    fi
    if [ -z "${PLATFORM}" ]; then
        PLATFORM="$(env_of "${udevd}" PLATFORM | sed 's/^PLATFORM=//')"
    fi
    if [ -z "${PLATFORM}" ] && [ -e "${SYS}/usr/bin/hwdetect" ]; then
        PLATFORM="$(. "${SYS}/usr/libexec/platform/utils.sh" && get_platform_name)"
    fi
    if [ -z "${PLATFORM}" ] && [ -x "${SYS}/usr/bin/hwdetect.sh" ]; then
        # Where the binary has no get_platform_name (Tolino's 5.12).
        PLATFORM="$("${SYS}/usr/bin/hwdetect.sh" --platform 2>/dev/null)"
    fi
    if [ -z "${PLATFORM}" ]; then
        cpu="$(ntx_hwconfig -s -p /dev/mmcblk0 CPU 2>/dev/null)"
        PLATFORM=freescale
        [ -n "${cpu}" ] && PLATFORM="${cpu}-ntx"
        if [ "${PLATFORM}" != freescale ] && [ ! -e "${SYS}/etc/u-boot/${PLATFORM}/u-boot.mmc" ]; then
            PLATFORM=ntx508
        fi
    fi
    export PRODUCT PLATFORM
}

# proc_field PID FIELD: a field of /proc/PID/status ("State", "SigIgn").
proc_field() {
    sed -n "s/^$2:[[:space:]]*//p" "${SYS}/proc/$1/status" 2>/dev/null
}

# term_ignored PID: the process ignores SIGTERM (bit 15 of SigIgn), as every
# Nickel restarted by Verso 0.5.1 and older did: their restore ignored TERM
# and the processes it started inherited that. Only a restart cleared it.
term_ignored() {
    [ -n "$1" ] || return 1
    ign="$(proc_field "$1" SigIgn)"
    low="${ign#"${ign%????????}"}"
    case "${low}" in '' | *[!0-9a-fA-F]*) return 1 ;; esac
    [ $((0x${low} & 0x4000)) -ne 0 ]
}

# kill_term_ignorers NAME...: SIGKILL for the processes of each NAME that
# ignore SIGTERM, which the TERM before can't have stopped. Only for what the
# launcher itself starts again: other processes may ignore TERM by design.
kill_term_ignorers() {
    for name in "$@"; do
        for pid in $(pidof "${name}" 2>/dev/null); do
            if term_ignored "${pid}"; then
                log "${name} (${pid}) ignores SIGTERM; stopping it with SIGKILL"
                killall -q -KILL "${name}"
                break
            fi
        done
    done
}

# Bluetooth off, then Nickel and its companions stopped, all in one go as
# KOReader does. Nickel's own DHCP daemon goes too, so Verso can run its own.
# The flag is set before acting, so an interruption can't skip bringing
# Nickel back.
stop_nickel() {
    log "stopping Nickel"
    if grep -q '^sdio_bt_pwr ' "${SYS}/proc/modules" 2>/dev/null; then
        rmmod sdio_bt_pwr
    fi
    # Nickel's database is safer with the disks flushed. A SIGKILL below
    # comes after this too; SQLite's journal covers a write it interrupts.
    sync
    NICKEL_STOPPED=yes
    more=""
    [ "${FIRMWARE}" -ge 5 ] && more="pulseaudio speech-dispatcher"
    # shellcheck disable=SC2086 # more holds names
    killall -q -TERM nickel hindenburg sickel fickel strickel fontickel adobehost foxitpdf iink \
        dhcpcd-dbus dhcpcd bluealsa bluetoothd fmon nanoclock.lua memorylogger QtWebEngineProcess ${more}
    # What an older restore started can't be stopped with TERM. Without this,
    # Verso never starts again until a restart, and KOReader draws over a live
    # Nickel (it stops waiting after 4 s).
    kill_term_ignorers nickel hindenburg fmon
    n=0
    while pidof nickel >/dev/null 2>&1; do
        if [ "${n}" -ge 16 ]; then
            pid="$(pidof nickel 2>/dev/null)"
            pid="${pid%% *}"
            log "Nickel is still running after 4 s; not starting Verso (pid ${pid:-unknown}, state $(proc_field "${pid}" State), SigIgn $(proc_field "${pid}" SigIgn))"
            log "its companions were sent SIGTERM too (hindenburg, dhcpcd, fmon and the rest)"
            NICKEL_STOPPED=no
            return 1
        fi
        usleep 250000 2>/dev/null || sleep 1
        n=$((n + 1))
    done
    log "Nickel stopped after $((n * 250)) ms"
    rm -f "${HARDWARE_FIFO}"
}

# The framebuffer's rotation and depth as Nickel had them, for putting back
# what Verso leaves changed without a marker. A killed session's markers hold
# them if they're there; then the framebuffer may still be at Verso's.
note_framebuffer() {
    FOUND_ROTATE="$(cat "${FB_ROTATE_MARKER}" 2>/dev/null || cat "${FB_SYSFS}/rotate" 2>/dev/null)"
    FOUND_BPP="$(cat "${FB_BPP_MARKER}" 2>/dev/null || cat "${FB_SYSFS}/bits_per_pixel" 2>/dev/null)"
    case "${FOUND_ROTATE}" in '' | *[!0-9]*) FOUND_ROTATE="" ;; esac
    case "${FOUND_BPP}" in 8 | 16 | 32) ;; *) FOUND_BPP="" ;; esac
    log "framebuffer at ${FOUND_BPP:-unknown} bpp, rotation ${FOUND_ROTATE:-unknown}"
}

# After the markers: puts back a rotation or depth that still differs.
restore_found_framebuffer() {
    now_rotate="$(cat "${FB_SYSFS}/rotate" 2>/dev/null)"
    if [ -n "${FOUND_ROTATE}" ] && [ -n "${now_rotate}" ] && [ "${now_rotate}" != "${FOUND_ROTATE}" ]; then
        "${APP_DIR}/verso" --restore-fb-rotate "${FOUND_ROTATE}" >>"${LOG}" 2>&1 || true
        log "put framebuffer rotation ${now_rotate} back to ${FOUND_ROTATE}"
    fi
    now_bpp="$(cat "${FB_SYSFS}/bits_per_pixel" 2>/dev/null)"
    if [ -n "${FOUND_BPP}" ] && [ -n "${now_bpp}" ] && [ "${now_bpp}" != "${FOUND_BPP}" ]; then
        "${APP_DIR}/verso" --restore-fb-bpp "${FOUND_BPP}" >>"${LOG}" 2>&1 || true
        log "put framebuffer depth ${now_bpp} back to ${FOUND_BPP}"
    fi
}

# Adds ExcludeSyncFolders to Nickel's settings if they have none. Only while
# Nickel is stopped: it writes the file back when it exits.
exclude_sync_folders() {
    [ -f "${KOBO_CONF}" ] || return 0
    grep -q '^ExcludeSyncFolders=' "${KOBO_CONF}" && return 0
    # From the environment: awk -v would read the backslashes as escapes.
    if EXCLUDE_SYNC="${EXCLUDE_SYNC}" awk '
        { print }
        $0 == "[FeatureSettings]" && !done { print ENVIRON["EXCLUDE_SYNC"]; done = 1 }
        END { if (!done) { print ""; print "[FeatureSettings]"; print ENVIRON["EXCLUDE_SYNC"] } }
    ' "${KOBO_CONF}" >"${KOBO_CONF}.verso" && sync && mv -f "${KOBO_CONF}.verso" "${KOBO_CONF}"; then
        log "added ExcludeSyncFolders to Kobo eReader.conf"
    else
        rm -f "${KOBO_CONF}.verso"
        log "couldn't add ExcludeSyncFolders to Kobo eReader.conf"
    fi
}

# Removes every copy of the two firewall rules that open port $1, in both
# variants (crates/verso/src/platform/firewall.rs adds them, on a Kobo only
# when INPUT blocks something; -m state where the kernel lacks conntrack).
# Ported from the Kindle launcher; succeeds when it removed any.
close_port() {
    removed=1
    for rule in "INPUT -p tcp --dport $1 -m conntrack --ctstate NEW,ESTABLISHED -j ACCEPT" \
        "OUTPUT -p tcp --sport $1 -m conntrack --ctstate ESTABLISHED -j ACCEPT" \
        "INPUT -p tcp --dport $1 -m state --state NEW,ESTABLISHED -j ACCEPT" \
        "OUTPUT -p tcp --sport $1 -m state --state ESTABLISHED -j ACCEPT"; do
        n=0
        # shellcheck disable=SC2086 # the rule is split into words on purpose
        while [ "${n}" -lt 4 ] && iptables -D ${rule} 2>/dev/null; do
            n=$((n + 1))
            removed=0
        done
    done
    return "${removed}"
}

# Removes every copy of the rule that lets UDP in to port $1
# (platform/firewall.rs's set_udp); succeeds when it removed any.
close_udp_port() {
    removed=1
    n=0
    while [ "${n}" -lt 4 ] && iptables -D INPUT -p udp --dport "$1" -j ACCEPT 2>/dev/null; do
        n=$((n + 1))
        removed=0
    done
    return "${removed}"
}

# Settings' SSH server (Dropbear and, watching it, the mDNS responder) lives
# on after Verso exits, but under Nickel nothing of Verso may keep running,
# and Wi-Fi comes back up there with the server reachable. Only Verso's own
# Dropbear: the pidfile is KOReader's too. (The Kindle leaves it on by
# design.)
stop_ssh() {
    pid="$(cat "${TMP}/dropbear_koreader.pid" 2>/dev/null)"
    case "${pid}" in "" | *[!0-9]*) return 0 ;; esac
    [ "$(cat "${SYS}/proc/${pid}/comm" 2>/dev/null)" = dropbear ] || return 0
    tr '\0' '\n' <"${SYS}/proc/${pid}/cmdline" 2>/dev/null | grep -qxF "${APP_DIR}/bin/dropbear" || return 0
    log "stopping the SSH server Verso left on"
    # Open sessions are its children and outlive it.
    pkill -TERM -P "${pid}" 2>/dev/null
    kill -TERM "${pid}" 2>/dev/null
    rm -f "${TMP}/dropbear_koreader.pid"
    rm -rf "${TMP}/verso-ssh"
    close_port 2222
}

# Nickel misbehaves when it starts with Wi-Fi up (tools/wifi-off.sh).
wifi_off() {
    [ -n "${WIFI_MODULE}" ] || return 0
    grep -q "^${WIFI_MODULE} " "${SYS}/proc/modules" 2>/dev/null || return 0
    log "turning Wi-Fi off"
    sh "${APP_DIR}/tools/wifi-off.sh" >>"${LOG}" 2>&1 || log "turning Wi-Fi off failed"
}

# Starts Nickel again the way this firmware line's boot does, detached; on
# FW 6, where no restart is known to work yet, restarts the Kobo.
start_nickel() {
    if pidof nickel >/dev/null 2>&1; then
        log "Nickel is already running; not starting another"
        return 0
    fi
    if [ "${FIRMWARE}" = 6 ]; then
        log "restarting the Kobo: Nickel can't be restarted on firmware 6 yet"
        sync
        reboot
        return
    fi
    log "starting Nickel"
    (
        # restore() ignores these, and ignored signals are inherited: Nickel
        # and the rest started here would never stop on SIGTERM.
        trap - INT TERM HUP
        cd / || exit 1
        unset VERSO_LAUNCHER_PID VERSO_LAUNCHER_PROTOCOL VERSO_STARTED_MARKER
        # Nickel shows an "unrecognized FS" popup for an SD card it didn't
        # mount; udev's events make it mount the card again.
        [ -e "${SYS}/dev/mmcblk1p1" ] && umount /mnt/sd
        if [ -e "${SYS}/etc/init.d/on-animator.sh" ]; then
            # Restarts fmon and KFMon; Nickel stops it when it's up.
            (
                case "${PLATFORM}" in freescale | mx50-ntx | mx6sl-ntx) usleep 400000 ;; esac
                "${SYS}/etc/init.d/on-animator.sh"
            ) &
        fi
        if [ "${FIRMWARE}" = 5 ]; then
            # display-init.sh shows the boot animation at boot.
            for anim in "${SYS}/etc/images/${PRODUCT}"-on-*.raw.gz; do
                [ -e "${anim}" ] && animator.sh "${anim}" &
                break
            done
            # rc.local starts these again.
            grep -q pulseaudio "${SYS}/etc/rc.local" 2>/dev/null && killall -q pulseaudio
            grep -q speech-dispatcher "${SYS}/etc/rc.local" 2>/dev/null && killall -q speech-dispatcher
            # The start script puts its own first.
            unset LD_LIBRARY_PATH
            "${SYS}/etc/init.d/z-nickel-hardware-status"
            sync
            # Through sh, so the shebang's -e can't stop it half way: its
            # "killall animator.sh" fails when no animation runs (none
            # without a PRODUCT), and Nickel would never start.
            sh "${SYS}/etc/rc.local" &
        else
            export LD_LIBRARY_PATH=/usr/local/Kobo
            export QT_GSTREAMER_PLAYBIN_AUDIOSINK=alsasink
            export QT_GSTREAMER_PLAYBIN_AUDIOSINK_DEVICE_PARAMETER=bluealsa:DEV=00:00:00:00:00:00
            # udev writes to the FIFO, and Nickel should read what it writes.
            rm -f "${HARDWARE_FIFO}"
            mkfifo "${HARDWARE_FIFO}"
            sync
            "${SYS}/usr/local/Kobo/hindenburg" &
            LIBC_FATAL_STDERR_=1 "${SYS}/usr/local/Kobo/nickel" -platform kobo -skipFontLoad &
            [ "${PLATFORM}" != freescale ] && udevadm trigger &
        fi
    ) </dev/null >/dev/null 2>&1
}

restore() {
    # Nothing may interrupt this.
    trap '' INT TERM HUP
    trap - EXIT
    [ -n "${WATCHER}" ] && kill "${WATCHER}" 2>/dev/null
    log "restoring Nickel"
    restore_framebuffer
    restore_found_framebuffer
    if [ "$(cat "${PIDFILE}" 2>/dev/null)" = "$$" ]; then
        rm -f "${PIDFILE}"
    fi
    # Keep-awake for an update download is Verso's own on Kobo; it ended
    # with Verso.
    rm -f "${HUNG}" "${RUNNING}" "${AWAKE_MARKER}"
    # Wi-Fi transfer may have opened port 80 while its screen was open, with
    # a marker. If Verso died first, remove the rules it added (none where
    # the firewall let everything in).
    if [ -f "${TRANSFER_FIREWALL}" ]; then
        close_port "${TRANSFER_PORT}" && log "closed port ${TRANSFER_PORT}, left open by Wi-Fi transfer"
        rm -f "${TRANSFER_FIREWALL}"
    fi
    if [ -f "${CALIBRE_FIREWALL}" ]; then
        close_udp_port 8134 && log "closed UDP port 8134, left open by calibre"
        rm -f "${CALIBRE_FIREWALL}"
    fi
    stop_ssh
    if pidof nickel >/dev/null 2>&1; then
        log "Nickel is still running; not starting another"
    elif [ "${NICKEL_STOPPED}" = yes ]; then
        wifi_off
        start_nickel
    else
        wifi_off
        log "Nickel wasn't running at launch; leaving it stopped"
    fi
    log "done"
    release_lock
}

# Verso on Kobo never hands a wake to a passcode dialog (EXIT_PASSCODE is
# the Kindle's); if one came, the launcher ends and restore brings Nickel back.
unlock_with_device_ui() {
    log "passcode exit on a Kobo; ending"
    return 1
}
trap restore EXIT
trap 'exit 1' INT TERM HUP

# What started us, for problem reports: only known names. KFMon passes none,
# but it's our parent.
case "${1:-}" in
    nickelmenu | ssh | deploy) log "launched from $1" ;;
    *)
        if [ "$(cat "/proc/${PPID}/comm" 2>/dev/null)" = kfmon ]; then
            log "launched from kfmon"
        else
            log "launched from an unknown source"
        fi
        ;;
esac
note_last_session
FIRMWARE="$(firmware_line)"
NICKEL="$(pidof nickel 2>/dev/null)"
NICKEL="${NICKEL%% *}"
[ -n "${NICKEL}" ] && take_nickel_env "${NICKEL}"
find_product
log "firmware ${FIRMWARE}.x, product ${PRODUCT:-unknown}, platform ${PLATFORM:-unknown}, Wi-Fi module ${WIFI_MODULE:-unknown}"
if [ -n "${NICKEL}" ]; then
    if ! stop_nickel; then
        exit 1
    fi
    # stop_nickel killed the DHCP client; Nickel's Wi-Fi would stay half on, with
    # nothing to renew its lease. Verso turns Wi-Fi on when something needs it.
    wifi_off
else
    log "Nickel isn't running"
fi
note_framebuffer
exclude_sync_folders

# Update files move only while Nickel can't hand the storage to a computer.
# Each launch tries to finish the job again; until one does, the files may be
# half one version and half the other, so Verso doesn't start. Kobo's
# firmware has no tool to say why on screen: the log and the problem report
# do.
if ! prepare; then
    log "the files of an update are in an unfinished state; not starting Verso"
    save_report
    exit 1
fi

cd "${APP_DIR}" || exit 1
log_env
run_loop
exit "${RC}"
