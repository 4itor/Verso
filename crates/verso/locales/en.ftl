### Verso UI Localization (English)
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = English
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = .

## Common Actions & Switches

action-cancel = Cancel
action-done = Done
action-ok = OK
action-reset-default = Reset to default
action-save = Save
common-cancel = Cancel
common-cancelling = Cancelling…
common-close = Close
common-details = Details
common-ok = OK
common-try-again = Try again
switch-off = Off
switch-on = On

## Shared Formatting: Months & Dates

month-short-1 = Jan
month-short-2 = Feb
month-short-3 = Mar
month-short-4 = Apr
month-short-5 = May
month-short-6 = Jun
month-short-7 = Jul
month-short-8 = Aug
month-short-9 = Sep
month-short-10 = Oct
month-short-11 = Nov
month-short-12 = Dec
month-long-1 = January
month-long-2 = February
month-long-3 = March
month-long-4 = April
month-long-5 = May
month-long-6 = June
month-long-7 = July
month-long-8 = August
month-long-9 = September
month-long-10 = October
month-long-11 = November
month-long-12 = December
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = January
month-genitive-2 = February
month-genitive-3 = March
month-genitive-4 = April
month-genitive-5 = May
month-genitive-6 = June
month-genitive-7 = July
month-genitive-8 = August
month-genitive-9 = September
month-genitive-10 = October
month-genitive-11 = November
month-genitive-12 = December
date-release = { $day } { $month } { $year }
clock-date = { $day } { $month } { $year }
clock-date-short = { $day } { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } AM
clock-pm = { $time } PM
clock-since-today = today at { $time }
clock-since-yesterday = yesterday at { $time }
clock-since-month-day = on { $day } { $month }
clock-since-date = on { $day } { $month } { $year }
clock-ago-today = today
clock-ago-yesterday = yesterday
clock-ago-days =
    { $count ->
        [one] { $count } day ago
       *[other] { $count } days ago
    }

## Shared Formatting: Durations, Sizes & Domain Labels

