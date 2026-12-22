//! Home: Continue reading, Recent books, the update or crash notice, and the
//! Library and Reading stats cards. `HomeView` keeps where they are and
//! what is pressed; the books come from `Books::home`, the summary.
use std::borrow::Cow;

use super::continue_card::{self, CardData, CardStyle};
use super::cover_draw::draw_cover_fit;
use super::*;
use crate::home_card::HomeItem;
use crate::i18n::L10n;
use crate::screens::format;
use crate::screens::reader::bars::{BarStyle, slots};
use crate::stats::aggregate::{Goal, Measure};

pub(super) const HOME_RECENT_LABELS_MM: f32 = 8.0;
/// The no-books line above its buttons, which it is centred over.
pub(super) const HOME_PROMPT_MM: f32 = 16.0;

/// Home's layout and touch state.
pub(super) struct HomeView {
    /// The book Continue reading shows.
    pub continue_id: Option<String>,
    pub continue_rect: Rect,
    /// Where the Continue reading cover sits inside `continue_rect`.
    pub continue_cover: Rect,
    /// Portrait solo mode (Recent books hidden): title above, big cover, progress below.
    pub continue_stacked: bool,
    pub continue_press: Press,
    /// The line under Continue reading, when Recent books follow.
    pub divider_y: Option<i32>,
    pub library_card: Rect,
    pub library_card_press: Press,
    /// The Reading stats card, beside the Library card.
    pub stats_card: Rect,
    pub stats_card_press: Press,
    /// Its subtitle, from `stats/summary.json`; see `reload_stats_card`.
    pub stats_subtitle: String,
    /// A shorter form of the stats subtitle, for a card too narrow for the first.
    pub stats_subtitle_short: String,
    /// Where Home's message goes, and the two ways to get books under it.
    pub prompt: Rect,
    pub transfer: Button,
    pub folders: Button,
    /// Home's message and Library subtitle as last drawn.
    pub drawn: Option<(Option<HomeMessage>, String)>,
    /// The notice's spot, kept free on Home whether or not there is one.
    pub notice_rect: Rect,
    pub notice_press: Press,
}
impl HomeView {
    /// Its cards, notice and buttons, pressed, for `NormalVisual`.
    pub fn visual_state(&self) -> [bool; 6] {
        [
            self.notice_press.is_down(),
            self.library_card_press.is_down(),
            self.stats_card_press.is_down(),
            self.continue_press.is_down(),
            self.transfer.is_pressed(),
            self.folders.is_pressed(),
        ]
    }
    pub fn new(l10n: L10n) -> Self {
        Self {
            continue_id: None,
            continue_rect: Rect::default(),
            continue_cover: Rect::default(),
            continue_stacked: false,
            continue_press: Press::default(),
            divider_y: None,
            library_card: Rect::default(),
            library_card_press: Press::default(),
            stats_card: Rect::default(),
            stats_card_press: Press::default(),
            stats_subtitle: String::new(),
            stats_subtitle_short: String::new(),
            prompt: Rect::default(),
            transfer: Button::new(l10n.t("home-send-books"), ButtonKind::Primary).with_icon(Icon::Transfer),
            folders: Button::new(l10n.t("home-choose-folders"), ButtonKind::Secondary).with_icon(Icon::Folder),
            drawn: None,
            notice_rect: Rect::default(),
            notice_press: Press::default(),
        }
    }
}

