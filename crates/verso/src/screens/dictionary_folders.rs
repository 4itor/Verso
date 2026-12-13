//! Settings → Dictionary folders: where Verso looks for StarDict
//! dictionaries. Verso's own folder and Downloads (where Get dictionaries
//! installs) are always searched; other folders can be added (through the
//! folder picker) and removed. Saves are immediate, and the
//! screen always shows what is on disk.
use std::path::{Path, PathBuf};

use crate::dictionary::worker::Worker;
use crate::dictionary::{Dictionary, Source, SourceStatus};
use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::library::collections::normalize;
use crate::platform::Waker;
use crate::screens::books::Details;
use crate::screens::folders::{FolderPicker, FolderTarget, display_folder};
use crate::screens::{Action, EventCx, Screen};
use crate::store::{
    MAX_DICTIONARY_FOLDERS, Store, find_dictionary_folder, koreader_dictionary_folder, with_dictionary_folder,
    without_dictionary_folder,
};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK_FILL, INK2, LINE, PAPER, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{Button, ButtonKind, IconButton, Pager, PagerEvent, TopBar};

/// The rows always shown, before the configured folders.
const VERSO: usize = 0;
const DOWNLOADS: usize = 1;
const FIXED: usize = 2;

/// A short name for a configured folder: **KOReader** for its standard
/// folder (`preset`), otherwise the folder's own name (rows show the path
/// below it).
fn folder_label(folder: &Path, preset: Option<&Path>, l10n: L10n) -> String {
    if preset == Some(folder) {
        "KOReader".into()
    } else {
        folder.file_name().map_or_else(|| display_folder(folder, l10n), |n| n.to_string_lossy().into_owned())
    }
}

/// Same folder by spelling, or by real directory when both exist.
fn same_folder(a: &Path, b: &Path) -> bool {
    normalize(a) == normalize(b)
        || std::fs::canonicalize(a).is_ok_and(|a| std::fs::canonicalize(b).is_ok_and(|b| a == b))
}

/// Adds a dictionary folder from the picker. Starts from the list the screen
/// shows and rereads the file before saving.
struct DictionaryTarget {
    store: Store,
    folders: Vec<PathBuf>,
    preset: Option<PathBuf>,
}
impl DictionaryTarget {
    /// Why `folder` can't be added, if it can't.
    fn refusal(&self, folder: &Path, l10n: L10n) -> Option<String> {
        if same_folder(folder, &self.store.dictionary_dir()) {
            return Some(l10n.t("dict-folder-verso-always").into_owned());
        }
        if let Some(i) = find_dictionary_folder(&self.folders, folder) {
            let name = folder_label(&self.folders[i], self.preset.as_deref(), l10n);
            return Some(l10n.fmt("dict-folder-already", &[("name", name.into())]));
        }
        (self.folders.len() >= MAX_DICTIONARY_FOLDERS)
            .then(|| l10n.fmt("dict-folder-max", &[("max", MAX_DICTIONARY_FOLDERS.into())]))
    }
}
impl FolderTarget for DictionaryTarget {
    fn check(&self, folder: &Path, l10n: L10n) -> (bool, String) {
        match self.refusal(folder, l10n) {
            Some(why) => (false, why),
            None => (true, l10n.t("dict-folder-search-note").into_owned()),
        }
    }
    fn add(&mut self, folder: &Path, l10n: L10n) -> Result<String, String> {
        // Build on what is on disk, not on what the picker opened with.
        self.folders = self.store.dictionary_folders().folders;
        if let Some(why) = self.refusal(folder, l10n) {
            return Err(why);
        }
        let Ok(folders) = with_dictionary_folder(&self.folders, folder) else {
            return Err(l10n.t("dict-folder-already-simple").into_owned());
        };
        match self.store.save_dictionary_folders(&folders) {
            Ok(()) => {
                self.folders = folders;
                let name = folder_label(folder, self.preset.as_deref(), l10n);
                Ok(l10n.fmt("folder-added", &[("name", name.into())]))
            }
            Err(e) => {
                log::error!("saving dictionary folders: {e:#}");
                Err(l10n.t("dict-folder-save-error").into_owned())
            }
        }
    }
}

