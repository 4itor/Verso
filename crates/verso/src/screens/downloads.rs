//! Settings → Updates & downloads → Downloads: a link to Get dictionaries,
//! followed by the optional modules of the newest release, one row each with
//! its name, size and action (Install, Remove, or "Update Verso first"). The
//! list is the last check's (`state.json`), shown at once; opening the screen
//! always checks again, since that list may come from an older build or predate
//! the newest release. Install and Remove confirm in a sheet, then the update
//! screen stages the change and restarts Verso for the launcher to switch the
//! files.
use std::borrow::Cow;
use std::sync::Arc;

use verso_update::check::{Module, ModuleState, Offer};

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::platform::{RefreshMode, Waker};
use crate::screens::format::{self, check_error_plain, file_size};
use crate::screens::get_dictionaries::GetDictionaries;
use crate::screens::update::{UpdateScreen, sheet};
use crate::screens::{Action, EventCx, Screen};
use crate::store::Store;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{Button, ButtonKind, Pager, PagerEvent, Sheet, TopBar};
use crate::update::{self, CheckFailure, Job, ModuleFile, Status, Updates};

/// The line under a module's name. Its description is in the sheet: it
/// would fit in some rows and not others.
fn row_note(module: &Module, state: ModuleState, file: Option<&ModuleFile>, l10n: L10n) -> String {
    match (state, file) {
        (ModuleState::Available, Some(file)) => l10n.fmt(
            "downloads-row-from-file",
            &[("size", file_size(file.part.file.size, l10n).into()), ("device", crate::platform::device_name().into())],
        ),
        (ModuleState::Installed, _) => {
            l10n.fmt("downloads-row-installed", &[("size", file_size(module.unpacked, l10n).into())])
        }
        (ModuleState::Available, None) => {
            l10n.fmt("downloads-row-available", &[("size", file_size(module.download, l10n).into())])
        }
        (ModuleState::UpdateFirst, _) => {
            l10n.fmt("downloads-row-update-first", &[("size", file_size(module.download, l10n).into())])
        }
    }
}

/// A module's short name, else its description, else its id.
fn module_name(module: &Module) -> &str {
    [&module.name, &module.description].into_iter().find(|s| !s.is_empty()).unwrap_or(&module.id)
}

pub struct DownloadsScreen {
    top: TopBar,
    store: Store,
    l10n: L10n,
    updates: Arc<Updates>,
    waker: Waker,
    screen: Rect,
    content: Rect,
    status: Status,
    /// Link row at the top that opens Get dictionaries.
    dict_row: Rect,
    dict_press: Press,
    rows: Vec<(Module, ModuleState)>,
    /// Per row: the part file on the device that installs it without Wi-Fi.
    files: Vec<Option<Arc<ModuleFile>>>,
    /// The rows come from the installed release's kept manifest, so a newer
    /// file offer doesn't hold them back.
    kept_rows: bool,
    /// Install or Remove, one per row (not drawn for `ModuleState::UpdateFirst`).
    buttons: Vec<Button>,
    row_h: i32,
    /// "Update Verso first" above the list, while an update is out.
    behind: Rect,
    list: Rect,
    pager: Pager,
    note: Rect,
    sheet: Option<ModuleSheet>,
}

