//! Settings → Library → *KOReader import* (progress and highlights): the
//! sheet that reads KOReader's data for the whole library, shows what it
//! found and imports it after the user confirms. The work runs on a
//! [`Job`] thread; nothing is written before *Import*. [`Flow`] is that
//! work without the sheet, which setup's From KOReader page also shows.
use std::borrow::Cow;

use crate::geom::Rect;
use crate::gfx::HAlign;
use crate::i18n::L10n;
use crate::koreader::bulk::{Event, ImportPhase, Imported, Job, Preview, Scan, UNREADABLE_SHOWN};
use crate::platform::Waker;
use crate::store::Store;
use crate::sync::service::Job as SyncJob;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, Sheet};

enum FlowError {
    Read,
    Import,
    Save { imported: Imported, error: String },
}

enum Stage {
    /// Books read so far, of the books to read (0 of 0 until the list is in).
    Scanning(usize, usize),
    Preview(Box<Scan>),
    /// Writing books' states or highlights: phase, done so far, of the phase's total.
    Importing(ImportPhase, usize, usize),
    /// What was imported.
    Done(Imported),
    /// What went wrong.
    Failed(FlowError),
}

/// The scan, the preview and the import, without the sheet: Settings'
/// sheet and setup's From KOReader page each drive one.
pub(crate) struct Flow {
    store: Store,
    waker: Waker,
    stage: Stage,
    job: Option<Job>,
}

impl Flow {
    /// Starts the scan. `open` is the book open in the reader: it's left out.
    pub(crate) fn scan(store: Store, waker: Waker, open: Option<String>) -> Self {
        let job = Job::scan(store.clone(), open, waker.clone());
        Self { store, waker, stage: Stage::Scanning(0, 0), job: Some(job) }
    }

    /// A preview with something to import.
    pub(crate) fn importable(&self) -> bool {
        matches!(&self.stage, Stage::Preview(scan) if scan.preview.importable())
    }

    pub(crate) fn importing(&self) -> bool {
        matches!(self.stage, Stage::Importing(..))
    }

    /// Finished: a preview, the import's result or an error.
    fn settled(&self) -> bool {
        matches!(self.stage, Stage::Preview(_) | Stage::Done(_) | Stage::Failed(_))
    }

    /// Imports what the preview shows.
    pub(crate) fn import(&mut self) {
        if !self.importable() {
            return;
        }
        let Stage::Preview(scan) = std::mem::replace(&mut self.stage, Stage::Importing(ImportPhase::Progress, 0, 0))
        else {
            return;
        };
        self.stage = if scan.preview.changes > 0 {
            Stage::Importing(ImportPhase::Progress, 0, scan.preview.changes)
        } else {
            Stage::Importing(ImportPhase::Highlights, 0, scan.preview.highlight_books + scan.preview.restyle_books)
        };
        self.job = Some(Job::import(self.store.clone(), *scan, self.waker.clone()));
    }

    /// Stops a scan; nothing was written.
    fn cancel(&mut self) {
        self.job = None;
    }

    /// Tells progress sync which books' highlights changed.
    fn mark_highlighted(&self, result: &Imported) {
        for book in &result.highlighted {
            self.store.sync().send(SyncJob::Annotated { book: book.clone() });
        }
    }

    fn apply(&mut self, event: Event, l10n: L10n) -> Option<String> {
        match event {
            Event::Scanning(done, total) => {
                self.stage = Stage::Scanning(done, total);
                None
            }
            Event::Scanned(scan) => {
                self.stage = Stage::Preview(scan);
                None
            }
            Event::Importing(phase, done, total) => {
                self.stage = Stage::Importing(phase, done, total);
                None
            }
            Event::Imported(result) => {
                self.mark_highlighted(&result);
                match result.error {
                    None => {
                        let text = imported_text(&result, l10n);
                        self.stage = Stage::Done(result);
                        Some(text)
                    }
                    Some(ref e) => {
                        log::error!("KOReader import: {e:#}");
                        let error = e.to_string();
                        let mut result = result;
                        result.error = None;
                        self.stage = Stage::Failed(FlowError::Save { imported: result, error });
                        None
                    }
                }
            }
        }
    }