pub struct DictionaryFolders {
    top: TopBar,
    store: Store,
    screen: Rect,
    content: Rect,
    worker: Worker,
    l10n: L10n,
    request: u64,
    pending: bool,
    /// External folders as saved on disk.
    folders: Vec<PathBuf>,
    config_error: Option<String>,
    /// `Store::dictionary_folder_saves` when `folders` was read.
    saves_seen: u64,
    /// The folder offered as **Add KOReader folder** when it isn't configured.
    preset: Option<PathBuf>,
    /// From the last catalog, until the next one arrives.
    sources: Vec<Source>,
    dictionaries: Vec<Dictionary>,
    // Row 0 is Verso's folder; row i + 1 is `folders[i]`.
    removes: Vec<IconButton>,
    press: Press,
    pressed: Option<usize>,
    row_h: i32,
    list: Rect,
    pager: Pager,
    note: Rect,
    add: Button,
    add_preset: Button,
    rescan: Button,
    details: Option<Details>,
}

impl DictionaryFolders {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker, l10n: L10n) -> Self {
        let mut top = TopBar::new(l10n.t("dict-folders-title"), true);
        top.place(screen, t);
        let content = screen.split_top(t.top_bar).1.inset(t.margin);
        let worker = Worker::new(store.clone(), waker);
        let mut this = Self {
            top,
            store,
            screen,
            content,
            worker,
            l10n,
            request: 0,
            pending: false,
            folders: Vec::new(),
            config_error: None,
            saves_seen: 0,
            preset: koreader_dictionary_folder(),
            sources: Vec::new(),
            dictionaries: Vec::new(),
            removes: Vec::new(),
            press: Press::default(),
            pressed: None,
            row_h: t.row2,
            list: Rect::default(),
            pager: Pager::new(1),
            note: Rect::default(),
            add: Button::new(l10n.t("folder-picker-title"), ButtonKind::Primary).with_icon(Icon::Folder),
            add_preset: Button::new(l10n.t("dict-folders-add-koreader"), ButtonKind::Secondary),
            rescan: Button::new(l10n.t("dict-folders-rescan"), ButtonKind::Secondary),
            details: None,
        };
        this.reload(t);
        // Lists dictionaries without a book or a lookup.
        this.request = this.worker.catalog(false);
        this.pending = true;
        this
    }

    /// Rereads the folder list from disk and lays out the rows.
    fn reload(&mut self, t: &Theme) {
        self.saves_seen = Store::dictionary_folder_saves();
        let config = self.store.dictionary_folders();
        self.folders = config.folders;
        self.config_error = config.error;
        self.removes = self
            .folders
            .iter()
            .map(|_| {
                let mut b = IconButton::new(Icon::Close);
                b.size = Some(t.icon_small);
                b
            })
            .collect();
        self.layout(t);
    }

    fn preset_offered(&self) -> bool {
        self.preset.as_ref().is_some_and(|p| find_dictionary_folder(&self.folders, p).is_none())
            && self.folders.len() < MAX_DICTIONARY_FOLDERS
    }

    fn layout(&mut self, t: &Theme) {
        let c = self.content;
        let gap = t.mm(3.0);
        let buttons = c.bottom() - t.button_h;
        let half = (c.w - gap) / 2;
        self.add.place(Rect::new(c.x, buttons, half, t.button_h), t);
        self.rescan.place(Rect::new(c.right() - half, buttons, half, t.button_h), t);
        let mut above = buttons;
        if self.preset_offered() {
            above -= gap + t.button_h;
            self.add_preset.place(Rect::new(c.x, above, c.w, t.button_h), t);
        }
        let note_h = if self.config_error.is_some() { t.mm(24.0) } else { t.mm(14.0) };
        self.note = Rect::new(c.x, above - gap - note_h, c.w, note_h);
        self.pager.place(Rect::new(c.x, self.note.y - t.mm(12.0), c.w, t.mm(11.0)), t);
        self.list = Rect::new(c.x, c.y, c.w, self.pager.rect().y - c.y);
        let per = self.per_page();
        let page = self.pager.page;
        self.pager.set(page, self.rows().div_ceil(per));
        self.place_removes(t);
    }

    fn rows(&self) -> usize {
        self.folders.len() + FIXED
    }

    /// The configured folder a row shows; None for the fixed rows.
    fn folder(&self, row: usize) -> Option<usize> {
        row.checked_sub(FIXED)
    }

    fn per_page(&self) -> usize {
        (self.list.h / self.row_h).max(1) as usize
    }

    fn visible(&self) -> std::ops::Range<usize> {
        let per = self.per_page();
        let start = (self.pager.page * per).min(self.rows());
        start..(start + per).min(self.rows())
    }

    fn row_rect(&self, row: usize) -> Rect {
        let k = (row - self.visible().start) as i32;
        Rect::new(self.list.x, self.list.y + k * self.row_h, self.list.w, self.row_h)
    }

    fn place_removes(&mut self, t: &Theme) {
        for row in self.visible().filter(|&r| r >= FIXED) {
            let r = self.row_rect(row);
            self.removes[row - FIXED].place(Rect::new(r.right() - t.target + t.mm(2.0), r.y, t.target, r.h));
        }
    }

    /// The configured path of a row.
    fn path(&self, row: usize) -> PathBuf {
        match self.folder(row) {
            Some(i) => self.folders[i].clone(),
            None if row == VERSO => self.store.dictionary_dir(),
            None => self.store.dictionary_downloads_dir(),
        }
    }

    fn label(&self, row: usize) -> String {
        match self.folder(row) {
            Some(i) => folder_label(&self.folders[i], self.preset.as_deref(), self.l10n),
            None if row == VERSO => "Verso".into(),
            None => self.l10n.t("dict-folders-downloads").into_owned(),
        }
    }

    /// The catalog's source for a row, once a catalog for this list arrived.
    fn source(&self, row: usize) -> Option<(usize, &Source)> {
        let Some(i) = self.folder(row) else {
            return self.sources.iter().enumerate().find(|(_, s)| if row == VERSO { s.native } else { s.downloads });
        };
        let folder = normalize(&self.folders[i]);
        self.sources.iter().enumerate().find(|(_, s)| !s.native && !s.downloads && normalize(&s.root) == folder)
    }

    /// Dictionaries in a row's folder, also those an overlapping folder found.
    fn found(&self, row: usize) -> Vec<&Dictionary> {
        let Some((index, source)) = self.source(row) else { return Vec::new() };
        self.dictionaries
            .iter()
            .filter(|d| {
                if d.source == index || d.path.starts_with(&source.root) {
                    return true;
                }
                let Some(real_root) = &source.real_root else { return false };
                if d.path.starts_with(real_root) {
                    return true;
                }
                // Native dictionaries can retain a symlinked configured path
                // even though the covered source was compared by real path.
                self.sources.get(d.source).is_some_and(|origin| {
                    origin.real_root.as_ref().is_some_and(|origin_real| {
                        d.path
                            .strip_prefix(&origin.root)
                            .is_ok_and(|relative| origin_real.join(relative).starts_with(real_root))
                    })
                })
            })
            .collect()
    }

    /// One line under the label: the state, then the path of added folders.
    fn status(&self, row: usize) -> String {
        match self.folder(row) {
            Some(i) => format!("{} · {}", self.state(row), display_folder(&self.folders[i], self.l10n)),
            None => self.state(row),
        }
    }

    /// Availability and the number of dictionaries.
    fn state(&self, row: usize) -> String {
        let l10n = self.l10n;
        let status = match self.source(row) {
            None => l10n.t("drawer-checking").into_owned(),
            Some((_, source)) => {
                let count = match self.found(row).len() {
                    0 => l10n.t("dict-folders-zero").into_owned(),
                    n => l10n.count("dict-folders-count", n),
                };
                match &source.status {
                    SourceStatus::Available => count,
                    SourceStatus::Absent if source.native || source.downloads => {
                        l10n.t("dict-folders-zero").into_owned()
                    }
                    SourceStatus::Absent if self.preset.as_deref() == Some(source.root.as_path()) => {
                        l10n.t("dict-folders-not-installed").into_owned()
                    }
                    SourceStatus::Absent => l10n.t("dict-folders-not-found").into_owned(),
                    SourceStatus::Unreadable(_) => l10n.fmt("dict-folders-unreadable", &[("count", count.into())]),
                    SourceStatus::LimitReached => l10n.fmt("dict-folders-limit", &[("count", count.into())]),
                }
            }
        };
        if self.folder(row).is_none() {
            l10n.fmt("dict-folders-always-included", &[("status", status.into())])
        } else {
            status
        }
    }

    /// The full path, status and dictionaries, for the details sheet.
    fn details_text(&self, row: usize) -> String {
        let l10n = self.l10n;
        let mut text = format!("{}\n\n{}", self.path(row).display(), self.state(row));
        match self.source(row).map(|(_, s)| &s.status) {
            Some(SourceStatus::Unreadable(e)) => text += &format!("\n\n{e}"),
            Some(SourceStatus::LimitReached) => {
                text += "\n\n";
                text += &l10n.t("dict-folders-limit-detail");
            }
            _ => {}
        }
        if row == VERSO {
            text += "\n\n";
            text += &l10n.t("dict-folders-verso-detail");
        } else if row == DOWNLOADS {
            text += "\n\n";
            text += &l10n.t("dict-folders-downloads-detail");
        }
        let found = self.found(row);
        if !found.is_empty() {
            text += "\n\n";
            text += &l10n.t("dict-folders-list-heading");
            for d in found {
                text += &format!(
                    "\n• {} ({})",
                    crate::gfx::isolate_bidi(&d.name),
                    crate::gfx::isolate_bidi(&d.relative.display().to_string())
                );
            }
        }
        text
    }

    fn note_text(&self) -> String {
        match &self.config_error {
            Some(e) => self.l10n.fmt("dict-folders-config-error", &[("error", e.as_str().into())]),
            None => self.l10n.t("dict-folders-note").into_owned(),
        }
    }

    /// Saves `folders`, then shows what is on disk and refreshes the catalog.
    fn save(&mut self, folders: Vec<PathBuf>, done: String, cx: &mut EventCx) {
        match self.store.save_dictionary_folders(&folders) {
            Ok(()) => cx.toast(done, None),
            Err(e) => {
                log::error!("saving dictionary folders: {e:#}");
                cx.toast(cx.l10n.t("dict-folder-save-error"), None);
            }
        }
        self.changed(cx.theme);
    }

    /// The folder list may have changed on disk: reread it and, if it did,
    /// rediscover with the new configuration.
    fn changed(&mut self, t: &Theme) {
        let before = (self.folders.clone(), self.config_error.clone());
        self.reload(t);
        if (self.folders.clone(), self.config_error.clone()) != before {
            self.request = self.worker.catalog(true);
            self.pending = true;
        }
    }

    fn remove(&mut self, index: usize, cx: &mut EventCx) {
        let folder = self.folders[index].clone();
        let folders = without_dictionary_folder(&self.folders, &folder);
        let name = folder_label(&folder, self.preset.as_deref(), cx.l10n);
        self.save(folders, cx.l10n.fmt("dict-folder-removed", &[("name", name.into())]), cx);
    }

    fn restore_preset(&mut self, cx: &mut EventCx) {
        let Some(preset) = self.preset.clone() else { return };
        if let Ok(folders) = with_dictionary_folder(&self.folders, &preset) {
            self.save(folders, cx.l10n.fmt("folder-added", &[("name", "KOReader".into())]), cx);
        }
    }

    fn picker(&self, t: &Theme) -> FolderPicker {
        FolderPicker::with_target(t, self.screen, self.target(), self.l10n)
    }

    fn target(&self) -> Box<dyn FolderTarget> {
        Box::new(DictionaryTarget {
            store: self.store.clone(),
            folders: self.folders.clone(),
            preset: self.preset.clone(),
        })
    }

    fn rescan(&mut self) {
        self.request = self.worker.catalog(true);
        self.pending = true;
    }

    fn receive(&mut self) -> bool {
        let Some(reply) = self.worker.receive() else { return false };
        if reply.id != self.request {
            return false;
        }
        self.pending = false;
        self.sources = reply.sources;
        self.dictionaries = reply.dictionaries;
        true
    }
}

