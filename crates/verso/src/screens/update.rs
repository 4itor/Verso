//! The update screens: the sheet that offers an
//! update (Home's notice and Settings open it), the screen that downloads
//! it and restarts Verso to install it, the question before going back to
//! the previous version, the sheet that says why the launcher went back,
//! and "What's new" after an update.
use std::borrow::Cow;
use std::sync::Arc;

use verso_update::Version;
use verso_update::check::Offer;
use verso_update::launcher::{EXIT_GO_BACK, EXIT_INSTALL, Reason, Rollback};

use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::platform::Waker;
use crate::screens::format;
use crate::screens::paged_text::PagedText;
use crate::screens::{Action, EventCx, Screen, release_notes};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK2, LINE, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, Sheet, TopBar};
use crate::update::download::{DownloadError, Step};
use crate::update::whats_new::{self, WhatsNew};
use crate::update::{self, DownloadState, FileOffer, Job, Status, Updates};

/// A sheet at the bottom in portrait, or at the right in landscape, where a
/// bottom sheet tall enough for its text would cover nearly everything.
pub(crate) fn sheet(title: impl Into<String>, height: i32, screen: Rect, t: &Theme) -> Sheet {
    if screen.w > screen.h {
        Sheet::side(title, screen.w * 11 / 20, true, screen, t)
    } else {
        Sheet::open(title, height.min(screen.h - t.top_bar), screen, t)
    }
}

/// `2026-12-01` → `1 December 2026`; anything else as it is.
pub fn release_date(date: &str, l10n: L10n) -> String {
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i32>().ok());
    match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten()) {
        (Some(year), Some(month @ 1..=12), Some(day @ 1..=31)) => {
            let m = format::date_month(month as u8, l10n);
            l10n.fmt("date-release", &[("day", day.into()), ("month", (&*m).into()), ("year", year.into())])
        }
        _ => date.to_owned(),
    }
}

/// What the person chose on the offer sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfferEvent {
    Close,
    Update,
    Later,
    Skip,
}

/// "Verso 0.3.0": the download size and date, what's new, and Update /
/// Later / Skip this version. The notes (`release_notes`) fill the room
/// between the date and the buttons; longer ones turn in pages with a pager
/// above the buttons, or by swiping. Portrait gets a bottom sheet of a fixed
/// height, or the tallest one for notes that need pages; landscape a side
/// sheet.
pub struct OfferSheet {
    sheet: Sheet,
    screen: Rect,
    pub offer: Offer,
    meta: Rect,
    notes: PagedText,
    /// The file offer the update is from, if it is not a download: what
    /// Update installs, whatever a rescan finds meanwhile.
    pub(crate) file: Option<Arc<FileOffer>>,
    /// Under the notes, a line each: the parts a file also installs, and why
    /// Update is off (a part file to copy, or no launcher that installs).
    foot: String,
    /// The height `foot` needs at the sheet's width, once measured.
    foot_h: i32,
    update: Button,
    later: Button,
    skip: Button,
}

impl OfferSheet {
    /// `file`: the file offer this update comes from, if it does.
    pub fn new(t: &Theme, screen: Rect, offer: Offer, file: Option<Arc<FileOffer>>, l10n: L10n) -> Self {
        let (mut foot, mut can_update) = (Vec::new(), true);
        if let Some(found) = file.as_ref().map(|f| &f.found) {
            let names: Vec<&str> = found
                .parts
                .iter()
                .map(|p| {
                    let c = found.update.iter().flat_map(|u| &u.manifest.components).find(|c| c.id == p.id);
                    c.map(|c| c.name.as_str()).filter(|n| !n.is_empty()).unwrap_or(&p.id)
                })
                .collect();
            if !names.is_empty() {
                foot.push(l10n.fmt("update-file-parts", &[("names", names.join(", ").into())]));
            }
            if !found.missing.is_empty() {
                let files: Vec<&str> = found.missing.iter().map(|m| m.name.as_str()).collect();
                foot.push(l10n.fmt("update-file-blocked", &[("files", files.join(", ").into())]));
                can_update = false;
            }
        }
        if !update::can_install() {
            foot.push(l10n.t("update-blocked").into_owned());
            can_update = false;
        }
        let mut update = Button::new(l10n.t("update-action"), ButtonKind::Primary);
        update.enabled = can_update;
        let mut this = Self {
            sheet: sheet(format!("Verso {}", offer.version), t.mm(100.0), screen, t),
            screen,
            notes: release_notes::paged(&offer.notes, Rect::default(), t, l10n),
            offer,
            meta: Rect::default(),
            file,
            foot: foot.join("\n"),
            foot_h: t.mm(7.0),
            update,
            later: Button::new(l10n.t("update-later"), ButtonKind::Secondary),
            skip: Button::new(l10n.t("update-skip"), ButtonKind::Secondary),
        };
        this.place(t);
        this
    }

    /// The job Update runs: the sheet's own file offer, or the download of its version.
    pub fn job(&self) -> Job {
        match &self.file {
            Some(file) => Job::UpdateFromFiles(file.clone()),
            None => Job::Update(self.offer.version.clone()),
        }
    }

