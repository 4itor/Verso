//! Lookup is an overlay over the unchanged cached book page: a card with
//! three tabs. This file holds the card's state (`Lookup`, `new`, the
//! `with_*` builders and accessors); `content.rs` what its Dictionary tab
//! shows and its state types, `placing.rs` its layout, `lookups.rs`
//! asking, the chain of words and choosing, `input.rs` touches and keys, and
//! `draw.rs` drawing. `tabs.rs` holds the online tabs (`wikipedia.rs` and
//! `translate.rs`), `pickers.rs` what they choose with, `picker.rs` the
//! dictionary picker, `size_row.rs` the text size controls, `passage_bar.rs`
//! the bar beside a passage and `style_picker.rs` the highlight style picker
//! both open on a long-press on Highlight.
mod content;
mod draw;
mod input;
mod lookups;
mod passage_bar;
mod picker;
mod pickers;
mod placing;
mod size_row;
mod style_picker;
mod tabs;
mod translate;
mod wikipedia;

pub use content::LookupEvent;
pub(crate) use content::styled_blocks;
pub use passage_bar::{SelectionAction, SelectionActions};
pub use size_row::{SizeRow, TextSize};
pub use style_picker::style_icon;
pub use tabs::{Languages, Tab, Tabs};

use crate::{
    dictionary::{
        Block, BlockKind, ContextWindow, Dictionary, Notice, Source, Style,
        languages::{Script, word_script},
        sets::Set,
        worker::{Match, State, Worker},
    },
    geom::{Point, Rect},
    gfx::{
        HAlign, Icon, SpanStyle, StyledBlock, StyledPagination, StyledParagraph, StyledSpan, StyledWordHit,
        TextRenderer, TextStyle, Weight,
    },
    i18n::L10n,
    online::{Error, QUERY_LIMIT, translate::Provider, wikipedia::Edition},
    platform::{RefreshMode, TextInput},
    screens::{EventCx, dictionaries::set_display_name, format},
    ui::{
        gesture::Gesture,
        theme::{INK, INK_FILL, INK2, LINE, PAPER, Theme},
        widget::{DrawCx, Press, PressEvent},
        widgets::{
            Button, ButtonKind, IconButton, Keyboard, KeyboardLayout, List, ListEvent, Pager, Row, Sheet, TextField,
        },
    },
};
use content::{Choosing, Snapshot, Visit, WordPress, one_line};
use picker::{DictionaryPicker, PickerEvent};
use pickers::{Chooser, Chosen, DropDown};
use std::rc::Rc;
use style_picker::{Picked, StylePicker};
use tabs::{Replies, too_long};
use verso_update::check::Module;
use wikipedia::Wikipedia;

