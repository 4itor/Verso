# Verso launcher: the part every device's launcher shares. scripts/stage.sh
# --launcher puts it in place of the "# @include shared.sh" line of
# dist/<device>/verso/verso.sh, so each launcher stays one file (it runs from
# a copy in /tmp) and the update, trial and rollback logic never forks.
#
# Before that line the device part sets ROOT (the folder components install
# into; plan paths are relative to it), TMP and DEVICE (the device's name in
# the log). It defines restore, the EXIT trap that brings its UI back, and
# unlock_with_device_ui, which run_loop calls after EXIT_PASSCODE: it returns
# 0 once the device is unlocked and Verso may start again.
#
# For scripts/test-launcher.sh only: VERSO_LAUNCHER_SHELL replaces /bin/sh,
# VERSO_BOOT_ID the kernel's boot id file, VERSO_START_TIMEOUT the 120 s a new
# version gets to start and VERSO_REFUSAL_WAIT the 8 s an "unsupported"
# message stays up.

APP_DIR="${ROOT}/verso"
LOG="${APP_DIR}/verso.log"
PIDFILE="${TMP}/verso-launcher.pid"
LOCKFILE="${TMP}/verso-launcher.lock"
OWNERFILE="${TMP}/verso-launcher-$$.owner"
SELF="${TMP}/verso-launcher-$$.sh"
# Which boot the running session started in, and when; see note_last_session.
RUNNING="${APP_DIR}/running"
BOOT_ID="${VERSO_BOOT_ID:-/proc/sys/kernel/random/boot_id}"

# Updates (crates/verso-update/src/launcher.rs has the same names).
UPDATE_DIR="${APP_DIR}/update"
AWAKE_MARKER="${UPDATE_DIR}/awake"
STAGED="${UPDATE_DIR}/staged"
PREVIOUS="${UPDATE_DIR}/previous"
TRIAL="${UPDATE_DIR}/trial"
ROLLBACK="${UPDATE_DIR}/rollback.json"
HAND_INSTALL="${UPDATE_DIR}/hand-install"
STARTED="${TMP}/verso-started"
HUNG="${TMP}/verso-hung-$$"
START_TIMEOUT="${VERSO_START_TIMEOUT:-120}"
# What Verso found and changed of the framebuffer, while it has it changed
# (crates/verso/src/platform/eink/display.rs): driver night mode, the
# rotation it turned upright and the bit depth it switched.
FB_GRAYSCALE_MARKER="${TMP}/verso-fb-grayscale"
FB_ROTATE_MARKER="${TMP}/verso-fb-rotate"
FB_BPP_MARKER="${TMP}/verso-fb-bpp"
EXIT_INSTALL=85
EXIT_GO_BACK=86
EXIT_RESTART=87
EXIT_UNSUPPORTED=88
EXIT_PASSCODE=89
# The screens to reopen after a passcode unlock (crates/verso/src/screens/books/resume.rs).
REOPEN="${TMP}/verso-reopen"
REFUSAL_WAIT="${VERSO_REFUSAL_WAIT:-8}"
TAB="$(printf '\t')"

export VERSO_LAUNCHER_PID=$$
# What this launcher understands (crates/verso-update/src/launcher.rs).
export VERSO_LAUNCHER_PROTOCOL=4
export VERSO_STARTED_MARKER="${STARTED}"

# Run from a copy in /tmp. If this file were replaced on the storage (by a
# deploy or an update) while running, the rest of this run could break.
run_from_tmp() {
    if [ "$0" != "${SELF}" ]; then
        cp -f "$0" "${SELF}" && exec "${VERSO_LAUNCHER_SHELL:-/bin/sh}" "${SELF}" "$@"
        # If the copy failed, carry on from the original.
    fi
}

# Log times are UTC, like Verso's own lines.
now() {
    date -u '+%Y-%m-%dT%H:%M:%SZ'
}

log() {
    echo "$(now) launcher: $*" >>"${LOG}"
}

