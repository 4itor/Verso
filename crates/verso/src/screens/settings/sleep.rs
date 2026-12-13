//! Settings → Display → Sleep screen: what the sleep screen shows, in what
//! order, how covers and pictures fit and what shows through pictures,
//! with the pictures ready and skipped.
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon, Weight};
use crate::i18n::L10n;
use crate::library::sleep;
use crate::platform::RefreshMode;
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::{Settings, SleepBackground, SleepFit, SleepOrder, SleepShow, Store};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK_FILL, INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Grid, GridEvent, Pager, PagerEvent, TopBar};

use super::model::{Page, Row, RowEvent, RowId, Section};
use super::picker::{top_bar, top_bar_gesture};
use super::{Env, PageId, SettingsScreen, save};

fn sleep_shows(l10n: L10n) -> [(SleepShow, Cow<'static, str>); 3] {
    [
        (SleepShow::BookCover, l10n.t("sleep-show-book-cover")),
        (SleepShow::Pictures, l10n.t("sleep-show-pictures")),
        (SleepShow::CoverWhileReading, l10n.t("sleep-show-cover-while-reading")),
    ]
}
fn sleep_orders(l10n: L10n) -> [(SleepOrder, Cow<'static, str>); 3] {
    [
        (SleepOrder::Shuffle, l10n.t("sleep-order-shuffle")),
        (SleepOrder::InOrder, l10n.t("sleep-order-in-order")),
        (SleepOrder::Selected, l10n.t("sleep-order-selected")),
    ]
}
fn sleep_fits(l10n: L10n) -> [(SleepFit, Cow<'static, str>); 2] {
    [(SleepFit::Fill, l10n.t("sleep-fit-fill")), (SleepFit::Fit, l10n.t("sleep-fit-fit"))]
}
fn sleep_backgrounds(l10n: L10n) -> [(SleepBackground, Cow<'static, str>); 3] {
    [
        (SleepBackground::Transparent, l10n.t("sleep-bg-transparent")),
        (SleepBackground::White, l10n.t("sleep-bg-white")),
        (SleepBackground::Black, l10n.t("sleep-bg-black")),
    ]
}
fn sleep_cover_backgrounds(l10n: L10n) -> [(SleepBackground, Cow<'static, str>); 2] {
    [(SleepBackground::White, l10n.t("sleep-bg-white")), (SleepBackground::Black, l10n.t("sleep-bg-black"))]
}

/// Display's Sleep screen row: what Show is set to, and where a cover
/// shows (Book cover, and Cover while reading while a book is open) each
/// cover setting that isn't its default: a filled cover, a white ground
/// instead of the default black. Short tokens, as only non-defaults are
/// named: a value is drawn in at most half its row. With Pictures the
/// cover settings set nothing the sleep screen shows, so they stay off.
pub(super) fn sleep_summary(s: &Settings, l10n: L10n) -> String {
    let show = sleep_shows(l10n)
        .into_iter()
        .find(|(show, _)| *show == s.sleep_show)
        .map_or_else(|| l10n.t("sleep-show-book-cover"), |(_, name)| name);
    if s.sleep_show == SleepShow::Pictures {
        return show.into_owned();
    }
    super::join(&[
        Some(show.into_owned()),
        (s.sleep_cover_fit == SleepFit::Fill).then(|| l10n.t("sleep-summary-cover-fill").into_owned()),
        (s.sleep_cover_background == SleepBackground::White)
            .then(|| l10n.t("sleep-summary-cover-on-white").into_owned()),
    ])
}

fn sleep_cover_note(l10n: L10n) -> Cow<'static, str> {
    l10n.t("sleep-cover-note")
}
fn sleep_folder_note(l10n: L10n) -> Cow<'static, str> {
    l10n.t("sleep-folder-note")
}

/// The Picture row's (and the picker page's) value: the chosen name, or
/// None. A stale name is kept as it is, as a hint of what to fix.
pub(super) fn sleep_picture_value(s: &Settings, l10n: L10n) -> Cow<'static, str> {
    match &s.sleep_picture {
        Some(name) => crate::gfx::isolate_bidi(name).into_owned().into(),
        None => l10n.t("sleep-none"),
    }
}

/// The Pictures row's value, on the Sleep screen page: the order, and
/// with a picture pinned, which; then how pictures fit and what shows
/// through them. "Shuffle · Fill · Transparent", or with Selected the
/// pinned name in the order's place.
pub(super) fn options_summary(s: &Settings, l10n: L10n) -> String {
    let order = sleep_orders(l10n)
        .iter()
        .find(|(order, _)| *order == s.sleep_order)
        .map_or_else(|| l10n.t("sleep-order-shuffle").into_owned(), |(_, name)| name.clone().into_owned());
    let fit = sleep_fits(l10n)
        .iter()
        .find(|(fit, _)| *fit == s.sleep_fit)
        .map_or_else(|| l10n.t("sleep-fit-fill").into_owned(), |(_, name)| name.clone().into_owned());
    let background = sleep_backgrounds(l10n)
        .iter()
        .find(|(background, _)| *background == s.sleep_background)
        .map_or_else(|| l10n.t("sleep-bg-transparent").into_owned(), |(_, name)| name.clone().into_owned());
    if s.sleep_order == SleepOrder::Selected {
        // The pinned name is a file name, not prose: `join` would capitalise
        // its first letter (cover.png -> Cover.png), so it stays verbatim,
        // isolated for bidi like the Picture row shows it.
        let name = sleep_picture_value(s, l10n).into_owned();
        format!("{name} · {fit} · {background}")
    } else {
        super::join(&[Some(order), Some(fit), Some(background)])
    }
}

/// What the sleep screen shows: Show, with a note on the book cover or on
/// the pictures ready and skipped and where to put them, and whether the
/// cover fills the screen and what colour shows around it; then the
/// Pictures page, with how the pictures themselves are shown. (Order, Fit
/// and Background were here once; with the Picture row they no longer fit
/// a 6" screen.)
pub(super) struct SleepPage {
    env: Env,
    /// The library worker's latest pass, for the note's counts.
    pub(super) pictures: Arc<sleep::Pictures>,
}

impl SleepPage {
    pub(super) fn new(env: Env) -> Self {
        let pictures = env.store.running_library_worker().map(|w| w.sleep_pictures()).unwrap_or_default();
        Self { env, pictures }
    }

    fn store(&self) -> &Store {
        &self.env.store
    }
}

impl Page for SleepPage {
    fn id(&self) -> PageId {
        PageId::SleepScreen
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store().settings();
        let l10n = self.store().l10n();
        let cover = s.sleep_show == SleepShow::BookCover;
        let pictures = sleep_note(self.pictures.ready.len(), self.pictures.skipped, self.pictures.subfolders, l10n);
        let cover_note = sleep_cover_note(l10n).into_owned();
        let note = if cover { cover_note.clone() } else { pictures.clone() };
        let shows = sleep_shows(l10n);
        let show_selected = choice_index(&shows, s.sleep_show);
        let cover_backgrounds = sleep_cover_backgrounds(l10n);
        let cover_background_selected = choice_index(&cover_backgrounds, s.sleep_cover_background);
        vec![
            Section::new(vec![
                Row::choice("show", l10n.t("sleep-show"), names(shows), Some(show_selected))
                    .search(l10n.t("sleep-show-search"))
                    .keywords(l10n.keywords("sleep-kw-show"))
                    .note(note)
                    .variants([cover_note, pictures]),
                Row::switch("cover_fill", l10n.t("sleep-cover-fill"), s.sleep_cover_fit == SleepFit::Fill)
                    .search(l10n.t("sleep-cover-fill-search"))
                    .keywords(l10n.keywords("sleep-kw-cover-fill")),
                Row::choice(
                    "cover_background",
                    l10n.t("sleep-cover-background"),
                    names(cover_backgrounds),
                    Some(cover_background_selected),
                )
                .search(l10n.t("sleep-cover-background-search"))
                .keywords(l10n.keywords("sleep-kw-cover-background")),
            ]),
            Section::new(vec![
                Row::link("pictures", PageId::SleepOptions.title(l10n))
                    .value(PageId::SleepOptions.summary(self.store()))
                    .opens(PageId::SleepOptions),
            ]),
        ]
    }

    /// Saves the choice and asks the library worker to prepare its cover or
    /// pictures. The Pictures row opens its page.
    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        if (id, event) == ("pictures", RowEvent::Tap) {
            return Action::Push(PageId::SleepOptions.open(cx.theme, cx.screen, &self.env));
        }
        let shows = [SleepShow::BookCover, SleepShow::Pictures, SleepShow::CoverWhileReading];
        let cover_backgrounds = [SleepBackground::White, SleepBackground::Black];
        let change = |s: &mut Settings| match (id, event) {
            ("cover_fill", RowEvent::Switch(on)) => s.sleep_cover_fit = if on { SleepFit::Fill } else { SleepFit::Fit },
            ("cover_background", RowEvent::Choose(i)) => s.sleep_cover_background = cover_backgrounds[i],
            ("show", RowEvent::Choose(i)) => s.sleep_show = shows[i],
            _ => {}
        };
        if super::save(self.store(), cx, "settings-what-sleep-screen", change)
            && let Some(worker) = self.store().running_library_worker()
        {
            if id == "cover_fill" || id == "cover_background" {
                worker.prepare_last_sleep_cover();
            } else {
                worker.prepare_sleep_pictures();
            }
        }
        Action::None
    }

    /// A pass finished: the note's counts.
    fn on_background(&mut self, cx: &mut EventCx) {
        if let Some(worker) = self.store().running_library_worker() {
            let pictures = worker.sleep_pictures();
            if !Arc::ptr_eq(&pictures, &self.pictures) {
                self.pictures = pictures;
                cx.redraw();
            }
        }
    }
}

/// The Pictures page, under Sleep screen: Order and the Picture it pins,
/// then how pictures fit and what shows through them — disabled for Book
/// cover (the Picture row only for Selected). Two sections, so a
/// landscape page balances its columns between them.
pub(super) struct SleepOptionsPage {
    env: Env,
}

impl SleepOptionsPage {
    pub(super) fn new(env: Env) -> Self {
        Self { env }
    }

    fn store(&self) -> &Store {
        &self.env.store
    }
}

impl Page for SleepOptionsPage {
    fn id(&self) -> PageId {
        PageId::SleepOptions
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store().settings();
        let l10n = self.store().l10n();
        let cover = s.sleep_show == SleepShow::BookCover;
        let orders = sleep_orders(l10n);
        let fits = sleep_fits(l10n);
        let backgrounds = sleep_backgrounds(l10n);
        let order_selected = choice_index(&orders, s.sleep_order);
        let fit_selected = choice_index(&fits, s.sleep_fit);
        let bg_selected = choice_index(&backgrounds, s.sleep_background);
        vec![
            Section::new(vec![
                Row::choice("order", l10n.t("sleep-order"), names(orders), Some(order_selected))
                    .search(l10n.t("sleep-order-search"))
                    .keywords(l10n.keywords("sleep-kw-order"))
                    .enabled(!cover),
                Row::link("picture", l10n.t("sleep-picture"))
                    .value(sleep_picture_value(&s, l10n))
                    .enabled(!cover && s.sleep_order == SleepOrder::Selected)
                    .opens(PageId::SleepPicture),
            ]),
            Section::new(vec![
                Row::choice("fit", l10n.t("sleep-fit"), names(fits), Some(fit_selected))
                    .search(l10n.t("sleep-fit-search"))
                    .keywords(l10n.keywords("sleep-kw-fit"))
                    .enabled(!cover),
                Row::choice("background", l10n.t("sleep-background"), names(backgrounds), Some(bg_selected))
                    .search(l10n.t("sleep-background-search"))
                    .keywords(l10n.keywords("sleep-kw-background"))
                    .note(l10n.t("sleep-background-note"))
                    .enabled(!cover),
            ]),
        ]
    }

    /// Saves the choice and asks the library worker to prepare its pictures.
    /// The Picture row opens the picker.
    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        if (id, event) == ("picture", RowEvent::Tap) {
            return Action::Push(PageId::SleepPicture.open(cx.theme, cx.screen, &self.env));
        }
        let orders = [SleepOrder::Shuffle, SleepOrder::InOrder, SleepOrder::Selected];
        let fits = [SleepFit::Fill, SleepFit::Fit];
        let backgrounds = [SleepBackground::Transparent, SleepBackground::White, SleepBackground::Black];
        let change = |s: &mut Settings| {
            if let (_, RowEvent::Choose(i)) = (id, event) {
                match id {
                    "order" => s.sleep_order = orders[i],
                    "fit" => s.sleep_fit = fits[i],
                    "background" => s.sleep_background = backgrounds[i],
                    _ => {}
                }
            }
        };
        if super::save(self.store(), cx, "settings-what-sleep-screen", change)
            && let Some(worker) = self.store().running_library_worker()
        {
            worker.prepare_sleep_pictures();
        }
        Action::None
    }
}

