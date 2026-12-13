//! The catalogue's book sheet: cover, details, summary and its
//! download actions, following the download service's status.

use super::COVER_W;
use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::library::covers::CoverImage;
use crate::library::format::BookFormat;
use crate::net::FetchError;
use crate::opds::downloads::{DownloadError, Key, Status, Step};
use crate::opds::feed::{Access, Acquisition, Entry};
use crate::platform::KeyAction;
use crate::screens::books::{cover_title_style, synopsis_html};
use crate::screens::dictionary::styled_blocks;
use crate::screens::paged_text::PagedText;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, Sheet};

/// What the book sheet shows, from the download service's status: the
/// book is in the library, a download is queued or running, it failed
/// (with why), or nothing yet. `Gone` is a recorded download whose book
/// is no longer in the library: the sheet says so and offers *Download*
/// again, like a failure. The `sample` on a busy or failed state says
/// the job in flight (or just failed) is a sample file, so the sheet
/// can tell a sample downloading from the full book downloading — and
/// while a sample is in flight the full formats stay offered, since a
/// sample in flight is not the book.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum BookState {
    Available,
    InLibrary,
    Gone,
    Waiting { sample: bool },
    Working(Step, bool),
    Failed(DownloadError, bool),
}

impl BookState {
    /// The sheet's and rows' state from the status. A live job or a
    /// failure outranks a record: a retry queued after the book it
    /// replaces went gone must show its progress (and its failure),
    /// never *In library* off the stale record — which the sheet
    /// forgets when it turns out gone, so the retry records afresh.
    /// Whether a recorded book is still there is the library's to
    /// say; `from_status` doesn't know, so it never returns `Gone`.
    pub(super) fn from_status(status: &Status, catalog_id: &str, entry_id: &str) -> Self {
        Self::from_status_sample(status, catalog_id, entry_id, false)
    }

    /// As [`from_status`](Self::from_status), with whether the entry's
    /// job in flight is a sample — the sheet knows which acquisition
    /// the reader tapped; the rows, which only render the entry, pass
    /// `false` (a sample's row reads like any download's, and its
    /// value is the step's line either way).
    pub(super) fn from_status_sample(status: &Status, catalog_id: &str, entry_id: &str, sample: bool) -> Self {
        let key = Key { catalog: catalog_id.to_owned(), entry: entry_id.to_owned() };
        if let Some((working, step)) = &status.working
            && *working == key
        {
            return BookState::Working(step.clone(), sample);
        }
        if status.queued.contains(&key) {
            return BookState::Waiting { sample };
        }
        if let Some((_, error)) = status.failed.iter().find(|(failed, _)| *failed == key) {
            return BookState::Failed(error.clone(), sample);
        }
        if status.book(catalog_id, entry_id).is_some() {
            return BookState::InLibrary;
        }
        BookState::Available
    }

    pub(super) fn busy(&self) -> bool {
        matches!(self, BookState::Waiting { .. } | BookState::Working(..))
    }

    /// Whether a full (non-sample) download is queued or running: the
    /// sheet then shows progress with *Cancel* and no format buttons.
    /// A sample in flight keeps the full formats offered instead.
    pub(super) fn busy_full(&self) -> bool {
        self.busy() && !self.sample()
    }

    /// Whether the job this state describes is a sample file.
    pub(super) fn sample(&self) -> bool {
        match self {
            BookState::Waiting { sample } => *sample,
            BookState::Working(_, sample) => *sample,
            BookState::Failed(_, sample) => *sample,
            _ => false,
        }
    }
}

/// One format button in the sheet: the acquisition it downloads (an index
/// into the entry's acquisitions), its label, and whether it's a sample.
#[derive(Clone, Debug)]
pub(super) struct FormatButton {
    pub(super) acquisition: usize,
    pub(super) label: String,
    pub(super) sample: bool,
}