# Writes a full problem report (tools/report.sh).
save_report() {
    [ -f "${APP_DIR}/tools/report.sh" ] || return
    REPORT_FILE="$(VERSO_STORAGE_ROOT="${ROOT}" sh "${APP_DIR}/tools/report.sh" report 2>>"${LOG}")"
    [ -n "${REPORT_FILE}" ] && log "saved problem report: ${REPORT_FILE}"
}

# Installed version string from installed.json, if present.
installed_version() {
    [ -r "${APP_DIR}/installed.json" ] || return 0
    awk '
        { content = content " " $0 }
        END {
            if (match(content, /"version"[ \t]*:[ \t]*"[^"]*"/)) {
                v = substr(content, RSTART, RLENGTH)
                sub(/^"version"[ \t]*:[ \t]*"/, "", v); sub(/"$/, "", v)
                print v
            }
        }
    ' "${APP_DIR}/installed.json" 2>/dev/null
}

# Logs a single-line runtime environment stamp (model, firmware, kernel, host libc).
log_env() {
    collector="${APP_DIR}/tools/collect-diagnostics.sh"
    if [ -r "${collector}" ] && grep -q -- '--identity' "${collector}" 2>/dev/null; then
        info="$(sh "${collector}" --identity 2>/dev/null | tr '\n' '|' | sed 's/|$//; s/|/ | /g')"
    else
        libc_ver="$(getconf GNU_LIBC_VERSION 2>/dev/null || true)"
        info="Kernel and architecture: $(uname -srm 2>/dev/null || echo unknown) | host libc: ${libc_ver:-unknown}"
    fi
    [ -n "${info}" ] && log "env: ${info}"
}

# On signal crashes, capture filtered kernel fault/OOM lines.
probe_crash_context() {
    [ "${VERSO_NO_CRASH_PROBES:-0}" = 1 ] && return 0
    if command -v dmesg >/dev/null 2>&1; then
        dm="$(dmesg 2>/dev/null | grep -Ei 'verso|segfault|unhandled|alignment|out of memory|killed process' | tail -n 15 | cut -c 1-256)"
        if [ -n "${dm}" ]; then
            log "dmesg (filtered):"
            printf '%s\n' "${dm}" >>"${LOG}"
        fi
    fi
}

# Whether process $1 is a Verso launcher. A killed launcher's PID can be
# reused by something else; without /proc to tell, any live process counts.
launcher_alive() {
    case "$1" in '' | *[!0-9]*) return 1 ;; esac
    kill -0 "$1" 2>/dev/null || return 1
    [ -r "/proc/$1/cmdline" ] || return 0
    tr '\0' ' ' <"/proc/$1/cmdline" 2>/dev/null | grep -q verso
}

# Takes the launcher lock; returns 1 if another launcher holds it. The owner
# is prepared before claiming the lock, so even a kill at the instant of
# acquisition leaves a recoverable owner. A hard link is atomic on /tmp.
take_lock() {
    echo $$ >"${OWNERFILE}"
    ln "${OWNERFILE}" "${LOCKFILE}" 2>/dev/null && return 0
    # Serialise stale-lock removal: two contenders must not both decide that
    # an old owner died and remove each other's newly acquired lock. A
    # launcher killed inside this leaves the folder; after a minute it's
    # stale.
    recovery_made="$(stat -c %Y "${LOCKFILE}.recovery" 2>/dev/null)"
    if [ -n "${recovery_made}" ] && [ $(($(date +%s) - recovery_made)) -gt 60 ]; then
        rmdir "${LOCKFILE}.recovery" 2>/dev/null
    fi
    if mkdir "${LOCKFILE}.recovery" 2>/dev/null; then
        OWNER="$(cat "${LOCKFILE}" 2>/dev/null)"
        if [ -n "${OWNER}" ] && ! launcher_alive "${OWNER}"; then
            rm -f "${LOCKFILE}"
        fi
        rmdir "${LOCKFILE}.recovery" 2>/dev/null || true
    fi
    ln "${OWNERFILE}" "${LOCKFILE}" 2>/dev/null && return 0
    log "Verso is already running or its launcher lock needs cleanup"
    rm -f "${SELF}" "${OWNERFILE}"
    return 1
}