/// The picker the Picture row opens: a grid of the ready pictures'
/// thumbnails, their file names under them and a check on the saved one,
/// in the order the worker published them. A plain screen like Language,
/// not a page: it edits no setting but the one it saves, and reads only
/// the worker's latest published list — no folder listing, statting or
/// worker start on the UI thread. The one exception to no decoding: a
/// page of thumbnails — the small files the pass wrote beside the full
/// pictures, resized to their cells — is loaded here in `draw`, as
/// library covers are. The photos themselves are never decoded here.
pub(super) struct SleepPictureScreen {
    env: Env,
    screen: Rect,
    top: TopBar,
    grid: Grid,
    pager: Pager,
    /// Decoded thumbnails for the page on show, by name and cell size; a
    /// failed load is cached as `None`, so redraws don't re-open the file.
    /// Holds the current page only: a page turn or a new published pass
    /// clears it.
    thumbs: HashMap<ThumbKey, Option<sleep::Picture>>,
    /// The worker's latest published pass.
    pub(super) pictures: Arc<sleep::Pictures>,
}

/// A cached thumbnail's key: its picture's name and the size it was
/// resized to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ThumbKey {
    name: String,
    w: u32,
    h: u32,
}

/// The name band under a cell's picture, and the gap above it.
const NAME_BAND_MM: f32 = 3.4;
/// The space between the top bar's rule and the grid, as the Library's
/// header keeps under its top bar (`LIBRARY_HEADER_TOP_MM`): flush, the
/// cells' top edges would sit on the rule.
const GRID_TOP_MM: f32 = 2.2;
const NAME_GAP_MM: f32 = 0.8;

