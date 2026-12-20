//! Typography and font picker, with the page left visible above them.
//!
//! `TextSheet` is a headerless 2-tab (`Text | Format`) bottom sheet sized to
//! the active tab and orientation, using Outlined (Round) pills. `FontList`
//! adds `← Font` (back to `TextSheet`) alongside `×` (close to the book) and
//! highlights the active font with an outlined pill; as a page (Settings →
//! Display → Interface → Interface font) it fills the screen under the page's top bar.
//!
//! The menus list every font Verso and the user installed, but only the
//! Kindle's own fonts named in `KINDLE_FONTS` and the Scripts download's
//! named in `SCRIPTS_FONTS` (`menu_fonts`): script fonts only over a book in
//! that script, and the chosen font always.
//! Every font still registers with crengine; this only shortens the list.

mod controls;
mod font_list;
mod layout;
mod menu;
mod sheet;

use menu::{listing_folders, menu_fonts};

use crate::document::{Alignment, FontFace, Paragraphs, Steps, Typography};
use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::platform::RefreshMode;
use crate::screens::format::file_size;
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::list::two_lines;
use crate::ui::widgets::{
    IconButton, List, ListEvent, Pager, Row, Segmented, Sheet, SideLabel, Step, Stepper, ToggleCell,
};
use std::borrow::Cow;
use std::path::Path;
use std::time::Instant;
use unicode_script::Script;
use verso_update::check::Module;

pub enum TextEvent {
    Close,
    Fonts,
    Changed,
}

const TAB_TEXT: usize = 0;
const TAB_FORMAT: usize = 1;
/// The paragraph choices: label, `paragraphs` and `spaced_indent`.
fn paragraph_labels(l10n: L10n) -> [Cow<'static, str>; 4] {
    [
        l10n.t("text-sheet-para-book"),
        l10n.t("text-sheet-para-indent"),
        l10n.t("text-sheet-para-spaced"),
        l10n.t("text-sheet-para-both"),
    ]
}
const PARAGRAPHS: [(&str, Paragraphs, bool); 4] = [
    ("Book", Paragraphs::Book, false),
    ("Indent", Paragraphs::Indented, false),
    ("Spaced", Paragraphs::Spaced, false),
    ("Both", Paragraphs::Spaced, true),
];

/// A number stepped through a range: size, weight, contrast and spacing.
struct Number {
    #[cfg_attr(not(test), allow(dead_code))]
    label: &'static str,
    stepper: Stepper,
    steps: Steps,
    get: fn(&Typography) -> i32,
    set: fn(&mut Typography, i32),
    show: fn(i32, L10n) -> String,
    /// Whether the setting does anything now; off grays the stepper.
    enabled: fn(&Typography) -> bool,
}

pub struct TextSheet {
    l10n: L10n,
    tab: usize,
    wide: bool,
    /// Embedded in Settings → Reading → Text: no `×` button and tapping above
    /// the sheet doesn't dismiss it.
    embedded: bool,
    /// Per-tab headerless bottom panel, sized to that tab's height.
    sheets: [Sheet; 2],
    tabs_rects: [Rect; 2],
    close_rects: [Rect; 2],
    tabs: Segmented,
    close: IconButton,
    /// Uppercase `t.section` captions: `(tab, rect, text)`.
    captions: Vec<(usize, Rect, Cow<'static, str>)>,
    /// Inline row labels: `(tab, rect, text)`.
    inline_labels: Vec<(usize, Rect, Cow<'static, str>)>,
    font_rect: Rect,
    font_press: Press,
    /// `(tab, stepper)`.
    numbers: Vec<(usize, Number)>,
    toggle_divider: Rect,
    hyphenate: ToggleCell,
    book_styles: ToggleCell,
    alignment: Segmented,
    paragraphs: Segmented,
    margins_divider: Rect,
    book_margins: ToggleCell,
    book_line_spacing: ToggleCell,
}

/// The font list's last row while font packs are offered: their faces and
/// total download.
pub struct MoreFonts {
    faces: Vec<String>,
    download: String,
}

/// The row before the installed fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstFont {
    None,
    /// "Publisher font": the book's own fonts.
    Publisher,
    /// "Inter (default)", for the interface font; chosen as [`INTER`].
    Inter,
}

/// The name `FontEvent::Chosen` gives `FirstFont::Inter`'s row.
pub const INTER: &str = "Inter";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Over the book: `×` and a tap above the sheet close it.
    Sheet,
    /// In Settings → Text: no `×`, and a tap above the sheet goes back.
    Embedded,
    /// The screen below `top`, under the page's own top bar: no sheet and
    /// no header.
    Page { top: i32 },
}

/// Which books list a Kindle or Scripts download font.
#[derive(Clone, Copy)]
enum Listed {
    Always,
    /// Books written in this script.
    Script(Script),
    /// Chinese books in simplified or in traditional characters.
    Simplified,
    Traditional,
}

pub struct FontList {
    sheet: Sheet,
    mode: Mode,
    first: FirstFont,
    loading: bool,
    back_rect: Rect,
    back_press: Press,
    close: IconButton,
    list: List,
    pager: Pager,
    fonts: Vec<FontFace>,
    selected: Option<usize>,
    more: Option<MoreFonts>,
    area: Rect,
}
pub enum FontEvent {
    /// `← Font`: return to `TextSheet`.
    Back,
    /// `×` or tap outside: close straight to the book.
    Close,
    Chosen(String),
    /// More fonts…: open Downloads.
    More,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::fit_samples;