release_lock() {
    if [ "$(cat "${LOCKFILE}" 2>/dev/null)" = "$$" ]; then
        rm -f "${LOCKFILE}"
    fi
    rm -f "${SELF}" "${OWNERFILE}"
}

# Starts a new log when it's grown big. Only after we own the launch: a
# refused second launch must leave the running process's log inode and the
# stream followed by deploy intact. 1 MiB keeps the 10,000 lines a problem
# report includes (about 110 bytes each) across this log and the old one.
rotate_log() {
    if [ -f "${LOG}" ] && [ "$(stat -c %s "${LOG}" 2>/dev/null || echo 0)" -gt 1048576 ]; then
        mv -f "${LOG}" "${LOG}.old"
    fi
}

# restore_fb MARKER OPTION WHAT: if Verso died with the framebuffer changed,
# puts back the value its marker holds with `verso OPTION`.
restore_fb() {
    [ -f "$1" ] || return 0
    orig="$(cat "$1" 2>/dev/null)"
    rm -f "$1"
    case "${orig}" in
        '' | *[!0-9]*) ;;
        *)
            "${APP_DIR}/verso" "$2" "${orig}" >>"${LOG}" 2>&1 || true
            log "restored framebuffer $3 to ${orig} after exit"
            ;;
    esac
}

# Puts back what Verso changed of the framebuffer, if it died before it could.
restore_framebuffer() {
    restore_fb "${FB_GRAYSCALE_MARKER}" --restore-fb-grayscale grayscale
    restore_fb "${FB_ROTATE_MARKER}" --restore-fb-rotate rotation
    restore_fb "${FB_BPP_MARKER}" --restore-fb-bpp depth
}

# --- Updates -----------------------------------------------------------------
#
# Verso stages an update in update/staged/ with plan.txt, the list of moves
# (crates/verso-update/src/stage.rs, Staged::plan_text), and staged.json
# written last. Installing moves each replaced file to previous/files/ and
# each staged file into place; going back moves them the other way. Each
# step checks what is on disk first, so a job cut short by a power loss is
# finished by running it again (scripts/test-launcher.sh cuts each step). The journal says which job was running: an
# empty file, journal-install, journal-rollback or journal-cleanup, renamed
# from one to the next, so it can never be half written.

# Writes a file durably: synced, then renamed into place.
write_file() {
    printf '%s\n' "$2" >"$1.tmp" && sync && mv -f "$1.tmp" "$1" && sync
}

# put_copy SRC DST: moves a file across an fscrypt encryption boundary
# (e.g. unencrypted verso/ <-> encrypted documents/) by copying into DST's
# folder first and renaming atomically within it. Dotfile + .tmp avoids
# Kindle indexing and is also cleaned on boot by userstore_common_utils.
put_copy() {
    tmp="${2%/*}/.${2##*/}.tmp"
    if { rm -f "${tmp}" && cp -p "$1" "${tmp}" && sync && mv -f "${tmp}" "$2"; } 2>>"${LOG}"; then
        rm -f "$1" 2>>"${LOG}"
    else
        rm -f "${tmp}" 2>/dev/null
        return 1
    fi
}

# put SRC DST: moves a file to DST, creating its folder. An empty folder
# where the file goes (one version's folder, another's file) is removed.
# Crossing the documents/ fscrypt boundary copies into DST's folder first;
# other moves try zero-copy rename and fall back to put_copy on error.
put() {
    mkdir -p "${2%/*}" 2>>"${LOG}" && { [ ! -d "$2" ] || rmdir "$2" 2>>"${LOG}"; } || return 1
    src_in_docs=0
    dst_in_docs=0
    case "$1" in "${ROOT}/documents/"*) src_in_docs=1 ;; esac
    case "$2" in "${ROOT}/documents/"*) dst_in_docs=1 ;; esac
    if [ "${src_in_docs}" != "${dst_in_docs}" ]; then
        put_copy "$1" "$2"
    else
        mv -f "$1" "$2" 2>>"${LOG}" || put_copy "$1" "$2"
    fi
}