impl Books {
    /// Subtitle for Home's Library card from cached counts, without touching the index.
    #[cfg(test)]
    pub(super) fn library_card_subtitle(&self) -> String {
        self.library_card_subtitle_with(self.l10n)
    }
    pub(super) fn library_card_subtitle_with(&self, l10n: L10n) -> String {
        if self.library_counts_scanning {
            l10n.t("library-scanning").into_owned()
        } else if self.home.library_folders > 0 || self.home.library_books > 0 {
            smart_counts(self.home.library_folders, self.home.library_books, l10n)
        } else if self.scanning || self.home_message() == Some(HomeMessage::Finding) {
            l10n.t("library-scanning").into_owned()
        } else {
            l10n.t("library-empty").into_owned()
        }
    }
    /// What Home says when it has no book to show. The worker marks the Home
    /// of an unscanned, empty index complete, and the Library counts include
    /// empty folders: only a finished scan of these folders says there are no
    /// books.
    pub(super) fn home_message(&self) -> Option<HomeMessage> {
        if self.home_view.continue_id.is_some() || !self.books.is_empty() {
            return None;
        }
        if !self.home.books.is_empty() {
            return Some(HomeMessage::OpenLibrary);
        }
        // Building Home failed: nothing is known either way.
        if !self.home.complete && !self.scanning {
            return Some(HomeMessage::OpenLibrary);
        }
        let scanned = !self.scanning && self.scanned.as_ref() == Some(&self.roots);
        let unapplied = self.changes.last().is_some_and(|(revision, _)| *revision > self.worker_home_revision);
        Some(if scanned && self.pending_home.is_none() && !unapplied {
            if self.missing_roots.is_empty() { HomeMessage::NoBooks } else { HomeMessage::FolderMissing }
        } else {
            HomeMessage::Finding
        })
    }
    /// The Library subtitle where the whole one doesn't fit: books only.
    #[cfg(test)]
    pub(super) fn library_card_fallback(&self) -> String {
        self.library_card_fallback_with(self.l10n)
    }
    pub(super) fn library_card_fallback_with(&self, l10n: L10n) -> String {
        if self.library_counts_scanning {
            return l10n.t("library-scanning").into_owned();
        }
        match self.home.library_books {
            0 => self.library_card_subtitle_with(l10n),
            books => counted(books, CountNoun::Book, l10n),
        }
    }
    /// Reads `stats/summary.json` again for the Reading stats card, at
    /// startup, back on Home and on waking (today may have changed). Not
    /// while a book is open: its writer updates the file when it goes idle,
    /// so it is current only once the reader is dropped.
    pub(super) fn reload_stats_card(&mut self) {
        if self.reader.is_none() && self.home_reading_stats {
            let summary = crate::stats::store::read_summary(&self.store.root());
            let goal = Goal::from_settings(&self.store.settings());
            let (subtitle, short) = stats_subtitles(summary.as_ref(), crate::stats::Day::today(), goal, self.l10n);
            self.home_view.stats_subtitle = subtitle;
            self.home_view.stats_subtitle_short = short;
        }
    }
    pub(super) fn home_status(&self) -> (Option<HomeMessage>, String) {
        self.home_status_with(self.l10n)
    }
    pub(super) fn home_status_with(&self, l10n: L10n) -> (Option<HomeMessage>, String) {
        (self.home_message(), self.library_card_subtitle_with(l10n))
    }
    /// Scan results change Home's message and subtitle without changing its
    /// books.
    pub(super) fn redraw_home_status(&self, cx: &mut EventCx) {
        if self.is_home()
            && self.reader.is_none()
            && self.home_view.drawn.as_ref().is_some_and(|d| *d != self.home_status())
        {
            cx.redraw();
        }
    }
    /// Home's grid: the recents, or the shelf while there are none. Never both.
    pub(super) fn home_grid_books(&self, recents: usize, shelf: usize) -> Vec<Book> {
        let mut entries = self.home.recents(recents);
        if entries.is_empty() {
            entries = self.home.shelf(shelf);
        }
        entries.iter().map(|e| e.book.clone()).collect()
    }
    pub(super) fn refresh_home(&mut self, t: &Theme) {
        let width = self.screen.w - 2 * t.margin;
        let landscape = self.screen.w > self.screen.h;
        let narrow = self.screen.w < t.mm(100.0);
        let short = self.screen.h < t.mm(100.0);
        let card_h = t.mm(13.2).min(self.screen.h / 8).max(t.target);
        let cards = Rect::new(t.margin, self.screen.bottom() - t.margin - card_h, width, card_h);
        if self.home_reading_stats {
            let card_w = (width - t.mm(HOME_CARD_GAP_MM)) / 2;
            self.home_view.library_card = Rect { w: card_w, ..cards };
            self.home_view.stats_card = Rect { x: cards.right() - card_w, w: card_w, ..cards };
        } else {
            // Centered at the empty-state button width so the full subtitle
            // fits even on a 6" screen without stretching across landscape.
            let card_w = width.min(t.mm(70.0));
            self.home_view.library_card = Rect { x: self.screen.w / 2 - card_w / 2, w: card_w, ..cards };
            self.home_view.stats_card = Rect::default();
            self.home_view.stats_card_press = Press::default();
        }
        self.folders.clear();
        self.shared_names.clear();
        self.tiles.clear();
        self.home_view.continue_id = self.home.resume().map(|e| e.book.id.clone());
        self.home_view.continue_cover = Rect::default();
        self.home_view.continue_stacked = false;
        self.home_view.divider_y = None;

        // The update notice's spot stays reserved inside the gap above the
        // bottom cards (or under Recent books in landscape), so a check
        // finishing never moves anything.
        let notice_h = t.mm(8.2);
        let notice_y = self.home_view.library_card.y - t.mm(1.5) - notice_h;
        let content_top = t.top_bar + t.mm(if narrow || short { 2.5 } else { 3.5 });
        let content_bottom = notice_y - t.mm(1.4);
        let header_h = t.mm(4.5);
        let header_gap = t.mm(if narrow || short { 2.0 } else { 2.7 });
        let recent_labels_h = t.mm(HOME_RECENT_LABELS_MM);

        let prompt_top = t.top_bar + t.mm(4.0);
        self.home_view.prompt = Rect::new(t.margin, prompt_top, width, (notice_y - prompt_top).max(t.target));
        let button_w = width.min(t.mm(70.0));
        let button = Rect::new(self.screen.w / 2 - button_w / 2, 0, button_w, t.button_h);
        let block_h = t.mm(HOME_PROMPT_MM) + 2 * t.button_h + t.mm(2.0);
        let button_y = self.home_view.prompt.center().y - block_h / 2 + t.mm(HOME_PROMPT_MM);
        self.home_view.transfer.place(Rect { y: button_y, ..button }, t);
        self.home_view.folders.place(Rect { y: button_y + t.button_h + t.mm(2.0), ..button }, t);

        if !self.home_recent_books {
            // Continue reading alone: vertical showcase in portrait (title
            // above, large centered cover, progress below) and a taller
            // side-by-side card in landscape, with the full-width notice below.
            self.books = ShownBooks::Home(Vec::new());
            self.grid = Grid::new(0, 1, 1);
            self.header = Rect::default();
            self.home_view.notice_rect = Rect::new(t.margin, notice_y, width, notice_h);
            if self.home_view.continue_id.is_some() {
                let band_h = (content_bottom - content_top).max(t.target);
                if !landscape {
                    let m = StackedMetrics::for_theme(t, narrow);
                    let card_w = width.min(t.mm(90.0));
                    let card_x = self.screen.w / 2 - card_w / 2;
                    let inner_w = (card_w - 2 * m.pad_x).max(t.target);
                    let max_cover_w = (inner_w * 72 / 100).max(t.target).min(inner_w);
                    // What the book shows, not what is configured: a slot
                    // with no value reserves nothing, and the cover takes it.
                    let (under_h, rows_h) = self.stacked_slot_heights(&m);
                    let chrome = m.chrome(under_h, rows_h);
                    let cover_h = (band_h - chrome).min(t.mm(88.0)).min(max_cover_w * 3 / 2).max(t.target.min(band_h));
                    let cover_w = (cover_h * 2 / 3).min(inner_w).max(1);
                    let continue_h = (cover_h + chrome).min(band_h);
                    let continue_y = content_top + (band_h - continue_h) / 2;
                    self.home_view.continue_rect = Rect::new(card_x, continue_y, card_w, continue_h);
                    self.home_view.continue_cover =
                        Rect::new(self.screen.w / 2 - cover_w / 2, continue_y + m.header(under_h), cover_w, cover_h);
                    self.home_view.continue_stacked = true;
                } else {
                    let card_w = width.min(t.mm(105.0));
                    let card_x = self.screen.w / 2 - card_w / 2;
                    let max_h_from_w = (card_w * 42 / 100) * 3 / 2;
                    let continue_h = t.mm(58.0).min(max_h_from_w).min(band_h).max(t.target.min(band_h));
                    let continue_y = content_top + (band_h - continue_h) / 2;
                    self.home_view.continue_rect = Rect::new(card_x, continue_y, card_w, continue_h);
                    self.home_view.continue_cover = continue_cover_rect(self.home_view.continue_rect);
                }
            } else {
                self.home_view.continue_rect = Rect::default();
            }
        } else if landscape && self.home_view.continue_id.is_some() {
            // Continue reading on the left, Recent books + reserved notice on
            // the right, the Library and Reading stats cards along the bottom.
            let col_gap = t.mm(if short { 4.5 } else { 5.0 });
            let left_w = (width - col_gap) / 2;
            let right_x = t.margin + left_w + col_gap;
            let right_w = width - left_w - col_gap;
            let max_cover_w = left_w * 42 / 100;
            let max_h_from_w = max_cover_w * 3 / 2;
            let max_h_from_band = (self.home_view.library_card.y - t.mm(3.0) - content_top).max(t.target);
            let continue_h = t.mm(39.6).min(max_h_from_w).min(max_h_from_band);
            self.home_view.continue_rect = Rect::new(t.margin, content_top, left_w, continue_h);
            self.home_view.continue_cover = continue_cover_rect(self.home_view.continue_rect);

            self.header = Rect::new(right_x, content_top, right_w, header_h);
            let cols = (right_w / t.mm(17.0)).clamp(1, 3) as usize;
            let gap_x = t.mm(if right_w < t.mm(60.0) { 2.4 } else { 3.0 });
            let cell_w = (right_w - gap_x * (cols as i32 - 1)).max(1) / cols as i32;
            let ideal_grid_h = cell_w * 3 / 2 + recent_labels_h;
            self.books = ShownBooks::Home(self.home_grid_books(cols, cols));
            self.grid = Grid::new(self.books.len(), cols, 1);
            let grid_y = self.header.bottom() + header_gap;
            let grid_h = (content_bottom - grid_y).min(ideal_grid_h).max(t.target);
            self.grid.place(Rect::new(right_x, grid_y, right_w, grid_h), gap_x, 0);
            self.home_view.notice_rect = Rect::new(right_x, notice_y, right_w, notice_h);
        } else {
            let cols = if width >= t.mm(75.0) { 4 } else { (width / t.mm(19.0)).clamp(1, 4) as usize };
            let gap_x = t.mm(if narrow { 2.6 } else { 3.4 });
            let cell_w = (width - gap_x * (cols as i32 - 1)).max(1) / cols as i32;
            let ideal_grid_h = cell_w * 3 / 2 + recent_labels_h;
            // A shelf alone on Home takes two rows where they fit, with
            // covers a little smaller on a short screen.
            let gap_y = t.mm(3.4);
            let alone_h = content_bottom - content_top - header_h - header_gap;
            let two_rows = self.home_view.continue_id.is_none()
                && self.home.recents(1).is_empty()
                && (alone_h - gap_y) / 2 >= ideal_grid_h * 85 / 100;
            let rows = if two_rows { 2 } else { 1 };
            self.books = ShownBooks::Home(self.home_grid_books(cols, cols * rows));
            self.grid = Grid::new(self.books.len(), cols, rows);
            let ideal_grid_h = if two_rows { 2 * ideal_grid_h + gap_y } else { ideal_grid_h };

            if self.home_view.continue_id.is_some() {
                let div_gap_top = t.mm(if narrow { 3.2 } else { 5.2 });
                let div_gap_bot = t.mm(if narrow { 2.6 } else { 3.8 });
                let overhead = div_gap_top + div_gap_bot + header_h + header_gap;
                let max_continue_h = t.mm(39.6);
                let spare = content_bottom - content_top - overhead - ideal_grid_h;
                let continue_h =
                    spare.clamp(t.mm(28.0), max_continue_h).min((content_bottom - content_top).max(t.target));
                self.home_view.continue_rect = Rect::new(t.margin, content_top, width, continue_h);
                self.home_view.continue_cover = continue_cover_rect(self.home_view.continue_rect);
                let div_y = self.home_view.continue_rect.bottom() + div_gap_top;
                if !self.books.is_empty() {
                    self.home_view.divider_y = Some(div_y);
                }
                self.header = Rect::new(t.margin, div_y + div_gap_bot, width, header_h);
            } else {
                self.home_view.continue_rect = Rect::default();
                self.header = Rect::new(t.margin, content_top, width, header_h);
            }
            let grid_y = self.header.bottom() + header_gap;
            let grid_h = (content_bottom - grid_y).min(ideal_grid_h).max(t.target);
            self.grid.place(Rect::new(t.margin, grid_y, width, grid_h), gap_x, gap_y);
            self.home_view.notice_rect = Rect::new(t.margin, notice_y, width, notice_h);
        }
        self.prioritize();
    }
    /// The covers Home's first draw will load: the resume card first, then
    /// the Recent books row. Shared geometry with `draw` guarantees cache hits.
    pub(super) fn home_covers(&self, t: &Theme) -> Vec<CoverSpec> {
        if !self.is_home() {
            return Vec::new();
        }
        let mut specs = Vec::new();
        if let Some(book) = self.home_view.continue_id.as_ref().and_then(|id| self.book(id)) {
            let cover = self.home_view.continue_cover;
            specs.extend(CoverSpec::of(&book.id, &book.cover, cover, continue_cover_fit(cover)));
        }
        for (i, cell) in self.grid.cells() {
            if let Some(book) = self.grid_book(i) {
                specs.extend(CoverSpec::of(&book.id, &book.cover, self.cover_rect(cell, t), Fit::Cover));
            }
        }
        specs
    }
    /// The saved synopsis excerpt, when it is the resume book's at its
    /// current file stamp: any other record means the card waits for a read.
    pub(super) fn resume_synopsis(&self) -> Option<&str> {
        let entry = self.home.resume()?;
        let saved = self.home_synopsis.as_ref()?;
        (saved.id == entry.book.id && saved.stamp == entry.book.stamp && !saved.text.is_empty())
            .then_some(saved.text.as_str())
    }