    /// Takes the job's events: whether the stage or the progress changed,
    /// and what was imported once the import finished.
    pub(crate) fn on_background(&mut self, l10n: L10n) -> (bool, Option<String>) {
        let Some(job) = self.job.as_ref() else { return (false, None) };
        let finished = job.finished();
        let events = job.events();
        let (mut changed, mut imported) = (false, None);
        for event in events {
            changed = true;
            if let Some(text) = self.apply(event, l10n) {
                imported = Some(text);
            }
        }
        if finished {
            self.job = None;
            // The thread ended without its result: it couldn't start.
            match self.stage {
                Stage::Scanning(..) => self.stage = Stage::Failed(FlowError::Read),
                Stage::Importing(..) => self.stage = Stage::Failed(FlowError::Import),
                _ => {}
            }
            changed = true;
        }
        (changed, imported)
    }

    /// The main text and the note under it.
    pub(crate) fn text(&self, l10n: L10n) -> (String, Cow<'static, str>) {
        match &self.stage {
            Stage::Scanning(_, 0) => (l10n.t("ko-import-scanning").into_owned(), "".into()),
            Stage::Scanning(done, total) => (
                l10n.fmt("ko-import-scanning-progress", &[("done", (*done).into()), ("total", (*total).into())]),
                "".into(),
            ),
            Stage::Preview(scan) => preview_text(&scan.preview, l10n),
            Stage::Importing(phase, done, total) => {
                let id = match phase {
                    ImportPhase::Progress => "ko-import-importing-progress",
                    ImportPhase::Highlights => "ko-import-importing-highlights",
                };
                (l10n.fmt(id, &[("done", (*done).into()), ("total", (*total).into())]), "".into())
            }
            Stage::Done(imported) => (format!("{}.", imported_text(imported, l10n)), "".into()),
            Stage::Failed(FlowError::Read) => (l10n.t("ko-import-read-failed").into_owned(), "".into()),
            Stage::Failed(FlowError::Import) => (l10n.t("ko-import-failed").into_owned(), "".into()),
            Stage::Failed(FlowError::Save { imported, error }) => (
                l10n.fmt(
                    "ko-import-save-failed",
                    &[("imported", failed_text(imported, l10n).into()), ("error", error.as_str().into())],
                ),
                "".into(),
            ),
        }
    }

    /// The scan or the import is running.
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }

    #[cfg(test)]
    pub(crate) fn preview(&self) -> Option<&Preview> {
        match &self.stage {
            Stage::Preview(scan) => Some(&scan.preview),
            _ => None,
        }
    }
}