impl DownloadsScreen {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker) -> Self {
        let l10n = store.l10n();
        let updates = store.updates();
        let mut top = TopBar::new(l10n.t("downloads-title"), true);
        top.place(screen, t);
        let content = screen.split_top(t.top_bar).1.inset(t.margin);
        updates.scan_files(&waker);
        // Every time: the list may predate this release (a state.json from
        // an older build has none) or the newest one. Not while a file
        // offer waits (or a kept manifest supplies the rows) and Wi-Fi is
        // off: that would turn it on (Automatic mode) and block installing
        // from the file.
        let wifi_on = store.wifi().status().state == Some(crate::platform::wifi::State::On);
        let file_offer = updates.status().file.as_ref().is_some_and(|f| f.offer().is_some());
        if should_check(wifi_on, file_offer, updates.has_kept_rows()) {
            updates.check_now(&waker);
        }
        let mut this = Self {
            top,
            store,
            l10n,
            status: updates.status(),
            updates,
            waker,
            screen,
            content,
            dict_row: Rect::default(),
            dict_press: Press::default(),
            rows: Vec::new(),
            files: Vec::new(),
            kept_rows: false,
            buttons: Vec::new(),
            row_h: t.row2,
            behind: Rect::default(),
            list: Rect::default(),
            pager: Pager::new(1),
            note: Rect::default(),
            sheet: None,
        };
        this.reload(t);
        this
    }

    /// Reads the status and the module list again and lays the rows out.
    fn reload(&mut self, t: &Theme) {
        self.status = self.updates.status();
        self.rows = self.updates.modules();
        self.kept_rows = self.updates.has_kept_rows();
        let l10n = self.l10n;
        self.files = self
            .rows
            .iter()
            .map(
                |(module, state)| {
                    if *state == ModuleState::Available { self.updates.module_file(module) } else { None }
                },
            )
            .collect();
        self.buttons = self
            .rows
            .iter()
            .map(|(_, state)| match state {
                ModuleState::Installed => Button::new(l10n.t("downloads-remove"), ButtonKind::Secondary),
                _ => Button::new(l10n.t("downloads-install"), ButtonKind::Secondary),
            })
            .collect();
        self.layout(t);
    }

    fn layout(&mut self, t: &Theme) {
        let c = self.content;
        self.dict_row = Rect { h: self.row_h, ..c };
        let after_dict = self.dict_row.bottom();
        self.behind = if self.update_first().is_some() {
            Rect::new(c.x, after_dict + t.mm(3.0), c.w, t.mm(20.0))
        } else {
            Rect::new(c.x, after_dict, c.w, 0)
        };
        self.note = Rect::new(c.x, c.bottom() - t.mm(14.0), c.w, t.mm(14.0));
        self.pager.place(Rect::new(c.x, self.note.y - t.mm(12.0), c.w, t.mm(11.0)), t);
        let top = self.behind.bottom() + if self.behind.h > 0 { t.mm(2.0) } else { 0 };
        self.list = Rect::new(c.x, top, c.w, (self.pager.rect().y - top).max(0));
        let page = self.pager.page;
        self.pager.set(page, self.rows.len().div_ceil(self.per_page()).max(1));
        self.place_buttons(t);
    }

    /// The update that comes first: its release, not the installed one,
    /// supplies the rows.
    fn update_first(&self) -> Option<&Offer> {
        self.status.update().filter(|_| !self.kept_rows).map(|(offer, _)| offer)
    }

    fn per_page(&self) -> usize {
        (self.list.h / self.row_h).max(1) as usize
    }

    fn visible(&self) -> std::ops::Range<usize> {
        let per = self.per_page();
        let start = (self.pager.page * per).min(self.rows.len());
        start..(start + per).min(self.rows.len())
    }

    fn row_rect(&self, row: usize) -> Rect {
        let k = (row - self.visible().start) as i32;
        Rect::new(self.list.x, self.list.y + k * self.row_h, self.list.w, self.row_h)
    }

    fn place_buttons(&mut self, t: &Theme) {
        let (w, h) = (t.mm(26.0), t.button_h.min(self.row_h - t.mm(3.0)));
        for row in self.visible() {
            let r = self.row_rect(row);
            self.buttons[row].place(Rect::new(r.right() - w, r.y + (r.h - h) / 2, w, h), t);
        }
    }

    /// The line at the bottom: the check, or what Install and Remove do.
    fn note_text(&self, l10n: L10n) -> String {
        if self.status.checking {
            return l10n.t("downloads-checking").into_owned();
        }
        if let Some(problem) = &self.status.problem {
            return check_error_plain(problem, l10n);
        }
        if let Some(error) = &self.status.state.error {
            return format::check_failure(CheckFailure::parse(error), l10n);
        }
        l10n.t("downloads-note").into_owned()
    }

    fn draw_dict_row(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let r = self.dict_row;
        let (fg, fg2) = if self.dict_press.is_down() {
            cx.fill(r, INK_FILL);
            cx.hint(r, RefreshMode::Fast);
            (PAPER, PAPER)
        } else {
            (INK, INK2)
        };
        let icon = Rect::new(r.right() - t.icon_small + t.mm(0.6), r.y, t.icon_small, r.h);
        cx.icon(Icon::ChevronRight, icon, t.icon_small, fg2);
        let text = Rect { w: (r.w - t.icon_small - t.mm(2.0)).max(0), ..r };
        let (top, bottom) = text.split_top(r.h / 2 + t.mm(0.4));
        cx.line(&cx.l10n.t("lookup-get-dictionaries"), t.body.gray(fg), top.moved(0, t.mm(1.2)), HAlign::Left);
        cx.line(
            &cx.l10n.t("lookup-get-dictionaries-sub"),
            t.small.gray(fg2),
            bottom.moved(0, -t.mm(1.0)),
            HAlign::Left,
        );
        cx.hline(r.bottom() - t.hairline / 2 - 1, r.x, r.right(), t.hairline, LINE);
    }

    fn draw_rows(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        for row in self.visible() {
            let (module, state) = &self.rows[row];
            let r = self.row_rect(row);
            let text = Rect { w: self.buttons[row].rect().x - r.x - t.mm(3.0), ..r };
            let (top, bottom) = text.split_top(r.h / 2 + t.mm(0.4));
            cx.line(module_name(module), t.body.gray(INK), top.moved(0, t.mm(1.2)), HAlign::Left);
            cx.line(
                &row_note(module, *state, self.files[row].as_deref(), cx.l10n),
                t.small.gray(INK2),
                bottom.moved(0, -t.mm(1.0)),
                HAlign::Left,
            );
            if *state != ModuleState::UpdateFirst {
                self.buttons[row].draw(cx);
            }
            cx.hline(r.bottom() - t.hairline / 2 - 1, r.x, r.right(), t.hairline, LINE);
        }
    }

    /// "No downloads yet", in the middle of the list area.
    fn draw_empty(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l = self.list;
        let y = l.y + l.h / 3;
        cx.line(&cx.l10n.t("downloads-empty-title"), t.title, Rect::new(l.x, y, l.w, t.mm(10.0)), HAlign::Center);
        let line = cx.l10n.t("downloads-empty-note");
        cx.paragraph(&line, t.small.gray(INK2), Rect::new(l.x, y + t.mm(12.0), l.w, t.mm(14.0)), HAlign::Center);
    }
}

