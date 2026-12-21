#!/bin/sh
# Verso problem and crash report builder.
# Plain POSIX sh + BusyBox awk: runs on the Kindle even when Verso cannot start.
#
#   sh report.sh crash <ended-description>
#       Writes <root>/verso/reports/crash-<date>-<time>.txt (session header,
#       last 300 redacted log lines, how Verso ended) and keeps the newest 5.
#
#   sh report.sh report [--output FILE]
#       Writes <root>/verso/reports/report-<date>-<time>.txt (or FILE):
#         0. Sessions: how each started and ended, its timings, battery readings and frame checks
#         1. Verso version, commit and settings summary (no library folders/book names),
#            and what the sleep picture folder holds (counts, no names)
#         2. Update state (installed, previous, trial, last rollback)
#         3. Crash report list + newest crash report
#         4. Tail of verso.log and verso.log.old (up to 10,000 lines, redacted)
#         5. Hardware diagnostics (collect-diagnostics.sh)
#         6. /tmp space and the mDNS responder's log (names redacted, addresses kept)
#
# Environment overrides (simulator / tests):
#   VERSO_STORAGE_ROOT  replaces /mnt/us
#   VERSO_DATA          replaces <root>/verso/data
#   VERSO_COLLECTOR     replaces <tools>/collect-diagnostics.sh
#   VERSO_BOOKS         colon-separated library folders to redact in addition to settings

LC_ALL=C
export LC_ALL
PATH="/usr/sbin:/usr/bin:/sbin:/bin:${PATH}"
export PATH

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="${VERSO_STORAGE_ROOT:-/mnt/us}"
APP_DIR="${ROOT}/verso"
DATA_DIR="${VERSO_DATA:-${APP_DIR}/data}"
REPORTS_DIR="${APP_DIR}/reports"
UPDATE_DIR="${APP_DIR}/update"
LOG="${APP_DIR}/verso.log"
LOG_OLD="${APP_DIR}/verso.log.old"
SETTINGS="${DATA_DIR}/settings.json"
CATALOGS="${DATA_DIR}/catalogs.json"
INSTALLED="${APP_DIR}/installed.json"
COLLECTOR="${VERSO_COLLECTOR:-${SCRIPT_DIR}/collect-diagnostics.sh}"

usage() {
    printf '%s\n' \
        'Usage:' \
        '  sh report.sh crash <ended-description>' \
        '  sh report.sh report [--output FILE]'
}

if ! command -v awk >/dev/null 2>&1; then
    printf '%s\n' 'Cannot build report: awk is required.' >&2
    exit 1
fi

# Prints a unique filename under REPORTS_DIR with prefix $1 (crash or report).
# Suffixes use _02, _03, ... ('_' > '.' in ASCII) so lexicographic and mtime
# ordering both put newer files last.
unique_report_path() {
    prefix=$1
    stamp="$(date '+%Y%m%d-%H%M%S')"
    base="${REPORTS_DIR}/${prefix}-${stamp}"
    # Find the highest existing suffix for this timestamp so rotating out the
    # base file never lets a newer crash reuse an older lexicographical slot.
    max_n=0
    if [ -e "${base}.txt" ]; then
        max_n=1
    fi
    for existing in "${base}"_*.txt; do
        [ -e "${existing}" ] || continue
        suf="${existing#${base}_}"
        suf="${suf%.txt}"
        # Strip leading zeros safely in POSIX sh.
        suf="$(printf '%s' "${suf}" | sed 's/^0*//')"
        case "${suf}" in
            '' | *[!0-9]*) continue ;;
        esac
        if [ "${suf}" -gt "${max_n}" ]; then
            max_n="${suf}"
        fi
    done
    if [ "${max_n}" -eq 0 ]; then
        printf '%s.txt\n' "${base}"
    else
        printf '%s_%02d.txt\n' "${base}" "$((max_n + 1))"
    fi
}