impl SleepPictureScreen {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env) -> Self {
        let pictures = env.store.running_library_worker().map(|w| w.sleep_pictures()).unwrap_or_default();
        let top = top_bar(PageId::SleepPicture.title(env.store.l10n()), screen, t);
        let mut this =
            Self { env, screen, top, grid: Grid::new(0, 1, 1), pager: Pager::new(1), thumbs: HashMap::new(), pictures };
        this.reload(t);
        this
    }

    /// The grid and pager as the store and the latest published pass have
    /// them now: a cell per ready picture, keeping the page (clamped by
    /// `Grid::place` when the grid is placed). The thumbnail cache is
    /// left alone: a failed save's reload keeps it, and a new pass
    /// clears it in `on_background`.
    fn reload(&mut self, t: &Theme) {
        let below = self.screen.split_top(t.top_bar).1;
        let pager_h = t.button_h + t.margin;
        let top = t.mm(GRID_TOP_MM);
        let area = Rect::new(below.x + t.margin, below.y + top, below.w - 2 * t.margin, below.h - top - pager_h);
        let (cols, rows) = picker_dims(self.screen, area, self.panel_aspect(), t);
        let page = self.grid.page;
        self.grid = Grid::new(self.pictures.ready.len(), cols, rows);
        self.grid.page = page;
        self.grid.place(area, picker_gap_x(cols, t), t.mm(2.0));
        let pager_rect = Rect::new(below.x + t.margin, below.bottom() - pager_h, below.w - 2 * t.margin, t.button_h);
        self.pager.place(pager_rect, t);
        self.pager.set(self.grid.page, self.grid.paging().pages());
    }

    /// The panel's portrait aspect, for the picture areas: the store's
    /// panel, or the screen stood up when it isn't known.
    fn panel_aspect(&self) -> (i32, i32) {
        let (w, h) = self.env.store.panel();
        if w > 0 && h > 0 {
            (w as i32, h as i32)
        } else if self.screen.w > self.screen.h {
            (self.screen.h, self.screen.w)
        } else {
            (self.screen.w, self.screen.h)
        }
    }

    /// A cell's picture area and name band: the picture at the panel's
    /// aspect in the cell's top-left, as big as the grid's base cell
    /// allows (as `grid_cover_rect` sizes library covers, so every area
    /// on a page is the same size and thumbs are never stretched), the
    /// name under it in one line.
    fn cell_parts(&self, cell: Rect, t: &Theme) -> (Rect, Rect) {
        let band = t.mm(NAME_BAND_MM);
        let gap = t.mm(NAME_GAP_MM);
        let (aw, ah) = self.panel_aspect();
        let (w, h) = self.grid.base_cell_size();
        let picture_h = (h - band - gap).min(w * ah / aw.max(1)).max(1);
        let picture_w = (picture_h * aw / ah.max(1)).clamp(1, w.max(1));
        let picture = Rect::new(cell.x, cell.y, picture_w, picture_h);
        let name = Rect::new(cell.x, picture.bottom() + gap, cell.w, band);
        (picture, name)
    }

    /// Whether `name` is the saved one now, as this screen's badge should
    /// show it.
    fn is_checked(&self, name: &str) -> bool {
        self.is_checked_with(self.env.store.settings().sleep_picture.as_deref(), name)
    }

    fn is_checked_with(&self, saved: Option<&str>, name: &str) -> bool {
        saved == Some(name)
    }

    /// The thumbnail for `name` resized to `area`, loaded and resized on
    /// first sight and cached after (a failed load as `None`): a page of
    /// thumbs at most, decoded in `draw`.
    fn thumb(&mut self, name: &str, path: &Path, area: Rect) -> Option<&sleep::Picture> {
        let key = ThumbKey { name: name.to_owned(), w: area.w.max(1) as u32, h: area.h.max(1) as u32 };
        if self.thumbs.contains_key(&key) {
            return self.thumbs.get(&key).and_then(Option::as_ref);
        }
        let loaded = sleep::load_thumb(path, self.env.store.color_mode()).ok();
        let sized = loaded
            .map(|picture| if picture.dimensions() == (key.w, key.h) { picture } else { picture.resize(key.w, key.h) });
        self.thumbs.insert(key.clone(), sized);
        self.thumbs.get(&key).and_then(Option::as_ref)
    }

    /// Shows the grid's page `p`, whose thumbnails load on the next draw.
    fn show_page(&mut self, p: usize, cx: &mut EventCx) {
        self.grid.page = p;
        self.pager.set(p, self.grid.paging().pages());
        self.thumbs.clear();
        cx.redraw();
    }

    /// One cell: the picture area filled with the sleep background, the
    /// thumbnail over it, its name centred under it. A missing or
    /// unloadable thumb leaves the outline and the name. The saved
    /// picture's area is outlined and badged.
    fn draw_cell(
        &mut self,
        cx: &mut DrawCx,
        i: usize,
        cell: Rect,
        pressed: bool,
        background: SleepBackground,
        saved: &str,
    ) {
        let t = cx.theme;
        let name = self.pictures.ready[i].name.clone();
        let thumb = self.pictures.ready[i].thumb.clone();
        let (area, name_rect) = self.cell_parts(cell, t);
        // The background as the panel shows it at sleep: White and Black
        // flipped on a dark canvas, Transparent the theme's page.
        let flip = if cx.canvas.is_dark() { 0xff } else { 0 };
        let fill = match background {
            SleepBackground::Transparent => PAPER,
            SleepBackground::White => PAPER ^ flip,
            SleepBackground::Black => flip,
        };
        cx.fill(area, fill);
        match self.thumb(&name, &thumb, area) {
            Some(picture) => picture.draw(cx.canvas, area),
            None => cx.canvas.stroke_rounded_rect(area, 0.0, picker_outline(t) as f32, INK),
        }
        if self.is_checked_with(Some(saved), &name) {
            cx.canvas.stroke_rounded_rect(area, 0.0, picker_outline(t) as f32, INK);
            draw_check_badge(cx, area);
        }
        if pressed {
            cx.canvas.stroke_rounded_rect(area, 0.0, (2 * t.border) as f32, INK);
            cx.hint(area, RefreshMode::Fast);
        } else {
            cx.hint(area, RefreshMode::Ui);
        }
        cx.line(&crate::gfx::isolate_bidi(&name), t.small.weight(Weight::SemiBold), name_rect, HAlign::Center);
    }
}

