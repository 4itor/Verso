//! The Continue reading card's synopsis excerpt. Reading a book file never
//! runs on the UI thread, so a named thread reads the synopsis, cleans it to
//! plain text and saves it in the store; it wakes the UI with the text and
//! `Books::on_background` takes it in.
use crate::library::{self, Book, Stamp};
use crate::platform::Waker;
use crate::store::Store;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// The longest excerpt kept, on a char boundary: far more than the card
/// draws, and a bound on the saved file.
pub(super) const MAX_CHARS: usize = 1000;

/// A read running on its thread.
pub(super) struct Read {
    pub(super) id: String,
    pub(super) stamp: Stamp,
    rx: Receiver<String>,
}
impl Read {
    /// The text, when the thread is done; None while it still runs. A
    /// thread that ended without a result reads as an empty text, so the
    /// book is remembered as having no excerpt instead of being retried.
    pub(super) fn take(&mut self) -> Option<String> {
        match self.rx.try_recv() {
            Ok(text) => Some(text),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(String::new()),
        }
    }
}

/// Starts reading `book`'s synopsis on a thread of its own; None when the
/// thread can't start. The thread saves the record even when the text is
/// empty (an unreadable book or one without a synopsis), so the same id and
/// stamp is not read again in a loop.
pub(super) fn start(store: &Store, book: &Book, waker: &Waker) -> Option<Read> {
    let (tx, rx) = mpsc::channel();
    let (id, stamp, path) = (book.id.clone(), book.stamp.clone(), book.path.clone());
    let (store, waker) = (store.file_context(), waker.clone());
    let (read_id, read_stamp) = (id.clone(), stamp.clone());
    let spawned = std::thread::Builder::new().name("verso-home-synopsis".into()).spawn(move || {
        let text = library::read_synopsis(&path).ok().flatten().map(|t| plain(&t)).unwrap_or_default();
        if let Err(e) = store.save_home_synopsis(&read_id, &read_stamp, &text) {
            log::warn!("saving the Home synopsis excerpt: {e:#}");
        }
        if tx.send(text).is_ok() {
            waker.wake();
        }
    });
    match spawned {
        Ok(_) => Some(Read { id, stamp, rx }),
        Err(e) => {
            log::error!("reading a book's synopsis for Home: {e}");
            None
        }
    }
}

/// The synopsis as plain text: markup and entities gone (the synopsis
/// sheet's HTML through the dictionary's forgiving reader), whitespace
/// collapsed, capped at [`MAX_CHARS`] on a char boundary.
pub(super) fn plain(text: &str) -> String {
    let html = crate::screens::books::synopsis_html(text);
    let mut joined = String::new();
    for block in crate::dictionary::html_blocks(&html) {
        let text = block.text.trim();
        if text.is_empty() {
            continue;
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(text);
    }
    let collapsed = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    let capped: String = collapsed.chars().take(MAX_CHARS).collect();
    capped.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_excerpt_is_plain_collapsed_and_capped() {
        assert_eq!(plain("<p>A &amp; B</p><p>Second   line</p>"), "A & B Second line");
        assert_eq!(plain("Plain text\n\nwith paragraphs."), "Plain text with paragraphs.");
        assert_eq!(plain("<p></p>"), "");
        // The cap falls on a char boundary and leaves no trailing space.
        let capped = plain(&"word ".repeat(400));
        assert!(capped.chars().count() <= MAX_CHARS && capped.chars().count() > MAX_CHARS - 5);
        assert!(!capped.ends_with(' '));
        assert_eq!(plain(&"é".repeat(MAX_CHARS + 10)).chars().count(), MAX_CHARS);
    }
}