# plan_value KEY FILE: a header value from a plan.
plan_value() {
    sed -n "s/^$1${TAB}//p" "$2" 2>/dev/null | head -n 1
}

# The job a journal names, if any; the furthest along if a rename left two.
journal_job() {
    for job in cleanup rollback install; do
        if [ -e "${UPDATE_DIR}/journal-${job}" ]; then
            echo "${job}"
            return
        fi
    done
}

set_journal() {
    job="$(journal_job)"
    if [ -z "${job}" ]; then
        : >"${UPDATE_DIR}/journal-$1" || return 1
    elif [ "${job}" != "$1" ]; then
        mv -f "${UPDATE_DIR}/journal-${job}" "${UPDATE_DIR}/journal-$1" || return 1
    fi
    sync
}

end_journal() {
    rm -f "${UPDATE_DIR}/journal-install" "${UPDATE_DIR}/journal-rollback" "${UPDATE_DIR}/journal-cleanup"
    sync
}

# Where the log ends now; a rollback note quotes what comes after.
mark_log() {
    LOG_SIZE="$(stat -c %s "${LOG}" 2>/dev/null || echo 0)"
}
LOG_SIZE=0

# Forward. Removed files go aside; new files are noted, so going back can
# remove them; then each staged file goes in and its old file aside: moved,
# or for a file Verso is started from ("replace"), copied first and the new
# one renamed over it, so its path is never empty.
install_moves() {
    plan="${PREVIOUS}/plan.txt"
    [ -f "${plan}" ] || return 1
    while IFS="${TAB}" read -r op a b; do
        if [ "${op}" = remove ] && [ -f "${ROOT}/${a}" ]; then
            put "${ROOT}/${a}" "${PREVIOUS}/files/${a}" || return 1
        fi
    done <"${plan}"
    while IFS="${TAB}" read -r op a b; do
        case "${op}" in install | replace) ;; *) continue ;; esac
        added="${PREVIOUS}/added/${b}"
        if [ -f "${ROOT}/${a}" ] && [ ! -f "${ROOT}/${b}" ] && [ ! -f "${PREVIOUS}/files/${b}" ]; then
            { mkdir -p "${added%/*}" && : >"${added}"; } 2>>"${LOG}" || return 1
        fi
    done <"${plan}"
    sync
    while IFS="${TAB}" read -r op a b; do
        case "${op}" in install | replace) ;; *) continue ;; esac
        [ -f "${ROOT}/${a}" ] || continue
        old="${PREVIOUS}/files/${b}"
        if [ -f "${ROOT}/${b}" ] && [ ! -f "${old}" ] && [ ! -f "${PREVIOUS}/added/${b}" ]; then
            if [ "${op}" = replace ]; then
                { mkdir -p "${old%/*}" && cp -p "${ROOT}/${b}" "${old}.tmp" && sync &&
                    mv -f "${old}.tmp" "${old}"; } 2>>"${LOG}" || return 1
            else
                put "${ROOT}/${b}" "${old}" || return 1
            fi
        fi
        put "${ROOT}/${a}" "${ROOT}/${b}" || return 1
    done <"${plan}"
}