    /// Lays the sheet out at its size: the buttons along its bottom, the
    /// notes above them.
    fn place(&mut self, t: &Theme) {
        let c = self.sheet.content(t);
        let bottom = c.bottom() - t.margin - t.button_h;
        let w = (c.w - t.mm(3.0)) / 2;
        self.later.place(Rect::new(c.x, bottom, w, t.button_h), t);
        self.skip.place(Rect::new(c.right() - w, bottom, w, t.button_h), t);
        self.update.place(Rect::new(c.x, bottom - t.mm(3.0) - t.button_h, c.w, t.button_h), t);
        // Room for two lines: the meta line splits on 800x600.
        self.meta = Rect { h: t.mm(7.0), ..c };
        let notes_top = c.y + t.mm(6.0) + t.mm(12.0);
        let notes_bottom =
            if self.foot.is_empty() { self.update.rect().y - t.mm(4.0) } else { self.foot_rect(t).y - t.mm(3.0) };
        self.notes.place(Rect::new(c.x, notes_top, c.w, (notes_bottom - notes_top).max(1)), t);
    }

    /// Lays the notes out. Notes that need pages get the tallest bottom
    /// sheet, for fewer of them; one page, a sheet just tall enough.
    fn lay_out(&mut self, text: &mut crate::gfx::TextRenderer, t: &Theme) {
        if self.notes.laid_out() {
            return;
        }
        let foot_h = text.measure(&self.foot, t.small, Some(self.meta.w as f32)).1.ceil() as i32;
        if !self.foot.is_empty() && foot_h.max(t.mm(7.0)) != self.foot_h {
            self.foot_h = foot_h.max(t.mm(7.0));
            self.place(t);
        }
        self.notes.lay_out(text);
        if let Some(height) = fitted_height(&self.sheet, &self.notes, self.screen) {
            self.sheet = sheet(self.sheet.title.clone(), height, self.screen, t);
            self.place(t);
            self.notes.lay_out(text);
        }
    }

    /// One line, or two split at the dot where one doesn't fit (800x600).
    fn meta_line(&self, text: &mut crate::gfx::TextRenderer, t: &Theme, l10n: L10n) -> String {
        let date = release_date(&self.offer.released, l10n);
        let (one, two, first) = if self.file.is_some() {
            ("update-meta-file-line", "update-meta-file-two-lines", ("device", crate::platform::device_name().into()))
        } else {
            let size = format::file_size(self.offer.download, l10n);
            ("update-meta-line", "update-meta-two-lines", ("size", size.into()))
        };
        let args = [first, ("date", date.into())];
        let line = l10n.fmt(one, &args);
        if text.width(&line, t.small) <= self.meta.w as f32 { line } else { l10n.fmt(two, &args) }
    }

    /// The lines under the notes: the parts a file installs, and where Update is off, why.
    fn foot_rect(&self, t: &Theme) -> Rect {
        let m = self.meta;
        Rect::new(m.x, self.update.rect().y - self.foot_h - t.mm(2.0), m.w, self.foot_h)
    }

    pub fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.lay_out(cx.text, t);
        self.sheet.draw(cx);
        let meta = self.meta_line(cx.text, t, cx.l10n);
        cx.paragraph(&meta, t.small.gray(INK2), self.meta, HAlign::Left);
        let notes = self.notes.body();
        cx.section_label(&cx.l10n.t("update-whats-new"), Rect::new(notes.x, notes.y - t.mm(8.0), notes.w, t.mm(8.0)));
        self.notes.draw(cx);
        if !self.foot.is_empty() {
            cx.paragraph(&self.foot, t.small.gray(INK2), self.foot_rect(t), HAlign::Left);
        }
        self.update.draw(cx);
        self.later.draw(cx);
        self.skip.draw(cx);
    }

    pub fn visual_state(&self) -> ([bool; 4], (usize, usize, bool, bool, bool)) {
        let buttons =
            [self.sheet.is_pressed(), self.update.is_pressed(), self.later.is_pressed(), self.skip.is_pressed()];
        (buttons, self.notes.visual_state())
    }

    pub fn on_gesture(&mut self, g: &Gesture) -> Option<OfferEvent> {
        if self.sheet.on_gesture(g) {
            Some(OfferEvent::Close)
        } else if self.update.on_gesture(g) {
            Some(OfferEvent::Update)
        } else if self.later.on_gesture(g) {
            Some(OfferEvent::Later)
        } else if self.skip.on_gesture(g) {
            Some(OfferEvent::Skip)
        } else {
            self.notes.on_gesture(g);
            None
        }
    }

    pub fn on_key(&mut self, key: crate::platform::KeyAction) -> bool {
        self.notes.on_key(key)
    }

    /// Carries out Later or Skip.
    pub fn apply(&self, event: &OfferEvent, updates: &Updates) {
        match event {
            OfferEvent::Later => updates.postpone(&self.offer.version),
            OfferEvent::Skip => updates.skip(&self.offer.version),
            OfferEvent::Close | OfferEvent::Update => {}
        }
    }
}

/// The bottom sheet's height once its notes are laid out, when it should
/// change: the whole screen for notes in pages, or less for one page so the
/// refreshed area stays tight. None in landscape (a full-height side sheet)
/// or when the height is already right.
fn fitted_height(sheet: &Sheet, notes: &PagedText, screen: Rect) -> Option<i32> {
    if screen.w > screen.h {
        return None;
    }
    let height = match notes.one_page_height() {
        Some(needed) => sheet.rect().h - (notes.body().h - needed).max(0),
        None if notes.pager.pages > 1 => screen.h,
        None => return None,
    };
    (height != sheet.rect().h).then_some(height)
}

/// Downloads the update (or stages a module install or removal), then
/// shows "Updating…" and exits for the launcher to install it. Cancel stops
/// the download; a failure says why and offers to try again where that helps.
pub struct UpdateScreen {
    top: TopBar,
    updates: Arc<Updates>,
    waker: Waker,
    job: Job,
    status: Status,
    l10n: L10n,
    /// The download was started (it waits while a check runs).
    started: bool,
    battery: Option<crate::platform::Battery>,
    cancel: Button,
    retry: Button,
    close: Button,
    body: Rect,
    /// Exit for the launcher, or close, once this frame is on screen.
    finish: Option<Action>,
    /// The install exit was refused (a save failed): Try again asks once more.
    refused: bool,
}