/// The sheet's format buttons: one per readable format (the first free
/// file of each, EPUB first, then the format rank — a second file in the
/// same format, which some servers list twice, gets no second button
/// saying the same thing), plus one *Sample* button per format that has
/// a sample file (the first sample of it — a server listing the sample
/// twice gets one button, not two saying *Sample*). A format Verso
/// doesn't read, and a buy/borrow link, get no button; with none at all
/// the sheet shows *Not available in Verso*.
pub(super) fn format_buttons(entry: &Entry, l10n: L10n) -> Vec<FormatButton> {
    let mut buttons: Vec<FormatButton> = Vec::new();
    let mut seen: Vec<BookFormat> = Vec::new();
    let mut seen_samples: Vec<BookFormat> = Vec::new();
    for (i, a) in entry.acquisitions().iter().enumerate() {
        if !a.downloadable() {
            continue;
        }
        let format = a.format.expect("downloadable has a format");
        let sample = a.access == Access::Sample;
        if sample {
            if seen_samples.contains(&format) {
                continue;
            }
            seen_samples.push(format);
        } else {
            if seen.contains(&format) {
                continue;
            }
            seen.push(format);
        }
        let label = if sample {
            l10n.fmt("catalog-sample", &[])
        } else if entry.acquisitions().iter().filter(|x| x.downloadable()).count() == 1 {
            l10n.t("catalog-download").into_owned()
        } else {
            l10n.fmt("catalog-download-format", &[("format", format.name().into())])
        };
        buttons.push(FormatButton { acquisition: i, label, sample });
    }
    buttons.sort_by_key(|b| {
        let a = &entry.acquisitions()[b.acquisition];
        (format_rank(a.format.unwrap_or(BookFormat::Text)), u8::from(b.sample), b.acquisition)
    });
    buttons
}

/// The book sheet: the cover, the details and the paged summary, and
/// below them the format buttons, progress with *Cancel*, or *Open*
/// for a book already in the library. A recorded book that's gone
/// shows the gone note and the format buttons again.
pub(super) struct BookSheet {
    pub(super) entry: Entry,
    pub(super) cover: Option<CoverImage>,
    pub(super) pending_cover: bool,
    pub(super) text: PagedText,
    pub(super) sheet: Sheet,
    pub(super) format_buttons: Vec<(Button, usize)>,
    /// The button page showing, when the formats don't all fit (see
    /// `place`): buttons are paged so every format stays reachable
    /// on a small screen instead of running off the sheet's top.
    pub(super) buttons_page: usize,
    /// Which format-page prev/next arrows are on show.
    pub(super) pager_row: Option<(Button, Button)>,
    /// The acquisition the reader tapped to download, until the job
    /// settles: it tells the sheet whether that job is a sample.
    /// The status alone keys by entry, not by acquisition.
    pub(super) pending_acquisition: Option<usize>,
    pub(super) cancel_button: Button,
    pub(super) open_button: Button,
    pub(super) note: Option<String>,
    pub(super) note_rect: Rect,
    pub(super) cover_rect: Rect,
    pub(super) text_rect: Rect,
    pub(super) buttons_rect: Rect,
    pub(super) state: BookState,
}

