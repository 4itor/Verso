//! Highlights as CrossPoint Sync clippings, which Readest takes too: what a
//! highlight becomes on the wire, how a book's items differ from what was
//! sent, batching, and `sync-clippings.json` ([`ClippingsState`]), the file beside
//! `sync-state.json` that the sync thread alone owns.
//!
//! An item's id hashes the highlight's `created` time and start position,
//! so editing a note or colour (a new annotation record) keeps the id and
//! only changes the digest stored in `sent`. A re-located highlight gets a
//! new id. The server never brings back an id deleted on it, so an id in a
//! book's `removed` set is never reused: the builder adds a counter until
//! the id is fresh. Only highlights with a quotation are built; bookmarks
//! and empty quotations are skipped, and two records giving the same id
//! (a KOReader re-import of a changed entry) keep the later one.
//!
//! Readest gets no note or colour, as it drops them. It finds the text by
//! code-point offsets in the chapter's body (`library::epub::offsets`);
//! they are attached to a new or changed upsert when the book file can
//! resolve them, and stay out of the digest so a missing file doesn't make it look changed.
use super::Key;
use crate::annotations::{Annotation, Kind, digest as sha256_hex};
use crate::opds::feed::cap_bytes;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// The most bytes of an item's `text`. Below the hosted server's 4096:
/// older self-hosted builds enforce 2048, and one too-long item fails its
/// whole batch.
const TEXT_BYTES: usize = 2048;
/// The most bytes of an item's `text` for Readest, whose limit is 4096.
const READEST_TEXT_BYTES: usize = 4096;
/// The most bytes of an item's `note`.
const NOTE_BYTES: usize = 4096;
/// The most UTF-16 units of an item's `chapter`: Readest cuts it there, and
/// would split a character past 16 bits into halves its database can't store.
const CHAPTER_UNITS: usize = 64;
/// The most items in one batch.
const MAX_BATCH_ITEMS: usize = 50;
/// The most JSON bytes in one batch, wrapper included.
const MAX_BATCH_BYTES: usize = 64 * 1024;
/// `{"items":[]}`: the batch wrapper the items' bytes sit inside.
const BATCH_OVERHEAD: usize = "{\"items\":[]}".len();

/// One clipping on the wire: a highlight to upsert, or a removal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Item {
    Upsert {
        id: String,
        /// The start XPointer's `DocFragment[N]` as `N - 1`, clamped at 0.
        spine: u32,
        /// The annotation's start XPointer, off the wire: Readest's offsets
        /// resolve it from the EPUB.
        #[serde(skip)]
        start: String,
        text: String,
        /// Always sent (null when there is none): an omitted note would
        /// keep the server's.
        note: Option<String>,
        /// The colour's name in lower case, as KOReader sends it.
        color: String,
        chapter: String,
        /// `created` as Unix seconds; 0 is read by the server as "now". The
        /// server refuses the whole batch when it doesn't fit 32 bits.
        created_at: u64,
        /// Readest's code-point offsets in the section's body, when the book
        /// file resolved them; only Readest sends these.
        #[serde(skip_serializing_if = "Option::is_none")]
        start_offset: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        end_offset: Option<u32>,
    },
    Removal {
        id: String,
        deleted: u32,
    },
}
impl Item {
    /// A removal of the clipping `id`.
    pub fn removal(id: impl Into<String>) -> Self {
        Self::Removal { id: id.into(), deleted: 1 }
    }
    pub fn id(&self) -> &str {
        match self {
            Self::Upsert { id, .. } | Self::Removal { id, .. } => id,
        }
    }
    /// The start XPointer and sent text of an upsert, for Readest's offsets.
    pub fn offset_request(&self) -> Option<(&str, &str)> {
        match self {
            Self::Upsert { start, text, .. } => Some((start, text)),
            Self::Removal { .. } => None,
        }
    }
    /// Sets an upsert's Readest offsets, or leaves both out with `None`.
    pub fn set_offsets(&mut self, offsets: Option<(u32, u32)>) {
        if let Self::Upsert { start_offset, end_offset, .. } = self {
            let (start, end) = offsets.map_or((None, None), |(start, end)| (Some(start), Some(end)));
            *start_offset = start;
            *end_offset = end;
        }
    }
}

/// The items for a book's annotations, in order, deduplicated by id with
/// the later record winning. Ids in `removed` (deleted on the server) are
/// never reused. `readest`: Readest takes longer text and drops notes and
/// colours, so those stay here and changing them sends nothing.
pub fn build_items(annotations: &[Annotation], removed: Option<&BTreeSet<String>>, readest: bool) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for annotation in annotations {
        let Some(item) = build_item(annotation, removed, readest) else { continue };
        match positions.get(item.id()) {
            Some(&index) => items[index] = item,
            None => {
                positions.insert(item.id().to_owned(), items.len());
                items.push(item);
            }
        }
    }
    items
}