impl UpdateScreen {
    pub fn new(t: &Theme, screen: Rect, updates: Arc<Updates>, waker: Waker, job: Job, cx: &EventCx) -> Self {
        let l10n = cx.l10n;
        let mut top = TopBar::new(
            if job.update_version().is_some() { l10n.t("update-title") } else { l10n.t("downloads-title") },
            false,
        );
        top.place(screen, t);
        let c = screen.split_top(t.top_bar).1.inset(t.margin);
        let w = c.w.min(t.mm(110.0));
        let body = Rect::new(c.x + (c.w - w) / 2, c.y + t.mm(8.0), w, c.h - t.mm(8.0));
        let bottom = c.bottom() - t.button_h;
        let mut cancel = Button::new(l10n.t("common-cancel"), ButtonKind::Secondary);
        cancel.place(Rect::new(body.x, bottom, body.w, t.button_h), t);
        let mut close = Button::new(l10n.t("common-close"), ButtonKind::Secondary);
        close.place(Rect::new(body.x, bottom, body.w, t.button_h), t);
        let mut retry = Button::new(l10n.t("common-try-again"), ButtonKind::Primary);
        retry.place(Rect::new(body.x, bottom - t.mm(3.0) - t.button_h, body.w, t.button_h), t);
        let status = updates.status();
        let mut this = Self {
            top,
            updates,
            waker,
            job,
            status,
            l10n,
            started: false,
            battery: cx.battery,
            cancel,
            retry,
            close,
            body,
            finish: None,
            refused: false,
        };
        this.start();
        this
    }

    /// Starts (or restarts) the download; waits if a check is running.
    fn start(&mut self) {
        self.started = self.updates.start(self.job.clone(), self.battery, &self.waker);
        self.status = self.updates.status();
    }

    fn failure(&self) -> Option<&DownloadError> {
        match &self.status.download {
            Some(DownloadState::Failed(e)) if self.started => Some(e),
            _ => None,
        }
    }

    fn working(&self) -> bool {
        !self.started || matches!(self.status.download, Some(DownloadState::Working(_)))
    }

    /// The heading, the line under it and how far along (0–1000), if known.
    fn progress(&self) -> (String, String, Option<u64>) {
        let l10n = self.l10n;
        let heading = match &self.job {
            Job::Update(_) | Job::UpdateFromFiles(_) => {
                self.job.update_version().map_or_else(String::new, |version| format!("Verso {version}"))
            }
            Job::InstallModule(id) => l10n.fmt("update-installing-module", &[("name", self.module_name(id).into())]),
            Job::InstallModuleFromFile(file) => {
                l10n.fmt("update-installing-module", &[("name", self.module_name(&file.part.id).into())])
            }
            Job::RemoveModule(id) => l10n.fmt("update-removing-module", &[("name", self.module_name(id).into())]),
        };
        if !self.started {
            return (heading, l10n.t("update-waiting-check").into_owned(), None);
        }
        if self.status.cancelling {
            return (heading, l10n.t("common-cancelling").into_owned(), None);
        }
        if self.refused {
            return (l10n.t("update-refused-title").into_owned(), l10n.t("update-refused-body").into_owned(), None);
        }
        match &self.status.download {
            Some(DownloadState::Working(Step::Preparing)) | None => {
                (heading, l10n.t("update-preparing").into_owned(), Some(0))
            }
            Some(DownloadState::Working(Step::Downloading { done, total })) => (
                heading,
                l10n.fmt(
                    "update-downloading-progress",
                    &[("done", megabytes_done(*done, l10n).into()), ("total", format::file_size(*total, l10n).into())],
                ),
                Some(done * 1000 / (*total).max(1)),
            ),
            Some(DownloadState::Working(Step::Unpacking { .. } | Step::Finishing)) => {
                (heading, l10n.t("update-checking-files").into_owned(), Some(1000))
            }
            Some(DownloadState::Ready(_)) => {
                let heading = if self.job.update_version().is_some() {
                    l10n.t("update-updating")
                } else {
                    l10n.t("update-restarting")
                };
                (heading.into_owned(), l10n.t("update-restarts-soon").into_owned(), None)
            }
            Some(DownloadState::Failed(e)) => {
                (format::download_error_title(e, l10n).into_owned(), format::download_error_plain(e, l10n), None)
            }
        }
    }

    /// A module's description from the list Downloads shows, else its id.
    fn module_name(&self, id: &str) -> String {
        let modules = self.updates.modules();
        let module = modules.iter().find(|(m, _)| m.id == id);
        module.map(|(m, _)| m.description.as_str()).filter(|d| !d.is_empty()).unwrap_or(id).to_owned()
    }

    fn sync_buttons(&mut self) {
        self.cancel.enabled = !self.status.cancelling;
        // A newer release came out: Try again gets that one.
        if let Some(DownloadError::ReleaseChanged(newer)) = self.failure() {
            self.retry.label = self.l10n.fmt("update-to-version", &[("version", newer.to_string().into())]);
        } else {
            self.retry.label = self.l10n.t("common-try-again").into_owned();
        }
    }

    fn refresh(&mut self) {
        self.status = self.updates.status();
        if !self.started && !self.updates.checking() {
            self.start();
        }
        self.sync_buttons();
        self.arm_finish();
    }

