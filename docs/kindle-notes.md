# Kindle Notes

Hardware, firmware and integration facts for running Verso on jailbroken
Kindles. Facts observed on our test device (Kindle Paperwhite 6, 12th gen 2024,
firmware 5.18.5.0.1, kernel `5.15.41-lab126`) are marked **(measured)**;
behaviour on other models is **(to verify)**.

---

## 1. Target ABI, firmware and models

- **Build target:** `armv7-unknown-linux-musleabihf`, static (`+crt-static`),
  `-C target-cpu=cortex-a9` (`.cargo/config.toml` and `crengine-sys`
  `-mcpu=cortex-a9`): no system libc or `ld.so`, so one binary runs on hard-
  and soft-float firmware, and firmware updates that change `/usr/lib` can't
  break it (crengine, its libraries, FBInk and `libc++` are all linked in).
  Cortex-A9 enables NEON/VFPv3-D32 without emitting VFPv4 or hardware integer
  division that i.MX6SLL models (PW4, Basic 3) lack. `scripts/stage.sh` checks
  the ELF.
- **Firmware:** 5.16.3+ (hard-float), plus older models on their last
  soft-float firmware (library scriptlet via Universal Hotfix or KUAL; KPM
  isn't built for them): PW3, Basic 2, Oasis 1 and 2 on 5.16.2.1.1 (PW3 and
  Oasis 2 reported working; the rest emulator-checked only), Voyage on 5.13.6, PW2 and
  Basic 1 on 5.12.2.2. The title bar clock redraws over Verso each
  minute on 5.13.6 (`verso-titlebar` shrinks it below 5.12.4).
- **Tested device (measured):** Paperwhite 6 (*Sangria*, platform *Bellatrix4*,
  MediaTek MT8113, ~957 MB RAM / ~620 MB free with Kindle UI, 1272×1696 @ 300
  dpi Y8, `hwtcon_v2`, white+warm 0..=24). Two cores, `ondemand` governor at
  600 MHz–2 GHz; a page turn's burst mostly runs at 600–1000 MHz, so timings
  swing between sessions: compare builds in one session.
- **Model table ([kindle_profiles.rs](../crates/verso/src/platform/kindle_profiles.rs)):**
  21 models keyed by `FBInkState.device_id` with lights, ranges, page buttons and
  EPDC (`Imx` up to 2019, `Mtk` 2021+). Untested or unknown models run with a
  one-time notice (unknown IDs probe `flIntensity` / `currentAmberLevel`).
  Unsupported framebuffers or missing touchscreens draw a centred FBInk message
  and exit **`88`** (`EXIT_UNSUPPORTED`); the launcher saves a problem report,
  waits 8 s and restores Amazon's UI.

---

## 2. Display and FBInk

- Verso opens `/dev/fb0` through FBInk, writes directly into `fbink_get_fb_pointer`
  and submits dirty rects with `fbink_refresh(fd, y, x, w, h, &cfg)`. Pixel
  formats: 8-bit (`Y8`, honouring `inverted_grayscale`) and 32-bit (RGBA/BGRA);
  on Colorsoft, `Writer` swizzles R↔B without reading `/dev/fb0`.
- **Trust FBInk's viewport, not marketing specs:** PW6 specs list 1264×1680, the
  real visible framebuffer is **1272×1696** (stride 1272, virtual height 3392)
  **(measured)**. Init FBInk with `no_viewport = true` and
  subtract `view_vert_offset` from `view_vert_origin`: FBInk otherwise bakes
  bitmap-row centering into `view_vert_origin` (`+4` px on 1448 px panels, `+8`
  on 1648/1680/2480 px), pushing full refreshes past `yres` (MTK returns `EBADF`).
- **MediaTek `hwtcon_v2` (measured):** `is_mtk = 1`, `canRotate = 0` (software
  rotation), `hasEclipseWfm = 1`, `canHWInvert = 1`.