    /// The Continue reading card's text for the resume book; `series` holds
    /// the worded label (`format::series_label`) alive for the returned data.
    fn continue_card<'a>(&'a self, series: &'a Option<String>) -> Option<CardData<'a>> {
        let entry = self.home.resume()?;
        Some(CardData {
            title: &entry.book.metadata.title,
            author: &entry.book.metadata.authors,
            series: series.as_deref(),
            progress: entry.status.progress,
            info: entry.status.reading_info.as_deref(),
            synopsis: self.resume_synopsis(),
        })
    }

    /// The stacked card's under-author and rows heights as they will be
    /// drawn: only what this book shows, so the cover takes the rest.
    fn stacked_slot_heights(&self, m: &StackedMetrics) -> (i32, i32) {
        let series = self.home.resume().and_then(|e| format::series_label(&e.book.metadata, self.l10n));
        let Some(data) = self.continue_card(&series) else { return (0, 0) };
        let under = match self.home_card.under_author {
            // Only a draw can measure it, so the most it may take is
            // reserved; a shorter one leaves its spare lines above the
            // header, which sits against the cover.
            Some(HomeItem::Synopsis) => {
                if data.synopsis.is_some() {
                    3 * m.synopsis_lh
                } else {
                    0
                }
            }
            Some(item) if continue_card::slot_text(item, &data, self.l10n).is_some() => m.slot_h,
            _ => 0,
        };
        let rows = (0..2)
            .filter(|r| continue_card::row_texts(&self.home_card, *r, &data, self.l10n).iter().any(Option::is_some))
            .count() as i32
            * m.slot_h;
        (under, rows)
    }

