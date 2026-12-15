//! The reader's highlights, notes and bookmarks. `State` holds the book's
//! annotation collection, its saves, imports and page resolutions; `View` is
//! the Notes overlay (the list, an entry's details and the note editor);
//! `ExtendBar` is the Previous/Next/Done/Cancel bar while a selection is
//! extended across pages.

mod bookmarks;
mod draw;
mod edits;
mod extend_bar;
mod import_export;
mod input;
mod replies;
mod state;
mod view;

use import_export::import_summary;
use view::{bookmark_label, format_page_status};

use crate::{
    annotations::{Annotation, Collection, Color, Kind, NOTE_LIMIT, Style, export::Export, import::Preview, worker},
    document::{
        Opening, PageMap, PageNumbering,
        thread::{Command, OpeningRequest, Reply, Resolved, Worker},
    },
    geom::Rect,
    gfx::{HAlign, Icon},
    i18n::L10n,
    page_layout::PageNumbers,
    platform::TextInput,
    screens::{EventCx, dictionary::style_icon, format::color_name},
    ui::{
        gesture::Gesture,
        theme::{INK2, PAPER, Theme},
        widget::DrawCx,
        widgets::{
            Button, ButtonKind, IconButton, Keyboard, KeyboardLayout, List, ListEvent, Pager, Row, Segment, Segmented,
            TextArea, TextField, TopBar,
        },
    },
};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
#[derive(Default)]
pub(super) struct State {
    pub l10n: L10n,
    pub service: Option<worker::Worker>,
    pub collection: Collection,
    pub revision: u64,
    /// The `Page::annotation_revision` of pages painted with the current
    /// records, from the last resolution (`Reply::Resolved::painted`).
    pub painted: u64,
    /// Highlight id currently hidden from painted pages (while adjusting).
    pub hidden: Option<String>,
    pub resolved: Vec<Resolved>,
    /// Text offsets of saved annotations' starts, by start position, from
    /// the text map's batch: the fallback for entries whose resolution ran
    /// before the offsets were collected. Kept across relayouts.
    pub offsets: HashMap<String, u64>,
    /// Indices the last applied resolution removed (lost bulk-imported
    /// bookmarks), numbered before the removal; the reader takes them to
    /// remap the open Notes view (`View::records_removed`).
    pub removed: Vec<usize>,
    pub ready: bool,
    pub resolving: bool,
    pub paint_pending: bool,
    pub pending: bool,
    /// Loading the committed collection failed; nothing can be saved.
    pub load_error: Option<String>,
    /// The latest save failed and its snapshot is waiting for a retry.
    pub save_error: Option<String>,
    /// Saves whose reply wasn't read yet.
    pub unread_saves: usize,
    /// An edit sync wasn't told about, its reply unread or its save failed:
    /// close, sleep and quit tell it once their flush has saved it.
    pub changed: bool,
    /// A save's success was read: the reader tells sync (`Job::Annotated`).
    pub saved: bool,
    /// Reading, parsing or validating the chosen KOReader file failed, or its
    /// preview became stale. Shown only in Import, separate from save retries.
    pub import_error: Option<String>,
    pub preview: Option<Preview>,
    pub preview_resolved: Vec<Resolved>,
    pub import_id: u64,
    pub importing: bool,
    pub exporting: bool,
    /// The latest export's destination, or why it failed. Separate from the
    /// other errors: exporting never changes annotations or their saving.
    pub export_result: Option<Result<PathBuf, String>>,
    /// A page bookmark waiting for its page's opening words, with the
    /// resolution revision it was asked under.
    pub bookmark_request: Option<(OpeningRequest, u64)>,
    /// The last opening-words request ID; IDs are never reused.
    bookmark_id: u64,
    /// The running save toggled a bookmark: its success shows no "Saved"
    /// (the mark or the ribbon is the confirmation). Failures still show.
    quiet: bool,
    /// The KOReader check's reply, for the reader to take
    /// (`Reader::koreader_checked`).
    pub koreader: Option<Result<Option<(crate::koreader::OnOpen, crate::koreader::Progress)>, String>>,
}
impl State {
    pub fn new(l10n: L10n) -> Self {
        Self { l10n, ..Default::default() }
    }
}
/// What a KOReader import preview found (`State::preview_counts`).
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ImportCounts {
    /// New highlights, including unresolved ones (imported all the same).
    pub highlights: usize,
    pub unresolved_highlights: usize,
    /// New page bookmarks that resolved; only these are imported.
    pub bookmarks: usize,
    pub unresolved_bookmarks: usize,
    pub duplicates: usize,
    pub unsupported: usize,
}
/// What toggling the bookmark on a page did or needs.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Toggle {
    /// Every bookmark on the page was removed.
    Removed,
    /// A bookmark on the page has a note: ask before removing it.
    Confirm,
    /// The page's opening words were asked for; the bookmark is added when
    /// they arrive (`State::receive_opening`).
    Requested,
}
/// Why a highlight or note can't be saved right now.
pub(super) fn not_ready(l10n: L10n) -> Cow<'static, str> {
    l10n.t("notes-not-ready")
}
pub(super) enum Event {
    Close,
    Jump(usize),
    Remove(usize),
    Preview(PathBuf),
    Confirm,
    CancelImport,
    Retry,
    /// Save the editor's note (raw text; blank means no note).
    SaveNote(NoteTarget, String),
    DeleteNote(usize),
    /// Restyle highlight `.0`: what the details sheet now shows picked.
    Style(usize, Style, Color),
    /// Adjust highlight `.0`'s range in the reader.
    Adjust(usize),
    Export,
}
/// What the note editor writes to.
#[derive(Clone)]
pub(super) enum NoteTarget {
    /// A selection that isn't saved yet; saving the note saves it too.
    New(Box<Annotation>),
    /// A saved entry, by index.
    Existing(usize),
}
enum Mode {
    List,
    Detail(usize),
    Import,
    Note(NoteTarget),
}
/// The Notes list's filter segments, in order.
fn filters(l10n: L10n) -> [Cow<'static, str>; 3] {
    [l10n.t("notes-filter-all"), l10n.t("notes-filter-highlights"), l10n.t("notes-filter-bookmarks")]
}
pub(super) struct View {
    l10n: L10n,
    top: TopBar,
    close: IconButton,
    list: List,
    pager: Pager,
    /// All · Highlights · Bookmarks; hidden for a tapped overlap subset.
    filter: Segmented,
    /// Colour screens: one chip per colour below the filter, hidden with it.
    chips: Option<Segmented>,
    /// The picked chip: only highlights of this colour are listed.
    chip: Option<Color>,
    /// A highlight's details: its style, and (colour screens) its colour.
    styles: Segmented,
    colors: Option<Segmented>,
    ids: Vec<usize>,
    /// True when opened for a tapped overlap subset rather than the full list.
    subset: bool,
    mode: Mode,
    import: Button,
    export: Button,
    primary: Button,
    remove: Button,
    retry: Button,
    edit_note: Button,
    delete_note: Button,
    adjust: Button,
    save_note: Button,
    cancel_note: Button,
    field: TextField,
    note: TextArea,
    keyboard: Keyboard,
    screen: Rect,
    body: Rect,
    /// The list's rows: below the filter, down to the export status line.
    list_rect: Rect,
    row_h: i32,
    /// The page shown when the list opened: the list starts near it.
    here: Option<usize>,
    /// A bookmark's details text; a highlight's ends above its style rows.
    detail_body: Rect,
    highlight_body: Rect,
    detail_pages: Vec<String>,
    preview_path: Option<PathBuf>,
}
pub(super) struct ExtendBar {
    buttons: Vec<Button>,
    rect: Rect,
    /// The current touch started on the bar (and not on a selection handle).
    owns: bool,
}

#[cfg(test)]
mod tests;