fn build_item(annotation: &Annotation, removed: Option<&BTreeSet<String>>, readest: bool) -> Option<Item> {
    if annotation.kind != Kind::Highlight || annotation.quotation.is_empty() {
        return None;
    }
    Some(Item::Upsert {
        id: clipping_id(&annotation.created, &annotation.range.start.0, removed),
        spine: spine_of(&annotation.range.start.0),
        start: annotation.range.start.0.clone(),
        text: cap_bytes(&annotation.quotation, if readest { READEST_TEXT_BYTES } else { TEXT_BYTES }).to_owned(),
        note: (annotation.note.as_deref()).filter(|_| !readest).map(|note| cap_bytes(note, NOTE_BYTES).to_owned()),
        color: if readest { "yellow".into() } else { annotation.color.name().to_lowercase() },
        chapter: cap_utf16(&annotation.chapter, CHAPTER_UNITS),
        created_at: crate::clock::parse_utc(&annotation.created)
            .or_else(|| crate::clock::parse_local(&annotation.created))
            .filter(|&at| at <= u64::from(u32::MAX))
            .unwrap_or(0),
        start_offset: None,
        end_offset: None,
    })
}

/// The start of `text` that fits in `units` UTF-16 units.
fn cap_utf16(text: &str, units: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= units
        })
        .collect()
}

/// `"verso-"` plus the first 16 hex of the SHA-256 of `created`, the start
/// position and (only when needed to dodge a removed id) a counter.
fn clipping_id(created: &str, start: &str, removed: Option<&BTreeSet<String>>) -> String {
    let mut counter: Option<u64> = None;
    loop {
        let material = match counter {
            None => format!("{created}\n{start}"),
            Some(counter) => format!("{created}\n{start}\n{counter}"),
        };
        let id = format!("verso-{}", short_hash(material.as_bytes()));
        if !removed.is_some_and(|removed| removed.contains(&id)) {
            return id;
        }
        counter = Some(counter.map_or(1, |counter| counter + 1));
    }
}

/// The `DocFragment[N]` in an XPointer as `N - 1`, clamped at 0; 0 when
/// there is none (or it holds no number).
fn spine_of(start: &str) -> u32 {
    start
        .split("DocFragment[")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .and_then(|digits| digits.parse::<u64>().ok())
        .and_then(|n| n.checked_sub(1))
        .map_or(0, |n| n.min(u64::from(u32::MAX)) as u32)
}

/// The first 16 hex of the SHA-256 of `bytes`.
fn short_hash(bytes: &[u8]) -> String {
    sha256_hex(bytes).chars().take(16).collect()
}

/// The fields of an upsert the digest covers: its wire JSON without the
/// offsets (which depend on the book file and mustn't make it look changed
/// when the file is unavailable), in the same order as `Item::Upsert`.
#[derive(Serialize)]
struct DigestUpsert<'a> {
    id: &'a str,
    spine: u32,
    text: &'a str,
    note: &'a Option<String>,
    color: &'a str,
    chapter: &'a str,
    created_at: u64,
}

/// The digest stored in [`Sent`] for an item: the first 16 hex of the
/// SHA-256 of its JSON, without the offsets. Items of other presets have no
/// offsets, so their digests stay byte-identical.
fn digest(item: &Item) -> String {
    let bytes = match item {
        Item::Upsert { id, spine, text, note, color, chapter, created_at, .. } => serde_json::to_vec(&DigestUpsert {
            id: id.as_str(),
            spine: *spine,
            text: text.as_str(),
            note,
            color: color.as_str(),
            chapter: chapter.as_str(),
            created_at: *created_at,
        }),
        Item::Removal { .. } => serde_json::to_vec(item),
    };
    short_hash(&bytes.unwrap_or_default())
}

/// What a book's send still owes the server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    /// New or changed items, in the order built.
    pub upserts: Vec<Item>,
    /// Ids sent before that are no longer present, sorted.
    pub removals: Vec<String>,
}

/// Diffs `items` against the digests already `sent` for the book: new or
/// changed digests are upserts, sent ids no longer present are removals.
pub fn diff(items: Vec<Item>, sent: &BTreeMap<String, String>) -> Diff {
    let mut upserts = Vec::new();
    let mut present = BTreeSet::new();
    for item in items {
        present.insert(item.id().to_owned());
        if sent.get(item.id()).is_none_or(|stored| stored != &digest(&item)) {
            upserts.push(item);
        }
    }
    let removals = sent.keys().filter(|id| !present.contains(id.as_str())).cloned().collect();
    Diff { upserts, removals }
}

/// Splits `items` into batches of at most [`MAX_BATCH_ITEMS`] items and
/// [`MAX_BATCH_BYTES`] of JSON, counting the serialized batch exactly.
pub fn batches(items: impl IntoIterator<Item = Item>) -> Vec<Vec<Item>> {
    let mut batches = Vec::new();
    let mut batch: Vec<Item> = Vec::new();
    let mut bytes = BATCH_OVERHEAD;
    for item in items {
        let len = serde_json::to_vec(&item).map_or(0, |json| json.len());
        let comma = usize::from(!batch.is_empty());
        if !batch.is_empty() && (batch.len() >= MAX_BATCH_ITEMS || bytes.saturating_add(comma + len) > MAX_BATCH_BYTES)
        {
            batches.push(std::mem::take(&mut batch));
            bytes = BATCH_OVERHEAD;
        }
        bytes += len + usize::from(!batch.is_empty());
        batch.push(item);
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    batches
}

/// `sync-clippings.json`.
pub const FILE: &str = "sync-clippings.json";

/// What was sent for one book, under one key and `annotation_id`: clipping
/// id to the digest of the item's JSON. A book whose key or `annotation_id`
/// differs starts over (no removals are sent for the old one).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sent {
    pub key: Key,
    pub annotation_id: String,
    pub digests: BTreeMap<String, String>,
}