    /// Starts the card's synopsis read for `book`: only when the setting
    /// shows it, the book has a synopsis, nothing saved matches and no read
    /// is already running (at most one at a time). The book file is never
    /// read on the UI thread.
    pub(super) fn start_synopsis_read(&mut self, book: &Book) {
        if self.synopsis_read.is_some() || self.home_card.under_author != Some(HomeItem::Synopsis) {
            return;
        }
        if book.metadata.synopsis != Some(true) {
            return;
        }
        if self.home_synopsis.as_ref().is_some_and(|s| s.id == book.id && s.stamp == book.stamp) {
            return;
        }
        self.synopsis_read = synopsis::start(&self.store, book, &self.worker.waker());
    }

    /// Starts a read for the resume book, when one is needed: on every
    /// refresh of Home.
    pub(super) fn ensure_synopsis_read(&mut self) {
        if self.home_card.under_author != Some(HomeItem::Synopsis) {
            return;
        }
        let Some(book) = self.home.resume().map(|e| e.book.clone()) else { return };
        self.start_synopsis_read(&book);
    }

    /// Takes a finished read: remembers it (the thread saved the record
    /// too), redraws Home when the text is for the resume book, and starts
    /// the next book's read. A result for a book that is no longer the
    /// Continue reading book is dropped from the screen, not from the file.
    pub(super) fn take_synopsis(&mut self, cx: &mut EventCx) {
        let Some(read) = &mut self.synopsis_read else { return };
        let Some(text) = read.take() else { return };
        let (id, stamp) = (read.id.clone(), read.stamp.clone());
        self.synopsis_read = None;
        self.home_synopsis = Some(crate::store::Synopsis { id, stamp, text });
        if self.is_home() && self.reader.is_none() && self.resume_synopsis().is_some() {
            self.refresh(cx.theme);
            cx.redraw();
        }
        self.ensure_synopsis_read();
    }