- **MTK can animate a refresh in hardware:** FBInk `is_animated` with
  `fbink_mtk_set_swipe_data` (up to 60 steps; Amazon's reader uses 12). See
  `third_party/FBInk/fbink.h`. FBInk forces AUTO + partial on animated
  refreshes, so in driver night mode Verso sends the swipe itself as KOReader
  does (GLKW16, full, `MTK_EPDC_FLAG_ENABLE_SWIPE`). The PW6 accepts both
  but never animates them **(measured)**; another model animates the GLKW16
  one **(reports)**.
- **Upright `rotate` differs by model (reports):** 0 on Oasis 3, Colorsoft, PW6;
  3 on PW3, PW4, PW5, Voyage, Basic 3, Basic 5, Scribe 2. Amazon's UI turns it
  with the Kindle and can leave it turned at launch (Oasis 3 held upside down;
  PW5 left in landscape), so Verso sets the model's `Profile::upright` at launch
  and hands the found value back at exit. A model without one takes the launch
  value as upright. A wake restores the session's value.
- **Waveforms:** monochrome uses `DU` (`Fast`), `GL16` (MTK) / non-flashing
  `GC16` (i.MX; `GL16` is from-white-only) (`Ui`), `REAGL` (`Page`; i.MX sends
  it as a full update, no visible flash); colour `GLRC16`/`GCC16` with
  `CFA_DEFAULT` **(to verify)**. Full flashes take ~200–400 ms **(measured)**.
- **Dark waveforms need driver night mode on MT8110** (kernel `4.9.77`): in day
  mode `GLKW16`/`GCK16` settle on a white screen, while
  `GRAYSCALE_8BIT_INVERTED` works (Basic 5 and PW5 tester reports). 8-bit mono
  MTK therefore uses driver night; on the PW6 Amazon's dark mode is that same
  flag (`2`, day `1`), and Verso's switches, exit, sleep/wake and crash restores
  work **(measured)**. Colorsoft and Oasis 3 stay on `Eclipse` (software flip)
  **(to verify)**. Pictures send partial `GCK16`, which the PW6 accepts
  **(measured)**; flashing only changed pixels, Colorsoft `GLRCK16`/`GCCK16` and
  ghosting are **(to verify)**.

---

## 3. Input (evdev)

- Scans `/dev/input/event*` (`O_NONBLOCK | O_CLOEXEC`) for `ABS_MT_POSITION_X/Y`
  (PW6: `/dev/input/event1` `pt_mt`, raw `0..1271 × 0..1695`, no axis swap or
  mirroring **(measured)**).
- **MT Protocol B (measured):** `ABS_MT_SLOT`, `ABS_MT_TRACKING_ID` (`-1` on
  lift), `ABS_MT_POSITION_X/Y`, `SYN_REPORT`, `SYN_DROPPED`; PW6 emits no
  `BTN_TOUCH` or single-touch `ABS_X/Y`. A Basic 3 (fw 5.18.1.1.1, `cyttsp5_mt`)
  has no `ABS_MT_SLOT` and lifts with `BTN_TOUCH = 0`, per KOReader **(to
  verify)**; the same driver on the Oasis 3 has slots. Rules:
  `platform/touch.rs`.
- **Exclusive grab (`EVIOCGRAB`):** stops Amazon's paused UI queueing taps; the
  kernel releases it on crash. Re-grabbing a held fd returns **`EBUSY`**
  **(measured)**, so `TouchInput` tracks grab state. Sleep keeps it.
- **Coordinate resync (measured):** evdev suppresses unchanged axes even across
  `EVIOCGRAB`, so on startup, wake and `SYN_DROPPED` `reset_contacts()` queries
  `EVIOCGMTSLOTS` and `EVIOCGABS(ABS_MT_SLOT)` (kernel 3.0.35 lacks `EVIOCGMTSLOTS`:
  a slot then reports no touch until both axes are known).
- **Page-turn buttons:** probed only on profiles with `page_buttons` (or unknown
  models). `KEY_PAGEUP` (104) / `KEY_F23` (193) → previous and `KEY_PAGEDOWN`
  (109) / `KEY_YEN` (124) → next, swapped in landscape. Oasis models are the
  other way round: the top button sends 104 and goes forward (fw 5.18.2.1.1);
  upside down and counter-clockwise reverse portrait and landscape, all but
  portrait **(to verify)**. A device that also exposes `KEY_POWER` (116) is
  **never grabbed**, so `powerd` keeps the power button.
- **Voyage page-press buttons (report, #42):** they send keys only while
  `com.lab126.deviced`'s `fsrkeypadEnable`, `fsrkeypadPrevEnable` and
  `fsrkeypadNextEnable` are 1; outside Amazon's reader the back ones are off.
  The launcher turns them on and restores them at exit, as KOReader does. On
  one Voyage (5.13.6) they didn't read as 0 or 1 (cause unknown): it then
  turns them on when `/proc/bus/input/devices` lists `fsr_keypad` and
  leaves them on.
- **Motion sensor (Oasis 3 report):** `bma2x2` is silent (sysfs `enable` 0; wrong
  evdev range), but its sysfs `value` reads live x y z (1 g ≈ 1024).
  `bma_interrupt` sends `ABS_PRESSURE` 15–22 (15 + orientation, bit 2 face down),
  one event per turn, while Amazon's UI is paused. 15 Portrait, 17 Landscape,
  16 upside down, 18 counter-clockwise is inferred, as are the x/y signs, the
  code after a wake, and the Oasis 1 and 2 **(to verify)**. Scribe 2: `bma4xy_acc`
  (`acc_value`) and `bma4xy_feature`, same codes per KOReader **(to verify)**; its
  pens report `ABS_PRESSURE` too, so match by name.
- **Remotes** (rules in `platform/remote.rs`): the Kindle Click's virtual
  `kindle-input-pt` is absent on PW6 fw 5.18.5.0.1 **(measured)**, present on
  Basic 5 fw 5.20.1. Remotes are never grabbed; on PW6 Xorg doesn't open them
  **(measured)**, though HID Passthrough's udev rule may **(to verify)**. They
  come and go under any `eventN` (inotify on `/dev/input` sees udev add them);
  uinput is `/dev/input/uinput` on PW6 **(measured)**.

---

## 4. Launcher and Amazon UI coexistence

[verso.sh](../dist/kindle/verso/verso.sh) pauses Amazon's framework (`awesome`, `pillow`, the status bar) and
stops its background upstart jobs, but leaves `cvm` and `KPPMainApp` running:

- **Self-copy and lock:** copies itself to `/tmp/verso-launcher-$$.sh` and
  `exec`s it so overwriting `/mnt/us/verso/verso.sh` (FUSE) during a deploy or
  update can't break teardown. An atomic `/tmp` hard-link lock; refuses to start
  if Verso or KOReader (`reader.lua`) is running or `powerd state != active`.
- **Pause order** (flags set *before* acting so `trap restore EXIT` always undoes
  them): save the visible screen of `/dev/fb0` (`stride × yres`, even when
  the virtual buffer is taller) to `/tmp/verso-fb.dump`, only if `/tmp` (a 32
  MiB tmpfs on older Kindles, 64 MiB on newer) keeps 16 MiB free; disable
  `pillow` (`disableEnablePillow disable`);
  below firmware 5.12.4 shrink the title bar to 1 px (`bin/verso-titlebar`, run
  from a `/tmp` copy; the real height is noted in `/tmp/verso-title-bar-height`,
  so a bar left under 10 px by a killed launch isn't taken as it): its clock is an X window `cvm` draws every minute, paused
  `awesome` or not, and `awesome` must still run to apply the resize (KOReader
  skips 5.12.4+: UI lockups on exit); then `SIGSTOP` `awesome`; stop the
  `statusbar` job (`stop -n`, marker `/tmp/verso-statusbar-stopped` written first), or
  `SIGSTOP` `JunoStatusBarDriver` where the job doesn't exist (a separate `com.lab126.gtkstatusbar` X window on PW6
  **(measured)**; `/proc/comm` truncates it to `JunoStatusBarDr`) and `volumd`
  (keeps `/mnt/us` mounted if USB is plugged in). A background stopper then waits for
  `/tmp/verso-started` (30 s cap) and `stop -n`s each *running* job of the
  `SERVICES` allowlist (KFX, `webreader`, store helpers, metrics, `phd`, audio,
  `stackdumpd`; about 124 MB RSS on the PW6) that has a `/etc/upstart/<job>.conf`,
  noting each name in `/tmp/verso-services-stopped` before stopping it (it runs
  no `rm`/`mv`/`sync`). Never stopped, with reasons in the launcher's
  comment: `juno-acs-helper` (its start fires `clickstream_logging`),
  `otav3`/`otaupd` (starting them could bring an update that removes the
  jailbreak) and `contentpackd` (fonts). `stored` is stopped unless Settings →
  Advanced turns it off (an explicit `false` in `settings.json`): its `respawn_script` reboots on the 6th start in a row that lived
  under 10 s, so it is stopped only if `/tmp/stored_begin_time` is 10 s old.
  **(measured, PW2 5.12.2.2 emulator)** upstart 0.6.6 has `start -n`/`stop -n`;
  5.12 lacks `statusbar`, `minerva*`, `playermgr*`, `progressivedownloads`,
  `whisperstore`, `acedropboxd`, `battstressd`, `ttsorchestrator` and
  `perfd`, so firmware differs and each job is checked.
- **Restore order** (ignores signals): put back the framebuffer grayscale flag
  and rotation a crashed Verso left (`/tmp/verso-fb-grayscale`,
  `/tmp/verso-fb-rotate`), `SIGCONT` `JunoStatusBarDriver` and
  `awesome`, restore `/tmp/verso-fb.dump`, re-enable `pillow`, start
  `app://com.lab126.booklet.home`, `start -n statusbar` (after `awesome`, so Home never waits for it), restore the title bar (a failed restore keeps the note for the next launch), clear stray
  `preventScreenSaver`, port-80 or calibre UDP firewall markers, restore Wi-Fi, `start -n` each
  allowlisted name in `/tmp/verso-services-stopped` (a marker left by a killed
  launcher is used the same way), finish log writes, **then
  `SIGCONT volumd` last** (a pending USB plug may unmount `/mnt/us` at once).
- **Sleep screen:** Verso draws its own and `awesome` stays paused: resuming it
  for Amazon's screensaver (until 0.1.0-beta.16) flashed Amazon's UI, and Home
  (`KPPMainApp`, never paused) redrew over Verso 0.3–0.5 s after the wake frame
  **(measured)**. Amazon's screensaver is a module of `blanket`, its own
  process, which repainted its sleep screen (a book cover) over Verso's at
  hibernation (Oasis 3 report); the launcher unloads the module
  (`com.lab126.blanket unload screensaver`, or `ad_screensaver` with Special
  Offers) while Verso runs, with a `/tmp` marker so a later launch loads it back.
- **Passcode (measured, PW6 5.18.5):** with a device passcode, a wake sends
  `goingToPasswdDlg` and `outOfScreenSaver` only after the PIN is entered in
  Amazon's dialog, which can't show while `awesome` is paused, `pillow` is
  off and touch is grabbed (a wake looked frozen). Verso notes the open book in
  `/tmp/verso-reopen` and exits `89`; the launcher undoes the framebuffer
  changes, resumes `awesome` (a stopped `statusbar` job stays stopped until restore), enables `pillow` (no Home, no screen
  dump), waits for `outOfScreenSaver`, pauses again and restarts Verso.
  `lipc-wait-event <source> <name>` prints only the event's arguments and
  exits `0` on the event, `255` on a `-s` timeout.
- **Exit codes:** `0` normal, `85` install staged update, `86` go back to
  `update/previous/`, `87` restart without saving (protocol 2, after developer
  live-data edits), `88` unsupported hardware, `89` passcode (protocol 4).
  Updates journal with empty renamed files plus `sync` and a 120 s trial
  waiting for `/tmp/verso-started`; a crash, hang or two interrupted starts
  roll back. Non-zero/signal/panic exits write a crash report via
  `tools/report.sh`.
- **`documents/` `fscrypt` boundary (measured):** on MTP Kindles
  `/mnt/us/documents` is `fscrypt`-encrypted and `/mnt/us/verso` is not, so a
  cross-directory `rename(2)` fails with `EPERM` (kernel 4.9) or falls back
  non-atomically via `EXDEV` (5.15); `verso.sh` and `deploy.sh` copy to a hidden
  `.tmp` inside `documents/` and rename there.
- **Direct library scriptlet (`documents/Verso.sh`, measured):** `SH_Integration`
  scans only the first 6 lines (`# Name:`, `# Author:`, `# DontUseFBInk`,
  `# Icon: data:image/…` base64) and unloads via `kill -9` on pause, so
  `Verso.sh` detaches, exits `0` and `exec`s `verso.sh` after
  `sh_integration_launcher` and `activeApp` clear (details in its comments).
- **KPM `.kpkg` (5.19.4+):** KUAL is broken there and `.sh` indexing can be
  unreliable, so releases ship `verso-<version>.kpkg` (manifest v2, `kindlehf`;
  `launch.sh` shares the `SH_Integration` handoff; the hooks refuse while Verso
  runs, install stages `.<name>.kpm-tmp` dotfiles so renames stay inside
  `documents/`'s encryption policy, uninstall keeps `verso/data/`, `ssh/`,
  `sleep/` and `reports/`). `kpm install` takes a package ID or a `file://`
  path, never an `https://` URL, so releases also ship `kpm.json`, a
  repository whose relative artifact URL resolves beside it on the mirror.
  Search-bar `;` commands pass through Amazon's `scriptExecutor`, which
  (reported, not measured) silently refuses arguments outside
  `[A-Za-z0-9/_ -]`, so `add-repo <url>` and `file://` installs need kTerm
  (`;kpm install kterm`) or SSH.

---

## 5. Power, frontlight, battery and USB

- **Power events:** a child `lipc-wait-event -m com.lab126.powerd` streams the
  sleep, wake, charging and battery events (suspend stages are only logged, as
  is every event from `goingToScreenSaver` until 30 s after
  `outOfScreenSaver`); a second listener takes `com.lab126.hal` USB events.
  `lipc-send-event` can't fake powerd's events (powerd owns the name), so a
  battery check needs a real 1% change; a sleep often gives one, re-read on wake.
- **Software power button (measured, PW6):** `lipc-set-prop com.lab126.powerd
  powerButton 1` sleeps or wakes as the button does, with the same events; the
  Sleep tile uses it.
- **Late wake banner cleanup:** every wake schedules a forced `Ui` rewrite of
  the panel's bottom 10% after **1.5 s** to clear Amazon's post-hibernation
  banner. A short wake is verified **(measured)**; overnight hibernation is
  **(to verify)**.
- **Frontlight:** through `lipc` (`flIntensity`, `currentAmberLevel`, 0..=24
  **(measured)**), not sysfs, so Verso doesn't fight `powerd`. The base PW6
  has no auto-brightness: `flAuto` reads 0 and a set to 1 reverts
  **(measured)**.
- **Light sensor:** the `verso-frontlight` thread probes `alsLux` after the
  light reading; any integer (0 included) means a sensor. The base PW6 has
  none **(measured)**. The PW6 SE has one, reading lux: 5 at night, 37–262
  under lamps, 52,760 in very bright light (testers' logs). With `flAuto` at
  0 the reading freezes **(measured)**. So Verso's Auto sets `flAuto` to 1 and
  follows `flIntensity`. The launcher sets it to 0 at launch and back to its
  launch state on exit. powerd moves the light while Verso runs **(measured)**
  around a level of its own: the same from 19 to 63 lux, lower at 2 lux, 0
  from about 13,000. A level written with `flAuto` at 0 doesn't change that
  level **(measured)**; whether one written at 1 does is **(to verify)**.
- **Keep-awake gotcha (measured):** `preventScreenSaver=1` (update downloads,
  guarded by `update/awake`, and `scripts/kindle-awake.sh on`) makes `powerd`
  ignore the power button. Wi-Fi drops while the Kindle is suspended, so SSH
  can't wake it after a sleep test: the user presses the button. Wi-Fi
  transfer calls `touchScreenSaverTimeout 1` every 60 s instead, keeping the
  power button and magnetic cover working.
- **Battery and USB (measured):** reads `/sys/class/power_supply/` (<1 ms vs
  ~29 ms per `lipc-get-prop`): the first `Battery` supply for capacity and
  charging, the first `Mains`/`USB`/`USB_DCP`/`USB_CDP` supply for cable
  presence; `Wireless` and `USB_WET` are ignored. `USB_DCP` (wall charger) never
  triggers the computer prompt; `Mains` may be either (on an Oasis 3 wall
  charger powerd's `usb` is true too). If `/lib/udev/bin/notifyusb` sends
  `usbConfigured` (a host configured the gadget), only that makes `Mains`,
  `USB` or `USB_CDP` a computer (the Voyage's `USB_CDP` charger reads online
  on battery); on MTP firmware (PW6) it needs the stopped `volumd`, so powerd's
  `usb` decides, asked after cable events and wake. Battery `status` turns
  `Charging` ~0.2 s *after* powerd's `charging` and unplugging reads `Mains`
  online for 0.1–0.2 s, so reads repeat after each cable event.

---

## 6. Wi-Fi, firewall, mDNS, SSH and diagnostics

- **Wi-Fi:** enables `com.lab126.cmd wirelessEnable` *before*
  `com.lab126.wifid enable` (reversed when disabling), then polls `wifid` up to
  2 s because it applies asynchronously. From airplane mode an address takes
  5–9 s and the default route can follow it, so a request in between gets
  "network unreachable" (one network). After a wake on a PW6, the route
  followed the address by more than 3 s. `wlan0`'s IP is read via
  `getifaddrs` so gateway-less networks work. After wake Wi-Fi takes ~50–60 s to reconnect.
  `wifid enable 0` alone doesn't stay off while `wirelessEnable` is 1 (back on
  within 1 s), and `wirelessEnable 1` alone sets `wifid enable` back to 1
  **(all measured)**.
- **Bluetooth:** `com.lab126.btfd`: `BTstate` 0 off / 1 on, `BTenable` `1:1` /
  `0:1` **(measured, PW6)**. `btfd` queues switches in order and reconnects
  remembered devices itself; off just after on took ~20 s with `BTstate` still
  1. Airplane mode (our Wi-Fi off) takes Bluetooth down ~0.9 s later; a
  `BTenable 1:1` sent before it reads 0 is lost, sent after it's back in
  1–2.5 s with Wi-Fi staying off, also through a short sleep. Cost with
  nothing paired is within the noise.
- **Firewall:** the Kindle drops inbound TCP/UDP by default. Verso adds/removes
  `iptables` `INPUT`/`OUTPUT` `conntrack` rules for port 2222 (SSH) and port 80
  (Wi-Fi transfer; `verso.sh` cleans up via `/tmp/verso-transfer-firewall` after
  a crash), inbound UDP 8134 during calibre discovery (calibre's reply to the
  broadcast `hello`, like KOReader; marker `/tmp/verso-calibre-firewall`), and `verso-mdns` manages UDP 5353 on `wlan0`. Older kernels lack
  `conntrack` (`-m state` instead) and older `iptables` lacks `-C` (exit 2);
  `verso_mdns::iptables` falls back for both.
- **`/mnt/us` is FUSE (`fsp`) over the ext4 `/mnt/base-us`:** other apps
  (KOReader's `home_dir`) may name a folder through either; respell with
  `platform::storage::on_storage` before comparing paths.
- **Never rename a file over a running binary in `/mnt/us`:** the process crashes
  on its next page-in (Dropbear re-execs its file per connection, so SSH dies).
  Move the old file aside first (`deploy.sh` does).
- **Dropbear keys workaround (measured):** `/mnt/us` (FUSE `0777`), `/tmp` and
  `/tmp/root` all fail Dropbear's strict ancestor permission check, so Verso
  copies `verso/ssh/authorized_keys` into a `0700` `/tmp/verso-ssh` and runs
  upstream Dropbear detached with `-F -D .`, sharing `/tmp/dropbear_koreader.pid`
  on port 2222 so Verso and KOReader can stop each other's server.
- **Diagnostics:** [collect-diagnostics.sh](../scripts/collect-diagnostics.sh)
  is POSIX `sh`, bounds queries to 3 s, works without Verso installed, and with
  `--identity` takes only the non-PII model code and firmware string, never full
  serials. Fatal-signal crashes add filtered `dmesg` lines (`verso.sh`) and a raw
  backtrace for `addr2line` (`logging.rs`).