/// `sync-clippings.json`: what highlights were sent, which ids were removed
/// on the server (never reused), which books changed since their last send
/// (`due`, not scoped to a login), and whether the server takes clippings
/// at all. A missing or broken file loads empty (a broken one set aside as
/// `.bad`), as `sync-state.json` does; everything here can be rebuilt.
/// Saved twice per book sent (before and after), not per batch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClippingsState {
    /// The `Login::account` the rest (except `due`) belongs to.
    pub login: String,
    pub sent: BTreeMap<String, Sent>,
    pub removed: BTreeMap<String, BTreeSet<String>>,
    /// Books whose highlights changed since their last send.
    pub due: BTreeSet<String>,
    /// Books that left `due` because the server refused a batch (403, or
    /// 400 from Readest): due again when they change or at the next
    /// *Sync now*.
    pub refused: BTreeSet<String>,
    /// The server has no usable clippings API.
    pub unsupported: bool,
    /// The switch-on backfill (marking every library book due) ran.
    pub backfilled: bool,
}

impl ClippingsState {
    pub fn path(data: &Path) -> PathBuf {
        data.join(FILE)
    }
    /// The saved state, or an empty one. A file that can't be read is an
    /// error, as with `sync-state.json`.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        Ok(crate::store::read_to_edit(path)?.unwrap_or_default())
    }
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        crate::store::atomic(path, self)
    }
    /// Scopes `sent`, `removed`, `refused`, `unsupported` and `backfilled`
    /// to `login`, clearing them when it changes and keeping `due`. Returns
    /// `true` when anything scoped was cleared; otherwise the new login is
    /// saved with the next change.
    pub fn for_login(&mut self, login: &str) -> bool {
        if self.login == login {
            return false;
        }
        self.login = login.to_owned();
        let cleared = !self.sent.is_empty()
            || !self.removed.is_empty()
            || !self.refused.is_empty()
            || self.unsupported
            || self.backfilled;
        self.sent.clear();
        self.removed.clear();
        self.refused.clear();
        self.unsupported = false;
        self.backfilled = false;
        cleared
    }
    /// The book's sent digests under `key` and `annotation_id`; empty (so
    /// the book starts over, with no removals for the old ones) when either
    /// differs from the recorded one.
    pub fn sent_digests(&self, book: &str, key: &Key, annotation_id: &str) -> BTreeMap<String, String> {
        let sent = self.sent.get(book).filter(|sent| sent.key == *key && sent.annotation_id == annotation_id);
        sent.map(|sent| sent.digests.clone()).unwrap_or_default()
    }
    /// Notes what is about to be sent, to save before the first request: the
    /// server may take a batch whose answer never arrives. An upsert's
    /// digest becomes empty, which matches no item, so it is sent again, or
    /// removed if its highlight is gone by then. A removal's id counts as
    /// used at once. Scoped like [`Self::sent_digests`].
    pub fn record_sending(&mut self, book: &str, key: &Key, annotation_id: &str, diff: &Diff) {
        let sent = self.scoped(book, key, annotation_id);
        sent.digests.extend(diff.upserts.iter().map(|item| (item.id().to_owned(), String::new())));
        if !diff.removals.is_empty() {
            self.removed.entry(book.to_owned()).or_default().extend(diff.removals.iter().cloned());
        }
    }
    /// Records a fully accepted batch for a book: upserts store their
    /// digest, removals drop theirs and join the book's `removed` set, so
    /// their ids are never reused. Scoped like [`Self::sent_digests`].
    pub fn record_accepted(&mut self, book: &str, key: &Key, annotation_id: &str, batch: &[Item]) {
        let mut removals = Vec::new();
        {
            let sent = self.scoped(book, key, annotation_id);
            for item in batch {
                match item {
                    Item::Upsert { id, .. } => {
                        let stored = digest(item);
                        sent.digests.insert(id.clone(), stored);
                    }
                    Item::Removal { id, .. } => {
                        sent.digests.remove(id);
                        removals.push(id.clone());
                    }
                }
            }
        }
        if !removals.is_empty() {
            self.removed.entry(book.to_owned()).or_default().extend(removals);
        }
    }
    fn scoped(&mut self, book: &str, key: &Key, annotation_id: &str) -> &mut Sent {
        let sent = self.sent.entry(book.to_owned()).or_default();
        if sent.key != *key || sent.annotation_id != annotation_id {
            *sent = Sent { key: key.clone(), annotation_id: annotation_id.to_owned(), digests: BTreeMap::new() };
        }
        sent
    }
}

#[cfg(test)]
pub(crate) mod tests;