# Back. Each old file is put back over the new one (skipping a still-staged
# file whose target already matches it, e.g. a read-only folder), new files
# are removed (leaving a directory that was never turned into a file), then
# the removed files come back.
rollback_moves() {
    plan="${PREVIOUS}/plan.txt"
    [ -f "${plan}" ] || return 1
    while IFS="${TAB}" read -r op a b; do
        case "${op}" in install | replace) ;; *) continue ;; esac
        old="${PREVIOUS}/files/${b}"
        added="${PREVIOUS}/added/${b}"
        if [ -f "${old}" ]; then
            if [ -f "${ROOT}/${a}" ] && [ -f "${ROOT}/${b}" ] && cmp -s "${old}" "${ROOT}/${b}" 2>/dev/null; then
                rm -f "${old}" 2>>"${LOG}" || return 1
            else
                put "${old}" "${ROOT}/${b}" || return 1
            fi
        elif [ -f "${added}" ]; then
            {
                { [ ! -f "${ROOT}/${b}" ] && [ ! -L "${ROOT}/${b}" ]; } || rm -f "${ROOT}/${b}"
            } 2>>"${LOG}" && rm -f "${added}" 2>>"${LOG}" || return 1
        fi
    done <"${plan}"
    while IFS="${TAB}" read -r op a b; do
        if [ "${op}" = remove ] && [ -f "${PREVIOUS}/files/${a}" ]; then
            put "${PREVIOUS}/files/${a}" "${ROOT}/${a}" || return 1
        fi
    done <"${plan}"
}

# Installs the staged update. Returns 0 when it did something (installed
# it, or failed and went back), 1 when there was nothing to install or it
# couldn't begin.
install_update() {
    [ -f "${STAGED}/staged.json" ] || return 1
    if [ "$(head -n 1 "${STAGED}/plan.txt" 2>/dev/null)" != "verso-plan${TAB}1" ]; then
        log "the staged update has no plan this launcher can read; removing it"
        rm -rf "${STAGED}"
        return 1
    fi
    # Every staged file must be there before anything moves: the moves take
    # a missing one for moved already. A power loss soon after staging can
    # lose files whose folders weren't written out yet.
    while IFS="${TAB}" read -r op a b; do
        case "${op}" in install | replace) ;; *) continue ;; esac
        if [ ! -f "${ROOT}/${a}" ]; then
            log "the staged update is missing ${a}; removing it"
            rm -rf "${STAGED}"
            return 1
        fi
    done <"${STAGED}/plan.txt"
    log "installing Verso $(plan_value version "${STAGED}/plan.txt")"
    mark_log
    # The files kept from the update before go now (left over, they would
    # pass for this update's old files). Until the journal exists nothing
    # has moved, so a power loss here just starts over.
    rm -rf "${PREVIOUS}" "${ROLLBACK}" "${ROLLBACK}.new" "${TRIAL}"
    if ! { [ ! -e "${PREVIOUS}" ] && mkdir -p "${PREVIOUS}" && cp "${STAGED}/plan.txt" "${PREVIOUS}/plan.txt" && sync &&
        set_journal install; }; then
        log "couldn't begin installing the update"
        rm -rf "${PREVIOUS}"
        return 1
    fi
    finish_install
    return 0
}

finish_install() {
    if ! install_moves; then
        log "switching the update in failed; going back"
        go_back install ""
        return
    fi
    sync
    # On trial until it has started (see run_verso); a version that can't be
    # on trial isn't run.
    if ! write_file "${TRIAL}" 0; then
        log "couldn't put the update on trial; going back"
        go_back install ""
        return
    fi
    # Past this point the update is in: nothing left may hold the journal
    # (and every launch with it). A staged folder left behind is refused
    # by the check above.
    rm -rf "${STAGED}" 2>>"${LOG}" || log "couldn't remove the staged update's folder"
    end_journal
    log "installed Verso $(plan_value version "${PREVIOUS}/plan.txt")"
}

# go_back REASON STATUS: moves the previous files back, notes why in
# rollback.json and forgets the previous files. REASON: exit (STATUS is the
# exit status), hang, interrupted, install or requested. Returns 1 if there
# was nothing to go back to, or if going back failed (the journal stays,
# and the next launch tries again).
go_back() {
    plan="${PREVIOUS}/plan.txt"
    if [ ! -f "${plan}" ]; then
        log "no previous version to go back to"
        rm -f "${TRIAL}"
        return 1
    fi
    from="$(plan_value version "${plan}")"
    to="$(plan_value from "${plan}")"
    rollback_note "$1" "$2" "${from}" "${to}" >"${ROLLBACK}.new"
    log "going back from Verso ${from} to ${to:-the previous version} ($1${2:+ $2})"
    # A later update staged on top of this version doesn't fit the old one.
    # (For a failed install, finish_cleanup removes staged/ once rollback finishes.)
    [ "$1" = install ] || rm -rf "${STAGED}"
    sync
    set_journal rollback || return 1
    finish_rollback
}