    /// Home's Continue reading card: the cover, the card's text half
    /// (shared with the settings preview) and the progress bar.
    pub(super) fn draw_continue(&mut self, cx: &mut DrawCx) {
        let Some(book) = self.home_view.continue_id.as_ref().and_then(|id| self.book(id)).cloned() else { return };
        if self.home_view.continue_stacked {
            self.draw_continue_stacked(cx, &book);
            return;
        }
        let t = cx.theme;
        let r = self.home_view.continue_rect;
        let cover = self.home_view.continue_cover;
        draw_cover_fit(cx, &book, cover, continue_cover_fit(cover), &self.store, &mut self.thumbnails);
        cx.hint(cover, RefreshMode::Ui);
        if self.home_view.continue_press.is_down() {
            cx.canvas.stroke_rounded_rect(r, t.radius, t.border as f32, INK);
            cx.hint(r, RefreshMode::Fast);
        }
        let compact = r.w < t.mm(88.0);
        let text_gap = t.mm(if compact { 3.2 } else { 3.7 });
        let text = Rect::new(cover.right() + text_gap, r.y, (r.right() - cover.right() - text_gap).max(1), r.h);
        let style = CardStyle::home(t, compact);
        let series = format::series_label(&book.metadata, cx.l10n);
        let Some(data) = self.continue_card(&series) else { return };
        let layout = continue_card::layout(cx.text, text, &self.home_card, &data, &style, cx.l10n);
        continue_card::draw(cx, &layout, &self.home_card, &data, &style);
        if let Some(div_y) = self.home_view.divider_y {
            cx.hline(div_y, r.x, r.right(), t.hairline, INK);
        }
    }
    /// Portrait solo Continue reading showcase: the section, title and
    /// author centred above a large 2:3 cover, the slot under the author
    /// below them and the rows above the progress bar.
    fn draw_continue_stacked(&mut self, cx: &mut DrawCx, book: &Book) {
        let t = cx.theme;
        let r = self.home_view.continue_rect;
        let cover = self.home_view.continue_cover;
        let narrow = self.screen.w < t.mm(100.0);
        let m = StackedMetrics::for_theme(t, narrow);
        draw_cover_fit(cx, book, cover, continue_cover_fit(cover), &self.store, &mut self.thumbnails);
        cx.hint(cover, RefreshMode::Ui);

        let text_x = r.x + m.pad_x;
        let text_w = (r.w - 2 * m.pad_x).max(1);
        let series = format::series_label(&book.metadata, cx.l10n);
        let Some(data) = self.continue_card(&series) else { return };
        let (reserved, rows_h) = self.stacked_slot_heights(&m);
        // The synopsis' own height where it is shorter than what is reserved.
        let under_h = match (self.home_card.under_author, data.synopsis) {
            (Some(HomeItem::Synopsis), Some(synopsis)) => {
                let (_, h) = cx.text.measure(synopsis, m.synopsis_style, Some(text_w as f32));
                ((h / m.synopsis_style.line_height()).round() as i32).clamp(1, 3) * m.synopsis_lh
            }
            _ => reserved,
        };

        let (_, measured_h) = cx.text.measure(&book.metadata.title, m.title_style, Some(text_w as f32));
        let lines = ((measured_h / m.title_style.line_height()).round() as i32).clamp(1, 2);
        let title_h = lines * m.lh;
        // Up from the cover, so a one-line title or a missing author leaves
        // its room above the header, not between it and the cover.
        let under_y = cover.y - m.cover_top_gap - under_h;
        let author_bottom = if under_h > 0 { under_y - m.under_gap } else { under_y };
        let has_author = !book.metadata.authors.trim().is_empty();
        let author_y = author_bottom - if has_author { m.author_h } else { 0 };
        let title_y = author_y - if has_author { m.author_gap } else { 0 } - title_h;
        let section_y = (title_y - m.title_gap - m.section_h).max(r.y + m.pad_y);
        if self.home_view.continue_press.is_down() {
            let top = (section_y - m.pad_y).max(r.y);
            let press_rect = Rect::new(r.x, top, r.w, (r.bottom() - top).max(1));
            cx.canvas.stroke_rounded_rect(press_rect, t.radius, t.border as f32, INK);
            cx.hint(press_rect, RefreshMode::Fast);
        }
        cx.line(
            &cx.l10n.upper(&cx.l10n.t("home-continue-reading")),
            t.section,
            Rect::new(text_x, section_y, text_w, m.section_h),
            HAlign::Center,
        );
        cx.text.draw_lines(
            cx.canvas,
            &book.metadata.title,
            m.title_style,
            Rect::new(text_x, title_y, text_w, title_h),
            HAlign::Center,
            lines as usize,
        );
        if has_author {
            cx.line(
                &book.metadata.authors,
                m.author_style,
                Rect::new(text_x, author_y, text_w, m.author_h),
                HAlign::Center,
            );
        }
        // The slot under the author: one centred line, or the synopsis,
        // wrapped, top-aligned in the lines reserved for it.
        match self.home_card.under_author {
            Some(HomeItem::Synopsis) => {
                if let Some(synopsis) = data.synopsis {
                    cx.text.draw_lines(
                        cx.canvas,
                        synopsis,
                        m.synopsis_style,
                        Rect::new(text_x, under_y, text_w, under_h),
                        HAlign::Left,
                        (under_h / m.synopsis_lh.max(1)) as usize,
                    );
                }
            }
            Some(item) => {
                if let Some(text) = continue_card::slot_text(item, &data, cx.l10n) {
                    let items = [None, Some((text, INK2)), None];
                    slots(cx, &items, Rect::new(text_x, under_y, text_w, m.slot_h), &BarStyle::page(t));
                }
            }
            None => {}
        }
        // The rows above the progress bar, the bottom one first.
        let band_top = r.bottom() - m.pad_y - m.progress_h;
        let mut rows_bottom = band_top;
        for row in [1, 0] {
            let texts = continue_card::row_texts(&self.home_card, row, &data, cx.l10n);
            if texts.iter().any(Option::is_some) {
                continue_card::draw_row(cx, Rect::new(text_x, rows_bottom - m.slot_h, text_w, m.slot_h), &texts);
                rows_bottom -= m.slot_h;
            }
        }
        // The progress bar as wide as the rows above it, or as the cover
        // without any, the percentage at its end.
        let progress = data.progress.min(10_000);
        let pct_text = format!("{}%", progress / 100);
        let pct_style = t.small.gray(INK2);
        let pct_w = cx.text.width(&pct_text, pct_style).ceil() as i32 + 2;
        let pct_gap = t.mm(2.0);
        let bar_h = t.mm(0.5).max(2);
        let prog_w = if rows_h > 0 { text_w } else { cover.w.max(t.mm(42.0)).min(text_w) };
        let prog_x = cover.center().x - prog_w / 2;
        let bar = Rect::new(prog_x, band_top + m.progress_h / 2 - bar_h / 2, (prog_w - pct_w - pct_gap).max(1), bar_h);
        cx.fill(bar, LINE);
        cx.fill(Rect { w: (bar.w as i64 * progress as i64 / 10_000) as i32, ..bar }, INK);
        cx.line(&pct_text, pct_style, Rect::new(prog_x + prog_w - pct_w, band_top, pct_w, m.progress_h), HAlign::Right);
    }
    /// Home's message, the notice in its spot and the bottom cards.
    pub(super) fn draw_home_footer(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let status = self.home_status_with(l10n);
        if let Some(message) = status.0 {
            let h = t.mm(HOME_PROMPT_MM);
            let area = match message {
                HomeMessage::NoBooks => {
                    self.home_view.transfer.enabled = true;
                    self.home_view.folders.enabled = !Store::library_folders_overridden();
                    self.home_view.transfer.draw(cx);
                    self.home_view.folders.draw(cx);
                    Rect { y: self.home_view.transfer.rect().y - h, h, ..self.home_view.prompt }
                }
                // Books can't be sent to a folder that isn't there.
                HomeMessage::FolderMissing => {
                    self.home_view.folders.enabled = !Store::library_folders_overridden();
                    self.home_view.folders.draw(cx);
                    Rect { y: self.home_view.folders.rect().y - h, h, ..self.home_view.prompt }
                }
                HomeMessage::Finding | HomeMessage::OpenLibrary => self.home_view.prompt,
            };
            if message == HomeMessage::Finding {
                self.scanning_dots.draw_notice(cx, &l10n.t("home-finding-books"), area);
            } else {
                cx.paragraph(&message.text(l10n), t.body.gray(INK2), area, HAlign::Center);
            }
        }
        if self.selection.is_none() {
            if self.crash_notice.is_some() {
                draw_notice_bar(
                    cx,
                    &l10n.t("home-crash-notice"),
                    &l10n.t("home-crash-details"),
                    self.home_view.notice_rect,
                    self.home_view.notice_press.is_down(),
                );
            } else if let Some((offer, file)) = &self.notice {
                let from_file = file.is_some();
                draw_notice(cx, offer, from_file, self.home_view.notice_rect, self.home_view.notice_press.is_down());
            }
        }
        let library = (status.1.as_str(), self.library_card_fallback_with(l10n));
        let pressed = self.home_view.library_card_press.is_down();
        let lib_title = l10n.t("home-card-library");
        draw_home_card(cx, self.home_view.library_card, Icon::Folder, (&lib_title, &lib_title), library, pressed);
        if self.home_reading_stats {
            let stats = (self.home_view.stats_subtitle.as_str(), self.home_view.stats_subtitle_short.clone());
            let pressed = self.home_view.stats_card_press.is_down();
            draw_home_card(
                cx,
                self.home_view.stats_card,
                Icon::BarChart,
                (&l10n.t("home-card-stats"), &l10n.t("home-card-stats-short")),
                stats,
                pressed,
            );
        }
        self.home_view.drawn = Some(status);
    }
}