    /// Queues the exit (or close) the download's end calls for.
    fn arm_finish(&mut self) {
        match &self.status.download {
            Some(DownloadState::Ready(_)) if self.started && !self.refused => {
                self.finish = Some(Action::ExitWith(EXIT_INSTALL))
            }
            Some(DownloadState::Failed(DownloadError::Cancelled)) if self.started => self.finish = Some(Action::Pop),
            _ => {}
        }
    }
}

/// "2.1" of "6.1 MB": the part done, in megabytes.
fn megabytes_done(done: u64, l10n: L10n) -> String {
    format::decimal(done as f64 / 1e6, 1, l10n)
}

impl Screen for UpdateScreen {
    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        let (heading, line, progress) = self.progress();
        let b = self.body;
        cx.line(&heading, t.title, Rect::new(b.x, b.y, b.w, t.mm(10.0)), HAlign::Left);
        // The line under the heading, then the bar (kept in place while one
        // line of progress changes), then the note.
        let one_line = cx.text.measure("M", t.body, None).1.ceil() as i32;
        let height = (cx.text.measure(&line, t.body, Some(b.w as f32)).1.ceil() as i32).clamp(one_line, t.mm(30.0));
        let line_rect = Rect::new(b.x, b.y + t.mm(13.0), b.w, height);
        cx.paragraph(&line, t.body, line_rect, HAlign::Left);
        let bar = Rect::new(b.x, line_rect.bottom() + t.mm(6.0), b.w, t.mm(1.0));
        if let Some(permille) = progress {
            cx.fill(bar, LINE);
            cx.fill(Rect { w: (bar.w as i64 * permille.min(1000) as i64 / 1000) as i32, ..bar }, INK);
        }
        let failed = self.failure().is_some() || self.refused;
        let note = if failed {
            Cow::Owned(cx.l10n.fmt("update-note-unchanged", &[("version", self.status.current.to_string().into())]))
        } else if matches!(self.status.download, Some(DownloadState::Ready(_))) {
            cx.l10n.t("update-note-kept")
        } else {
            cx.l10n.t("update-note-restarts")
        };
        let note_y = if progress.is_some() { bar.bottom() + t.mm(6.0) } else { line_rect.bottom() + t.mm(5.0) };
        cx.paragraph(&note, t.small.gray(INK2), Rect::new(b.x, note_y, b.w, t.mm(16.0)), HAlign::Left);
        if failed {
            if self.failure().is_none_or(DownloadError::retry_helps) {
                self.retry.draw(cx);
            }
            self.close.draw(cx);
        } else if self.working() {
            self.cancel.draw(cx);
        }
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.updates.revision() != self.status.revision || !self.started {
            self.refresh();
            cx.redraw();
        }
    }

    /// Scripted screenshots wait for the download to end.
    fn busy(&self) -> bool {
        self.working()
    }

    fn exit_refused(&mut self) {
        self.finish = None;
        self.refused = true;
    }

    fn has_pending_work(&self) -> bool {
        self.finish.is_some()
    }

    fn run_pending_work(&mut self, _cx: &mut EventCx) -> Action {
        self.finish.take().unwrap_or(Action::None)
    }
}

impl UpdateScreen {
    /// What shows pressed: whichever of Close, Try again and Cancel the
    /// state shows, and whether the install was refused.
    fn visual_state(&self) -> (bool, bool, bool, bool) {
        (self.close.is_pressed(), self.retry.is_pressed(), self.cancel.is_pressed(), self.refused)
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if self.refused {
            if self.close.on_gesture(&g) {
                return Action::Pop;
            }
            if self.retry.on_gesture(&g) {
                self.refused = false;
                self.finish = Some(Action::ExitWith(EXIT_INSTALL));
            }
        } else if self.failure().is_some() {
            if self.close.on_gesture(&g) {
                return Action::Pop;
            }
            let retry_helps = self.failure().is_some_and(DownloadError::retry_helps);
            if retry_helps && self.retry.on_gesture(&g) {
                if let Some(DownloadError::ReleaseChanged(newer)) = self.failure() {
                    self.job = Job::Update(newer.clone());
                }
                self.battery = cx.battery;
                self.start();
                self.sync_buttons();
            }
        } else if self.working() && self.cancel.on_gesture(&g) {
            if self.started {
                self.updates.cancel_download();
                self.status = self.updates.status();
                self.sync_buttons();
            } else {
                return Action::Pop;
            }
        }
        Action::None
    }
}

/// "Go back to Verso 0.2.1?" in Settings → Updates & downloads.
pub struct GoBackSheet {
    sheet: Sheet,
    message: String,
    text: Rect,
    cancel: Button,
    go_back: Button,
    /// Chosen: "Going back…" is on screen, then Verso exits.
    going: bool,
}

impl GoBackSheet {
    pub fn new(t: &Theme, screen: Rect, current: &Version, previous: &Version, l10n: L10n) -> Self {
        let title = l10n.fmt("go-back-title", &[("version", previous.to_string().into())]);
        let sheet = Sheet::open(title, t.mm(62.0).min(screen.h - t.top_bar), screen, t);
        let c = sheet.content(t);
        let buttons_y = c.bottom() - t.margin - t.button_h;
        let w = (c.w - t.mm(3.0)) / 2;
        let mut cancel = Button::new(l10n.t("common-cancel"), ButtonKind::Secondary);
        cancel.place(Rect::new(c.x, buttons_y, w, t.button_h), t);
        let mut go_back = Button::new(l10n.t("go-back-confirm"), ButtonKind::Primary);
        go_back.place(Rect::new(c.right() - w, buttons_y, w, t.button_h), t);
        let message = l10n.fmt(
            "go-back-message",
            &[("previous", previous.to_string().into()), ("current", current.to_string().into())],
        );
        Self { text: Rect { h: buttons_y - c.y - t.mm(3.0), ..c }, sheet, message, cancel, go_back, going: false }
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        self.sheet.draw(cx);
        let going = cx.l10n.t("go-back-going");
        let message: &str = if self.going { &going } else { &self.message };
        let height = cx.text.measure(message, cx.theme.body, Some(self.text.w as f32)).1.ceil() as i32;
        cx.paragraph(message, cx.theme.body, Rect { h: height.min(self.text.h), ..self.text }, HAlign::Left);
        self.cancel.draw(cx);
        self.go_back.draw(cx);
    }

