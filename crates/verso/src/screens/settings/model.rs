//! Settings pages as data. A page is sections of rows, built from the stored
//! settings and the page's own state after every save and every call into
//! the page, so a change made elsewhere (the Top Drawer, a failed save)
//! shows without syncing code.
//! `SettingsPage` (screen.rs) lays the rows out, keeps their widgets by
//! `RowId` and hands touches back to the page as row events.
use std::borrow::Cow;
use std::time::Instant;

use crate::geom::Rect;
use crate::gfx::{TextRenderer, Tint};
use crate::i18n::L10n;
use crate::platform::TextInput;
use crate::screens::{Action, EventCx};
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::ButtonKind;

use super::{PageId, SettingsScreen};

/// A row's stable name on its page: its widget is kept by it, and its
/// touches come back with it.
pub(super) type RowId = &'static str;

/// Rows that stay together: in landscape a section is never split between
/// the two columns.
pub(super) struct Section {
    /// A section label above the rows.
    pub(super) label: Option<Cow<'static, str>>,
    pub(super) rows: Vec<Row>,
    /// In landscape, the page's first section spans both columns, with the
    /// others in two columns below: for a choice too long for one.
    pub(super) wide: bool,
}

impl Section {
    pub(super) fn new(rows: Vec<Row>) -> Self {
        Self { label: None, rows, wide: false }
    }

    pub(super) fn labelled(label: impl Into<Cow<'static, str>>, rows: Vec<Row>) -> Self {
        Self { label: Some(label.into()), rows, wide: false }
    }

    pub(super) fn wide(self) -> Self {
        Self { wide: true, ..self }
    }
}

pub(super) struct Row {
    pub(super) id: RowId,
    pub(super) label: String,
    pub(super) kind: Kind,
    /// A gray note below the row (beside a button where it fits).
    pub(super) note: Option<String>,
    /// The note's other texts (for a choice, the notes of its other options):
    /// the note keeps room for the tallest, so changing the row doesn't move
    /// the rows below it.
    pub(super) variants: Vec<String>,
    pub(super) enabled: bool,
    /// Its name in search results where the label alone says too little
    /// ("Sleep screen shows" for Show).
    pub(super) search: Option<Cow<'static, str>>,
    /// Words search finds the row by that its name doesn't use.
    pub(super) keywords: Vec<String>,
    /// The settings page a link opens: search lists that page in its place
    /// and indexes its rows too.
    pub(super) opens: Option<PageId>,
}

/// One of a choice's options: its name, which search results show, and
/// what its segment shows.
pub(super) struct Opt {
    pub(super) name: Cow<'static, str>,
    pub(super) face: Face,
}

/// What a choice's segment shows.
#[derive(Clone, Copy)]
pub(super) enum Face {
    /// The option's name.
    Text,
    /// A highlight colour's sample, for options a colour says best.
    Swatch(Tint),
}

pub(super) enum Kind {
    /// One of `options` in a row of segments, below its label. None is
    /// selected when the settings match none (a custom mix).
    Choice { options: Vec<Opt>, selected: Option<usize>, proportional: bool },
    /// A label beside an on/off switch.
    Switch { on: bool },
    /// A button across the column, or beside its note.
    Button { kind: ButtonKind },
    /// A row that opens something (a page, a screen, a dialog): the label,
    /// a gray value on the right, an optional second line, and a chevron.
    Link { value: Option<String>, sub: Option<String> },
    /// Only a gray note (`Row::note`), close under the row above it.
    Note,
    /// Measured, drawn and touched by the page (`Page::custom_height` …).
    Custom,
}

impl Row {
    fn new(id: RowId, label: impl Into<String>, kind: Kind) -> Self {
        Self {
            id,
            label: label.into(),
            kind,
            note: None,
            variants: Vec::new(),
            enabled: true,
            search: None,
            keywords: Vec::new(),
            opens: None,
        }
    }

    pub(super) fn choice(
        id: RowId,
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<Cow<'static, str>>>,
        selected: Option<usize>,
    ) -> Self {
        let options = options.into_iter().map(|name| Opt { name: name.into(), face: Face::Text }).collect();
        Self::new(id, label, Kind::Choice { options, selected, proportional: false })
    }

    pub(super) fn switch(id: RowId, label: impl Into<String>, on: bool) -> Self {
        Self::new(id, label, Kind::Switch { on })
    }