/// What Home says in place of books.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HomeMessage {
    /// No book known yet, and a scan is due or running.
    Finding,
    /// A finished scan found nothing.
    NoBooks,
    /// A finished scan found nothing, and a library folder is missing.
    FolderMissing,
    OpenLibrary,
}
impl HomeMessage {
    pub(super) fn text(self, l10n: L10n) -> Cow<'static, str> {
        let key = match self {
            Self::Finding => "home-finding-books-ellipsis",
            Self::NoBooks => "home-no-books",
            Self::FolderMissing => "home-folder-missing",
            Self::OpenLibrary => "home-open-library-prompt",
        };
        l10n.t(key)
    }
}

pub(super) fn continue_cover_rect(r: Rect) -> Rect {
    Rect::new(r.x, r.y, r.h * 2 / 3, r.h)
}

pub(super) fn continue_cover_fit(rect: Rect) -> Fit {
    if crate::library::covers::needs_hero(rect.w.max(1) as u32, rect.h.max(1) as u32) { Fit::Hero } else { Fit::Cover }
}

/// Shared vertical rhythm for the portrait solo Continue reading showcase,
/// keeping `refresh_home` and `draw_continue_stacked` in lockstep.
struct StackedMetrics {
    pad_x: i32,
    pad_y: i32,
    section_h: i32,
    title_gap: i32,
    title_style: TextStyle,
    lh: i32,
    author_gap: i32,
    author_h: i32,
    author_style: TextStyle,
    /// Between the author and the slot under it.
    under_gap: i32,
    /// One slot line's height, and the synopsis' line height and style.
    slot_h: i32,
    synopsis_lh: i32,
    synopsis_style: TextStyle,
    cover_top_gap: i32,
    cover_bot_gap: i32,
    progress_h: i32,
}
impl StackedMetrics {
    fn for_theme(t: &Theme, narrow: bool) -> Self {
        let pad_x = t.mm(if narrow { 2.0 } else { 3.0 });
        let pad_y = t.mm(if narrow { 1.2 } else { 1.5 });
        let section_h = t.mm(2.6);
        let title_gap = t.mm(0.8);
        let title_style = if narrow { t.title } else { TextStyle::new(t.pt(14.4), Weight::SemiBold, Family::Serif) };
        let lh = title_style.line_height().round() as i32;
        let author_gap = t.mm(0.6);
        let author_h = t.mm(3.6);
        let author_style = if narrow { t.small.gray(INK2) } else { t.body.gray(INK2) };
        let under_gap = t.mm(0.6);
        let slot_h = t.mm(3.6);
        let synopsis_style = t.caption.gray(INK2);
        let synopsis_lh = synopsis_style.line_height().round() as i32;
        let cover_top_gap = t.mm(if narrow { 2.6 } else { 3.2 });
        let cover_bot_gap = t.mm(if narrow { 2.6 } else { 3.2 });
        let progress_h = t.mm(3.6);
        Self {
            pad_x,
            pad_y,
            section_h,
            title_gap,
            title_style,
            lh,
            author_gap,
            author_h,
            author_style,
            under_gap,
            slot_h,
            synopsis_lh,
            synopsis_style,
            cover_top_gap,
            cover_bot_gap,
            progress_h,
        }
    }
    /// The header above the cover, for an under-author slot `under_h` tall.
    /// The title's second line is always allowed for: only a draw can
    /// measure the title, and reserving it never overlaps.
    fn header(&self, under_h: i32) -> i32 {
        self.pad_y
            + self.section_h
            + self.title_gap
            + 2 * self.lh
            + self.author_gap
            + self.author_h
            + if under_h > 0 { self.under_gap + under_h } else { 0 }
            + self.cover_top_gap
    }
    /// Everything around the cover: the header, the rows and the bar.
    fn chrome(&self, under_h: i32, rows_h: i32) -> i32 {
        self.header(under_h) + self.cover_bot_gap + rows_h + self.progress_h + self.pad_y
    }
}

