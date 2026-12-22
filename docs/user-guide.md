# Verso User Guide

Verso is a fast, modern e-reader for jailbroken Kindles. This guide covers
installing it, reading, organising your library, looking words up,
transferring books over Wi-Fi, importing from KOReader, updating and
reporting problems. The latest version lives online at
[verso-reader.app/guide](https://verso-reader.app/guide), alongside the
[roadmap](https://verso-reader.app/roadmap).

---

## 1. Install, launch and uninstall

**Requirements:** a jailbroken Kindle on firmware **5.16.3** or later (or the
final firmware for older supported models, listed below), with one of these
ways to start Verso:

- the **Universal Hotfix**, which lets you start Verso straight from your
  Kindle library, with no KUAL needed;
- **KPM**, recommended on 5.19.4 and later, where KUAL is broken;
- **KUAL**.

Older models whose final update came earlier are supported on that firmware,
starting Verso from the Kindle library (with the Universal Hotfix) or from
KUAL: **5.16.2.1.1** on the Paperwhite 3, Basic 2, Oasis 1 and Oasis 2,
**5.13.6** on the Voyage, and **5.12.2.2** on the Paperwhite 2 and Basic
(2014). The full list of supported devices is at
[verso-reader.app/install#devices](https://verso-reader.app/install#devices).

1. Plug the Kindle into your computer over USB, download `verso-<version>.zip`
   from [verso-reader.app/install](https://verso-reader.app/install), and
   unpack it into the top folder of the Kindle drive (`/mnt/us/` on the
   Kindle). This adds `verso/`, `extensions/verso/` and `documents/Verso.sh`.
2. Eject the Kindle and tap **Verso** in your Kindle library (with the
   Universal Hotfix), or start it with KUAL or KPM below.

**If an "Application Error" dialog appears after you quit Verso:** this can
happen on firmware 5.12.2.2, the last firmware for older Kindles such as the
Paperwhite 2, when you start Verso from the Kindle library with an old
Universal Hotfix. Versions before v2.3.5 show the dialog. Update the Universal
Hotfix to v2.3.7 or newer to fix it. You can also start Verso from KUAL
instead.

**Other ways to install and start Verso:**

- **KPM:** use this on 5.19.4 and later if `.sh` items don't show up in your
  library, or if you prefer a package manager. It installs Verso over Wi-Fi,
  with no computer. The Kindle's search bar silently drops any command with a
  `.` or `:` in it, so you add Verso's repository from kTerm, a terminal app.
  Connect the Kindle to Wi-Fi. Type `;kpm install kterm` in the search bar,
  and then `;kpm launch kterm` to open kTerm. In kTerm, type
  `/var/local/kmc/bin/kpm add-repo https://updates.verso-reader.app/kpm.json`
  and then `/var/local/kmc/bin/kpm install verso`. Close kTerm and start Verso
  with `;kpm launch verso` in the search bar. You only need to add the
  repository once. Over SSH, run the same two commands. If KPM reports a
  permission or database error, run each one as
  `/var/local/kmc/bin/su -c "<command>"` instead.
- **KPM without Wi-Fi:** this needs kTerm already installed, or SSH. Download
  the `.kpkg` file from the release, such as `verso-0.6.8.kpkg`. Copy it over
  USB to the top folder of the Kindle drive, next to the `documents` folder,
  not inside it. Keep its name exactly as it is; some browsers add `.gz` or
  `.tar` to it, so remove anything added. Eject the Kindle, open kTerm and run
  the command with the real file name, for example
  `/var/local/kmc/bin/kpm install file:///mnt/us/verso-0.6.8.kpkg`.
- **KUAL:** the same zip adds a KUAL entry. Open **KUAL → Verso → Start Verso**.

**Copying from Windows to newer Kindles:** newer Kindles connect to a
computer over MTP instead of as a USB drive. On these, Windows may copy the
`verso` folder as a single file named `verso` instead of a folder. It may
also hang when deleting or replacing files in the `documents` folder. If this
happens, install with KPM over Wi-Fi instead, which copies nothing.

While Verso runs, its launcher pauses Amazon's interface in the background.
When you exit Verso, or if it crashes, you always return to Amazon's home
screen. Verso won't start while KOReader is running or while the Kindle is
asleep.

- **Connecting USB while reading:** when you plug the Kindle into a computer,
  Verso asks what to do. **Exit to connect to computer** goes back to Amazon's
  interface so you can transfer files over USB. **Keep reading** stays in Verso
  and charges. A wall charger just charges, without asking.
- **Where files live** (`/mnt/us/` on the Kindle is the top folder of the USB
  drive):
  - the app and its logs: `/mnt/us/verso/`
  - your data: `/mnt/us/verso/data/`
  - problem reports: `/mnt/us/verso/reports/`
  - the KUAL entry: `/mnt/us/extensions/verso/`
  - the library launcher: `/mnt/us/documents/Verso.sh`
- **First launch:** a short setup walks you through Welcome, Library folders,
  tap zones, page layout, KOReader import (when KOReader is installed) and
  gestures. The language button at the top of Welcome changes the interface
  language (see [Settings](#11-settings-sleep-screen-and-problem-reports)).
  Folders that hold books are found and ticked for you. Every choice is saved
  right away, and you can skip any step. To go through setup again,
  use **Settings → Help → Run setup again**.
- **Uninstall:** if you want to keep your progress, highlights, notes and
  exports, first copy `verso/data/` (`/mnt/us/verso/data/`) somewhere safe.
  Then, over USB, delete `verso`, `extensions/verso`, `documents/Verso.sh` and
  `documents/Verso.sh.sdr` from the top folder of the Kindle drive. If you
  installed with KPM, you can run `;kpm uninstall verso` instead; it keeps
  `/mnt/us/verso/data/`. Verso never touches system files or your books.

---

## 2. Home and Library

Verso opens on **Home**:

- **Top bar:** the battery (tap it to open the Top Drawer), **Search**,
  **Rescan** (picks up books you've added, moved or changed), **Wi-Fi
  transfer**, **Settings** (a dot on it means an update is available) and
  **Exit**.
- **Continue reading** shows the book in progress (or being re-read) that you
  opened last. **Recent books** shows up to four more (three in landscape). You
  can pin up to four books from any book's action menu; pinned books come first
  in **Recent books** (most recently pinned first), and unpinned recent books
  fill any slots left. While a pinned book is in **Continue reading**, it shows
  only there. In landscape, where **Recent books** has room for three, a fourth
  pin waits until you rotate back or unpin another book. Did-not-finish books
  can't be pinned, and pinning isn't offered while **Recent books** is off.
  When nothing is in progress and no books are pinned, **Start
  reading** offers up to eight books you haven't opened yet, newest first. You
  can turn **Recent books** or **Reading stats** off in **Settings → Library →
  Home**; your reading time is still recorded.
  You can also choose which details the **Continue reading** card shows, in
  **Settings → Library → Home → Continue reading**. The page shows a sketch of
  the card with five places: one under the author, and two rows of two above
  the progress bar. Tap a place to choose what it shows, or **Nothing** to
  leave it empty. The card starts with the chapter title and the time left in
  the book. A place stays hidden when the book has nothing to show there.
  Chapter, page and time details appear once you have opened the book.
  **Synopsis** can only go under the author. It fills the free space on the
  card, and stays hidden when fewer than two lines fit.
- **No books yet:** when the first scan finds no books, Home offers **Send
  books over Wi-Fi** and **Choose folders**.
- **Notice bar:** a bar above the bottom cards tells you when an update is
  available, or when Verso saved a crash report after an unexpected exit.
- **Library card:** opens the folder browser.

### Reading stats

The **Reading stats** card shows how long you've read today or this week. Time
counts only while a page is on screen with no menu or card over it, and only
for pages you stay on for between 2 seconds and 5 minutes; a page left longer
than that means you stepped away, so it doesn't count at all.

Pages count the same way: a page counts once when you leave it after staying
between 2 seconds and 5 minutes (and at sleep, close or quit), including back
turns and pages with pictures. These are screen pages, not the book's printed
pages, so a bigger font needs fewer pages for the same text and landscape
holds more text per page than portrait.

The stats have three tabs:

- **Overview:** totals from this week up to all time, a chart, your streaks and
  an optional daily **goal**. The goal is in time (up to 8 hours, in steps of
  15 minutes) or in pages (up to 1,000 pages: steps of 5 up to 50, of 10 up to
  200, then of 50). Tap **Goal** to open the picker, choose **Time** or
  **Pages**, and step the value; each kind keeps its own value, and holding a
  stepper side repeats on screen and saves when you lift your finger. With a
  goal set, the Overview shows today's progress against it (*Goal met* once
  you've reached it). A page goal also changes what the streaks, the chart
  (bars, values and the week's goal line) and the Calendar count in: pages
  instead of time. The totals box, the Calendar's month summary and the day and
  book sheets still show time. With the goal **Off**, everything is in time.
- **Calendar:** swipe between months, and tap a day to see its reading
  sessions. Under a page goal, each day shows its page count and is shaded by
  pages; otherwise days show time.
- **Books:** **All** or **Finished** books, including books you've deleted.

With any goal set, the Home card shows today against it (*20 / 30 min today*,
*32 / 50 pages today*), or *Goal met* once you've reached it. On a day nothing
has been read yet it shows this week's total instead. With no goal, the card
shows today's time, or this week's when nothing was read today.

A book's *Details* also show its stats, and the **Finished** sheet shows how
long you spent reading the book.

To start a book's stats over, for example before rereading it, tap **Reset**
in its *Details*, or open it in the **Books** tab and tap **Reset** there. To start every book's over, use **Settings →
Library → Home → Reset reading stats**. Both ask first. A reset deletes the
reading time, pages and sessions, which also changes your totals, streaks and
calendar. The dates you finished books stay, and so does your daily goal. A
reset can't be undone. Reading starts counting again the next time you read.

### Folder browser

Verso looks for books in the folders chosen during setup (or
`/mnt/us/documents` if you skipped it). It searches these folders and all
their subfolders for `.epub`, `.fb2`, `.fbz`, `.fb2.zip`, `.pdf`, `.cbz`,
`.cbt`, `.md`, `.markdown` and `.txt` files, skipping hidden files, `.sdr`
folders and symlinks. When a library folder is the whole Kindle storage, Verso
also skips the folders of apps that live there (`extensions`, `koreader`,
`verso`, `system`, `fonts` and a few more) so their files never show up as
books.

**Settings → Library → Library folders** lists these folders, along with any
other folders where books were found. Each shows its number of books and a
switch. Switching a folder off hides its books without deleting any files or
reading progress. When a switched-on folder holds other listed folders, as the
whole Kindle storage does, they show as on too. Switching one of them off
switches the wider folder off and keeps the others on. To add another folder,
tap **Add folder** and open the folder you want. You can also open a folder
inside one of your library folders and tap **Use this folder instead**. The
library then shows only that folder's books. This is how you narrow a library
that was set to the whole Kindle storage. Books sitting loose at the top of the
Kindle's storage, outside any folder, aren't shown; setup and Library folders
tell you when there are some.

If a library folder is renamed, moved or deleted, for example from a
computer, Verso can no longer find it. When that leaves your library empty,
Home and Library say so and show **Choose folders**, so you can pick your
library folders again. You can't make new folders inside the missing one. If
the folder comes back, tap **Refresh**. Verso also looks for it again each
time the Kindle wakes.

A library folder without any books in it still shows in Library, marked
**No books**. This happens when it's empty or holds only files Verso doesn't
read, such as Kindle books. Inside a library folder, a subfolder that holds
only such files is hidden.

**Store books (Kobo and Tolino):** On a Kobo, or a Tolino running Kobo
firmware, Verso also scans the folder where the store keeps its downloads
(`/mnt/onboard/.kobo/kepub`). Books downloaded there appear automatically when
they aren't protected by DRM, without copying or renaming them. They show in a
**Store books** folder in Library, and in Authors, Series, Genres, Status, All
books and Search. The folder appears only when at least one readable store book
is there. Store books and the Store books folder are read-only: you can't
select, move, rename or delete them in Verso, and the folder isn't offered as an
upload or download destination in Wi-Fi transfer. In the Wi-Fi transfer
**Books** tab they download as `.epub` files and have no **Delete** button.

Encrypted store books stay hidden. **Settings → Library → Store books** (on by
default) turns scanning of the store folder on or off, and shows how many
protected store books are hidden, such as *12 DRM-protected books are hidden.*
Turning it off hides the store books and the count without touching the files.

- **Ordering:** subfolders come first, by name, including empty ones. Books
  follow. The **Sort** button, here and in Search, offers:
  - **Title** (default). When a book has a sort title in its metadata, Verso
    uses it, so *The Hobbit* is filed under H.
  - **Author**
  - **Series**
  - **Recently read**
  - **Recently added** (the newest files first)
- **View:** at the bottom of the Sort menu, choose **Tiles** to see covers, or
  **List** to see each book's title, author, series and progress. List view
  doesn't flash the screen when you turn pages. Sort and View apply to both
  Library and Search, and Verso remembers them. Home always shows covers.
- **Series order:** books whose metadata names a series (calibre or EPUB 3
  metadata) come first, ordered by series and then by number in the series.
  The rest follow, ordered by the first number in their file name or title.
  When only some books of a series have this metadata, check that the order
  looks right. To show series numbers on covers, turn on **Settings → Library →
  Covers → Series numbers on covers**.
- **Navigation:** tap a folder to open it, and the back arrow to go up. Tap the
  current path to see the folder's full location. Swipe, or tap the pager
  arrows, to turn pages. They wrap around: ‹ on the first page goes to the
  last. Tap the outlined page counter (`1 / N`) for a **Go to page** slider.
  When the list is in alphabetical order, such as sorted by title or author,
  letters under the slider mark the pages where they start. Tap a letter to
  go to its page. Accented letters count as plain ones, and every digit shows
  as `#`. Letters that would overlap are left out.
- **Covers** (**Settings → Library → Covers**):
  - **Folder previews**: **Stack** (default, three covers with the book you read
    last in front), **Latest** (the cover of the book you read last under a
    folder tab), or **Icon** (a folder icon with the number of books). A book
    without a cover shows its title and author on a plain card, as it does on
    its own.
  - **Stretch covers to fill** (off by default): stretches book covers to fill
    their 2:3 frame without margins, instead of keeping their original aspect
    ratio.
  - **Series numbers on covers** (on by default): shows each book's series
    number in the top-right corner of its cover.
  - **Formats on books** (on by default): shows a book's format, such as
    PDF, CBZ or FB2, in the bottom-left corner of its cover. In List view the
    format follows the author. EPUB books show no format, since most books are
    EPUBs. A book's **Details** always name its format.
- **Progress bars** appear under covers, and under rows in List view. **Recent
  books** on Home show them too. In
  **Settings → Library → Progress bars**, choose a **Style**: *Solid* (default)
  or *Dotted*, where the read part shows as larger dots. **Bar length follows
  book length** (off by default) gives longer books longer bars, with about a
  million characters filling the full width. It also shows empty bars under
  books you haven't opened.
- **Finished books** show a dark check badge and a full progress bar. If you
  open a finished book and turn a page forward, Verso treats it as
  **re-reading**: it returns to Continue reading with its real progress. The
  book still counts as finished. To clear that, choose **Mark unfinished**.
- **Did-not-finish books** leave Home and the **Reading** group, but keep your
  place. Turning a page forward in one, or choosing **Mark unfinished**, brings
  it back.

### Browse by

**Browse by**, the button beside Sort, shows your library in different ways:

- **Folders:** your folders, as they are on the Kindle.
- **All books:** every book in one list, without folders.
- **Authors**, **Series**, **Genres** or **Status:** the whole library in
  groups. The Status groups are **Reading**, **Unread**, **Finished** and **Did
  not finish**.

Groups work like folders, and Verso remembers which view you chose and your
place in it.

- Authors are sorted by surname, and a book with several authors appears under
  each of them. Books in a series stay in series order. Inside an author or a
  genre, two or more books from the same series are gathered into a subfolder.
- In **Series**, books without a series name appear together in **Standalones**
  at the end of the list. You can sort the books inside this folder.
- Genres come from the tags inside the books. Verso merges different spellings
  of the same genre and drops labels such as *Retail*. A genre appears only
  when at least two books have it.
- You can move books, and make or rename folders, only in **Folders**.
  Long-press a group for **Open**, **Mark all finished**, **Mark all
  unfinished** or **Search in this group**.

### Search and touch keyboard

Tap **Search** (`🔍`) to find books by title, author, series, genre or file
name. Search looks either through **All books** or through the folder or group
you opened it from (**This folder**, **This author**, **This series** and so
on), including everything inside it. It defaults to that folder or group, or to
**All books** when opened from Home or the top level of a view. Accents don't
matter: `di tim` finds *Đi tìm*, and `елка` finds *Ёлка*.

The touch keyboard types in **English** by default. Verso also has **Deutsch**,
**Español**, **Dansk**, **Norsk**, **Svenska / Suomi** (one layout for Swedish
and Finnish), **Русский**, **Українська**, **العربية** (Arabic) and **עברית**
(Hebrew) layouts. Turn the ones you want on in
**Settings → Display → Interface → Keyboard layouts**. The globe key then
switches between the layouts you turned on. The keyboard has Shift
(double-tap it for Caps Lock), `123` and `ABC` to switch to symbols and back,
cursor arrows (`←` and `→`) and a submit key.

### Book actions, multi-select and moving

Long-press a book or folder for its action menu:

- **Books:** view *Details* (metadata, series, language, file path, status and
  date) or the *Synopsis* when the book has one, change its status (*Mark
  finished*, *Mark unfinished* or *Mark did not finish*), *Pin to Home* /
  *Unpin from Home* (up to four books; *Mark finished* keeps a pin, while *Mark
  did not finish* and *Remove from Home* clear it), *Remove from Home*,
  *Select*, *Move* or *Delete…*. Deleting a book removes the file along with
  its reading state, cached cover and KOReader `.sdr` folder.
- **Folders:** view *Details*, search inside the folder, mark all its books
  finished or unfinished, create or rename folders, *Select*, *Move* or
  *Delete…*. Before deleting a folder, Verso tells you how many folders and
  books are inside. Your library's top-level folders can't be selected, moved,
  renamed or deleted.

**Select** lets you tick several items, even on different pages, and then
**Move** or **Delete…** them. **Select all** ticks everything.

**Move** carries items to another folder: go to that folder and tap **Paste**.
If an item has the same name as one already there, choose **Skip** or **Keep
both**; **Apply to all** uses the same answer for the rest. Moving keeps each
book's reading position and its `.sdr` folder.

### Catalogs

You can browse an OPDS 1 or OPDS 2 catalogue over Wi-Fi and download books
straight to your library. For example, you can use Calibre's content server
on a computer connected to the same network.

Open **Settings → Library → Catalogs → Add catalogue**. Choose a **Preset**
to fill in all or part of the address. For Calibre, enter the computer's
address and the server's port followed by `/opds`, for example
`http://192.168.1.20:8080/opds`. If you leave out `/opds`, Verso adds it.
Keep Calibre's server running while you browse and download. For a
server without a preset, choose **Other** and enter its full OPDS address.

Give the catalogue a name and enter a username and password if the server
requires them. Each field saves when you finish editing it. Tap **Test
connection** to check the address and login. You can also paste these
details into **Catalogs** on the **Settings** tab of the Wi-Fi transfer
web app. Leave the password blank there to keep the saved password.

Verso stores catalogue passwords in plain text on the Kindle. Use HTTPS
when the server offers it. Only enter credentials over HTTP or in the
Wi-Fi transfer web app on a network you trust.

Tap the books icon next to Wi-Fi transfer on Home or Library. If you have
several catalogues, choose one. Tap a section to browse it. Use the pager
to move through a long list. **Previous** and **Next** fetch more pages
from the server. If the catalogue offers search, tap the magnifying glass,
type a query and tap **Done**.

From any page of the main list, tap **Back** once to close the catalogue.
From a section or search results, **Back** returns you to the page you left.
Automatic Wi-Fi keeps the connection on while the catalogue is open.

Tap a book for its details. Choose **Download** or tap the format you want.
**Sample** downloads only a preview. The sample goes into your library,
but the book's details still offer the full book's formats. Verso can
download freely available files. It cannot buy or borrow books for you.

Downloads run one at a time. You can leave the catalogue and read while
they finish. A cancelled or failed download starts from the beginning
when you try again. A text or Markdown download that turns out to be a web
page, such as the server's login page, is refused. Once the book is in your library, tap **Open** on its
details sheet to read it.

By default, Verso saves downloads in the library folder with the most
books. To change that, open **Settings → Library → Catalogs → Save books
to**. If the chosen folder becomes unavailable, Verso uses the default.
Removing a catalogue leaves its downloaded books in your library.

---

## 3. Reading

Verso reads these formats:

- **EPUB** (`.epub`), versions 2 and 3
- **PDF** (`.pdf`)
- **CBZ and CBT comics** (`.cbz`, `.cbt`)
- **FB2** (`.fb2`, and zipped as `.fbz` or `.fb2.zip`)
- **Text** (`.txt`)
- **Markdown** (`.md`, `.markdown`): CommonMark, with GFM tables,
  strikethrough, task lists and footnotes

Books must be free of DRM. A DRM-protected EPUB shows a notice instead of
opening. Amazon's AZW3, KFX and MOBI books aren't supported.

- **PDFs** support **Contents**, **Search** and page **Bookmarks**. You can't
  select text or look words up in a PDF yet. A PDF or comic that is
  password-protected or can't be read shows a notice instead of opening.
- **Comics:** a comic is a `.cbz` (ZIP) or `.cbt` (TAR) file of page images.
  Its pages are read in order, with the same **Page view** settings as PDFs.
  Pages can be JPEG, PNG, GIF, TIFF, BMP, JPEG 2000 or WebP; animated WebP pages
  stay blank. The title and writer come from the comic's `ComicInfo.xml`, or
  from the file name when it has none. A comic whose `ComicInfo.xml` says
  `<Manga>YesAndRightToLeft</Manga>` reads right to left; you can also set
  this yourself in **Page view**. Comics have no Search or Contents. In dark
  mode only the bars go dark, and the pages stay as they were drawn. CBR and
  CB7 files aren't supported.
- **FB2 books** show the title, authors, series, genres, synopsis, cover and
  language from the book's own description. Footnotes open as in an EPUB. A
  book in `windows-1251` or another common encoding reads correctly.
- **Text files** have the file name as their title and a plain title-card
  cover. Verso detects the language from the text, so hyphenation and
  dictionaries match it. Verso lays the text out itself, so line breaks in the
  file don't show as page breaks.
- **Text files in the Library:** a `.txt` file is often a README, a licence or
  a note rather than a book, so Verso lists only the ones that look like
  books. A text file shows when it is at least the minimum size (50 KB by default) and its name isn't one of
  `README`, `LICENSE`, `COPYING`, `CHANGELOG`, `NOTICE`, `AUTHORS`,
  `INSTALL` and similar (also with a suffix, such as `LICENSE-OFL` or
  `readme_ru`). Amazon's `My Clippings.txt` never shows. Change this in
  **Settings → Library → Text files**: **Show text files** turns the list on
  or off, and **Minimum size** is typed in KB (0 shows every size, up to
  100,000). Names on the list stay hidden at any size. Hiding a file keeps its
  reading progress, which returns when the file shows again.
- **Markdown frontmatter:** a Markdown file can start with optional YAML
  frontmatter on its first line, with these fields:
  - `title`; without it, Verso uses the first `#` heading, then the file name
  - `author` or `authors`
  - `lang` or `language`
  - `description` or `synopsis`
  - `series` and `series_index`
  - `tags`, as a list or separated by commas; these become the book's genres
  - `cover`
- **Markdown images and covers:** a relative `cover:` path, and images such as
  `![](image.png)`, are looked up in the folder of the `.md` file. Uploading
  a single file in Wi-Fi transfer's **Books** tab sends only the `.md`, so copy
  its images over USB or with the **Files** tab.

### Turning pages and menus

- **Tap zones** (**Settings → Reading → Tap zones**): in every layout, the box
  in the centre opens the **Reader Menu**, and the rest of the screen turns
  pages:
  - **Standard** (default): the left 30% of the screen goes back, and the right,
    top and bottom go forward.
  - **Left-handed**: the right 30% goes back, and the rest goes forward.
  - **Halves**: the left half goes back, and the right half goes forward.
- **Swipes:** swipe left for the next page and right for the previous one.
  Swipe up from the bottom edge for the **Reader Menu**, and down from the top
  edge for the **Top Drawer**.
- **Right-to-left books:** books in Arabic, Hebrew, Persian, Urdu and other
  right-to-left languages turn pages the other way. The tap zones swap sides,
  so the left side of the screen goes forward. Swiping right goes to the next
  page. The progress bar and the slider in the **Reader Menu** fill from the
  right. Verso uses the direction the book declares, and otherwise the book's
  language. To keep left-to-right page turns for every book, turn off **Settings
  → Reading → Tap zones → Flip page turns for RTL books**. Page-turn buttons
  and remotes always go forward and back as labelled.
- **Page-turn buttons:** on an Oasis, the top button turns to the next page and
  the bottom one goes back (in landscape, the right button is next and the left
  one is back). If you turn the screen to hold the Oasis in your other hand,
  the button that ends up on top or on the right still turns forward. To
  reverse them, turn on **Settings → Reading → Swap page buttons**; this
  doesn't affect remotes. The buttons also turn pages in the library, and in
  any list or sheet with pages, such as **Contents**. On a Voyage, Verso turns
  on all four page-press buttons while it runs. When you leave Verso, they go
  back to how the Kindle had them.
- **Double-tap to turn pages:** on a Kindle Colorsoft or a Kindle Paperwhite
  Signature Edition (12th generation), you can double-tap the back or the
  side of the Kindle to go to the next page. It's off by default. Turn it on
  in **Settings → Reading → Double-tap to turn pages**. A double-tap always
  goes forward. It works in the library and in lists with pages too. The
  setting only appears when the Kindle reports double-taps, which needs
  Kindle firmware 5.18.3 or later. A single tap does nothing.
- **Remotes:** Verso doesn't pair remotes itself, but it reads the ones paired
  with the Kindle. Amazon's **Kindle Click** works without any setup. With the
  **HID Passthrough** Kindle extension, a paired remote's page, arrow, volume,
  Enter and Space keys turn pages. To remap buttons, use the **Button Mapper**
  extension (1.6.0 or later), and map them to *Next page* and *Previous page*
  on its **Auto** tab. Mappings on its **Kindle** tab either don't reach Verso
  or follow your tap zones.
- **Page turn animation** (**Settings → Display**, off by default): when on,
  a page swipes in from the side as it turns. The setting is only on Kindles
  with a MediaTek chip: Paperwhite 5, 6 and 7, Colorsoft, Basic 4 and 5, and the
  Scribes. Page turns that flash, such as chapter starts, pages with pictures
  and the periodic full refresh, don't animate. In dark mode, some Kindles play
  the animation and others, such as the Paperwhite 6, turn the page without
  it. The Colorsoft never animates dark pages.
- **Font’s own hinting** (**Settings → Display**, off by default): when on,
  letters use the hints the font carries, as its designer drew them, which
  some readers find sharper. Off, Verso adjusts letters to the pixel grid
  itself. It takes effect at once and never changes where lines and pages
  break. PDFs and comics are drawn as they are and don't change.
- **Bookmark corner:** tapping the top-right corner adds or removes a bookmark
  on the page. You can turn this off in **Settings → Reading → Tap zones**.
- **Reading mark:** long-press the left or right page margin beside a line to
  place a small dot where you stopped reading. Keep holding and drag up or down
  to move it, or long-press the dot to remove it. The dot stays across sleep
  and closing the book, and it does not appear in **Notes**. Following a link
  or jumping to another page keeps it, so you can come back to it. It clears
  on its own when you turn a page. You can turn this off in **Settings →
  Reading → Tap zones**. Comics have no reading mark: there, a long-press
  zooms into a panel, or into a quarter of the page (see **Page view**).
- **Confirm before exiting** (**Settings → Advanced**, off by default): when on,
  Exit asks before leaving, and offers to stop the SSH server if it is running.
  When off, SSH keeps running after you exit.
- **Back pill:** after you jump somewhere (from Contents, Notes, the chapter
  arrows, the slider or a link), a `← Back to p. N` pill takes you back in one
  tap. It follows **Settings → Reading → Pages** and goes away once you
  turn pages again. To stay where you are and uncover the text under it, tap
  the `×` at its right end.

### Top Drawer

To open the **Top Drawer**, pull down from the top edge on any screen. You can
also tap the battery icon on Home or Library, or `☀` or the battery in the
Reader Menu.

- **Light** and **Warmth** sliders, from 0 to 24. Kindles without warm LEDs have
  no Warmth slider. Tap the word **Light** or **Warmth**, or the icon beside it,
  to turn it down to 0. Tap it again to bring it back to the level it had. Each
  works on its own.
- **Auto**, at the end of the Light row, on Kindles with a light sensor (see
  below).
- Up to 12 quick tiles, the same on every screen. More than 8 take a third row
  when the Kindle is upright. A new install has:
  - **Wi-Fi**
  - **Bluetooth**, on Kindles that have it. Pair devices in Amazon's Settings.
    When you switch Bluetooth off, the tile changes at once, but the Kindle may
    take about 20 seconds to finish.
  - **Dark mode**. Covers, pictures and QR codes stay as they are, and coloured
    text is adjusted so it stays readable.
  - **Orientation**
  - **Refresh**, a full-screen flash that clears ghosting
  - **Transfer**
  - **Settings**
- Other tiles you can add:
  - **SSH**
  - **Sleep**, which works like the power button. It doesn't work during an
    update download or while Keep awake is on.
  - **Exit**, back to the Kindle's home screen
  - **Report**, which saves a [problem report](#problem-reports)
  - **Animation**, on Kindles that offer **Page turn animation** in
    **Settings → Display**. It switches that setting on or off.
  - **Swap keys**, on Kindles with page buttons. It switches **Settings →
    Reading → Swap page buttons** on or off.
  - **Sync**, while progress sync isn't Off. It works like **Sync now** in
    **Settings → Reading → Progress sync**, and a message shows the result.
  - **About**, which opens [About this Kindle](#about-this-kindle) over the
    screen you are on: the device details, memory, storage and processor
    use. Back returns you to that screen.
  - **Screenshot**, which saves a picture of the screen three seconds after
    you tap it (see below).
  - **Calibre**, which connects to calibre on your computer (see [Sending
    books from calibre](#sending-books-from-calibre)).

Hold a tile for about half a second to open its settings instead of switching
it. Dark mode opens **Dark mode**, and Wi-Fi, SSH and Transfer open **Wi-Fi &
transfer**. Orientation and Animation open **Display**, Refresh opens **Full
refresh**, Sleep opens **Sleep screen**, Swap keys opens **Reading**, Sync
opens **Progress sync** and Calibre opens **Calibre**. The settings open over
the screen you are on, so Back returns you to it. You can lift your finger anywhere, and nothing on the
settings page changes. The other tiles do nothing when held.

Choose and order the tiles in **Settings → Display → Interface → Top Drawer**. Tap a tile's
number to turn it off, ▲ or ▼ to move it, or a tile under **More tiles** to add
it. **Settings** always stays last. **Reset to default** brings back the tiles
a new install has.

**Screenshot** isn't in the drawer on a new install: add it from **More
tiles**. Tapping it closes the Top Drawer and shows "Screenshot in 3 seconds —
tap to cancel". Tap that message to cancel. The three seconds give you time to
open what you want in the picture, such as a dictionary card, a menu or the Top
Drawer itself. The picture shows the screen as it is when the time is up,
without the countdown or other messages. Verso saves it as a PNG named by the
date and time, such as `2026-12-08 14-03-21.png`, in the
`verso/data/screenshots` folder. You can copy it over USB, or from the
**Screenshots** tab of Wi-Fi transfer. Sleep cancels the countdown.

**Auto** sets the brightness from the light around you. It is experimental and
off by default. Only Kindles with a light sensor have the button, such as the
Paperwhite Signature Edition, the Colorsoft, the Oasis, the Voyage and the
Scribe. Auto uses the Kindle's own automatic brightness, so the light behaves
as it does in Amazon's reader. The brightness changes when the light around you
changes: the light goes down in the dark, and off in very bright light. The
Light slider follows within a few seconds. Warmth stays where you set it.

Auto starts from the Kindle's own level, so the brightness may change when you
turn it on. If it's too bright or too dim, move the Light slider. Auto stays on
and works from the level you chose. Tapping **Light** turns Auto off. When you
turn Auto off with its button, the brightness stays where Auto left it.

Verso's Auto is separate from the automatic brightness in the Kindle's
settings. While Verso is open, only Verso's Auto counts. The Kindle's setting
comes back when you leave Verso.

**Orientation** (also in **Settings → Display**) shows four arrows: tap the one
on the side that should be the top. Oasis Kindles and the Kindle Scribe 2
also have **Auto-rotate**, which turns the screen to follow the way you hold
the Kindle. It has four choices:

  - **Off** (the default) keeps the screen the way the arrows set it.
  - **Portrait** keeps the screen tall and only turns it upside down. Use it
    to read lying on your side without the screen turning sideways.
  - **Landscape** keeps the screen wide and only turns it upside down.
  - **All** turns the screen to whichever side is up.

Choosing Portrait while the screen is wide, or Landscape while it is tall,
turns it at once.
Auto-rotate turns the screen while reading and on Home, Library, Stats and
Settings. It waits while the Kindle lies flat or while a menu, sheet or
keyboard is open. Tapping an arrow turns Auto-rotate off. The tile reads
**Locked** when Auto-rotate is off, and **Auto**, **Portrait** or
**Landscape** when it is on.

**Automatic Wi-Fi** (on by default, in **Settings → Wi-Fi & transfer**) keeps
Wi-Fi off while you read. Wikipedia, Translate, Wi-Fi transfer, updates,
downloads and a running SSH server turn it on when they need it. It goes off
again 90 seconds after the last of them is done, and whenever the Kindle
sleeps. The Wi-Fi tile then reads **Auto**. Tap it to keep Wi-Fi on until the
Kindle sleeps (the tile reads **On**), and tap it again to go back to Auto.

When you leave Verso, even through a crash, Wi-Fi goes back to how it was
before, unless that would cut off a running SSH server. Bluetooth stays on, but
a remote may disconnect for a moment when Wi-Fi turns off.

### Reader Menu, Contents, Search and Footnotes

- **Reader Menu:** the top bar has back, the book's title, the **Bookmark
  ribbon**, **Search**, the light and the battery. The bottom panel shows your
  progress (using your **Page numbers** setting) and a slider to jump through
  the book, with chapter buttons (`‹` and `›`). Below them are two pairs of
  buttons: **Contents** and **Notes**, and **Aa** and **Layout**. **Aa** opens
  **Text**, or **Page view** for PDFs and comics.
- **Contents:** the table of contents is indented by level and spread over
  pages. It opens at the entry you're reading, which is marked with a bar, and
  shows your current page. Entry numbers and your current page follow
  **Settings → Reading → Pages**. A table longer than two pages opens
  folded to the top level, except around the entry you're reading. Tap `▸` or
  `▾` to open or fold a section, and tap a title to go there. In a very large
  book, the contents can arrive a few seconds after the first page, when the
  book opens or after you change the text. Until then, Contents shows
  "Loading contents…" and the bars show no chapter.
- **Search in book:** matches appear as they're found, each with its chapter,
  page (following **Page numbers**) and surrounding text. Tap a match to jump
  to it and step between results from the bar at the bottom. A search typed
  without accents or vowel marks also finds words written with them, so
  "cafe" finds "café". A search with accents finds only that spelling. In Thai
  and the Indian scripts, vowel signs always count. Tap `⌄` (**Fold**)
  or swipe down to tuck the bar away so the whole page shows. The page's bottom
  bar then shows your search and `‹ 10 of 200 ›`, so you can keep stepping
  through matches. Tap **Show bar** or swipe up from the bottom edge to bring
  the search bar back (if you've turned the page's bottom bar off, a short line
  on the bottom edge marks where to tap).
- **Footnotes and links:** tapping a footnote marker opens the note in a
  **Note** sheet, with pages if it's long. The note's text is in your reading
  font. With **Publisher font** it is in Literata. It is a little smaller than
  the book's text, from 9 to 14 pt. **Go to note** shows the full
  passage in the book. Other links inside the book jump straight to their target, and
  the back pill brings you back.
- **Image viewer:** long-press a diagram, illustration or inline SVG to open it
  full screen. Long-pressing a tiny inline icon, or text near an image, still
  selects text, and tapping an image that is a link follows the link. Blank
  margins are trimmed when the image opens; tap **Trim** to bring them back.
  **Rotate** turns the image 90°, and **−** and **+** zoom in steps from `Fit`
  to `4×`. Drag to pan; the image moves when you lift your finger. Tap
  anywhere else to show or hide the bar.
- **End of book:** turning to the last page marks the book **Finished**.
  Tapping forward once more opens the **Finished** sheet, with **Undo**, **Next**
  (the next book in the folder, if there is one) and **Home**.

### Leaving notes out of progress

Footnotes and endnotes often sit at the end of a chapter or of the book. They
count as ordinary pages, so the book looks longer than what you have left to
read. Verso can leave them out.

- **The switch:** open **Contents** and turn on **Leave notes out of progress**.
  It is remembered for that book.
- **The default:** **Settings → Reading → Pages → Leave notes out of progress**
  sets the switch for books where you never changed it. It is off at first.
  Home shows a book's new percentage after you next open it.
- **Which books have the switch:** Verso finds only notes that the book marks as
  notes. These are the marked footnotes and side sections of an EPUB, the notes
  at the end of an FB2 book, and Markdown footnotes. Books without such marks
  have no switch.
- **Leaving out anything else:** long-press an entry in **Contents** and tap
  **Leave out of progress**. This leaves out everything up to the next entry at
  the same level or higher, so a part takes its chapters with it. The entry
  turns gray. Long-press it again and tap **Count in progress** to undo. This
  works whether the switch is on or off. PDFs and comics don't have it.
- **What changes:** the percentage, the progress line, the time left, and the
  page numbers and totals count only the rest of the book. The book is marked
  **Finished** when you reach the last page that counts. A page that also has
  some counted text still counts.
- **What stays the same:** page numbers on highlights and in exports still count
  every page. So do publisher's page numbers, generated pages and the
  *Book page* bar item: generated pages count all of the book's text,
  notes included, so leaving notes out does not move them.
  Reading notes still adds to your reading stats.
- **Page numbers in brackets:** a left-out page shows its place among the
  left-out pages around it. For example, `[3 / 12]` is the third of 12 pages.
  In **Contents** and search results it shows as `[3]`.
- **Turning pages:** you can still turn through left-out pages. To jump over
  them, turn on **Settings → Reading → Pages → Skip hidden sections when turning
  pages** (off by default). Links, **Contents** and **Go to note** still take you
  there. From there, you turn through that section and then return to the pages
  that count.

---

## 4. Typography and page layout

Typography and layout settings are **global**: they apply to every book, so
books reopen instantly.

- **Text:** open it with **Aa** in the Reader Menu, or from **Settings →
  Reading → Text**. A live preview sits above the sheet, which has two tabs,
  **Text** and **Format**; tap or swipe to switch between them. On a book with
  several sections the preview takes a fraction of a second. Page numbers and
  page counts in the bars are hidden while you try settings. When you close the
  sheet, Verso finishes laying out the whole book in the background and the
  numbers come back. Turning a page before it finishes waits for it.
  - **Text tab:**
    - **Font:** the bundled **Literata** (default), the Kindle's reading fonts,
      font packs from [Downloads](#downloads), and `.ttf` or `.otf` files you
      put in `/mnt/us/fonts/`. Fonts for other scripts appear only while a
      book in that language is open. These are the Kindle's fonts for Arabic,
      Hebrew, Indian scripts, Chinese, Japanese and Korean, and the fonts from
      the **Scripts** download. The Kindle's other fonts are left out of
      the list. To use one of them anyway, copy its file into `/mnt/us/fonts/`.
      **Publisher font** appears when the book has its own fonts.
    - **Size:** 6 to 48 pt. Above 24 pt, each tap changes the size by 2 pt.
    - **Weight:** 300 to 700, where 400 is regular. A font that doesn't have
      the chosen weight is drawn thicker or thinner.
    - **Line spacing:** 90 to 200%.
    - **Contrast:** makes the letters darker or lighter, without laying the
      book out again. It goes from `−5` to `+34`. Above `+16`, each tap changes
      it by 6.
    - **Hyphenation**
    - **Book styles:** turn this off to ignore the book's own CSS.
  - **Format tab:** **Word spacing** (50 to 200%), **Alignment** (the book's
    own, *Left* or *Justify*) and **Paragraphs** (the book's own, *Indent*,
    *Spaced* or *Both*). Hold `−` or `+` beside a number to keep changing it.
    *Indent* and *Both* indent a paragraph only when it follows another one,
    as printed books do. The first paragraph after a heading stays flush.
    Centered and right-aligned lines are never indented, so chapter numbers and
    scene breaks stay in place.
  - **Paragraph spacing** (on the Format tab, under Paragraphs): the gap
    between paragraphs for *Spaced* and *Both*, from 20 to 200% of the text
    size. The default is 60%. It is grayed out for the other Paragraphs
    choices.
  - **Book margins** (on the Format tab, on by default): many books add page
    margins of their own on top of Verso's. Turn this off to remove them, so
    that only the margins you set in **Layout** apply. Margins the book puts on
    individual parts, such as quotations, stay.
  - **Book line spacing** (on the Format tab, on by default): many books set a
    line spacing of their own, and your **Line spacing** is applied on top of
    it. The same percentage can then look different from book to book. Turn this
    off to ignore the book's line spacing, so that your setting looks the same
    in every book with the same font. In some books, a large first
    letter at the start of a chapter may then sit too low.
- **Page view**, for PDFs and comics: open it from the Reader Menu. Verso
  remembers it for each book.
  - **View:** *Page* fits the whole page on the screen. *Width* fills the
    screen's width and steps down the page in screen-high parts that overlap a
    little. *Columns* steps down the left half of the page, then the right
    half. *Grid*, for comics only, shows each page in four quarters, two
    across and two down, read row by row. The quarters overlap a little, so
    art on a seam shows whole in one of them. *Grid* doesn't depend on
    finding panels, so it works on any page. *Panels*, for comics only, is
    described below. A comic opens in *Page* until you choose another view.
  - **Panels** shows the panels of each comic page one at a time,
    zoomed to fit the screen, in reading order. Turning the page steps to the
    next panel, and after the last panel to the first panel of the next page.
    There is no whole-page view first, so the next panels aren't spoiled. A
    page where Verso finds no panels, such as a splash page or a page of text,
    shows whole.
    Steps between panels of the same page don't flash; the first panel of a
    new page does, as comic page turns always have.
  - **Long-press a panel** in any view to zoom straight into it: the comic
    switches to *Panels* at that panel. Long-press again to go back to the view
    you had before. When Verso finds no panels on the page, the long-press
    zooms into the quarter you pressed instead, in *Grid*. Long-press again to
    go back. In *Grid* itself, a page without panels shows a message and
    nothing changes.
  - **Right to left**, for comics: reads the comic as manga. Panels go right
    to left, *Columns* shows the right half first, *Grid* shows the right
    quarter of each row first, and page turns, swipes and
    the progress line work as in right-to-left books. It starts on when the
    comic's `ComicInfo.xml` says `<Manga>YesAndRightToLeft</Manga>`, and off
    otherwise. **Flip page turns for RTL books** in **Settings → Reading →
    Tap zones** keeps your taps and swipes left to right, but the panels and
    columns still go right to left.
  - **Crop margins** trims blank margins automatically.
  - **Contrast**, from `-3` to `+5`.
- **Layout:** open it with **Layout** in the Reader Menu, or from **Settings →
  Reading → Page layout**. It's a full-screen editor. While reading, you can
  also hold the bottom bar to open it. When the bottom bar is off, holding the
  progress line at the bottom works too. To change the bars and progress line
  for all PDFs and comics, open **Layout** while reading either format. Verso saves those
  choices separately from reflowable books such as EPUBs. For a full-screen view, turn off
  both bars and set **Progress line** to **Off**.
  - **Top bar** (off by default) and **Bottom bar** (on by default, showing the
    chapter title, page / total and percent) each have three slots: left,
    centre and right. Tap any slot to choose what goes there (such as chapter
    or book title, pages or time left, percent, clock or battery) or *Nothing*.
    The chapter title is the title of the deepest Contents entry you're in.
    When that title is only a number, such as *Chapter 8*, the title of the
    part around it comes first, as in *The Silent Witness · Chapter 8*. The
    reader menu, search results and new highlights name chapters the same way.
    *Book page* shows the publisher's page numbers, which don't change with
    your font settings. Only some EPUBs have them. In a book without them,
    *Book page* shows generated pages instead: one generated page per
    **Characters per page** (see **Page numbers** below), so the number
    stays the same when you change your font, size, margins or spacing,
    including while you change them in the Text sheet. The bar items stay
    independent of **Page numbers**, so
    you can still show screen pages, book pages, or both in the bars. Time
    left starts from a typical reading speed and is marked with *~* until
    Verso has timed a few pages of your reading. After that, it uses your own
    speed, and carries it over to the next books you open.
  - **Progress line:** *Off*, *Top* or *Bottom* (default), with optional
    **Chapter marks**. It runs in a thin strip between the text and that edge's
    bar, or on its own when the bar is off. The bars sit close to the screen
    edge, so they take little room from the text.
  - **Margins:** Side (default 3 mm), Top (default 2 mm) and Bottom (default
    2 mm), each from 2 to 20 mm. **Reset** brings back the defaults. The side
    margin is the same in portrait and landscape, so in landscape a wider side
    margin gives shorter lines. PDFs and comics ignore text margins,
    leaving space only for enabled bars and the progress line.
  - **Extend text to the footer** (off by default, below the margins) removes
    the part of the bottom margin between the text and the progress line or
    bottom bar. Some pages then fit one more line, which helps most with large
    text. Whether a line fits depends on your font, size and line spacing.
    Some books ask to keep the first or last line of a paragraph from standing
    alone on a page, which can leave a gap one line tall. With the switch on,
    Verso ignores that request and fills the gap. The switch does nothing when
    both the bottom bar and a bottom progress line are off.
  - **Two pages in landscape** (off by default, beside the margins) lays out
    reflowable books as two pages side by side, like an open book. It works
    only when the screen is wide, so in portrait you still see one page.
    You also see one page when the font is so large that the screen is
    narrower than 20 times the font size, and in right-to-left books. A page
    turn moves a whole screen, which is two pages. Selecting, looking up
    words, highlights, notes, links, images and search work on both pages,
    and a selection can run from the left page into the right one. **Page
    numbers** and reading stats count both pages. PDFs and comics aren't
    affected: they keep their own **Page view**. A reading mark on the right
    page doesn't follow its line when the layout changes, such as when you
    rotate the Kindle or switch this off, so it may sit beside other text.
- **Page numbers** (**Settings → Reading → Pages**) chooses whether
  Contents, the Reader Menu, the Notes list, Search results and the Back pill
  show *Screen pages* (default) or *Book pages*. *Book pages* uses the
  publisher's page numbers when the book has them. A book without them gets
  generated pages instead: one generated page per **Characters per page**
  characters of the book's text, so the numbers stay the same when you
  change your font, size, margins or spacing. Generated numbers are not
  printed pages, and they look the same as publisher numbers. They are
  stable across your settings, but a Verso update that changes how text is
  counted can move them. All of the book's text counts, notes included, so
  the numbers do not move when you leave notes out of progress. Front
  matter before the first numbered page leaves the page number blank
  rather than mixing in screen pages. PDFs, comics and books with almost
  no text per page (picture books) always show screen pages.
- **Characters per page** (**Settings → Reading → Pages**) sets how many
  characters of text make one generated page, from 500 to 5,000 (default
  1,800, about a paperback page in Latin script). It applies to every book.
  Characters are counted one by one, so a Chinese, Japanese or Korean book
  needs a much lower value for a generated page to hold a similar amount
  of text.
- **Full refresh** (**Settings → Display → Full refresh**) sets how often
  the whole screen flashes to clear ghosting. A flash takes a moment, so
  more flashes mean cleaner screens but slower changes.
  - **Book pages** counts the pages you turn: *Every page*, *Every 3*,
    *Every 6*, *Every 12* or *Never* (default). Chapter starts and images
    always flash. When you flip pages quickly, the regular flashes wait until
    you stop.
  - **Menus and library** counts each screen you open or close, such as a
    Settings page, and each page of a list: *Every screen*, *Every 3*,
    *Every 6*, *Every 12* or *Never* (default). Library covers already flash
    when their page changes.
  - Dark mode has its own refresh settings for book pages, described under
    **Display** in section 11.
- **Text shaping** (**Settings → Advanced**) takes effect the next time you
  open a book:
  - *Light* (default): even letter spacing, without ligatures. Books in
    Arabic, Hebrew, Indic, Thai and similar scripts are shaped with *Full*
    anyway, because they can't be read without it.
  - *Full*: ligatures (such as “fi”) and scripts such as Arabic and Indic, with
    slightly slower layout.
  - *FreeType*: the fastest layout, with simpler spacing and hyphenation.
- **Hanging punctuation** (**Settings → Advanced**, on by default) lets
  punctuation at the end of a line sit in the margin. It also takes effect the
  next time you open a book.

---

## 5. Highlights, notes, bookmarks and export

- **Single word:** long-press a word and lift your finger to open the
  dictionary card. The card also has *Highlight*, *Note*, *Search* and
  *Extend*.
- **Longer matches:** when a dictionary has a phrase that starts with the
  word you pressed, such as *in spite of*, the card shows the phrase and the
  selection grows to cover it. In Japanese, Thai and other languages written
  without spaces, a long-press selects one character, and the card shows the
  longest dictionary word around it. In Chinese, a long-press also selects one
  character, and the card shows the word that character belongs to in the
  sentence. For example, pressing 生 in 研究生命 finds 生命 ("life"), not
  研究生 ("graduate student"). Words of up to eight characters, such as
  four-character idioms, are found from any of their characters. In
  Vietnamese, tapping any
  syllable of a word, such as *Quốc* in *Liên Hợp Quốc*, finds the whole
  word. Each dictionary can match a
  different length, so the selection follows the dictionary you pick. Words
  you tap inside a definition are looked up the same way.
- **Passage:** long-press and drag across the text, or adjust the handles after
  you lift your finger, to open the floating bar: **Highlight**, **Note**,
  **Search**, **Dict**, **Wiki**, **Translate** and **Extend**. To select
  across pages, tap **Extend**, turn pages, tap where the passage ends, then tap
  **Done**.
- **Editing:** tap a highlight to view it, add, edit or delete its note, or
  remove the highlight. Tap **×** at the top right to return directly to
  the book. The back arrow at the top left takes you to the Notes list.
- **Adjusting a highlight:** to change where a highlight starts or ends, tap
  it and then tap **Adjust** in its details. Adjust is also in a highlight's
  details on the Notes screen. The highlight becomes a selection with two
  handles, on the page where it starts. Its shading is hidden while you
  adjust, so you see only the new range. Drag a handle to make the highlight
  longer or shorter. To carry it onto another page, tap **Next**, then tap
  where it should end. Tap **Save** to keep the change. The highlight keeps
  its note, style, colour and creation date, and its place on the Notes
  screen. Tap **Cancel** to leave it as it was. If the Kindle goes to sleep
  while you adjust, nothing is saved. Adjust is greyed out while Verso is
  still finding the book's highlights or laying the book out again.
- **Styles:** a highlight can be a **Highlight** (a shaded background), an
  **Underline** or a **Strikethrough**. To change a highlight's style, tap it
  and pick one of the three style buttons in its details. The change is saved
  at once.
- **Colours:** on a colour Kindle, such as the Kindle Colorsoft, a highlight can
  also be yellow, orange, blue, pink or green. The colour applies to every
  style, so underlines and strikethroughs can be coloured too. Pick a colour in
  the row of swatches below the style buttons.
- **Gray screens:** on a Kindle without a colour screen, the colour swatches
  don't appear. Every highlight is drawn in the same gray, and underlines and
  strikethroughs are black (white in dark mode). A highlight that has a
  colour, such as one imported from KOReader, keeps it. The colour shows in
  the export and on a colour Kindle.
- **Your last choice is remembered:** **Highlight** in the floating bar and on
  the dictionary card saves with the style and colour you last picked, either
  in a highlight's details, by long-pressing **Highlight** (see below) or in
  **Settings → Reading → Highlights**. On a Kindle without a colour screen,
  that page has only the style. A new highlight still takes one tap. New
  highlights start as yellow shaded highlights until you pick something else.
- **Choosing a style as you highlight:** long-press **Highlight** in the
  floating bar or on the dictionary card to see the three styles in its place.
  On a colour Kindle, the five colours appear beside them. Your current choice
  is selected. Tap a style to highlight in that style with your current colour,
  or tap a colour to highlight in that colour with your current style. Your new
  choice is remembered for the next **Highlight**. To keep the selection
  without highlighting, tap anywhere outside the styles.
- **Bookmarks:** tap the top-right corner of the page, or the ribbon in the
  Reader Menu, to add or remove a bookmark.
- **Notes screen** (Reader Menu → **Notes**): your highlights and bookmarks in
  reading order. Filter them with **All**, **Highlights** or **Bookmarks**. The
  screen also has **Import from KOReader** and **Export**. Each highlight's icon
  shows its style.
- **Filtering by colour:** on a colour Kindle, the Notes screen also shows each
  highlight's colour, and a row of colour chips below the filter. Tap a chip to
  list only highlights of that colour, whatever their style. Tap it again, or
  tap **All** or **Bookmarks**, to see everything again. The chip is cleared
  when you leave the Notes screen.
- **Export** writes a Markdown file to
  `/mnt/us/verso/data/exports/<Title> (<id>).md`, grouped by chapter. Each
  entry includes its page number in the current layout (*p. 57 of 412*), plus
  the publisher's page when the book has them. When a highlight isn't a yellow
  shaded highlight, its line starts with its style and colour, for example
  *Underline · Blue · p. 57 of 412*. You can also download highlights
  from the Wi-Fi transfer web app, for one book or for all books as a zip,
  without page numbers.
- **Highlights from KOReader** keep their style and colour. KOReader's
  underlined and struck-out highlights become underlines and strikethroughs,
  and its other highlights become shaded highlights. Its red and purple become
  pink, cyan becomes blue, olive becomes green, and gray or any other colour
  becomes yellow. If you imported highlights before Verso had styles, import
  again to bring in their styles and colours.

---

## 6. Dictionaries, Wikipedia and Translate

The lookup card has three tabs: **Dictionary**, **Wikipedia** and
**Translate**. The Dictionary tab works offline; you can download free
dictionaries straight from Verso or add your own **StarDict** files.

### Installing dictionaries

- **Get dictionaries:** open **Settings → Dictionaries & translation → Get
  dictionaries**, or go there from **Manage dictionaries**. It lists free packs
  (Wiktionary, WordNet, Webster's 1913 and Moby Thesaurus, plus Chinese–English
  (CC-CEDICT), Vietnamese–English and Thai–English), with your books'
  languages first. You can search for a language by its English or native name.
  Packs download in the background and pick up where they left off if
  interrupted. They unpack into `/mnt/us/verso/dictionaries/` and are ready the
  next time you look a word up.
- **Your own StarDict files:** Verso reads `.ifo`, `.idx` and `.dict` files
  (with an optional `.syn`), plain or gzipped, with plain-text, HTML, XDXF or
  Pango entries. Put unpacked dictionary folders in
  `/mnt/us/verso/data/dictionaries/`, or upload `.zip`, `.tar.gz` or `.tar.bz2`
  archives (or loose files) in the **Dictionaries** tab of the Wi-Fi transfer
  web app. Verso also uses KOReader's dictionaries in
  `/mnt/us/koreader/data/dict`. Add or remove folders in **Dictionaries →
  Folders**, and tap **Rescan** after copying files over USB.
- **Deleting a dictionary:** in **Manage dictionaries**, tap a dictionary to
  open its page. A dictionary in `/mnt/us/verso/data/dictionaries/`, whether
  you uploaded it or copied it there, has **Delete…**. Deleting removes its
  files and forgets it in every set, and it can't be undone. A pack from Get
  dictionaries is removed in **Get dictionaries** instead. A dictionary in
  KOReader's folder or another folder you added can only be turned off in
  Verso.

If you exit Verso while a pack is still installing or being removed, Verso
may stay open and show *"Still saving dictionary settings. Try again in a
moment."* Wait a moment, then exit again.

### Sets, languages and word forms

Open **Settings → Dictionaries & translation → Dictionaries**, or **Manage
dictionaries** from any lookup, to turn dictionaries on and off and put them in
order. You can also create **sets** of dictionaries for particular languages
and assign language codes. To pick the set for a lookup, Verso tries these in
order: the set you chose for the book, the book's detected language, the
script of the word, and finally **Default**.

Verso matches inflected words (such as *ran* or *mice*) to their dictionary
headwords automatically:

- **English:** built-in rules, plus WordNet 3.0's list of irregular forms.
- **Russian:** the OpenCorpora pack from [Downloads](#downloads), which handles
  `ё`/`е` and stress marks.
- **Arabic and Hebrew:** vowel marks are ignored, so fully vocalized text
  matches plain dictionary entries.
- **German, Dutch, Scandinavian languages, Afrikaans and Finnish:** an
  unlisted compound such as *Lebensversicherung* is split into its parts,
  shown under "Parts of" in the card.
- **Other languages:** copy **Hunspell** `.aff` and `.dic` files, in UTF-8 or
  ISO-8859-1, into `/mnt/us/verso/data/hunspell/` or one subfolder below it.
  Name them by language, for example `de_DE.aff` and `de_DE.dic`. Each file
  can be up to 16 MiB.

### Using the lookup card

Tap the word in the card's header to edit it. Use `‹` and `›`, or tap the
dictionary's name, to switch between matches. Hold the dictionary's name to
open **Manage dictionaries**; Back returns to the card. In portrait, `⤢`
expands the card. **Tap any word in a definition** to look that word up too, up to 24 levels
deep; `←` steps back.

The card first opens expanded. After that, it opens at the size you last chose
with `⤢`. The small card stays at the bottom of the screen (on the right in
landscape). To have it open away from the word you looked up instead, turn off
**Dictionaries → Lookup card → Always at the bottom**.

To change the size of the card's text, tap `Aa` in its header, then `−` or
`+`. Verso uses the size you choose, from 7 to 32 pt, for every book. It applies
to definitions, Wikipedia articles and translations. **Automatic**, the default,
makes the text a little smaller than the book's, from 9 to 14 pt. The same
setting is in **Dictionaries → Lookup card**.

### Wikipedia and Translate

These tabs send the word or passage to Wikipedia or Google only when you open
them. If the request fails, tap **Retry**. With Automatic Wi-Fi on, opening a
tab turns Wi-Fi on (“Connecting to Wi-Fi…”). With it off, the tabs only work
when Wi-Fi is already on.

- **Wikipedia** opens the article when there's a clear match, and otherwise
  lists the results; **Other matches** switches between them. It searches in
  the book's language, or in English if that's unknown, and remembers the
  language you pick for each book. It takes up to 300 characters, while
  dictionaries take any length.
- **Translate** uses Google Translate, for up to 4,000 characters. It can use
  **DeepL** instead if you add a DeepL Free or Pro API key in **Settings →
  Dictionaries & translation → Translate**, or paste one in the **Settings**
  tab of Wi-Fi transfer. Keys ending in `:fx` use DeepL Free. When DeepL
  doesn't support a language, or the key is empty, Verso uses Google instead,
  and the line under the translation says why. With a key saved, the **Google ▾
  / DeepL ▾** button beside the languages switches the service for every book
  and translates again. The first time, Translate asks which language to
  translate into; it detects the source language itself. Google may refuse some
  shared or VPN connections, saying it's busy.

---

## 7. Wi-Fi transfer web app

Start it from the **Transfer** (`⇄`) icon on Home or Library, from **Top
Drawer → Wi-Fi transfer**, or from **Settings → Wi-Fi & transfer → Wi-Fi
transfer**.

On a phone or computer on the same Wi-Fi network, scan the **QR code** on the
Kindle's screen to sign straight in, or open **`http://verso.local`** (or the
IP address shown) in a browser and enter the **4-digit pairing code**. If you
don't want to type the code each time, turn **Require code** off in
**Settings → Wi-Fi & transfer**. Then anyone on the same Wi-Fi network can
open the page without a code, so only do that on a network you trust. The
change applies the next time you open Wi-Fi transfer.

After 50 wrong codes in one transfer session, from any device, sign-in
locks. The Kindle then shows **Sign-in locked** instead of the code. To get a
new code, tap **Done** and open Wi-Fi transfer again. Browsers that are
already signed in keep working.

The page uses the same language as Verso's interface.

Each tab, open picture, highlights view and Files folder has its own place
in the page address. The browser's **Back** and **Forward** move between
them, so Back closes an open picture or preview instead of leaving the
page. Back closes an open dialog first, without closing the picture or
preview under it. Reloading the page, or opening an address you copied or
bookmarked, takes you back to where you were.

Verso turns Wi-Fi on if needed; if it turned Wi-Fi on itself, it turns it off
again afterwards (right away when Automatic Wi-Fi is off, or after 90 seconds
when it's on). Transfer stops when you tap **Done**, when the Kindle sleeps,
when you exit to connect over USB, or after 10 minutes without activity.

- **Books:** drag and drop EPUB, FB2, PDF, CBZ, CBT, Markdown or text files
  into any folder, or make a new one with **+ New folder**. The library folder with the
  most books is chosen for you to start with. A plain FB2 or a text file can
  be at most 256 MB, and a text file the Library would hide (see **Text files**
  above) is refused with the reason. You can also search books
  (accents don't matter), download them or delete them. Store books are
  read-only: they have no **Delete** button, and downloading one saves it with
  an `.epub` name.
- **Highlights:** the books you highlighted in, with a search of their own.
  Tap a book's title or its eye button to preview its highlights, notes and
  bookmarks on the page, grouped by chapter and shown in each highlight's
  style and colour. The preview has no page numbers, and you can search
  inside it. Chapters appear in the order you first highlighted in them,
  which can differ from the book's order. **Copy** on a highlight card copies
  its text, its note when it has one, and the book's title and author.
  Download one book's highlights as Markdown, or all of them with **Download
  all (.zip)**. The **All highlights** view searches the text of every
  highlight and note in every book. You can filter it to notes, bookmarks or
  one colour at a time, and each result names its book and opens that book's
  preview.
- **Screenshots:** the pictures taken with the Screenshot tile. **Newest**
  shows them newest first and **Oldest** reverses the order. You can download
  or delete each one, or download them all as one zip. Opening one shows it
  full-screen, with **Download** and **Delete** buttons and buttons to step
  to the previous and next picture. Long-press the picture to use your
  phone's own menu for it, such as saving it to your photos or sharing it.
- **Dictionaries:** upload StarDict archives or loose files, and remove
  installed dictionaries. Verso rescans its dictionaries when you tap **Done**.
- **Files:** browse `/mnt/us`, with shortcuts to *Books*, *Fonts*,
  *Dictionaries*, *Exports*, *Sleep pictures*, *Screenshots*, *Reports* and
  *Everything*. You can upload, download, rename, move and delete files.
  System folders are hidden. Verso's own app and live data, and common
  jailbreak tools (KUAL, MRInstaller, usbnet and others), are read-only
  unless developer mode is on, and show a lock. Folders that Verso or the
  Kindle needs in place, such as `documents` and `extensions`, show an
  info icon: you can add files to them, but you can't rename, move or delete
  them. Point at or tap a lock or an info icon to see why. Deleting a library folder or a KOReader folder
  asks you to confirm twice. `settings.json` and `catalogs.json` in
  `/mnt/us/verso/data/` hold your passwords and keys, so they can't be
  downloaded.
- **Settings:** under **Translation**, pick the translation service, and paste
  or remove a DeepL key. The page isn't encrypted, so only do this on a
  network you trust. Under **Sync**, paste the address, username and password
  of your progress sync server. Verso keeps only a hash of the password, and
  the page never shows it again. Turn sync on and choose the server on the
  Kindle, in **Settings → Reading → Progress sync**. The same network warning
  applies.

### Sending books from calibre

Verso works with calibre's wireless device connection, so you can send books
from calibre on your computer without a cable. Your computer and the Kindle
must be on the same Wi-Fi network.

1. In calibre, click **Connect/share**, then **Start wireless device
   connection**. The first time, calibre asks you to confirm its settings;
   the defaults work.
2. On the Kindle, open **Settings → Library → Calibre** and tap **Connect to
   calibre**. You can also add a **Calibre** tile to the Top Drawer.
3. Verso finds calibre on its own and shows **Connected to** with the name of
   your calibre library. Calibre shows the Kindle as a connected device.
4. In calibre, select books and click **Send to device**. Each book shows on
   the Kindle as it arrives, and it joins your library straight away.

The connection stays open while the Calibre screen is open. It ends when you
tap **Disconnect**, leave the screen, or the Kindle sleeps. Verso keeps Wi-Fi
on while it's connected. The Kindle stays awake while calibre sends or asks for
something. When calibre has sent nothing for a while, the Kindle goes to sleep
as usual, which ends the connection.

While connected, calibre can also:

- list the books it sent, and mark them as on the device in its library;
- send a book again after you change its details, which replaces the file and
  keeps your reading position;
- delete books from the Kindle, from calibre's **Device** view.

Books calibre sent to the Kindle earlier over USB or an MTP app are
recognised too, as long as they're in the folder Verso sends books to. Calibre
then won't send them again as copies.

The **Calibre** settings page has these options:

- **Calibre address:** *Automatic* (the default) finds calibre on your
  network. Some routers block this. If Verso can't find calibre, type the
  address calibre shows in its **Connect/share** menu, such as
  `192.168.1.20:9090`. The address of calibre's content server, which ends in
  `/opds`, goes in [Catalogs](#catalogs) instead.
- **Password:** if you set a password in calibre's wireless connection
  settings, type the same one here.
- **Send books to:** the folder that new books go into. By default it's a
  folder called **Calibre** in your first library folder. Every book goes
  straight into this folder, without author folders. When a file of the same
  name is already there, the new book gets a number after its name.

Calibre sends only the kinds of book Verso can open. If a book is too large
for the free space, calibre shows that it wasn't sent. The connection isn't
encrypted, so only use it on a network you trust.

---

## 8. Importing from KOReader

KOReader imports only go one way, from KOReader to Verso. Verso never changes
KOReader's files.

- **When you open a book** (on by default; **Settings → Reading → Check
  KOReader progress**): if KOReader has saved a newer reading position on a
  different page, Verso offers **Go there** or **Stay here**.
- **Whole library** (**Settings → Library → KOReader import**): Verso reads each
  book's `.sdr` folder and `/mnt/us/koreader/history.lua`. It first shows a
  preview: how many books will be updated or marked finished or did not finish,
  and how many new highlights, notes and bookmarks it found. Then it imports
  everything in one pass. It never overwrites a newer position in Verso, and
  never re-marks a book you unmarked yourself. Highlights are placed in each
  book the next time you open it, and any bookmark past the end of the book is
  skipped.
- **One book:** open it and choose **Reader Menu → Notes → Import from
  KOReader** to preview and import its highlights and bookmarks.

Importing is safe to run more than once: it won't duplicate anything already
imported, or bring back items you removed in Verso.

---

## 9. Syncing your reading position

Progress sync keeps your place in a book the same on every device that reads
against the same server: Verso on this Kindle, KOReader on another reader,
BookOrbit's web reader in a browser, or the Readest apps. Reading positions are
synced. With *CrossPoint*, *Readest* or *Other*, Verso can also send your
highlights (see **Send highlights** below). Books, bookmarks and reading statistics never leave the
Kindle.

Turn it on in **Settings → Reading → Progress sync** by setting **Sync** to
**On**. The page then shows the two directions of sync, each **Automatic** (the
default) or **Manual**:

- **Check the server** looks for a place in the book that another device read
  further to.
- **Send my position** sends your place in the book to the server.

Below them are the **Server** page, the **Sync options** page and **Sync now**.
**Sync now** sends your place in the open book, sends any other positions that
haven't been sent yet, and checks the open book. If the server's record for one
book can't be read, that book is skipped and tried again next time, and the
others are still sent. The same happens when the server answers 409 for a book,
as Komga does when its library holds two copies of it, and when the server accepts a book's first
position but then has no record of it. This usually means the address or
username isn't the account you look at elsewhere, and the line under **Sync
now** says so. If the server keeps none of the books Verso sends, automatic
sync waits longer between tries, and the last result reads *"The server
didn't keep the position"*. The line under it shows the last result. Turning sync Off keeps your
choices for when you turn it on again.

On the **Server** page:

- **Server:** *BookOrbit* (add `/api/v1/koreader` to its address for you),
  *KOReader* (the public server KOReader's own plugin uses), *CrossPoint*
  (CrossPoint Sync's hosted server, sync.crosspointreader.com), *Readest*
  (your account on readest.com), or *Other* for any server that speaks the same
  protocol. With *KOReader* or *CrossPoint*, you don't type an address. With
  *Readest*, you sign in with a code instead (see *Syncing with Readest*
  below).
- **Address, username and password:** create the account on the server itself
  (in BookOrbit's settings, in KOReader for the public server, or in the
  CrossPoint Sync app or website); Verso never creates one. The password is saved only as a hash, never itself. **Test
  connection** checks the address and login without syncing. If the server
  says the login is wrong, automatic sync waits until you change it.
  BookOrbit's sync login is separate from the one you sign in to its website
  with. Create it in BookOrbit under **Settings → KOReader**, and enter that
  username and password in Verso.
  Choose *BookOrbit* for a BookOrbit server, not *Other* with its address.
  With *Other*, **Test connection** says *"The address answered, but not as a
  sync server"*, because Verso reaches BookOrbit's website instead of its sync
  service.
  For Komga, choose *Other* and enter your Komga address with `/koreader` at
  the end. The username is an API key from your Komga account, and the password
  can be anything. In Komga, the library needs its option to compute hashes for
  KOReader turned on (see *Syncing with Komga* below).
  Enter the address the server finally answers at. If the server sends Verso
  on to another address, for example from `http://` to `https://` or to the
  same address with a slash at the end, **Test connection** and **Sync now**
  show *"The server answered 301"* (or another number starting with 3). In
  that case, enter the address it sends you to.
- **Send book details** is available only for *CrossPoint*, *Readest* and
  *Other*. It defaults to on for *CrossPoint* and *Readest*, and off for
  *Other*.
  If you set up CrossPoint Sync's hosted server under *Other* before the
  *CrossPoint* option existed, Verso moves it to *CrossPoint* once, so book
  details are sent until you turn them off.
  Verso remembers your choice separately for each option.
  All addresses you enter under *Other* share one choice.
  When this is on, Verso sends the book's title, author, language and file name
  with each position.
  When it is off or unavailable, Verso sends only the code that matches the
  book, your place in it, how far through it you are, and the device's name
  and random code.
- **Send highlights** is available only for *CrossPoint*, *Readest* and
  *Other*, and is off until you turn it on. Verso remembers the choice separately for each option,
  like **Send book details**. When it is on, Verso sends each highlight's text,
  its note and the chapter it is in to the server, so the server can show them
  with the book. Highlights are sent one way only: nothing comes back, so
  highlights from the server never appear in Verso. Bookmarks aren't sent. If
  the server doesn't take highlights, a note under the switch says so. See
  *Sending highlights* below for when they go out and what to expect. Readest
  keeps less of a highlight: see *Syncing with Readest*.

CrossPoint Sync hides books without a title or file name by default. To see
them without sharing book details, turn on **Show books without metadata**
under **Settings → Preferences** in the CrossPoint Sync app on each device.
To add details to an earlier entry, turn on **Send book details** in Verso,
open the book and choose **Sync now**.

You can also paste the address, username and password from a phone or computer
in the **Sync** section of the Wi-Fi transfer web app's **Settings** tab,
which never shows them again.

With **Check the server** on Automatic, Verso checks when you open a book and
when the Kindle wakes with a book open. With **Send my position** on Automatic,
it sends your position when you close the book, when the Kindle sleeps, and
while you read. While you read and when the Kindle goes to sleep, Verso
can only send if Wi-Fi is already connected. Otherwise, it saves your place
and tries again when Wi-Fi connects or the Kindle wakes. If you're switching
devices, use **Sync now** before putting the Kindle to sleep.

A direction on **Manual** does nothing by itself. **Sync now** in Settings
or the Top Drawer does both a send and a check.

The **Sync options** page sets when the Automatic directions run:

- **Check when a book opens** and **Check when the Kindle wakes** are both on by
  default. With both off, only **Sync now** checks.
- **Send while reading** sets how often your position is sent while you read:
  *Off*, *1 min*, *5 min* (the default) or *15 min*. The send happens on the
  first page turn after that time. Verso also saves your place for sending
  when you close the book or put the Kindle to sleep.
- **Turn Wi-Fi on to sync** works with Automatic Wi-Fi (**Settings → Wi-Fi &
  transfer**). Opening, waking and closing a book turn Wi-Fi on for the sync
  when the battery is at the level you pick or charging: *Never*, *10%+*,
  *20%+* (the default), *30%+* or *Always*. Wi-Fi goes off again about 90
  seconds later. **Sync now** always turns Wi-Fi on. Without Automatic Wi-Fi,
  this option is greyed out and sync uses Wi-Fi only when it's already on.
- **Match books by** sets how the server tells which book is which: *File
  contents* (the default) or *File name*. Pick the same as your other devices.
  In KOReader this is the **Document matching method**, and its *Binary*
  setting is *File contents*. With *File name*, renaming a book's file makes
  it a different book on the server: its position goes out under the new
  name.

When another device has a newer position, Verso shows a card like
*"Phone: p. 214 · 62% · 2 hours ago"*, with **Stay here**
and **Go there**. An answer that arrives after you've turned the page, or after
the Kindle wakes, shows as a small pill over the page instead. It goes away on
the next turn, or when you tap its `×`. Verso never jumps on its own: **Go there** is the only thing
that moves you, and it leaves a way back.

A newer position can be earlier in the book. If another device has a new
position you haven't seen, Verso keeps it on the server. **Sync now** tells
you when this happens in the open book. Verso remembers the position so it
can offer it the next time you open the book, even with checking on Manual
or without a network.

The first **Sync now** for an account also sends the position of every book
you've opened before, the most recently opened first. Verso skips books
with a newer position on another device and shows the card when you next
open them. Later taps send the open book's position and any other pending
positions. After you switch to another server or account, the first
**Sync now** sends all your books again. If another device read further in a
book on the new account, Verso offers that position instead of sending over
it.

### Syncing with Komga

Things to know:

- Komga remembers only the chapter in an EPUB, not the page. **Go there** takes
  you to the start of the chapter the other device was in. PDFs and comics sync
  to the page.
- Komga doesn't say when a position was saved, so the card shows no time.

### Syncing with Readest

Choose *Readest* on the **Server** page and tap **Sign in with Readest**. Verso
shows a QR code, a link and a code. Scan the QR code with a phone that is signed
in to Readest, or open the link on any device and type the code. Once you
approve it there, the Kindle is signed in. The code works for 10 minutes; after
that, tap **Try again** for a new one. Closing the panel, leaving the page or
putting the Kindle to sleep cancels the sign-in. Verso never sees your Readest
password.

**Sign out** also removes the Kindle's access on Readest. If Readest can't be
reached, Verso says so and offers **Sign out anyway**. That signs out only on
the Kindle: its access stays valid on Readest, which has no page to remove it.
The same happens if you go back to a Verso version from before Readest was
added, so sign out first. If Readest itself ends the Kindle's access, syncing
stops until you tap **Sign in again**.

Things to know:

- Only EPUB books sync with Readest. PDFs and comics stay on the Kindle.
- The Readest apps move to your place from Verso the next time you open the
  book there, and only forward. If you went back in Verso, Readest stays where
  it was.
- The book has to be in your Readest library. If your copy there is a different
  file, Readest finds it by the title and author, so keep **Send book details**
  on.
- Readest saves the start of its own page, which often holds more text than the
  Kindle's. Verso therefore doesn't offer a place in Readest that is only up to
  three pages behind yours. A place just behind the one Verso sent last counts
  as yours too, so it doesn't stop Verso from sending your position.
- With **Send highlights** on, your highlights appear in Readest in yellow.
  Verso doesn't send their notes and colours, because Readest doesn't keep them.
  Removing a highlight in Verso removes it in Readest too, but a change to one
  that was already sent doesn't reach it.
- Highlights in a book that Readest can't match to one in your library don't
  show there.

### Sending highlights

With **Send highlights** on, a new, edited or removed highlight goes out at the
same moments as a position: when you close the book, when the Kindle sleeps,
when it wakes, and while you read. Verso sends a book's highlights only after
that book's position is on the server, because the server needs to know the
book first, and it sends them after the positions. Turning the switch on, or
the first **Sync now** after you switch accounts, also sends the highlights in
every book you have highlighted, a few books at a time in the background
(**Sync now** sends them all). Highlights you made while the switch was off go
too.

When the Kindle goes to sleep it turns Wi-Fi off almost at once, so a highlight
you made just before sleep may not get out. It stays queued and goes when the
Kindle wakes. Until then it isn't on the server.

Things to know:

- Changing **Match books by**, or changing a book's file when matching by file
  contents, makes a new book on the server. The old one keeps its highlights.
- A highlight you remove while signed in to another account isn't removed from
  this one.
- Turning the switch on skips books in folders that are hidden or missing at
  that time.
- CrossPoint Sync passes new highlights on to the services connected there, such as Readwise.

With *File contents*, the server compares the first few kilobytes of the
file, so only byte-identical copies of the same book sync with each other. Use
*File name* when your devices have different copies of a book, such as the ones
Calibre converts for each device. With *File name*, copies sync when their file
names are the same, extension included. After you change this setting, the
next **Sync now** sends all your books again under their new names. On a plain
kosync server that's all it takes. BookOrbit syncs
only books uploaded to its own library, so upload the book there too. Verso
skips a book BookOrbit doesn't have and goes on with the others. Only EPUB,
PDF, CBZ and CBT books sync.

An `http://` address (one without encryption) works, with a warning under the
field: your login and reading positions can be read on the network. Only
progress sync accepts such an address; everything else in Verso that talks to
a server stays encrypted.

---

## 10. Updates, downloads and rollback

Verso checks for updates at `updates.verso-reader.app`, a mirror of the
GitHub Releases, over HTTPS. It checks when it starts and when the Kindle
wakes, at most every 6 hours, and only over Wi-Fi that is already on. You can
turn this off with **Settings → Updates & downloads → Check automatically**,
and check at any time with **Check for updates**.

With Automatic Wi-Fi, Verso also checks whenever Wi-Fi comes on for something
else. And if a day has passed since the last check when Verso starts or the
Kindle wakes, Verso turns Wi-Fi on itself to check. It does this at most once a
day, and not below 20% battery unless the Kindle is charging.

- **Safety checks:** every update is verified against Verso's built-in
  cryptographic signature (**minisign**) and SHA-256 checksums before anything
  is installed. Downloads need at least 20% battery (or a charger) and enough
  free space. They keep the Kindle awake while they run, and pick up where they
  left off if you retry.
- **Installing:** when an update is ready, the launcher replaces only the parts
  that changed. It keeps a journal as it goes, so a crash or power loss midway
  is safe. It keeps the previous version in `/mnt/us/verso/update/previous/`
  and starts the new one on a 2-minute trial. If the new version crashes,
  hangs, or fails to start twice in a row across a power loss, the launcher
  **rolls back automatically** and tells you why.
- **If switching fails:** if the launcher can't finish switching versions at
  all (for example, because storage is full), Verso doesn't start. Instead,
  plain text on the screen says *Verso couldn't finish switching versions* for
  8 seconds, and a problem report is saved. Free some space or restart the
  Kindle and try again, or install Verso again from its zip or KPM package.
- **Release notes:** an update offer shows the release notes, split into pages
  when they're long (swipe, or use ‹ and ›). The first time Verso opens after
  an update, **What’s new** shows the notes for up to five versions since the
  one you had. **Settings → Updates & downloads → What’s new** shows the
  current version's notes again.
- **Go back:** **Settings → Updates & downloads → Go back** undoes the last
  update. After you install or remove a download, Go back is hidden until the
  next update.
- **Highlight styles after going back:** if you go back to a version from
  before highlight styles and colours, its books show underlines,
  strikethroughs and coloured highlights as plain highlights. In a book
  with such a highlight, that version can't save new highlights, notes or
  bookmarks until you update again.

### Updating without Wi-Fi

If your Kindle never goes online, you can update it from a file. This works from Verso 0.6.0 on. An older Verso doesn't look for files, so update it once by unpacking the release zip by hand, as for a first install, or update it online.

1. Connect the Kindle to your computer and copy `verso-<version>.zip` to the top folder of the Kindle drive, or to its `documents` folder. This is the same zip as a first install, and it stays packed. On a Kobo, copy `verso-<version>-kobo.zip` to the top folder of the drive.
2. Check that you copied the zip itself. Some browsers and computers unpack a zip when it downloads (Safari on macOS may), and Verso can't use the unpacked folder.
3. If you installed any downloads from the list below, such as fonts or Russian word forms, copy their files from the same release beside the zip. They are named like `fonts-serif-<version>.tar.gz` (`kobo-fonts-serif-<version>.tar.gz` on a Kobo). A download you installed keeps the old version of its files until you do this, so the update waits for the file of any installed download that the new release changes. A file for a download you haven't installed is installed along with the update.
4. Eject the Kindle and start Verso.

Home and **Settings → Updates & downloads** now offer the update as coming from a file, with its release notes. **Update** restarts Verso into the new version. It uses the same checks, 2-minute trial, automatic rollback and **Go back** as an online update, and it never turns Wi-Fi on. **Skip this version** works as it does for an online update. **Later** hides the offer until you start Verso again or copy a different file.

Once the new version has started, Verso deletes the files the next time it starts, you open **Settings → Updates & downloads** or you install another update from a file. If the update is rolled back, it keeps them. Only the files the update used are deleted: other copies, such as an older zip or a second copy in another folder, stay until you delete them.

Verso ignores a file it can't use. **Settings → Updates & downloads** names up to three of them, each with a reason:

- *is for an older Verso*: the release is older than the one you have.
- *isn’t a Verso release zip from 0.6.0 or later*: the zip is from an older release, or someone unpacked it and zipped it again. Copy the zip from the release page without changing it.
- *needs a newer Verso*: the release uses a format your Verso can't read yet. Update Verso online, or by hand, first.
- *isn’t signed by Verso, so it was ignored*: the file isn't an official release, or it was changed after Verso signed it.
- *is damaged*: the copy is incomplete or broken. Copy it again.

A damaged download file stops the update before anything changes. A message names the file, and you copy it again.

### Downloads

**Settings → Updates & downloads → Downloads** links to **Get dictionaries**,
and lists optional extras that updates then keep up to date:

- Russian word forms
- serif fonts: Charis, Source Serif 4, EB Garamond and Libron
- Atkinson Hyperlegible Next
- **Scripts** fonts for Thai, Armenian, Georgian, Khmer, Myanmar, Ethiopic,
  Sinhala, Gurmukhi and Odia. Arabic, Hebrew, Indic and CJK text already uses
  the Kindle's own fonts, in the interface, the lookup card and books.

When Verso is up to date, it also offers these downloads right where they're
needed:

- **More fonts…** at the end of the font list in Text;
- Russian word forms, shown as *Not installed* with their size, in
  **Dictionaries → Word forms**;
- **Download**, when a Russian lookup finds nothing.

**Install** and **Remove** restart Verso to Home, keeping your place in the
book, and use the same safety checks and rollback as an update. Installing a
download requires the latest version of Verso. Removing one doesn't need Wi-Fi;
its files are cleaned up at the next update or download.

To install a download without Wi-Fi, copy its file from the release of the
version you have installed, such as `fonts-serif-<version>.tar.gz`, to the same
place as an update zip: the top folder of the Kindle drive or its `documents`
folder. Downloads then lists it as *From a file on your Kindle*, and **Install**
uses the file instead of downloading. Verso deletes the file once the download
is installed. A file from another release isn't used. This works once the
version you have came from an update made by Verso 0.6.0 or later, or from
unpacking its release zip. It also needs Verso to be up to date with the newest
release it knows of; otherwise, update Verso first.

After fonts change, Verso lays out books again. Books that Verso hasn't
prepared in the background may take longer to open the first time.

---

## 11. Settings, sleep screen and problem reports

**Settings** (the gear on Home and Library, or in the Top Drawer) groups
everything into eight pages, each showing a summary of its current settings:
**Reading**, **Display**, **Library**, **Dictionaries & translation**, **Wi-Fi
& transfer**, **Updates & downloads** (marked with a dot when an update is
available), **Help** and **Advanced**.

Help has [About this Kindle](#about-this-kindle) and **User guide**, which
opens this guide, for the installed version, as a book. It has Contents, and
its section links work. A book you were reading is closed first, at the page
you reached. The guide remembers its place, also after updates. It doesn't
appear in the library, on Home, in reading statistics or on the sleep screen.
The guide is in English.

**Search** (`🔍`, top right) finds a setting by its name or by a related word:
*night* finds Dark mode. In another interface language, the English names and
words find settings too. Tap a result to open its page with the row marked, and
tap Back to return to the results.

Two pages are worth a note:

- **Display** has orientation, full refresh, [Sleep screen](#sleep-screen)
  and **Interface**. Interface has the interface font, **Dark mode**, the
  [Top Drawer](#top-drawer) tiles, the keyboard layouts and, below them,
  **Language**. Dark mode has its own page, with an on/off switch and these
  settings:
  - **Preset:** *Fewer flashes*, *Balanced* (default) or *Less ghosting*. *Less
    ghosting* gives cleaner page updates, with more flicker, on screens that
    support it. A preset sets the next three rows; if you change them yourself,
    the preset shows *Custom*.
  - **Full refresh:** *As light* (the same as your light-mode setting), *Every
    6*, *Every 12*, *Every 24* or *Never*.
  - **Flash chapter starts** (off by default).
  - **Pictures and covers:** *No flash*, *Changed area* (default) or *Full
    flash*.
- **Interface font** (in Display → Interface) replaces Inter, the font of
  buttons, labels, rows and the keyboard, with any font you can pick for
  reading, including the Kindle's reading fonts. Titles and the dictionary stay in
  Literata. The whole interface redraws at once, with one full refresh, and
  an open book keeps its page. Verso scales the font so its capitals are as
  tall as Inter's, so nothing moves. Letters the font lacks still draw, from
  Inter. If the font's file is gone, for example after you remove a font
  pack, Verso uses Inter and the row says so. It uses your font again when the
  file comes back. Thin fonts can be hard to read at small sizes on e-ink.
- **Language** (in Display → Interface) sets the language of Verso's menus,
  buttons and messages: English, Russian, Catalan, Brazilian Portuguese,
  European Portuguese, Bulgarian, Spanish, French or Turkish. The change applies at once, with one full
  refresh. Text that isn't translated yet shows in English. Choosing a
  language also adds its keyboard layout, when Verso has one.
- **Advanced → Background prelayout** lets Verso prepare books you’re likely
  to read next so they open faster. Verso starts after five seconds of
  inactivity on Home or in Library. **Automatic** (the default) skips this
  below 20% battery unless the device is charging. **Charging only** stops
  preparation when charging stops. **Off** keeps existing layouts and still
  lets Verso save layouts as you open books.
- **Advanced** has **Stop the Kindle Store** (on by default). While Verso
  runs, Verso turns off several of Amazon's background services to free
  memory, and brings them back when you leave. This switch also turns off the
  Kindle Store's helper, which frees about 10 MB more. If the Store started
  only a few seconds before Verso, its helper is left running for that
  session. Turn the switch off to keep the helper running while you read. The
  change takes effect the next time you start Verso. The Store works again as
  soon as you exit.
- **Wi-Fi & transfer** has Wi-Fi, Automatic Wi-Fi, Wi-Fi transfer, **Require
  code** for the web app, and the **SSH server**. The SSH server is Dropbear
  with `sftp-server`, on port 2222. It
  accepts only key logins, with the keys in
  `/mnt/us/verso/ssh/authorized_keys`, and announces itself as `verso.local`.
  Turning Wi-Fi off here also stops SSH, and turning Wi-Fi back on doesn't
  restart it.

**Developer mode:** tap the version line on **Updates & downloads** five times
to turn it on or off. It lets you edit Verso's live data in Wi-Fi transfer's
Files tab, and adds a **Developer** page to Advanced with **Keep awake**. Keep
awake stops idle sleep, the power button and the sleep cover from putting the
Kindle to sleep, until the Kindle restarts or you turn Keep awake or developer
mode off.

### About this Kindle

**Settings → Help → About this Kindle** shows what the Kindle is and what it
is using now, so a problem report can carry real numbers. On a Kobo or a
Tolino, the page is called **About this Kobo** or **About this Tolino**. It
shows no firmware version there yet.

- **Device:** the model, the firmware version, the Verso version with its
  build, and the uptime since the Kindle last restarted (on older Kindles
  that is time awake, as their clock stops while asleep). **IP address** is
  the Kindle's address on your Wi-Fi network, or **Not connected** when Wi-Fi
  is off or hasn't joined a network.
- **Resources:** **RAM free / total** is the memory still available to
  apps, then all the memory the Kindle has. **Verso RAM used** is how much
  of it Verso itself holds. **Storage free / total** is the space left for
  your books and files, then the size of that storage. The RAM and storage
  rows also show the percentage that is free. **Verso RAM used** shows
  Verso's percentage of all the memory. A percentage is left out when the
  row has no room for it. The processor rows show how busy it is and how
  much of it Verso is using, and **Load** shows the load average. Where
  the kernel is too old to report available memory (the Paperwhite 2,
  Basic 1 and Voyage), Verso works out the free figure itself and marks it
  *(est.)*. Auto-refresh re-reads the memory, processor and load figures;
  storage is read when the page opens and when you tap **Refresh**.
- **Auto-refresh:** *Off* or *3s*. It starts Off every time the page opens,
  and again if you turn the screen. Verso does not remember it, because
  re-reading costs battery and a little screen wear, and the readings then
  include the cost of taking them. **Refresh** re-reads once.

The page shows no serial number, network details or account information, so
it is safe to photograph for a [problem report](#problem-reports).

The optional **About** tile in the [Top Drawer](#top-drawer) opens this page
over the screen you are on, such as an open book.

### Sleep screen

When the Kindle sleeps, it shows the cover of the book you're reading (or read
last), or the book's title. To use your own pictures, put PNG or JPEG files in
`/mnt/us/verso/sleep/`, without subfolders, over USB or through Wi-Fi
transfer's **Files → Sleep pictures**. Pictures inside a subfolder aren't used,
and the Sleep screen page says so when the folder has one. Then open
**Settings → Display → Sleep screen**:

- **Show:** *Book cover* (default), *Pictures*, or *Cover while reading*, which
  shows the cover if the Kindle goes to sleep in a book, and a picture
  otherwise.
- **Fill the screen with the cover:** off by default, so the whole cover shows
  with bars on two sides. Turn it on to enlarge the cover until it fills the
  screen. Covers seldom have the screen's shape, so a little of the cover's top
  and bottom, or of its sides, is cut off.
- **Cover background:** the colour of the bars around a cover that doesn't
  fill the screen, and of any transparent part of a cover: *White* or *Black*
  (default). It applies whenever a cover shows, so it stays enabled with
  **Show** set to *Pictures*. Right after a change, the next sleep may still
  show the other colour while the new one is prepared.
- **Pictures:** opens a page with the picture settings, **Order**, **Picture**,
  **Fit** and **Background**. The **Pictures** row shows the current choices in
  one line.

On the **Pictures** page:

- **Order:** *Shuffle* (default), which shows every picture once before any
  repeats, *In order*, by file name, or *Selected*, which always shows the one
  picture named by the **Picture** row.
- **Picture:** the file name of the picture *Selected* shows, or *None* until
  one is picked. It is enabled only when **Show** is not *Book cover* and
  **Order** is *Selected*. Tapping it opens a grid of the pictures that are
  ready, each shown small with its file name under it, and a check mark on the
  chosen one. The bars and transparent parts show in the **Background** you
  chose, as they will at sleep. Tap the pager at the bottom to turn pages.
  Tapping a picture saves it and returns to the **Pictures** page. Tapping the
  checked picture returns without changing anything. A picture added a moment
  ago can show as an empty frame until its small version is ready. Its name
  is still there, and you can pick it.
- **Fit:** *Fill* (default), which crops a picture to fill the screen, or
  *Fit*, which shows the whole picture.
- **Background:** what shows through the transparent parts of a PNG, and in the
  bars around a fitted picture: *Transparent* (default, leaving the screen you
  were on visible behind it in light or dark mode), *White* or *Black*.

**Fit** and **Background** apply to the selected picture exactly as to the
others. Choosing *Selected* does not open the picture grid by itself. The
**Picture** row is the way in.

If the chosen file is deleted, renamed or damaged, the book cover shows
instead, and the **Picture** row keeps naming the missing file, so you can see
what to fix. Nothing silently falls back to another picture. A file deleted
after the last library pass still shows from the prepared cache until the next
pass runs, the same lag every order has. Switching back to *Shuffle* or
*In order* resumes where those orders left off.

The page shows how many pictures are ready and how many were skipped. A
picture is skipped when it is damaged, in another format, more than 8,192
pixels on a side, or larger than 25 megapixels (16 megapixels on Kindles with
512 MB of memory).

If your Kindle has a passcode, waking it shows the Kindle's own passcode
screen over its own lock screen, the same as without Verso. After you enter
the passcode, Verso comes back to the book or page you were on, usually within
a second.

### Problem reports

To save a problem report, use **Settings → Help → Create problem report**, or
**KUAL → Verso → Create problem report** if Verso can't start. It writes
`report-<date>-<time>.txt` to `/mnt/us/verso/reports/`. When Verso exits
unexpectedly, it saves a `crash-*.txt` there too, keeping the newest five.

A report includes a summary of recent sessions, the version, the update state,
settings that don't identify you, up to 10,000 lines of log and hardware
diagnostics. Book paths, library folders, API keys and the device's name are
left out or replaced with `<book N>` or `<redacted>`. Local network (LAN) IP
addresses are kept. Dictionary names, the names of connected remotes, and
names inside a faulty book (such as chapter files and fonts) may remain, so
read through the text file before sharing it publicly.

---

## 12. Known limitations

- **Text files and KOReader:** KOReader lays a `.txt` out as preformatted text, so
  its reading position can't be matched in Verso. Verso doesn't offer or import
  KOReader progress for text files. FB2 books are matched like EPUBs.
- **PDFs and comics:** PDFs don't support text selection, highlights or
  dictionary lookup.
- **Comic panels:** Verso finds panels by the blank gutters between them. When
  art or a speech balloon crosses a gutter, or the gutters are slanted, panels
  can be joined into one larger step, or the page shows whole. A landscape
  page with a gutter down its middle is read as two facing pages, left page
  first (right page first in right-to-left comics). PDFs don't have *Panels*.
  When panels come out wrong, *Grid* zooms the same way on every page.
- **Comic panels and saved places:** KOReader progress, progress sync,
  bookmarks and **Go to page** keep only the page, so they open on its first
  panel. Reading stats count pages, not panels.
- **Right-to-left text files:** an Arabic or Hebrew `.txt` book must be saved
  as UTF-8 or UTF-16. Older Arabic and Hebrew encodings aren't recognised in
  text files.
- **Wi-Fi transfer** uses plain HTTP on your local network. By default it is
  protected only by the pairing code, and with **Require code** off it isn't
  protected at all, so use it only on networks you trust.
