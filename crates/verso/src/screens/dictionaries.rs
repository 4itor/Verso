//! Shared dictionary management, reachable from Settings and a retained lookup.

mod actions;
mod editor;
mod layout;
mod screen;
mod state;

pub(super) use layout::set_display_name;
use layout::{wants_russian_forms, word_forms_details};

use crate::{
    dictionary::{
        Dictionary, Source, WordFormsSource, WordFormsStatus,
        languages::all_languages,
        sets::{DEFAULT, Edit, Preferences, Set},
        worker::{FLUSH_WAIT, Flushed, Worker},
    },
    geom::Rect,
    gfx::{HAlign, Weight},
    i18n::L10n,
    platform::{TextInput, Waker},
    screens::{
        Action, EventCx, Screen,
        books::{ConfirmDelete, Details},
        dictionary::{SizeRow, TextSize},
        dictionary_folders::DictionaryFolders,
        downloads::ModuleSheet,
        format,
        get_dictionaries::{GetDictionaries, credits},
        update::UpdateScreen,
    },
    store::Store,
    ui::{
        gesture::Gesture,
        theme::{INK2, Theme},
        widget::DrawCx,
        widgets::{Button, ButtonKind, Keyboard, KeyboardLayout, List, ListEvent, Pager, Row, Step, TextField, TopBar},
    },
};
use verso_update::check::Module;

/// The module with Russian word forms.
const RUSSIAN_FORMS: &str = "wordforms-ru";

#[derive(Clone)]
enum View {
    Sets,
    Set(String),
    Languages(String),
    Dictionary(String, String),
    /// Word-form languages (built-in, pack, Hunspell).
    WordForms,
    /// The lookup card's placement and text size.
    Card,
}
/// What the dictionary screen's confirmation sheet acts on.
#[derive(Clone)]
enum ConfirmTarget {
    Set(String),
    Dictionary { set: String, dictionary: String },
}
/// One row in `View::Sets`.
#[derive(Clone, Copy)]
enum SetsRow {
    Heading(&'static str),
    Set(usize),
    WordForms,
    Card,
}
enum Field {
    New,
    Rename(String),
    Languages(String),
}
struct Editor {
    field: Field,
    input: TextField,
    keyboard: Keyboard,
    cancel: Button,
    save: Button,
    hint: Rect,
}

/// One row of a set: a discovered dictionary, or saved preferences for one
/// that is not on disk now. Only a found dictionary has a path or source.
#[derive(Clone)]
enum Item {
    Found(Dictionary),
    Missing { id: String, disabled: bool },
}
impl Item {
    fn id(&self) -> &str {
        match self {
            Item::Found(d) => &d.id,
            Item::Missing { id, .. } => id,
        }
    }
    fn disabled(&self) -> bool {
        match self {
            Item::Found(d) => d.disabled,
            Item::Missing { disabled, .. } => *disabled,
        }
    }
    fn set_disabled(&mut self, value: bool) {
        match self {
            Item::Found(d) => d.disabled = value,
            Item::Missing { disabled, .. } => *disabled = value,
        }
    }
}
pub struct Dictionaries {
    store: Store,
    waker: Waker,
    worker: Worker,
    l10n: L10n,
    screen: Rect,
    top: TopBar,
    view: View,
    sets: Vec<Set>,
    /// The viewed set's rows in set order.
    dictionaries: Vec<Item>,
    unprepared: Vec<String>,
    sources: Vec<Source>,
    warnings: Vec<crate::dictionary::worker::Warning>,
    /// Word-form languages, shown in `View::WordForms`.
    word_forms: Vec<WordFormsStatus>,
    /// The Russian word-forms pack, when it isn't installed, a set covers
    /// Russian and Downloads can install it: its row offers the download.
    offer: Option<Module>,
    /// Asks before installing `offer`.
    install: Option<ModuleSheet>,
    request: u64,
    delete_request: Option<u64>,
    deleting: Option<String>,
    pending: bool,
    returning: bool,
    list: List,
    list_rect: Rect,
    pager: Pager,
    toolbar: Vec<Button>,
    rescan: Button,
    folders: Button,
    note: Rect,
    /// `View::Card`'s text size, with its caption and the hint below.
    size_row: SizeRow,
    size_caption: Rect,
    size_hint: Rect,
    details: Option<Details>,
    editor: Option<Editor>,
    /// Asks before deleting a set or a dictionary.
    confirm: Option<ConfirmDelete<ConfirmTarget>>,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::fit_samples;