impl Screen for DictionaryFolders {
    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        for row in self.visible() {
            let r = self.row_rect(row);
            let pressed = self.pressed == Some(row) && self.press.is_down();
            let (fg, fg2) = if pressed { (PAPER, PAPER) } else { (INK, INK2) };
            if pressed {
                cx.fill(r, INK_FILL);
            }
            let text = Rect { w: r.w - t.target, ..r };
            let (top, bottom) = text.split_top(r.h / 2 + t.mm(0.4));
            cx.line(&self.label(row), t.body.gray(fg), top.moved(0, t.mm(1.2)), HAlign::Left);
            cx.line(&self.status(row), t.small.gray(fg2), bottom.moved(0, -t.mm(1.0)), HAlign::Left);
            if let Some(i) = self.folder(row)
                && !pressed
            {
                self.removes[i].draw(cx);
            }
            cx.hline(r.bottom() - t.hairline / 2 - 1, r.x, r.right(), t.hairline, LINE);
        }
        self.pager.draw(cx);
        cx.paragraph(&self.note_text(), t.small.gray(INK2), self.note, HAlign::Left);
        if self.preset_offered() {
            self.add_preset.draw(cx);
        }
        self.add.draw(cx);
        self.rescan.enabled = !self.pending;
        self.rescan.draw(cx);
        if let Some(details) = &mut self.details {
            details.draw(cx);
        }
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if let Some(details) = &mut self.details {
            details.on_key(key, cx);
        } else if self.pager.on_key(key).is_some() {
            self.place_removes(cx.theme);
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

    fn busy(&self) -> bool {
        self.pending
    }

    /// The picker closed (it may have saved) or the catalog arrived.
    fn on_background(&mut self, cx: &mut EventCx) {
        if Store::dictionary_folder_saves() != self.saves_seen {
            self.changed(cx.theme);
            cx.redraw();
        }
        if self.receive() {
            cx.redraw();
        }
    }
}

impl DictionaryFolders {
    /// What shows pressed: the details sheet, the back arrow, the pager,
    /// each row's remove button, the held row and the footer buttons.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        Option<(bool, (usize, usize, bool, bool, bool), bool)>,
        bool,
        (usize, usize, bool, bool, bool),
        Vec<bool>,
        (Option<usize>, bool),
        bool,
        bool,
        bool,
    ) {
        (
            self.details.as_ref().map(|d| d.visual_state()),
            self.top.is_pressed(),
            self.pager.visual_state(),
            self.removes.iter().map(|b| b.is_pressed()).collect(),
            (self.pressed, self.press.is_down()),
            self.add_preset.is_pressed(),
            self.add.is_pressed(),
            self.rescan.is_pressed(),
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if let Some(details) = &mut self.details {
            if details.on_gesture(&g, cx) {
                self.details = None;
            }
            return Action::None;
        }
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.contains(from)
            && self.pager.on_swipe(dir).is_some()
        {
            self.place_removes(cx.theme);
            return Action::None;
        }
        if let Some(PagerEvent::Changed(_)) = self.pager.on_gesture(&g) {
            self.place_removes(cx.theme);
            return Action::None;
        }
        if let Some(i) = self.visible().filter_map(|r| r.checked_sub(FIXED)).find(|&i| self.removes[i].on_gesture(&g)) {
            self.remove(i, cx);
            return Action::None;
        }
        // Rows open their details; the remove button's area belongs to it.
        if let Gesture::Down(p) = g {
            self.pressed = self.visible().find(|&row| {
                let r = self.row_rect(row);
                r.contains(p) && self.folder(row).is_none_or(|i| !self.removes[i].rect().contains(p))
            });
        }
        if let Some(row) = self.pressed {
            let event = self.press.on_gesture(&g, self.row_rect(row));
            if !self.press.is_down() {
                self.pressed = None;
            }
            if let Some(PressEvent::Tap) = event {
                let text = self.details_text(row);
                self.details = Some(Details::from_text(cx.theme, self.screen, &self.label(row), text));
            }
            return Action::None;
        }
        if self.preset_offered() && self.add_preset.on_gesture(&g) {
            self.restore_preset(cx);
            return Action::None;
        }
        if self.add.on_gesture(&g) {
            return Action::Push(Box::new(self.picker(cx.theme)));
        }
        if !self.pending && self.rescan.on_gesture(&g) {
            self.rescan();
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    /// KOReader's folder on a Kindle, as the preset.
    const KOREADER: &str = "/mnt/us/koreader/data/dict";

    struct Fixture {
        root: PathBuf,
        store: Store,
        theme: Theme,
        screen: Rect,
    }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "verso-dictionary-folders-screen-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&root).unwrap();
            let root = std::fs::canonicalize(root).unwrap();
            let store = Store::at(root.join("data"));
            Self { root, store, theme: Theme::for_dpi(300), screen: Rect::new(0, 0, 1272, 1696) }
        }
        fn screen(&self) -> DictionaryFolders {
            let mut s = DictionaryFolders::new(
                &self.theme,
                self.screen,
                self.store.clone(),
                Waker::new(|| {}),
                L10n::default(),
            );
            s.preset = Some(PathBuf::from(KOREADER));
            s.layout(&self.theme);
            s
        }
        fn on_disk(&self) -> Vec<PathBuf> {
            self.store.dictionary_folders().folders
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
    fn with_cx<R>(theme: &Theme, f: impl FnOnce(&mut EventCx) -> R) -> (R, Option<String>) {
        let mut toast = None;
        let mut cx = EventCx {
            theme,
            screen: Rect::new(0, 0, 1272, 1696),
            now: Instant::now(),
            toast: &mut toast,
            forced: &mut Vec::new(),
            needs_redraw: &mut false,
            swipe: &mut None,
            battery: None,
            dark: false,
            l10n: L10n::default(),
        };
        let result = f(&mut cx);
        (result, toast.map(|t| t.text))
    }
    fn wait(s: &mut DictionaryFolders) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !s.receive() || s.pending {
            assert!(Instant::now() < deadline, "no catalog");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn verso_row_is_fixed_and_folders_are_added_removed_and_listed() {
        let f = Fixture::new();
        f.store.save_dictionary_folders(&[]).unwrap();
        let parent = f.root.join("dicts");
        let child = parent.join("en");
        std::fs::create_dir_all(&child).unwrap();
        let mut s = f.screen();
        assert_eq!(s.rows(), 2);
        assert_eq!((s.label(0).as_str(), s.label(1).as_str()), ("Verso", "Downloads"));
        assert!(s.removes.is_empty(), "no Remove action on Verso's folder or Downloads");
        wait(&mut s);
        assert_eq!(s.status(0), "Always included · No dictionaries");
        assert_eq!(s.status(1), "Always included · No dictionaries");
        assert!(s.details_text(1).contains(&f.store.dictionary_downloads_dir().display().to_string()));
        assert!(s.details_text(0).contains(&f.store.dictionary_dir().display().to_string()), "full path");

        // Add through the picker's target, then the screen notices on return.
        let mut target = s.target();
        let l10n = L10n::default();
        assert!(target.check(&parent, l10n).0);
        assert!(target.add(&parent, l10n).is_ok());
        assert_eq!(f.on_disk(), vec![parent.clone()]);
        let mut target = s.target();
        assert!(target.add(&child, l10n).is_ok());
        with_cx(&f.theme, |cx| s.on_background(cx));
        assert_eq!(s.folders, vec![parent.clone(), child.clone()]);
        // A fast catalog reply can clear `pending` within that same
        // on_background call, so the flag may already be down. Either the
        // refresh is still running (the new row is unchecked) or its reply
        // has arrived; both prove the change triggered a refresh.
        if s.pending {
            assert!(s.state(3).starts_with("Checking"), "a refresh in flight leaves the new folder unchecked");
            wait(&mut s);
        }
        assert!(s.status(2).starts_with("No dictionaries · "));
        assert_eq!(s.label(3), "en");
        assert_eq!(s.details_text(3).lines().next(), Some(child.display().to_string().as_str()), "full path");

        // Removing the parent keeps the explicitly added child.
        let (_, toast) = with_cx(&f.theme, |cx| s.remove(0, cx));
        assert!(toast.unwrap().starts_with("Removed"));
        assert_eq!(f.on_disk(), vec![child.clone()]);
        assert_eq!(s.folders, vec![child]);
    }

    #[test]
    fn duplicates_point_to_the_existing_row_and_cancel_changes_nothing() {
        let f = Fixture::new();
        let real = f.root.join("real");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, f.root.join("alias")).unwrap();
        f.store.save_dictionary_folders(std::slice::from_ref(&real)).unwrap();
        let s = f.screen();
        let l10n = L10n::default();
        let mut target = s.target();
        for same in [real.clone(), f.root.join("real/./"), f.root.join("alias")] {
            let (ok, note) = target.check(&same, l10n);
            assert!(!ok && note.contains("Already in your dictionary folders"), "{note}");
            assert!(target.add(&same, l10n).is_err());
        }
        let (ok, note) = target.check(&f.store.dictionary_dir(), l10n);
        assert!(!ok && note.contains("always included"), "{note}");
        assert_eq!(f.on_disk(), vec![real.clone()]);

        // Cancel: the picker closes without saving.
        let mut picker = FolderPicker::at(&f.theme, f.screen, s.target(), f.root.clone(), f.root.clone(), l10n);
        let t = &f.theme;
        let back = crate::geom::Point::new(t.margin + t.target / 2 - t.mm(2.0), t.top_bar / 2);
        let (action, _) = with_cx(&f.theme, |cx| {
            picker.on_gesture(Gesture::Down(back), cx);
            picker.on_gesture(Gesture::Tap(back), cx)
        });
        assert!(matches!(action, Action::Pop));
        assert_eq!(f.on_disk(), vec![real]);
    }

    #[test]
    fn symlinked_child_covered_by_parent_reports_its_dictionaries() {
        let f = Fixture::new();
        let real = f.root.join("real");
        let child = real.join("child");
        std::fs::create_dir_all(&child).unwrap();
        let ifo = child.join("words.ifo");
        std::fs::write(&ifo, "StarDict's dict ifo file\nversion=3.0.0\nbookname=Words\nwordcount=1\nidxfilesize=13\nsametypesequence=m\n").unwrap();
        let mut idx = b"word\0".to_vec();
        idx.extend_from_slice(&0u32.to_be_bytes());
        idx.extend_from_slice(&4u32.to_be_bytes());
        std::fs::write(child.join("words.idx"), idx).unwrap();
        std::fs::write(child.join("words.dict"), b"text").unwrap();
        let sibling = real.join("sibling");
        std::fs::create_dir_all(&sibling).unwrap();
        for name in ["words.ifo", "words.idx", "words.dict"] {
            std::fs::copy(child.join(name), sibling.join(name)).unwrap();
        }
        std::os::unix::fs::symlink(&real, f.root.join("alias")).unwrap();
        let alias_child = f.root.join("alias/child");
        f.store.save_dictionary_folders(&[real, alias_child]).unwrap();
        let mut s = f.screen();
        wait(&mut s);
        assert_eq!(s.sources[3].status, SourceStatus::Available);
        assert_eq!(s.found(2).len(), 2);
        assert_eq!(s.found(3).len(), 1);
        assert!(s.state(3).starts_with("1 dictionary"));
        assert!(s.details_text(3).contains("Words"));
    }

    #[test]
    fn koreader_preset_is_offered_until_configured_even_when_absent() {
        let f = Fixture::new();
        f.store.save_dictionary_folders(&[]).unwrap();
        let mut s = f.screen();
        assert!(s.preset_offered());
        let (_, toast) = with_cx(&f.theme, |cx| s.restore_preset(cx));
        assert_eq!(toast.as_deref(), Some("Added KOReader"));
        assert_eq!(f.on_disk(), vec![PathBuf::from(KOREADER)]);
        assert!(!s.preset_offered());
        assert_eq!(s.label(2), "KOReader");
        wait(&mut s);
        if !Path::new(KOREADER).exists() {
            assert!(s.status(2).starts_with("Not installed · "));
        }
        with_cx(&f.theme, |cx| s.remove(0, cx));
        assert!(f.on_disk().is_empty(), "removed KOReader stays removed");
        assert!(s.preset_offered());
    }

    #[test]
    fn failed_saves_report_and_keep_what_is_on_disk() {
        let f = Fixture::new();
        let kept = f.root.join("kept");
        f.store.save_dictionary_folders(std::slice::from_ref(&kept)).unwrap();
        let mut s = f.screen();
        // A directory where the temporary file goes makes every save fail.
        std::fs::create_dir_all(f.root.join("data/dictionary-folders.json.tmp")).unwrap();
        let (_, toast) = with_cx(&f.theme, |cx| s.remove(0, cx));
        assert_eq!(toast.as_deref(), Some("Couldn’t save dictionary folders"));
        assert_eq!(s.folders, vec![kept.clone()], "still shows what is on disk");
        assert_eq!(f.on_disk(), vec![kept.clone()]);
        let (_, toast) = with_cx(&f.theme, |cx| s.restore_preset(cx));
        assert_eq!(toast.as_deref(), Some("Couldn’t save dictionary folders"));
        assert_eq!(s.folders, vec![kept.clone()]);
        let other = f.root.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let mut target = s.target();
        assert_eq!(target.add(&other, L10n::default()), Err("Couldn’t save dictionary folders".into()));
        assert_eq!(f.on_disk(), vec![kept]);
    }

    #[test]
    fn a_damaged_file_is_shown_and_only_replaced_by_an_add() {
        let f = Fixture::new();
        std::fs::create_dir_all(f.root.join("data")).unwrap();
        std::fs::write(f.root.join("data/dictionary-folders.json"), "{broken").unwrap();
        let s = f.screen();
        assert!(s.folders.is_empty());
        assert!(s.note_text().contains("couldn’t be read"));
        assert_eq!(std::fs::read_to_string(f.root.join("data/dictionary-folders.json")).unwrap(), "{broken");
    }
}