    /// Some(true) to go back (shows "Going back…"), Some(false) to close.
    pub fn on_gesture(&mut self, g: &Gesture) -> Option<bool> {
        if self.going {
            return None;
        }
        if self.sheet.on_gesture(g) || self.cancel.on_gesture(g) {
            return Some(false);
        }
        if self.go_back.on_gesture(g) {
            self.going = true;
            self.cancel.enabled = false;
            self.go_back.enabled = false;
            return Some(true);
        }
        None
    }

    /// Once "Going back…" is on screen: the exit that asks the launcher.
    pub fn exit(&self) -> Option<Action> {
        self.going.then_some(Action::ExitWith(EXIT_GO_BACK))
    }
}

/// Why the launcher went back to this version: shown once, on the first
/// start after a rollback, over whatever screen is open.
pub struct RollbackSheet {
    updates: Arc<Updates>,
    sheet: Sheet,
    summary: String,
    reason: Option<String>,
    details: Vec<String>,
    text: Rect,
    ok: Button,
}

impl RollbackSheet {
    pub fn new(t: &Theme, screen: Rect, updates: Arc<Updates>, rollback: &Rollback, l10n: L10n) -> Self {
        let name = |v: &Option<Version>| {
            v.as_ref().map_or_else(|| l10n.t("rollback-new-version").into_owned(), |v| format!("Verso {v}"))
        };
        let from = name(&rollback.from);
        let back_to =
            rollback.to.as_ref().map_or_else(|| l10n.t("rollback-previous-version").into_owned(), ToString::to_string);
        let (title, summary) = if rollback.module_change() {
            // A module install or removal kept the version: only it was undone.
            let key = match rollback.reason {
                Reason::Requested => "rollback-module-requested",
                _ => "rollback-module-failed",
            };
            (l10n.t("rollback-download-undone").into_owned(), l10n.fmt(key, &[("version", from.into())]))
        } else {
            let title = rollback.to.as_ref().map_or_else(
                || l10n.t("rollback-title-previous").into_owned(),
                |to| l10n.fmt("rollback-title-version", &[("version", to.to_string().into())]),
            );
            let mut summary = match rollback.reason {
                Reason::Requested => l10n.fmt("rollback-summary-requested", &[("version", back_to.into())]),
                _ => l10n.fmt("rollback-summary-failed", &[("from", from.into()), ("to", back_to.into())]),
            };
            if let Some(v) = rollback.from.as_ref() {
                summary.push(' ');
                summary.push_str(&l10n.fmt("rollback-wont-offer-again", &[("version", v.to_string().into())]));
            }
            (title, summary)
        };
        let reason = format::rollback_reason(&rollback.reason, l10n);
        let details = if reason.is_some() { update::rollback_details(&rollback.log, 8) } else { Vec::new() };
        let height = if details.is_empty() { t.mm(62.0) } else { t.mm(95.0) };
        let sheet = sheet(title, height, screen, t);
        let c = sheet.content(t);
        let mut ok = Button::new(l10n.t("common-ok"), ButtonKind::Primary);
        ok.place(Rect::new(c.x, c.bottom() - t.margin - t.button_h, c.w, t.button_h), t);
        let text = Rect { h: ok.rect().y - c.y - t.mm(3.0), ..c };
        Self { updates, sheet, summary, reason, details, text, ok }
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.sheet.draw(cx);
        let mut y = self.text.y;
        let block = |cx: &mut DrawCx, text: &str, style: crate::gfx::TextStyle, y: &mut i32| {
            let h = cx.text.measure(text, style, Some(self.text.w as f32)).1.ceil() as i32;
            let h = h.min(self.text.bottom() - *y).max(0);
            cx.paragraph(text, style, Rect { y: *y, h, ..self.text }, HAlign::Left);
            *y += h + t.mm(3.0);
        };
        block(cx, &self.summary, t.body, &mut y);
        if let Some(reason) = &self.reason {
            block(cx, reason, t.body.gray(INK2), &mut y);
        }
        if !self.details.is_empty() && y + t.mm(12.0) < self.text.bottom() {
            y += t.mm(2.0);
            cx.section_label(&cx.l10n.t("common-details"), Rect { y, h: t.mm(8.0), ..self.text });
            y += t.mm(8.0);
            block(cx, &self.details.join("\n"), t.caption.gray(INK2), &mut y);
        }
        self.ok.draw(cx);
    }

    /// True when OK was tapped (or the sheet closed): it isn't shown again.
    pub fn on_gesture(&mut self, g: &Gesture) -> bool {
        if self.sheet.on_gesture(g) || self.ok.on_gesture(g) {
            self.updates.dismiss_rollback();
            return true;
        }
        false
    }
}

/// "Updated to Verso X": once, on the first start after an update, over
/// whatever screen is open (an app `Notice`), with the notes of every
/// version since the one before and "From Verso Y" where that is known.
/// Settings opens it for this version alone (`for_version`). The notes
/// fill the sheet above OK; notes that need pages get a pager and, in
/// portrait, the tallest sheet, as on the offer sheet.
pub struct WhatsNewSheet {
    sheet: Sheet,
    screen: Rect,
    /// "From Verso Y", small, above the notes.
    from: Option<String>,
    from_rect: Rect,
    notes: PagedText,
    ok: Button,
    /// After an update: told on close, so the sheet isn't shown again.
    updates: Option<Arc<Updates>>,
}