impl Screen for SleepPictureScreen {
    fn name(&self) -> &'static str {
        PageId::SleepPicture.log_name()
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::SleepPicture));
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        cx.fill(self.screen, PAPER);
        self.top.draw(cx);
        if self.pictures.ready.is_empty() {
            // Nothing ready: the note, centred where the grid goes.
            let t = cx.theme;
            let l10n = self.env.store.l10n();
            let folder = sleep_folder_note(l10n);
            let note = l10n.fmt("sleep-picture-empty", &[("folder", folder.as_ref().into())]);
            let style = t.small.gray(INK2);
            let area = self.grid.rect();
            let (_, h) = cx.text.measure(&note, style, Some(area.w as f32));
            let h = h.ceil() as i32;
            let rect = Rect::new(area.x, area.y + (area.h - h) / 2, area.w, h);
            cx.paragraph(&note, style, rect, HAlign::Center);
        } else {
            let pressed = self.grid.pressed();
            let settings = self.env.store.settings();
            let saved = settings.sleep_picture.as_deref().unwrap_or("");
            for (i, cell) in self.grid.cells() {
                self.draw_cell(cx, i, cell, pressed == Some(i), settings.sleep_background, saved);
            }
        }
        if self.grid.paging().pages() > 1 {
            self.pager.draw(cx);
        }
    }

    /// Page buttons page the grid, as the pager's arrows do.
    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if let Some(p) = self.pager.on_key(key) {
            self.show_page(p, cx);
        }
        Action::None
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if top_bar_gesture(&mut self.top, &g, cx) {
            return Action::Pop;
        }
        if self.grid.paging().pages() > 1 {
            let before = self.pager.visual_state();
            let event = self.pager.on_gesture(&g);
            if self.pager.visual_state() != before {
                cx.redraw();
            }
            if let Some(PagerEvent::Changed(p)) = event {
                self.show_page(p, cx);
                return Action::None;
            }
        }
        let before = self.grid.pressed();
        let event = self.grid.on_gesture(&g);
        if event.is_some() || self.grid.pressed() != before {
            cx.redraw();
        }
        // A swipe on the grid turns its page, after the grid has let the
        // touch go so no cell stays pressed.
        if let Gesture::Swipe { dir, from, .. } = g
            && self.grid.rect().contains(from)
            && let Some(p) = self.pager.on_swipe(dir)
        {
            self.show_page(p, cx);
            return Action::None;
        }
        if let Some(GridEvent::Tapped(i)) = event {
            let name = self.pictures.ready[i].name.clone();
            if self.is_checked(&name) {
                return Action::Pop;
            }
            if save(&self.env.store, cx, "settings-what-sleep-screen", |s| s.sleep_picture = Some(name)) {
                return Action::Pop;
            }
            // The save failed: the toast has been shown, and the check
            // redraws from what is stored. The thumb cache stays.
            self.reload(cx.theme);
        }
        Action::None
    }

    /// A pass published new pictures (a pass finishing, files added over
    /// Wi-Fi while this is open): the cells follow, keeping the page
    /// (clamped), and the page's thumbnails go with the old list.
    fn on_background(&mut self, cx: &mut EventCx) {
        if let Some(worker) = self.env.store.running_library_worker() {
            let pictures = worker.sleep_pictures();
            if !Arc::ptr_eq(&pictures, &self.pictures) {
                self.pictures = pictures;
                self.thumbs.clear();
                self.reload(cx.theme);
                cx.redraw();
            }
        }
    }
}

/// The picker's grid dimensions over `area` on `screen`, following the
/// library grid's (`library_grid_dims`): cells of about 24.5 mm in
/// portrait at 100 mm or wider, 3 × 3 narrower, about 22 mm in landscape;
/// the rows fill the height at the panel's aspect, with a name band under
/// each picture.
fn picker_dims(screen: Rect, area: Rect, aspect: (i32, i32), t: &Theme) -> (usize, usize) {
    let landscape = screen.w > screen.h;
    let content_w = area.w;
    let (cols, min_rows) = if landscape {
        ((content_w / t.mm(22.0)).clamp(6, 8) as usize, 2)
    } else if screen.w < t.mm(100.0) {
        (3, 3)
    } else {
        ((content_w / t.mm(24.5)).clamp(4, 8) as usize, 3)
    };
    let gap_y = t.mm(2.0);
    let cell_w = (content_w - picker_gap_x(cols, t) * (cols as i32 - 1)) / cols as i32;
    let picture_h = (cell_w * aspect.1 / aspect.0.max(1)).max(1);
    let cell_h = picture_h + t.mm(NAME_GAP_MM) + t.mm(NAME_BAND_MM) + gap_y;
    let rows = (((area.h + cell_h / 2) / cell_h.max(1)) as usize).max(min_rows);
    (cols, rows)
}

/// The gap between the picker's columns, as the library grid's.
fn picker_gap_x(cols: usize, t: &Theme) -> i32 {
    match cols {
        3 => t.mm(2.8),
        4 | 5 => t.mm(3.4),
        _ => t.mm(2.6),
    }
}

/// Crisp 2 px picture outline at 300 dpi (1 px at 167 dpi), as library
/// covers'.
fn picker_outline(t: &Theme) -> i32 {
    t.mm(0.17).max(1)
}

/// A solid check circle in the bottom-right corner of the chosen
/// picture's area, with a paper ring so it shows on dark pictures
/// (modelled on the finished-book badge in `cover_draw.rs`).
fn draw_check_badge(cx: &mut DrawCx, area: Rect) {
    let t = cx.theme;
    let size = t.mm(4.0);
    let inset = t.mm(1.0);
    let badge = Rect::new(area.right() - inset - size, area.bottom() - inset - size, size, size);
    let r = size as f32 / 2.0;
    let (x, y) = (badge.x as f32 + r, badge.y as f32 + r);
    cx.canvas.fill_circle(x, y, r + (2 * t.border) as f32, PAPER);
    cx.canvas.fill_circle(x, y, r, INK_FILL);
    cx.icon(Icon::Check, badge, t.mm(2.4), PAPER);
}

