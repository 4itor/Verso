//! A lazy, disposable search projection of the cached index. Never opens books.
//!
//! Each available book gets folded title, authors, filename, series and genres
//! (the cleaned names Browse by shows, never raw tags or the sort title).
//! `sync` runs on the UI thread when Search opens, so it only rebuilds entries
//! whose signature changed and cleans or folds each repeated subject, author,
//! series or genre list once.
//!
//! A folder scope matches the subtree of its path, plus the store folder's
//! books when the tree hangs the store folder from the folder without it being
//! beneath it on disk (see `Collections::store_books_under`).
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use caseless::Caseless;
use unicode_normalization::UnicodeNormalization;

use super::collections::normalize_cow;
use super::sort::{self, Ranks, Sort};
use super::{Book, LibraryIndex, genres};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Collection {
        folder: PathBuf,
        /// The store folder's books, when the tree hangs the store folder
        /// from `folder` without it being beneath it on disk.
        store_books: Option<Arc<HashSet<PathBuf>>>,
    },
    /// A group of Browse by: its name, and its books' paths.
    Group(String, std::sync::Arc<std::collections::HashSet<PathBuf>>),
}

struct Entry {
    signature: u64,
    /// Set only when `book.path` wasn't already lexically normalized.
    normalized_path: Option<PathBuf>,
    /// Folded title, authors, filename, series and genres concatenated into
    /// one allocation, with each field's end byte offset in `ends`. The genres
    /// field joins cleaned names with `\n`, which a query can't hold.
    text: String,
    ends: [usize; 5],
}

impl Entry {
    fn field(&self, i: usize) -> &str {
        let start = if i == 0 { 0 } else { self.ends[i - 1] };
        &self.text[start..self.ends[i]]
    }

    fn contains(&self, query: &str) -> bool {
        (0..self.ends.len()).any(|i| self.field(i).contains(query))
    }
}

#[derive(Default)]
pub struct SearchCache {
    entries: HashMap<PathBuf, Entry>,
}

/// What search compares: lower case, without Latin, Greek and Cyrillic accents.
/// `transfer/page.html` has a copy of this; change both together.
pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    fold_unicode(text)
}

fn fold_unicode(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    // Accents go before case folding, which turns U+0345 (Greek iota subscript)
    // into a letter.
    for c in text.nfd().filter(|c| !is_accent(*c)).default_case_fold() {
        // Letters Unicode doesn't decompose.
        match c {
            'đ' | 'ð' => plain.push('d'),
            'ø' => plain.push('o'),
            'ł' => plain.push('l'),
            'ħ' => plain.push('h'),
            'ŧ' => plain.push('t'),
            'ı' => plain.push('i'),
            'æ' => plain.push_str("ae"),
            'œ' => plain.push_str("oe"),
            'þ' => plain.push_str("th"),
            _ => plain.push(c),
        }
    }
    // Recomposed so that 가 isn't found inside 각.
    plain.nfc().collect()
}

fn fold_into(text: &str, out: &mut String) {
    if text.is_ascii() {
        out.extend(text.bytes().map(|b| b.to_ascii_lowercase() as char));
    } else {
        out.push_str(&fold_unicode(text));
    }
}

fn fold_shared<'a>(cache: &'a mut HashMap<String, String>, text: &str) -> &'a str {
    if text.is_empty() {
        return "";
    }
    if !cache.contains_key(text) {
        cache.insert(text.to_owned(), fold(text));
    }
    cache[text].as_str()
}

/// Not every combining mark: dropping those would lose Hindi vowels and turn が
/// into か.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}')
}