pub struct Lookup {
    screen: Rect,
    l10n: L10n,
    /// Where the looked-up text is on the book page: the card stands away
    /// from it.
    word: Option<Rect>,
    /// Portrait only: the compact card was expanded to 80% height.
    expanded: bool,
    /// Wikipedia, which opens at 80%, was collapsed. Until the tab changes.
    folded: bool,
    /// The card already grew once by itself for content that needed it.
    grew: bool,
    sheet: Sheet,
    worker: Rc<Worker>,
    request: u64,
    selection: crate::dictionary::sets::Selection,
    active_set: String,
    /// Whether `active_set` came from a worker reply rather than the placeholder.
    set_known: bool,
    /// The last submitted query. The field may have been edited since.
    query: String,
    /// The units around `query` when it is a long-pressed word, or one tapped
    /// in a definition, for a longer dictionary match (`shown_query`).
    context: Option<ContextWindow>,
    pending: bool,
    complete: bool,
    /// The dictionaries were asked for `query`: only once their tab shows.
    asked: bool,
    preparing: Option<String>,
    matches: Vec<Match>,
    sets: Vec<Set>,
    revision: u64,
    tabs: Tabs,
    /// The page each tab showed when it was last left.
    tab_pages: [usize; 3],
    picker: Option<DictionaryPicker>,
    chooser: Option<(Choosing, Chooser)>,
    /// What the body lists instead of text, paged by `pager`: Wikipedia's
    /// matches, or the languages to translate into while none is chosen.
    list: Option<List>,
    /// Earlier lookups of a chain, newest last. Depth 0 (empty) is the
    /// word from the book.
    history: Vec<Visit>,
    /// The page to show once the content is laid out, after Back or another
    /// tab.
    restore_page: Option<usize>,
    /// Text to show instead (a `StyledPagination::page_start`), when the same
    /// content is laid out at another size.
    restore_at: Option<(usize, usize)>,
    /// The worker's session (which `open` reads) is this lookup's query.
    /// Not after Back restored a cached reply: switching dictionaries then
    /// asks again.
    session_live: bool,
    word_press: Option<WordPress>,
    /// ← at depth 1 and deeper.
    back: IconButton,
    /// The tappable query in the header row, which opens query editing.
    heading: Rect,
    heading_press: Press,
    /// Aa, which opens `size_row`.
    text_button: IconButton,
    expand: IconButton,
    close: IconButton,
    previous: Button,
    /// The dictionary switcher between ‹ and ›, which opens the picker.
    switcher: DropDown,
    next: Button,
    /// Wikipedia's row: the other matches (or how many there are while they
    /// show as a list), and its language.
    other_matches: DropDown,
    hit_count: Rect,
    edition: DropDown,
    /// Translate's row: the languages it translates from and into, and the
    /// service, while a DeepL key is saved.
    source: DropDown,
    target: DropDown,
    service: DropDown,
    translate_row: Rect,
    /// Below an online tab's error.
    retry: Button,
    /// In its place when the text is in the language to translate into.
    another_language: Button,
    /// The Russian word-forms pack, when a hint may offer it, and its
    /// Download button beside Manage on a Russian miss.
    forms_offer: Option<Module>,
    download: Button,
    /// The divider under the header rows, and the one above the action
    /// strip while it shows.
    divider: i32,
    actions_divider: Option<i32>,
    field: TextField,
    keyboard: Keyboard,
    search: Button,
    manage: Button,
    /// Highlight, Note, Search, Extend.
    actions: [Button; 4],
    /// In the action strip's place after a long-press on Highlight.
    style_picker: Option<StylePicker>,
    /// The size of definitions, articles and translations.
    text_size: TextSize,
    /// In the action strip's place after a tap on Aa.
    size_row: Option<SizeRow>,
    /// Where the page started before the first of several size steps, so
    /// stepping back and forth doesn't drift.
    size_anchor: Option<(usize, usize)>,
    returning: bool,
    catalog: Vec<Dictionary>,
    sources: Vec<Source>,
    /// Search diagnostics, shown as an incomplete notice only on a miss.
    warnings: Vec<crate::dictionary::worker::Warning>,
    selected: Option<String>,
    state: State,
    /// A reply consumed during drawing still needs its save failure shown by
    /// the next event pass, which can create an app toast.
    pending_save_error: Option<crate::dictionary::worker::PrefsError>,
    /// No frame has been drawn for the current request yet; only that draw
    /// waits briefly for its reply.
    first_frame: bool,
    pages: Option<StyledPagination>,
    /// When the current pagination started and the layout time spent on it,
    /// for the completion debug log.
    layout_timing: (std::time::Instant, std::time::Duration),
    layout_error: Option<String>,
    /// How far down the first page's text goes.
    text_height: Option<i32>,
    pager: Pager,
    /// The pager shows: the content needs more than one page.
    paged: bool,
    /// The definition area without the pager row, and with it.
    body_full: Rect,
    body_paged: Rect,
    body: Rect,
}
impl Lookup {
    /// `word` is where the looked-up text is on the page. The compact card
    /// opens on the half of the screen away from it (the bottom half when
    /// unknown, which is how the at-bottom setting keeps it there), so the
    /// word, its sentence and the selection handles stay visible; in
    /// landscape it stands at the side away from the word. It opens on, and
    /// asks for, the tab `tabs` names and no other.
    #[cfg(test)]
    pub fn new(
        query: &str,
        worker: Rc<Worker>,
        t: &Theme,
        screen: Rect,
        word: Option<Rect>,
        selection: crate::dictionary::sets::Selection,
        tabs: Tabs,
    ) -> Self {
        Self::in_context(query, None, worker, t, screen, word, selection, tabs, L10n::default())
    }
    /// As `new`, looking the word up in `context`, the units around it, so
    /// each dictionary can match a longer span. A context whose selected
    /// unit isn't the query (a selection already fitted to a match, looked
    /// up again) is dropped, as the dictionaries would.
    #[allow(clippy::too_many_arguments)]
    pub fn in_context(
        query: &str,
        context: Option<ContextWindow>,
        worker: Rc<Worker>,
        t: &Theme,
        screen: Rect,
        word: Option<Rect>,
        selection: crate::dictionary::sets::Selection,
        tabs: Tabs,
        l10n: L10n,
    ) -> Self {
        let context = context.filter(|c| c.selected() == Some(query));
        let mut field = TextField::new(l10n.t("lookup-word-placeholder"));
        field.limit = Some(QUERY_LIMIT);
        field.edit(&TextInput::Insert(one_line(query)));
        let asked = tabs.current() == Tab::Dictionary;
        let request =
            if asked { worker.lookup_context(query.into(), false, selection.clone(), context.clone()) } else { 0 };
        let mut keyboard = Keyboard::default();
        let submit = l10n.t("lookup-submit");
        keyboard.set_submit(submit.clone());
        keyboard.place(screen, t);
        let revision = worker.revision();
        let action = |key| Button::new(l10n.t(key), ButtonKind::Secondary);
        let mut lookup = Self {
            screen,
            l10n,
            word,
            expanded: false,
            folded: false,
            grew: false,
            sheet: Sheet::panel(Rect::default(), screen),
            worker,
            request,
            selection,
            active_set: crate::dictionary::sets::DEFAULT.into(),
            set_known: false,
            query: query.into(),
            context,
            pending: true,
            complete: false,
            asked,
            preparing: None,
            matches: vec![],
            sets: vec![],
            revision,
            tabs,
            tab_pages: [0; 3],
            picker: None,
            chooser: None,
            list: None,
            history: Vec::new(),
            restore_page: None,
            restore_at: None,
            session_live: true,
            word_press: None,
            back: IconButton::new(Icon::ArrowLeft),
            heading: Rect::default(),
            heading_press: Press::default(),
            text_button: IconButton::new(Icon::TextSize),
            expand: IconButton::new(Icon::Expand),
            close: IconButton::new(Icon::Close),
            previous: Button::new("‹", ButtonKind::Secondary),
            switcher: DropDown::default(),
            next: Button::new("›", ButtonKind::Secondary),
            other_matches: DropDown::default(),
            hit_count: Rect::default(),
            edition: DropDown::default(),
            source: DropDown::default(),
            target: DropDown::default(),
            service: DropDown::default(),
            translate_row: Rect::default(),
            retry: Button::new(l10n.t("lookup-retry"), ButtonKind::Primary),
            another_language: Button::new(l10n.t("lookup-choose-language"), ButtonKind::Primary),
            forms_offer: None,
            download: Button::new(l10n.t("lookup-download"), ButtonKind::Secondary),
            divider: 0,
            actions_divider: None,
            field,
            keyboard,
            search: Button::new(submit, ButtonKind::Primary),
            manage: Button::new(l10n.t("lookup-manage"), ButtonKind::Secondary),
            actions: [
                action("lookup-action-highlight"),
                action("lookup-action-note"),
                action("lookup-action-search"),
                action("lookup-action-extend"),
            ],
            style_picker: None,
            text_size: TextSize { fixed: None, automatic: 9 },
            size_row: None,
            size_anchor: None,
            returning: false,
            catalog: Vec::new(),
            sources: Vec::new(),
            warnings: Vec::new(),
            selected: None,
            state: State::NoResult,
            pending_save_error: None,
            first_frame: true,
            pages: None,
            layout_timing: (std::time::Instant::now(), std::time::Duration::ZERO),
            layout_error: None,
            text_height: None,
            pager: Pager::new(1),
            paged: false,
            body_full: Rect::default(),
            body_paged: Rect::default(),
            body: Rect::default(),
        };
        lookup.tabs.ask(&lookup.query);
        lookup.place(t);
        lookup
    }
    /// The match the Dictionary tab shows.
    fn shown_match(&self) -> Option<&Match> {
        self.matches.iter().find(|m| Some(&m.dictionary) == self.selected.as_ref())
    }
    /// What the card is about, shown as its title and asked of the online
    /// tabs, Search and Highlight: the query, or the longer or shorter span
    /// of its context the shown dictionary matched.
    pub(crate) fn shown_query(&self) -> &str {
        self.shown_match().map_or(&self.query, |m| &m.query)
    }
    /// The context units the book's selection should cover for the shown
    /// match: `None` when it should stay as it is (no context, deeper in a
    /// chain, or no match known yet). Without a match it is the word alone.
    pub fn book_units(&self) -> Option<std::ops::Range<usize>> {
        let context = self.context.as_ref().filter(|_| self.history.is_empty())?;
        if !self.complete && self.shown_match().is_none() {
            return None;
        }
        Some(self.shown_match().and_then(|m| m.units.clone()).unwrap_or(context.anchor..context.anchor + 1))
    }
    /// Opens expanded, as ⤢ last left the card.
    pub fn expanded(mut self, t: &Theme) -> Self {
        self.expanded = true;
        self.place(t);
        self
    }
    /// Opens with its text at `size`.
    pub fn with_text_size(mut self, size: TextSize) -> Self {
        self.text_size = size;
        self
    }
    /// Types in `layouts` (`Settings::keyboard_layouts`), not English alone.
    pub fn with_keyboard_layouts(mut self, layouts: &[KeyboardLayout], t: &Theme) -> Self {
        let visible = self.keyboard.visible;
        self.keyboard = Keyboard::new(layouts);
        self.keyboard.set_submit(self.l10n.t("lookup-submit"));
        self.keyboard.visible = visible;
        self.keyboard.place(self.screen, t);
        self
    }
    /// Offers `module`, the Russian word-forms pack, under Russian misses.
    pub fn with_forms_offer(mut self, module: Option<Module>, t: &Theme) -> Self {
        if let Some(module) = &module {
            let size = format::file_size(module.download, self.l10n);
            self.download.label = self.l10n.fmt("lookup-download-size", &[("size", size.into())]);
        }
        self.forms_offer = module;
        self.place(t);
        self
    }
    /// The card's rectangle on screen. Touches outside it belong to the book
    /// page (a selection handle) or close the card.
    pub fn rect(&self, t: &Theme) -> Rect {
        self.frame(t)
    }
    /// Whether the book selection's handles can be dragged beside the card:
    /// only on the plain card, not while picking a dictionary or typing.
    pub fn allows_handles(&self) -> bool {
        !self.picking() && !self.keyboard.visible && self.history.is_empty()
    }
    /// How many looked-up words lead back to the book's word.
    #[cfg(test)]
    pub(crate) fn depth(&self) -> usize {
        self.history.len()
    }
    #[cfg(test)]
    pub(crate) fn tab(&self) -> Tab {
        self.tabs.current()
    }
    /// The search for the query finished.
    #[cfg(test)]
    pub(crate) fn searched(&self) -> bool {
        self.complete
    }
    /// Shows the match of the `index`th dictionary, as the picker does.
    #[cfg(test)]
    pub(crate) fn show_match(&mut self, index: usize) {
        self.choose(index);
    }
    /// The middle of a tab.
    #[cfg(test)]
    pub(crate) fn tab_point(&self, tab: Tab) -> Point {
        self.tabs.rect().columns(3, 0)[tab.index()].center()
    }
    /// The middle of Wikipedia's language button.
    #[cfg(test)]
    pub(crate) fn edition_point(&self) -> Point {
        self.edition.rect().center()
    }
    /// The middle of Translate's service button; None while it's hidden.
    #[cfg(test)]
    pub(crate) fn service_point(&self) -> Option<Point> {
        (!self.service.rect().is_empty()).then(|| self.service.rect().center())
    }
    /// The middle of Translate's source and target buttons.
    #[cfg(test)]
    pub(crate) fn language_points(&self) -> (Point, Point) {
        (self.source.rect().center(), self.target.rect().center())
    }
    /// The middle of a visible row of the body's list.
    #[cfg(test)]
    pub(crate) fn list_point(&self, row: usize) -> Point {
        self.list.as_ref().unwrap().row_rect(row).center()
    }
    /// The middle of a visible row of the open chooser.
    #[cfg(test)]
    pub(crate) fn choice_point(&self, row: usize) -> Point {
        self.chooser.as_ref().unwrap().1.row_point(row)
    }
    /// The middle of ⤢ (⤡ while expanded).
    #[cfg(test)]
    pub(crate) fn expand_point(&self) -> crate::geom::Point {
        self.expand.rect().center()
    }
    #[cfg(test)]
    pub(crate) fn text_size(&self) -> TextSize {
        self.text_size
    }
    /// The middles of Aa, and of −, + and Automatic while they show.
    #[cfg(test)]
    pub(crate) fn size_points(&self) -> (Point, Option<[Point; 3]>) {
        (self.text_button.rect().center(), self.size_row.as_ref().map(|r| r.targets().map(|r| r.center())))
    }
    /// The middle of an action strip button (Highlight, Note, Search, Extend).
    #[cfg(test)]
    pub(crate) fn action_point(&self, index: usize) -> crate::geom::Point {
        self.actions[index].rect().center()
    }
    /// Shows the style picker in the action strip's place, `mark`
    /// selected; `color` screens also pick a colour.
    pub fn pick_style(&mut self, t: &Theme, mark: crate::annotations::Mark, color: bool) {
        self.style_picker = Some(StylePicker::new(mark, color));
        self.place(t);
    }
    #[cfg(test)]
    pub(crate) fn style_picker(&self) -> Option<&StylePicker> {
        self.style_picker.as_ref()
    }
    fn landscape(&self) -> bool {
        self.screen.w > self.screen.h
    }
    fn on_dictionary(&self) -> bool {
        self.tabs.current() == Tab::Dictionary
    }
    fn on_wikipedia(&self) -> bool {
        self.tabs.current() == Tab::Wikipedia
    }
    /// A picker takes the card's place.
    fn picking(&self) -> bool {
        self.picker.is_some() || self.chooser.is_some()
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
pub(super) use test_support::{fit_samples, forms_pack};

#[cfg(test)]
mod tests;