impl BookSheet {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        t: &Theme,
        screen: Rect,
        entry: &Entry,
        catalog_id: &str,
        status: &Status,
        cover: Option<CoverImage>,
        pending_cover: bool,
        l10n: L10n,
    ) -> Self {
        let state = BookState::from_status(status, catalog_id, &entry.record_id());
        let mut details = String::new();
        if !entry.authors.is_empty() {
            details.push_str(&l10n.fmt("book-details-author", &[("author", entry.authors.join(", ").into())]));
        }
        if let Some(series) = &entry.series
            && !series.trim().is_empty()
        {
            if !details.is_empty() {
                details.push_str("\n\n");
            }
            details.push_str(&l10n.fmt("book-details-series", &[("series", series.clone().into())]));
        }
        if let Some(language) = &entry.language
            && !language.trim().is_empty()
        {
            if !details.is_empty() {
                details.push_str("\n\n");
            }
            let name = crate::screens::format::language_label(language, l10n).into_owned();
            details.push_str(&l10n.fmt("book-details-language", &[("language", name.into())]));
        }
        let formats = format_list(entry.acquisitions());
        if !formats.is_empty() {
            if !details.is_empty() {
                details.push_str("\n\n");
            }
            details.push_str(&formats);
        }
        let summary = entry.summary.as_deref().unwrap_or("").trim();
        let html = if summary.is_empty() {
            String::new()
        } else {
            let markup = summary
                .match_indices('<')
                .any(|(i, _)| summary[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!'));
            if markup { summary.to_owned() } else { synopsis_html(summary) }
        };
        // A missing summary is just no summary: the details lead and
        // the text is the details alone. Nothing is loading here —
        // the feed is parsed whole before the sheet opens — so no
        // *Loading…* placeholder stands in for an absent one.
        let blocks: Vec<_> = styled_blocks(&crate::dictionary::html_blocks(&html), t, l10n).collect();
        // The details lead the paged text, so they never share its lines.
        let mut lead: Vec<_> = styled_blocks(&[crate::dictionary::Block::plain(details.clone())], t, l10n).collect();
        lead.extend(blocks);
        let blocks = lead;
        let text = PagedText::new(blocks, "catalogue summary");
        let height = if screen.w > screen.h { screen.h } else { screen.h * 3 / 4 };
        let sheet = crate::screens::update::sheet(entry.title.clone(), height, screen, t);
        let mut this = Self {
            entry: entry.clone(),
            cover,
            pending_cover,
            text,
            sheet,
            format_buttons: Vec::new(),
            buttons_page: 0,
            pager_row: None,
            pending_acquisition: None,
            cancel_button: Button::new(l10n.t("common-cancel"), ButtonKind::Secondary),
            open_button: Button::new(l10n.t("library-action-open"), ButtonKind::Primary),
            note: None,
            note_rect: Rect::default(),
            cover_rect: Rect::default(),
            text_rect: Rect::default(),
            buttons_rect: Rect::default(),
            state: BookState::Available,
        };
        this.set_state(state, t, l10n);
        let _ = (catalog_id, pending_cover);
        this
    }

    /// Rebuilds the buttons for `state` (the format buttons, progress
    /// with *Cancel*, or *Open*) and lays the sheet out again.
    pub(super) fn set_state(&mut self, state: BookState, t: &Theme, l10n: L10n) {
        self.state = state.clone();
        self.note = match &state {
            BookState::Available => {
                if format_buttons(&self.entry, l10n).is_empty() {
                    Some(l10n.t("catalog-not-available").into_owned())
                } else {
                    None
                }
            }
            BookState::InLibrary => Some(l10n.t("catalog-in-library").into_owned()),
            BookState::Gone => Some(l10n.t("catalog-book-gone").into_owned()),
            BookState::Waiting { .. } => Some(l10n.t("catalog-state-waiting").into_owned()),
            BookState::Working(step, _) => Some(state_line(step, l10n)),
            BookState::Failed(error, _) => Some(download_error_line(error, l10n)),
        };
        self.place(t, l10n);
    }

    /// The format buttons the sheet offers in `state`: all of them when
    /// untried, failed or gone; while a *full* download is busy, none
    /// (the busy row carries *Cancel* instead); while a *sample* is
    /// busy or has just failed, the full formats stay offered — a
    /// sample in flight is not the book, and downloading it must not
    /// hide *Download EPUB* behind its progress. *Sample* itself is
    /// never offered twice: the tapped sample's button goes, the
    /// others stay (a second sample format is its own button).
    fn visible_format_buttons(&self, l10n: L10n) -> Vec<FormatButton> {
        let buttons = format_buttons(&self.entry, l10n);
        match &self.state {
            BookState::InLibrary => Vec::new(),
            BookState::Waiting { .. } | BookState::Working(..) if !self.state.sample() => Vec::new(),
            BookState::Waiting { .. } | BookState::Working(..) | BookState::Failed(_, true) => {
                buttons.into_iter().filter(|b| !(b.sample && Some(b.acquisition) == self.pending_acquisition)).collect()
            }
            _ => buttons,
        }
    }

    pub(super) fn place(&mut self, t: &Theme, l10n: L10n) {
        let c = self.sheet.content(t);
        let gap = t.mm(3.0);
        let bottom = t.mm(3.0);
        let offered = self.visible_format_buttons(l10n);
        let busy_full = self.state.busy_full();
        // Buttons at the bottom: the format buttons in a column, else
        // Cancel (while busy with a full download) or Open (in the
        // library) at the right. A column taller than the sheet can
        // hold pages: the first page fills what's here, *Previous* /
        // *Next* page through the rest, so every format is reachable
        // on a small screen instead of running off the top. The note
        // always stands clear of the text, and the text keeps a
        // minimum strip, below.
        let in_library = self.state == BookState::InLibrary;
        // What the column may use: the sheet's content height less the
        // note row (and its gaps) and less a minimum text strip. The
        // pager row, when paged, takes one more button-height slot, so
        // a paged column budgets for it: estimate the page size from
        // the height without it, and if that already pages, shrink by
        // the row (the estimate without it can stand one button too
        // tall). Two passes settle it; the note and the text strip
        // then always stand inside the sheet.
        let step = t.button_h + gap;
        let note_h = gap + t.row + gap;
        let min_text = t.row * 2;
        let room = (c.h - bottom - note_h - min_text).max(step);
        let mut per_page = (room / step).max(1) as usize;
        if offered.len() > per_page {
            per_page = ((room - step) / step).max(1) as usize;
        }
        let paged = offered.len() > per_page;
        let pages = if paged { offered.len().div_ceil(per_page).max(1) } else { 1 };
        self.buttons_page = self.buttons_page.min(pages - 1);
        let shown: &[FormatButton] = if paged {
            let start = self.buttons_page * per_page;
            &offered[start..(start + per_page).min(offered.len())]
        } else {
            &offered
        };
        self.pager_row = None;
        // The column's height: the shown buttons, plus the pager row.
        let column_h = if busy_full || in_library {
            t.button_h
        } else {
            let mut h = shown.len().max(1) as i32 * t.button_h + (shown.len().max(1) as i32 - 1) * gap;
            if paged {
                h += gap + t.button_h;
            }
            h
        };
        self.buttons_rect = Rect::new(c.x, c.bottom() - bottom - column_h, c.w, column_h);
        let y = self.buttons_rect.y;
        self.format_buttons.clear();
        if !busy_full && !in_library {
            for (k, b) in shown.iter().enumerate() {
                let first_full = !b.sample && shown.iter().all(|x| x.sample || x.acquisition >= b.acquisition);
                let kind =
                    if first_full && self.buttons_page == 0 { ButtonKind::Primary } else { ButtonKind::Secondary };
                let mut button = Button::new(b.label.clone(), kind);
                button.place(Rect::new(c.x, y + k as i32 * step, c.w, t.button_h), t);
                self.format_buttons.push((button, b.acquisition));
            }
            if paged {
                let pager_y = y + shown.len() as i32 * step;
                let half = (c.w - gap) / 2;
                let mut prev = Button::new(l10n.t("catalog-prev"), ButtonKind::Secondary);
                prev.place(Rect::new(c.x, pager_y, half, t.button_h), t);
                prev.enabled = self.buttons_page > 0;
                let mut next = Button::new(l10n.t("catalog-next"), ButtonKind::Secondary);
                next.place(Rect::new(c.right() - half, pager_y, half, t.button_h), t);
                next.enabled = self.buttons_page + 1 < pages;
                self.pager_row = Some((prev, next));
            }
        }
        let half = (c.w - gap) / 2;
        self.cancel_button.place(Rect::new(c.x, y, half, t.button_h), t);
        self.cancel_button.enabled = self.state.busy();
        self.open_button.place(Rect::new(c.right() - half, y, half, t.button_h), t);
        self.open_button.enabled = in_library;
        // The note (progress, failure, …) over the buttons, always
        // inside the sheet: the column was capped to leave it room
        // (and the text its strip) above.
        self.note_rect = Rect::new(c.x, y - gap - t.row, c.w, t.row);
        // The cover at the top left; the paged text (details first, then
        // the summary) beside it, running down past the cover's bottom,
        // so a tall cover never squeezes it into a strip. The slot is
        // reserved whenever the sheet has a cover to show — fetched,
        // still fetching, or known to have failed (the placeholder):
        // the text's width never jumps when a cover lands or fails.
        // A book with no cover link at all reserves nothing, and the
        // text takes the full width.
        let cover_w = (COVER_W as i32).min(c.w / 3).max(t.mm(20.0));
        let cover_h = cover_w * 3 / 2;
        self.cover_rect = Rect::new(c.x, c.y, cover_w, cover_h);
        let has_side =
            self.cover.is_some() || self.pending_cover || self.entry.thumbnail.is_some() || self.entry.cover.is_some();
        let floor = self.note_rect.y - gap;
        self.text_rect = if has_side {
            let x = self.cover_rect.right() + gap;
            Rect::new(x, c.y, c.right() - x, (floor - c.y).max(1))
        } else {
            Rect::new(c.x, c.y, c.w, (floor - c.y).max(1))
        };
        self.text.place(self.text_rect, t);
    }

    pub(super) fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.sheet.draw(cx);
        let has_cover_slot =
            self.cover.is_some() || self.pending_cover || self.entry.thumbnail.is_some() || self.entry.cover.is_some();
        if let Some(cover) = &self.cover {
            cover.blit(cx.canvas, self.cover_rect);
            cx.canvas.stroke_rounded_rect(self.cover_rect, t.radius, t.border as f32, INK);
        } else if has_cover_slot {
            cx.canvas.fill_rounded_rect(self.cover_rect, t.radius, PAPER);
            cx.canvas.stroke_rounded_rect(self.cover_rect, t.radius, t.border as f32, INK);
            let inset = t.mm(2.0).min(self.cover_rect.w / 12);
            let title = Rect::new(
                self.cover_rect.x + inset,
                self.cover_rect.y + self.cover_rect.h / 8,
                self.cover_rect.w - 2 * inset,
                self.cover_rect.h * 3 / 5,
            );
            let style = cover_title_style(cx.text, &self.entry.title, title.w, t);
            cx.paragraph(&self.entry.title, style, title, HAlign::Center);
            cx.hline(
                self.cover_rect.y + self.cover_rect.h * 3 / 4,
                self.cover_rect.x + self.cover_rect.w * 2 / 5,
                self.cover_rect.x + self.cover_rect.w * 3 / 5,
                t.hairline,
                INK,
            );
            if !self.entry.authors.is_empty() {
                cx.line(
                    &self.entry.authors.join(", "),
                    t.caption.gray(INK2),
                    Rect::new(
                        self.cover_rect.x + inset,
                        self.cover_rect.bottom() - self.cover_rect.h / 6,
                        self.cover_rect.w - 2 * inset,
                        self.cover_rect.h / 8,
                    ),
                    HAlign::Center,
                );
            }
        }
        self.text.draw(cx);
        if let Some(note) = &self.note {
            cx.line(
                note,
                t.small.gray(if matches!(self.state, BookState::Failed(..)) { INK } else { INK2 }),
                self.note_rect,
                HAlign::Left,
            );
        }
        for (button, _) in &self.format_buttons {
            button.draw(cx);
        }
        if let Some((prev, next)) = &self.pager_row {
            prev.draw(cx);
            next.draw(cx);
        }
        if self.state.busy_full() {
            self.cancel_button.draw(cx);
        }
        if self.state == BookState::InLibrary {
            self.open_button.draw(cx);
        }
    }

    /// The format button tapped, as its acquisition's index; `None` for
    /// a tap elsewhere. *Cancel* cancels, *Open* opens the downloaded
    /// book, `Close` closes.
    pub(super) fn on_gesture(&mut self, g: &Gesture) -> Option<SheetChoice> {
        if self.sheet.on_gesture(g) {
            return Some(SheetChoice::Close);
        }
        for (button, acquisition) in &mut self.format_buttons {
            if button.on_gesture(g) {
                return Some(SheetChoice::Download(*acquisition));
            }
        }
        // The format column's pager: taps on its arrows only — a swipe
        // here belongs to the summary's pages, never to the buttons.
        if let Some((prev, next)) = &mut self.pager_row {
            if prev.enabled && prev.on_gesture(g) {
                self.buttons_page = self.buttons_page.saturating_sub(1);
                return Some(SheetChoice::Repage);
            }
            if next.enabled && next.on_gesture(g) {
                self.buttons_page += 1;
                return Some(SheetChoice::Repage);
            }
        }
        if self.state.busy_full() && self.cancel_button.on_gesture(g) {
            return Some(SheetChoice::Cancel);
        }
        if self.state == BookState::InLibrary && self.open_button.on_gesture(g) {
            return Some(SheetChoice::Open);
        }
        self.text.on_gesture(g);
        None
    }

    pub(super) fn on_key(&mut self, key: KeyAction) -> bool {
        self.text.on_key(key)
    }

    /// What shows pressed: the close button, the format buttons, the
    /// format pager row, Cancel and Open, and the text's pager.
    #[allow(clippy::type_complexity)]
    pub(super) fn visual_state(&self) -> (bool, u64, Option<[bool; 2]>, bool, bool, (usize, usize, bool, bool, bool)) {
        let formats = self
            .format_buttons
            .iter()
            .enumerate()
            .fold(0u64, |mask, (i, (b, _))| if b.is_pressed() { mask | (1u64 << i.min(63)) } else { mask });
        (
            self.sheet.is_pressed(),
            formats,
            self.pager_row.as_ref().map(|(prev, next)| [prev.is_pressed(), next.is_pressed()]),
            self.cancel_button.is_pressed(),
            self.open_button.is_pressed(),
            self.text.visual_state(),
        )
    }
}