/// Home's Recent books row and shelf fill each column flush with the margins
/// (2:3 cover with 1-line title + 1-line author below).
pub(super) fn home_recent_cover_rect(grid: &Grid, cell: Rect, t: &Theme) -> Rect {
    let (w, h) = grid.base_cell_size();
    let cover_h = (h - t.mm(HOME_RECENT_LABELS_MM)).min(w * 3 / 2).max(1);
    let cover_w = (cover_h * 2 / 3).max(1);
    Rect::new(cell.x, cell.y, cover_w, cover_h)
}

/// The gap between Home's two bottom cards.
pub(super) const HOME_CARD_GAP_MM: f32 = 3.0;
/// A bottom card narrower than this (a 6" Kindle upright) shows its short
/// title, a little smaller.
pub(super) const HOME_CARD_NARROW_MM: f32 = 46.0;

/// Where a bottom card's icon and lines go, and its title's style.
pub(super) struct HomeCard {
    pub icon: Rect,
    pub title: Rect,
    pub subtitle: Rect,
    pub title_style: TextStyle,
    pub narrow: bool,
}
impl HomeCard {
    pub(super) fn at(t: &Theme, r: Rect) -> Self {
        let narrow = r.w < t.mm(HOME_CARD_NARROW_MM);
        let size = t.mm(5.2).min(r.h - t.mm(3.0));
        let icon = Rect::new(r.x + t.mm(2.8), r.y + (r.h - size) / 2, size, size);
        let text_x = icon.right() + t.mm(2.4);
        let text_w = (r.right() - t.mm(2.4) - text_x).max(0);
        let (title_h, gap, sub_h) = (t.mm(4.8), t.mm(0.45), t.mm(3.8));
        let y = r.y + (r.h - title_h - gap - sub_h) / 2;
        Self {
            icon,
            title: Rect::new(text_x, y, text_w, title_h),
            subtitle: Rect::new(text_x, y + title_h + gap, text_w, sub_h),
            title_style: TextStyle::new(t.pt(if narrow { 9.2 } else { 10.0 }), Weight::SemiBold, Family::Sans),
            narrow,
        }
    }
}

/// A card in Home's bottom row: icon, title and subtitle. No chevron, so two
/// fit side by side on a 6" Kindle: a narrow card shows the short title, and
/// a subtitle too long for the card gives way to `fallback`.
pub(super) fn draw_home_card(
    cx: &mut DrawCx,
    r: Rect,
    icon: Icon,
    (title, short): (&str, &str),
    (subtitle, fallback): (&str, String),
    pressed: bool,
) {
    let t = cx.theme;
    let (fg, sub_fg) = if pressed {
        cx.canvas.fill_rounded_rect(r, t.radius, INK_FILL);
        cx.hint(r, RefreshMode::Fast);
        (PAPER, PAPER)
    } else {
        cx.canvas.stroke_rounded_rect(r, t.radius, t.border as f32, INK);
        (INK, INK2)
    };
    let card = HomeCard::at(t, r);
    cx.icon(icon, card.icon, card.icon.w, fg);
    cx.line(if card.narrow { short } else { title }, card.title_style.gray(fg), card.title, HAlign::Left);
    let fits = cx.text.width(subtitle, t.small) <= card.subtitle.w as f32;
    cx.line(if fits { subtitle } else { &fallback }, t.small.gray(sub_fg), card.subtitle, HAlign::Left);
}

/// The Reading stats card's subtitle as of `today`: today's time, else this
/// week's. A summary from an earlier day or week counts for nothing there.
#[cfg(test)]
pub(super) fn stats_subtitle(
    summary: Option<&crate::stats::store::StatsSummary>,
    today: Option<crate::stats::Day>,
    l10n: L10n,
) -> String {
    stats_subtitles(summary, today, Goal::default(), l10n).0
}

/// The Reading stats card's subtitle and its short form as of `today`: with a
/// goal, today against it in the goal's measure (met, or under), else this
/// week's amount in that measure; with no goal, today's time, else this
/// week's. A summary from an earlier day or week counts for nothing there.
/// A page goal with a summary that has no page counts yet (one from before
/// pages were kept) shows the no-goal texts.
pub(super) fn stats_subtitles(
    summary: Option<&crate::stats::store::StatsSummary>,
    today: Option<crate::stats::Day>,
    goal: Goal,
    l10n: L10n,
) -> (String, String) {
    use crate::screens::stats::{short_duration, short_pages};
    use crate::stats::Day;
    let Some(summary) = summary else {
        let text = l10n.t("home-stats-none-yet").into_owned();
        return (text.clone(), text);
    };
    let on = |date: &str, day: Option<Day>| day.is_some() && Day::parse(date) == day;
    let read_today = on(&summary.date, today) && summary.today_secs > 0;
    let read_week = on(&summary.week_start, today.map(Day::monday)) && summary.week_secs > 0;
    let by_pages = goal.measure == Measure::Pages
        && goal.target > 0
        && (summary.today_pages.is_some() || summary.week_pages.is_some());
    if goal.target == 0 || !by_pages && goal.measure == Measure::Pages {
        let text = if read_today {
            l10n.fmt("home-stats-today", &[("duration", short_duration(summary.today_secs, l10n).into())])
        } else if read_week {
            l10n.fmt("home-stats-week", &[("duration", short_duration(summary.week_secs, l10n).into())])
        } else {
            l10n.t("home-stats-none-week").into_owned()
        };
        return (text.clone(), text);
    }
    if read_today {
        return goal_texts(summary, goal, l10n);
    }
    if read_week {
        if by_pages {
            // "1,000 pages this week" is too wide for a 6" Kindle upright:
            // the short form counts in compact pages, "1,000p this week".
            let pages = summary.week_pages.unwrap_or(0);
            let week = |amount: String| l10n.fmt("home-stats-pages-week", &[("amount", amount.into())]);
            let compact = l10n.fmt("stats-compact-pages", &[("pages", short_pages(pages, l10n).into())]);
            return (week(pages_text(pages, l10n)), week(compact));
        }
        let text = l10n.fmt("home-stats-week", &[("duration", short_duration(summary.week_secs, l10n).into())]);
        return (text.clone(), text);
    }
    let text = l10n.t("home-stats-none-week").into_owned();
    (text.clone(), text)
}