impl Screen for DownloadsScreen {
    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        self.draw_dict_row(cx);
        if let Some(offer) = self.update_first() {
            let (title, note) = self.behind.split_top(t.mm(7.0));
            cx.line(&cx.l10n.t("downloads-update-first"), t.button, title, HAlign::Left);
            let text = cx.l10n.fmt("downloads-update-first-note", &[("version", offer.version.to_string().into())]);
            let h = cx.text.measure(&text, t.small, Some(note.w as f32)).1.ceil() as i32;
            cx.paragraph(&text, t.small.gray(INK2), Rect { h: h.min(note.h), ..note }, HAlign::Left);
        }
        if self.rows.is_empty() {
            self.draw_empty(cx);
        } else {
            self.draw_rows(cx);
        }
        self.pager.draw(cx);
        cx.paragraph(&self.note_text(cx.l10n), t.small.gray(INK2), self.note, HAlign::Left);
        if let Some(sheet) = &self.sheet {
            sheet.draw(cx);
        }
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.sheet.is_none() && self.pager.on_key(key).is_some() {
            self.place_buttons(cx.theme);
            cx.redraw();
        }
        Action::None
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }

    /// The update screen closed (cancelled or failed): the list may differ.
    fn on_return(&mut self, cx: &mut EventCx) {
        // A file the job found changed or damaged may be gone or replaced.
        self.updates.scan_files(&self.waker);
        self.reload(cx.theme);
        cx.redraw();
    }

    /// A check finished.
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.updates.revision() != self.status.revision {
            self.reload(cx.theme);
            cx.redraw();
        }
    }

    /// Scripted screenshots wait for the check.
    fn busy(&self) -> bool {
        self.status.checking
    }
}