/// What a tap on the book sheet asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SheetChoice {
    Close,
    Download(usize),
    Cancel,
    Open,
    /// The format column paged: re-lay the sheet out.
    Repage,
}

/// A working step as the sheet's note.
pub(super) fn state_line(step: &Step, l10n: L10n) -> String {
    match step {
        Step::Preparing => l10n.t("catalog-state-preparing").into_owned(),
        Step::Downloading { done, total } => {
            l10n.fmt("catalog-state-downloading", &[("percent", (*done * 100 / (*total).max(1)).into())])
        }
        Step::Finishing => l10n.t("catalog-state-finishing").into_owned(),
    }
}

/// A download failure as the sheet shows it. `Invalid` and `HiddenText`
/// carry intake's own wording; the rest map onto the catalogue's words.
fn download_error_line(error: &DownloadError, l10n: L10n) -> String {
    use crate::update::CheckError;
    match error {
        DownloadError::Network(CheckError::WifiOff) => l10n.t("catalog-err-wifi-off").into_owned(),
        DownloadError::Network(CheckError::NotConnected) => l10n.t("catalog-err-not-connected").into_owned(),
        DownloadError::Network(_) => l10n.t("catalog-err-no-connection").into_owned(),
        DownloadError::Login => l10n.t("catalog-err-login").into_owned(),
        DownloadError::Forbidden => l10n.t("catalog-err-forbidden").into_owned(),
        DownloadError::NotFound => l10n.t("catalog-err-not-found").into_owned(),
        DownloadError::Status(code) => l10n.fmt("catalog-err-status", &[("code", (*code).into())]),
        DownloadError::Fetch(e) => match e {
            FetchError::Timeout => l10n.t("catalog-err-timeout").into_owned(),
            FetchError::Status(429) => l10n.t("catalog-err-busy").into_owned(),
            FetchError::Status(code) => l10n.fmt("catalog-err-status", &[("code", (*code).into())]),
            FetchError::TooLarge(_) => l10n.t("catalog-err-too-large").into_owned(),
            _ => l10n.t("catalog-err-unreachable").into_owned(),
        },
        DownloadError::TooLarge => l10n.t("catalog-err-too-large").into_owned(),
        DownloadError::SpaceFull => l10n.fmt("catalog-err-space", &[("device", crate::platform::device_name().into())]),
        DownloadError::Invalid(msg) => l10n.fmt("catalog-sheet-error", &[("error", msg.clone().into())]),
        DownloadError::HiddenText(msg) => l10n.fmt("catalog-sheet-error", &[("error", msg.clone().into())]),
        DownloadError::Io(_) => l10n.t("catalog-err-disk").into_owned(),
        DownloadError::LiveDataEdited => l10n.t("catalog-err-live-edited").into_owned(),
        DownloadError::UnsupportedFormat => l10n.t("catalog-err-unsupported").into_owned(),
        DownloadError::UnknownCatalog => l10n.t("catalog-err-unknown-catalog").into_owned(),
        DownloadError::Cancelled => l10n.t("common-cancel").into_owned(),
    }
}

/// The formats a book offers that Verso reads, named once each, EPUB first.
pub(super) fn format_list(acquisitions: &[Acquisition]) -> String {
    let mut seen: Vec<BookFormat> = Vec::new();
    for acquisition in acquisitions {
        if let Some(format) = acquisition.format
            && acquisition.access != crate::opds::feed::Access::Other
            && !seen.contains(&format)
        {
            seen.push(format);
        }
    }
    seen.sort_by_key(|f| format_rank(*f));
    seen.iter().map(|f| f.name()).collect::<Vec<_>>().join(", ")
}

fn format_rank(format: BookFormat) -> u8 {
    match format {
        BookFormat::Epub => 0,
        BookFormat::Pdf => 1,
        BookFormat::Comic => 2,
        BookFormat::Fb2 => 3,
        BookFormat::Text => 4,
        BookFormat::Markdown => 5,
    }
}