finish_rollback() {
    if ! rollback_moves; then
        log "going back failed; the next launch tries again"
        return 1
    fi
    sync
    set_journal cleanup && finish_cleanup
}

finish_cleanup() {
    if [ -f "${ROLLBACK}.new" ]; then
        mv -f "${ROLLBACK}.new" "${ROLLBACK}"
    fi
    # The old files are back. Only the trial and the plan must go, or a
    # later launch would go back again; the rest isn't worth holding the
    # journal (and every launch) for.
    rm -rf "${TRIAL}" "${TRIAL}.tmp" "${PREVIOUS}/plan.txt" || return 1
    rm -rf "${PREVIOUS}" "${STAGED}" 2>>"${LOG}" || log "couldn't remove all of the update's files"
    end_journal
    log "went back"
}

# rollback_note REASON STATUS FROM TO: rollback.json, with the end of the
# log since mark_log, as JSON strings.
rollback_note() {
    printf '{"format":1,"from":"%s","to":"%s","reason":"%s","status":%s,"time":%s,"log":[' \
        "$3" "$4" "$1" "${2:-null}" "$(date +%s)"
    tail -c +"$((LOG_SIZE + 1))" "${LOG}" 2>/dev/null | tail -n 20 | cut -c 1-300 |
        tr -d '\000-\011\013-\037' | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' | {
        sep=""
        while IFS= read -r line; do
            printf '%s"%s"' "${sep}" "${line}"
            sep=","
        done
    }
    printf ']}\n'
}

# Finishes a job a power loss cut short. Returns 1 if the files are in a
# state Verso can't start from.
recover() {
    job="$(journal_job)"
    [ -n "${job}" ] || return 0
    log "finishing an interrupted ${job}"
    mark_log
    case "${job}" in
        install) finish_install ;;
        rollback) finish_rollback ;;
        cleanup) finish_cleanup ;;
    esac
    [ -z "$(journal_job)" ]
}

# Before the first start: clear stale update state after a zip install, finish
# an interrupted job, go back from a version that didn't start twice in a row,
# install a staged update.
prepare() {
    if [ -f "${HAND_INSTALL}" ]; then
        log "installed from zip; clearing old update state"
        rm -rf "${STAGED}" "${UPDATE_DIR}/download" "${PREVIOUS}" "${TRIAL}" "${ROLLBACK}" "${ROLLBACK}.new" "${UPDATE_DIR}"/journal-*
        rm -f "${HAND_INSTALL}"
        sync
    fi
    recover || return 1
    if [ -f "${TRIAL}" ] && [ "$(cat "${TRIAL}" 2>/dev/null)" -ge 2 ] 2>/dev/null; then
        mark_log
        LOG_SIZE=0 # Quote the end of the log from the launches cut short.
        go_back interrupted "" || [ -z "$(journal_job)" ] || return 1
    fi
    if [ ! -f "${TRIAL}" ]; then
        install_update
        [ -z "$(journal_job)" ] || return 1
    fi
    return 0
}

# On trial: removes the trial once Verso creates the started marker, or
# stops Verso if it hasn't after START_TIMEOUT seconds.
watch_start() {
    trap - EXIT INT TERM HUP USR1 USR2
    i=0
    while kill -0 "${VERSO_PID}" 2>/dev/null; do
        if [ -f "${STARTED}" ]; then
            rm -f "${TRIAL}"
            sync
            log "the new version has started"
            exit 0
        fi
        if [ "${i}" -ge "${START_TIMEOUT}" ]; then
            log "the new version hasn't started after ${START_TIMEOUT} s; stopping it"
            : >"${HUNG}"
            kill -TERM "${VERSO_PID}" 2>/dev/null
            sleep 5
            kill -KILL "${VERSO_PID}" 2>/dev/null
            exit 0
        fi
        sleep 1
        i=$((i + 1))
    done
}

