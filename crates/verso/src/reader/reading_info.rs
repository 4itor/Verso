//! What Home shows about the page a book was left on without opening the
//! book: saved with each presented position (`BookState::reading_info`) and
//! copied into `home.json`. Counts and durations are kept as numbers and
//! worded when drawn, so a language change needs no reopening.
use serde::{Deserialize, Serialize};

/// Every field defaults: one added later must not make an older
/// `books/<id>.json` unreadable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingInfo {
    /// The chapter's name as the bars split it: the head gives way first.
    pub chapter_head: String,
    pub chapter_tail: String,
    /// Main pages left in the chapter.
    pub left: usize,
    pub chapter_page: String,
    pub page_total: String,
    pub book_page: Option<String>,
    pub chapter_minutes: Option<u64>,
    pub book_minutes: Option<u64>,
    /// The minutes come from a typical reading speed, not yet the reader's.
    pub estimated: bool,
}
impl ReadingInfo {
    /// Longest chapter part kept: `home.json` has a size limit, and some
    /// broken Contents hold whole paragraphs.
    pub const MAX_CHARS: usize = 512;

    /// These details, with what waits for the text map taken from `old`, an
    /// earlier save of the same position: closing a book before the map
    /// arrives must not lose them.
    pub fn or(mut self, old: &Self) -> Self {
        if self.book_minutes.is_none() {
            self.chapter_minutes = old.chapter_minutes;
            self.book_minutes = old.book_minutes;
            self.estimated = old.estimated;
        }
        self.book_page = self.book_page.or_else(|| old.book_page.clone());
        self
    }
}
