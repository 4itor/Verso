# Architecture

How Verso's crates, layers, threads, rendering pipeline and storage fit
together. Module-internal details live in each module's `//!` doc comments;
Kindle hardware and firmware specifics live in [kindle-notes.md](kindle-notes.md).

---

## 1. Workspace crates

| Crate | Role |
| --- | --- |
| `crates/verso` | Main e-reader binary (`desktop`, `kindle` or `kobo` feature; compile error unless exactly one is enabled). |
| `crates/verso-mdns` | Minimal RFC 6762 IPv4 mDNS responder (`verso-mdns` binary + helper lib, `libc`-only). Separate binary because BusyBox `pidof`/`killall` match by executable name and would confuse a second `verso` process with the main app. Keeps its own crate version so app releases don't churn `tools`. |
| `crates/verso-titlebar` | `std`-only X11 client the launcher runs below firmware 5.12.4 to shrink the framework's title bar to 1 px and back (kindle-notes.md §4). Own binary and crate version like `verso-mdns`. |
| `crates/verso-update` | Release manifests (`latest.json`), Ed25519 minisign verification (`keys/main.pub`, `keys/backup.pub`), component SHA-256 hashing, `installed.json`, staging plans, launcher exit codes/rollback types and the `verso-release` packaging CLI. |
| `crates/verso-dict` | The StarDict disk index (hashed `fold` keys), `.ifo` metadata, and prebuilt indexes from dictionary packs: `build_prebuilt` writes one with `INDEX_FORMAT` in the signature slot, `adopt` stamps the device's fingerprint and renames it into the cache. Bump `INDEX_FORMAT` when the layout or `fold` changes. |
| `crates/verso-wordforms` | Memory-mapped `.vwf` (`memmap2` + `fst`) form→lemma packs for dictionary base-form lookup, shared Unicode folding (case, Cyrillic stress/ё, Arabic/Hebrew marks, ي/ك) and the `vwf-build` OpenCorpora builder. |
| `crates/fbink-sys` | Builds `third_party/FBInk` from source via `cc` for the platform its `kindle` or `kobo` feature names (Kobo adds i2c-tools' `smbus.c`), with one pre-generated ARM bindings file for both. `FBINK_FIXES` in `build.rs` adds Kindles the submodule doesn't know to a copy of its model table. |
| `crates/crengine-sys` | Builds KOReader's crengine fork, its C/C++ dependencies (`third_party/`: FreeType, HarfBuzz, FriBidi, libunibreak, zlib, libpng, libjpeg-turbo, utf8proc, xxHash) and vendored extended LunaSVG purely via `cc` behind a small C shim (`shim/verso_cre.cpp`). Patches a copy of crengine at build time (`CRENGINE_FIXES` in `build.rs`) so `third_party/` stays unmodified. |
| `crates/mupdf-sys` | Builds MuPDF (`third_party/mupdf`) with `cc` at `-Os` behind `shim/verso_mupdf.c` for PDFs and CBZ/CBT comics (with `libwebp`'s decoder for WebP pages, a custom `fz_image` in the shim). `MUPDF_FIXES` in `build.rs` patches copies of a few MuPDF files in `OUT_DIR` (like `CRENGINE_FIXES`), each asserting it still applies; never edit `third_party/`. |
| `crates/hunspell-sys` | Builds `third_party/hunspell` via `cc` behind an exception-catching C++ shim for user-installed `.aff`/`.dic` stemming. |

The release profile optimizes cold dependencies for size (`opt-level = "z"`)
while keeping `verso`, `crengine-sys`, `tiny-skia`, `image`, codec crates and
`cosmic-text`/`swash` at `opt-level = 3`.

---

## 2. Layers and main event loop

```
┌────────────────────────────────────────────────────────────────────┐
│ Screens: Books (Home + Library + Reader) · Settings · Transfer     │
├────────────────────────────────────────────────────────────────────┤
│ App: screen stack, overlays, frame diffing, sleep/wake, rotation   │
├────────────────────────────────────────────────────────────────────┤
│ UI toolkit: Theme (mm/pt), layout, GestureDetector, FrameDiff,     │
│             widgets (no scrolling — everything is paged)           │
├──────────────────────────────┬─────────────────────────────────────┤
│ Graphics (gfx/): Canvas      │ Domain workers: Document (crengine) │
│ (Gray8/Color32), cosmic-text │ Library · Dictionary · Annotations  │
│ + swash, resvg SVG icons     │ Store · Transfer · Updates · Online │
├──────────────────────────────┴─────────────────────────────────────┤
│ Platform trait: display · input · power · frontlight · battery     │
├──────────────────────────────┬─────────────────────────────────────┤
│ Kindle backend               │ Desktop & Headless simulators       │
│ FBInk, evdev, lipc, sysfs    │ winit + softbuffer / scripted PNG   │
└──────────────────────────────┴─────────────────────────────────────┘
```

Only `platform/` knows which device it runs on. Everything above uses physical
units (`mm`/`pt` converted via `Theme::for_dpi`) and `Platform`. Device folders
come from `platform::storage::paths()` and the device's name in text from
`platform::device_name()` ("Kindle", "Kobo" or "Tolino", set when the platform
opens; the Wi-Fi page writes `{{DEVICE}}`); don't hardcode `/mnt/us`, "Kindle"
or add `cfg(feature = "kindle")` above `platform/`.

Settings pages are data (`screens/settings/`): sections of rows built from the
stored settings and the page's state, which search also indexes, so a new
setting is one row rather than drawing and touch code. `SettingsPage` builds
them again only after a save or a call into the page (a touch on a row, a
key, a worker's news, a tick), not on every draw.

### Event loop (`crates/verso/src/main.rs`)

1. If invoked with `--prelayout`, immediately enter `document::prelayout::run_child()`
   before touching UI or logging.
2. Otherwise open `Platform`, load `Store`, apply saved `Orientation`, build
   `Theme`, spawn `document::thread::Worker`, create the start `Screen` (`Books`)
   and `App`.
3. Loop:
   - Apply any pending frontlight change via `platform.set_frontlight()`.
   - Render via `app.frame()`. If dirty rectangles are returned, call
     `platform.present(canvas, &updates)` and then `app.after_present()`.
   - On the first presented frame, trigger deferred startup: `worker.start()`
     (book font registration), SSH mDNS advertisement, delayed started-marker
     creation (5 s, for update trials), stray crash cleanups (update keep-awake,
     transfer firewall), rollback recording and the update check if one is due.
   - Handle quit (`app.on_quit()`, which may refuse exit if a durable save fails),
     live orientation changes (`prepare_orientation` → drop old stack → rebuild
     via `RelayoutState`; a changed `ui_font` or language takes the same path with `Full`, and
     `Screen::take_reader` carries the open book through without laying it out
     again), and two-step pending work (runs after a "please wait"
     frame reaches the screen).
   - Drain up to `MAX_BATCH = 64` ready events (`begin_batch` → `next_event` →
     `finish_batch`) so drags and burst touches coalesce into one redraw, then
     run `gestures.on_tick` and `app.on_tick`.

Background threads wake the blocking event wait through a cloneable
`platform::Waker` (`eventfd` polled alongside evdev on Kindle; `EventLoopProxy`
on desktop; condvar in headless mode).

### Overlay stack (`crates/verso/src/app.rs`, Top Drawer in `app/drawer.rs`)

`App` owns `stack: Vec<Box<dyn Screen>>` and draws app-wide layers in fixed
z-order (bottom to top): active `Screen` → `TopDrawer` → queued startup
`Notice` (`RollbackSheet`, `WhatsNewSheet`, `UntestedSheet`) → `UsbPrompt` → `ExitPrompt` →
`Toast`. Screens return `screens::Action` (`Push`, `Pop`, `Exit`,
`ExitWith(i32)`, `Orientation`, `OpenTopDrawer`) instead of mutating `App`.

---

## 3. Threads and child processes

| Worker | Owner | Responsibility |
| --- | --- | --- |
| **Main UI thread** | Process | Owns `Platform`, `App`, `Canvas`, `FrameDiff`, `Screen` stack and `GestureDetector`. Never blocks on engine, disk scan or network I/O. |
| `verso-book` | `document::thread::Worker` (`Rc`) | **Sole owner of `CreEngine` / `CreDocument` and the open `PdfDocument` (whose MuPDF context and capped resource store live and die with it).** Registers fonts on `Command::Start`, opens books, lays out typography, renders pages + neighbor prefetch into a bounded `PixelPool` (≤4 buffers / 32 MiB), resolves TOC, links, selection, incremental search (60 ms slices) and annotations (a relayout keeps checked ones painted and only re-locates them), and calls `malloc_trim(0)` on book close. |
| `verso --prelayout` | `document::prelayout::Runner` (child process) | Runs at idle (`nice 19`, `IOPRIO_CLASS_IDLE`, `PR_SET_PDEATHSIG(SIGKILL)`) to pre-populate crengine's `.cr3` cache for up to 8 likely-next books (skipping slow books and keeping MRU index 0 pinned). Killed before any interactive book open, followed by `verso_cre_cache_reload()`. Never writes Verso JSON data. `verso-book` starts it only after reading `home.json`, the library index and `books/` to check that some book needs layout. |
| `verso-library` | Shared via `Weak` in `Store` | Incremental EPUB, FB2, TXT, PDF, comic and Markdown scanning (a `.txt` is a book only by the text-file rule in `library/format.rs`, applied here, in discovery, folder counts and `apply_home`; a change to it rescans; the scan and folder counts skip discovery's app folders at the storage root; Kobo builds also scan the store's `.kobo/kepub` folder as extensionless EPUBs, hiding DRM-protected books and keeping store books read-only), metadata/cover extraction (FB2 and TXT stream, never calling crengine) (short-lived MuPDF contexts for PDFs/comics, dropped before returning; upload checks and language detection do the same), tile thumbnails, `library.json`/`home.json`/`opened.json` rebuilds, folder hierarchy and Browse by’s metadata groups (`library/groups.rs`, in each snapshot; the screen builds only Status, from reading states), sleep pictures and book sleep covers (prepared once each, so sleep only decodes a small cached PNG), Home/Library warm-up, recursive delete counts and folder/selection deletes (including reading-state removal). Ordinary work pauses while reading or during Wi-Fi transfer; a one-shot sleep cover still runs for an opening book. |
| `verso-thumb` | `screens::books::Thumbnails` | Decodes cached cover PNGs (bounded cache: 6 MiB `Gray8`, 18 MiB `Color32`) and prefetches visible/nearby library pages and Home covers. |
| `verso-dictionary` | `Store::dictionary_service` (`OnceLock`, lazy) | **Sole owner** of StarDict indexes/definitions, `dictionaries.json` writes, `.vwf` mmaps, Hunspell handles (`malloc_trim(0)` on release), swapping/removing downloaded packs, and deleting native dictionaries. |
| `verso-dict-download` | `dictionary::downloads` (`Store::dictionary_downloads`) | Fetches the signed `dictionaries/catalog.json`, downloads/resumes pack archives, checks SHA-256, unpacks to `.staging/<id>`, and hands off to `verso-dictionary` to swap in. |
| `catalogue-fetch` / `catalogue-test` | Open catalogue / Settings | Up to three fetch threads parse feeds and search descriptions or scale covers. Each mailbox drops stale replies. Settings tests the connection on a separate thread. |
| `verso-opds-download` | `Store::catalog_downloads` (lazy) | Owns `catalog-downloads.json`. Streams one job at a time through `library::intake`. The library worker applies completed downloads even while reading. |
| `verso-annotations` | Per open `Reader` | Checks KOReader `.sdr` mtime before hashing, computes SHA-256 book fingerprint, loads/commits immutable annotation records + manifest, KOReader highlight import and Markdown export. |
| `verso-position` | Per open `Reader` | Single ordered FIFO writing `books/<id>.json` (`Presented`, `Status`, `Language`, `Seen`, `SyncSeen`), `reading-speed.json`, reading statistics (`stats/`) and syncing `home.json`/`opened.json`. |
| `verso-sync` | `Store::sync()` (`OnceLock`, lazy, stripped from worker clones) | **Sole owner of `sync-state.json` and every progress-sync request** (kosync over ureq; plain HTTP only for an `http://` sync address). The UI only sends jobs (`Pull`, `Push`, `Flush`, `SyncNow`, `Check`) and takes replies; it never waits. Pushes queue in `pending`; every send GETs first and drops the push when another device read further. Network errors back off (1, 5, 15 min or `Retry-After`), and a 401 stops automatic sync until the login changes. Whether a request may go out, and whether to hold Wi-Fi for it, is the `Reach` hook's call from the trigger and the `WifiRule` setting (`service::reach`): in Automatic Wi-Fi mode open, wake and close hold Wi-Fi when the battery is at the rule's level or charging, and *Sync now* always holds; everything else needs a connection already. A login's first online *Sync now* reads `library.json` and `books/<id>.json` once (`Hooks::opened_books`) to queue every opened book; a `PUT` 404/422 (from Readest also 400) drops only that book, and a 409 (Komga holds it twice) skips it but keeps it pending. Readest's sign-in with a code and sign-out are jobs here too (`service/sign_in.rs`): they run with sync Off and with no login, poll between other jobs while holding Wi-Fi, end at sleep, and the Server page reads their step from `Shared`. Its key is kept apart from the other servers' login and never goes to them. It also sends highlights to a clippings API (CrossPoint Sync's, Readest's; upload only, `service/clippings.rs`): the reader marks a book due with `Job::Annotated` (no network), and the books go after the positions in a job, limited per job outside *Sync now*, only once the server has the book's position. Sleep's send races Wi-Fi going off, so highlights made just before sleep often wait for the wake. Rules: `sync/service.rs`. |
| `verso-navigation` | `Books` | Coalescing async writer for `library-navigation.json` and the library sort choice (`library_sort` in `settings.json`, serialized with other settings writers through `Store::update_settings`), queued after the frame presents, so FUSE fsyncs never stall UI turns. |
| `verso-wifi` / `verso-wifi-bt` | `wifi::Keeper` (one, in `Store`) | **Sole owner of Wi-Fi switches.** Features take a `Hold` (workers may block in `wait_connected`); screens only read `Status`. `-bt` brings Bluetooth back after an off. In Automatic mode it also notes the launch state for `verso.sh` to restore. Rules: `platform/wifi/keeper.rs`. |
| `verso-net` | `App` (`DrawerWorker`, `Arc`, lazy; shared by the Top Drawer and Settings → Wi-Fi & transfer) | Reads Wi-Fi, Bluetooth and SSH state and runs SSH start/stop off the UI thread. Each Bluetooth switch gets a one-shot `verso-bluetooth` thread, as it can take tens of seconds. |
| `transfer` / `web-*` | `transfer::Session` | Active only while Wi-Fi transfer is open: HTTP server (≤12 connection threads, ≤6 per client address), firewall port 80, `verso-mdns`, 10-minute idle stop, 60 s sleep-timeout refresh. |
| `verso-calibre` | `calibre::Connection` (the Calibre screen) | **Sole owner of `calibre.json` and the calibre socket** while the screen is open: UDP discovery (inbound UDP 8134 opened only for the search, marker `/tmp/verso-calibre-firewall`), then one TCP connection answering calibre's Smart Device App requests (`calibre/session.rs`). Books arrive through `library::intake` and deletes through `files::delete_book`, like Wi-Fi transfer's. Holds Wi-Fi while connected and keeps the device awake on calibre's requests and book bytes, not its keep-alive `NOOP`s; the UI only reads `Status`. |
| `update-check` / `update-wake` / `update-download` / `update-files` | `update::Updates` | One-shot HTTPS manifest check (`ureq` + `rustls`; with Automatic Wi-Fi off, a check due after a wake waits up to 2 min for Wi-Fi), archive download, hash/signature check and staging; module installs and removals; `update-files` scans the drive for update files (§5). |
| `online-lookup` | `online::Service` | Wikipedia and translation (Google `gtx` or optional DeepL Free/Pro API) requests: at most 3 short-lived threads, each checking Wi-Fi (in Automatic mode, holding it and waiting) before opening a socket; blocking calls can't be aborted, so each tab's `online::Worker` drops obsolete replies by request ID. |
| `lipc-wait-event` ×2 | `Kindle::power` / `Kindle::_hal` (children of threads `verso-power` / `verso-hal`) | Stream `com.lab126.powerd` events and `com.lab126.hal` USB events (`PR_SET_PDEATHSIG(SIGTERM)`). The powerd one exiting emits `Event::Quit` so Verso returns cleanly via the launcher; the hal one exiting falls back to powerd for cables. |
| `verso-remotes` / `verso-remote-port` | `platform::kindle` | Page-turner remotes: opens the ones that appear in `/dev/input` (inotify) and hands them to the UI thread; answers page turns on 127.0.0.1:8323. |
| `verso-motion` | `Kindle::motion_watcher` | Only while auto-rotate is on and the Kindle is awake: reads the orientation interrupt (`bma_interrupt`, `bma4xy_feature` on the Scribe 2; never grabbed) and the sensor's sysfs x y z (`value` or `acc_value`), and sends turns that held for 1 s through a channel and the waker. |
| `verso-ambient` | `Kindle` (`platform/ambient.rs`) | Only while auto brightness is on, the startup probe found a light sensor and the Kindle is awake: powerd sets the light (`flAuto`, written by `verso-light`), and this reads its `flIntensity` every 5 s (every second while the Top Drawer is open), with `alsLux` for the log, and sends it through a channel and the waker. Never written back. Unjoined on stop (a stop flag, no join): a read in flight finishes on its own. |
| `verso-light` | `Kindle::light_writer` (lazy) | Coalescing frontlight writer (`platform/kindle_light.rs`): keeps only the newest pending level and runs `lipc-set-prop` off the UI thread. While auto brightness is on it writes only the warmth, and a brightness the user drags to. |
| One-shot helpers | Various | `verso-input-init` (touch and buttons open during the first frame), `verso-postpone` (idle sleep, while a remote is used), `verso-frontlight` (startup read), `verso-wake-light` (the `light:` log lines in the 2 s after a wake), `verso-sleep` (the Sleep tile's `lipc`), `verso-language` (`whatlang`), `verso-koreader` (bulk import), `verso-report` (`report.sh`), `verso-stats` (Stats screen history read), `verso-update-save` (Later or Skip's `state.json` write), `verso-storage` (About's `statvfs`, which is FUSE), `started` (5 s trial marker), `ssh-restart`, `verso-screenshot` (encodes and writes a copy of the canvas `App::frame` took; one at a time). |

### Live text preview (`screens/reader/replies.rs`, `document/thread.rs`)

- While the Text sheet or Font list is open, each change sends `Command::Layout { preview: true }`. On a multi-section book crengine lays out only the section at the pinned anchor (`verso_cre_partial_*`, about 20 ms of CPU on the PW6) and the reply is `Reply::Preview`. Single-section and small books, or one fragment over 80% of the book, decline and take the normal full layout.
- A preview never moves `Reader::anchor`, saves a position, prefetches neighbours or updates the page count (the bars hide the pagination items while `pages_stale`). It refreshes with `Ui`, not `Full`.
- Closing the sheet, or sleeping with it open, sends `preview: false` at once; `verso-book` ends partial mode with one full layout (as slow as before, seconds on a long book), and the reader keeps the preview on screen until it lands. A page turn in that time waits in `LayoutState::Finalizing`.
- crengine never saves a partial layout to `.cr3`, and any other book command first gets the full layout. `getToc()` is off limits in partial mode: it marks the cache stale.

---

## 4. Drawing, damage tracking and e-ink refresh

### Dual-mode canvas and rotation

- `Canvas` (`gfx/canvas.rs`) selects `Gray8` (1 byte/px) or `Color32`
  (4 bytes/px, when `has_color_panel && bpp == 32`) once at startup, branching
  per draw call rather than per pixel. Monochrome Kindles keep 1 byte/px
  buffers, 8-bit crengine rendering and grayscale cover caches.
- **Pictures are dithered** on `Gray8` to the panel's 16 grays (ordered 8×8,
  `gfx/dither.rs`; panel grays stay exact): crengine's `setDitherImages`,
  gray PDF parts of pages with images, and the canvas `*_picture` blits.
  Draw new picture paths through those; something drawn every frame (library
  covers) is dithered once into its cache and copied with
  `blit_dithered_gray_picture`.
- Kindle panels cannot rotate in hardware (`canRotate = 0`), so Verso turns
  frames as it copies them, in any of four orientations (`Orientation`, which
  also maps rects and touches both ways). The landscape ones draw on a
  `height × width` canvas and transpose it in 4×4 blocks with ARM `PLD`
  prefetch; upside down reverses each row. Sleep covers stay portrait, upright
  as the device is held (turned 90° onto a landscape canvas).
- The simulator's `colorsoft` preset can preview Kaleido 3 color (`C` key,
  `platform/kaleido.rs`): 300-dpi luma with 2×2 averaged 150-dpi muted chroma.
- **Dark mode:** screens draw light-polarity pixels; `Writer` flips them on the
  copy into `/dev/fb0` (and simulators), while covers, behind-cover strips,
  sleep covers, viewer images and crengine book images/colored text pre-flip so pictures stay
  normal and colored text keeps its hue with inverted luma. Live switching defers
  `canvas.dark` and `App::frame()` up to 500 ms while `Reader` re-renders, then
  commits with one `Full` refresh. `DarkRefresh` (`dark_full_updates`,
  `dark_pictures`) applies live in `plan_refresh`.
- **Dark rendering:** `Display` picks `DarkRendering` from the panel; it is not
  a setting. 8-bit mono MTK with eclipse waveforms uses driver night mode
  (`GRAYSCALE_8BIT_INVERTED`), color MTK and i.MX with them use `Eclipse`
  (software flip), panels without them `Light`. Under driver night Verso owns
  the grayscale flag (`GrayscaleFlag`): night while dark, day while light, even
  if Amazon's dark mode was on. It puts the value found back at exit; while the two differ, `/tmp/verso-fb-grayscale` holds it so
  `verso.sh` restores it after a crash. A Kindle found turned at launch (set to
  its profile's `upright`) notes its found rotation in `/tmp/verso-fb-rotate` the same way. Dark frames never get eclipse waveforms
  until night mode is engaged: if the switch fails, they use `Light` (one
  `warn` line), with no retry until Verso wants a different flag value.

### Frame comparison and refresh planning (`ui/damage.rs`, `app.rs`)

Screens redraw the full logical scene into `Canvas`; `FrameDiff` compares it
against the previous frame in **16×16 tiles**:

- **Full-screen bypass:** when `forced` already covers the whole screen at
  `>= Ui` (page turn, wake, first frame) with no stronger local rect, tile
  diffing is skipped and `mark_canvas_as_baseline()` defers copying `Canvas`
  into `prev` until a partial frame actually needs to diff (`sync_baseline`).
- **Skip rects (`FrameDiff::present`'s `skip`):** pixels in forced rects at `Ui` or stronger (List and
  grid paging) go straight into `prev` undiffed and unbinarized (a `Fast` hint crossing the edge still
  emits its update and debt); other bands check 16-row strips in 64-byte chunks before per-tile tests.
- **Hints & ordering:** changed tiles take the strongest overlapping widget
  hint (default `Ui`), merge into rectangles, drop rects subsumed by stronger
  forced updates, and sort **non-flashing before `Clean` and `Full`** so
  non-blocking flashes never stall same-frame chrome updates.
- **Frame check (`frame_watch.rs`):** after the launch and wake frames the log
  says whether the framebuffer still holds Verso's frame (2 s later on the
  Kindle, and at the first touch). For 10 s after the launch frame it also
  looks every 0.1 s and draws the whole screen again (`Ui`) if Amazon's UI
  drew over it.
- **Image viewer (`screens/reader/image_viewer.rs`):** `Page.image_rects`
  indexes rendered `<img>`/`<svg>` boxes; long-pressing an eligible image
  (`≥ 8 mm` on either side) requests `Command::Image`, which decodes once onto
  white paper within a 4M-pixel cap (LunaSVG at up to `2×` screen size for
  SVGs) so `ImageViewer` can crop-then-scale on the UI thread (`Clean` on
  open/zoom/rotate/trim/close, `Ui` on pan-on-lift and bar toggle).
- **`Fast` is binarized:** in changed tiles that resolve to `Fast`, the pixels
  that differ from `prev` are set to black or white (luma < 128 is black)
  before presenting and committing (`FrameDiff::binarize_fast`). On i.MX, `DU`
  leaves a pixel heading for a gray as it was while the EPDC records the gray,
  so a later `Ui` pass saw no change. Now the next normal frame differs wherever
  grays belong. Gray-only marks (a `LINE` slider track) vanish under `Fast`, so
  widgets draw them black while pressed.
- **Solid dark fills use `INK_FILL`, never `INK`:** i.MX partial refreshes skip
  pixels whose value is unchanged, so text under a pure-black fill ghosts
  through it on open and looks eroded on close. Text, icons and outlines stay `INK`.
- **`fast_debt`:** every `Fast` rect is remembered and given a `Ui` pass once
  the finger lifts; the lift also forces that redraw.

### Waveforms and flash cadence

| `RefreshMode` | Purpose | Light mono | Light color | Dark mono (eclipse) | Dark color (eclipse) | Flashes? |
| --- | --- | --- | --- | --- | --- | --- |
| `Fast` | Press feedback, slider drags, selection | `WFM_DU` | `WFM_DU` | `WFM_DUNM` (MTK) / `WFM_DU` (i.MX) | `WFM_DUNM` / `WFM_DU` | No |
| `Ui` | Menus, chrome, `fast_debt` cleanup, wake strip | `WFM_GL16` (MTK) / `WFM_GC16` (i.MX) | `WFM_GL16` | `WFM_GLKW16` | `WFM_GLKW16` | No |
| `Page` | Reading page turns | `WFM_REAGL` | `WFM_GLRC16` | `WFM_GLKW16` | `WFM_GLRCK16` | No (i.MX light `REAGL` is a full update that doesn't flash) |
| `Clean` | Pictures only: image pages and covers (Tiles grid paging, Home/Library, sort and view, scans, moves, selection results; List uses `Ui`) | `WFM_GC16` | `WFM_GCC16` | `WFM_GCK16` | `WFM_GCCK16` | Light; dark per `dark_pictures` |
| `Full` | Light chapter starts, periodic flash, wake, first frame, sleep cover, dark mode switches, layout changes, drawer Refresh, drawer close (its area only) | `WFM_GC16` | `WFM_GCC16` | `WFM_GCK16` | `WFM_GCCK16` | Yes |

Eclipse modes gate on `has_eclipse_wfm` and the rendering (`Light` uses the
light columns). A dark `Clean` is partial by default (`Changed`), flashing with
`Full`, and planned as `Page` with `NoFlash`; `dark_full_updates` makes
`WFM_GLKW16` flash. `FlashFence` gates on `Clean` and `Full`. Only `Full` is the whole-screen clean: `refresh_all(Full)`
drops queued refreshes and fast debt.

- **Non-blocking flashes (`platform/flash.rs`):** `Display::present` records
  FBInk's refresh marker in `FlashFence` instead of blocking ~300 ms, and
  awaits it lazily right before the next framebuffer write or exit.
- **Periodic cadence (`reader/mod.rs`):** flashes every `page_flash` turns
  (default `0` = never). Pages with images request `Clean` and TOC chapter
  starts `Full`; both reset the counter. In dark mode
  (`EventCx::dark`) `dark_page_flash` replaces `page_flash` when set, chapter
  starts flash only with `dark_chapter_flash`. Rapid turns (`< 400 ms` apart)
  defer periodic flashes up to `2 × page_flash` turns.
- **Screen cadence (`App::pace_screen_flash`):** outside the reader
  (`Screen::paces_flashes`), every `screen_flash`th push, pop or unflashed
  list page (`Screen::take_page_change`) becomes a whole-screen `Full`; a
  forced `Clean`/`Full` over half the screen restarts the count. Library
  List pages are otherwise `Ui`, in either mode.

---

## 5. Persistence and file formats

All user data lives under `/mnt/us/verso/data/` on Kindle (`$XDG_DATA_HOME/verso`
or `VERSO_DATA` on desktop). Every durable write goes through
`store::atomic_bytes` (write `<path>.tmp`, `sync_all`, `rename`, sync parent dir
tolerating `EINVAL`/`ENOSYS` on FAT/FUSE; each folder's existence and dir-sync
support are checked once per run).

```
<data>/
  settings.json                Global Settings (field-by-field fallback on parse error)
  catalogs.json                OPDS servers and logins (v1). Store::update_catalogs serializes edits. Passwords are stored in plain text. The catalogue API returns only has_password.
  catalog-downloads.json       [catalogue id, entry id, book id] triples, oldest first. Keep the newest 2,000 and prune removed catalogues. The queue is session-only.
  library.json                 LibraryIndex (v1): book paths, ids, stamps, metadata, covers
  home.json, opened.json       Derived Home summary (v8, ≤64 KiB) and folder-preview ranks (≤256 KiB)
  home-synopsis.json           The Continue reading card's synopsis excerpt (book id, file stamp, plain text, ≤8 KiB), written by its read thread; a mismatch means read again
  library-navigation.json      Saved Library view (Browse by), folder or group, and pages
  reading-speed.json           Global seed reading speed (chars/sec)
  books/<id>.json              Authoritative BookState (XPointer or `pdf:<page>[.<part>]`, page, progress, finished, status_at, rereading, did_not_finish, language, reading_speed, reading_info, pdf_view, koreader_seen, sync_seen, wikipedia_language, stats)
                               hide_notes inherits Settings when unset. hidden_sections stores {position, level}. progress counts main text only. raw_progress records whole-book progress for reopening when it differs.
  sync-clippings.json          Highlights sent to the server (written by `verso-sync` only, scoped to the account without the password key): books `due`, per book the ids and digests `sent`, ids `removed` (never reused), `backfilled`, `unsupported`. Losing it resends every highlight, which the server takes twice harmlessly
  calibre.json                 Written by `verso-calibre` only: calibre's device info and, by calibre `lpath`, each book's file (with its size and modified time) and calibre metadata (no thumbnail); pruned of missing or replaced files, and seeded once per change from calibre's USB/MTP `metadata.calibre`
  sync-state.json              Progress sync (rebuildable, written by `verso-sync` only): this device's id, cached book keys by library stamp and matching (kosync partial MD5, or a file name MD5 that holds while its file exists), pending positions with the book details (title, authors, language, file name) captured at queue time; scoped to `login`, matching included (cleared on change): pushed timestamps (kept for the last 3 other logins), the position last `sent` to Readest (its records don't say who wrote them), and, whatever the login, `last_sent` to any server (a Readest record at or just behind it is our own, saved again), `refused` (records that stopped a send), `backfilled`. A book's `pushed`/`refused` also clear when its key changes; a `sync_seen` covers only records read under its matching and key
  stats/YYYY.json              Reading sessions of one local year: the source of truth
  stats/books.json, stats/summary.json  Finished-book names/dates (kept after deletion); derived today/week time, so Home never parses a year
                               (stats files newer than the build are ignored and never rewritten)
  covers/<k2>/<key>[-s|-WxH].png, home-covers/  Cover thumbnails sharded by the key's first 2 hex digits (FAT32 limit; sizes in covers/sizes.json); the Continue cover, at most two sizes
  annotations/book-<id>.json, annotations/<rec-id>.json  Atomic per-book manifest (v1, record ids + import tombstones) and immutable highlight/bookmark records (never edited in place); exports/ holds exported Markdown highlights
  dictionaries/                Native StarDict folders
  hunspell/                    User-installed Hunspell .aff/.dic pairs
  dictionary-cache/, dictionaries.json  Rebuildable StarDict search indexes; sets, ordering, enabled/disabled flags
  dictionary-folders.json      Extra StarDict folders (Kindle default: KOReader's dict dir)
```

App-level files sit beside `data/` in `/mnt/us/verso/`: `installed.json`,
`cache/` (crengine `.cr3` cache capped at 256 MiB and a quarter of free space, `fonts.list`, `prepared.json`),
`running` (the launcher's session marker), `update/` (`state.json`, `staged/`,
`previous/`, `trial`, `rollback.json`, `seen-version`, `journal-*`), `reports/`, `ssh/`, `bin/`,
`tools/`, `fonts/`, `wordforms/` and `dictionaries/` (installed dictionary packs,
`installed.json`, cached `catalog.json`, `.download/`, `.staging/`). The user's
pictures are in `sleep/`; prepared copies and the last shown are in
`cache/sleep/` (`library/sleep.rs`). `covers/` below it keeps four book covers
(`library/covers.rs`), prepared at launch/open/fit changes; sleep loads PNGs only.

### Updates and modules (`verso-update`, `update/`)

- **Hosting:** `.github/workflows/updates-mirror.yml` copies each published
  GitHub Release to a public R2 bucket, `updates.verso-reader.app`: the
  Kindle's files at its root and the Kobo's under `kobo/`, archives first and
  manifests last, so a manifest never names a missing file. Manifests,
  catalogs and the KPM repository `kpm.json` are `no-cache`, archives immutable.
  Every build keeps the address it shipped with, so it can't move. The host isn't trusted (the manifest is signed), and the app has no
  GitHub fallback. `release.sh` publishes only plain versions as latest;
  pre-releases (`--prerelease`) never reach the mirror or devices.
- **Kobo:** its components are in `dist/kobo/components.json`, its manifest is
  `kobo/latest.json` with its archives beside it, and its install root is
  `.adds`, so `verso/` components land in `.adds/verso`. Starting files
  (`stage::ENTRY_COMPONENTS`) include the NickelMenu and KFMon entries. Its
  archives are `kobo-<id>-<version>.tar.gz` so both platforms share one
  GitHub Release, where its manifest is `kobo-latest.json`
  (`scripts/release-assets.sh` maps the two layouts).
- **Components** are listed in `dist/components.json`. A **module** is one with
  `required: false` (data or helper files, never app features): updated only
  once installed. A release changing only absent modules is not an update.
  `licenses` (`verso/licenses/`) is required, so OTA installs carry the
  third-party texts.
- **Installing a module** online needs a device up to date with the newest
  manifest, the only release whose archives exist (`check::installable_module`).
  Downloads' rows come from the installed release's kept manifest unless a
  newer release is known, else from `state.json`. Hints elsewhere (font list,
  Dictionaries, lookup) read only `state.json` and offer only what
  `Updates::offers` returns: Install in Downloads, under a launcher that installs.
- **Module changes go through the launcher** like updates (a staged plan, trial
  start, rollback), because fonts register at engine start and word-form packs
  are memory-mapped. The release version stays: a plan whose `from` equals its
  `version` hides Go back, and rolling it back skips no version.
- **Font modules** install to `verso/fonts/<pack>/` (the only font subfolders
  scanned). They change crengine's font hash, so each book lays out again;
  the hash is part of the pre-layout key, so idle pre-layout redoes them.
- **Updating from files:** release zips embed the signed manifest and
  `.minisig` under `files::RELEASE_DIR` (`verso-release embed-signature`;
  `verify` requires it). The `update-files` worker scans `Paths::drops`,
  reading only a bounded zip directory before `verify_manifest`; its offers
  live in memory (`Status::file`) and its jobs never use Wi-Fi. Every staging
  keeps the verified manifest in `release/<version>/` (Downloads' kept rows).
  `from-files.json` names the files used; they are deleted only once
  `installed.json` carries the staged hashes, while idle (`start` refuses
  while settling). Nothing from a file is written to `state.json`.

### Dictionary catalog and installer (`verso-update`, `dictionary/downloads.rs`, `verso-dict`)

- **Catalog & key:** `dictionaries/catalog.json` sits on the same R2 bucket,
  signed by `keys/catalog.pub` (`CATALOG_KEYS`, trusted comment
  `verso-dictionaries <date>`). Release keys never verify the catalog and
  `catalog.pub` never verifies app releases, so a leaked catalog key can't ship
  code.
- **Installer:** `verso-dict-download` checks battery (≥20% or charging), free
  space and SHA-256, holds keep-awake/Wi-Fi, resumes in `.download/` and unpacks
  to `.staging/<id>`. `verso-dictionary`
  then closes any old version, swaps the folder in, calls `verso_dict::adopt`
  to stamp the shipped `.vindex` with the local fingerprint and rename it into
  `dictionary-cache/` (so the first lookup builds no index), and rescans.

### Lookup: context window, longest match and compounds (`dictionary/worker.rs`, `document`, reader)

- A long-press word tap carries a context window from crengine: one grapheme
  cluster selected for unspaced scripts (up to 7 clusters back, 7 forward),
  the tapped word for spaced ones (2 words back, 3 forward, 96-byte cap);
  `<rt>` furigana is never selected or collected. In an all-Han window each
  dictionary first splits the window by bidirectional maximum matching on
  its headwords (gate on the spans covering the tap, local comparison
  around it) and tries that word; the context spans follow from the same
  memo: covering spans (unspaced scripts, and Vietnamese when it leads the
  form languages or is the book's language) or forward phrases (other
  spaced languages); longest wins, ties prefer the tap. No hit falls back to the
  tapped word: exact, then base forms. Each match records its unit range and
  query, and Reader refits the highlight (`SelectionQuery::Geometry`: `Fast`
  selection, then `Ui` fit) whenever the displayed dictionary changes it.
  Dragged selections pass no context.
- Compound parts are a second pass after every dictionary has missed the
  exact word and its base forms, only for de, nl, sv, da, no, nb, nn, is, fi
  and af, capped per word (`forms/compound.rs`, `MAX_PROBES`).

### Release notes (`verso-update`, `update/whats_new.rs`)

The manifest's `details` holds the full notes (`MAX_DETAILS` 16 000 bytes, the
format of `dist/release-notes/<VERSION>.txt`: `## ` headings, `- ` bullets,
paragraphs); `Offer.notes` carries it, or `notes` from older manifests. `notes`
stays for builds up to beta.10, which reject over `MAX_NOTES` (2000 bytes):
`verso-release pack` derives it from the same text (`legacy_notes`: no
headings, about 8 lines / 600 bytes, then a pointer to What’s new). At start
`Updates::whats_new()` compares this version with `update/seen-version` (else
the launcher’s previous version): a fresh, dev or older install remembers
quietly; a newer one shows up to five versions’ notes until OK. `build.rs`
embeds every `dist/release-notes/*.txt`, so What’s new works offline.

### Position-writer ordering rule (`store/position.rs`)

1. **Presented-only:** a page enters `verso-position` only from
   `Reader::after_present()` after `platform.present` returns; speculative or
   prefetched pages never enter the FIFO.
2. **Single FIFO:** `Presented`, `Status` (finished/unfinished/rereading/resumed),
   `Language`, `Seen` (KOReader), `Seed`, `HideNotes`, `HiddenSections` and `ReadingMark` all serialize through `verso-position`
   so background metadata never clobbers a newer reading position. `Stats`
   uses the same FIFO but is best effort: sent with `Flush`, or on a turn or
   pause 10 minutes after the last, and a failure never blocks close. Consecutive
   `Presented` saves coalesce to the newest without crossing barriers or status
   changes.
3. **Authoritative vs derived:** `books/<id>.json` is authoritative; `home.json`
   and `opened.json` are derived caches serialized under `SUMMARY_WRITE` and
   updated only on fresh open, status change and `Flush`. Adds reselect Home
   from the old summary plus the added books (`Store::add_to_home`), so any
   change that can make a book Home doesn't show a winner must reselect.
4. **Barriers:** close, sleep, relayout and quit send `Flush`, which retries any
   failed save and acknowledges only after durable disk commit.
5. **External cache coherence:** `StoreBackend` tags its cached `BookState` with
   `Store::book_saves` so routine page turns skip FUSE re-reads yet pick up
   external writes (`set_finished`, bulk import, etc.). Every writer of a book
   record holds `Store::lock_books` and bumps the counter before releasing it,
   so a page-turn write can't overwrite an external save.

### Freezing writes for live-data restart

When developer-mode Wi-Fi transfer edits live files under `data/` (`stats/`
included), `Store` sets `live_data_edited`. Choosing **Restart** calls `Store::freeze()`, registering
the data root so `atomic_bytes` and `remove_book` become no-ops during teardown
and Verso exits with `EXIT_RESTART` (87) for the launcher to relaunch cleanly.

---

## 6. Cross-module rules

- **crengine is single-threaded and generational:** only `verso-book` calls
  `crengine-sys`. Every reply carries a monotonic `generation` (preserved across
  orientation rebuilds via `RelayoutState::book_generation`) and request ID so
  stale replies are always dropped.
- **Screens vs crengine pages:** the `verso_cre` interface counts screens.
  With two pages in landscape a screen is two crengine pages (the shim's
  `screen_range` spans both), so every page number, range and search slice
  crossing the FFI is a screen; the Rust side never sees the internal page.
  Only `PageLayout::effective_two_pages` decides whether two pages show.
- **Complete font registration:** every font in the configured font directories
  must register (via `fonts.list` or file open) so crengine's `font_list_hash`
  stays stable across runs; omitting a font invalidates every cached `.cr3`.
- **Prelayout coordination:** always call `prelayout.before_open(&engine)` (kill
  child + `verso_cre_cache_reload()` once a run started its engine) before opening a book.
- **One interface language:** screens take `Store::l10n()` when built and
  never re-sync it; `DrawCx` and `EventCx` carry `App`'s same handle. A
  change (`Action::Language`) is applied only in `App::prepare_rebuild`,
  which rebuilds every screen, as for the interface font. Decimals reach
  Fluent as text from `format::decimal` (Fluent prints a dot).
- **No `Store` self-cycles:** worker clones strip handles to their own services,
  including `catalog_downloads` in `Store::catalog_context`.
- **Sort keys are built once** per index or sort change (`library::sort::Keys`;
  Recently read also when the opened order changes), so comparisons never fold
  text or parse numbers.
- **Immutable annotations:** editing a note or a highlight's style writes a
  new `<rec-id>.json` and atomically swaps `book-<id>.json`; never mutate an
  existing record file in place. A commit re-serializes every loaded record and
  compares it with its file byte for byte, so a new record field must be left
  out at its default (like `kind`, `style`, `color`), and a build that
  doesn't know a field can't save in a book whose records carry it.
- **Launcher owns Kindle UI processes:** Rust never signals `awesome`,
  `JunoStatusBarDriver`, `pillow` or `volumd` directly, and Amazon's UI stays
  paused through sleep: Verso always draws its own sleep screen.
- **One HTTPS stack:** updates, lookup, sync and catalogues use `net.rs`
  (`ureq`, bundled `webpki-roots`, bounded replies). `get_answer` and
  `put_json` (kosync's login headers) never follow redirects: ureq strips
  only `Authorization` on a cross-host redirect. Looked-up text comes from
  someone's book: it never goes into the log, and replies are never stored.
  Optional DeepL API keys are sent only in `Authorization: DeepL-Auth-Key`,
  never echoed by Wi-Fi transfer GETs, and redacted from problem reports.
- **Never edit `third_party/`:** patch library code at build time instead.