fn pages_text(n: u64, l10n: L10n) -> String {
    use crate::screens::stats::grouped;
    l10n.fmt("stats-pages", &[("count", n.into()), ("formatted", grouped(n, l10n).into())])
}

fn goal_texts(summary: &crate::stats::store::StatsSummary, goal: Goal, l10n: L10n) -> (String, String) {
    use crate::screens::stats::{grouped, short_duration, short_mins};
    let met = |amount: String| {
        (
            l10n.fmt("home-stats-goal-met", &[("amount", amount.into())]),
            l10n.t("home-stats-goal-met-short").into_owned(),
        )
    };
    let today = crate::stats::Totals {
        secs: summary.today_secs,
        pages: summary.today_pages.unwrap_or(0),
        ..Default::default()
    };
    match goal.measure {
        Measure::Time => {
            let done_mins = crate::stats::aggregate::mins(summary.today_secs);
            if goal.met(&today) {
                return met(short_duration(summary.today_secs, l10n));
            }
            let done = short_mins(done_mins, l10n);
            let goal_dur = short_mins(goal.target, l10n);
            let build = |id: &str| l10n.fmt(id, &[("done", done.clone().into()), ("goal", goal_dur.clone().into())]);
            (build("home-stats-goal-min"), build("home-stats-goal-min-short"))
        }
        Measure::Pages => {
            let done_pages = summary.today_pages.unwrap_or(0);
            if goal.met(&today) {
                return met(pages_text(done_pages, l10n));
            }
            let build = |id: &str| {
                l10n.fmt(
                    id,
                    &[
                        // The noun follows the goal: "1 / 50 pages today".
                        ("count", goal.target.into()),
                        ("done", grouped(done_pages, l10n).into()),
                        ("goal", grouped(goal.target, l10n).into()),
                    ],
                )
            };
            (build("home-stats-goal-pages-today"), build("home-stats-goal-pages-short"))
        }
    }
}

/// One-line notice bar in Home's reserved spot (crash notice or update notice).
pub(super) fn draw_notice_bar(cx: &mut DrawCx, message_text: &str, action: &str, r: Rect, pressed: bool) {
    let t = cx.theme;
    let (text, accent) = if pressed {
        cx.canvas.fill_rounded_rect(r, t.radius, INK_FILL);
        cx.hint(r, RefreshMode::Fast);
        (crate::ui::theme::PAPER, crate::ui::theme::PAPER)
    } else {
        cx.canvas.stroke_rounded_rect(r, t.radius, t.hairline as f32, LINE);
        cx.hint(r, RefreshMode::Ui);
        (INK2, INK)
    };
    let tight = r.w < t.mm(60.0);
    let inner = r.inset_xy(t.mm(if tight { 2.0 } else { 3.0 }), 0);
    let (msg_style, act_style) = if tight { (t.small, t.small.weight(Weight::SemiBold)) } else { (t.body, t.button) };
    let action_w = cx.text.width(action, act_style).ceil() as i32;
    let chevron = Rect::new(inner.right() - t.icon_small, inner.y, t.icon_small, inner.h);
    let label = Rect::new(chevron.x - t.mm(1.0) - action_w, inner.y, action_w + 1, inner.h);
    cx.line(action, act_style.gray(accent), label, HAlign::Left);
    cx.icon(Icon::ChevronRight, chevron, t.icon_small, accent);
    let gap = t.mm(if tight { 1.5 } else { 3.0 });
    let message = Rect { w: (label.x - gap - inner.x).max(0), ..inner };
    cx.line(message_text, msg_style.gray(text), message, HAlign::Left);
}

/// "Verso 0.3.0 is available · Update ›": one line in its reserved spot.
pub(super) fn draw_notice(cx: &mut DrawCx, offer: &Offer, from_file: bool, r: Rect, pressed: bool) {
    let version = offer.version.to_string();
    let msg = if from_file {
        cx.l10n.fmt("home-update-from-file", &[("version", version.into())])
    } else {
        cx.l10n.fmt("home-update-available", &[("version", version.into())])
    };
    draw_notice_bar(cx, &msg, &cx.l10n.t("home-update-action"), r, pressed);
}

/// Explanation sheet shown when tapping Home's crash notice.
pub(super) struct CrashSheet {
    pub sheet: Sheet,
    pub notice: crate::report::CrashNotice,
    pub body: Rect,
    pub ok: Button,
    l10n: L10n,
}

impl CrashSheet {
    pub(super) fn new(t: &Theme, screen: Rect, notice: crate::report::CrashNotice, l10n: L10n) -> Self {
        let sheet = Sheet::open(l10n.t("home-crash-title"), t.mm(68.0).min(screen.h), screen, t);
        let c = sheet.content(t);
        let mut ok = Button::new(l10n.t("common-ok"), ButtonKind::Primary);
        ok.place(Rect::new(c.x, c.bottom() - t.margin - t.button_h, c.w, t.button_h), t);
        let body = Rect { h: (ok.rect().y - c.y - t.mm(3.0)).max(0), ..c };
        Self { sheet, notice, body, ok, l10n }
    }

    pub(super) fn message(&self) -> String {
        format!(
            "{}\n{}\n\n{}",
            self.l10n.t("home-crash-saved-to"),
            self.notice.display_path(),
            self.l10n.t("home-crash-help"),
        )
    }

    pub(super) fn draw(&self, cx: &mut DrawCx) {
        self.sheet.draw(cx);
        cx.paragraph(&self.message(), cx.theme.small.gray(INK2), self.body, HAlign::Left);
        self.ok.draw(cx);
    }

    pub(super) fn on_gesture(&mut self, g: &Gesture) -> bool {
        self.sheet.on_gesture(g) || self.ok.on_gesture(g)
    }
}