impl WhatsNewSheet {
    /// After an update; closing it remembers this version as seen.
    pub fn after_update(t: &Theme, screen: Rect, updates: Arc<Updates>, news: &WhatsNew, l10n: L10n) -> Self {
        let from = news.from.as_ref().map(|v| l10n.fmt("whats-new-from", &[("version", v.to_string().into())]));
        let title = l10n.fmt("whats-new-updated-title", &[("version", news.version.to_string().into())]);
        Self::new(t, screen, title, from, &news.text(), Some(updates), l10n)
    }

    /// The built-in notes of one version (Settings: this version), or a
    /// line saying there are none.
    pub fn for_version(t: &Theme, screen: Rect, version: &Version, l10n: L10n) -> Self {
        let notes = whats_new::notes_for(version).unwrap_or_default();
        let title = l10n.fmt("whats-new-title", &[("version", version.to_string().into())]);
        Self::new(t, screen, title, None, notes, None, l10n)
    }

    fn new(
        t: &Theme,
        screen: Rect,
        title: String,
        from: Option<String>,
        notes: &str,
        updates: Option<Arc<Updates>>,
        l10n: L10n,
    ) -> Self {
        let mut this = Self {
            sheet: sheet(title, t.mm(100.0), screen, t),
            screen,
            from,
            from_rect: Rect::default(),
            notes: release_notes::paged(notes, Rect::default(), t, l10n),
            ok: Button::new(l10n.t("common-ok"), ButtonKind::Primary),
            updates,
        };
        this.place(t);
        this
    }

    /// OK along the bottom, "From" at the top, the notes between.
    fn place(&mut self, t: &Theme) {
        let c = self.sheet.content(t);
        self.ok.place(Rect::new(c.x, c.bottom() - t.margin - t.button_h, c.w, t.button_h), t);
        self.from_rect = Rect { h: if self.from.is_some() { t.mm(7.0) } else { 0 }, ..c };
        let top = self.from_rect.bottom() + if self.from.is_some() { t.mm(3.0) } else { 0 };
        let bottom = self.ok.rect().y - t.mm(4.0);
        self.notes.place(Rect::new(c.x, top, c.w, (bottom - top).max(1)), t);
    }

    /// Lays the notes out; notes that need pages get the tallest bottom
    /// sheet, one page a sheet just tall enough.
    fn lay_out(&mut self, text: &mut crate::gfx::TextRenderer, t: &Theme) {
        if self.notes.laid_out() {
            return;
        }
        self.notes.lay_out(text);
        if let Some(height) = fitted_height(&self.sheet, &self.notes, self.screen) {
            self.sheet = sheet(self.sheet.title.clone(), height, self.screen, t);
            self.place(t);
            self.notes.lay_out(text);
        }
    }

    pub fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.lay_out(cx.text, t);
        self.sheet.draw(cx);
        if let Some(from) = &self.from {
            cx.paragraph(from, t.small.gray(INK2), self.from_rect, HAlign::Left);
        }
        self.notes.draw(cx);
        self.ok.draw(cx);
    }

    pub fn on_key(&mut self, key: crate::platform::KeyAction) -> bool {
        self.notes.on_key(key)
    }

    #[cfg(test)]
    pub fn page(&self) -> usize {
        self.notes.pager.page
    }

    /// True when OK was tapped (or the sheet closed). Swipes turn the pages.
    pub fn on_gesture(&mut self, g: &Gesture) -> bool {
        if self.sheet.on_gesture(g) || self.ok.on_gesture(g) {
            if let Some(updates) = &self.updates {
                updates.saw_whats_new();
            }
            return true;
        }
        self.notes.on_gesture(g);
        false
    }
}

#[cfg(test)]
fn sample_offer(notes: &str) -> Offer {
    Offer {
        version: "10.12.3".parse().unwrap(),
        released: "2026-12-01".into(),
        notes: notes.into(),
        components: vec!["app".into()],
        download: 12_300_000,
        unpacked: 15_000_000,
    }
}

/// A file offer of `sample_offer`'s release, for tests: parts as (id, module
/// name), the part files still to copy as (id, file name), and refused files
/// by name.
#[cfg(test)]
pub(crate) fn sample_file(
    parts: &[(&str, &str)],
    missing: &[(&str, &str)],
    refused: &[(&str, verso_update::files::Reason)],
) -> Arc<FileOffer> {
    use verso_update::files::{Candidate, FileInfo, Found, MissingPart, Part, Refused};
    use verso_update::{Archive, Component, FORMAT, Manifest};
    let info =
        |name: &str| FileInfo { folder: "top".into(), path: format!("/mnt/us/{name}").into(), size: 1, mtime: 1 };
    let offer = sample_offer("Faster page turns.");
    let component = |id: &str, name: &str, required| Component {
        id: id.into(),
        hash: String::new(),
        required,
        min_app: None,
        install: String::new(),
        name: name.into(),
        description: String::new(),
        archive: Archive { url: String::new(), size: 1, sha256: String::new() },
        files: Vec::new(),
    };
    let components = std::iter::once(component("app", "", true))
        .chain(parts.iter().map(|(id, name)| component(id, name, false)))
        .collect();
    let manifest = Manifest {
        format: FORMAT,
        version: offer.version.clone(),
        released: offer.released.clone(),
        notes: offer.notes.clone(),
        details: String::new(),
        components,
    };
    Arc::new(FileOffer {
        found: Found {
            update: Some(Candidate {
                file: info("verso-10.12.3.zip"),
                manifest,
                manifest_bytes: Vec::new(),
                signature: String::new(),
                offer,
            }),
            parts: parts.iter().map(|(id, _)| Part { id: (*id).into(), file: info(&format!("{id}.tar.gz")) }).collect(),
            module_parts: Vec::new(),
            missing: missing.iter().map(|(id, name)| MissingPart { id: (*id).into(), name: (*name).into() }).collect(),
            quiet: Vec::new(),
            refused: refused.iter().map(|(name, reason)| Refused { file: info(name), reason: *reason }).collect(),
        },
    })
}