impl SearchCache {
    pub fn sync(&mut self, index: &LibraryIndex) {
        let paths: std::collections::HashSet<_> = index.books.iter().filter(|b| b.available).map(|b| &b.path).collect();
        self.entries.retain(|path, _| paths.contains(path));
        // Subjects repeat across a library: each distinct one is cleaned once.
        let mut subjects: HashMap<&str, Vec<genres::Genre>> = HashMap::new();
        // Authors, series and genre lists repeat too: each is folded once.
        let mut folded: HashMap<String, String> = HashMap::new();
        for book in index.books.iter().filter(|b| b.available) {
            let m = &book.metadata;
            let filename = book.path.file_name().unwrap_or_default().to_string_lossy();
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            (&m.title, &m.authors, &filename, &m.series, &m.subjects).hash(&mut hash);
            let signature = hash.finish();
            if self.entries.get(&book.path).is_some_and(|e| e.signature == signature) {
                continue;
            }
            for subject in &m.subjects {
                subjects.entry(subject).or_insert_with(|| genres::subject(subject));
            }
            let genres = genres::merge(m.subjects.iter().map(|s| subjects[s.as_str()].as_slice()));
            let genres = genres.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join("\n");
            let mut text =
                String::with_capacity(m.title.len() + m.authors.len() + filename.len() + m.series.len() + genres.len());
            let mut ends = [0; 5];
            fold_into(&m.title, &mut text);
            ends[0] = text.len();
            text.push_str(fold_shared(&mut folded, &m.authors));
            ends[1] = text.len();
            fold_into(&filename, &mut text);
            ends[2] = text.len();
            text.push_str(fold_shared(&mut folded, &m.series));
            ends[3] = text.len();
            text.push_str(fold_shared(&mut folded, &genres));
            ends[4] = text.len();
            let normalized_path = match normalize_cow(&book.path) {
                std::borrow::Cow::Borrowed(_) => None,
                std::borrow::Cow::Owned(p) => Some(p),
            };
            self.entries.insert(book.path.clone(), Entry { signature, normalized_path, text, ends });
        }
    }

    /// `query` is folded once per edit, rather than once per candidate.
    pub fn matches(&self, book: &Book, query: &str, scope: &Scope) -> bool {
        book.available
            && self.entries.get(&book.path).is_some_and(|entry| {
                (match scope {
                    Scope::All => true,
                    Scope::Collection { folder, store_books } => {
                        entry.normalized_path.as_deref().unwrap_or(&book.path).starts_with(folder)
                            || store_books.as_ref().is_some_and(|paths| paths.contains(&book.path))
                    }
                    Scope::Group(_, paths) => paths.contains(&book.path),
                }) && (query.is_empty() || entry.contains(query))
            })
    }
}