/// Quitting can drop the screen while the import writes. It finishes first,
/// and the result no one read still tells sync which highlights changed.
impl Drop for Flow {
    fn drop(&mut self) {
        if !self.importing() {
            return;
        }
        for event in self.job.take().map(|mut job| job.finish()).unwrap_or_default() {
            if let Event::Imported(result) = event {
                self.mark_highlighted(&result);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// Cancel the scan, or leave the preview without importing.
    Cancel,
    Import,
    Close,
}

/// What Settings does after a touch or a job event.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Close the sheet.
    Close,
    /// Close it and say how many books were imported.
    Imported(String),
}

pub struct ImportSheet {
    sheet: Sheet,
    flow: Flow,
    l10n: L10n,
    /// The text area above the buttons.
    body: Rect,
    buttons: Vec<(Button, Act)>,
}

impl ImportSheet {
    /// Opens the sheet and starts the scan. `open` is the book open in the
    /// reader under Settings: it's left out.
    pub fn open(t: &Theme, screen: Rect, store: Store, waker: Waker, open: Option<String>, l10n: L10n) -> Self {
        // Below the top bar, or the full height under it where a sliver of
        // the page would be left above it.
        let full = screen.h - t.top_bar;
        let height = if full - t.mm(80.0) < t.mm(19.0) { full } else { t.mm(80.0) };
        let sheet = Sheet::open(l10n.t("ko-import-title"), height, screen, t);
        let mut this =
            Self { sheet, flow: Flow::scan(store, waker, open), l10n, body: Rect::default(), buttons: Vec::new() };
        this.place(t);
        this
    }

    /// Lays out the buttons for the stage, and the text above them.
    fn place(&mut self, t: &Theme) {
        let l10n = self.l10n;
        let acts: Vec<(Cow<'static, str>, ButtonKind, Act)> = if self.flow.importable() {
            vec![
                (l10n.t("common-cancel"), ButtonKind::Secondary, Act::Cancel),
                (l10n.t("ko-import-action"), ButtonKind::Primary, Act::Import),
            ]
        } else if self.flow.importing() {
            Vec::new()
        } else if self.flow.settled() {
            vec![(l10n.t("common-ok"), ButtonKind::Primary, Act::Close)]
        } else {
            vec![(l10n.t("common-cancel"), ButtonKind::Secondary, Act::Cancel)]
        };
        let c = self.sheet.content(t);
        let y = c.bottom() - t.margin - t.button_h;
        let gap = t.mm(3.0);
        let n = acts.len().max(1) as i32;
        let w = (c.w - gap * (n - 1)) / n;
        self.buttons = acts
            .into_iter()
            .enumerate()
            .map(|(i, (label, kind, act))| {
                let mut b = Button::new(label, kind);
                b.place(Rect::new(c.x + i as i32 * (w + gap), y, w, t.button_h), t);
                (b, act)
            })
            .collect();
        self.body = Rect { h: (y - c.y - t.mm(3.0)).max(0), ..c };
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        self.sheet.draw(cx);
        let (text, note) = self.flow.text(cx.l10n);
        draw_text(cx, &text, &note, self.body);
        for (b, _) in &self.buttons {
            b.draw(cx);
        }
    }

    /// Touches go here first while the sheet is open. Nothing closes it
    /// while the import writes.
    pub fn on_gesture(&mut self, g: &Gesture, t: &Theme) -> Option<Outcome> {
        if self.flow.importing() {
            return None;
        }
        let act = if self.sheet.on_gesture(g) {
            Some(Act::Cancel)
        } else {
            self.buttons.iter_mut().find_map(|(b, act)| b.on_gesture(g).then_some(*act))
        };
        match act? {
            Act::Cancel | Act::Close => {
                self.flow.cancel();
                Some(Outcome::Close)
            }
            Act::Import => {
                self.flow.import();
                self.place(t);
                None
            }
        }
    }

    /// Takes the job's events. Some when the sheet should close; redraws
    /// when the stage or the progress changed (returns true in `changed`).
    pub fn on_background(&mut self, t: &Theme, changed: &mut bool) -> Option<Outcome> {
        let (moved, imported) = self.flow.on_background(self.l10n);
        *changed |= moved;
        if moved {
            self.place(t);
        }
        imported.map(Outcome::Imported)
    }

    #[cfg(test)]
    pub fn button(&self, label: &str) -> Option<Rect> {
        self.buttons.iter().find(|(b, _)| b.label == label).map(|(b, _)| b.rect())
    }

    /// The scan or the import is running (scripted screenshots wait).
    pub fn busy(&self) -> bool {
        self.flow.busy()
    }
}

/// A flow's text in `body`, with its note under it in small gray.
pub(crate) fn draw_text(cx: &mut DrawCx, text: &str, note: &str, b: Rect) {
    let t = cx.theme;
    // Paragraphs are centred in their rect: give each its own height.
    let (_, h) = cx.text.measure(text, t.body, Some(b.w as f32));
    let h = (h.ceil() as i32).min(b.h);
    cx.paragraph(text, t.body, Rect { h, ..b }, HAlign::Left);
    if !note.is_empty() {
        let y = b.y + h + t.mm(3.0);
        let (_, note_h) = cx.text.measure(note, t.small, Some(b.w as f32));
        let note_h = (note_h.ceil() as i32).min(b.bottom() - y).max(0);
        cx.paragraph(note, t.small.gray(INK2), Rect { y, h: note_h, ..b }, HAlign::Left);
    }
}

/// What a finished import says: "Imported KOReader progress for 3 books
/// and highlights for 2".
fn imported_text(i: &Imported, l10n: L10n) -> String {
    match (i.written, i.highlights_written) {
        (0, 0) => l10n.t("ko-import-done-none").into_owned(),
        (p, 0) => l10n.count("ko-import-done-progress", p),
        (0, h) => l10n.count("ko-import-done-highlights", h),
        (p, h) => l10n.fmt("ko-import-done-both", &[("progress", p.into()), ("highlights", h.into())]),
    }
}

/// What a stopped import got through: "Imported 3 of 5 books' progress".
fn failed_text(i: &Imported, l10n: L10n) -> String {
    let key = match (i.total > 0, i.highlights_total > 0) {
        (false, false) => return l10n.t("ko-import-done-none").into_owned(),
        (true, false) => "ko-import-partial-progress",
        (false, true) => "ko-import-partial-highlights",
        (true, true) => "ko-import-partial-both",
    };
    l10n.fmt(
        key,
        &[
            ("done", i.written.into()),
            ("total", i.total.into()),
            ("highlights-done", i.highlights_written.into()),
            ("highlights-total", i.highlights_total.into()),
        ],
    )
}

/// The preview: what the import will do, and the note under it.
fn preview_text(p: &Preview, l10n: L10n) -> (String, Cow<'static, str>) {
    let mut lines = Vec::new();
    if p.found() == 0 && p.open_skipped == 0 {
        // Restyles of earlier imports get no line of their own, but they
        // aren't "nothing found" either: the import is offered.
        if p.unreadable == 0 && p.highlight_books == 0 && p.restyle_books == 0 {
            return (l10n.t("ko-import-empty").into_owned(), l10n.t("ko-import-empty-note"));
        }
    } else {
        lines.push(l10n.count("ko-import-found-progress", p.found() + p.open_skipped));
    }
    for (count, key) in [
        (p.not_started, "ko-import-not-started"),
        (p.newer_in_koreader, "ko-import-newer-ko"),
        (p.newer_in_verso, "ko-import-newer-verso"),
        (p.up_to_date, "ko-import-up-to-date"),
        (p.open_skipped, "ko-import-open-skipped"),
    ] {
        if count > 0 {
            lines.push(l10n.count(key, count));
        }
    }
    match (p.finished, p.did_not_finish) {
        (0, 0) => {}
        (f, 0) => lines.push(l10n.count("ko-import-finished-only", f)),
        (0, d) => lines.push(l10n.count("ko-import-dnf-only", d)),
        (f, d) => lines.push(l10n.fmt("ko-import-finished-and-dnf", &[("finished", f.into()), ("dnf", d.into())])),
    }
    if p.highlight_books > 0 {
        let kinds: Vec<_> = [
            (p.highlights, "ko-import-hl-count"),
            (p.notes, "ko-import-note-count"),
            (p.bookmarks, "ko-import-bm-count"),
        ]
        .into_iter()
        .filter(|&(n, _)| n > 0)
        .map(|(n, key)| l10n.count(key, n))
        .collect();
        lines.push(l10n.fmt(
            "ko-import-with-highlights",
            &[("books", p.highlight_books.into()), ("kinds", kinds.join(", ").into())],
        ));
    }
    if p.unreadable > 0 {
        let names: Vec<_> =
            p.unreadable_books.iter().map(|b| b.file_name().unwrap_or_default().to_string_lossy()).collect();
        let more = p.unreadable - names.len().min(UNREADABLE_SHOWN);
        let names_joined = names.join(", ");
        let line = if more > 0 {
            l10n.fmt(
                "ko-import-unreadable-more",
                &[("count", p.unreadable.into()), ("names", names_joined.into()), ("more", more.into())],
            )
        } else {
            l10n.fmt("ko-import-unreadable", &[("count", p.unreadable.into()), ("names", names_joined.into())])
        };
        lines.push(line);
    }
    let note = if !p.importable() { l10n.t("ko-import-note-up-to-date") } else { l10n.t("ko-import-note-one-way") };
    (lines.join("\n"), note)
}

#[cfg(test)]
fn fullest_preview() -> Preview {
    Preview {
        not_started: 118,
        newer_in_koreader: 15,
        newer_in_verso: 8,
        up_to_date: 3,
        finished: 23,
        complete_only: 2,
        did_not_finish: 4,
        abandoned_only: 1,
        open_skipped: 1,
        unreadable: 5,
        unreadable_books: (0..3).map(|i| format!("/mnt/us/documents/A long book title {i}.epub").into()).collect(),
        changes: 133,
        highlight_books: 37,
        highlights: 412,
        notes: 58,
        bookmarks: 20,
        restyle_books: 0,
    }
}

/// The fullest preview's text and note (setup's page checks it fits).
#[cfg(test)]
pub(crate) fn fullest_text(l10n: L10n) -> (String, Cow<'static, str>) {
    preview_text(&fullest_preview(), l10n)
}

/// The preview with every line, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    let dir = std::env::temp_dir().join("verso-import-fit");
    let mut sheet = ImportSheet::open(t, screen, Store::at(dir), Waker::new(|| {}), None, l10n);
    sheet.flow.job = None;
    let mut scan = Scan::default();
    scan.preview = fullest_preview();
    sheet.flow.stage = Stage::Preview(Box::new(scan));
    sheet.place(t);
    let (main, note) = sheet.flow.text(l10n);
    let w = sheet.body.w;
    let needed =
        crate::ui::fit::text_h(text, &main, t.body, w) + t.mm(3.0) + crate::ui::fit::text_h(text, &note, t.small, w);
    let panel = sheet.sheet.rect();
    assert!(panel.y >= t.top_bar, "ImportSheet at {}x{}: the top bar stays visible", screen.w, screen.h);
    let buttons = sheet.buttons.iter().map(|(b, _)| b.rect());
    vec![crate::ui::fit::Parts::new("ImportSheet", panel, buttons).body(sheet.body, needed)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_text_names_counts_and_unreadable_books() {
        let l10n = L10n::default();
        let mut full = fullest_preview();
        let (text, note) = preview_text(&full, l10n);
        assert!(text.starts_with("KOReader progress found for 148 books:\n    118 not started in Verso\n"), "{text}");
        assert!(text.contains("    23 marked finished, 4 did not finish\n"), "{text}");
        assert!(text.contains("A long book title 2.epub and 2 more"), "{text}");
        assert!(text.contains("37 books with new highlights: 412 highlights, 58 notes, 20 bookmarks"), "{text}");
        assert!(note.contains("one way"));
        full.changes = 0;
        assert!(preview_text(&full, l10n).1.contains("one way"), "highlights alone import");
        full.highlight_books = 0;
        assert!(preview_text(&full, l10n).1.starts_with("Nothing to import"));
        assert_eq!(preview_text(&Preview::default(), l10n).0, "No KOReader progress or highlights found.");
        let restyles = Preview { restyle_books: 1, ..Default::default() };
        assert_eq!(
            preview_text(&restyles, l10n),
            (String::new(), "Imported one way; KOReader's files aren't changed.".into())
        );
        let only = Preview { highlight_books: 1, notes: 1, ..Default::default() };
        assert_eq!(preview_text(&only, l10n).0, "1 book with new highlights: 1 note");
    }

    #[test]
    fn importing_progress_uses_phase_specific_wording_and_preview_denominators() {
        let l10n = L10n::default();
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().to_path_buf());
        let mut scan = Scan::default();
        scan.preview = Preview { changes: 26, highlight_books: 22, ..Default::default() };
        let mut flow =
            Flow { store: store.clone(), waker: Waker::new(|| {}), stage: Stage::Preview(Box::new(scan)), job: None };

        // Starting import from progress + highlights begins in the progress phase with the preview's changes count.
        flow.import();
        assert!(flow.importing());
        assert_eq!(flow.text(l10n), ("Importing progress… 0 of 26".into(), "".into()));
        flow.job = None;

        // Progress updates reflect each phase and its own denominator.
        assert_eq!(flow.apply(Event::Importing(ImportPhase::Progress, 12, 26), l10n), None);
        assert_eq!(flow.text(l10n), ("Importing progress… 12 of 26".into(), "".into()));
        assert_eq!(flow.apply(Event::Importing(ImportPhase::Highlights, 0, 22), l10n), None);
        assert_eq!(flow.text(l10n), ("Importing highlights… 0 of 22".into(), "".into()));
        assert_eq!(flow.apply(Event::Importing(ImportPhase::Highlights, 22, 22), l10n), None);
        assert_eq!(flow.text(l10n), ("Importing highlights… 22 of 22".into(), "".into()));

        let done = flow.apply(
            Event::Imported(Imported {
                written: 26,
                total: 26,
                highlights_written: 22,
                highlights_total: 22,
                highlighted: Vec::new(),
                error: None,
            }),
            l10n,
        );
        assert!(!flow.importing());
        assert_eq!(done.as_deref(), Some("Imported KOReader progress for 26 books and highlights for 22"));

        // Highlights-only preview starts directly in the highlights phase.
        let mut hl_scan = Scan::default();
        hl_scan.preview = Preview { highlight_books: 4, highlights: 9, ..Default::default() };
        let mut hl_flow = Flow { store, waker: Waker::new(|| {}), stage: Stage::Preview(Box::new(hl_scan)), job: None };
        hl_flow.import();
        assert_eq!(hl_flow.text(l10n), ("Importing highlights… 0 of 4".into(), "".into()));
        hl_flow.job = None;
    }

    /// The books a bulk import highlighted are marked for sync, with sync
    /// Off too, also when the screen goes (Verso quits) before reading the
    /// result.
    #[test]
    fn a_bulk_import_marks_the_books_whose_highlights_changed() {
        use crate::sync::clippings::ClippingsState;
        use crate::sync::service::tests::setup_with;
        let t = setup_with(None, Box::new(|_, _, _| Ok(None)));
        let store = Store::at(t.data.clone()).with_sync(t.service.clone());
        let imported = |book: &str| {
            Event::Imported(Imported {
                written: 0,
                total: 0,
                highlights_written: 1,
                highlights_total: 1,
                highlighted: vec![book.into()],
                error: None,
            })
        };
        let flow = |job| Flow {
            store: store.clone(),
            waker: Waker::new(|| {}),
            stage: Stage::Importing(ImportPhase::Highlights, 0, 1),
            job,
        };
        let due = || {
            t.service.wait_idle();
            let state = ClippingsState::load(&ClippingsState::path(&t.data)).unwrap();
            state.due.into_iter().collect::<Vec<_>>()
        };
        flow(None).apply(imported("a"), L10n::default());
        assert_eq!(due(), ["a"]);
        drop(flow(Some(Job::ended_with(imported("b")))));
        assert_eq!(due(), ["a", "b"]);
    }
}