/// Release notes too long for one page of the offer sheet on any screen.
/// A keeper with Automatic mode off, for an `Updates` in tests.
#[cfg(test)]
pub(crate) fn test_keeper() -> Arc<crate::platform::wifi::Keeper> {
    Arc::new(crate::platform::wifi::Keeper::new(Arc::new(crate::platform::wifi::DeviceRadio), false))
}

#[cfg(test)]
fn long_notes() -> String {
    let item = "- A change that takes a line or two to describe on a small screen.\n";
    format!("The tenth beta.\n\n## Reading\n{}\n## Library\n{}", item.repeat(12), item.repeat(12))
}

/// The offer (with one page of notes, and with several) and go-back
/// sheets, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::{Parts, text_h};
    let mut samples = Vec::new();
    // From a file, with a part to install and two part files to copy.
    let file = sample_file(
        &[("fonts-serif", "Serif fonts")],
        &[("fonts-sans", "fonts-sans-10.12.3.tar.gz"), ("ru-forms", "ru-forms-10.12.3.tar.gz")],
        &[],
    );
    for (name, notes, file) in [
        ("OfferSheet", "Faster page turns.\n\n- Dictionary fixes.".into(), None),
        ("OfferSheet pages", long_notes(), None),
        ("OfferSheet from file", "Faster page turns.\n\n- Dictionary fixes.".into(), Some(file)),
    ] {
        let mut o = OfferSheet::new(t, screen, sample_offer(&notes), file, l10n);
        o.lay_out(text, t);
        let mut buttons = vec![o.update.rect(), o.later.rect(), o.skip.rect()];
        if o.notes.pager.visible() {
            buttons.push(o.notes.pager.rect());
        }
        let needed = o.notes.one_page_height().unwrap_or(t.body.line_height().ceil() as i32);
        let mut sheet = Parts::new(name, o.sheet.rect(), buttons).body(o.notes.body(), needed);
        let meta = o.meta_line(text, t, l10n);
        sheet = sheet.body(o.meta, text_h(text, &meta, t.small, o.meta.w));
        if !o.foot.is_empty() {
            let r = o.foot_rect(t);
            sheet = sheet.body(r, text_h(text, &o.foot, t.small, r.w));
        }
        samples.push(sheet);
    }
    let several = |n: usize| WhatsNew {
        version: "10.12.3".parse().unwrap(),
        from: Some("10.11.0".parse().unwrap()),
        notes: vec![("10.12.3".parse().unwrap(), "Faster page turns.\n\n- Dictionary fixes.\n"); n],
    };
    let updates = Arc::new(Updates::new(
        update::Paths::at("/nonexistent".into(), verso_update::Platform::Kindle),
        update::Source::configured(),
        test_keeper(),
    ));
    for (name, news) in [("WhatsNewSheet", several(1)), ("WhatsNewSheet pages", several(5))] {
        let mut w = WhatsNewSheet::after_update(t, screen, updates.clone(), &news, l10n);
        w.lay_out(text, t);
        let mut buttons = vec![w.ok.rect()];
        if w.notes.pager.visible() {
            buttons.push(w.notes.pager.rect());
        }
        let needed = w.notes.one_page_height().unwrap_or(t.body.line_height().ceil() as i32);
        let from = w.from.clone().unwrap_or_default();
        samples.push(
            Parts::new(name, w.sheet.rect(), buttons)
                .body(w.notes.body(), needed)
                .body(w.from_rect, text_h(text, &from, t.small, w.from_rect.w)),
        );
    }
    let back = GoBackSheet::new(t, screen, &"10.12.3".parse().unwrap(), &"10.11.0".parse().unwrap(), l10n);
    samples.push(
        Parts::new("GoBackSheet", back.sheet.rect(), [back.cancel.rect(), back.go_back.rect()])
            .body(back.text, text_h(text, &back.message, t.body, back.text.w)),
    );
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_dates_read_as_words() {
        let l10n = L10n::default();
        assert_eq!(release_date("2026-12-01", l10n), "1 December 2026");
        assert_eq!(release_date("2027-01-31", l10n), "31 January 2027");
        assert_eq!(release_date("2026-05-05", crate::i18n::locale("ru")), "5 мая 2026");
        assert_eq!(release_date("soon", l10n), "soon");
        assert_eq!(release_date("2026-13-01", l10n), "2026-13-01");
    }

    /// A file offer says it is from a file (no download size), lists the
    /// parts it also installs, and while a part file is missing says which
    /// to copy and turns Update off; an online one has none of that.
    #[test]
    fn a_file_offer_lists_its_parts_and_waits_for_the_missing_ones() {
        let (l10n, t) = (L10n::default(), Theme::for_dpi(300));
        let screen = Rect::new(0, 0, 1272, 1696);
        let mut text = crate::gfx::TextRenderer::new();
        let device = crate::platform::device_name();
        let sheet = |file| OfferSheet::new(&t, screen, sample_offer("Notes."), file, l10n);

        // Without a launcher that installs (as in tests), "Start Verso normally…" is the last line.
        let first = |s: &OfferSheet| s.foot.lines().next().unwrap_or_default().to_owned();
        let online = sheet(None);
        assert_eq!(online.foot.lines().count(), usize::from(!update::can_install()));
        assert!(online.meta_line(&mut text, &t, l10n).contains("12.3 MB download"));

        let ready = sheet(Some(sample_file(&[("fonts-serif", "Serif fonts")], &[], &[])));
        assert_eq!(first(&ready), "Also installs: Serif fonts");
        let meta = ready.meta_line(&mut text, &t, l10n);
        assert_eq!(meta, format!("From a file on your {device} · released 1 December 2026"));

        let blocked = sheet(Some(sample_file(&[], &[("fonts-sans", "fonts-sans-10.12.3.tar.gz")], &[])));
        assert_eq!(
            first(&blocked),
            "Copy fonts-sans-10.12.3.tar.gz beside the zip first, or remove that download in Downloads."
        );
    }

    /// The sheet starts the job for the offer it showed, with no lookup on tap.
    #[test]
    fn the_sheet_starts_the_job_for_its_own_offer() {
        let (l10n, t) = (L10n::default(), Theme::for_dpi(300));
        let screen = Rect::new(0, 0, 1272, 1696);
        let file = sample_file(&[], &[], &[]);
        let sheet = OfferSheet::new(&t, screen, sample_offer("Notes."), Some(file.clone()), l10n);
        assert!(matches!(sheet.job(), Job::UpdateFromFiles(a) if Arc::ptr_eq(&a, &file)));
        let online = OfferSheet::new(&t, screen, sample_offer("Notes."), None, l10n);
        assert!(matches!(online.job(), Job::Update(v) if v == "10.12.3".parse().unwrap()));
    }

    #[test]
    fn long_notes_turn_in_pages_and_short_ones_fit() {
        use crate::gfx::{Canvas, IconRenderer, TextRenderer};
        use crate::ui::gesture::Direction;
        let l10n = L10n::default();
        let (mut text, mut icons) = (TextRenderer::new(), IconRenderer::default());
        for (w, h, dpi) in [(1272, 1696, 300), (800, 600, 167)] {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let mut canvas = Canvas::new(w as u32, h as u32);
            let mut draw =
                |o: &mut OfferSheet| o.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut vec![]));
            let mut short = OfferSheet::new(&t, screen, sample_offer("Faster page turns."), None, l10n);
            let (before, sheet_h) = (short.notes.body(), short.sheet.rect().h);
            draw(&mut short);
            assert!(!short.notes.pager.visible(), "{w}x{h}");
            if w > h {
                assert!(short.notes.body().h > before.h, "{w}x{h}: one page takes the pager's room too");
            } else {
                assert!(short.sheet.rect().h < sheet_h, "{w}x{h}: the bottom sheet shrinks to its notes");
                assert!(short.notes.one_page_height().is_some_and(|n| n <= short.notes.body().h), "{w}x{h}");
            }
            let mut long = OfferSheet::new(&t, screen, sample_offer(&long_notes()), None, l10n);
            draw(&mut long);
            assert!(long.notes.pager.visible() && long.notes.pager.pages > 1, "{w}x{h}");
            let (body, pager) = (long.notes.body(), long.notes.pager.rect());
            assert!(body.bottom() < pager.y && pager.bottom() < long.update.rect().y, "{w}x{h}: pager between");
            let at = body.center();
            assert_eq!(long.on_gesture(&Gesture::Swipe { dir: Direction::Left, from: at, to: at }), None);
            assert_eq!(long.notes.pager.page, 1, "{w}x{h}: a swipe turns the page");
            draw(&mut long);
        }
    }

    #[test]
    fn a_refused_install_exit_offers_try_again_and_close() {
        use crate::geom::Point;
        use crate::update::Source;
        use std::time::Instant;

        let root = tempfile::tempdir().unwrap();
        let updates = Arc::new(Updates::new(
            update::Paths::at(root.path().to_owned(), verso_update::Platform::Kindle),
            Source::configured(),
            test_keeper(),
        ));
        let t = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let version: Version = "0.3.0".parse().unwrap();
        let mut cx = EventCx {
            theme: &t,
            screen,
            now: Instant::now(),
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut false,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        let mut s = UpdateScreen::new(&t, screen, updates, Waker::new(|| {}), Job::Update(version.clone()), &cx);
        let tap = |s: &mut UpdateScreen, r: Rect, cx: &mut EventCx| {
            let p = Point::new(r.x + r.w / 2, r.y + r.h / 2);
            s.on_gesture(Gesture::Down(p), cx);
            s.on_gesture(Gesture::Tap(p), cx)
        };

        // The download finished: the screen asks to exit, once.
        (s.started, s.status.download) = (true, Some(DownloadState::Ready(version)));
        s.arm_finish();
        assert!(matches!(s.run_pending_work(&mut cx), Action::ExitWith(EXIT_INSTALL)));
        assert!(!s.has_pending_work());

        // The exit is refused: nothing re-asks, and the way out is on screen.
        s.exit_refused();
        s.arm_finish();
        assert!(!s.has_pending_work());
        assert!(s.progress().0.contains("restart"));

        // Try again asks for the exit once more.
        let retry = s.retry.rect();
        tap(&mut s, retry, &mut cx);
        assert!(matches!(s.run_pending_work(&mut cx), Action::ExitWith(EXIT_INSTALL)));

        // Refused again: Close leaves the screen.
        s.exit_refused();
        let close = s.close.rect();
        assert!(matches!(tap(&mut s, close, &mut cx), Action::Pop));
    }
}