/// Explicit opt-in diagnostic: runs before opening a platform or book engine.
/// Emits aggregate timings only; never emits paths, metadata or query text.
/// `ranks` is the opened order, for Recently read.
pub fn benchmark(index: &LibraryIndex, ranks: &Ranks) -> serde_json::Value {
    use std::time::Instant;
    fn rss() -> Option<u64> {
        std::fs::read_to_string("/proc/self/status")
            .ok()?
            .lines()
            .find(|line| line.starts_with("VmRSS:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    }
    fn percentile(values: &mut [f64], p: usize) -> f64 {
        values.sort_by(f64::total_cmp);
        values[(values.len() * p).div_ceil(100).saturating_sub(1)]
    }
    let before = rss();
    let started = Instant::now();
    let mut cache = SearchCache::default();
    cache.sync(index);
    let cache_ms = started.elapsed().as_secs_f64() * 1000.0;
    let after = rss();
    let bytes: usize = cache.entries.values().map(|e| e.text.len()).sum();
    let mut matching = Vec::new();
    let mut preparation = Vec::new();
    for _ in 0..32 {
        for query in ["", "e", "the", "ГРАФ", "Николай", "unlikely-needle-7654321"] {
            let started = Instant::now();
            let query = fold(query);
            let selected: Vec<_> = index.books.iter().filter(|b| cache.matches(b, &query, &Scope::All)).collect();
            matching.push(started.elapsed().as_secs_f64() * 1000.0);
            let mut books: Vec<_> = selected.into_iter().cloned().collect();
            sort::sort_books(&mut books, Sort::Title, ranks);
            std::hint::black_box(books);
            preparation.push(started.elapsed().as_secs_f64() * 1000.0);
        }
    }
    // Each sort over every book: building the kept keys, as a new index or
    // sort does; the whole order from them, as opening a folder does; and one
    // 12-book page, as the warm-up picks it.
    let all: Vec<usize> = (0..index.books.len()).filter(|&i| index.books[i].available).collect();
    let ranks = std::sync::Arc::new(ranks.clone());
    let mut sorts = serde_json::Map::new();
    for sort in Sort::ALL {
        let (mut building, mut ordering, mut paging) = (Vec::new(), Vec::new(), Vec::new());
        for round in 0..16 {
            let mut keys = sort::Keys::default();
            let started = Instant::now();
            keys.get(&index.books, sort, &ranks);
            building.push(started.elapsed().as_secs_f64() * 1000.0);
            let started = Instant::now();
            let mut order = all.clone();
            sort::order_by_keys(&index.books, keys.get(&index.books, sort, &ranks), &mut order);
            std::hint::black_box(order);
            ordering.push(started.elapsed().as_secs_f64() * 1000.0);
            let start = (round * 12 * 37) % all.len().max(1);
            let started = Instant::now();
            std::hint::black_box(sort::select_page(&index.books, all.clone(), start, start + 12, sort, &ranks));
            paging.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        sorts.insert(
            format!("{sort:?}"),
            serde_json::json!({
                "keys_p50_ms": percentile(&mut building, 50), "keys_p95_ms": percentile(&mut building, 95),
                "order_p50_ms": percentile(&mut ordering, 50), "order_p95_ms": percentile(&mut ordering, 95),
                "page_p50_ms": percentile(&mut paging, 50), "page_p95_ms": percentile(&mut paging, 95),
            }),
        );
    }
    serde_json::json!({
        "books": cache.entries.len(), "cache_ms": cache_ms, "folded_text_bytes": bytes,
        "rss_before_kib": before, "rss_cached_kib": after, "rss_after_queries_kib": rss(),
        "queries": matching.len(), "matching_p50_ms": percentile(&mut matching,50),
        "matching_p95_ms": percentile(&mut matching,95),
        "preparation_p50_ms": percentile(&mut preparation,50),
        "preparation_p95_ms": percentile(&mut preparation,95),
        "sorts": sorts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::selection_tests::book;

    #[test]
    fn unicode_fields_and_literal_substrings() {
        let mut b = book(0);
        b.path = "/books/Греция-final.EPUB".into();
        b.metadata.title =
            "ЛЕГЕНДЫ Café Straße Σίσυφος ᾠδή ёлка Đi tìm lẽ sống İstanbul Kırmızı Smørrebrød Łódź が 각 किताब".into();
        b.metadata.authors = "Николай Кун".into();
        let index = LibraryIndex { books: vec![b.clone()], ..Default::default() };
        let mut cache = SearchCache::default();
        cache.sync(&index);
        for q in ["легенды", "КУН", "греция-FINAL.epub", "STRASSE", "  "] {
            assert!(cache.matches(&b, &fold(q.trim()), &Scope::All), "{q}");
        }
        // Accents don't matter, typed, missing or decomposed.
        for q in [
            "cafe",
            "café",
            "cafe\u{301}",
            "елка",
            "ЁЛКА",
            "ΣΊΣΥΦΟΣ",
            "σισυφος",
            "ωδη",
            "di tim le song",
            "Đi tìm",
            "ĐI TI\u{300}M",
            "istanbul kirmizi",
            "İSTANBUL",
            "Kırmızı",
            "smorrebrod",
            "SMØRREBRØD",
            "lodz",
            "Łódź",
            "が",
            "か\u{3099}",
            "각",
            "किताब",
        ] {
            assert!(cache.matches(&b, &fold(q), &Scope::All), "{q}");
        }
        // In other scripts marks are letters: か, 가 and Hindi without its vowel.
        for q in ["легенды кун", "か", "가", "कताब", "[.*]"] {
            assert!(!cache.matches(&b, &fold(q), &Scope::All), "{q}");
        }
    }

    #[test]
    fn series_and_cleaned_genres_but_not_dropped_tags() {
        let mut b = book(0);
        b.metadata.series = "Mistborn".into();
        b.metadata.subjects = vec!["Fiction / Fantasy / Epic".into(), "Retail".into()];
        let index = LibraryIndex { books: vec![b.clone()], ..Default::default() };
        let mut cache = SearchCache::default();
        cache.sync(&index);
        for (q, found) in [("mistborn", true), ("FANTASY", true), ("retail", false), ("epic", false)] {
            assert_eq!(cache.matches(&b, &fold(q), &Scope::All), found, "{q}");
        }
    }

    #[test]
    fn recursive_component_scope_and_snapshot_changes() {
        let mut b = book(0);
        b.path = "/books/Fiction/Nested/a.epub".into();
        let mut index = LibraryIndex { books: vec![b.clone()], ..Default::default() };
        let mut cache = SearchCache::default();
        cache.sync(&index);
        let scope = Scope::Collection { folder: "/books/Fiction".into(), store_books: None };
        assert!(cache.matches(&b, "", &scope));
        assert!(!cache.matches(&b, "", &Scope::Collection { folder: "/books/Fict".into(), store_books: None }));
        index.books[0].metadata.title = "Changed".into();
        cache.sync(&index);
        assert!(cache.matches(&b, "changed", &scope));
        assert!(!cache.matches(&b, "title", &scope));
        index.books[0].metadata.series = "Dune".into();
        cache.sync(&index);
        assert!(cache.matches(&b, "dune", &scope));
        index.books[0].path = "/books/Fiction-other/a.epub".into();
        cache.sync(&index);
        assert!(!cache.matches(&index.books[0], "", &scope));
        assert!(!cache.matches(&b, "", &scope));
        index.books[0].available = false;
        cache.sync(&index);
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn folder_scope_picks_the_store_folders_books_by_the_tree() {
        use crate::library::collections::Collections;
        use std::path::Path;
        let index = LibraryIndex {
            books: [
                ("0", "/books/loose.epub"),
                ("1", "/books/Fiction/nested.epub"),
                ("2", "/store/extensionless"),
                ("3", "/other/stray.epub"),
            ]
            .iter()
            .map(|(id, path)| {
                let mut b = book(0);
                b.id = (*id).to_string();
                b.path = (*path).into();
                b
            })
            .collect(),
            ..Default::default()
        };
        // The single root's tree hangs the store folder, outside it on disk.
        let collections = Collections::with_store_books(&index, &["/books".into()], Some(Path::new("/store")));
        assert_eq!(collections.book_count(Some(Path::new("/books"))), 3);
        let mut cache = SearchCache::default();
        cache.sync(&index);
        let scope = |folder: &str| Scope::Collection {
            folder: folder.into(),
            store_books: collections.store_books_under(Path::new(folder), &index),
        };
        let find = |id: &str| index.books.iter().find(|b| b.id == id).unwrap();
        // The root's scope picks what its counts include, store books too.
        let root = scope("/books");
        assert!(cache.matches(find("0"), "", &root) && cache.matches(find("1"), "", &root));
        assert!(cache.matches(find("2"), "", &root), "the store folder's books count in the root");
        assert!(!cache.matches(find("3"), "", &root), "a book outside every root stays out");
        // The store folder itself holds exactly its books.
        let store = scope("/store");
        assert!(cache.matches(find("2"), "", &store));
        assert!(!cache.matches(find("0"), "", &store) && !cache.matches(find("1"), "", &store));
        // An ordinary folder stays prefix-only.
        let fiction = scope("/books/Fiction");
        assert!(cache.matches(find("1"), "", &fiction));
        assert!(!cache.matches(find("0"), "", &fiction) && !cache.matches(find("2"), "", &fiction));
    }

    #[test]
    fn ascii_fold_matches_full_unicode_path() {
        let all_ascii: String = (0u8..=127).map(char::from).collect();
        assert_eq!(fold(&all_ascii), fold_unicode(&all_ascii));
        for b in 0u8..=127 {
            let s = String::from(char::from(b));
            assert_eq!(fold(&s), fold_unicode(&s), "byte {b:#04x}");
        }
    }

    #[test]
    fn query_does_not_match_across_adjacent_fields() {
        let mut b = book(0);
        b.metadata.title = "alpha".into();
        b.metadata.authors = "beta".into();
        b.path = "/books/gamma.epub".into();
        b.metadata.series = "delta".into();
        b.metadata.subjects = vec!["Fiction / Fantasy".into()];
        let index = LibraryIndex { books: vec![b.clone()], ..Default::default() };
        let mut cache = SearchCache::default();
        cache.sync(&index);
        for q in ["alpha", "beta", "gamma.epub", "delta", "fantasy"] {
            assert!(cache.matches(&b, q, &Scope::All), "{q}");
        }
        for q in ["alphabeta", "betagamma", "epubdelta", "deltafantasy"] {
            assert!(!cache.matches(&b, q, &Scope::All), "{q}");
        }
    }
}