/// A row's choices.
fn names<T, const N: usize>(list: [(T, Cow<'static, str>); N]) -> Vec<Cow<'static, str>> {
    list.into_iter().map(|(_, name)| name).collect()
}

/// Where `value` is in a row's choices.
fn choice_index<T: PartialEq>(list: &[(T, Cow<'static, str>)], value: T) -> usize {
    list.iter().position(|(v, _)| *v == value).unwrap_or(0)
}

/// The note under Show for pictures: how many are ready and skipped, where
/// they go, and that pictures in subfolders aren't used when there are any.
fn sleep_note(ready: usize, skipped: usize, subfolders: usize, l10n: L10n) -> String {
    let folder = sleep_folder_note(l10n);
    let note = if skipped == 0 {
        l10n.fmt("sleep-pictures-note", &[("ready", ready.into()), ("folder", folder.as_ref().into())])
    } else {
        l10n.fmt(
            "sleep-pictures-note-skipped",
            &[("ready", ready.into()), ("skipped", skipped.into()), ("folder", folder.as_ref().into())],
        )
    };
    if subfolders == 0 { note } else { format!("{note} {}", l10n.t("sleep-subfolders-note")) }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::model::{Kind, Row};
    use super::super::screen::SettingsPage;
    use super::super::screen::tests::{back, draw, env, tap, with_cx};
    use super::*;
    use crate::geom::Rect;
    use crate::platform::Waker;
    use crate::ui::fit::SCREENS;
    use crate::ui::theme::Theme;

    /// Show's choice and its note, on the Sleep screen page.
    fn state(page: &SleepPage) -> (Option<usize>, String) {
        let sections = page.sections();
        let show = &sections[0].rows[0];
        let Kind::Choice { selected, .. } = show.kind else { panic!("Show is a choice") };
        (selected, show.note.clone().unwrap())
    }

    /// Whether Order, Fit and Background, on the Pictures page, are all
    /// enabled (or all not).
    fn options_enabled(page: &SleepOptionsPage) -> bool {
        let sections = page.sections();
        let rows: Vec<&Row> = sections.iter().flat_map(|s| &s.rows).filter(|r| r.id != "picture").collect();
        assert!(rows.windows(2).all(|w| w[0].enabled == w[1].enabled), "Order, Fit and Background alike");
        rows[0].enabled
    }

    /// The Picture row's value and whether it is enabled.
    fn picture_row(page: &SleepOptionsPage) -> (Option<String>, bool) {
        let sections = page.sections();
        let row = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "picture").expect("the Picture row");
        let Kind::Link { value, .. } = &row.kind else { panic!("Picture is a link") };
        (value.clone(), row.enabled)
    }

    fn ready(names: &[&str]) -> Arc<sleep::Pictures> {
        Arc::new(sleep::Pictures {
            ready: names
                .iter()
                .map(|name| sleep::Ready { name: (*name).to_owned(), path: PathBuf::new(), thumb: PathBuf::new() })
                .collect(),
            skipped: 0,
            subfolders: 0,
        })
    }

    #[test]
    fn sleep_page_saves_and_disables_order_and_fit_for_book_cover() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(167), Rect::new(0, 0, 600, 800));
        let en = L10n::default();
        // The cover's fit and background join the line only off their defaults.
        assert_eq!(PageId::SleepScreen.summary(&store), "Book cover");
        let mut page = SettingsPage::new(&t, screen, store.clone(), SleepPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert_eq!(state(&page.page), (Some(0), sleep_cover_note(en).into_owned()));
        let mut options = SettingsPage::new(&t, screen, store.clone(), SleepOptionsPage::new(env(&store)));
        draw(&mut options, &t, screen);
        assert!(!options_enabled(&options.page), "Order, Fit and Background are off for Book cover");
        // Filling works for Book cover, and the summary says so.
        let cover_fill = page.control("cover_fill");
        tap(&mut page, &t, screen, cover_fill);
        assert_eq!(store.settings().sleep_cover_fit, SleepFit::Fill);
        assert_eq!(PageId::SleepScreen.summary(&store), "Book cover · filled cover");
        // A white ground names itself too; the default black doesn't.
        store.update_settings(|s| s.sleep_cover_background = SleepBackground::White).unwrap();
        assert_eq!(PageId::SleepScreen.summary(&store), "Book cover · filled cover · white behind it");
        // Disabled rows ignore taps.
        let fit = options.control("fit").columns(2, 0)[1];
        tap(&mut options, &t, screen, fit);
        assert_eq!(store.settings().sleep_fit, SleepFit::Fill);
        // Pictures enables them and the summary shows it; the cover's fit
        // and background set nothing with pictures, so they leave the line.
        let pictures = page.control("show").columns(3, 0)[1];
        tap(&mut page, &t, screen, pictures);
        assert_eq!(store.settings().sleep_show, SleepShow::Pictures);
        assert_eq!(state(&page.page), (Some(1), sleep_note(0, 0, 0, en)));
        assert!(options_enabled(&options.page));
        assert_eq!(PageId::SleepScreen.summary(&store), "Pictures");
        draw(&mut options, &t, screen);
        tap(&mut options, &t, screen, fit);
        let order = options.control("order").columns(3, 0)[1];
        tap(&mut options, &t, screen, order);
        assert_eq!((store.settings().sleep_fit, store.settings().sleep_order), (SleepFit::Fit, SleepOrder::InOrder));
        let black = options.control("background").columns(3, 0)[2];
        tap(&mut options, &t, screen, black);
        assert_eq!(store.settings().sleep_background, SleepBackground::Black);
        assert_eq!(sleep_note(1, 2, 0, en), format!("1 picture ready, 2 skipped. {}", sleep_folder_note(en)));
        assert!(sleep_note(0, 0, 1, en).ends_with(". Pictures in subfolders of verso/sleep aren’t used."));
    }

    /// Selected enables the Picture row, Shuffle and Book cover disable it:
    /// a disabled row's tap is ignored and its search value is None.
    #[test]
    fn selected_enables_the_picture_row_and_shuffle_and_book_cover_disable_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let en = L10n::default();
        let mut page = SettingsPage::new(&t, screen, store.clone(), SleepOptionsPage::new(env(&store)));
        draw(&mut page, &t, screen);
        // Book cover, Shuffle: Picture is off, with no name chosen yet.
        assert_eq!(picture_row(&page.page), (Some("None".into()), false));
        let picture = page.control("picture");
        assert!(matches!(tap(&mut page, &t, screen, picture).0, Action::None), "a disabled row is ignored");
        let sections = page.page.sections();
        let row = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "picture").unwrap();
        assert_eq!(row.current(en), None, "no search value while disabled");
        assert_eq!(row.opens, Some(PageId::SleepPicture), "…but still indexed as the picker page");

        // Pictures with Selected: on.
        store.update_settings(|s| (s.sleep_show, s.sleep_order) = (SleepShow::Pictures, SleepOrder::Selected)).unwrap();
        draw(&mut page, &t, screen);
        assert_eq!(picture_row(&page.page), (Some("None".into()), true));
        // join capitalizes the line, as every summary does: Selected with
        // nothing pinned reads "None".
        assert_eq!(PageId::SleepOptions.summary(&store), "None · Fill · Transparent");
        let sections = page.page.sections();
        let row = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "picture").unwrap();
        assert_eq!(row.current(en), Some("None".into()));

        // Back to Shuffle: off again, and the Pictures page's summary falls
        // back to naming the order.
        store.update_settings(|s| s.sleep_order = SleepOrder::Shuffle).unwrap();
        draw(&mut page, &t, screen);
        assert_eq!(picture_row(&page.page), (Some("None".into()), false));
        assert_eq!(PageId::SleepOptions.summary(&store), "Shuffle · Fill · Transparent");

        // Cover while reading with Selected: on (Show isn't Book cover).
        store
            .update_settings(|s| (s.sleep_show, s.sleep_order) = (SleepShow::CoverWhileReading, SleepOrder::Selected))
            .unwrap();
        draw(&mut page, &t, screen);
        assert!(picture_row(&page.page).1);
    }

    /// Cover background is White/Black only, always enabled like cover
    /// fill: choosing one saves it and asks for the last-read cover to be
    /// prepared again, never a picture pass.
    #[test]
    fn cover_background_saves_and_asks_for_a_cover_prepare() {
        use crate::library::worker::Worker;

        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let worker = Worker::stub();
        store.install_library_worker(&worker);
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = SettingsPage::new(&t, screen, store.clone(), SleepPage::new(env(&store)));
        draw(&mut page, &t, screen);
        let background = page.control("cover_background");
        // Always enabled, like cover fill: Book cover (checked here) and
        // Pictures alike, so it can be tapped either way.
        let sections = page.page.sections();
        let row = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "cover_background").expect("Cover background");
        assert!(row.enabled);
        let white = background.columns(2, 0)[0];
        tap(&mut page, &t, screen, white);
        assert_eq!(store.settings().sleep_cover_background, SleepBackground::White);
        assert!(worker.sleep_cover_pending(), "prepares the last-read cover again");
        assert!(!worker.sleep_pictures_pending(), "no picture pass");

        // Pictures shows the row enabled too.
        store.update_settings(|s| s.sleep_show = SleepShow::Pictures).unwrap();
        draw(&mut page, &t, screen);
        let sections = page.page.sections();
        let row = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "cover_background").expect("Cover background");
        assert!(row.enabled);
        let black = page.control("cover_background").columns(2, 0)[1];
        tap(&mut page, &t, screen, black);
        assert_eq!(store.settings().sleep_cover_background, SleepBackground::Black);
        assert!(worker.sleep_cover_pending(), "still prepares the cover");
        assert!(!worker.sleep_pictures_pending(), "still no picture pass");
    }

    /// Choosing Selected keeps any saved name.
    #[test]
    fn choosing_selected_keeps_the_saved_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        store
            .update_settings(|s| {
                (s.sleep_show, s.sleep_order, s.sleep_picture) =
                    (SleepShow::Pictures, SleepOrder::InOrder, Some("cat.png".into()));
            })
            .unwrap();
        let mut page = SettingsPage::new(&t, screen, store.clone(), SleepOptionsPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert_eq!(picture_row(&page.page), (Some("cat.png".into()), false), "kept while off");
        let selected = page.control("order").columns(3, 0)[2];
        tap(&mut page, &t, screen, selected);
        assert_eq!(store.settings().sleep_order, SleepOrder::Selected);
        assert_eq!(store.settings().sleep_picture.as_deref(), Some("cat.png"), "kept");
        assert_eq!(picture_row(&page.page), (Some("cat.png".into()), true));
        assert_eq!(PageId::SleepPicture.summary(&store), "cat.png");
    }

    /// Saves and pops: the Pictures page then shows the name as its
    /// row value, Order staying Selected.
    #[test]
    fn tapping_an_unchecked_picture_saves_it_and_pops() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        store.update_settings(|s| (s.sleep_show, s.sleep_order) = (SleepShow::Pictures, SleepOrder::Selected)).unwrap();
        let mut page = SettingsPage::new(&t, screen, store.clone(), SleepOptionsPage::new(env(&store)));
        draw(&mut page, &t, screen);
        let picture_rect = page.control("picture");
        let (Action::Push(picker), _) = tap(&mut page, &t, screen, picture_rect) else {
            panic!("Picture opens the picker")
        };
        assert_eq!(picker.name(), "Sleep picture");
        // Seed the pushed picker as a finished pass would leave it, and
        // tap "dog.png".
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        picker.pictures = ready(&["cat.png", "dog.png"]);
        picker.reload(&t);
        draw(&mut picker, &t, screen);
        let dog = picker.grid.cell_rect(1).unwrap();
        assert!(matches!(tap(&mut picker, &t, screen, dog).0, Action::Pop), "saving pops");
        assert_eq!(store.settings().sleep_picture.as_deref(), Some("dog.png"));
        assert_eq!(store.settings().sleep_order, SleepOrder::Selected);
        assert_eq!(picture_row(&page.page), (Some("dog.png".into()), true), "shown on the Pictures page");
        assert_eq!(PageId::SleepOptions.summary(&store), "dog.png · Fill · Transparent");
    }

    /// Tapping the checked cell pops without saving. The outline and
    /// badge follow the stored name; a saved name no ready picture has
    /// leaves no badge.
    #[test]
    fn tapping_the_checked_picture_pops_without_saving() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        store
            .update_settings(|s| {
                s.sleep_show = SleepShow::Pictures;
                s.sleep_order = SleepOrder::Selected;
                s.sleep_picture = Some("cat.png".into());
            })
            .unwrap();
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        picker.pictures = ready(&["cat.png", "dog.png"]);
        picker.reload(&t);
        assert!(picker.is_checked("cat.png") && !picker.is_checked("dog.png"));
        draw(&mut picker, &t, screen);
        let cat = picker.grid.cell_rect(0).unwrap();
        assert!(matches!(tap(&mut picker, &t, screen, cat).0, Action::Pop));
        assert_eq!(store.settings().sleep_picture.as_deref(), Some("cat.png"), "unchanged");
        // A stale saved name badges nothing ready.
        store.update_settings(|s| s.sleep_picture = Some("gone.png".into())).unwrap();
        assert!(picker.grid.cells().iter().all(|&(i, _)| !picker.is_checked(&picker.pictures.ready[i].name)));
    }

    /// A failed save keeps the picker open with the check redrawn from
    /// the stored settings, the toast shown, and the thumbnail cache
    /// intact: the failures already cached are not re-opened.
    #[test]
    fn a_failed_save_keeps_the_picker_open_with_the_stored_check() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let store = Store::at(data.clone());
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        store
            .update_settings(|s| {
                s.sleep_show = SleepShow::Pictures;
                s.sleep_order = SleepOrder::Selected;
                s.sleep_picture = Some("cat.png".into());
            })
            .unwrap();
        // A directory where the temporary file goes makes every save fail.
        std::fs::create_dir_all(data.join("settings.json.tmp")).unwrap();
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        picker.pictures = ready(&["cat.png", "dog.png"]);
        picker.reload(&t);
        draw(&mut picker, &t, screen);
        assert!(!picker.thumbs.is_empty(), "the thumbs are cached from the draw");
        let before: Vec<_> = picker.thumbs.keys().cloned().collect();
        let dog = picker.grid.cell_rect(1).unwrap();
        let (action, toast) = tap(&mut picker, &t, screen, dog);
        assert!(matches!(action, Action::None), "the picker stays open");
        assert_eq!(toast.as_deref(), Some("Couldn't save sleep screen"));
        assert_eq!(store.settings().sleep_picture.as_deref(), Some("cat.png"), "stored unchanged");
        assert!(picker.is_checked("cat.png") && !picker.is_checked("dog.png"), "the check follows what is stored");
        assert_eq!(
            picker.thumbs.keys().cloned().collect::<Vec<_>>(),
            before,
            "a failed save's reload doesn't clear the cache"
        );
    }

    /// No running worker: the picker opens empty, without panicking,
    /// draws the empty note, and taps do nothing but Back.
    #[test]
    fn no_running_worker_opens_an_empty_picker() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        assert!(store.running_library_worker().is_none());
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        assert!(picker.pictures.ready.is_empty());
        assert!(picker.grid.cells().is_empty());
        let canvas = draw(&mut picker, &t, screen);
        assert!(canvas.gray_data().iter().any(|&p| p < PAPER), "the empty note was drawn");
        let area = picker.grid.rect();
        let middle = Rect::new(area.center().x - 1, area.center().y - 1, 2, 2);
        assert!(matches!(tap(&mut picker, &t, screen, middle).0, Action::None), "a tap does nothing");
        assert!(matches!(tap(&mut picker, &t, screen, back(&t)).0, Action::Pop), "Back still pops");
    }

    /// A background pass publishing a new picture refreshes the grid
    /// (page kept, clamped when the list shrinks, thumbs cleared); one
    /// dropping the checked name clears the badge while the saved name
    /// is unchanged.
    #[test]
    fn a_background_pass_refreshes_the_picker() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        store
            .update_settings(|s| {
                s.sleep_show = SleepShow::Pictures;
                s.sleep_order = SleepOrder::Selected;
                s.sleep_picture = Some("cat.png".into());
            })
            .unwrap();
        let worker = store.library_worker(Waker::new(|| {}));
        worker.set_sleep_pictures((*ready(&["cat.png"])).clone());
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        assert_eq!(picker.grid.count, 1);
        draw(&mut picker, &t, screen);
        assert!(!picker.thumbs.is_empty());
        // A pass publishes a second picture: it joins the grid, and the
        // page's thumbnails go with the old list.
        worker.set_sleep_pictures((*ready(&["cat.png", "dog.png"])).clone());
        let mut redraw = false;
        with_cx(&t, screen, &mut redraw, |cx| picker.on_background(cx));
        assert!(redraw, "the refresh redraws");
        assert_eq!(picker.pictures.ready.len(), 2);
        assert_eq!(picker.grid.count, 2);
        assert!(picker.is_checked("cat.png"));
        assert!(picker.thumbs.is_empty(), "a new pass clears the thumb cache");
        // The page is kept across a refresh…
        let many: Vec<String> = (0..60).map(|i| format!("p{i}.png")).collect();
        let names: Vec<&str> = many.iter().map(String::as_str).collect();
        worker.set_sleep_pictures((*ready(&names)).clone());
        with_cx(&t, screen, &mut redraw, |cx| picker.on_background(cx));
        assert!(picker.grid.paging().pages() > 1);
        picker.grid.page = 1;
        picker.pager.set(1, picker.grid.paging().pages());
        worker.set_sleep_pictures((*ready(&names)).clone());
        with_cx(&t, screen, &mut redraw, |cx| picker.on_background(cx));
        assert_eq!(picker.grid.page, 1, "the page is kept");
        // …and clamped when the list shrinks past it.
        worker.set_sleep_pictures((*ready(&["dog.png"])).clone());
        with_cx(&t, screen, &mut redraw, |cx| picker.on_background(cx));
        assert_eq!(picker.grid.page, 0, "the page is clamped");
        assert_eq!(picker.grid.count, 1);
        assert_eq!(picker.pictures.ready[0].name, "dog.png");
        assert!(!picker.is_checked("dog.png"), "no badge on what is gone");
        assert_eq!(store.settings().sleep_picture.as_deref(), Some("cat.png"), "the saved name is unchanged");
        assert_eq!(PageId::SleepPicture.summary(&store), "cat.png", "…and still shown as a hint");
    }

    /// The pager, the page buttons and a swipe on the grid turn its page —
    /// and clear the thumbnails, so the new page's are loaded afresh.
    #[test]
    fn the_pager_turns_the_grid_page() {
        use crate::geom::Point;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        let many: Vec<String> = (0..60).map(|i| format!("p{i}.png")).collect();
        let names: Vec<&str> = many.iter().map(String::as_str).collect();
        picker.pictures = ready(&names);
        picker.reload(&t);
        assert!(picker.grid.paging().pages() > 1);
        draw(&mut picker, &t, screen);
        assert!(!picker.thumbs.is_empty(), "page 0's thumbs are cached");
        let next = picker.pager.rect();
        let next = Point::new(next.right() - t.target / 2, next.center().y);
        let mut redraw = false;
        with_cx(&t, screen, &mut redraw, |cx| {
            picker.on_gesture(Gesture::Down(next), cx);
            picker.on_gesture(Gesture::Tap(next), cx);
        });
        assert!(redraw);
        assert_eq!(picker.grid.page, 1);
        assert_eq!(picker.pager.page, 1);
        assert!(picker.thumbs.is_empty(), "a page turn clears the cache");
        draw(&mut picker, &t, screen);
        assert!(picker.thumbs.iter().all(|(k, _)| many.contains(&k.name)), "only the new page's thumbs");
        // A page button turns it too, as does a swipe on the grid.
        with_cx(&t, screen, &mut redraw, |cx| {
            picker.on_key(crate::platform::KeyAction::PagePrev, cx);
        });
        assert_eq!((picker.grid.page, picker.pager.page), (0, 0));
        assert!(picker.thumbs.is_empty(), "a page button clears the cache");
        let from = picker.grid.rect().center();
        let to = Point::new(from.x - t.mm(20.0), from.y);
        let swipe = Gesture::Swipe { dir: crate::ui::gesture::Direction::Left, from, to };
        with_cx(&t, screen, &mut redraw, |cx| {
            picker.on_gesture(Gesture::Down(from), cx);
            picker.on_gesture(swipe, cx);
        });
        assert_eq!((picker.grid.page, picker.pager.page, picker.grid.pressed()), (1, 1, None));
    }

    /// A cell whose thumb fails to load (the tests' thumbs are empty
    /// paths, so nothing loads) draws its outline and name only — never
    /// a block — and the failure is cached, so a redraw doesn't re-open
    /// the file.
    #[test]
    fn a_cell_whose_thumb_fails_to_load_draws_outline_and_name_only() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
        picker.pictures = ready(&["cat.png"]);
        picker.reload(&t);
        let cell = picker.grid.cell_rect(0).unwrap();
        let (area, name_rect) = picker.cell_parts(cell, &t);
        let canvas = draw(&mut picker, &t, screen);
        assert_eq!(picker.thumbs.len(), 1, "the failure is cached");
        let key = picker.thumbs.keys().next().unwrap().clone();
        assert!(picker.thumbs.get(&key).is_some_and(Option::is_none));
        let again = draw(&mut picker, &t, screen);
        assert_eq!(picker.thumbs.len(), 1, "a redraw re-opens nothing");
        assert_eq!(canvas.gray_data(), again.gray_data(), "the same outline cell");
        // The area is paper with an ink outline, the name under it inked.
        let at = |x: i32, y: i32| canvas.gray_data()[y as usize * screen.w as usize + x as usize];
        assert_eq!(at(area.x, area.y), INK, "the top-left corner is the outline");
        assert_eq!(at(area.center().x, area.center().y), PAPER, "no block inside");
        assert!(
            (name_rect.y..name_rect.bottom()).any(|y| (name_rect.x..name_rect.right()).any(|x| at(x, y) < PAPER)),
            "the name is drawn"
        );
    }

    /// A see-through thumb's bars show the chosen background, as the
    /// panel shows it at sleep: White and Black in light and dark mode,
    /// Transparent the theme's page colour.
    #[test]
    fn a_see_through_thumbs_bar_shows_the_chosen_background() {
        use crate::gfx::{Canvas, IconRenderer, TextRenderer};
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(167), Rect::new(0, 0, 600, 800));
        // The thumb: Fit's bars over and under a gray picture (a quarter
        // of it see-through, its colour already on black).
        let thumb_path = dir.path().join("thumb.png");
        let rgba = image::RgbaImage::from_fn(60, 80, |_, y| {
            if !(20..60).contains(&y) { image::Rgba([0, 0, 0, 0]) } else { image::Rgba([100, 100, 100, 255]) }
        });
        rgba.save(&thumb_path).unwrap();
        let make = |background: SleepBackground, dark: bool| {
            store
                .update_settings(|s| {
                    s.sleep_show = SleepShow::Pictures;
                    s.sleep_order = SleepOrder::Selected;
                    s.sleep_background = background;
                })
                .unwrap();
            let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
            picker.pictures = Arc::new(sleep::Pictures {
                ready: vec![sleep::Ready { name: "cat.png".into(), path: PathBuf::new(), thumb: thumb_path.clone() }],
                skipped: 0,
                subfolders: 0,
            });
            picker.reload(&t);
            let cell = picker.grid.cell_rect(0).unwrap();
            let (area, name_rect) = picker.cell_parts(cell, &t);
            let (mut canvas, mut text, mut icons, mut hints) =
                (Canvas::new(screen.w as u32, screen.h as u32), TextRenderer::new(), IconRenderer::default(), vec![]);
            canvas.fill(PAPER);
            canvas.set_dark(dark);
            {
                let mut cx = DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints);
                picker.draw(&mut cx);
            }
            (canvas, area, name_rect)
        };
        // (background, dark, bar) as the canvas holds them, against the
        // theme page, which the screen fills with PAPER in both modes:
        // White fills PAPER flipped on a dark canvas (so the panel shows
        // white in both), Black the flip itself, Transparent PAPER
        // itself, so the bar matches the page around the cell only
        // there. On the panel (flipped back on dark) White is white and
        // Black black in both modes.
        for (background, dark, bar) in [
            (SleepBackground::White, false, PAPER),
            (SleepBackground::White, true, 0),
            (SleepBackground::Black, false, 0),
            (SleepBackground::Black, true, PAPER),
            (SleepBackground::Transparent, false, PAPER),
            (SleepBackground::Transparent, true, PAPER),
        ] {
            let (canvas, area, name_rect) = make(background, dark);
            let at = |x: i32, y: i32| canvas.gray_data()[y as usize * screen.w as usize + x as usize];
            // The bar pixel, well inside the top bar (below the padding
            // the fit leaves and clear of the checked outline), and the
            // page above the cell, as the canvas holds them.
            let bar_y = area.y + t.mm(3.0);
            assert_eq!(at(area.x + 2, bar_y), bar, "{background:?} dark {dark}: the bar");
            // The page in the name band's gap under the picture: the
            // gap between cells holds the theme page, whatever the
            // background draws in the area.
            assert_eq!(at(name_rect.x + 2, name_rect.y - 1), PAPER, "{background:?} dark {dark}: the page");
            // The picture itself shows through the bar's blend unchanged
            // (dithered to the panel's grays, so within a step).
            let shown = at(area.center().x, area.center().y) ^ if dark { 0xff } else { 0 };
            assert!((100i32 - shown as i32).abs() <= 17, "{background:?} dark {dark}: the picture shows {shown}");
        }
    }

    /// The picker drawn at each `SCREENS` size with a long checked name:
    /// its cells fit, nothing runs off the bottom or past the right edge,
    /// and the pager strip is reserved.
    #[test]
    fn the_picker_fits_every_screen_with_a_long_checked_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let long = "صورة-كتاب-مدرسة-طويلة-جداً-مع-اسم-ملف-عربي-كبير-للاختبار.png";
        store
            .update_settings(|s| {
                s.sleep_show = SleepShow::Pictures;
                s.sleep_order = SleepOrder::Selected;
                s.sleep_picture = Some(long.into());
            })
            .unwrap();
        for (w, h, dpi) in SCREENS {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let mut picker = SleepPictureScreen::new(&t, screen, env(&store));
            let many: Vec<String> = (0..40).map(|i| format!("picture-{i}.png")).collect();
            let names: Vec<&str> = many.iter().map(String::as_str).collect();
            let mut pictures = (*ready(&names)).clone();
            pictures.ready.insert(0, sleep::Ready { name: long.into(), path: PathBuf::new(), thumb: PathBuf::new() });
            picker.pictures = Arc::new(pictures);
            picker.reload(&t);
            draw(&mut picker, &t, screen);
            assert!(picker.is_checked(long), "{w}x{h}");
            let content = screen.split_top(t.top_bar).1;
            let pager_h = t.button_h + t.margin;
            let bottom = if picker.grid.paging().pages() > 1 { content.bottom() - pager_h } else { content.bottom() };
            for (i, cell) in picker.grid.cells() {
                assert!(cell.x >= 0 && cell.right() <= w, "{w}x{h} cell {i} {cell:?}");
                // Clear of the top bar's rule, which is drawn under the bar.
                assert!(cell.y >= content.y + t.border && cell.bottom() <= bottom, "{w}x{h} cell {i} {cell:?}");
                assert!(i < picker.pictures.ready.len());
            }
            assert!(picker.pager.rect().bottom() <= content.bottom(), "{w}x{h}");
            // The long name clips to its band: the drawn line never leaves it.
            let cell = picker.grid.cell_rect(0).unwrap();
            let (area, name_rect) = picker.cell_parts(cell, &t);
            assert!(name_rect.bottom() <= cell.bottom(), "{w}x{h} name band {name_rect:?}");
            // The picture area keeps the panel's aspect, so thumbs aren't
            // stretched (within a pixel of rounding), inside its cell.
            let (aw, ah) = picker.panel_aspect();
            assert!((area.w * ah - area.h * aw).abs() <= aw.max(ah), "{w}x{h} area {area:?} not {aw}:{ah}");
            assert!(area.right() <= cell.right() && area.bottom() <= cell.bottom(), "{w}x{h} {area:?} in {cell:?}");
        }
    }

    /// A long RTL name in the Picture row's value fits the Pictures page
    /// like any other row: the sweep's bounds, at the 6" sizes.
    #[test]
    fn the_sleep_page_fits_with_a_long_rtl_picture_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let long = "صورة-ذات-اسم-عربي-طويل-جداً-للاختبار-في-صف-الصورة-المحددة.png";
        store
            .update_settings(|s| {
                s.sleep_show = SleepShow::Pictures;
                s.sleep_order = SleepOrder::Selected;
                s.sleep_picture = Some(long.into());
            })
            .unwrap();
        for (w, h, dpi) in [(600, 800, 167), (800, 600, 167), (1072, 1448, 300), (1448, 1072, 300)] {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let page = SettingsPage::new(&t, screen, store.clone(), SleepOptionsPage::new(env(&store)));
            let errors = page.fit_errors(&t, screen);
            assert!(errors.is_empty(), "{w}x{h}: {}", errors.join("; "));
        }
    }
}