    pub(super) fn button(id: RowId, label: impl Into<String>, kind: ButtonKind) -> Self {
        Self::new(id, label, Kind::Button { kind })
    }

    pub(super) fn link(id: RowId, label: impl Into<String>) -> Self {
        Self::new(id, label, Kind::Link { value: None, sub: None })
    }

    /// A gray note on its own, for what a section says as a whole.
    pub(super) fn text(id: RowId, note: impl Into<String>) -> Self {
        Self::new(id, "", Kind::Note).note(note)
    }

    pub(super) fn custom(id: RowId, label: impl Into<String>) -> Self {
        Self::new(id, label, Kind::Custom)
    }

    pub(super) fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub(super) fn variants(mut self, notes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.variants = notes.into_iter().map(Into::into).collect();
        self
    }

    pub(super) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Its name in search results, for a label that says too little alone.
    pub(super) fn search(mut self, name: impl Into<Cow<'static, str>>) -> Self {
        self.search = Some(name.into());
        self
    }

    pub(super) fn keywords(mut self, words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }

    /// A link to settings page `id`.
    pub(super) fn opens(mut self, id: PageId) -> Self {
        self.opens = Some(id);
        self
    }

    /// The name search finds it by; None for a row without one (a note, a
    /// picture).
    pub(super) fn search_name(&self) -> Option<&str> {
        match (&self.search, &self.kind) {
            (_, Kind::Note) => None,
            (Some(name), _) => Some(name.as_ref()),
            (None, _) => Some(self.label.as_str()).filter(|l| !l.is_empty()),
        }
    }

    /// Its value as search results show it: the chosen option, On or Off,
    /// or a link's value. None while disabled, when it may not apply (Order
    /// for a book cover) or isn't known yet (Wi-Fi).
    pub(super) fn current(&self, l10n: L10n) -> Option<String> {
        if !self.enabled {
            return None;
        }
        match &self.kind {
            Kind::Choice { options, selected, .. } => selected.map(|i| options[i].name.clone().into_owned()),
            Kind::Switch { on } => Some(l10n.t(if *on { "switch-on" } else { "switch-off" }).into_owned()),
            Kind::Link { value, .. } => value.clone(),
            _ => None,
        }
    }

    /// A link's value on the right.
    pub(super) fn value(mut self, text: impl Into<String>) -> Self {
        if let Kind::Link { value, .. } = &mut self.kind {
            *value = Some(text.into());
        }
        self
    }

    /// A choice's options shown as colour samples, in order; search still
    /// knows them by name.
    pub(super) fn swatches(mut self, tints: impl IntoIterator<Item = Tint>) -> Self {
        if let Kind::Choice { options, .. } = &mut self.kind {
            for (option, tint) in options.iter_mut().zip(tints) {
                option.face = Face::Swatch(tint);
            }
        }
        self
    }

    /// Gives longer labels wider segments instead of equal columns.
    pub(super) fn proportional(mut self) -> Self {
        if let Kind::Choice { proportional, .. } = &mut self.kind {
            *proportional = true;
        }
        self
    }

    /// A link's second line.
    pub(super) fn sub(mut self, text: impl Into<String>) -> Self {
        if let Kind::Link { sub, .. } = &mut self.kind {
            *sub = Some(text.into());
        }
        self
    }
}

/// What a touch did to a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowEvent {
    /// A choice's option.
    Choose(usize),
    /// A switch's new value.
    Switch(bool),
    /// A button or a link.
    Tap,
}

/// A settings page: what it shows and what its rows do. A page owns its
/// state and builds its rows without side effects, from the `Store` and
/// that state only. Rows are built again after a settings save or a call
/// into the page, so state that changes another way (a worker's) must
/// reach the page through `on_background`. The hooks with defaults are for the few pages that
/// need them.
pub(super) trait Page {
    fn id(&self) -> PageId;