impl DownloadsScreen {
    /// What shows pressed: the back arrow, the Get dictionaries row, the
    /// pager's arrows, the row buttons and the open sheet.
    #[allow(clippy::type_complexity)]
    fn visual_state(&self) -> (bool, bool, (usize, usize, bool, bool, bool), Vec<bool>, Option<[bool; 3]>) {
        (
            self.top.is_pressed(),
            self.dict_press.is_down(),
            self.pager.visual_state(),
            self.buttons.iter().map(|b| b.is_pressed()).collect(),
            self.sheet.as_ref().map(|s| s.visual_state()),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if let Some(sheet) = &mut self.sheet {
            match sheet.on_gesture(&g) {
                Some(true) => {
                    let job = sheet.job();
                    self.sheet = None;
                    let (updates, waker) = (self.updates.clone(), self.waker.clone());
                    return Action::Push(Box::new(UpdateScreen::new(cx.theme, self.screen, updates, waker, job, cx)));
                }
                Some(false) => self.sheet = None,
                None => {}
            }
            return Action::None;
        }
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if self.dict_press.on_gesture(&g, self.dict_row) == Some(PressEvent::Tap) {
            return Action::Push(Box::new(GetDictionaries::new(
                cx.theme,
                self.screen,
                self.store.clone(),
                self.waker.clone(),
            )));
        }
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.contains(from)
            && self.pager.on_swipe(dir).is_some()
        {
            self.place_buttons(cx.theme);
            return Action::None;
        }
        if let Some(PagerEvent::Changed(_)) = self.pager.on_gesture(&g) {
            self.place_buttons(cx.theme);
            return Action::None;
        }
        let tapped = self
            .visible()
            .find(|&row| self.rows[row].1 != ModuleState::UpdateFirst && self.buttons[row].on_gesture(&g));
        if let Some(row) = tapped {
            let (module, state) = &self.rows[row];
            self.sheet = Some(ModuleSheet::new(
                cx.theme,
                self.screen,
                module.clone(),
                *state == ModuleState::Installed,
                self.files[row].clone(),
                cx.l10n,
            ));
        }
        Action::None
    }
}

/// Install or Remove, confirmed: the module, its sizes, what happens next
/// and, for fonts, that books lay out again.
pub struct ModuleSheet {
    sheet: Sheet,
    module: Module,
    remove: bool,
    /// Install from this part file, not a download.
    file: Option<Arc<ModuleFile>>,
    message: String,
    text: Rect,
    /// Why the button is off: Verso wasn't started by a launcher that installs.
    blocked: Option<Cow<'static, str>>,
    blocked_rect: Rect,
    cancel: Button,
    confirm: Button,
}

impl ModuleSheet {
    pub fn new(
        t: &Theme,
        screen: Rect,
        module: Module,
        remove: bool,
        file: Option<Arc<ModuleFile>>,
        l10n: L10n,
    ) -> Self {
        let name = module_name(&module).to_owned();
        // The description, unless it is the title already.
        let about = if module.name.is_empty() || module.description.is_empty() {
            String::new()
        } else {
            format!("{}. ", module.description.trim_end_matches('.'))
        };
        let (title, mut message) = if remove {
            (
                l10n.fmt("module-remove-title", &[("name", name.into())]),
                l10n.fmt("module-remove-message", &[("size", file_size(module.unpacked, l10n).into())]),
            )
        } else if let Some(file) = &file {
            (
                name,
                l10n.fmt(
                    "module-install-from-file-message",
                    &[
                        ("about", about.into()),
                        ("size", file_size(file.part.file.size, l10n).into()),
                        ("unpacked", file_size(module.unpacked, l10n).into()),
                        ("device", crate::platform::device_name().into()),
                    ],
                ),
            )
        } else {
            (
                name,
                l10n.fmt(
                    "module-install-message",
                    &[
                        ("about", about.into()),
                        ("download", file_size(module.download, l10n).into()),
                        ("unpacked", file_size(module.unpacked, l10n).into()),
                    ],
                ),
            )
        };
        if module.has_fonts() {
            message.push(' ');
            message.push_str(&l10n.t("module-fonts-reopen-note"));
        }
        let blocked = (!update::can_install())
            .then(|| l10n.t(if remove { "module-blocked-remove" } else { "module-blocked-install" }));
        let sheet = sheet(title, t.mm(62.0), screen, t);
        let c = sheet.content(t);
        let buttons_y = c.bottom() - t.margin - t.button_h;
        let w = (c.w - t.mm(3.0)) / 2;
        let mut cancel = Button::new(l10n.t("common-cancel"), ButtonKind::Secondary);
        cancel.place(Rect::new(c.x, buttons_y, w, t.button_h), t);
        let mut confirm =
            Button::new(l10n.t(if remove { "downloads-remove" } else { "downloads-install" }), ButtonKind::Primary);
        confirm.place(Rect::new(c.right() - w, buttons_y, w, t.button_h), t);
        confirm.enabled = blocked.is_none();
        let blocked_rect = Rect::new(c.x, buttons_y - t.mm(9.0), c.w, t.mm(7.0));
        let bottom = if blocked.is_some() { blocked_rect.y } else { buttons_y } - t.mm(3.0);
        let text = Rect { h: bottom - c.y, ..c };
        Self { sheet, module, remove, file, message, text, blocked, blocked_rect, cancel, confirm }
    }