# Signal number to name for standard Linux signals.
signal_name() {
    case "$1" in
        1) echo SIGHUP ;;
        2) echo SIGINT ;;
        3) echo SIGQUIT ;;
        4) echo SIGILL ;;
        5) echo SIGTRAP ;;
        6) echo SIGABRT ;;
        7) echo SIGBUS ;;
        8) echo SIGFPE ;;
        9) echo SIGKILL ;;
        10) echo SIGUSR1 ;;
        11) echo SIGSEGV ;;
        12) echo SIGUSR2 ;;
        13) echo SIGPIPE ;;
        14) echo SIGALRM ;;
        15) echo SIGTERM ;;
        31) echo SIGSYS ;;
        *) echo "SIG$1" ;;
    esac
}

# Runs Verso until it exits; RC is its exit status. A version on trial
# counts an attempt first (a power loss during it counts too).
run_verso() {
    ON_TRIAL=no
    rm -f "${STARTED}" "${HUNG}"
    if [ -f "${TRIAL}" ]; then
        ON_TRIAL=yes
        ATTEMPTS="$(cat "${TRIAL}" 2>/dev/null)"
        case "${ATTEMPTS}" in '' | *[!0-9]*) ATTEMPTS=1 ;; esac
        ATTEMPTS=$((ATTEMPTS + 1))
        write_file "${TRIAL}" "${ATTEMPTS}"
        log "trying the new version (attempt ${ATTEMPTS})"
    fi
    mark_log
    VER="$(installed_version)"
    START_EPOCH="$(date +%s 2>/dev/null || echo 0)"
    log "starting Verso${VER:+ (${VER})}"
    VERSO_LOG_START="$(stat -c %s "${LOG}" 2>/dev/null || echo 0)"
    ./verso >>"${LOG}" 2>&1 &
    VERSO_PID=$!
    if [ "${ON_TRIAL}" = yes ]; then
        watch_start &
        WATCHER=$!
    fi
    # If we're asked to stop, pass it on to Verso and wait for it to finish, so
    # the device's UI never comes back while Verso is still drawing.
    trap 'kill -TERM "${VERSO_PID}" 2>/dev/null' INT TERM HUP
    while :; do
        wait "${VERSO_PID}"
        RC=$?
        kill -0 "${VERSO_PID}" 2>/dev/null || break
    done
    trap 'exit 1' INT TERM HUP
    if [ -n "${WATCHER}" ]; then
        # It ends once Verso has started, and its PID may be another's now.
        launcher_alive "${WATCHER}" && kill "${WATCHER}" 2>/dev/null
        wait "${WATCHER}" 2>/dev/null
        WATCHER=""
    fi
    VERSO_PID=""
    END_EPOCH="$(date +%s 2>/dev/null || echo 0)"
    ELAPSED=$((END_EPOCH - START_EPOCH))
    [ "${ELAPSED}" -lt 0 ] && ELAPSED=0
    VERSO_LOG_END="$(stat -c %s "${LOG}" 2>/dev/null || echo 0)"
    VERSO_OUT_BYTES=$((VERSO_LOG_END - VERSO_LOG_START))
    [ "${VERSO_OUT_BYTES}" -lt 0 ] && VERSO_OUT_BYTES=0
    EXIT_KIND=crash
    EXIT_SIG=""
    if [ "${RC}" -gt 128 ] && [ "${RC}" -le 192 ]; then
        EXIT_SIG="$(signal_name $((RC - 128)))"
    fi
    case "${RC}" in
        0 | "${EXIT_INSTALL}" | "${EXIT_GO_BACK}" | "${EXIT_RESTART}" | "${EXIT_PASSCODE}")
            EXIT_KIND=bye
            ;;
        "${EXIT_UNSUPPORTED}")
            EXIT_KIND=unsupported
            ;;
        *)
            if tail -c +"$((LOG_SIZE + 1))" "${LOG}" 2>/dev/null | grep -E -q 'panicked at|panic:'; then
                EXIT_KIND=panic
            fi
            ;;
    esac
    if [ -n "${EXIT_SIG}" ]; then
        EXIT_DESC="${EXIT_KIND} (${EXIT_SIG}, code ${RC})"
    else
        EXIT_DESC="${EXIT_KIND} (code ${RC})"
    fi
    log "Verso ended: ${EXIT_DESC} (after ${ELAPSED}s, ${VERSO_OUT_BYTES}B logged)"
    if [ "${EXIT_KIND}" = crash ] || [ "${EXIT_KIND}" = panic ]; then
        [ -n "${EXIT_SIG}" ] && probe_crash_context
        if [ -f "${APP_DIR}/tools/report.sh" ]; then
            CRASH_FILE="$(VERSO_STORAGE_ROOT="${ROOT}" sh "${APP_DIR}/tools/report.sh" crash "${EXIT_DESC}" 2>>"${LOG}")"
            [ -n "${CRASH_FILE}" ] && log "saved crash report: ${CRASH_FILE}"
        fi
    fi
    # Verso said on screen why it can't run here. Save the hardware facts and
    # leave the message up long enough to read before the device's UI returns.
    if [ "${EXIT_KIND}" = unsupported ]; then
        save_report
        sleep "${REFUSAL_WAIT}"
    fi
}