# Extracts configured library folders (one per line) from settings.json,
# VERSO_BOOKS, and default Kindle/root paths.
library_roots() {
    if [ -r "${SETTINGS}" ]; then
        awk '
        function unescape(s,    out, i, c, n) {
            out = ""
            n = length(s)
            for (i = 1; i <= n; i++) {
                c = substr(s, i, 1)
                if (c == "\\" && i < n) {
                    i++
                    c = substr(s, i, 1)
                }
                out = out c
            }
            return out
        }
        { content = content "\n" $0 }
        END {
            # library_folders: [ "...", "..." ]
            rest = content
            if (match(rest, /"library_folders"[ \t\r\n]*:[ \t\r\n]*\[/)) {
                rest = substr(rest, RSTART + RLENGTH)
                # Walk until matching ] outside quotes
                in_str = 0; esc = 0; cur = ""
                n = length(rest)
                for (i = 1; i <= n; i++) {
                    c = substr(rest, i, 1)
                    if (in_str) {
                        if (esc) { cur = cur "\\" c; esc = 0 }
                        else if (c == "\\") { esc = 1 }
                        else if (c == "\"") {
                            p = unescape(cur)
                            if (p != "") print p
                            cur = ""
                            in_str = 0
                        } else { cur = cur c }
                    } else {
                        if (c == "\"") { in_str = 1; cur = "" }
                        else if (c == "]") { break }
                    }
                }
            }
            # Legacy library_folder: "..."
            rest = content
            if (match(rest, /"library_folder"[ \t\r\n]*:[ \t\r\n]*"/)) {
                rest = substr(rest, RSTART + RLENGTH)
                esc = 0; cur = ""
                n = length(rest)
                for (i = 1; i <= n; i++) {
                    c = substr(rest, i, 1)
                    if (esc) { cur = cur "\\" c; esc = 0 }
                    else if (c == "\\") { esc = 1 }
                    else if (c == "\"") {
                        p = unescape(cur)
                        if (p != "") print p
                        break
                    } else { cur = cur c }
                }
            }
        }
        ' "${SETTINGS}" 2>/dev/null
    fi
    if [ -n "${VERSO_BOOKS:-}" ]; then
        printf '%s\n' "${VERSO_BOOKS}" | tr ':' '\n'
    fi
    printf '%s\n' \
        "/mnt/us/documents" \
        "${ROOT}/documents"
}

# Extracts stored secrets (API keys, catalogue logins) from settings.json and
# catalogs.json so redact_stream scrubs them if they ever appear in logs or
# crash reports. catalogs.json itself is never copied into a report.
#
# Each secret is printed decoded (its JSON escapes resolved) AND in the
# escaped spellings it can take in a log line: the JSON form (\" \\ \/
# \n \r \t and \u00XX for other control characters) and the Rust Debug form
# (which spells other controls \u{...}). redact_stream matches on the
# original line only and never rescans its own replacements, so whichever
# spelling a log happens to use is scrubbed exactly once.
#
# Catalogue addresses, usernames and passwords are kept at any length: a
# short address still holds a key, and a short password or username is
# still a credential. The trade-off is that a very short one (a password
# of "a", a username of "us") also matches inside innocent words. That is
# contained by redact_stream: the structural pass runs first (so a JSON
# value is blanked whatever it holds), and the plain scan replaces each
# match once, in place, after the path logic has had its structural say --
# a book path is still recognised as a path, only its spelling loses the
# credential characters.
#
# The progress-sync logins (shared and Readest) keep their length floor
# of 4 (see below).
#
# One awk program reads whichever of the two files exists, the contents
# kept apart by FILENAME (the paths pass through the environment; they
# are not secrets), so the decoding helpers exist once. Secrets leave on
# stdout, one spelling per line, and redact_stream frames them onto its
# own stdin (see there): they never travel in the environment, argv or a
# file, whatever their total size.
stored_secrets() {
    set --
    if [ -r "${CATALOGS}" ]; then set -- "$@" "${CATALOGS}"; fi
    if [ -r "${SETTINGS}" ]; then set -- "$@" "${SETTINGS}"; fi
    [ "$#" -gt 0 ] || return 0
    VERSO_CATALOGS_PATH="${CATALOGS}" VERSO_SETTINGS_PATH="${SETTINGS}" awk '
    BEGIN {
        catalogs_path = ENVIRON["VERSO_CATALOGS_PATH"]
        settings_path = ENVIRON["VERSO_SETTINGS_PATH"]
    }
    function hexval(ch,    p) {
        # Table lookup, not arithmetic: awk converts a letter to 0, so
        # ch - 97 + 10 turned every a-f digit negative.
        if (ch == "") return -1
        p = index("0123456789abcdef", tolower(ch))
        return p ? p - 1 : -1
    }
    function utf8_of(cp,    b2) {
        if (cp < 128) return sprintf("%c", cp)
        if (cp < 2048) return sprintf("%c%c", 192 + int(cp / 64), 128 + (cp % 64))
        b2 = 128 + (int(cp / 64) % 64)
        return sprintf("%c%c%c", 224 + int(cp / 4096), b2, 128 + (cp % 64))
    }
    # Decodes a JSON string body (escapes still in it): \n \t \r \b \f
    # \" \\ \/ and \uXXXX; a surrogate pair combines and a lone
    # surrogate becomes U+FFFD, which can only over-redact.
    function decode(s,    out, i, j, n, c, cp, hv, lo) {
        out = ""; n = length(s)
        for (i = 1; i <= n; i++) {
            c = substr(s, i, 1)
            if (c == "\\" && i < n) {
                i++; c = substr(s, i, 1)
                if (c == "n") out = out "\n"
                else if (c == "t") out = out "\t"
                else if (c == "r") out = out "\r"
                else if (c == "b") out = out "\b"
                else if (c == "f") out = out "\f"
                else if (c == "u") {
                    cp = 0
                    for (j = 1; j <= 4; j++) {
                        hv = hexval(substr(s, i + j, 1))
                        if (hv < 0) { cp = -1; break }
                        cp = cp * 16 + hv
                    }
                    if (cp < 0) out = out "u"
                    else {
                        i += 4
                        if (cp >= 55296 && cp <= 56319 && substr(s, i + 1, 1) == "\\" && substr(s, i + 2, 1) == "u") {
                            lo = 0
                            for (j = 1; j <= 4; j++) {
                                hv = hexval(substr(s, i + 2 + j, 1))
                                if (hv < 0) { lo = -1; break }
                                lo = lo * 16 + hv
                            }
                            if (lo >= 56320 && lo <= 57343) {
                                out = out utf8_of(65536 + (cp - 55296) * 1024 + (lo - 56320))
                                i += 6
                            } else out = out utf8_of(65533)
                        }
                        else if (cp >= 55296 && cp <= 57343) out = out utf8_of(65533)
                        else out = out utf8_of(cp)
                    }
                }
                else out = out c
            }
            else out = out c
        }
        return out
    }
    # The spellings a decoded secret takes JSON-escaped and Debug-escaped,
    # joined by a record separator that cannot appear in either form.
    function escaped_forms(s,    e, d, i, k, n, c, cp) {
        e = ""; d = ""; n = length(s)
        for (i = 1; i <= n; i++) {
            c = substr(s, i, 1)
            if (c == "\\") { e = e "\\\\"; d = d "\\\\" }
            else if (c == "\"") { e = e "\\\""; d = d "\\\"" }
            else if (c == "/") { e = e "\\/"; d = d "/" }
            else if (c == "\n") { e = e "\\n"; d = d "\\n" }
            else if (c == "\r") { e = e "\\r"; d = d "\\r" }
            else if (c == "\t") { e = e "\\t"; d = d "\\t" }
            else if (c == "\b") { e = e "\\b"; d = d "\\b" }
            else if (c == "\f") { e = e "\\f"; d = d "\\f" }
            else if (c < " ") {
                cp = 0
                for (k = 1; k <= 31; k++) if (sprintf("%c", k) == c) { cp = k; break }
                e = e sprintf("\\u%04x", cp)
                d = d sprintf("\\u{%x}", cp)
            }
            else if (c == "\x27") { e = e c; d = d "\\" c }
            else { e = e c; d = d c }
        }
        return e "\x1e" d
    }
    function emit(v,    forms, n, parts) {
        if (v == "") return
        print v
        forms = escaped_forms(v)
        n = split(forms, parts, "\x1e")
        if (n >= 1 && parts[1] != "" && parts[1] != v) print parts[1]
        if (n >= 2 && parts[2] != "" && parts[2] != v && parts[2] != parts[1]) print parts[2]
    }
    # Prints every string value of key in x. A value whose closing quote
    # is missing (malformed JSON) ends the scan of that text: nothing
    # past it is trusted, and the scan always terminates.
    function values_in(x, key,    rest, esc, cur, n, i, c) {
        rest = x
        while (match(rest, "\"" key "\"[ \t\r\n]*:[ \t\r\n]*\"")) {
            rest = substr(rest, RSTART + RLENGTH)
            esc = 0; cur = ""
            n = length(rest)
            for (i = 1; i <= n; i++) {
                c = substr(rest, i, 1)
                if (esc) { cur = cur "\\" c; esc = 0 }
                else if (c == "\\") { esc = 1 }
                else if (c == "\"") {
                    emit(decode(cur))
                    rest = substr(rest, i + 1)
                    break
                } else { cur = cur c }
            }
            if (i > n) break
        }
    }
    # Prints the string after the first match of pattern (a key, its colon
    # and the opening quote) in s, when it has at least min characters.
    # An unterminated value prints nothing and returns at once.
    function value_at(s, pattern, min,    esc, cur, n, i, c, v) {
        if (!match(s, pattern)) return
        s = substr(s, RSTART + RLENGTH)
        esc = 0; cur = ""
        n = length(s)
        for (i = 1; i <= n; i++) {
            c = substr(s, i, 1)
            if (esc) { cur = cur "\\" c; esc = 0 }
            else if (c == "\\") { esc = 1 }
            else if (c == "\"") {
                v = decode(cur)
                if (v != "" && length(v) >= min) emit(v)
                return
            } else { cur = cur c }
        }
    }
    # The JSON object after the first match of pattern (a key, its colon and
    # the opening brace) in s, up to its matching brace: braces inside
    # strings are skipped. Unterminated, the rest of s.
    function object_at(s, pattern,    rest, n, i, c, depth, in_s, esc) {
        if (!match(s, pattern)) return ""
        rest = substr(s, RSTART + RLENGTH)
        depth = 1; in_s = 0; esc = 0
        n = length(rest)
        for (i = 1; i <= n; i++) {
            c = substr(rest, i, 1)
            if (in_s) {
                if (esc) esc = 0
                else if (c == "\\") esc = 1
                else if (c == "\"") in_s = 0
            } else if (c == "\"") in_s = 1
            else if (c == "{") depth++
            else if (c == "}") { depth--; if (depth == 0) break }
        }
        return substr(rest, 1, i)
    }
    # s with the first object after pattern removed, which includes its
    # matching brace; braces inside strings are skipped. Unterminated, s.
    function without_object(s, pattern,    start, rest, n, i, c, depth, in_s, esc) {
        if (!match(s, pattern)) return s
        start = RSTART
        rest = substr(s, RSTART + RLENGTH)
        depth = 1; in_s = 0; esc = 0
        n = length(rest)
        for (i = 1; i <= n; i++) {
            c = substr(rest, i, 1)
            if (in_s) {
                if (esc) esc = 0
                else if (c == "\\") esc = 1
                else if (c == "\"") in_s = 0
            } else if (c == "\"") in_s = 1
            else if (c == "{") depth++
            else if (c == "}") { depth--; if (depth == 0) break }
        }
        return substr(s, 1, start - 1) substr(rest, i + 1)
    }
    {
        if (FILENAME == catalogs_path) catalogs = catalogs "\n" $0
        else if (FILENAME == settings_path) settings = settings "\n" $0
    }
    END {
        # Catalogue addresses, usernames and passwords, at any length.
        if (catalogs != "") {
            values_in(catalogs, "url")
            values_in(catalogs, "username")
            values_in(catalogs, "password")
        }
        if (settings != "") {
            value_at(settings, "\"deepl_api_key\"[ \t\r\n]*:[ \t\r\n]*\"", 1)
            # The progress sync login. Values shorter than 4 characters are
            # left: they would blank out common words in every log line. The
            # address or username may hold a brace, so the object is scanned,
            # not matched. The separate Readest login is the nested object
            # and gets its own fields, leaving the shared ones scanned from
            # the rest whatever their order.
            login = object_at(settings, "\"progress_sync\"[ \t\r\n]*:[ \t\r\n]*[{]")
            if (login != "") {
                readest = object_at(login, "\"readest\"[ \t\r\n]*:[ \t\r\n]*[{]")
                if (readest != "") {
                    # "Readest" is the name of an account without one (sync.rs,
                    # READEST_FALLBACK_USERNAME): not a secret, and a word the
                    # log uses for the preset.
                    if (readest !~ /"username"[ \t\r\n]*:[ \t\r\n]*"Readest"/)
                        value_at(readest, "\"username\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
                    value_at(readest, "\"key\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
                    value_at(readest, "\"key_id\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
                }
                shared = without_object(login, "\"readest\"[ \t\r\n]*:[ \t\r\n]*[{]")
                value_at(shared, "\"address\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
                value_at(shared, "\"username\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
                value_at(shared, "\"key\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
            }
            # The calibre address and password, by the same rule. The
            # password may hold a brace, so the object is scanned, not
            # matched.
            calibre = object_at(settings, "\"calibre\"[ \t\r\n]*:[ \t\r\n]*[{]")
            if (calibre != "") {
                value_at(calibre, "\"address\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
                value_at(calibre, "\"password\"[ \t\r\n]*:[ \t\r\n]*\"", 4)
            }
        }
    }
    ' "$@" 2>/dev/null
}

# Redacts book paths, stored secrets and the device name on stdin -> stdout. A
# path is replaced by <book N>, numbered per stream by its spelling. Where a
# path ends is a guess, as names hold quotes, colons and arrows: when unsure,
# redact too much.
#
# Stored secrets (stored_secrets) and library roots reach the awk below on
# its stdin, ahead of the log itself, framed so neither can be mistaken for
# log text: roots as R<TAB> lines, secrets as S<TAB> lines (a decoded secret
# holding a newline arrives as its physical lines, each prefixed -- exactly
# the spellings the old split produced), then one end-mark line, then the
# log in the same pipeline. Secret material never travels in the
# environment, argv or a file: 50 in-limit catalogues expand to about
# 141 KiB of spellings, over the 128 KiB limit on a single environment
# string, which stopped awk starting at all ("Argument list too long")
# and left the report log section empty.
#
# redact_line runs structural redaction FIRST: the string value of a known
# secret key ("password", "username", "url", "address", "key",
# "deepl_api_key") in any JSON-looking fragment is blanked whatever it
# holds, so an escaped, encoded or merely unusual spelling cannot slip
# past the plain scan -- and a malformed fragment (an unterminated string)
# is passed through untouched rather than looped on. The plain secret
# scan then runs once, left to right, over the ORIGINAL line: it takes
# the earliest match (the longest secret there; secrets are sorted
# longest-first and duplicates are dropped on load), consumes it, and
# never rescans its output. A password of "a" therefore cannot loop on
# its own replacement "<redacted>", and a password contained in another
# secret loses to the longer match at the same position. Matches are
# found with index(): one C search per distinct secret over the
# unscanned stretch, not a test of every secret at every character.
redact_stream() {
    redact_header_end='verso-redact-header-end'
    {
        library_roots | awk '
        {
            sub(/[\/]+$/, "")
            if ($0 != "" && !seen[$0]++) printf "R\t%s\n", $0
        }
        '
        stored_secrets | awk '{ printf "S\t%s\n", $0 }'
        printf '%s\n' "${redact_header_end}"
        cat
    } | VERSO_STORAGE_ROOT_VALUE="${ROOT}" VERSO_REDACT_HEADER_END="${redact_header_end}" awk '
    BEGIN {
        storage_root = ENVIRON["VERSO_STORAGE_ROOT_VALUE"]
        header_end = ENVIRON["VERSO_REDACT_HEADER_END"]
        in_header = 1
        n_roots = 0
        n_secrets = 0
        storage[1] = "/mnt/us"
        n_storage = 1
        if (storage_root != storage[1]) storage[++n_storage] = storage_root
        # Every Kindle has this folder, so its own name tells nothing.
        for (i = 1; i <= n_storage; i++) plain[storage[i] "/documents"] = 1
        book_count = 0
        # JSON keys whose string values are secrets, for the structural pass.
        secret_key["password"] = 1
        secret_key["username"] = 1
        secret_key["url"] = 1
        secret_key["address"] = 1
        secret_key["key"] = 1
        secret_key["key_id"] = 1
        secret_key["deepl_api_key"] = 1
    }
    # Runs when the header end mark arrives: roots longest-first (nested
    # roots match first) and secrets longest-first, so the first hit at a
    # position is the longest match there (a catalogue URL holding a
    # username loses to the URL, and a password that is a substring of
    # another secret never wins over it).
    function finish_header(    i, j, key, t) {
        for (i = 2; i <= n_roots; i++) {
            key = roots[i]
            j = i - 1
            while (j >= 1 && length(roots[j]) < length(key)) {
                roots[j + 1] = roots[j]
                j--
            }
            roots[j + 1] = key
        }
        for (i = 2; i <= n_secrets; i++) {
            key = secrets[i]
            t = sec_len[i]
            j = i - 1
            while (j >= 1 && sec_len[j] < t) {
                secrets[j + 1] = secrets[j]
                sec_len[j + 1] = sec_len[j]
                j--
            }
            secrets[j + 1] = key
            sec_len[j + 1] = t
        }
    }
    # --- structural (JSON) redaction -------------------------------------
    # A hand scanner, not a regex: it walks the line once, tracking string
    # boundaries and escapes, so a secret containing "}" or ":" cannot
    # break out of its value, and a malformed fragment (no closing quote)
    # is copied through and ends the scan instead of looping.
    function hexval(ch,    p) {
        # Table lookup, not arithmetic: awk converts a letter to 0, so
        # ch - 97 + 10 turned every a-f digit negative.
        if (ch == "") return -1
        p = index("0123456789abcdef", tolower(ch))
        return p ? p - 1 : -1
    }
    function utf8_encode(cp,    b2) {
        if (cp < 128) return sprintf("%c", cp)
        if (cp < 2048) return sprintf("%c%c", 192 + int(cp / 64), 128 + (cp % 64))
        b2 = 128 + (int(cp / 64) % 64)
        return sprintf("%c%c%c", 224 + int(cp / 4096), b2, 128 + (cp % 64))
    }
    # Decodes the JSON string body in s from position 1 (escapes still in
    # it) far enough to recognise a key: \" \\ \/ \n \t \r \b \f \uXXXX.
    function json_decode(s,    out, i, j, n, c, cp, hv, lo) {
        out = ""; n = length(s)
        for (i = 1; i <= n; i++) {
            c = substr(s, i, 1)
            if (c == "\\" && i < n) {
                i++; c = substr(s, i, 1)
                if (c == "n") out = out "\n"
                else if (c == "t") out = out "\t"
                else if (c == "r") out = out "\r"
                else if (c == "b") out = out "\b"
                else if (c == "f") out = out "\f"
                else if (c == "u") {
                    cp = 0
                    for (j = 1; j <= 4; j++) {
                        hv = hexval(substr(s, i + j, 1))
                        if (hv < 0) { cp = -1; break }
                        cp = cp * 16 + hv
                    }
                    if (cp < 0) out = out "u"
                    else {
                        i += 4
                        if (cp >= 55296 && cp <= 56319 && substr(s, i + 1, 1) == "\\" && substr(s, i + 2, 1) == "u") {
                            lo = 0
                            for (j = 1; j <= 4; j++) {
                                hv = hexval(substr(s, i + 2 + j, 1))
                                if (hv < 0) { lo = -1; break }
                                lo = lo * 16 + hv
                            }
                            if (lo >= 56320 && lo <= 57343) {
                                out = out utf8_encode(65536 + (cp - 55296) * 1024 + (lo - 56320))
                                i += 6
                            } else out = out utf8_encode(65533)
                        }
                        else if (cp >= 55296 && cp <= 57343) out = out utf8_encode(65533)
                        else out = out utf8_encode(cp)
                    }
                }
                else out = out c
            }
            else out = out c
        }
        return out
    }
    # End offset (index of its closing quote) of the JSON string starting
    # at s[i] (a quote), or 0 when it never closes on this line. \uXXXX
    # cannot smuggle a quote: the backslash check consumes the escape.
    function string_end(s, i,    j, n) {
        n = length(s)
        for (j = i + 1; j <= n; j++) {
            cj = substr(s, j, 1)
            if (cj == "\\") j++
            else if (cj == "\"") return j
        }
        return 0
    }
    function structural_redact(line,    out, i, n, j, k, kend, vend, key) {
        out = ""; i = 1; n = length(line)
        while (i <= n) {
            # Plain text up to the next quote in one step: copying it a
            # character at a time made 10,000 log lines take seconds.
            if (substr(line, i, 1) != "\"") {
                j = index(substr(line, i), "\"")
                if (j == 0) { out = out substr(line, i); break }
                out = out substr(line, i, j - 1)
                i += j - 1
                continue
            }
            kend = string_end(line, i)
            if (kend == 0) { out = out substr(line, i); break }
            # A key is a string followed by optional space, ":", optional
            # space and a string value.
            k = kend + 1
            while (k <= n && substr(line, k, 1) ~ /[ \t]/) k++
            if (substr(line, k, 1) != ":") { out = out substr(line, i, kend - i + 1); i = kend + 1; continue }
            k++
            while (k <= n && substr(line, k, 1) ~ /[ \t]/) k++
            if (substr(line, k, 1) != "\"") { out = out substr(line, i, kend - i + 1); i = kend + 1; continue }
            vend = string_end(line, k)
            if (vend == 0) { out = out substr(line, i); break }
            key = json_decode(substr(line, i + 1, kend - i - 1))
            if (key in secret_key) {
                out = out substr(line, i, kend - i + 1) substr(line, kend + 1, k - kend - 1) "\"<redacted>\""
            } else {
                out = out substr(line, i, vend - i + 1)
            }
            i = vend + 1
        }
        return out
    }
    # First index >= from of a generated placeholder ("<redacted>" or a
    # well-formed "<book N>"), or 0. A "<book " not followed by digits and
    # ">" is ordinary text, so the search continues past it.
    function next_placeholder(s, from,    best, pos, rest_from) {
        best = 0
        pos = index(substr(s, from), "<redacted>")
        if (pos) best = from + pos - 1
        rest_from = from
        while (rest_from <= length(s)) {
            pos = index(substr(s, rest_from), "<book ")
            if (!pos) break
            pos += rest_from - 1
            if (match(substr(s, pos), /^<book [0-9]+>/)) {
                if (best == 0 || pos < best) best = pos
                break
            }
            rest_from = pos + 6
        }
        return best
    }
    # --- plain secret scan -------------------------------------------------
    # One left-to-right pass over the ORIGINAL line, driven by occurrences
    # rather than by testing every secret at every character: index() (one
    # C search per distinct secret) finds the earliest match in the
    # unscanned stretch, the longest secret there wins (secrets are sorted
    # longest-first), and the match is consumed. The output is never
    # rescanned, so a secret inside "<redacted>" (a password of "a", say)
    # cannot loop. A generated placeholder is copied verbatim when the
    # scan reaches it and no match is taken from inside one -- but a match
    # starting before it may run across it, as before. Returns the
    # rewritten line.
    function secret_scan(line,    out, i, n, k, slen, cand, best_pos, best_len, span_start) {
        out = ""; i = 1; n = length(line)
        while (i <= n) {
            if (substr(line, i, 1) == "<") {
                if (substr(line, i, 10) == "<redacted>") { out = out "<redacted>"; i += 10; continue }
                if (substr(line, i, 6) == "<book " && match(substr(line, i), /^<book [0-9]+>/)) {
                    out = out substr(line, i, RLENGTH); i += RLENGTH; continue
                }
            }
            span_start = next_placeholder(line, i + 1)
            best_pos = 0; best_len = 0
            for (k = 1; k <= n_secrets; k++) {
                slen = sec_len[k]
                cand = index(substr(line, i), secrets[k])
                if (!cand) continue
                cand += i - 1
                if (span_start && cand >= span_start) continue
                if (best_pos == 0 || cand < best_pos || (cand == best_pos && slen > best_len)) {
                    best_pos = cand; best_len = slen
                    # Longest-first: nothing later can beat a match at the
                    # cursor, only tie it.
                    if (best_pos == i) break
                }
            }
            if (best_pos == 0) {
                if (span_start) { out = out substr(line, i, span_start - i); i = span_start }
                else { out = out substr(line, i); break }
            } else {
                out = out substr(line, i, best_pos - i) "<redacted>"
                i = best_pos + best_len
            }
        }
        return out
    }
    function book_token(p) {
        if (!(p in book_id)) {
            book_count++
            book_id[p] = book_count
        }
        return "<book " book_id[p] ">"
    }
    # Finds the first path to redact in s. Sets at (0: none), at_len (its root)
    # and at_root ("" for the storage root, which counts on wide lines only).
    function find_path(s, wide,    i, pos, base, rest) {
        at = 0
        for (i = 1; i <= n_roots; i++) {
            pos = index(s, roots[i])
            if (pos > 0 && (at == 0 || pos < at)) {
                at = pos
                at_len = length(roots[i])
                at_root = roots[i]
            }
        }
        for (i = 1; wide && i <= n_storage; i++) {
            base = 0
            rest = s
            while ((pos = index(rest, storage[i] "/")) > 0) {
                pos += base
                base = pos + length(storage[i])
                rest = substr(s, base + 1)
                if (rest ~ /^(extensions\/)?verso([\/":]|$)/) continue
                if (at == 0 || pos < at) {
                    at = pos
                    at_len = length(storage[i])
                    at_root = ""
                }
                break
            }
        }
        return at
    }
    # Whether a library root stands alone, given the text after it.
    function is_bare(s, quoted) {
        if (quoted) return s ~ /^\\?"/
        return s == "" || s == "\r" || s ~ /^\\?"/ || s ~ /^: [^\/]*$/
    }
    # Last byte offset of case-folded `ext` in `low`, or 0 when absent.
    function last_ext_end(low, ext,    n, pos) {
        n = 0
        while ((pos = index(substr(low, n + 1), ext)) > 0) n += pos + length(ext) - 1
        return n
    }
    # The length of the path that s starts with; quoted: it follows a ".
    function path_end(s, quoted, wide,    i, n, c, low, pos) {
        n = length(s)
        if (quoted) {
            for (i = 1; i <= n; i++) {
                c = substr(s, i, 1)
                if (c == "\\") i++
                else if (c == "\"") return i - 1
            }
            return n
        }
        if (find_path(s, wide)) s = substr(s, 1, at - 1)
        # Files in the verso folder (crash-*.txt, report-*.txt) are not books: a path ends before them.
        for (i = 1; i <= n_storage; i++) {
            pos = index(s, storage[i] "/verso/")
            if (pos > 0) s = substr(s, 1, pos - 1)
        }
        # The last book extension (.fb2.zip as .fb2), with what extends it (.zip, .part) unless it is a folder.
        low = tolower(s)
        n = last_ext_end(low, ".epub")
        pos = last_ext_end(low, ".fb2"); if (pos > n) n = pos
        pos = last_ext_end(low, ".fbz"); if (pos > n) n = pos
        pos = last_ext_end(low, ".txt"); if (pos > n) n = pos
        pos = last_ext_end(low, ".pdf"); if (pos > n) n = pos
        pos = last_ext_end(low, ".cbz"); if (pos > n) n = pos
        pos = last_ext_end(low, ".cbt"); if (pos > n) n = pos
        pos = last_ext_end(low, ".markdown"); if (pos > n) n = pos
        pos = last_ext_end(low, ".md"); if (pos > n) n = pos
        if (n > 0) {
            while (substr(s, n + 1, 1) ~ /[A-Za-z0-9._-]/) n++
            if (substr(s, n + 1, 1) != "/") return n
        }
        # All of it, but for an OS error or the words between two paths.
        if (match(s, /: [^:\/]*\(os error [0-9]+\)[]",}]*$/)) return RSTART - 1
        if (match(s, / (→|to) $/)) return RSTART - 1
        return length(s)
    }
    function redact_line(line,    out, wide, root, after, len, quoted) {
        # Structural redaction first: a JSON secret value is blanked whatever
        # its spelling, before any pattern below can see it.
        line = structural_redact(line)
        # Never leak stored API keys or DeepL authorization headers.
        gsub(/DeepL-Auth-Key [^ \t"'\''\r\n]+/, "DeepL-Auth-Key <redacted>", line)
        # Never leak custom library folder lists in "library folders changed: [...]".
        if (index(line, "library folders changed:") > 0) {
            sub(/library folders changed: \[.*\]/, "library folders changed: [<redacted>]", line)
        }
        # Lines of earlier versions, kept in the log across updates: titles in
        # "book \"...\", authors \"...\", language ...", and names that are not
        # paths. The first arrow may be in the title; only the last one is
        # followed by a slash.
        if (index(line, "book \"") > 0 && index(line, ", authors \"") > 0 && index(line, ", language ") > 0) {
            sub(/book ".*", authors ".*", language /, "book <redacted>, language ", line)
        }
        sub(/web app: received .* → \//, "web app: received /", line)
        sub(/highlights zip entry .*\.md/, "highlights zip entry <redacted>", line)
        sub(/web app: refusing .* in \//, "web app: refusing a name in /", line)
        sub(/mDNS: advertising .*\.local/, "mDNS: advertising <redacted>", line)
        if (index(line, "Wi-Fi transfer: ") > 0) {
            sub(/ at Some\([0-9.]+\) as /, " at <redacted> as ", line)
            sub(/ as Some\(".*"\)/, " as <redacted>", line)
        }
        sub(/web app: preparing a connection from [^ ]+: /, "web app: preparing a connection: ", line)
        # crengine names what is inside a book ("Cannot open stream by name
        # images/..."), raw or %-encoded: the name is the tail of the line.
        sub(/Cannot open stream by name .*/, "Cannot open stream by name <redacted>", line)
        sub(/Cannot read archive contents from .*/, "Cannot read archive contents from <redacted>", line)
        sub(/Cannot open archive file .*/, "Cannot open archive file <redacted>", line)
        sub(/Cannot open coverpage image from .*/, "Cannot open coverpage image from <redacted>", line)
        # crengine cache files are named after the book ("Book_Name.epub.571d7876.0.cr3").
        if (index(line, ".cr3") > 0) {
            gsub(/[^ \t\/"]+\.cr3/, "<cache>", line)
        }
        # These name the files and folders of the user anywhere in the storage.
        # (Debug output may escape a folder so that it no longer matches its root.)
        wide = line ~ /web app: |\] listing \/|collection switch |open book removed: /
        out = ""
        while (find_path(line, wide)) {
            len = at_len
            root = at_root
            out = out substr(line, 1, at - 1)
            line = substr(line, at)
            after = substr(line, len + 1)
            quoted = substr(out, length(out)) == "\""
            if (root != "" && is_bare(after, quoted)) {
                out = out ((root in plain) ? root : "<library folder>")
            } else {
                len += path_end(after, quoted, wide)
                out = out book_token(substr(line, 1, len))
            }
            line = substr(line, len + 1)
        }
        out = out line
        # Plain stored secrets last, on the original line: paths have been
        # recognised (and numbered) already, so a one-letter password or a
        # "us" username can no longer break a storage path out of shape --
        # /mnt/us/documents stays /mnt/us/documents unless it literally
        # holds the credential, in which case its characters are blanked
        # in place and the path around them is untouched.
        return secret_scan(out)
    }
    in_header {
        if ($0 == header_end) {
            finish_header()
            in_header = 0
            next
        }
        # Roots and secrets arrive prefixed. Any other header line is taken
        # as a secret too, failing closed (over-redact rather than leak);
        # that also keeps a decoded secret holding a newline working
        # through its physical lines.
        if (substr($0, 1, 2) == "R\t") {
            v = substr($0, 3)
            k = "r" v
            if (v != "" && !(k in seen_root)) {
                seen_root[k] = 1
                roots[++n_roots] = v
            }
            next
        }
        v = (substr($0, 1, 2) == "S\t") ? substr($0, 3) : $0
        k = "s" v
        if (v != "" && !(k in seen_secret)) {
            # The "s" prefix stops numeric-looking secrets ("007", "7")
            # collapsing into one number index.
            seen_secret[k] = 1
            n_secrets++
            secrets[n_secrets] = v
            sec_len[n_secrets] = length(v)
        }
        next
    }
    !in_header { print redact_line($0) }
    '
}

# Extracts the last === Verso session === ... === end session === block from
# verso.log (plus any "session frontlight:" and "session motion sensor:" lines
# logged after it).
extract_session_header() {
    if [ ! -r "${LOG}" ]; then
        printf '%s\n' '[no verso.log found]'
        return
    fi
    awk '
        /=== Verso session ===/ {
            in_block = 1
            block = $0
            frontlight = ""
            motion = ""
            next
        }
        in_block {
            block = block "\n" $0
            if (/=== end session ===/) {
                in_block = 0
            }
            next
        }
        /session frontlight:/ {
            frontlight = $0
        }
        /session motion sensor:/ {
            motion = $0
        }
        END {
            if (block != "") {
                print block
                if (frontlight != "") print frontlight
                if (motion != "") print motion
            } else {
                print "[no session header found in verso.log]"
            }
        }
    ' "${LOG}" 2>/dev/null
}

# Extracts the last "version: ..." line from verso.log (including indented continuation lines).
last_session_version() {
    if [ -r "${LOG}" ]; then
        awk '/^[ \t]*version: / {
            v = $0
            sub(/^[ \t]*version: /, "", v)
        } END { if (v != "") print v }' "${LOG}" 2>/dev/null
    fi
}

# Prints a safe summary of settings.json with library_folders, library_folder,
# catalog_folder and hostname omitted.
settings_summary() {
    if [ ! -r "${SETTINGS}" ]; then
        printf '%s\n' '[no settings.json found]'
        return
    fi
    awk '
    { content = content "\n" $0 }
    END {
        # Strip library_folders ([...]) and library_folder ("...") and hostname ("...").
        # Walk character by character at depth 1 of the root JSON object so we
        # never depend on formatting (pretty vs compact) and never leak paths.
        n = length(content)
        i = 1
        while (i <= n && substr(content, i, 1) != "{") i++
        if (i > n) { print "[unreadable settings.json]"; exit }
        i++
        printed = 0
        while (i <= n) {
            # Skip whitespace and commas
            while (i <= n && substr(content, i, 1) ~ /[ \t\r\n,]/) i++
            if (i > n || substr(content, i, 1) == "}") break
            # Read key string
            if (substr(content, i, 1) != "\"") break
            i++
            key = ""; esc = 0
            while (i <= n) {
                c = substr(content, i, 1); i++
                if (esc) { key = key c; esc = 0 }
                else if (c == "\\") { esc = 1 }
                else if (c == "\"") { break }
                else { key = key c }
            }
            while (i <= n && substr(content, i, 1) ~ /[ \t\r\n:]/) i++
            # Read value (balanced {}, [], "", or primitive)
            val_start = i
            c = substr(content, i, 1)
            if (c == "{" || c == "[") {
                open_c = c
                close_c = (c == "{") ? "}" : "]"
                depth = 0; in_s = 0; esc = 0
                while (i <= n) {
                    ch = substr(content, i, 1); i++
                    if (in_s) {
                        if (esc) esc = 0
                        else if (ch == "\\") esc = 1
                        else if (ch == "\"") in_s = 0
                    } else {
                        if (ch == "\"") in_s = 1
                        else if (ch == open_c) depth++
                        else if (ch == close_c) { depth--; if (depth == 0) break }
                    }
                }
            } else if (c == "\"") {
                i++; esc = 0
                while (i <= n) {
                    ch = substr(content, i, 1); i++
                    if (esc) esc = 0
                    else if (ch == "\\") esc = 1
                    else if (ch == "\"") break
                }
            } else {
                while (i <= n && substr(content, i, 1) !~ /[,}\r\n]/) i++
            }
            val = substr(content, val_start, i - val_start)
            gsub(/[ \t\r\n]+/, " ", val)
            sub(/^ /, "", val); sub(/ $/, "", val)
            if (key == "deepl_api_key") {
                if (val != "null" && val != "\"\"") {
                    printf "  %s: <redacted>\n", key
                    printed++
                }
                continue
            }
            if (key == "progress_sync") {
                # The switches and preset only: never the address, username or keys.
                shown = ""
                sync_n = split("on check send send_every wifi preset matching send_details", sync_names, " ")
                for (sync_f = 1; sync_f <= sync_n; sync_f++) {
                    if (match(val, "\"" sync_names[sync_f] "\" ?: ?(\"[a-z0-9_]*\"|true|false|[0-9]+)")) {
                        shown = shown (shown == "" ? "" : ", ") substr(val, RSTART, RLENGTH)
                    }
                }
                # Newer settings keep a switch per preset. Report only the active one.
                if (match(val, /"preset" ?: ?"(book_orbit|koreader|crosspoint|readest|other)"/)) {
                    preset = substr(val, RSTART, RLENGTH)
                    sub(/^.*: ?/, "", preset)
                    if (match(val, /"send_details" ?: ?[{][^}]*[}]/)) {
                        details = substr(val, RSTART, RLENGTH)
                        if (match(details, preset " ?: ?(true|false)")) {
                            flag = substr(details, RSTART, RLENGTH)
                            sub(/^.*: ?/, "", flag)
                            shown = shown ", \"send_details\": " flag
                        }
                    }
                }
                printf "  %s: {%s} (address, username and key redacted)\n", key, shown
                printed++
                continue
            }
            if (key == "calibre") {
                # Whether each is set, never the address, password or folder.
                shown = ""
                calibre_n = split("address password folder", calibre_names, " ")
                for (calibre_f = 1; calibre_f <= calibre_n; calibre_f++) {
                    set = match(val, "\"" calibre_names[calibre_f] "\" ?: ?\"[^\"]")
                    shown = shown (shown == "" ? "" : ", ") calibre_names[calibre_f] " " (set ? "set" : "unset")
                }
                printf "  %s: {%s}\n", key, shown
                printed++
                continue
            }
            if (key == "library_folders" || key == "library_folder" || key == "catalog_folder" || key == "hostname") {
                continue
            }
            printf "  %s: %s\n", key, val
            printed++
        }
        if (printed == 0) print "[empty settings.json]"
    }
    ' "${SETTINGS}" 2>/dev/null
}

# Prints a readable summary of installed.json.
# What verso/sleep holds, as counts only: Verso uses the top level's
# files, so subfolders and dotfiles explain "no pictures ready".
sleep_folder_summary() {
    dir="${APP_DIR}/sleep"
    if [ ! -d "${dir}" ]; then
        printf '%s\n' 'Sleep folder: [missing]'
        return
    fi
    jpeg=0 png=0 other=0 dot=0 subs=0 inside=0
    for f in "${dir}"/* "${dir}"/.[!.]* "${dir}"/..?*; do
        [ -e "${f}" ] || [ -L "${f}" ] || continue
        name="${f##*/}"
        case "${name}" in
            .*) dot=$((dot + 1)); continue ;;
        esac
        if [ -d "${f}" ]; then
            subs=$((subs + 1))
            n="$(find "${f}" -type f 2>/dev/null | wc -l | tr -d ' ')"
            inside=$((inside + ${n:-0}))
            continue
        fi
        case "${name}" in
            *.[jJ][pP][gG] | *.[jJ][pP][eE][gG]) jpeg=$((jpeg + 1)) ;;
            *.[pP][nN][gG]) png=$((png + 1)) ;;
            *) other=$((other + 1)) ;;
        esac
    done
    printf 'Sleep folder (counts only): %s JPEG, %s PNG, %s other; %s dotfile(s); %s subfolder(s) holding %s file(s)\n' \
        "${jpeg}" "${png}" "${other}" "${dot}" "${subs}" "${inside}"
}

installed_summary() {
    if [ ! -r "${INSTALLED}" ]; then
        printf '%s\n' '[no installed.json found]'
        return
    fi
    awk '
        { content = content " " $0 }
        END {
            if (match(content, /"version"[ \t]*:[ \t]*"[^"]*"/)) {
                v = substr(content, RSTART, RLENGTH)
                sub(/^"version"[ \t]*:[ \t]*"/, "", v); sub(/"$/, "", v)
                printf "Installed version: %s\n", v
            }
            if (match(content, /"dev"[ \t]*:[ \t]*(true|false)/)) {
                d = substr(content, RSTART, RLENGTH)
                sub(/^"dev"[ \t]*:[ \t]*/, "", d)
                printf "Dev install: %s\n", d
            }
        }
    ' "${INSTALLED}" 2>/dev/null
}

# Tails up to $1 lines across verso.log.old and verso.log combined.
combined_log_tail() {
    limit=$1
    if [ ! -r "${LOG}" ] && [ ! -r "${LOG_OLD}" ]; then
        printf '%s\n' '[no log files found]'
        return
    fi
    cur_lines=0
    if [ -r "${LOG}" ]; then
        cur_lines="$(wc -l <"${LOG}" 2>/dev/null | tr -d ' ')"
        case "${cur_lines}" in '' | *[!0-9]*) cur_lines=0 ;; esac
    fi
    if [ "${cur_lines}" -ge "${limit}" ]; then
        tail -n "${limit}" "${LOG}" 2>/dev/null
    else
        rem=$((limit - cur_lines))
        if [ -r "${LOG_OLD}" ] && [ "${rem}" -gt 0 ]; then
            printf '%s\n' '--- verso.log.old ---'
            tail -n "${rem}" "${LOG_OLD}" 2>/dev/null
        fi
        if [ -r "${LOG}" ]; then
            printf '%s\n' '--- verso.log ---'
            cat "${LOG}" 2>/dev/null
        fi
    fi
}

# The lines that tell sessions apart and how each went, from both logs.
session_lines() {
    for f in "${LOG_OLD}" "${LOG}"; do
        [ -r "${f}" ] && grep -E ' launcher: (request from|launched from|the last session|active app|starting Verso|Verso ended|.*not starting)|\] (perf:|battery:|first frame on screen|frame check|first touch|(remote|page buttons) [^:]*: ([0-9]+ forward|first |left to ))' "${f}" 2>/dev/null
    done | tail -n 60
}

# Lists crash-*.txt files, newest first.
list_crash_reports() {
    [ -d "${REPORTS_DIR}" ] || return 0
    # Use ls -1t for mtime order; sort ties by name descending via awk if needed.
    # Since filenames have YYYYMMDD-HHMMSS[_NN], reverse lexicographical order
    # matches chronological order reliably even when mtimes are identical.
    (cd "${REPORTS_DIR}" 2>/dev/null && for f in crash-*.txt; do
        [ -f "${f}" ] || continue
        printf '%s\n' "${f}"
    done) | sort -r
}

# Keeps the newest 5 crash-*.txt files.
rotate_crash_reports() {
    count=0
    list_crash_reports | while IFS= read -r f; do
        [ -n "${f}" ] || continue
        count=$((count + 1))
        if [ "${count}" -gt 5 ]; then
            rm -f "${REPORTS_DIR}/${f}" 2>/dev/null
        fi
    done
}

# Prints a brief non-PII device/ABI summary (Kindle model code, firmware,
# kernel, libc). Delegates to collect-diagnostics.sh --identity when available.
device_identity() {
    if [ -r "${COLLECTOR}" ] && grep -q -- '--identity' "${COLLECTOR}" 2>/dev/null; then
        sh "${COLLECTOR}" --identity 2>/dev/null && return
    fi
    printf 'Kernel and architecture: %s\n' "$(uname -srm 2>/dev/null || printf '[unavailable]')"
    libc_ver="$(getconf GNU_LIBC_VERSION 2>/dev/null || true)"
    printf 'host libc: %s\n' "${libc_ver:-[unavailable]}"
}

do_crash() {
    ended="$1"
    mkdir -p "${REPORTS_DIR}" || exit 1
    out="$(unique_report_path crash)"
    tmp="${out}.tmp"
    {
        printf '%s\n' 'Verso crash report - format 2'
        printf 'Created: %s (log times are UTC)\n' "$(date '+%Y-%m-%d %H:%M:%S %z')"
        printf 'Ended: %s\n' "${ended}"
        installed_summary
        printf '\n== Device identity ==\n'
        device_identity
        printf '\n== Session header ==\n'
        extract_session_header
        printf '\n== Last 300 log lines (book names redacted) ==\n'
        if [ -r "${LOG}" ]; then
            tail -n 300 "${LOG}" 2>/dev/null | redact_stream
        else
            printf '%s\n' '[no verso.log found]'
        fi
    } >"${tmp}" && mv -f "${tmp}" "${out}" || {
        rm -f "${tmp}"
        exit 1
    }
    rotate_crash_reports
    printf '%s\n' "${out}"
}

do_report() {
    out="$1"
    if [ -z "${out}" ]; then
        mkdir -p "${REPORTS_DIR}" || exit 1
        out="$(unique_report_path report)"
    else
        mkdir -p "$(dirname "${out}")" || exit 1
    fi
    tmp="${out}.tmp"
    TAB="$(printf '\t')"
    {
        printf '%s\n' \
            'Verso problem report - format 1' \
            "Created: $(date '+%Y-%m-%d %H:%M:%S %z') (log times are UTC)" \
            'Review this file before sharing. Book paths under your library folders have been replaced with <book N>; local network addresses are kept.'

        printf '\n== Sessions (newest last) ==\n'
        session_lines | redact_stream

        printf '\n== 1. Verso version and settings ==\n'
        installed_summary
        sess_ver="$(last_session_version)"
        printf 'Last session version: %s\n' "${sess_ver:-unknown}"
        device_identity
        printf 'Settings (library folders and book names omitted):\n'
        settings_summary
        sleep_folder_summary

        printf '\n== 2. Update state ==\n'
        installed_summary
        if [ -r "${UPDATE_DIR}/previous/plan.txt" ]; then
            prev_ver="$(sed -n "s/^from${TAB}//p" "${UPDATE_DIR}/previous/plan.txt" 2>/dev/null | head -n 1)"
            printf 'Previous version (available to go back): %s\n' "${prev_ver:-unknown}"
        else
            printf '%s\n' 'Previous version: none'
        fi
        if [ -r "${UPDATE_DIR}/trial" ]; then
            printf 'Trial attempts: %s\n' "$(cat "${UPDATE_DIR}/trial" 2>/dev/null)"
        else
            printf '%s\n' 'Trial: none'
        fi
        if [ -r "${UPDATE_DIR}/rollback.json" ]; then
            printf '%s\n' 'Last rollback:'
            # One log line a line, so that a path ends with its own.
            awk '{ gsub(/","/, "\",\n\""); print }' "${UPDATE_DIR}/rollback.json" | redact_stream
        else
            printf '%s\n' 'Last rollback: none'
        fi

        printf '\n== 3. Crash reports ==\n'
        crashes="$(list_crash_reports)"
        if [ -z "${crashes}" ]; then
            printf '%s\n' '[none]'
        else
            printf '%s\n' "${crashes}" | while IFS= read -r cf; do
                [ -n "${cf}" ] || continue
                sz="$(wc -c <"${REPORTS_DIR}/${cf}" 2>/dev/null | tr -d ' ')"
                printf '  %s (%s bytes)\n' "${cf}" "${sz:-?}"
            done
            newest="$(printf '%s\n' "${crashes}" | head -n 1)"
            if [ -n "${newest}" ] && [ -r "${REPORTS_DIR}/${newest}" ]; then
                printf '\n--- Newest crash report: %s ---\n' "${newest}"
                # Format 1 cut titles in half, which can't be redacted any more.
                awk '
                    NR == 1 { old = / format 1$/ }
                    { print }
                    old && /^== Last / { print "[left out: written by an earlier version]"; exit }
                ' "${REPORTS_DIR}/${newest}" 2>/dev/null | redact_stream
            fi
        fi

        printf '\n== 4. Logs (up to 10000 lines, book names redacted) ==\n'
        combined_log_tail 10000 | redact_stream

        printf '\n== 5. Hardware diagnostics ==\n'
        if [ -r "${COLLECTOR}" ]; then
            sh "${COLLECTOR}" 2>/dev/null || printf '%s\n' '[collect-diagnostics.sh failed]'
        else
            printf '[collect-diagnostics.sh not found at %s]\n' "${COLLECTOR}"
        fi

        # A full /tmp stops the mDNS responder.
        printf '\n== 6. /tmp and the mDNS responder ==\n'
        df -k /tmp 2>/dev/null || printf '%s\n' '[df failed]'
        if [ -r /tmp/verso-mdns.log ]; then
            printf '%s\n' '--- /tmp/verso-mdns.log (last 40 lines) ---'
            tail -n 40 /tmp/verso-mdns.log 2>/dev/null |
                sed -e 's/[A-Za-z0-9-]*\.local/<name>.local/g'
        else
            printf '%s\n' '[no /tmp/verso-mdns.log]'
        fi

        printf '\n== End of problem report ==\n'
    } >"${tmp}" && mv -f "${tmp}" "${out}" || {
        rm -f "${tmp}"
        exit 1
    }
    if [ -d "${APP_DIR}" ]; then
        printf '%s report: created %s\n' "$(date -u '+%Y-%m-%dT%H:%M:%SZ')" "${out}" >>"${LOG}" 2>/dev/null || true
    fi
    printf '%s\n' "${out}"
}

case "${1:-}" in
    crash)
        shift
        do_crash "${1:-crash}"
        ;;
    report)
        shift
        out_file=""
        if [ "${1:-}" = "--output" ]; then
            out_file="${2:-}"
            [ -n "${out_file}" ] || { usage >&2; exit 2; }
        elif [ -n "${1:-}" ]; then
            usage >&2
            exit 2
        fi
        do_report "${out_file}"
        ;;
    -h|--help)
        usage
        exit 0
        ;;
    *)
        usage >&2
        exit 2
        ;;
esac