    pub fn draw(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.sheet.draw(cx);
        let h = cx.text.measure(&self.message, t.body, Some(self.text.w as f32)).1.ceil() as i32;
        cx.paragraph(&self.message, t.body, Rect { h: h.min(self.text.h), ..self.text }, HAlign::Left);
        if let Some(why) = &self.blocked {
            cx.paragraph(why, t.small.gray(INK2), self.blocked_rect, HAlign::Left);
        }
        self.cancel.draw(cx);
        self.confirm.draw(cx);
    }

    /// What confirming starts.
    pub fn job(&self) -> Job {
        let id = self.module.id.clone();
        match (&self.file, self.remove) {
            (_, true) => Job::RemoveModule(id),
            (Some(file), false) => Job::InstallModuleFromFile(file.clone()),
            (None, false) => Job::InstallModule(id),
        }
    }

    /// What shows pressed: the close, Cancel and confirm buttons.
    pub fn visual_state(&self) -> [bool; 3] {
        [self.sheet.is_pressed(), self.cancel.is_pressed(), self.confirm.is_pressed()]
    }

    /// Some(true) to go ahead, Some(false) to close.
    pub fn on_gesture(&mut self, g: &Gesture) -> Option<bool> {
        if self.sheet.on_gesture(g) || self.cancel.on_gesture(g) {
            return Some(false);
        }
        self.confirm.on_gesture(g).then_some(true)
    }
}

/// A font pack and the part file that would install it, for the sheets' tests.
#[cfg(test)]
fn sample_module_file() -> (Module, Arc<ModuleFile>) {
    let module = Module {
        id: "fonts-serif".into(),
        name: "Serif fonts".into(),
        description: "Charis, Source Serif 4 and EB Garamond".into(),
        download: 4_200_000,
        unpacked: 9_800_000,
        min_app: None,
        hash: String::new(),
        install: "verso/fonts/serif".into(),
    };
    let file = Arc::new(ModuleFile {
        manifest: Arc::new(
            verso_update::Manifest::parse(include_bytes!("../../../verso-update/testdata/latest.json")).unwrap(),
        ),
        part: verso_update::files::Part {
            id: module.id.clone(),
            file: verso_update::files::FileInfo {
                folder: "top".into(),
                path: "fonts-serif-0.6.1.tar.gz".into(),
                size: 4_200_000,
                mtime: 0,
            },
        },
    });
    (module, file)
}

/// The install sheet for a font pack and the remove sheet, for
/// `screens/fit_tests.rs`. Outside the launcher (as in tests) both carry
/// the line saying why the button is off, their tallest form.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::{Parts, text_h};
    let (module, file) = sample_module_file();
    [
        ("ModuleSheet install", false, None),
        ("ModuleSheet install from a file", false, Some(file)),
        ("ModuleSheet remove", true, None),
    ]
    .into_iter()
    .map(|(name, remove, file)| {
        let s = ModuleSheet::new(t, screen, module.clone(), remove, file.clone(), l10n);
        let title = s.sheet.title_rect(t).unwrap_or_default();
        let mut parts = Parts::new(name, s.sheet.rect(), [s.cancel.rect(), s.confirm.rect()])
            .title(title, text.width(&s.sheet.title, t.heading).ceil() as i32)
            .body(s.text, text_h(text, &s.message, t.body, s.text.w));
        if let Some(why) = &s.blocked {
            parts = parts.body(s.blocked_rect, text_h(text, why, t.small, s.blocked_rect.w));
        }
        parts
    })
    .collect()
}

