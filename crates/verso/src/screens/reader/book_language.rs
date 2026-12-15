//! The open book's language for dictionary sets and word forms: a reliable
//! detection from the book's text, else the EPUB tag. Detection runs once
//! per open on its own thread, never on the UI thread. The reader's side:
//! `detected_language`, `book_language`, `start_language_detection`,
//! `receive_language`.
use super::*;
use crate::library::language::{self, DetectedLanguage};
use crate::platform::Waker;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

#[derive(Default)]
pub(super) struct BookLanguage {
    /// The EPUB language tag from the library metadata.
    pub tag: String,
    /// The library's title, which decides the script of an untagged book
    /// as on opening and in pre-layout (the engine's title can differ).
    pub title: String,
    /// The language detected from the book's text, saved or just detected.
    pub detected: Option<DetectedLanguage>,
    /// When to detect the language in the background: with the dictionary
    /// warm-up, once per open book that has no current detection.
    pub detect_at: Option<Instant>,
    /// The running detection's result.
    running: Option<Receiver<anyhow::Result<DetectedLanguage>>>,
    /// The detected language promoted shaping to `Full` or flipped the
    /// two-page decision: relayout once any active layout or text-settings
    /// preview finishes.
    pub pending_relayout: bool,
}

impl BookLanguage {
    pub fn resolve(&self) -> String {
        language::resolve(&self.tag, self.detected.as_ref())
    }
    pub fn needs_detection(&self) -> bool {
        language::needs_detection(self.detected.as_ref())
    }
    /// A detection is due or running.
    pub fn busy(&self) -> bool {
        self.detect_at.is_some() || self.running.is_some()
    }
    #[cfg(test)]
    pub fn running(&self) -> bool {
        self.running.is_some()
    }
    /// Detects the language of the book at `path` on a background thread,
    /// unless one runs or the saved result is current; `waker` wakes the UI
    /// thread when it's done.
    pub fn start(&mut self, path: PathBuf, waker: Waker) {
        if self.running.is_some() || !self.needs_detection() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("verso-language".into()).spawn(move || {
            let started = Instant::now();
            let result = language::detect_book(&path);
            match &result {
                Ok(d) => log::info!(
                    "language detection: {:?} reliable={} elapsed_us={}",
                    d.code,
                    d.reliable,
                    started.elapsed().as_micros()
                ),
                Err(e) => log::warn!("language detection: {e:#}"),
            }
            let _ = tx.send(result);
            waker.wake();
        });
        match spawned {
            Ok(_) => self.running = Some(rx),
            Err(e) => log::warn!("starting language detection: {e}"),
        }
    }
    /// The finished detection, once. An unreadable book gives none and
    /// keeps its tag. The caller saves and sets it.
    pub fn receive(&mut self) -> Option<DetectedLanguage> {
        let rx = self.running.as_ref()?;
        match rx.try_recv() {
            Ok(result) => {
                self.running = None;
                result.ok()
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.running = None;
                None
            }
        }
    }
}

impl Reader {
    /// The language saved in the book's state, if any.
    pub fn detected_language(&mut self, detected: Option<DetectedLanguage>) {
        self.language.detected = detected;
    }
    /// The book language for dictionary sets and word forms: a reliable
    /// detection, else the tag.
    pub(super) fn book_language(&self) -> String {
        self.language.resolve()
    }
    /// Detects the book's language on a background thread; the result
    /// arrives in `on_background` and is saved with the reading state.
    pub(super) fn start_language_detection(&mut self) {
        let Some(path) = self.book_path.clone() else { return };
        self.language.start(path, self.worker.waker());
    }
    /// The book's effective shaping (`Light` → `Full` for RTL/complex scripts).
    pub(super) fn effective_shaping(&self) -> crate::document::TextShaping {
        crate::document::effective_shaping(self.settings.text_shaping, &self.book_language(), &self.language.title)
    }
    /// Relayouts in `Full` once language detection promoted shaping, or
    /// with the new direction once detection flipped the two-page
    /// decision, once no layout is under way and no text settings are
    /// being tried. It goes through `relayout` like a settings change (a
    /// jump in flight becomes the pending position); the full
    /// `send_layout` clears the flag.
    pub(super) fn maybe_language_relayout(&mut self) {
        if self.language.pending_relayout && !self.trying_text() && !self.layout.busy() {
            self.relayout();
        }
    }
    pub(super) fn receive_language(&mut self) {
        let Some(detected) = self.language.receive() else { return };
        self.persistence.save_language(detected.clone());
        let before = self.book_language();
        let before_shaping = self.effective_shaping();
        let before_two_pages = self.two_pages_now();
        self.language.detected = Some(detected);
        self.sync_overlay_rtl();
        // The warm-up (or a lookup) already ran with the tag:
        // warm the detected language's word forms instead.
        if self.book_language() != before && self.dictionary_prepare_at.is_none() && self.dictionary.is_some() {
            let selection = self.dictionary_selection(&self.store.book(&self.id));
            self.dictionary_service().prepare(selection);
        }
        if self.pdf.is_none()
            && (self.effective_shaping() != before_shaping || self.two_pages_now() != before_two_pages)
        {
            self.language.pending_relayout = true;
            self.maybe_language_relayout();
        }
    }
}