# Says if the session before this one had no end, and whether the device has
# restarted since (a forced restart or an empty battery, not just a launcher
# that was killed). Leaves the same marker for the next launch.
note_last_session() {
    boot=""
    read -r boot 2>/dev/null <"${BOOT_ID}"
    if [ -f "${RUNNING}" ]; then
        last_boot="" last_start=""
        read -r last_boot last_start 2>/dev/null <"${RUNNING}"
        since="unknown whether the ${DEVICE} restarted since"
        if [ -n "${boot}" ] && [ -n "${last_boot}" ]; then
            since="the ${DEVICE} has restarted since"
            [ "${boot}" = "${last_boot}" ] && since="the ${DEVICE} hasn't restarted since"
        fi
        log "the last session, started ${last_start:-at an unknown time}, has no end; ${since}"
    fi
    echo "${boot:-unknown} $(now)" 2>/dev/null >"${RUNNING}"
}

# Runs Verso until it ends for good: again after an update, going back or
# Restart to apply, and goes back from a new version that didn't start. RC is
# the last exit status.
run_loop() {
    RUNS=0
    while :; do
        run_verso
        RUNS=$((RUNS + 1))
        if [ "${ON_TRIAL}" = yes ] && [ -f "${TRIAL}" ]; then
            if [ -f "${STARTED}" ]; then
                rm -f "${TRIAL}"
            else
                REASON=exit
                [ -f "${HUNG}" ] && REASON=hang
                log "the new version didn't start"
                go_back "${REASON}" "${RC}" || break
                continue
            fi
        fi
        # Each one waited for the reader to unlock the device, so not a loop.
        if [ "${RC}" = "${EXIT_PASSCODE}" ]; then
            RUNS=$((RUNS - 1))
            unlock_with_device_ui && continue
            break
        fi
        # Restarts are for updates, going back and Restart to apply; never loop
        # on their own.
        [ "${RUNS}" -lt 8 ] || break
        case "${RC}" in
            "${EXIT_INSTALL}")
                if install_update; then
                    [ -z "$(journal_job)" ] && continue
                else
                    log "no update to install"
                fi
                ;;
            "${EXIT_GO_BACK}")
                mark_log
                go_back requested "" && continue
                ;;
            "${EXIT_RESTART}")
                # Verso saved nothing on the way out, so it reads data edited
                # by hand (over Wi-Fi transfer) when it starts again.
                log "restarting Verso"
                continue
                ;;
        esac
        break
    done
}