/// Whether opening Downloads asks for a check: always with Wi-Fi on, and
/// with it off only when no file offer or kept manifest can supply the rows.
fn should_check(wifi_on: bool, file_offer: bool, kept_rows: bool) -> bool {
    wifi_on || !(file_offer || kept_rows)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::platform::Waker;

    #[test]
    fn get_dictionaries_row_opens_get_dictionaries() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, rect) = (Theme::for_dpi(300), Rect::new(0, 0, 1072, 1448));
        let mut screen = DownloadsScreen::new(&t, rect, store, Waker::new(|| {}));
        let (mut toast, mut forced, mut needs_redraw) = (None, Vec::new(), false);
        let mut cx = EventCx {
            theme: &t,
            screen: rect,
            now: Instant::now(),
            battery: None,
            dark: false,
            l10n: L10n::default(),
            toast: &mut toast,
            forced: &mut forced,
            needs_redraw: &mut needs_redraw,
            swipe: &mut None,
        };
        let p = screen.dict_row.center();
        assert!(matches!(screen.on_gesture(Gesture::Down(p), &mut cx), Action::None));
        match screen.on_gesture(Gesture::Tap(p), &mut cx) {
            Action::Push(next) => assert_eq!(next.name(), "Get dictionaries"),
            _ => panic!("tapping the Get dictionaries row should push GetDictionaries"),
        }
    }

    #[test]
    fn install_starts_the_file_job_for_a_row_with_a_file_and_the_online_one_otherwise() {
        let (t, rect, l10n) = (Theme::for_dpi(300), Rect::new(0, 0, 1072, 1448), L10n::default());
        let (module, file) = sample_module_file();
        let sheet = |file| ModuleSheet::new(&t, rect, module.clone(), false, file, l10n).job();
        assert!(matches!(sheet(Some(file.clone())), Job::InstallModuleFromFile(f) if Arc::ptr_eq(&f, &file)));
        assert_eq!(sheet(None), Job::InstallModule("fonts-serif".into()));
        assert_eq!(
            ModuleSheet::new(&t, rect, module.clone(), true, Some(file), l10n).job(),
            Job::RemoveModule("fonts-serif".into())
        );
    }

    #[test]
    fn opening_offline_checks_only_without_a_file_offer_or_kept_manifest() {
        assert!(should_check(true, true, true));
        assert!(!should_check(false, false, true));
        assert!(!should_check(false, true, false));
        assert!(should_check(false, false, false));
    }
}