    /// The screen's log name; defaults to `self.id().log_name()`.
    fn screen_name(&self) -> &'static str {
        self.id().log_name()
    }

    /// The settings screen remembered across a screen turn; defaults to
    /// `SettingsScreen::Page(self.id())`.
    fn relayout_screen(&self) -> SettingsScreen {
        SettingsScreen::Page(self.id())
    }

    fn sections(&self) -> Vec<Section>;

    /// `sections` as shown in `content` (for a paging page, its window's
    /// slice); the default is `sections`. Search uses `sections`, so it
    /// indexes every row however long the page.
    fn shown(&self, _t: &Theme, _content: Rect, _screen: Rect) -> Vec<Section> {
        self.sections()
    }

    /// A row was changed or tapped. Save through `settings::save`; the next
    /// draw shows what was stored.
    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action;

    /// A custom row's height at width `w`.
    fn custom_height(&self, _id: RowId, _w: i32, _t: &Theme, _text: &mut TextRenderer) -> i32 {
        0
    }

    fn draw_custom(&mut self, _id: RowId, _rect: Rect, _cx: &mut DrawCx) {}

    /// A touch on the page goes to each custom row where it was last drawn.
    fn custom_gesture(&mut self, _id: RowId, _rect: Rect, _g: &Gesture, _cx: &mut EventCx) -> Action {
        Action::None
    }

    /// What the custom rows draw pressed, as any value that changes with
    /// it: a touch that changes nothing on the page doesn't redraw it.
    fn custom_pressed(&self) -> u32 {
        0
    }

    /// A dialog over the page, drawn last and touched first, while open.
    fn has_overlay(&self) -> bool {
        false
    }

    fn draw_overlay(&mut self, _cx: &mut DrawCx) {}

    fn overlay_gesture(&mut self, _g: &Gesture, _cx: &mut EventCx) -> Action {
        Action::None
    }

    /// A page button while the overlay is open.
    fn overlay_key(&mut self, _key: crate::platform::KeyAction, _cx: &mut EventCx) {}

    /// Typed text, when the page has a field focused.
    fn on_text_input(&mut self, _input: &TextInput, _cx: &mut EventCx) -> bool {
        false
    }

    /// A worker has news for the page.
    fn on_background(&mut self, _cx: &mut EventCx) {}

    /// The screen pushed over the page closed.
    fn on_return(&mut self, _cx: &mut EventCx) {}

    /// The page is being popped or dropped without a rebuild: leaving it.
    fn on_leave(&mut self) {}

    /// When `on_tick` wants to be called.
    fn deadline(&self) -> Option<Instant> {
        None
    }

    fn on_tick(&mut self, _cx: &mut EventCx) -> Action {
        Action::None
    }

    /// The device is going to sleep.
    fn on_sleep(&mut self) {}
    /// Flush any deferred save before leaving the page: `Some(cx)` on pop
    /// (toast on failure), `None` on quit (return the error).
    fn flush(&mut self, _cx: Option<&mut EventCx>) -> anyhow::Result<()> {
        Ok(())
    }
    /// Called after this page's pixels reach the screen. A page that times
    /// something starts its window here, so its own draw and diff fall
    /// outside the measurement.
    fn after_present(&mut self) {}
    /// The device woke up.
    fn on_wake(&mut self, _now: Instant) {}
    /// An overlay (the Top Drawer, a prompt, a notice) is over this page,
    /// so it is no longer what the reader sees.
    fn set_covered(&mut self, _covered: bool) {}

    /// Slow work to do once the frame saying so is on screen.
    fn has_pending_work(&self) -> bool {
        false
    }

    fn run_pending_work(&mut self, _cx: &mut EventCx) -> Action {
        Action::None
    }

    /// Work in the background that scripted screenshots wait for.
    fn busy(&self) -> bool {
        false
    }

    /// Whether turning the screen may rebuild the page now, besides an
    /// open overlay or pending work (which always hold it): something
    /// running that a rebuilt page would lose.
    fn can_auto_turn(&self) -> bool {
        true
    }

    /// The app refused to exit: drop any exit the page asked for.
    fn exit_refused(&mut self) {}

    /// A long page's visible window: the pager `SettingsPage` draws under
    /// the rows. `None` (the default) is the whole page, unpaged. The page
    /// reports the same count on every call so the pager can be placed
    /// before the rows are built.
    fn window(&self, _t: &Theme, _content: Rect) -> Option<Window> {
        None
    }
}

/// A paged page's window, as `SettingsPage` draws it: how many of each
/// section's rows show per page, how many pages there are in all, and
/// the page shown. Sections are never split between pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Window {
    pub(super) page: usize,
    pub(super) pages: usize,
}