duration-under-min = < 1 min
duration-min = { $minutes } min
duration-hours = { $hours } h
duration-hours-min = { $hours } h { $minutes } min
size-gb = { $value } GB
size-mb = { $value } MB
book-series-number = { $series } · Book { $number }
browse-folders = Folders
browse-all-books = All books
browse-authors = Authors
browse-series = Series
browse-genres = Genres
browse-status = Status
browse-count-folders =
    { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
browse-count-books =
    { $count ->
        [one] { $count } book
       *[other] { $count } books
    }
browse-count-authors =
    { $count ->
        [one] { $count } author
       *[other] { $count } authors
    }
browse-count-series =
    { $count ->
        [one] { $count } series
       *[other] { $count } series
    }
browse-count-genres =
    { $count ->
        [one] { $count } genre
       *[other] { $count } genres
    }
browse-count-groups =
    { $count ->
        [one] { $count } group
       *[other] { $count } groups
    }
status-reading = Reading
status-unread = Unread
status-finished = Finished
status-did-not-finish = Did not finish
library-unknown-author = Unknown author
library-standalones = Standalones
library-count-standalones =
    { $count ->
        [one] { $count } standalone
       *[other] { $count } standalones
    }
library-language-unknown = Unknown
library-language-detected = { $language } (detected)
library-language-detected-tagged = { $language } (detected; tagged { $tagged })
language-name-af = Afrikaans
language-name-ak = Akan
language-name-sq = Albanian
language-name-am = Amharic
language-name-ar = Arabic
language-name-hy = Armenian
language-name-az = Azerbaijani
language-name-eu = Basque
language-name-be = Belarusian
language-name-bn = Bengali
language-name-bs = Bosnian
language-name-br = Breton
language-name-bg = Bulgarian
language-name-my = Burmese
language-name-ca = Catalan
language-name-zh = Chinese
language-name-hr = Croatian
language-name-cs = Czech
language-name-da = Danish
language-name-nl = Dutch
language-name-en = English
language-name-eo = Esperanto
language-name-et = Estonian
language-name-fo = Faroese
language-name-fi = Finnish
language-name-fr = French
language-name-fy = Frisian
language-name-gl = Galician
language-name-ka = Georgian
language-name-de = German
language-name-el = Greek
language-name-gu = Gujarati
language-name-he = Hebrew
language-name-hi = Hindi
language-name-hu = Hungarian
language-name-is = Icelandic
language-name-id = Indonesian
language-name-ga = Irish
language-name-it = Italian
language-name-ja = Japanese
language-name-jv = Javanese
language-name-kn = Kannada
language-name-kk = Kazakh
language-name-km = Khmer
language-name-ko = Korean
language-name-ky = Kyrgyz
language-name-lo = Lao
language-name-la = Latin
language-name-lv = Latvian
language-name-lt = Lithuanian
language-name-lb = Luxembourgish
language-name-mk = Macedonian
language-name-ms = Malay
language-name-ml = Malayalam
language-name-mt = Maltese
language-name-mr = Marathi
language-name-mn = Mongolian
language-name-ne = Nepali
language-name-no = Norwegian
language-name-nb = Norwegian Bokmål
language-name-nn = Norwegian Nynorsk
language-name-oc = Occitan
language-name-or = Odia
language-name-fa = Persian
language-name-pl = Polish
language-name-pt = Portuguese
language-name-pa = Punjabi
language-name-ro = Romanian
language-name-ru = Russian
language-name-gd = Scottish Gaelic
language-name-sr = Serbian
language-name-sn = Shona
language-name-si = Sinhala
language-name-sk = Slovak
language-name-sl = Slovenian
language-name-es = Spanish
language-name-sw = Swahili
language-name-sv = Swedish
language-name-tl = Tagalog
language-name-tg = Tajik
language-name-ta = Tamil
language-name-tt = Tatar
language-name-te = Telugu
language-name-th = Thai
language-name-tr = Turkish
language-name-tk = Turkmen
language-name-uk = Ukrainian
language-name-ur = Urdu
language-name-uz = Uzbek
language-name-vi = Vietnamese
language-name-cy = Welsh
language-name-yi = Yiddish
language-name-zu = Zulu
sort-title = Title
sort-author = Author
sort-series = Series
sort-recently-read = Recently read
sort-recently-added = Recently added
bar-item-chapter-title = Chapter title
bar-item-chapter-pages-left = Chapter and pages left
bar-item-book-title = Book title
bar-item-author = Author
bar-item-pages-left = Pages left in chapter
bar-item-page-in-chapter = Page in chapter
bar-item-time-left-chapter = Time left in chapter
bar-item-percent = Percent
bar-item-page-total = Page / total
bar-item-book-page = Book page
bar-item-time-left-book = Time left in book
bar-item-clock-24 = Clock (24 h)
bar-item-clock-12 = Clock (12 h)
bar-item-battery = Battery
reader-bar-pages-left =
    { $count ->
        [one] { $count } page left
       *[other] { $count } pages left
    }
# Pages left after the chapter title in "Chapter and pages left"; keep it short.
reader-bar-chapter-pages-left =
    { $count ->
        [one] { $count } page left
       *[other] { $count } pages left
    }
reader-bar-time-left-chapter = { $time } left in chapter
reader-bar-time-left-book = { $time } left in book
annotation-style-highlight = Highlight
annotation-style-underline = Underline
annotation-style-strikethrough = Strikethrough
color-yellow = Yellow
color-orange = Orange
color-blue = Blue
color-pink = Pink
color-green = Green
auto-rotate-off = Off
auto-rotate-portrait = Portrait
auto-rotate-landscape = Landscape
auto-rotate-all = All

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = Wi-Fi is off. Turn it on to check.
update-err-not-connected = Wi-Fi hasn’t connected to a network yet.
update-err-no-connection = Couldn’t connect to Wi-Fi. Check that a saved network is in range.
update-err-timeout = The update server took too long to answer.
update-err-unreachable = Couldn’t reach the update server. Is the network online?
update-err-tls = Couldn’t connect securely. Check the { $device }’s date and time.
update-err-not-found = No release was found on the update server.
update-err-http-status = The update server had a problem (error { $code }).
update-err-too-large = The update server sent an unexpectedly large file.
update-err-insecure = The update address isn’t secure (HTTPS).
update-err-fetch-other = Couldn’t download the release information.
update-err-no-keys = This build has no release keys, so it can’t check.
update-err-needs-newer = This release needs a newer Verso. Install it by hand.
update-err-manifest = The release information is damaged.
update-err-unsigned = The release isn’t signed by Verso, so it was ignored.
update-err-stale = The server offered an older release than before, so it was ignored.
update-err-unread = Couldn’t read Verso’s update records. Try again in a minute.
update-err-unknown = The last check failed.
update-status-checking = Checking…
# $error is one of the update-err-* sentences; $tried and $checked are clock-since-* times.
update-status-error-tried = Tried { $tried }: { $error }
update-status-error-checked = { $error } Last checked { $checked }.
update-status-error-tried-checked = Tried { $tried }: { $error } Last checked { $checked }.
update-status-available = Verso { $version } is available, a { $size } download.
update-status-available-checked = Verso { $version } is available, a { $size } download. Checked { $checked }.
update-status-available-skipped = Verso { $version } is available, a { $size } download. You skipped it.
update-status-available-skipped-checked = Verso { $version } is available, a { $size } download. You skipped it. Checked { $checked }.
update-status-from-file = Verso { $version } is ready to install from a file on your { $device }.
update-status-from-file-blocked = Verso { $version } is on your { $device }, but needs more files before it can install.
update-status-up-to-date = Up to date. Checked { $checked }.
update-status-never-checked = Not checked yet.
update-dl-title-wifi-off = Wi-Fi is off
update-dl-title-not-connected = Wi-Fi isn’t connected
update-dl-title-no-connection = Couldn’t connect to Wi-Fi
update-dl-title-tls = Couldn’t connect securely
update-dl-title-server = Couldn’t reach the update server
update-dl-title-verification = The update failed verification
update-dl-title-refused = This update can’t be installed
update-dl-title-unread = Couldn’t read the update records
update-dl-title-low-battery = The battery is low
update-dl-title-no-space = Not enough space
update-dl-title-up-to-date = Already up to date
update-dl-title-newer = A newer version came out
update-dl-title-update-first = Update Verso first
update-dl-title-already-installed = Already installed
update-dl-title-unavailable = Not available
update-dl-title-already-removed = Already removed
update-dl-title-stopped = The download stopped
update-dl-title-save = Couldn’t save the update
update-dl-title-cancelled = Update cancelled
update-dl-err-wifi-off = Turn on Wi-Fi in Settings → Wi-Fi & transfer, then try again.
update-dl-err-not-connected = Wi-Fi is on but hasn’t joined a network yet. Try again in a moment.
update-dl-err-manifest = The release information was damaged, so nothing was downloaded. Try again later.
update-dl-err-unsigned = The release isn’t signed by Verso, so nothing was downloaded.
update-dl-err-low-battery = The battery is at { $percent }%. Charge it to { $min }% or plug in a charger to update.
update-dl-err-no-space = The update needs { $size } more space on the { $device }. Remove some books and try again.
update-dl-err-disk-full = The { $device }’s storage filled up during the download. Remove some books and try again.
update-dl-err-up-to-date = Verso is already up to date.
update-dl-err-release-changed = Verso { $version } came out in the meantime. Update again to get it.
update-dl-err-module-update-first = This download needs the newest Verso. Update Verso, then try again.
update-dl-err-module-installed = This download is already installed.
update-dl-err-module-unknown = This download isn’t offered any more.
update-dl-err-not-installed = This download isn’t installed.
update-dl-err-network = The download was interrupted. Try again to continue it.
update-dl-err-damaged = The downloaded update was damaged, so nothing was changed. Try again later.
update-dl-err-storage = Couldn’t save the update on the { $device }’s storage.
update-dl-err-cancelled = Update cancelled.
update-dl-title-part-damaged = A copied file is damaged
update-dl-title-files-changed = A file changed
update-dl-title-blocked = Files are missing
update-dl-err-part-damaged = { $file } is damaged, so nothing was changed. Copy it again.
update-dl-err-files-changed = The file changed or was removed. Copy it to your { $device } again.
update-dl-err-blocked = Copy { $files } beside the update first.
dict-dl-err-not-found = The dictionary list wasn’t found on the server.
dict-dl-err-http-status = The dictionary server had a problem (error { $code }).
dict-dl-err-unreachable = Couldn’t reach the dictionary server. Is the network online?
dict-dl-err-catalog-newer = The dictionary list needs a newer Verso.
dict-dl-err-catalog-damaged = The dictionary list is damaged.
dict-dl-err-catalog-unsigned = The dictionary list isn’t signed by Verso, so it was ignored.
dict-dl-err-stale = The server sent an older dictionary list, so it was ignored.
dict-dl-err-not-offered = This dictionary is no longer offered.
dict-dl-err-update-verso = This dictionary needs Verso { $version } or newer.
dict-dl-err-low-battery = The battery is at { $percent }%. Charge to { $min }% or connect a charger.
dict-dl-err-no-space = This needs { $needed } free, and { $free } is free. Remove some books or dictionaries first.
dict-dl-err-disk-full = The storage filled up. Free some space and try again.
dict-dl-err-download = The download stopped. Try again to continue where it left off.
dict-dl-err-damaged = The download was damaged, so nothing was installed. Try again.
dict-dl-err-storage = Couldn’t save the dictionary: { $error }
dict-dl-err-not-installed = This dictionary isn’t installed.
dict-dl-err-cancelled = Cancelled.
sync-err-unauthorized = Wrong username or password
sync-err-forbidden = The server refused access
sync-err-too-many-requests = The server is busy
sync-err-status = The server answered { $code }
sync-err-network = Couldn't reach the server: { $error }
sync-err-unreadable = The server's answer couldn't be read
sync-err-not-sync-server = The address answered, but not as a sync server: check the address
sync-err-conflict = Another device has a newer position
sync-err-not-kept = The server didn't keep the position: check the address and username
sync-err-off = Progress sync is off
sync-err-no-login = Server login isn't set
sync-err-storage = Couldn't read the saved sync state
sync-addr-spaces = An address can’t contain spaces
sync-addr-scheme = Start the address with https:// or http://
translate-key-too-long = API key is too long.
translate-key-invalid = That doesn’t look like a DeepL API key.
net-err-wifi-off = Couldn't turn Wi-Fi off
net-err-wifi-on = Couldn't turn Wi-Fi on
net-err-bluetooth-switch = Couldn't switch Bluetooth
net-err-bluetooth-on = Couldn't turn Bluetooth on
net-err-bluetooth-off = Couldn't turn Bluetooth off
net-err-wifi-ssh = Couldn't switch Wi-Fi or SSH
net-err-ssh-stop-wifi-on = Couldn't stop SSH. Wi-Fi left on.
net-err-ssh-start = Couldn't start SSH
net-err-ssh-stop = Couldn't stop SSH
ssh-not-installed = Not installed ({ $path } is missing)
ssh-no-keys = No SSH keys: add one to { $path }

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = Exit Verso?
exit-button = Exit
exit-message = You’ll return to the { $device }’s home screen.
exit-ssh-title = SSH is still running
exit-ssh-message = SSH will keep running after Verso closes. Stop it to close remote connections, or exit and leave it running.
exit-ssh-stopping = Stopping SSH…
exit-stop-and-exit = Stop and exit
exit-stop-ssh-failed = Couldn't stop SSH. Try again or choose Exit.
exit-dictionary-busy = Still saving dictionary settings. Try again in a moment.
usb-title = USB connected
usb-message =
    { $device ->
        [Kindle] Verso keeps your books available while charging. Exit to transfer books from your computer.
       *[other] Verso keeps your books available while charging. Exit to { $device } to connect to your computer and transfer books.
    }
usb-exit-button =
    { $device ->
        [Kindle] Exit to connect to computer
       *[other] Exit to { $device }
    }
usb-keep-reading = Keep reading
sleep-refused-downloading = Can't sleep while an update downloads
sleep-refused-kept-awake = Can't sleep while Keep awake is on
sleep-refused-failed = Couldn't put the { $device } to sleep
report-saved = Report saved: { $name }
report-failed = Couldn't create problem report
report-sheet-title = Problem report saved
report-sheet-saved =
    Saved to:
    { $path }

    Copy it with Wi-Fi transfer → Files → Reports (or over USB) and attach it to a bug report. Book names have been removed.
screenshot-countdown =
    { $count ->
        [one] Screenshot in { $count } second — tap to cancel
       *[other] Screenshot in { $count } seconds — tap to cancel
    }
screenshot-still-saving = Still saving the last screenshot
screenshot-save-failed = Couldn’t save the screenshot
screenshot-saved = Screenshot saved: { $name }
screenshot-no-space = Not enough space for a screenshot
screenshot-frozen = Can’t save while Verso restarts
toast-save-auto-rotate-failed = Couldn't save auto-rotate
toast-save-auto-brightness-failed = Couldn't save auto brightness
toast-auto-brightness-refused = The Kindle didn't turn on auto brightness
toast-save-dark-mode-failed = Couldn't save dark mode
toast-save-page-animation-failed = Couldn't save page turn animation
toast-save-page-buttons-failed = Couldn't save the page buttons
toast-save-orientation-failed = Couldn't save orientation
toast-creating-report = Creating problem report…
toast-sync-setup-first = Set up progress sync in Settings first
toast-syncing = Syncing…
toast-synced = Synced
untested-title = Not tested on this { $device } yet
untested-message = Verso hasn’t been tested on { $model } yet. If something looks wrong, Settings → Help → Create problem report.
developer-title = Developer
developer-keep-awake = Keep awake
developer-keep-awake-note = No idle sleep until the { $device } restarts. The power button and a sleep cover don’t work meanwhile.
developer-keep-awake-error = Couldn't change Keep awake

## Top Drawer & Rotation

tile-dark-mode = Dark mode
tile-orientation = Orientation
tile-refresh = Refresh
tile-transfer = Wi-Fi transfer
tile-transfer-short = Transfer
tile-calibre = Calibre
tile-settings = Settings
tile-sleep = Sleep
tile-exit = Exit
tile-report = Report
tile-page-animation = Page turn animation
tile-swap-page-buttons = Swap page buttons
tile-sync = Progress sync
tile-screenshot = Screenshot
tile-about = About
drawer-turning-on = Turning on…
drawer-turning-off = Turning off…
drawer-auto = Auto
drawer-on = On
drawer-off = Off
drawer-checking = Checking…
drawer-unknown = Unknown
drawer-starting = Starting…
drawer-stopping = Stopping…
drawer-unavailable = Unavailable
drawer-locked = Locked
drawer-clear-screen = Clear screen
drawer-web-app = Web app
drawer-books-files = Books & files
drawer-calibre-sub = Get books
drawer-all-options = All options
drawer-now = Now
drawer-to-device = To { $device }
drawer-problem-report = Problem report
drawer-ram-cpu = RAM & CPU
drawer-tile-animation = Animation
drawer-tile-swap-keys = Swap keys
drawer-tile-sync = Sync
drawer-in-seconds = In { $seconds } seconds
drawer-wifi-off = Wi-Fi is off
drawer-waiting-wifi = Waiting for Wi-Fi…
drawer-light = Light
drawer-auto-brightness = Auto
drawer-warmth = Warmth
drawer-rotation = Rotation
drawer-problems = Problems
orientation-portrait = Portrait
orientation-landscape = Landscape
orientation-flipped = Flipped
orientation-upside-down = Upside down
orientation-left = Left
orientation-landscape-left = Landscape left
orientation-portrait-flipped = Portrait upside down
orientation-landscape-flipped = Landscape upside down
rotation-tap-top = Tap the side that should be the top.
rotation-auto-rotate = Auto-rotate
keyboard-search = Search
pager-counter = { $current } of { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = Couldn't lay out this text: { $error }
contents-title = Contents
contents-leave-notes-out = Leave notes out of progress
contents-loading = Loading contents…
contents-empty = This book has no table of contents
contents-count-in = Count in progress
contents-leave-out = Leave out of progress
contents-page-position = p. { $label }
footnote-title = Note
footnote-title-numbered = Note { $label }
footnote-go-to = Go to note
footnote-empty = This note has no text.
page-view-title = Page view
page-view-view = View
page-view-crop = Crop margins
page-view-contrast = Contrast
page-view-page = Page
page-view-width = Width
page-view-columns = Columns
page-view-grid = Grid
page-view-panels = Panels
page-view-direction = Right to left

## Folders, Folder Choice, Dictionary Folders & KOReader Import

folder-storage = { $device } storage
folder-add-action = Add this folder
folder-use-instead = Use this folder instead
folder-overridden = Library folders are set by VERSO_BOOKS.
folder-library-add-note = Books in this folder and its subfolders will appear in your library.
folder-library-narrow-note = Your library will show only this folder instead of { $outer }.
folder-library-already = This folder is already in your library.
folder-added = Added { $name }
folder-library-uses = Library now uses { $name }
folder-save-library-error = Couldn’t save library folders
folder-picker-title = Add folder
folder-open-error = Couldn’t open this folder.
folder-up-to = Up to { $folder }
folder-no-subfolders = No subfolders
folder-choice-no-books = No books on this { $device } yet. Verso opens EPUB, PDF, FB2, TXT, comics and Markdown, but not Amazon’s AZW3, KFX or MOBI books. Send some over Wi-Fi from a computer or phone.
folder-choice-loose-cap = 1,000+ books are loose at the top of the { $device }, outside any folder, where Verso doesn’t look. Move them into a folder over USB, or with Files in Wi-Fi transfer.
folder-choice-loose =
    { $count ->
        [one] { $count } book is loose at the top of the { $device }, outside any folder, where Verso doesn’t look. Move them into a folder over USB, or with Files in Wi-Fi transfer.
       *[other] { $count } books are loose at the top of the { $device }, outside any folder, where Verso doesn’t look. Move them into a folder over USB, or with Files in Wi-Fi transfer.
    }
folder-choice-zero-books = No books
folder-choice-cap-books = 1,000+ books
folder-choice-books-count =
    { $count ->
        [one] { $count } book
       *[other] { $count } books
    }
folder-choice-koreader-home = KOReader’s home folder
folder-choice-looking = Looking for books on this { $device }…
folder-choice-inside-chosen = It’s inside { $folder }, which is chosen
folder-choice-keep-one = Keep at least one folder
dict-folder-verso-always = This is Verso’s dictionary folder, which is always included.
dict-folder-already = Already in your dictionary folders as “{ $name }”.
dict-folder-max = Verso can search at most { $max } folders. Remove one first.
dict-folder-search-note = Verso will search this folder and its subfolders for StarDict dictionaries.
dict-folder-already-simple = Already in your dictionary folders.
dict-folder-save-error = Couldn’t save dictionary folders
dict-folders-title = Dictionary folders
dict-folders-add-koreader = Add KOReader folder
dict-folders-rescan = Rescan
dict-folders-downloads = Downloads
dict-folders-zero = No dictionaries
dict-folders-count =
    { $count ->
        [one] { $count } dictionary
       *[other] { $count } dictionaries
    }
dict-folders-not-installed = Not installed
dict-folders-not-found = Not found
dict-folders-unreadable = Couldn’t read everything · { $count }
dict-folders-limit = Too many files · { $count }
dict-folders-always-included = Always included · { $status }
dict-folders-limit-detail = Verso stopped scanning here, so some dictionaries may be missing.
dict-folders-verso-detail = Verso always searches its own folder. Copy StarDict dictionaries here, in any subfolder.
dict-folders-downloads-detail = Dictionaries from Get dictionaries are installed here. Remove them there.
dict-folders-list-heading = Dictionaries:
dict-folders-config-error = Dictionary folder settings couldn’t be read, so only Verso’s folder is searched. Adding a folder replaces them. { $error }
dict-folders-note = Verso searches these folders and their subfolders. Removing a folder doesn’t delete anything. Tap a folder for details.
dict-folder-removed = Removed { $name }
ko-import-title = Import from KOReader
ko-import-action = Import
ko-import-read-failed = Couldn't read KOReader data.
ko-import-failed = Couldn't import from KOReader.
ko-import-save-failed =
    { $imported }, then couldn't save: { $error }.

    Run the import again to finish the rest.
ko-import-scanning = Reading KOReader data…
ko-import-scanning-progress = Reading KOReader data… { $done } of { $total }
ko-import-importing-progress = Importing progress… { $done } of { $total }
ko-import-importing-highlights = Importing highlights… { $done } of { $total }
ko-import-done-none = Nothing imported from KOReader
ko-import-done-progress =
    { $count ->
        [one] Imported KOReader progress for { $count } book
       *[other] Imported KOReader progress for { $count } books
    }
ko-import-done-highlights =
    { $count ->
        [one] Imported KOReader highlights for { $count } book
       *[other] Imported KOReader highlights for { $count } books
    }
ko-import-done-both =
    { $progress ->
        [one] Imported KOReader progress for { $progress } book and highlights for { $highlights }
       *[other] Imported KOReader progress for { $progress } books and highlights for { $highlights }
    }
ko-import-partial-progress =
    { $total ->
        [one] Imported { $done } of { $total } book’s progress
       *[other] Imported { $done } of { $total } books’ progress
    }
ko-import-partial-highlights =
    { $highlights-total ->
        [one] Imported { $highlights-done } of { $highlights-total } book’s highlights
       *[other] Imported { $highlights-done } of { $highlights-total } books’ highlights
    }
ko-import-partial-both =
    { $total ->
        [one] Imported { $done } of { $total } book’s progress
       *[other] Imported { $done } of { $total } books’ progress
    } and { $highlights-total ->
        [one] { $highlights-done } of { $highlights-total } book’s highlights
       *[other] { $highlights-done } of { $highlights-total } books’ highlights
    }
ko-import-empty = No KOReader progress or highlights found.
ko-import-empty-note = KOReader keeps each book's progress and highlights in a .sdr folder beside the book.
ko-import-found-progress =
    { $count ->
        [one] KOReader progress found for { $count } book:
       *[other] KOReader progress found for { $count } books:
    }
ko-import-not-started =
    { $count ->
        [one] { "    " }{ $count } not started in Verso
       *[other] { "    " }{ $count } not started in Verso
    }
ko-import-newer-ko =
    { $count ->
        [one] { "    " }{ $count } newer in KOReader
       *[other] { "    " }{ $count } newer in KOReader
    }
ko-import-newer-verso =
    { $count ->
        [one] { "    " }{ $count } newer in Verso (kept)
       *[other] { "    " }{ $count } newer in Verso (kept)
    }
ko-import-up-to-date =
    { $count ->
        [one] { "    " }{ $count } already up to date
       *[other] { "    " }{ $count } already up to date
    }
ko-import-open-skipped =
    { $count ->
        [one] { "    " }{ $count } open in the reader (skipped)
       *[other] { "    " }{ $count } open in the reader (skipped)
    }
ko-import-finished-only =
    { $count ->
        [one] { "    " }{ $count } marked finished
       *[other] { "    " }{ $count } marked finished
    }
ko-import-dnf-only =
    { $count ->
        [one] { "    " }{ $count } marked did not finish
       *[other] { "    " }{ $count } marked did not finish
    }
ko-import-finished-and-dnf = { "    " }{ $finished } marked finished, { $dnf } did not finish
ko-import-hl-count =
    { $count ->
        [one] { $count } highlight
       *[other] { $count } highlights
    }
ko-import-note-count =
    { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
ko-import-bm-count =
    { $count ->
        [one] { $count } bookmark
       *[other] { $count } bookmarks
    }
ko-import-with-highlights =
    { $books ->
        [one] { $books } book with new highlights: { $kinds }
       *[other] { $books } books with new highlights: { $kinds }
    }
ko-import-unreadable =
    { $count ->
        [one] Couldn't read { $count } book: { $names }
       *[other] Couldn't read { $count } books: { $names }
    }
ko-import-unreadable-more =
    { $count ->
        [one] Couldn't read { $count } book: { $names } and { $more } more
       *[other] Couldn't read { $count } books: { $names } and { $more } more
    }
ko-import-note-up-to-date = Nothing to import: Verso already has all of it.
ko-import-note-one-way = Imported one way; KOReader's files aren't changed.

## Updates, Rollback & What's New

update-blocked = Start Verso normally to install updates.
update-action = Update
update-later = Later
update-skip = Skip this version
update-no-notes = No notes for this release.
update-meta-line = { $size } download · released { $date }
update-meta-two-lines =
    { $size } download
    Released { $date }
update-meta-file-line = From a file on your { $device } · released { $date }
update-meta-file-two-lines =
    From a file on your { $device }
    Released { $date }
update-file-parts = Also installs: { $names }
update-file-blocked = Copy { $files } beside the zip first, or remove that download in Downloads.
update-whats-new = What’s new
update-title = Update
downloads-title = Downloads
update-installing-module = Installing { $name }
update-removing-module = Removing { $name }
update-waiting-check = Waiting for the update check to finish…
update-refused-title = Couldn't restart
update-refused-body = Verso couldn't save your reading state, so it stayed open. The update is downloaded and installs when you try again.
update-preparing = Getting ready…
update-downloading-progress = Downloading… { $done } of { $total }
update-checking-files = Checking the downloaded files…
update-updating = Updating…
update-restarting = Restarting…
update-restarts-soon = Verso restarts in a moment.
update-to-version = Update to { $version }
update-note-unchanged = Nothing was changed: Verso { $version } is still installed.
update-note-kept = Your books, settings and reading positions stay as they are.
update-note-restarts = Verso restarts by itself once the download is complete. Your books, settings and reading positions stay as they are.
go-back-title = Go back to Verso { $version }?
go-back-confirm = Go back
go-back-message = Verso restarts with version { $previous } and won’t offer { $current } again. Your books, settings and reading positions stay as they are.
go-back-going = Going back…
rollback-reason-exit = It stopped with error { $code } while starting.
rollback-reason-abort = It stopped on an internal error while starting.
rollback-reason-signal = It crashed while starting (signal { $signal }).
rollback-reason-hang = It didn’t open within two minutes.
rollback-reason-interrupted = It was interrupted twice while starting, for example by a restart.
rollback-reason-install = Its files couldn’t be put in place.
rollback-reason-other = The launcher gave the reason “{ $reason }”.
rollback-new-version = the new version
rollback-previous-version = the previous version
rollback-download-undone = Download undone
rollback-module-requested = The change to your downloads was undone, as you asked. { $version } is still installed.
rollback-module-failed = Verso didn’t start after your downloads changed, so the change was undone. { $version } is still installed.
rollback-title-previous = Back to the previous version
rollback-title-version = Back to Verso { $version }
rollback-summary-requested = Verso went back to { $version }, as you asked.
rollback-summary-failed = { $from } didn’t start, so Verso went back to { $to }.
rollback-wont-offer-again = It won’t offer { $version } again.
whats-new-from = From Verso { $version }
whats-new-updated-title = Updated to Verso { $version }
whats-new-title = What’s new in Verso { $version }

## Settings: Top-Level, Pages & Shared

settings-title = Settings
settings-search-placeholder = Search settings
settings-no-match = No settings match
settings-save-failed = Couldn't save { $what }
settings-summary-lookup = Translate: { $translate }
settings-summary-help = Setup, problem reports and About
settings-summary-about = Model, memory, storage and CPU
settings-page-about = About this { $device }
settings-page-reading = Reading
settings-page-display = Display
settings-page-library = Library
settings-page-lookup = Dictionaries & translation
settings-page-wifi = Wi-Fi & transfer
settings-page-updates = Updates & downloads
settings-page-help = Help
settings-page-advanced = Advanced
settings-page-dark-mode = Dark mode
settings-page-sleep-screen = Sleep screen
settings-page-sleep-options = Pictures
settings-page-sleep-picture = Sleep picture
settings-page-language = Language
settings-page-translate = Translate
settings-page-library-folders = Library folders
settings-page-home = Home
settings-page-home-card = Continue reading
settings-page-covers = Covers
settings-page-progress-bars = Progress bars
settings-page-top-drawer = Top Drawer
settings-page-keyboard-layouts = Keyboard layouts
settings-page-text = Text
settings-page-page-layout = Page layout
settings-page-pages = Pages
settings-page-tap-zones = Tap zones
settings-page-highlights = Highlights
settings-page-text-files = Text files
settings-page-interface = Interface
settings-page-interface-font = Interface font
settings-page-progress-sync = Progress sync
settings-page-sync-server = Server
settings-page-sync-options = Sync options
settings-page-refresh = Full refresh
settings-page-catalogs = Catalogs
settings-page-catalog-one = Catalogue
settings-page-catalog-folder = Save books to
settings-page-calibre = Calibre
settings-page-calibre-folder = Send books to
settings-page-catalog-preset = Catalogue preset
settings-short-lookup = Dictionaries
settings-short-updates = Updates
settings-short-about = About
settings-short-keyboard-layouts = Keyboard layouts
settings-short-sync-options = Sync options
settings-kw-display = screen, display, orientation
settings-kw-library = books, location, folders
settings-kw-lookup = lookup, definitions, dictionaries, translate
settings-kw-wifi = wireless, network, transfer
settings-kw-updates = version, upgrade, updates
settings-kw-help = support, bug, report
settings-kw-dark-mode = night, invert, dark
settings-kw-sleep-screen = screensaver, wallpaper, cover, sleep
settings-kw-sleep-options = screensaver, wallpaper, order, fit, background, pictures, shuffle, selected
settings-kw-sleep-picture = screensaver, wallpaper, picture, photo, image, selected, fixed, single
settings-kw-language = language, english, russian, interface
settings-kw-translate = deepl, google, translate
settings-kw-top-drawer = tiles, quick settings, drawer
settings-kw-home = recent, stats, reading stats, start reading
settings-kw-home-card = continue reading, card, slots, lines, synopsis, series
settings-kw-covers = thumbnails, badges, stretch, aspect ratio, margins
settings-kw-progress-bars = reading, percent, dots
settings-kw-keyboard-layouts = typing, language, keyboard, layout
settings-kw-text = font, typeface, size, weight, bold, line spacing, word spacing, contrast, alignment, justify, paragraphs, indent, hyphenation, book styles, css, typography
settings-kw-page-layout = margins, bars, top bar, bottom bar, header, footer, progress line, chapter marks, status bar, two pages, landscape, sideways
settings-kw-pages = page numbers, book page, publisher, real pages, numbering, footnotes, endnotes, notes
settings-kw-tap-zones = touch, turn pages, left-handed, halves, bookmark, rtl, arabic, hebrew, right-to-left
settings-kw-highlights = underline, strikethrough, highlights
settings-kw-text-files = txt, plain text, readme
settings-kw-interface = appearance, language, interface
settings-kw-interface-font = typeface, ui, menus, inter
settings-kw-progress-sync = sync, bookorbit, koreader, crosspoint, server, kosync, position
settings-kw-sync-server = sync, bookorbit, koreader, crosspoint, kosync, address, login, password, details, title, metadata
settings-kw-sync-options = sync, open, wake, interval, wi-fi, battery, match
settings-kw-refresh = ghosting, flash, refresh, e-ink
settings-kw-catalogs = opds, calibre, download books
settings-kw-catalog-one = opds catalogue
settings-kw-catalog-folder = downloads, where books go
settings-kw-calibre = calibre, wireless device, send to device, computer
settings-kw-calibre-folder = calibre, where books go
settings-kw-catalog-preset = preset, calibre, kavita, komga
settings-kw-about = device, system, model, memory, ram, storage, cpu, firmware, uptime, monitor, version
settings-what-auto-rotate = auto-rotate
settings-what-auto-wifi = Automatic Wi-Fi
settings-what-corner-tap = the corner tap
settings-what-reading-mark = the reading mark
settings-what-dark-mode = dark mode
settings-what-deepl-key = DeepL API key
settings-what-drawer-tiles = Top Drawer tiles
settings-what-exit-confirm = exit confirmation
settings-what-folder-previews = folder previews
settings-what-hanging = hanging punctuation
settings-what-highlight-colour = the highlight colour
settings-what-highlight-style = the highlight style
settings-what-home = Home
settings-what-home-card = the Continue reading card
settings-what-interface-font = interface font
settings-what-keyboard-layouts = keyboard layouts
settings-what-kindle-store = the Kindle Store setting
settings-what-koreader = KOReader progress
settings-what-language = language
settings-what-notes-progress = notes out of progress
settings-what-orientation = orientation
settings-what-page-animation = page turn animation
settings-what-page-buttons = the page buttons
settings-what-double-tap = double-tap
settings-what-page-layout = page layout
settings-what-page-chars = characters per page
settings-what-page-numbers = page numbers
settings-what-page-refresh = page refresh
settings-what-screen-refresh = menu refresh
settings-what-progress-bars = progress bars
settings-what-progress-sync = progress sync
settings-what-provider = translation provider
settings-what-rtl-turns = RTL page turns
settings-what-series-numbers = series numbers
settings-what-format-tags = format tags
settings-what-settings = settings
settings-what-skip-hidden = skipping hidden sections
settings-what-sleep-screen = sleep screen
settings-what-store-books = store books
settings-what-stretch-covers = stretch covers
settings-what-sync-address = the sync address
settings-what-sync-options = sync options
settings-what-sync-password = the sync password
settings-what-sync-server = the sync server
settings-what-sync-username = the sync username
settings-what-tap-zones = tap zones
settings-what-transfer-code = the transfer code
settings-what-text = text settings
settings-what-text-files = text files
settings-what-prelayout = background prelayout
settings-what-text-shaping = text shaping
settings-what-font-hinting = font hinting
settings-what-update-checks = update checks

## Settings: About

about-note-off = Readings are taken when the page opens.
about-note-3s = Re-reads every 3 seconds. The readings include the cost of doing so.
about-interval-3s = 3s
about-model = Model
about-firmware = Firmware
about-uptime = Uptime
about-ip-address = IP address
about-not-connected = Not connected
about-ram-pair = { $avail } / { $total } MB
about-ram-pair-est = { $avail } / { $total } MB (est.)
about-ram-free-total = RAM free / total
about-verso-ram = Verso RAM used
about-storage-free-total = Storage free / total
about-system-cpu = System CPU
about-verso-cpu = Verso CPU
about-load = Load
about-mib = { $value } MB
about-with-share = { $value } · { $percent }%
about-uptime-under-min = <1m
about-uptime-min = { $minutes }m
about-uptime-hours-min = { $hours }h { $minutes }m
about-uptime-days-hours = { $days }d { $hours }h
about-storage-gb = { $free } / { $total } GB
about-storage-mb = { $free } / { $total } MB
about-device = Device
about-resources = Resources
about-auto-refresh = Auto-refresh
about-refresh = Refresh
about-refresh-search = Refresh system info
about-kw-device = model, firmware, version, uptime, ip, address, network
about-kw-resources = memory, ram, storage, cpu, load
about-kw-interval = live, interval, tick
about-kw-refresh = update, reread

## Settings: Advanced

advanced-shaping-full = Full
advanced-shaping-light = Light
advanced-shaping-full-note = HarfBuzz with ligatures such as “fi” and “Th”, and full support for scripts like Arabic or Hindi. The slowest to lay out a book.
advanced-shaping-light-note = HarfBuzz with kerning but no ligatures; books lay out 10–30% faster, while Arabic, Hebrew and other complex scripts use Full automatically. The default.
advanced-shaping-freetype-note = The simplest shaping. Books lay out about three times faster, but without ligatures, and spacing and hyphenation can look rougher.
advanced-summary-shaping = { $shaping } text shaping
advanced-summary-hanging = hanging punctuation
advanced-summary-confirm-exit = exit confirmation
advanced-summary-kindle-store-kept = Kindle Store kept running
advanced-summary-developer = developer mode
advanced-shaping = Text shaping
advanced-hanging = Hanging punctuation
advanced-hanging-note = Punctuation at line ends hangs into the margin.
advanced-next-book = Both apply from the next book you open.
advanced-prelayout = Background prelayout
advanced-prelayout-auto = Automatic
advanced-prelayout-charging = Charging only
advanced-prelayout-note = Prepares books while idle so they open faster.
advanced-kw-prelayout = battery, charging, prepare books, cache, performance
advanced-confirm-exit = Confirm before exiting
advanced-confirm-exit-note = Ask before closing Verso, and whether to stop SSH if it’s running.
advanced-kindle-store = Stop the Kindle Store
advanced-kindle-store-note = Frees about 10 MB while Verso runs. Takes effect the next time you start Verso.
advanced-developer = Developer
advanced-kw-shaping = ligatures, scripts, fonts
advanced-kw-hanging = typography, margin
advanced-kw-confirm-exit = quit, close, ssh
advanced-kw-kindle-store = memory, ram, amazon, stored, services
advanced-kw-developer = debug

## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = Fewer flashes
dark-preset-fewer-flashes-note = Dark mode never flashes. Ghosting builds up over pages and pictures.
dark-preset-balanced = Balanced
dark-preset-balanced-note = Flashes as often as light mode, and only the changed parts of pictures. The default.
dark-preset-less-ghosting = Less ghosting
dark-preset-less-ghosting-note = Flashes every 12 pages, at chapter starts and on pictures. The least ghosting.
dark-preset-custom = Custom
dark-preset-custom-note = Your own mix. Tap a preset to start over from one.
dark-use = Use dark mode
dark-preset = Preset
dark-preset-search = Dark mode preset
dark-full-refresh = Full refresh
dark-refresh-as-light = As light
dark-refresh-every-6 = Every 6
dark-refresh-every-12 = Every 12
dark-refresh-every-24 = Every 24
dark-refresh-never = Never
dark-full-refresh-search = Full refresh in dark mode
dark-chapter-flash = Flash chapter starts
dark-chapter-flash-search = Flash chapter starts in dark mode
dark-pictures = Pictures and covers
dark-pictures-no-flash = No flash
dark-pictures-changed = Changed area
dark-pictures-full = Full flash
dark-pictures-search = Pictures and covers in dark mode
dark-kw-use = night
dark-kw-refresh = ghosting, flash
dark-kw-pictures = flash, images
display-auto-rotate-portrait = Auto-rotate in portrait
display-auto-rotate-landscape = Auto-rotate in landscape
display-summary-no-refresh = no full refresh
display-summary-refresh-every-page = full refresh every page
display-summary-refresh-every-pages =
    { $count ->
        [one] full refresh every { $count } page
       *[other] full refresh every { $count } pages
    }
display-summary-dark = dark mode
display-orientation = Orientation
display-auto-rotate-note = Portrait and Landscape keep that shape and only turn upside down.
display-refresh-every-page = Every page
display-full-refresh-note = Clears ghosting. Chapters and pictures always flash.
refresh-pages = Book pages
refresh-pages-search = Full refresh of book pages
refresh-screens = Menus and library
refresh-screens-search = Full refresh of menus and library
refresh-screens-note = Counts each screen you open or close, and each page of a list. Library covers already flash.
refresh-every-screen = Every screen
refresh-every-3 = Every 3
refresh-summary-screens =
    { $count ->
        [one] menus every screen
       *[other] menus every { $count } screens
    }
display-page-animation = Page turn animation
display-page-animation-note = A swipe across the page as it turns.
display-hinting = Font’s own hinting
display-hinting-note = Draws letters with the hinting their designer built into the font.
display-kw-hinting = sharp, crisp, pixels, grid, glyphs
display-kw-orientation = rotate, landscape, portrait
display-kw-auto-rotate = sensor, orientation, portrait, landscape, lock
display-kw-flash = ghosting, flash
display-kw-animation = animation, swipe, page turn
interface-font-not-found = { $font } not found, using Inter
interface-page-sub = Font, Dark mode, Top Drawer, Keyboard layouts and Language
interface-kw-keyboard = language, typing, russian, danish
keyboard-kw-layout = keyboard, layout, language
keyboard-layouts-note = With more than one on, the globe key on the keyboard switches between them.

## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Switch Wi-Fi on or off
drawer-tile-bluetooth-note = Switch Bluetooth on or off
drawer-tile-ssh-note = Developer access over Wi-Fi
drawer-tile-dark-note = Switch dark mode on or off
drawer-tile-orientation-note = Turn the screen
drawer-tile-refresh-note = Clear ghosting
drawer-tile-transfer-note = Books and files from a browser
drawer-tile-calibre-note = Books from calibre on your computer
drawer-tile-settings-note = All options
drawer-tile-sleep-note = Like the power button
drawer-tile-exit-note = Back to the { $device } home
drawer-tile-report-note = Save a problem report
drawer-tile-page-animation-note = Switch the animation on or off
drawer-tile-swap-buttons-note = Each button turns the other way
drawer-tile-sync-note = Sync your reading position now
drawer-tile-screenshot-note =
    { $count ->
        [one] Tap to capture after { $count } second
       *[other] Tap to capture after { $count } seconds
    }
drawer-tile-about-note = Device, memory, storage and CPU
drawer-tiles-count =
    { $count ->
        [one] { $count } tile
       *[other] { $count } tiles
    }
drawer-shown-count = { $shown } of { $max }
drawer-shown = Shown
drawer-more-tiles = More tiles
drawer-always-last = Always last
drawer-full = Up to 12 tiles. Turn one off first.
help-create-report = Create problem report
help-creating-report = Creating report…
help-open-guide = User guide
help-open-guide-note = Verso's manual, for this version: installation, reading, the library, dictionaries and settings. It is in English.
help-kw-guide = manual, handbook, instructions
help-run-setup = Run setup again
help-run-setup-note = The first-time pages again: library folders, turning pages, your page and KOReader.
help-create-report-note = A text file with the version, settings and recent log, for a bug report. Book names are left out.
help-kw-setup = first-time, welcome
help-kw-report = bug, log, feedback, support
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Stack
library-preview-latest = Latest
library-preview-icon = Icon
library-preview-covers-note = Four covers in a grid, most recently read first.
library-preview-stack-note = Three stacked covers, most recently read in front.
library-preview-latest-note = Cover of the most recently read book.
library-preview-icon-note = Folder icon and book count.
library-folders-note = Verso shows EPUB, PDF, FB2, comic, Markdown and text books from the folders switched on here, and their subfolders. Switching one off keeps its books and reading progress on the { $device }.
library-folders-count =
    { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
library-store-books = Store books
library-store-books-folder = Store books
library-store-books-note =
    { $count ->
        [one] { $count } DRM-protected book is hidden.
       *[other] { $count } DRM-protected books are hidden.
    }
library-covers-grids = Cover grids
library-covers-stacked = Stacked covers
library-covers-latest = Latest covers
library-covers-icons = Folder icons
library-summary-grids = cover grids
library-summary-stacked = stacked covers
library-summary-latest = latest covers
library-summary-icons = folder icons
library-covers-stretched = stretched
library-covers-series = series numbers
library-covers-formats = formats
library-koreader-import = KOReader import
library-kw-folders = books, location, add folder
library-kw-text-files = txt, plain text
library-kw-store-books = kobo, kepub, drm, protected, hidden
library-kw-home = recent, stats, reading stats
library-kw-covers = thumbnails, badges, stretch, aspect ratio, margins
library-kw-koreader = progress, positions, koreader
library-kw-calibre = calibre, wireless device, send to device
library-reset-stats = Reset reading stats
library-reset-stats-note = Deletes the reading time, pages and sessions of every book. Finished dates stay.
library-reset-stats-title = Reset all reading stats?
library-reset-stats-message = The reading time, pages and sessions of every book will be deleted, with your streaks and calendar. Finished dates and your daily goal stay. This can't be undone.
library-kw-reset-stats = statistics, reading time, streaks, clear, delete, start over
catalog-none = None
catalog-count-one = 1 catalogue
catalog-count =
    { $count ->
        [one] { $count } catalogue
       *[other] { $count } catalogues
    }
catalog-add = Add catalogue
catalog-empty-note = Add a catalogue to download books from it on this device, over Wi-Fi.
catalog-save-to = Save books to
catalog-folder-default = Folder with the most books
catalog-folder-default-row = Folder with most books
catalog-folder-auto = Built-in default
catalog-preset = Preset
catalog-preset-other = Other
catalog-name = Name
catalog-address = Address
catalog-username = Username
catalog-password = Password
catalog-login = Login
catalog-test-connection = Test connection
catalog-test-idle = Checks the address and login without downloading.
catalog-testing = Testing the connection…
catalog-test-ok = Connected: the address and login work.
catalog-test-error = { $error }.
catalog-test-login = Wrong username or password
catalog-test-forbidden = The server refused this catalogue
catalog-test-not-a-catalog = This address isn't an OPDS catalog
catalog-test-unreachable = Couldn't reach the server at this address.
catalog-connected-toast = Connected: the address and login work.
catalog-enter-password = Enter a password
catalog-not-set = Not set
catalog-remove = Remove
catalog-remove-title = Remove catalogue?
catalog-remove-message = Remove “{ $name }”? Downloaded books stay in the library. This can't be undone.
catalog-removed-elsewhere = This catalogue was removed elsewhere.
catalog-save-failed = Couldn't save the catalogue
catalog-http-warning = This catalogue isn't encrypted: your login can be read on the network.
catalog-kw-open = opds, calibre, books online, download books
catalog-kw-add = new catalogue, opds
catalog-kw-save-to = downloads folder, where books go
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = catalogue name
catalog-kw-address = opds url, server address
catalog-kw-login = username, password
catalog-kw-test = check connection
catalog-kw-remove = delete catalogue
catalog-kw-folder = downloads folder
catalog-kw-folder-default = automatic folder
settings-what-catalog-folder = where downloaded books go
settings-what-calibre-address = calibre’s address
settings-what-calibre-password = calibre’s password
settings-what-calibre-folder = where calibre sends books
catalog-prev = Previous
catalog-next = Next
catalog-loading = Loading…
catalog-truncated = Showing the first { $limit } entries; this list continues on the server
catalog-search-failed = Couldn't fetch search for this catalogue
catalog-search-placeholder = Search this catalogue
catalog-download = Download
catalog-download-format = Download { $format }
catalog-sample = Sample
catalog-not-available = Not available in Verso
catalog-in-library = In library
catalog-book-gone = This book is no longer in the library
catalog-state-waiting = Waiting
catalog-state-preparing = Preparing…
catalog-state-downloading = Downloading { $percent }%
catalog-state-finishing = Finishing…
catalog-state-downloaded = Downloaded
catalog-sheet-error = { $error }
catalog-err-login = Wrong username or password
catalog-err-wifi-off = Turn Wi-Fi on to download this book
catalog-err-not-connected = Connecting to Wi-Fi…
catalog-err-no-connection = Couldn't connect to Wi-Fi
catalog-err-unreachable = Couldn't reach the catalogue
catalog-err-timeout = The catalogue took too long to answer
catalog-err-busy = The catalogue is busy. Try again later
catalog-err-status = The server answered { $code }
catalog-err-forbidden = The server refused this download
catalog-err-not-found = This book is no longer at the catalogue
catalog-err-too-large = This book is too large to download
catalog-err-space = Not enough space on the { $device }
catalog-err-unreadable = Couldn't read the downloaded book
catalog-err-live-edited = Live data changed. Try downloading again
catalog-err-unsupported = Verso can't read this format
catalog-err-unknown-catalog = This catalogue is no longer saved
catalog-err-disk = Couldn't save the book
catalog-web-invalid = Check the name, address and login, then try again.
catalog-web-not-found = This catalogue is no longer saved
catalog-web-save-failed = Couldn't save the catalogue.
home-recent-books-summary = recent books
home-reading-stats-summary = reading stats
home-continue-only = Continue reading only
home-card-hint = Tap a place to choose what it shows. Some details appear after the book has been opened once.
home-item-series = Series
home-item-synopsis = Synopsis
home-card-sample-title = A Summer by the Sea
home-card-sample-author = Ada Lovelace
home-card-sample-series = The Sea Trilogy
home-card-sample-chapter = The Harbour in Winter
home-card-sample-synopsis = A quiet story of a summer by the water, and the people who come back to it every year.
home-recent-books = Recent books
home-recent-books-note = Shows recently opened books, or unopened books when nothing is in progress.
home-reading-stats = Reading stats
home-reading-stats-note = Shows the Reading stats card at the bottom of Home. Reading time is still recorded.
home-kw-recent = start reading, shelf, covers
home-kw-stats = statistics, time, streak, card
covers-folder-previews = Folder previews
covers-stretch = Stretch covers to fill
covers-stretch-note = Fills the cover frame without margins.
covers-series-badges = Series numbers on covers
covers-series-badges-note = From each book’s series metadata.
covers-kw-previews = thumbnails
covers-kw-stretch = aspect ratio, margins, borders, fit
covers-kw-series = badges
covers-format-tags = Formats on books
covers-format-tags-note = Shows PDF, CBZ, FB2 and other formats on covers and in List view. EPUB, the most common, isn’t shown.
covers-kw-formats = pdf, epub, cbz, fb2, file type, extension, badges
progress-style-solid = Solid
progress-style-dotted = Dotted
progress-by-length = by length
progress-style = Style
progress-style-search = Progress bar style
progress-length = Bar length follows book length
progress-length-note = Longer books get longer bars.
progress-kw-style = reading, percent, dots
progress-kw-length = size, pages
folders-add = Add folder
lookup-dictionaries = Dictionaries
lookup-page-sub = Dictionaries, Get dictionaries and Translate
lookup-dictionaries-sub = StarDict sets, order and folders
lookup-get-dictionaries = Get dictionaries
lookup-get-dictionaries-sub = Free dictionaries to download
lookup-kw-dictionaries = stardict, lookup, definitions, words, languages, text size, font size
lookup-kw-get-dictionaries = download, install, wiktionary, thesaurus
text-files-any-size = Any size
text-files-over-kb = Over { $kb } KB
text-files-min-heading = Minimum size in KB
text-files-min-placeholder = Size in KB
text-files-range-error = Enter 0 to 100,000
text-files-show = Show text files
text-files-kb = { $kb } KB
text-files-min-size = Minimum size
text-files-note = Verso lists .txt files of at least this size. Files named README, LICENSE and similar are always hidden. 0 shows every size.
text-files-kw-show = txt, plain text
text-files-kw-min = txt, kb, small, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Top & bottom bars
page-layout-top = Top bar
page-layout-bottom = Bottom bar
page-layout-progress-only = Progress line only
page-layout-none = No bars
zones-standard = Standard
zones-left-handed = Left-handed
zones-halves = Halves
zones-standard-note = Tap the left side to go back and anywhere else to go forward.
zones-left-handed-note = Tap the right side to go back and anywhere else to go forward.
zones-halves-note = Tap the left half to go back and the right half to go forward.
zones-swipe-tail = Swiping left or right also turns pages. Tap the middle for the Reader Menu.
zones-rtl-turned-off = RTL page turns off
zones-summary-corner = corner tap to bookmark off
zones-summary-mark = reading mark off
zones-label = Tap zones
zones-corner = Tap the top-right corner to bookmark
zones-reading-mark = Long-press a side margin to mark a line
zones-rtl = Flip page turns for RTL books
zones-rtl-note = In Arabic, Hebrew and other right-to-left books, taps, swipes, the page animation, the progress bar and the menu slider run right to left.
zones-kw-label = touch, turn pages, left-handed
zones-kw-corner = remove bookmark
zones-kw-reading-mark = reading mark, dot, where I stopped
zones-kw-rtl = rtl, arabic, hebrew, right-to-left, direction
tap-zone-back = Back
tap-zone-next = Next
tap-zone-menu = Menu
pages-screen = Screen pages
pages-book = Book pages
pages-summary-notes-out = notes out of progress
pages-summary-notes-skipped = notes skipped
pages-numbers = Page numbers
pages-numbers-note = Used in Contents, the Reader Menu, and the lists of highlights and search results. Book pages are the publisher’s when the book has them.
pages-hide-notes = Leave notes out of progress
pages-hide-notes-note = For books whose notes are marked up; Contents sets it for one book.
pages-skip-hidden = Skip hidden sections when turning pages
pages-skip-hidden-note = Turns from the main text jump over notes left out of progress.
pages-chars = Characters per page
pages-chars-note = How many characters make one generated page in a book without publisher page numbers.
pages-kw-chars = generated, characters, book page, stable pages
pages-kw-numbers = book page, publisher, real pages, numbering
pages-kw-hide-notes = footnotes, endnotes, hidden, non-linear, percentage
pages-kw-skip-hidden = footnotes, endnotes, notes, non-linear, page turns
reading-summary-zones = { $zone } tap zones
reading-summary-font = { $font } { $size } pt
reading-summary-koreader = KOReader check
reading-summary-sync = progress sync
reading-swap-buttons = Swap page buttons
reading-swap-buttons-note = Each button turns the other way.
reading-double-tap = Double-tap to turn pages
reading-double-tap-note = Double-tap the back or the side of the Kindle to go to the next page.
reading-koreader = Check KOReader progress
reading-koreader-note = When you open a book, offer KOReader’s newer position.
reading-kw-sync = bookorbit, server, position
reading-kw-swap = reverse, keys
reading-kw-double-tap = tap, back, frame, gesture, next page
reading-kw-koreader = sync, position, koreader
highlights-style = Style
highlights-colour = Colour
highlights-note-colour = Highlight saves new highlights in this style and colour. Picking a style or colour in a highlight’s details, or by long-pressing Highlight, also changes them here.
highlights-note-mono = Highlight saves new highlights in this style. Picking a style in a highlight’s details, or by long-pressing Highlight, also changes it here.
highlights-kw-style = underline, strikethrough
highlights-kw-colour = color
text-summary = { $font } · { $size } pt
text-applies-all-books = Applies to all books
text-sample-1 = The sea lay flat and pale under the early light, a single line of gulls turning slowly above the harbour wall.
text-sample-2 = She folded the letter twice, tucked it between the pages, and set out along the cliff path before the mist lifted.

## Settings: Sleep Screen

sleep-show-book-cover = Book cover
sleep-show-pictures = Pictures
sleep-show-cover-while-reading = Cover while reading
sleep-order-shuffle = Shuffle
sleep-order-in-order = In order
sleep-order-selected = Selected
sleep-fit-fill = Fill
sleep-fit-fit = Fit
sleep-bg-transparent = Transparent
sleep-bg-white = White
sleep-bg-black = Black
sleep-cover-note = The cover of the book you’re reading or read last. For your own pictures, choose Pictures.
sleep-summary-cover-fill = filled cover
sleep-summary-cover-on-white = white behind it
sleep-folder-note = Put PNG or JPEG pictures in verso/sleep over USB, or with Wi-Fi transfer → Files → Sleep pictures.
sleep-subfolders-note = Pictures in subfolders of verso/sleep aren’t used.
sleep-show = Show
sleep-show-search = Sleep screen shows
sleep-cover-fill = Fill the screen with the cover
sleep-cover-fill-search = Sleep cover fills the screen
sleep-cover-background = Cover background
sleep-cover-background-search = Sleep cover background
sleep-order = Order
sleep-order-search = Sleep picture order
sleep-picture = Picture
sleep-none = None
# $folder is sleep-folder-note.
sleep-picture-empty = No pictures ready yet. { $folder }
sleep-fit = Fit
sleep-fit-search = Sleep picture fit
sleep-background = Background
sleep-background-search = Sleep picture background
sleep-background-note = Shows through transparent parts of pictures and Fit’s bars. Transparent shows the screen you left.
# $folder is sleep-folder-note.
sleep-pictures-note =
    { $ready ->
        [0] No pictures ready: the book cover shows instead
        [one] { $ready } picture ready
       *[other] { $ready } pictures ready
    }. { $folder }
sleep-pictures-note-skipped =
    { $ready ->
        [0] No pictures ready: the book cover shows instead
        [one] { $ready } picture ready
       *[other] { $ready } pictures ready
    }, { $skipped } skipped. { $folder }
sleep-kw-show = screensaver, wallpaper, cover, pictures
sleep-kw-cover-fill = screensaver, crop, zoom, scale, bars, fit
sleep-kw-cover-background = screensaver, white, black, bars
sleep-kw-order = screensaver, shuffle, random, single, fixed, one
sleep-kw-fit = screensaver, crop, scale
sleep-kw-background = screensaver, transparent, overlay, white, black

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (no key)
translate-note-google = Google Translate works out of the box with no setup.
translate-note-google-with-key = Google Translate is active. Your saved DeepL { $tier } key is kept if you switch back.
translate-note-deepl-with-key = Using your saved DeepL { $tier } API key. Languages DeepL doesn’t support fall back to Google Translate.
translate-note-deepl-no-key = No DeepL API key saved — using Google Translate until you add one. Paste it in Wi-Fi transfer → Translate.
translate-enter-key = Enter DeepL API key
translate-deepl-key = DeepL API key
translate-type-key = Type key
translate-key-saved = DeepL API key saved
translate-enter-api-key = Enter an API key
translate-provider = Provider
translate-provider-search = Translation provider
translate-remove-key = Remove key
translate-remove-key-search = Remove DeepL key
translate-wifi-transfer = Wi-Fi transfer
translate-key-removed = DeepL API key removed
translate-kw-provider = deepl, google
translate-kw-key = token
translate-kw-transfer = paste, key
updates-summary-available = Verso { $version } is available
updates-summary-auto = checks automatically
updates-summary-manual = checks when you ask
updates-button = Update
updates-card-download = { $size } download
updates-card-download-skipped = { $size } download · Skipped
updates-card-download-checked = { $size } download · Checked { $when }
updates-card-from-file = Ready to install from a file on your { $device }
updates-card-from-file-blocked = On your { $device }, waiting for more files
updates-refused-older = { $name } is for an older Verso.
updates-refused-not-release = { $name } isn’t a Verso release zip from 0.6.0 or later.
updates-refused-needs-newer = { $name } needs a newer Verso.
updates-refused-not-signed = { $name } isn’t signed by Verso, so it was ignored.
updates-refused-damaged = { $name } is damaged.
updates-dev-on = Developer mode on
updates-dev-off = Developer mode off
updates-dev-off-restart = Developer mode off. Restart the { $device } to let it sleep.
updates-install-search = Install update
updates-version = Version
updates-check = Check for updates
updates-whats-new = What’s new
updates-auto-off = Off. Verso checks only when you ask.
updates-auto-dev = Off for development installs.
updates-auto-every = Every { $hours } hours, at start or wake with Wi-Fi on.
updates-auto-check = Check automatically
updates-auto-check-search = Check for updates automatically
updates-go-back = Go back to { $version }
updates-downloads = Downloads
updates-installed-version = Installed: Verso { $version }
updates-kw-version = about, build
updates-kw-check = upgrade, new version
updates-kw-whats-new = release notes, changes
updates-kw-go-back = downgrade, rollback, previous version
wifi-summary-on = on
wifi-summary-off = off
wifi-summary-auto = automatic
wifi-note-turning-on = Turning on…
wifi-note-turning-off = Turning off…
wifi-note-checking = Checking Wi-Fi…
wifi-note-manual-until-sleep = On until the { $device } sleeps, then Auto.
wifi-note-auto-on = Auto. On while something needs it.
wifi-note-auto-off = Auto. Off until something needs it.
wifi-note-on-ssh = On. Turning Wi-Fi off also stops SSH.
wifi-note-on-saved = On. Uses networks saved in { $device } settings.
wifi-note-off = Off. Turn on to use a saved Wi-Fi network.
wifi-note-unknown = Couldn't read Wi-Fi state. Reopen Settings to retry.
wifi-auto-note-90s = Turns Wi-Fi on when something needs it and off 90 seconds later.
wifi-auto-note-later = Starts the next time you open Verso.
wifi-auto-label = Automatic Wi-Fi
wifi-transfer = Wi-Fi transfer
wifi-transfer-code-label = Require code
wifi-transfer-code-note = When off, anyone on the same Wi-Fi can open Wi-Fi transfer. Only turn it off on a trusted network.
wifi-section-developers = For developers
wifi-ssh-label = SSH server
wifi-kw-wifi = wireless, network, internet
wifi-kw-auto = wireless, network
wifi-kw-transfer = upload, send, computer, browser
wifi-kw-code = code, pin, password, pairing, sign-in
wifi-kw-ssh = terminal, remote, developers
ssh-note-starting = Starting…
ssh-note-stopping = Stopping…
ssh-note-port-keys = Port { $port }, key login only
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    or root@{ $ip }. Keeps running after Verso closes. Turn it off to save battery.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Keeps running after Verso closes. Turn it off to save battery.
ssh-note-waiting-wifi = On. Waiting for Wi-Fi to connect…
ssh-note-no-wifi-connection = On, but Wi-Fi hasn’t connected. Check the network in { $device } settings.
ssh-note-no-network = On, but there’s no network. Turn on Wi-Fi to connect.
sync-dir-auto = Automatic
sync-dir-manual = Manual
sync-preset-other = Other
sync-summary-check-only = { $server } · check only
sync-summary-send-only = { $server } · send only
sync-summary-manual = { $server } · Manual
sync-ago-just-now = just now
sync-ago-minutes =
    { $count ->
        [one] { $count } min ago
       *[other] { $count } min ago
    }
sync-ago-hours =
    { $count ->
        [one] { $count } hour ago
       *[other] { $count } hours ago
    }
sync-ago-earlier = earlier
sync-note-wrong-login = Wrong username or password. Automatic sync waits until you change the login.
sync-note-synced = Synced { $when }.
sync-note-unreachable = Couldn't reach the server. Tried { $when }.
sync-note-error = { $error }. Tried { $when }.
sync-note-idle = Sends positions not sent yet and checks the open book.
sync-now = Sync now
sync-label = Sync
sync-search = Progress sync
sync-off-note = Pick up where you left off on a phone, a web reader or another e-reader, through a BookOrbit or KOReader sync server.
sync-check-server = Check the server
sync-send-position = Send my position
# The row on Progress sync that opens Sync options; a short form of its title.
sync-options-row = Sync options
sync-kw-sync = sync, position, bookorbit, koreader, crosspoint, readest, server
sync-kw-check = sync, automatic, manual, pull
sync-kw-send = sync, automatic, manual, push
sync-kw-actions = check, send
sync-http-warning = This server isn’t encrypted: your login and positions can be read on the network.
sync-http-warning-highlights = This server isn’t encrypted: your login, positions and highlights can be read on the network.
sync-koreader-note = KOReader’s public server. Create the account in KOReader first.
sync-crosspoint-library-note = Create an account in the CrossPoint Sync app or on its website first. The app hides books without a title or file name by default.
sync-server-login-missing = { $server } · login not set
sync-username = Username
sync-password = Password
sync-test-connection = Test connection
sync-server-address-heading = Server address
sync-enter-password = Enter a password
sync-server-search = Sync server
sync-not-set = Not set
sync-address = Address
sync-address-search = Sync server address
sync-login = Username and password
sync-testing = Testing the connection…
sync-test-ok = Connected: the address and login work.
sync-test-unreachable = Couldn't reach the server.
sync-test-error = { $error }.
sync-test-bookorbit-login = Wrong username or password. Use the login from Settings → KOReader in BookOrbit, not your BookOrbit sign-in.
sync-test-idle = Checks the address and login without syncing.
sync-connected-toast = Connected
sync-server-kw-preset = bookorbit, koreader, crosspoint, readest, kosync
sync-server-kw-address = server, url
sync-server-kw-login = login, account, user name, sign in, sign out
sync-server-kw-test = check, login
sync-readest-note = EPUB reading positions only. Readest applies them when a book next opens.
sync-readest-sign-in = Sign in with Readest
sync-readest-sign-in-again = Sign in again
sync-readest-account = Signed in as { $username }
sync-readest-test-idle = Checks the sign-in without syncing.
sync-readest-getting-code = Getting a code…
# { $link } is a short web address, such as web.readest.com/link. The code is shown below in large letters.
sync-readest-open = Scan the QR code, or open { $link } and enter this code:
sync-readest-waiting = Waiting for approval…
sync-readest-sign-out = Sign out
sync-readest-signing-out = Signing out…
sync-readest-sign-out-anyway = Sign out anyway
sync-readest-signed-out = Readest signed this { $device } out
sync-readest-note-signed-out = Readest signed this { $device } out. Automatic sync waits until you sign in again.
sync-readest-err-expired = The sign-in code expired
sync-readest-err-refused = Readest refused the sign-in
sync-readest-err-network = Couldn't reach Readest: { $error }
sync-readest-err-status = Readest answered { $code }
sync-readest-err-unreadable = Readest's answer couldn't be read
sync-readest-err-storage = Couldn't save the Readest login
sync-readest-err-key-id = The saved Readest key id isn't valid
sync-send-details = Send book details
sync-send-details-note = Sends each book's title, author, language and file name with its position, so the server can name it.
sync-server-kw-details = sync, metadata, title, author, file name
sync-send-highlights = Send highlights
sync-send-highlights-note = Sends your highlights and their notes to the server. Nothing comes back, and the server may pass them on to services connected there.
sync-send-highlights-readest-note = Notes, colours and edits don't carry over.
sync-send-highlights-unsupported = The server doesn't take highlights.
sync-server-kw-highlights = sync, highlights, notes, clippings
sync-opt-minutes =
    { $count ->
        [one] { $count } min
       *[other] { $count } min
    }
sync-opt-never = Never
sync-opt-always = Always
sync-opt-open-only = open only
sync-opt-wake-only = wake only
sync-opt-checks-off = checks off
sync-opt-no-reading-send = no reading send
sync-opt-every-min =
    { $count ->
        [one] every { $count } min
       *[other] every { $count } min
    }
sync-opt-wifi-never = Wi-Fi never
sync-opt-wifi-always = Wi-Fi always
sync-opt-default = Default
sync-opt-check-open = Check when a book opens
sync-opt-check-wake = Check when the { $device } wakes
sync-opt-check-manual-note = Only used while Check the server is Automatic.
sync-opt-both-checks-off-note = With both off, checking works as Manual (only Sync now checks).
sync-opt-send-reading = Send while reading
sync-opt-send-every-note = Sends on a page turn after this time. Closing and sleeping always send.
sync-opt-send-manual-note = Only used while Send my position is Automatic.
sync-opt-turn-wifi = Turn Wi-Fi on to sync
sync-opt-wifi-auto-note = When opening, waking or closing a book, at this battery level or while charging. Sync now always turns Wi-Fi on.
sync-opt-wifi-manual-note = Only used with Automatic Wi-Fi (Settings → Wi-Fi & transfer).
sync-opt-kw-check-open = sync, check, open, book
sync-opt-kw-check-wake = sync, check, wake, sleep
sync-opt-kw-send-every = sync, send, interval, reading, minutes
sync-opt-kw-wifi = sync, wireless, battery
sync-opt-match = Match books by
sync-opt-match-contents = File contents
sync-opt-match-filename = File name
sync-opt-match-note = Use the same as your other devices.
sync-opt-by-filename = by file name
sync-opt-kw-match = sync, match, document, binary, filename, calibre

## Dictionaries & Lookup (#19)

# $error is a technical reason; $folder a path.
dicts-warn-folder-settings = Dictionary folder settings couldn't be read, so only Verso's folder is searched. { $error }
dicts-warn-folder-absent = { $folder } is not available.
dicts-warn-folder-limit = { $folder } has too many files; some dictionaries may be missing.
dicts-warn-sets-not-added = New dictionaries couldn't be added to sets. { $error }
dicts-warn-prefs-unreadable = Dictionary preferences couldn't be read, so every dictionary is on, in the order found. Changing a dictionary replaces the saved preferences. { $error }
dicts-err-forget-present = Only a missing dictionary can be forgotten. Rescan first.
dicts-err-delete-failed = Couldn't delete the dictionary. { $error }
dicts-err-delete-missing = This dictionary is no longer installed.
dicts-err-delete-not-native = Only a dictionary in Verso's folder can be deleted here.
dicts-err-delete-read-detail = The installed dictionaries couldn't be read.
dicts-err-delete-stopped = The dictionary service stopped. Try again.
dicts-err-prefs-reread = Dictionary preferences could be read again, so nothing was changed. Make the change again.
dicts-err-prefs-too-big = Dictionary preferences exceed the 1 MiB limit. Remove unused sets or forget missing dictionaries first.
dicts-assigned-to = Assigned to { $name }
dicts-built-in = Built-in
dicts-card-always-bottom = Always at the bottom
dicts-card-away-from-word = Opens away from the word
dicts-card-away-sub = Off: the small card opens away from the word
dicts-card-text-size = Text size
dicts-card-text-size-hint = Automatic follows the book’s font size, from 9 to 14 pt. You can also change it on the card, with Aa.
dicts-delete = Delete
dicts-delete-dictionary = Delete…
dicts-delete-dictionary-message = Delete “{ $name }”? Its files are removed from Verso's dictionaries folder, and it is forgotten in every set. This can't be undone.
dicts-delete-dictionary-title = Delete dictionary
dicts-delete-set-message = Delete “{ $name }”? Its dictionary order, on/off choices and languages are removed. Books that used it switch to the set for their language, or Default.
dicts-delete-set-title = Delete set
dicts-deleting = Deleting…
dicts-detail-from-pack = From Get dictionaries: { $name }.
dicts-detail-read-error = Read error:
dicts-detail-source = Source:
dicts-detail-source-path = Source path:
dicts-details = Details
dicts-details-title = Dictionary details
dicts-disable = Disable
dicts-edit-language-codes = Edit language codes
dicts-editor-languages-placeholder = Language codes
dicts-editor-set-placeholder = Set name
dicts-enable = Enable
dicts-enter-set-name = Enter a set name
dicts-folders = Folders
dicts-forget = Forget dictionary
dicts-forget-sub = Remove its preferences from every set
dicts-get-dictionaries = Get dictionaries
dicts-hint-languages = Language codes, separated by commas: en, ru, fr. Empty clears them. Assigning a language moves it from its previous set.
dicts-hint-new = New sets start with every dictionary off. Turn them on in the order you want them tried.
dicts-hint-rename = Choose a name for this dictionary set.
dicts-invalid-language-tag = Invalid language tag
dicts-languages = Languages
dicts-loc-needs-preparation = Needs preparation · { $location }
dicts-loc-read-error = Read error · { $location }
dicts-lookup-card = Lookup card
dicts-missing = Missing
dicts-missing-details = This dictionary is no longer on disk. Its order and on/off choices are kept in every set until you forget it.
dicts-missing-title = Missing dictionary
dicts-move-error = Couldn’t move this dictionary. Tap Rescan and try again.
dicts-new-set = New set
dicts-no-read-error = No read error.
dicts-not-installed = Not installed
dicts-note-card = The card opens at the size you last left it: the expand button beside × switches it. In landscape, the bottom means the right side.
dicts-note-checking = Checking dictionaries…
dicts-note-dictionary-other = This dictionary is in another folder, so it can only be turned off here.
dicts-note-dictionary-pack = This dictionary came from Get dictionaries. Remove it there.
dicts-remove-in-get-dictionaries = Remove in Get dictionaries
dicts-note-empty-set = No dictionaries found. Add a folder or copy StarDict files into Verso’s dictionaries folder.
dicts-note-set = Lookups try the numbered dictionaries in order. Tap a circle to turn one on or off.
dicts-note-sets = Changes save immediately. Tap a row to manage it.
dicts-note-warnings = Some folders or preferences had problems. Tap here for details.
dicts-note-wordforms = Used to find base forms when a dictionary has no entry for a word. Tap a row for details.
dicts-problems-title = Dictionary problems
dicts-rename = Rename
dicts-rescan = Rescan
dicts-retry-reading = Retry reading
dicts-save-prefs-error = Couldn’t save dictionary preferences: { $error }
dicts-save-setting-error = Couldn’t save the setting
dicts-section-options = Options
dicts-set-default = Default
dicts-set-fallback-sub = Fallback for books without an assigned set
dicts-set-languages-sub = Languages: { $languages }
dicts-set-no-languages = No languages assigned
dicts-title = Dictionaries
dicts-title-dictionary = Dictionary
dicts-title-new-set = New set
dicts-title-rename-set = Rename set
dicts-title-set = Dictionary set
dicts-title-set-languages = Set languages
dicts-unassigned = Unassigned
dicts-unavailable = That dictionary is no longer available
dicts-unreadable-tap = Couldn’t be read · Tap for details
dicts-wordforms = Word forms
dicts-wordforms-builtin-detail = Built into Verso.
dicts-wordforms-details-title = { $language } word forms
dicts-wordforms-error-detail = Couldn’t be read, so { $language } words get no base forms. Rescan tries again.
dicts-wordforms-files = Files in the hunspell folder: { $files }
dicts-wordforms-footer = When a dictionary has no entry for a selected { $language } word, Verso looks up its base forms instead.
dicts-wordforms-hunspell-detail = Source: Hunspell dictionary { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
        [one] { $count } needs attention
       *[other] { $count } need attention
    }
dicts-wordforms-none = None installed
dicts-wordforms-not-installed-detail = Not installed. When a release offers it, { $language } word forms are in Settings → Updates & downloads → Downloads.
dicts-wordforms-not-used = Not used ({ $why }): { $files }
dicts-wordforms-offer-sub = Not installed · A { $size } download
dicts-wordforms-pack-detail = Source: { $source }
dicts-wordforms-row-title = { $language } word forms
dicts-wordforms-russian-available = Russian available
dicts-wordforms-unsupported-detail = The Hunspell dictionary { $dictionary } uses the { $encoding } encoding, which Verso can’t read, so { $language } words get no base forms. Install a UTF-8 copy of it and tap Rescan.
dicts-wordforms-unsupported-sub = Unsupported encoding { $encoding } · use a UTF-8 copy
dicts-wordforms-unused-first = only the first by name is used
dicts-wordforms-unused-own = { $language } uses its own word forms
lookup-action-extend = Extend
lookup-action-highlight = Highlight
lookup-action-note = Note
lookup-action-search = Search
lookup-bar-dict = Dict
lookup-bar-extend = Extend
lookup-bar-highlight = Highlight
lookup-bar-note = Note
lookup-bar-search = Search
lookup-bar-translate = Translate
lookup-bar-wiki = Wiki
lookup-base-forms-of =
    { $count ->
        [one] Base form of “{ $query }”
       *[other] Base forms of “{ $query }”
    }
lookup-char-count =
    { $count ->
        [one] { $count } character
       *[other] { $count } characters
    }
lookup-choice-chosen = Chosen
lookup-choice-this-book = This book
lookup-choose-language = Choose language
lookup-connecting-wifi = Connecting to Wi-Fi…
lookup-dict-current = Current
lookup-download = Download
lookup-download-size = Download ({ $size })
lookup-empty-query = Look up a word
lookup-entry-count =
    { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }
lookup-forms-hint = Russian word forms find base forms like читать for читала.
lookup-found-count = { $count } found
lookup-layout-error = Couldn't lay out this text: { $error }
lookup-looking-up = Looking up…
lookup-entry-no-text = This entry has no supported text definition.
lookup-entries-omitted = [Further entries omitted]
lookup-manage = Manage dictionaries
lookup-match-base-form = { $headwords } (base form)
lookup-match-current = Current
lookup-match-parts = { $headwords } (parts)
lookup-msg-disabled = All dictionaries are disabled. Open Dictionaries to enable one.
lookup-msg-incomplete = Search incomplete: some dictionaries couldn’t be read. Open Manage dictionaries for details.
lookup-msg-missing = No dictionaries found. Add a StarDict dictionary to Verso's dictionaries/ folder, then open Dictionaries and tap Rescan.
lookup-msg-no-result = No definition found. Edit the word above, or switch dictionary sets.
lookup-msg-no-result-long = No definition found. Try another dictionary set.
lookup-msg-read-error = Couldn’t read this entry. Open Manage dictionaries for details, or choose another result.
lookup-parts-of = Parts of “{ $query }”
lookup-picker-back = Back
lookup-picker-choose-set = Choose a set for this book
lookup-picker-no-languages = No assigned languages
lookup-picker-set-change = Set: { $set } · Change
lookup-preparing = Preparing…
lookup-provider-deepl-api-key = With your API key
lookup-provider-deepl-no-from = Doesn’t translate from { $language }, so Google answers
lookup-provider-deepl-no-into = Doesn’t translate into { $language }, so Google answers
lookup-provider-google = Google Translate
lookup-provider-google-sub = No setup needed
lookup-retry = Retry
lookup-save-prefs-error = Couldn't save dictionary preferences
lookup-searching = Searching…
lookup-size-automatic = Automatic
lookup-submit = Look up
lookup-tab-dictionary = Dictionary
lookup-tab-translate = Translate
lookup-tab-wikipedia = Wikipedia
lookup-title-dictionary = Look up word
lookup-title-translate = Translate text
lookup-title-wikipedia = Search Wikipedia
lookup-translate-already-in = This is already { $language }
lookup-translate-already-in-body = It’s in the language you translate into. Choose another one for it.
lookup-translate-auto = Auto
lookup-translate-auto-detected = Auto ({ $language })
lookup-translate-detect-auto = Detect automatically
lookup-translate-fallback-from = { $service } · DeepL doesn’t translate from { $language }
lookup-translate-fallback-into = { $service } · DeepL doesn’t translate into { $language }
lookup-translate-fallback-no-key = { $service } · No DeepL key saved
lookup-translate-into-which = Translate into which language?
lookup-translate-unasked = Edit the words above to translate them.
lookup-translate-waiting = Translating…
lookup-wiki-empty-article = This article has no text to show.
lookup-wiki-no-article-edit = Edit the words above, or choose another language.
lookup-wiki-no-exact = No exact match · { $count }
lookup-wiki-opening = Opening “{ $title }”…
lookup-wiki-other-matches = Other matches
lookup-wiki-redirected = Redirected from “{ $from }”
lookup-wiki-result-count =
    { $count ->
        [one] { $count } result
       *[other] { $count } results
    }
lookup-wiki-searching = Searching { $language } Wikipedia…
lookup-wiki-unasked = Edit the words above to look them up.
lookup-word-placeholder = Word
online-err-busy = Too many requests from this network. Wait a minute, then retry.
online-err-choose-another-language = Choose another language.
online-err-connecting = Try again in a moment.
online-err-no-article = It may have been moved or deleted.
online-err-no-connection = Check that a saved network is in range, then retry.
online-err-query-too-long = Look up a few words at a time.
online-err-quota = You’ve reached your monthly character limit. Switch to Google in Settings, or try again later.
online-err-refused = It answered “{ $code }”. Try again later.
online-err-status = It answered with error { $code }. Try again later.
online-err-text-too-long = Select up to 4,000 characters at a time.
online-err-timeout = The connection may be slow.
online-err-title-busy = { $service } is busy
online-err-title-connecting = Wi-Fi is still connecting
online-err-title-language = { $service } doesn’t have this language
online-err-title-no-article = No article found
online-err-title-no-connection = Couldn’t connect to Wi-Fi
online-err-title-problem = { $service } had a problem
online-err-title-query-too-long = Too long to look up
online-err-title-quota = { $service } quota exceeded
online-err-title-same-language = Both languages are the same
online-err-title-text-too-long = Too long to translate
online-err-title-timeout = { $service } took too long to answer
online-err-title-tls = Couldn’t make a secure connection
online-err-title-unauthorized = { $service } rejected the API key
online-err-title-unreachable = Couldn’t reach { $service }
online-err-title-wifi-off = Wi-Fi is off
online-err-tls = Check that the { $device }’s date and time are right, then retry.
online-err-too-large = The answer is too large to show.
online-err-unauthorized = Check your DeepL API key in Settings → Dictionaries & translation → Translate, or paste it in Wi-Fi transfer.
online-err-unreachable = This network may have no internet access.
online-err-unreadable = The answer couldn’t be read.
online-err-wifi-off = Turn it on from the top drawer or { $device } settings, then retry.

## Setup, Wi-Fi Transfer, Downloads & Get Dictionaries (#20)

setup-page-welcome = Welcome
setup-page-library = Library
setup-page-turning = Turning pages
setup-page-layout = Your page
setup-page-koreader = From KOReader
setup-page-ready = Ready
setup-skip = Skip
setup-back = Back
setup-next = Next
setup-finish = Start reading
setup-skip-setup = Skip setup
setup-start = Start
setup-add-folder = Add another folder…
setup-welcome-subtitle = A few choices before you start. Each one can be changed later in Settings.
setup-library-intro = Verso shows EPUB, PDF, FB2, comic, Markdown and text books in the folders switched on here, and in their subfolders.
setup-turning-hint-portrait = Tap the page above to try it. Swiping left or right also turns pages.
setup-turning-hint-landscape = Tap the page on the left to try it. Swiping left or right also turns pages.
setup-zone-back = Back: the previous page.
setup-zone-next = Next: the next page.
setup-zone-menu = Menu: contents, notes, text size and more.
setup-zone-bookmark = Bookmark: marks the page, or removes its mark.
setup-corner-note = Tap it again to remove the bookmark.
setup-gesture-menu = Tap the middle of a page for the menu.
setup-gesture-drawer = Swipe down from the top for light, Wi-Fi and Settings.
setup-gesture-lookup = Long-press a word to look it up in the dictionary.
setup-gesture-bookmark = Tap the top-right corner to bookmark a page.
setup-updates-every = Every { $hours } hours, only when Wi-Fi is already on.
setup-ready-rerun = Run setup again: Settings → Help.
setup-koreader-intro = Bring reading progress, highlights, notes and bookmarks over from KOReader, for every book in your library.
setup-waiting-library = Waiting for the library scan…
setup-page-count = { $current } of { $total }
transfer-stop-title = Stop Wi-Fi transfer?
transfer-stop-message = A file is still being received. Stopping now will cancel it.
transfer-keep-waiting = Keep waiting
transfer-stop-button = Stop
transfer-restart-title = Restart Verso to apply changes
transfer-restart-button = Restart
transfer-exit-button = Exit
transfer-restart-message = You changed Verso’s data over Wi-Fi. Verso reads it when it starts, and until then it may save over your changes. Restart now to apply them.
transfer-exit-message = You changed Verso’s data over Wi-Fi. Exit Verso and open it again to apply your changes; until then it may save over them. Exit doesn’t save.
transfer-later-toast = Verso may save over your changes until it starts again.
transfer-restarting = Restarting…
transfer-stopping = Stopping…
transfer-start-again = Start again
transfer-saved-networks = Verso uses the networks saved in { $device } settings.
transfer-starting-title = Turning on Wi-Fi…
transfer-waiting-title = Waiting for Wi-Fi to connect…
transfer-no-network-title = Wi-Fi hasn’t connected
transfer-no-network-note = Check the network in { $device } settings, then try again.
transfer-stopped-title = Wi-Fi transfer stopped
transfer-stopped-idle-note = It stops after 10 minutes without activity, to save battery.
transfer-stopped-slept-note = It stops while the { $device } sleeps.
transfer-failed-wifi-title = Couldn’t turn on Wi-Fi
transfer-failed-wifi-note = Try again, or turn Wi-Fi on in { $device } settings.
transfer-failed-port-title = Port 80 is in use
transfer-failed-port-note = Another program on the { $device } is using it.
transfer-failed-server-title = Couldn’t start Wi-Fi transfer
transfer-failed-server-note = Try again. verso.log has the details.
transfer-open-prompt = On your phone or computer, open
transfer-or-ip = or { $ip }
transfer-code-label = Code
transfer-code-note = Same Wi-Fi network only. The QR code includes the code.
transfer-locked-label = Sign-in locked
transfer-locked-note = Too many wrong codes. Tap Done, then open Wi-Fi transfer again for a new code.
transfer-no-code-label = No code needed
transfer-no-code-note = Anyone on this Wi-Fi network can open it. Turn the code back on in Settings → Wi-Fi & transfer.
transfer-received-label = Received
transfer-received-empty = Books and dictionaries you send show up here.
transfer-activity-receiving = receiving…
transfer-activity-deleted = Deleted: { $name }
transfer-activity-dictionary = Dictionary: { $name }
transfer-setting-catalogs-saved = Catalogues saved from the web page
transfer-setting-sync-saved = Sync login saved
transfer-setting-translate = Translate: { $provider }
calibre-title = Calibre
calibre-disconnect = Disconnect
calibre-slept-title = Disconnected
calibre-slept-note = The connection stops while the { $device } sleeps.
calibre-searching-title = Looking for calibre…
calibre-start-note = In calibre, click Connect/share, then Start wireless device connection.
calibre-connecting-title = Connecting to { $host }…
calibre-connected-title = Connected to “{ $library }”
calibre-connected-note = On { $host }. Send books from calibre, and they appear in your library.
calibre-not-found-title = Calibre not found
calibre-not-found-note = In calibre, click Connect/share, then Start wireless device connection. Your computer must be on the same Wi-Fi network. If it still isn’t found, type calibre’s address in Settings → Library → Calibre.
calibre-failed-address-title = Calibre’s address isn’t valid
calibre-failed-address-note = Check it in Settings → Library → Calibre. It looks like 192.168.1.20:9090.
calibre-failed-connect-title = Couldn’t connect to { $host }
calibre-failed-connect-note = Check that calibre’s wireless device connection is still on, then try again.
calibre-failed-connect-typed-note = Check calibre’s address in Settings → Library → Calibre, and that its wireless device connection is on.
calibre-failed-library-title = Can’t receive books
calibre-failed-lost-title = Connection lost
calibre-failed-lost-note = Calibre or the Wi-Fi network stopped answering.
calibre-ended-title = Calibre disconnected
calibre-ended-note = Calibre ended the connection.
calibre-wrong-password-title = Wrong password
calibre-wrong-password-note = Calibre asks for a password. Check it in Settings → Library → Calibre.
calibre-busy-title = Calibre is busy
calibre-busy-note = Calibre is connected to { $device }. Disconnect it there, then try again.
calibre-busy-another = another device
calibre-received-label = Received
calibre-received-empty = Books you send from calibre show up here.
calibre-receiving = Receiving “{ $title }”
calibre-receiving-count = { $this } of { $total }
calibre-received =
    { $count ->
        [one] { $count } book received
       *[other] { $count } books received
    }
calibre-deleted =
    { $count ->
        [one] { $count } book deleted
       *[other] { $count } books deleted
    }
calibre-not-received = not received
calibre-connect = Connect to calibre
calibre-connect-note = First, in calibre, click Connect/share, then Start wireless device connection.
calibre-kw-connect = calibre, wireless, send to device
calibre-address = Calibre address
calibre-address-automatic = Automatic
calibre-address-note = Automatic finds calibre on your Wi-Fi network. If it can’t, type the address calibre shows, like 192.168.1.20:9090.
calibre-kw-address = ip, host, port, server
calibre-address-invalid = Type an address like 192.168.1.20:9090.
calibre-address-is-catalog = Catalogue addresses go in Library → Catalogs.
calibre-password = Password
calibre-password-none = None
calibre-kw-password = password
calibre-folder-default = In the first library folder
calibre-folder-default-sub = In { $folder }
calibre-err-no-library-folder = Add a library folder first.
calibre-err-records-read = Couldn’t read the list of books calibre sent.
calibre-err-records-save = Couldn’t save the list of books calibre sent: { $error }
calibre-err-file-name = Couldn’t pick a file name: { $error }
calibre-err-make-folder = Couldn’t make the folder { $folder }.
calibre-err-folder = Can’t send books to { $folder }: { $error }.
calibre-err-restart-first = Restart Verso on the { $device } first.
calibre-err-name-taken = Another book from calibre is already on the { $device } under this name.
calibre-err-format = Verso can’t read this kind of book.
calibre-err-write = Couldn’t write the book: { $error }
calibre-err-save-book = Couldn’t save the book: { $error }
calibre-err-delete = Couldn’t delete { $name }: { $error }
downloads-install = Install
downloads-remove = Remove
downloads-row-installed = Installed · { $size }
downloads-row-available = { $size } download
downloads-row-from-file = From a file on your { $device } · { $size }
downloads-row-update-first = { $size } download · Update Verso first
downloads-checking = Checking for downloads…
downloads-note = Installing or removing fonts or word forms restarts Verso. Your books, settings and reading positions stay as they are.
downloads-empty-title = No downloads yet
downloads-empty-note = Optional fonts and word forms show up here when a release offers them.
downloads-update-first = Update Verso first
downloads-update-first-note = Downloads come from the newest release, Verso { $version }. Update in Settings → Updates & downloads.
module-remove-title = Remove { $name }?
module-remove-message = Verso restarts to Home to remove it. Its { $size } of files are deleted with the next update or download.
module-install-message = { $about }{ $download } download, { $unpacked } once installed. Verso restarts to Home to install it.
module-install-from-file-message = { $about }Installs from the { $size } file on your { $device }, with no download. { $unpacked } once installed. Verso restarts to Home to install it.
module-fonts-reopen-note = Verso needs to lay out books again. They may take longer to open the first time.
module-blocked-remove = Start Verso normally to remove downloads.
module-blocked-install = Start Verso normally to install downloads.
get-dicts-heading-books = In your books’ languages
get-dicts-heading-others = Other languages
get-dicts-state-installed = Installed
get-dicts-state-update = Update
get-dicts-state-waiting = Waiting
get-dicts-state-preparing = Preparing…
get-dicts-state-downloading = Downloading { $percent }%
get-dicts-state-unpacking = Unpacking…
get-dicts-state-installing = Installing…
get-dicts-state-removing = Removing…
get-dicts-thesaurus = { $language } thesaurus
get-dicts-licence = Licence: { $licence }.
get-dicts-source = Source: { $url }
get-dicts-search-placeholder = Language or dictionary
get-dicts-needs-newer = Update Verso
get-dicts-failed = Failed
get-dicts-note-fetching = Getting the list of dictionaries…
get-dicts-note-stale = Showing the list from { $date }. { $error }
get-dicts-note-checking = Checking for new dictionaries…
get-dicts-note-ready = Dictionaries install in the background and are ready at once. Tap one for details.
get-dicts-toast-removed = Removed { $name }
get-dicts-toast-ready = { $name } is ready
get-dicts-empty-search = No dictionaries match
get-dicts-empty = No dictionaries to show
pack-sheet-installed = Installed: { $unpacked }.
pack-sheet-removing = Removing its { $unpacked }.
pack-sheet-large = A large download: { $download }, and { $unpacked } once installed. Connect the charger first.
pack-sheet-update = Update: { $download } download, { $unpacked } once installed.
pack-sheet-available = { $download } download, { $unpacked } once installed.
pack-sheet-needs-newer = It needs Verso { $version } or newer. Update Verso in Settings → Updates & downloads.
get-dicts-action-update = Update
get-dicts-action-stop = Stop

## Weekdays & Reading Stats (#25)

weekday-short-1 = Mon
weekday-short-2 = Tue
weekday-short-3 = Wed
weekday-short-4 = Thu
weekday-short-5 = Fri
weekday-short-6 = Sat
weekday-short-7 = Sun
weekday-initial-1 = M
weekday-initial-2 = T
weekday-initial-3 = W
weekday-initial-4 = T
weekday-initial-5 = F
weekday-initial-6 = S
weekday-initial-7 = S
stats-books-count =
    { $count ->
        [one] { $count } book
       *[other] { $count } books
    }
stats-books-empty-all = No books read yet.
stats-books-empty-finished = No books finished yet.
stats-books-finished-count =
    { $count ->
        [one] { $count } finished
       *[other] { $count } finished
    }
stats-calendar-landscape-note = { $duration } · { $days }d
stats-calendar-tap-hint = Tap a day for sessions
stats-cell-hours-min = { $hours }h{ $minutes }
stats-chart-daily = Daily reading
stats-chart-days-read = { $days } read
stats-chart-days-read-goal = { $days } read · { $goal } goal
stats-chart-monthly = Monthly reading
stats-chart-weekly = Weekly reading
stats-chart-yearly = Yearly reading
stats-chart-pages-goal = { $days } read · { $goal } pages goal
stats-compact-min = { $minutes }m
stats-compact-pages = { $pages }p
stats-daily-goal-heading = Daily reading goal
stats-daily-goal-label = Daily goal
stats-day-empty = No reading recorded on this day.
stats-day-summary = { $duration } · { $pages } · { $sessions }
stats-day-title = { $weekday }, { $date }
stats-days =
    { $count ->
        [one] { $count } day
       *[other] { $count } days
    }
stats-days-compact = { $days }d
stats-empty-note = Open a book and read a few pages. Your reading time, streaks and history will appear here.
stats-empty-title = No reading stats yet
stats-filter-all = All
stats-filter-finished = Finished
stats-finished-date = Finished: { $date }
stats-finished-on = Finished { $date }
stats-first-read = First read: { $date }
stats-goal-kind-pages = Pages
stats-goal-kind-time = Time
stats-goal-left = { $duration } left
stats-goal-met = Goal met
stats-goal-pages-label =
    { $count ->
        [one] { $formatted } page
       *[other] { $formatted } pages
    }
stats-goal-pages-left =
    { $count ->
        [one] { $formatted } page left
       *[other] { $formatted } pages left
    }
stats-goal-pages-pill =
    { $count ->
        [one] Goal: { $goal } page
       *[other] Goal: { $goal } pages
    }
stats-goal-pages-today-progress =
    { $count ->
        [one] Today: { $done } / { $goal } page
       *[other] Today: { $done } / { $goal } pages
    }
stats-goal-pill = Goal: { $goal }
stats-goal-today-progress = Today: { $done } / { $goal }
stats-group-by-book = Group by book
stats-kpi-avg-day = Avg / reading day
stats-kpi-books-finished = Books finished
stats-kpi-days-read = Days read
stats-kpi-pages-read = Pages read
stats-kpi-reading-pace = Reading pace
stats-kpi-time-read = Time read
stats-legend-less = Less
stats-legend-more = More
stats-longest-label = Longest
stats-month-finished =
    { $count ->
       *[other] { $count } finished
    }
stats-no-sessions = No sessions
stats-no-time-logged = No time logged
stats-pace-wpm = { $wpm } wpm
stats-pages =
    { $count ->
        [one] { $formatted } page
       *[other] { $formatted } pages
    }
stats-period-month = { $month } { $year }
stats-period-range = { $y1 } – { $y2 }
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } { $year }
stats-reading-sessions = Reading sessions ({ $count })
stats-removed-from-library = Removed from library
stats-removed-tag = Removed
stats-reset = Reset
stats-reset-book = Reset
stats-reset-book-title = Reset reading stats?
stats-reset-book-message = The reading time, pages and sessions of { $title } will be deleted. Its finished dates stay. This can't be undone.
stats-reset-done = Reading stats reset
stats-reset-error = Couldn't reset the reading stats
stats-save-goal-error = Couldn't save the goal
stats-save-setting-error = Couldn't save the setting
stats-sessions-count =
    { $count ->
        [one] { $count } session
       *[other] { $count } sessions
    }
stats-set-goal = Set goal
stats-short-hours = { $hours }h
stats-short-hours-min = { $hours }h { $minutes }m
stats-short-kpages = { $thousands }k
stats-span-all-time = All-time
stats-span-month = Month
stats-span-week = Week
stats-span-year = Year
stats-status-finished = Finished
stats-status-rereading = Reading again
stats-streak-label = Streak
stats-tab-books = Books
stats-tab-calendar = Calendar
stats-tab-overview = Overview
stats-thousands-sep = ,
stats-title = Reading stats
stats-under-min-short = <1m
stats-untimed-finished = Marked finished. No reading time was recorded in Verso (imported or finished earlier).
stats-untimed-finished-on = Marked finished on { $date }. No reading time was recorded in Verso (imported or finished earlier).
stats-untitled = Untitled
stats-zero-mins = 0 min

## Wi-Fi Transfer Web App (#27)

web-book-added = Added “{ $title }”.
web-book-added-as = Added “{ $title }” (saved as { $filename }).
web-book-dnf = did not finish
web-book-dnf-progress = did not finish · { $percent }%
web-book-done = done
web-book-done-rereading = done · re-reading { $percent }%
web-book-download-title = Download { $name }
web-book-finished-title = Finished { $date }
web-book-invalid-header = { $name }: This file isn't a valid { $format }. Use the Files tab for other files.
web-book-new = new
web-book-unsupported = { $name }: only EPUB, PDF, FB2, comic (CBZ, CBT), Markdown and text (TXT) books can be added here. Use the Files tab for other files.
web-book-word = book
web-books-drop = Drop books here, or
web-books-empty = No books in the library yet.
web-books-formats = Accepts .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown, and .txt files.
web-books-group-loose = Loose books
web-books-group-root-loose = { $root } (loose)
web-books-group-store-books = Store books
web-books-readonly = Books are read-only until Verso restarts, because you changed its data in Files. Tap Done on the { $device }, then Restart.
web-books-search-empty = No books match “{ $query }”.
web-cancel = Cancel
web-catalog-add = Add catalogue
web-catalog-address = Address
web-catalog-confirm-delete = This removes the catalogue from Verso. Downloaded books stay in the library.
web-catalog-delete-failed = Couldn't remove the catalogue.
web-catalog-edit = Edit { $name }
web-catalog-empty = No catalogues yet. Add one to download books from it on this { $device }, over Wi-Fi.
web-catalog-http-hint = This catalogue isn’t encrypted: your login can be read on the network.
web-catalog-name = Name
web-catalog-password = Password
web-catalog-password-hint = The password is never shown again: leave it empty to keep the saved one. This page isn’t encrypted, so others on the network could read the login: enter it only on a network you trust.
web-catalog-password-placeholder = Saved (leave empty to keep it)
web-catalog-preset = Preset
web-catalog-readonly = Catalogues are read-only until Verso restarts, because you changed its data in Files. Tap Done on the { $device }, then Restart.
web-catalog-remove = Remove
web-catalog-save = Add catalogue
web-catalog-save-edited = Saved the catalogue.
web-catalog-save-failed = Couldn't save the catalogue.
web-catalog-saved = Added “{ $name }”.
web-catalog-username = Username
web-choose-dest-first = Choose a destination folder first.
web-choose-files = Choose files
web-close = Close
web-confirm-delete-all-title = Delete all of “{ $name }”?
web-confirm-delete-book = This removes the book file and your reading progress from the { $device }.
web-confirm-delete-dict = This removes the dictionary and its index cache from Verso's folder.
web-confirm-delete-file = This removes the file from the { $device }.
web-confirm-delete-folder-fallback = This removes the folder and everything in it.
web-confirm-delete-koreader = KOReader and all its settings, reading progress and highlights will be gone. This can't be undone.
web-confirm-delete-library = This is, or holds, a library folder: every book in it is deleted, with its reading progress. This can't be undone.
web-confirm-delete-link = This removes the link from the { $device } (the target isn't deleted).
web-confirm-delete-shot = This removes the screenshot from the { $device }.
web-confirm-delete-title = Delete “{ $name }”?
web-create = Create
web-deepl-key-hint = Free keys (up to 500,000 characters/month at deepl.com) end with :fx; Pro keys are detected automatically. Languages DeepL doesn’t support fall back to Google Translate. Your key is stored only on this { $device } and omitted from problem reports. This page isn’t encrypted, so others on the network could read the key: paste it only on a network you trust.
web-deepl-key-label = DeepL API key
web-deepl-key-placeholder = Paste DeepL API key (Free keys end with :fx)
web-deepl-key-removed = Removed DeepL API key.
web-deepl-key-saved = Saved DeepL API key and switched to DeepL.
web-deepl-paste-first = Paste a DeepL API key first.
web-deepl-remove = Remove key
web-deepl-save = Save key
web-deepl-saved-badge = ✓ Saved
web-delete = Delete
web-delete-book-failed = Couldn't delete the book.
web-delete-dict-failed = Couldn't delete the dictionary.
web-delete-everything = Delete everything
web-delete-failed = Couldn't delete it.
web-delete-label = Delete { $name }
web-delete-shot-failed = Couldn't delete the screenshot.
web-deleted-item = Deleted “{ $name }”.
web-dict-fallback-name = dictionary
web-dict-incomplete = Dictionary files are incomplete.
web-dict-installed = Installed { $name }.
web-dict-start-failed = Couldn't start dictionary upload.
web-dict-unpacking = unpacking…
web-dict-unsupported-archive = { $name }: unsupported archive format. Unpack it first, or re-pack it as .zip, .tar.gz or .tar.bz2.
web-dict-unsupported-file = { $name }: send a .zip, .tar.gz or .tar.bz2 archive, or loose StarDict files. Use the Files tab for other files.
web-dict-upload-cancelled = Cancelled dictionary upload.
web-dict-upload-incomplete = The dictionary upload didn't finish. Try it again.
web-dict-words =
    { $count ->
        [one] { $formatted } word
       *[other] { $formatted } words
    }
web-dicts-drop = Drop a StarDict archive or loose files here, or
web-dicts-empty = No dictionaries installed yet.
web-dicts-formats = Accepts .zip, .tar.gz, .tar.bz2, or loose .ifo/.idx/.dict/.syn files.
web-dicts-installed =
    { $count ->
        [one] { $count } dictionary installed
       *[other] { $count } dictionaries installed
    }
web-dismiss = Dismiss
web-download = Download
web-download-all-zip = Download all (.zip)
web-download-label = Download { $name }
web-enter-name = Enter a name.
web-files-drop = Drop files here, or
web-files-files-count =
    { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
web-files-folders-count =
    { $count ->
        [one] { $count } folder
       *[other] { $count } folders
    }
web-files-locked = Read-only: Verso or the jailbreak needs this as it is. To change it, turn on developer mode: on the { $device }, tap the version line in Settings → Updates & downloads five times.
web-files-locked-system = Read-only, even in developer mode: the { $device }’s system needs this as it is.
web-files-live-note = Verso uses changes here after it restarts: tap Done on the { $device }, then Restart. Until then the Books tab is read-only.
web-restart-first = Restart Verso to apply your edits first: tap Done on the { $device }.
web-files-protected = You can open this folder and add files to it, but not rename, move or delete it: Verso or the { $device } needs it where it is.
web-files-show-hidden = Show hidden files
web-files-shortcut-books = Books
web-files-shortcut-fonts = Fonts
web-files-shortcut-dictionaries = Dictionaries
web-files-shortcut-exports = Exports
web-files-shortcut-screenshots = Screenshots
web-files-shortcut-sleep = Sleep pictures
web-files-shortcut-reports = Reports
web-files-shortcut-everything = Everything
web-folder-create-failed = Couldn't create folder.
web-folder-created = Created folder “{ $name }”.
web-folder-empty = This folder is empty.
web-folder-holds = This folder holds { $files } and { $folders } ({ $size }). Everything in it is deleted.
web-folder-holds-more = This folder holds more than { $files } and { $folders } ({ $size }). Everything in it is deleted.
web-folder-name-placeholder = Folder name
web-folder-open-failed = Couldn't open that folder.
web-folder-readonly = This folder is read-only.
web-footer-source = Source code (AGPLv3)
web-gone-body = Open Wi-Fi transfer on the { $device } again, then reload this page.
web-gone-title = Wi-Fi transfer has stopped
web-hl-all = All highlights
web-hl-all-error = Couldn't load highlights.
web-hl-all-filter-empty = No highlights match these filters.
web-hl-all-results =
    { $count ->
        [one] { $count } result
       *[other] { $count } results
    }
web-hl-all-search-label = Search all highlights
web-hl-all-search-placeholder = Search all highlights…
web-hl-books-count =
    { $count ->
        [one] { $count } book with highlights
       *[other] { $count } books with highlights
    }
web-hl-bookmarks-count =
    { $count ->
        [one] { $count } bookmark
       *[other] { $count } bookmarks
    }
web-hl-by-book = By book
web-hl-chip-bookmarks = Bookmarks
web-hl-chip-notes = Notes
web-hl-color-blue = Blue
web-hl-color-green = Green
web-hl-color-orange = Orange
web-hl-color-pink = Pink
web-hl-color-yellow = Yellow
web-hl-count =
    { $count ->
        [one] { $count } highlight
       *[other] { $count } highlights
    }
web-hl-copy = Copy
web-hl-copied = Copied
web-hl-download-label = Download highlights for { $name }
web-hl-download-title = Download Markdown highlights
web-hl-empty = No highlights yet.
web-hl-filter-label = Filter highlights
web-hl-notes-count =
    { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
web-hl-preview-bookmark = Bookmark
web-hl-preview-error = Couldn't load this book's highlights.
web-hl-preview-label = Preview highlights for { $name }
web-hl-preview-loading = Loading highlights…
web-hl-preview-note = Note
web-hl-preview-search-empty = No highlights match “{ $query }”.
web-hl-preview-search-label = Search this book's highlights
web-hl-preview-search-placeholder = Search highlights…
web-hl-preview-title = Preview highlights
web-hl-preview-untitled = Untitled
web-hl-preview-untitled-chapter = Untitled chapter
web-hl-search-empty = No highlighted books match “{ $query }”.
web-hl-show-more = Show more ({ $count } left)
web-hl-style-highlight = Highlight
web-hl-style-strikethrough = Strikethrough
web-hl-style-underline = Underline
web-hl-view-label = Highlights view
web-kept-existing = Kept the file already there: { $name }.
web-loading = Loading…
web-login-busy = Wait a moment, then try again.
web-login-locked = Too many wrong codes. Sign-in is locked: on the { $device }, tap Done, then open Wi-Fi transfer again for a new code.
web-login-new-code = Too many tries. The { $device } now shows a new code.
web-login-wrong = That code didn't work. Check the code on the { $device }.
web-more-queued =
    { $count ->
       *[other] { $count } more queued
    }
web-move = Move
web-move-confirm-title = Move “{ $name }”?
web-move-dialog-title = Move “{ $name }”
web-move-failed = Couldn't move it.
web-move-here = Move here
web-move-label = Move { $name }
web-needs-documents-move = The { $device } keeps its books in “documents”: once it's moved, the { $device }'s Home won't find them.
web-needs-documents-rename = The { $device } keeps its books in “documents”: once it's renamed, the { $device }'s Home won't find them.
web-needs-koreader-move = KOReader needs this folder: once it's moved, KOReader won't start.
web-needs-koreader-rename = KOReader needs this folder: once it's renamed, KOReader won't start.
web-needs-library-move = This is, or holds, one of Verso's library folders: once it's moved, Verso won't show its books until you add the new place in Settings → Library.
web-needs-library-rename = This is, or holds, one of Verso's library folders: once it's renamed, Verso won't show its books until you add the new place in Settings → Library.
web-new-folder-btn = + New folder
web-new-folder-label = New folder name
web-new-name-label = New name
web-no-folders-here = No folders here.
web-ok = OK
web-provider-google = Google Translate
web-rename = Rename
web-rename-confirm-title = Rename “{ $name }”?
web-rename-dialog-title = Rename “{ $name }”
web-rename-failed = Couldn't rename it.
web-rename-label = Rename { $name }
web-replace = Replace
web-replace-body = A file with this name is already in this folder.
web-replace-title = Replace “{ $name }”?
web-save = Save
web-save-to = Save to:
web-search-books-label = Search books
web-search-books-placeholder = Search books…
web-search-highlighted-label = Search highlighted books
web-settings-catalogs = Catalogs
web-settings-sync = Sync
web-settings-translation = Translation
web-shot-close = Close preview
web-shot-next = Next screenshot
web-shot-prev = Previous screenshot
web-shot-view = View { $name }
web-shot-viewer-label = Screenshot preview — use left and right arrows to browse, Escape to close
web-shots-count =
    { $count ->
        [one] { $count } screenshot
       *[other] { $count } screenshots
    }
web-shots-empty = No screenshots yet. On the { $device }, tap the Screenshot tile in the top drawer to capture after 3 seconds.
web-shots-newest = Newest
web-shots-oldest = Oldest
web-shots-sort-label = Sort screenshots
web-signin-code-label = Code
web-signin-connect = Connect
web-signin-prompt = Enter the code shown on your { $device }.
web-signin-warning = This page isn’t encrypted: use Wi-Fi transfer only on a network you trust.
web-size-b = { $value } B
web-size-gb = { $value } GB
web-size-kb = { $value } KB
web-size-mb = { $value } MB
web-status-battery = { $percent }% battery
web-status-battery-charging = { $percent }% battery, charging
web-status-free = { $size } free
web-sync-address = Server address
web-sync-address-needs-password = Enter the password again for the new server.
web-sync-enter-password = Enter the password first.
web-sync-http-hint = This server isn’t encrypted: your login and positions can be read on the network.
web-sync-koreader-hint = KOReader’s public server is chosen on the { $device }, so the address isn’t used.
web-sync-crosspoint-hint = CrossPoint Sync’s hosted server is chosen on the { $device }, so the address isn’t used.
web-sync-readest-hint = Readest signs in on the { $device }: Settings → Reading → Progress sync.
web-sync-readest-signed-in-hint = Signed in to Readest. Readest signs in on the { $device }: Settings → Reading → Progress sync; sign out there too.
web-sync-login = Progress sync login
web-sync-mode-off = Progress sync is off. Turn it on and choose the server on the { $device }: Settings → Reading → Progress sync.
web-sync-mode-on = Turn sync on or off and choose the server on the { $device }: Settings → Reading → Progress sync.
web-sync-password = Password
web-sync-password-hint = Only a hash of the password is kept on this { $device }, and it is never shown again: leave the password empty to keep the saved one. This page isn’t encrypted, so others on the network could read the login: enter it only on a network you trust.
web-sync-password-placeholder = Saved (leave empty to keep it)
web-sync-readonly = Sync settings are read-only until Verso restarts, because you changed its data in Files. Tap Done on the { $device }, then Restart.
web-sync-save-failed = Couldn't save the sync settings.
sync-web-address-too-long = The address is too long.
sync-web-address-spaces = An address can’t contain spaces.
sync-web-address-scheme = Start the address with https:// or http://.
sync-web-address-needs-password = Enter the password again for the new server.
sync-web-invalid-username = Invalid username.
sync-web-password-empty = Enter a password.
sync-web-password-too-long = The password is too long.
web-sync-saved = Saved the sync login. Tap Test connection on the { $device } to check it.
web-sync-username = Username
web-tab-books = Books
web-tab-dictionaries = Dictionaries
web-tab-files = Files
web-tab-highlights = Highlights
web-tab-screenshots = Screenshots
web-tab-settings = Settings
web-translate-hint-deepl = DeepL ({ $tier }) is active for supported languages; other languages fall back to Google Translate.
web-translate-hint-deepl-no-key = DeepL is selected, but no API key is saved yet — using Google Translate until you paste one below.
web-translate-hint-google = Google Translate is active. Works out of the box with no API key.
web-translate-readonly = Translation settings are read-only until Verso restarts, because you changed its data in Files. Tap Done on the { $device }, then Restart.
web-translate-save-failed = Couldn't save translation settings.
web-translate-switched-deepl = Switched to DeepL.
web-translate-switched-google = Switched to Google Translate.
web-translation-provider = Translation provider
web-upload-cancelled = Cancelled { $name }.
web-upload-failed-status = Upload failed ({ $status }).
web-upload-incomplete = { $name }: the upload didn't finish. Try it again.
web-uploaded-file = Uploaded { $name }.
web-uploading = Uploading

## Text Sheet, Reader Menu, Layout, Reader, Search & Notes (#29)

text-sheet-tab-text = Text
text-sheet-tab-format = Format
text-sheet-font = Font
text-sheet-font-cap = FONT
text-sheet-size-cap = SIZE
text-sheet-weight-cap = WEIGHT
text-sheet-line-spacing-cap = LINE SPACING
text-sheet-contrast-cap = CONTRAST
text-sheet-word-spacing-cap = WORD SPACING
text-sheet-word-spacing = Word spacing
text-sheet-alignment-cap = ALIGNMENT
text-sheet-paragraphs-cap = PARAGRAPHS
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Spacing
text-sheet-paragraph-spacing-cap = PARAGRAPH SPACING
text-sheet-hyphenation = Hyphenation
text-sheet-book-styles = Book styles
text-sheet-book-margins = Book margins
# A switch: whether the book's own line heights count.
text-sheet-book-line-spacing = Book line spacing
text-sheet-align-book = Book
text-sheet-align-left = Left
text-sheet-align-justify = Justify
text-sheet-para-book = Book
text-sheet-para-indent = Indent
text-sheet-para-spaced = Spaced
text-sheet-para-both = Both
text-sheet-pt = { $value } pt
font-publisher = Publisher font
font-inter-default = Inter (default)
font-loading = Loading fonts…
font-more = More fonts…
font-more-faces = { $faces } · { $size } download
font-more-size = { $size } download
reader-menu-contents = Contents
reader-menu-notes = Notes
reader-menu-view = View
reader-menu-layout = Layout
layout-title = Page layout
layout-bar-top = Top bar
layout-bar-bottom = Bottom bar
layout-margin-side = Side
layout-margin-top = Top
layout-margin-bottom = Bottom
layout-progress-off = Off
layout-progress-top = Top
layout-progress-bottom = Bottom
layout-margin-mm = { $value } mm
layout-picker-nothing = Nothing
layout-bars-cap = BARS
layout-progress-line-cap = PROGRESS LINE
layout-chapter-marks = Chapter marks
layout-margins-cap = MARGINS
layout-margins-mm-cap = MARGINS (MM)
layout-reset = Reset
layout-two-pages = Two pages in landscape
layout-text-to-footer = Extend text to the footer
layout-tap-slot-hint = Tap a slot to change what it shows
reader-opening-book = Opening book
reader-laying-out = Laying out…
reader-book-fallback = Book
reader-save-place-error = Couldn't save your place
reader-save-text-error = Couldn't save text settings
reader-open-picture-error = Couldn’t open this picture
reader-no-panels-found = No panels found on this page
reader-select-text-error = Couldn't select text
reader-highlight-style-error = Couldn’t remember the highlight style
reader-save-dict-set-error = Couldn’t save the dictionary set for this book
reader-save-wiki-lang-error = Couldn’t save the Wikipedia language for this book
reader-save-translate-lang-error = Couldn’t save the translation language
reader-save-translate-service-error = Couldn’t save the translation service
reader-save-card-size-error = Couldn’t save the card size
reader-save-lookup-text-size-error = Couldn’t save the text size
reader-back-previous = Back to where you were
reader-back-page = Back to p. { $page }
end-read-in = Read in { $time }
end-read-in-days =
    Read in { $time } across { $days } { $days ->
        [one] day
       *[other] days
    }
end-undo = Undo
end-home = Home
end-next-book = Next: { $title }
end-finished = Finished
offer-lost = Couldn't find your KOReader position. Opened at the start.
offer-another-device = Another device
offer-card-title = { $device }: p. { $page } · { $percent }%
offer-ahead = Ahead of this page
offer-behind = Behind this page
offer-ahead-at = { $age } · ahead of this page
offer-behind-at = { $age } · behind this page
offer-go-there = Go there
offer-stay-here = Stay here
sync-pill-go-there = { $device }: p. { $page } · Go there
image-fit = Fit
bookmark-remove-title = Remove bookmark and its note?
bookmark-remove-several-message = This page has several bookmarks, and one has a note. Removing them deletes the note too.
bookmark-remove-one-message = This bookmark has a note. Removing the bookmark deletes the note too.
bookmark-remove-action = Remove
search-title = Search in book
search-placeholder = Word or phrase
search-submit = Search
search-return = Return
search-return-page = Return to page { $page }
search-result-page = { $chapter } · page { $page }
search-results = Results
search-show-bar = Show bar
search-counter = { $current } of { $total }
search-prompt = Type a word or phrase
search-error = Couldn't search this book: { $error }
search-searching = Searching… { $percent }%
search-searching-matches =
    { $count ->
        [one] { $count } match
       *[other] { $count } matches
    } so far · { $percent }%
search-no-matches = No matches for “{ $query }”
search-matches =
    { $count ->
        [one] { $count } match
       *[other] { $count } matches
    }
search-first-matches =
    { $count ->
        [one] First { $count } match
       *[other] First { $count } matches
    }
notes-title = Notes
notes-note-title = Note
notes-bookmark-label = Bookmark
notes-not-ready = Highlights aren't ready to save yet. Try again in a moment.
notes-highlight-missing = This highlight is no longer here.
notes-filter-all = All
notes-filter-highlights = Highlights
notes-filter-bookmarks = Bookmarks
notes-import-button = Import from KOReader
notes-export = Export
notes-exporting = Exporting…
notes-exported-to = Exported to { $path }
notes-export-error = Couldn't export: { $error }
notes-jump-passage = Jump to passage
notes-jump-page = Jump to page
notes-remove = Remove
notes-add-note = Add note
notes-edit-note = Edit note
notes-delete-note = Delete note
notes-adjust = Adjust
notes-retry-saving = Retry saving
notes-koreader-path-placeholder = KOReader metadata path
notes-write-placeholder = Write a note
notes-locating = Locating…
notes-unresolved = Unresolved
notes-row-note = Note: { $note }
notes-blank-page = A page without text
notes-page-short = p. { $page }
notes-page-with-book = p. { $screen } (book { $book })
notes-no-color-highlights = No { $color } highlights
notes-empty-highlights = No highlights yet
notes-empty-bookmarks = No bookmarks yet
notes-empty-all = No highlights or bookmarks yet
notes-loading = Loading notes…
notes-load-error = Couldn't load highlights: { $error }
notes-saved = Saved
notes-saved-after-retry = Saved after retry
notes-save-error = Couldn't save highlights and notes: { $error }
notes-bookmark-error = Couldn't bookmark the page: { $error }
notes-limit-note = A note can hold up to { $limit } characters.
notes-import-validating = Reading and validating…
notes-import-error =
    Couldn't preview this import: { $error }

    Preview again to continue.
notes-import-path-changed = The path changed. Preview the new file to see what it contains.
notes-import-choose-file = Choose a metadata.epub.lua file and preview the import.
notes-import-confirm = Confirm import
notes-import-preview = Preview import
notes-import-text-changed = Text layout changed. Preview the import again.
notes-import-highlights-changed = Highlights changed. Preview the import again.
notes-import-summary =
    New: { $highlights ->
        [one] { $highlights } highlight
       *[other] { $highlights } highlights
    }, { $bookmarks ->
        [one] { $bookmarks } bookmark
       *[other] { $bookmarks } bookmarks
    } · { $duplicates } already imported · { $unresolved } unresolved · { $unsupported } unsupported
notes-import-unresolved-highlights = Unresolved highlights are imported without a page.
notes-import-unresolved-bookmarks = Unresolved bookmarks are left out.
notes-import-one-way = One-way import. KOReader files stay untouched.
extend-previous = Previous
extend-next = Next
extend-done = Done
extend-save = Save
extend-cancel = Cancel

## Home, Books, Library & Book Details (#31)

common-delete = Delete
book-author-unknown = Unknown author
book-details-author = Author: { $author }
book-details-file = File: { $path }
book-details-format = Format: { $format }
book-details-language = Language: { $language }
book-details-metadata-error = Metadata error: { $error }
book-details-series = Series: { $series }
book-details-status = Status: { $status }
book-details-status-pinned = Status: { $status } (pinned to Home)
book-details-status-removed = Status: { $status } (removed from Home)
book-details-title = Details
book-stats-days-read = Days read: { $days }
book-stats-first-read = First read: { $date }
book-stats-heading = Reading stats
book-stats-pace = Reading pace: { $pace } words/min
book-stats-pages-read = Pages read: { $pages }
book-stats-time-read = Time read: { $duration }
book-status-did-not-finish = Did not finish
book-status-finished = Finished
book-status-new = New
book-status-rereading = re-reading { $percent }%
home-card-library = Library
home-card-stats = Reading stats
home-card-stats-short = Stats
home-choose-folders = Choose folders
home-continue-reading = Continue reading
home-crash-details = Details
home-crash-help = Copy it with Wi-Fi transfer → Files → Reports (or over USB) and attach it to a bug report. For full device details, use Settings → Help → Create problem report.
home-crash-notice = Verso closed unexpectedly. A report was saved.
home-crash-saved-to = A problem report was saved to:
home-crash-title = Verso closed unexpectedly
home-finding-books = Finding your books
home-finding-books-ellipsis = Finding your books…
home-folder-missing = Verso can't find your library folder. It may have been renamed, moved or deleted.
home-no-books = No books yet. Verso reads EPUB, PDF, FB2, comic, Markdown and text files.
home-open-library-prompt = Open a book from Library to start reading
home-recent-heading = Recent books
home-send-books = Send books over Wi-Fi
home-start-reading = Start reading
home-stats-goal-met = Goal met · { $amount } today
home-stats-goal-met-short = Goal met today
home-stats-goal-min = { $done } / { $goal } today
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
        [one] { $done }/{ $goal } page
       *[other] { $done }/{ $goal } pages
    }
home-stats-goal-pages-today =
    { $count ->
        [one] { $done } / { $goal } page today
       *[other] { $done } / { $goal } pages today
    }
home-stats-none-week = None this week
home-stats-none-yet = No reading yet
home-stats-pages-week = { $amount } this week
home-stats-today = { $duration } today
home-stats-week = { $duration } this week
home-title = Home
home-update-action = Update
home-update-available = Verso { $version } is available
home-update-from-file = Verso { $version } from a file
library-action-delete = Delete
library-action-delete-dots = Delete…
library-action-details = Details
library-action-folder-details = Details
library-action-mark-all-finished = Mark all finished
library-action-mark-all-unfinished = Mark all unfinished
library-action-mark-dnf = Mark did not finish
library-action-mark-finished = Mark finished
library-action-mark-unfinished = Mark unfinished
library-action-move = Move
library-action-new-folder = New folder…
library-action-open = Open
library-action-paste = Paste
library-action-pin = Pin to Home
library-action-remove-home = Remove from Home
library-action-rename = Rename…
library-action-search-folder = Search in this folder
library-action-search-group = Search in this group
library-action-select = Select
library-action-select-all = Select all
library-action-synopsis = Synopsis
library-action-unpin = Unpin from Home
library-add-books-hint = Add books, then tap Refresh.
library-clash-apply-all = Apply to remaining
library-clash-book = “{ $name }” or its KOReader data already exists here.
library-clash-file = “{ $name }” already exists here.
library-clash-folder = A folder named “{ $name }” already exists here.
library-clash-keep-both = Keep both
library-clash-skip = Skip
library-clash-title = Name already taken
library-count-items =
    { $count ->
        [one] 1 item
       *[other] { $count } items
    }
library-count-other-files =
    { $count ->
        [one] 1 other file
       *[other] { $count } other files
    }
library-count-results =
    { $count ->
        [one] 1 result
       *[other] { $count } results
    }
library-counting-folder = Counting folder contents…
library-counting-selection = Counting selected items…
library-create-button = Create
library-delete-book-body = “{ $title }” and its reading progress will be removed from this device.
library-delete-book-error = Couldn't delete the book: { $error }
library-delete-book-title = Delete book?
library-delete-books-with-progress =
    { $count ->
        [one] 1 book and its reading progress
       *[other] { $count } books and their reading progress
    }
library-delete-folder-body = “{ $name }” and everything in it will be removed from this device: { $items }.
library-delete-folder-empty =
    { $count ->
        [0] The empty folder “{ $name }” will be removed from this device.
        [1] “{ $name }” and the empty folder in it will be removed from this device.
       *[other] “{ $name }” and the { $count } empty folders in it will be removed from this device.
    }
library-delete-folder-partial = { $error }. { $books } removed before it stopped.
library-delete-folder-title = Delete folder?
library-delete-selection-body = { $items } will be removed from this device.
library-delete-selection-title = Delete selection?
library-delete-selection-with-folders = The selection and everything in its folders will be removed from this device: { $items }.
library-deleted-book-keep-sidecar = Deleted “{ $name }”, but couldn't remove its KOReader data
library-deleted-items = Deleted { $items }
library-deleted-items-sidecars = Deleted { $items } (kept { $books } of KOReader data)
library-deleted-name = Deleted “{ $name }”
library-deleted-partial-header = Deleted { $deleted } of { $total }:
library-deleted-sidecars-stayed = Deleted, but their KOReader data stayed behind:
library-deleting = Deleting…
library-deleting-items = Deleting { $items }…
library-deletion-incomplete-title = Deletion incomplete
library-empty = Empty
library-empty-books = No books yet
library-empty-folder = This folder is empty
library-empty-genres = No genres. They come from the books' own tags: EPUB subjects, calibre tags, Markdown tags.
library-empty-group = This group is empty
library-empty-series = No series. They come from EPUB, FB2 and calibre metadata.
library-finding-books = Finding books
library-finding-books-ellipsis = Finding books…
library-folder-books-including-subfolders = { $books }, including subfolders
library-folder-created = Folder created
library-folder-details-title = Folder details
library-folder-name-placeholder = Folder name
library-folder-path = Folder path
library-folder-renamed = Folder renamed
library-go-to-page = Go to page
library-loading-states = Loading reading states…
library-mark-confirm-finished = Mark finished
library-mark-confirm-unfinished = Mark unfinished
library-mark-folder-finished-body =
    { $count ->
        [one] Mark 1 book in “{ $name }” and its subfolders as finished? Reading positions are kept.
       *[other] Mark { $count } books in “{ $name }” and its subfolders as finished? Reading positions are kept.
    }
library-mark-folder-finished-title = Mark folder finished?
library-mark-folder-finished-unknown-body = Mark the books in “{ $name }” and its subfolders as finished? Reading positions are kept.
library-mark-folder-unfinished-body =
    { $count ->
        [one] Mark 1 book in “{ $name }” and its subfolders as unfinished? They return to where you stopped reading.
       *[other] Mark { $count } books in “{ $name }” and its subfolders as unfinished? They return to where you stopped reading.
    }
library-mark-folder-unfinished-title = Mark folder unfinished?
library-mark-folder-unfinished-unknown-body = Mark the books in “{ $name }” and its subfolders as unfinished? They return to where you stopped reading.
library-mark-group-finished-body =
    { $count ->
        [one] Mark 1 book in “{ $name }” as finished? Reading positions are kept.
       *[other] Mark { $count } books in “{ $name }” as finished? Reading positions are kept.
    }
library-mark-group-finished-title = Mark all finished?
library-mark-group-finished-unknown-body = Mark the books in “{ $name }” as finished? Reading positions are kept.
library-mark-group-unfinished-body =
    { $count ->
        [one] Mark 1 book in “{ $name }” as unfinished? They return to where you stopped reading.
       *[other] Mark { $count } books in “{ $name }” as unfinished? They return to where you stopped reading.
    }
library-mark-group-unfinished-title = Mark all unfinished?
library-mark-group-unfinished-unknown-body = Mark the books in “{ $name }” as unfinished? They return to where you stopped reading.
library-marked-dnf = Marked did not finish
library-marked-finished = Marked finished
library-marked-group-finished = Marked { $books } in “{ $name }” finished
library-marked-group-partial = Couldn't save book status: { $error }. { $books } marked.
library-marked-group-unfinished = Marked { $books } in “{ $name }” unfinished
library-marked-unfinished = Marked unfinished
library-marking-progress = Marking “{ $name }”…
library-missing-folders-line1 =
    { $count ->
        [1] Verso can't find the library folder { $paths }. It may have been renamed, moved or deleted.
       *[other] Verso can't find the library folders { $paths }. They may have been renamed, moved or deleted.
    }
library-missing-folders-line2 =
    { $count ->
        [1] Choose your folders again, or tap Refresh if it's back.
       *[other] Choose your folders again, or tap Refresh if they're back.
    }
library-move-cancelled =
    { $skipped ->
        [0] Moved { $moved } of { $total } · rest left in place
       *[other] Moved { $moved } of { $total } · { $skipped } skipped · rest left in place
    }
library-move-failed-header =
    { $skipped ->
        [0] Moved { $moved } of { $total } before it stopped.
       *[other] Moved { $moved } of { $total } ({ $skipped } skipped) before it stopped.
    }
library-move-incomplete-title = Move incomplete
library-move-partial-toast = Moved { $moved } of { $total } before it stopped
library-moved-items =
    { $skipped ->
        [0] Moved { $items }
       *[other] Moved { $items } · { $skipped } skipped
    }
library-new-folder-title = New folder
library-no-books-found-in = No books found in { $paths }.
library-no-books-short = No books
library-open-book-removed = Book was removed
library-open-state-unreadable = Couldn't read this book's saved place. Try again in a moment.
library-page-of = Page { $page } of { $pages }
library-paste-choose-dest = Choose a destination folder
library-paste-choose-other = Choose a different folder
library-paste-inside-moving = Cannot paste inside a moving folder
library-paste-or-cancel-first = Paste or cancel first
library-pin-limit = Up to { $max } books can be pinned. Unpin one first.
library-pinned = Pinned to Home
library-removed-from-home = Removed from Home
library-rename-button = Rename
library-rename-folder-title = Rename folder
library-row-dnf = DNF
library-save-choices-error = Couldn't save the sort and view: { $error }
library-save-nav-error = Couldn't save library navigation: { $error }
library-save-status-error = Couldn't save book status: { $error }
library-scanning = Scanning…
library-scope-author = This author
library-scope-folder = This folder
library-scope-genre = This genre
library-scope-group = This group
library-scope-series = This series
library-search-empty-scope = No books in this scope.
library-search-no-match = No matching books. Try another title, author or filename.
library-search-placeholder = Title, author, series or genre
library-search-title = Search
library-selection-changed = The selection changed; choose again
library-selection-count =
    { $count ->
        [one] 1 selected
       *[other] { $count } selected
    }
library-selection-moving = Moving { $items }
library-selection-word = selected
library-starts-with = Starts with { $start }
library-synopsis-empty = This book has no synopsis
library-synopsis-empty-sheet = This book has no synopsis.
library-synopsis-error = Couldn't read the synopsis: { $error }
library-synopsis-title = Synopsis
library-title = Library
library-unpinned = Unpinned from Home
library-updated = Library updated
library-view-label = View
library-view-list = List
library-view-tiles = Tiles
