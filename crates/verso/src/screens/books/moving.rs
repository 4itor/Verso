//! Frozen cut selection and an ordered paste, suspended only for name clashes.
use std::borrow::Cow;
use std::path::Path;

use super::*;
use crate::i18n::L10n;
use crate::ui::widgets::Toggle;
use files::{ClashChoice, MoveItem, MoveOutcome};

pub(super) struct Carry {
    items: Vec<MoveItem>,
    paste: Option<Paste>,
}
struct Paste {
    destination: PathBuf,
    next: usize,
    moved: usize,
    skipped: usize,
    choice: Option<ClashChoice>,
    changes: Vec<PathChange>,
    /// Moves `persist_paste` already handed to the library worker, with their
    /// revisions: `finish_paste` applies them to this view.
    sent: Vec<(u64, PathChange)>,
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PasteEnd {
    Done,
    /// The clash sheet was closed: the remaining items stay where they are.
    Cancelled,
    Failed(String),
}
pub(super) struct ClashSheet {
    sheet: Sheet,
    message: String,
    text: Rect,
    all: Toggle,
    all_label: Rect,
    skip: Button,
    keep: Button,
}
impl ClashSheet {
    fn new(t: &Theme, screen: Rect, item: &MoveItem, destination: &Path, l10n: L10n) -> Self {
        let sheet = Sheet::open(l10n.t("library-clash-title"), t.mm(65.0), screen, t);
        let c = sheet.content(t);
        let text = Rect::new(c.x, c.y, c.w, t.mm(17.0));
        let message = match item {
            MoveItem::Book(path) => l10n.fmt("library-clash-book", &[("name", collections::name(path).into())]),
            // A plain file can take a folder's name too.
            MoveItem::Folder(path) if path.file_name().is_some_and(|n| !destination.join(n).is_dir()) => {
                l10n.fmt("library-clash-file", &[("name", collections::name(path).into())])
            }
            MoveItem::Folder(path) => l10n.fmt("library-clash-folder", &[("name", collections::name(path).into())]),
        };
        let all_label = Rect::new(c.x, text.bottom() + t.mm(2.0), c.w - t.mm(15.0), t.target);
        let mut all = Toggle::new(false);
        all.place(c.right(), all_label.center().y, t);
        let y = all_label.bottom() + t.mm(4.0);
        let w = (c.w - t.mm(3.0)) / 2;
        let mut skip = Button::new(l10n.t("library-clash-skip"), ButtonKind::Secondary);
        skip.place(Rect::new(c.x, y, w, t.button_h), t);
        let mut keep = Button::new(l10n.t("library-clash-keep-both"), ButtonKind::Primary);
        keep.place(Rect::new(c.right() - w, y, w, t.button_h), t);
        Self { sheet, message, text, all, all_label, skip, keep }
    }
    pub(super) fn draw(&self, cx: &mut DrawCx) {
        self.sheet.draw(cx);
        cx.paragraph(&self.message, cx.theme.body, self.text, HAlign::Left);
        cx.line(&cx.l10n.t("library-clash-apply-all"), cx.theme.body, self.all_label, HAlign::Left);
        self.all.draw(cx);
        self.skip.draw(cx);
        self.keep.draw(cx);
    }
    pub(super) fn visual_state(&self) -> [bool; 4] {
        [self.sheet.is_pressed(), self.all.on, self.skip.is_pressed(), self.keep.is_pressed()]
    }
    pub(super) fn on_gesture(&mut self, g: &Gesture) -> Option<Option<(ClashChoice, bool)>> {
        if self.sheet.on_gesture(g) {
            return Some(None);
        }
        self.all.on_gesture(g);
        if self.skip.on_gesture(g) {
            return Some(Some((ClashChoice::Skip, self.all.on)));
        }
        if self.keep.on_gesture(g) {
            return Some(Some((ClashChoice::KeepBoth, self.all.on)));
        }
        None
    }
}
impl Books {
    /// Saves the moves a paste waiting on a clash has done so far (they're
    /// renamed on disk already) before sleep, quit or a relayout, which may
    /// never return to it. The paste goes on; emptied source folders wait for
    /// `finish_paste` or the next scan.
    pub(super) fn persist_paste(&mut self) {
        if let Some(paste) = self.carry.as_mut().and_then(|c| c.paste.as_mut())
            && !paste.changes.is_empty()
        {
            let sent = self.library.change_paths(std::mem::take(&mut paste.changes));
            paste.sent.extend(sent);
        }
    }
    pub(super) fn carrying(&self) -> bool {
        self.carry.is_some()
    }
    pub(super) fn start_move(&mut self, targets: Vec<Target>, cx: &mut EventCx) {
        if targets.is_empty() || targets.iter().any(|t| matches!(t, Target::Folder(p) if self.folder_protected(p))) {
            return;
        }
        let items: Vec<_> = targets
            .iter()
            .filter_map(|target| match target {
                Target::Book(id) => self.book(id).map(|b| MoveItem::Book(b.path.clone())),
                Target::Folder(p) => Some(MoveItem::Folder(p.clone())),
            })
            .collect();
        if items.len() != targets.len() {
            cx.toast(cx.l10n.t("library-selection-changed"), None);
            return;
        }
        // Snapshot paths before switching away from search.
        self.start_selection(targets[0].clone(), cx);
        let Some(selection) = &mut self.selection else { return };
        selection.items = targets.into_iter().collect();
        selection.carrying = true;
        self.carry = Some(Carry { items, paste: None });
        if let Some(search) = self.search.take() {
            self.search_cache = search.cache;
        }
        self.search_action.icon = Icon::Search;
        self.home_active = false;
        self.prepare_browsing();
        // A paste goes into a folder: from Search over a view of groups, Folders.
        self.navigation.browse = crate::library::groups::Browse::Folders;
        self.navigation.folder = self.collections.restore_for(self.navigation.folder.as_deref(), &self.roots);
        self.pager.page = self.navigation.page();
        self.refresh(cx.theme);
        self.save_navigation();
        cx.refresh(self.screen, RefreshMode::Clean);
    }
    pub(super) fn paste_reason(&self) -> Option<Cow<'static, str>> {
        self.paste_reason_with(self.l10n)
    }
    pub(super) fn paste_reason_with(&self, l10n: L10n) -> Option<Cow<'static, str>> {
        let carry = self.carry.as_ref()?;
        let Some(dest) = &self.navigation.folder else {
            return Some(l10n.t("library-paste-choose-dest"));
        };
        if carry.items.iter().any(|item| item.path().parent() == Some(dest.as_path())) {
            return Some(l10n.t("library-paste-choose-other"));
        }
        if carry.items.iter().any(|item| matches!(item, MoveItem::Folder(p) if dest.starts_with(p))) {
            return Some(l10n.t("library-paste-inside-moving"));
        }
        None
    }
    pub(super) fn start_paste(&mut self, cx: &mut EventCx) {
        if !self.carrying() || self.paste_reason().is_some() {
            return;
        }
        // Prevent a scan between a rename and its index edit, including while
        // the user is deciding a clash. Publications stay pending until done.
        self.library.pause(true);
        self.carry.as_mut().unwrap().paste = Some(Paste {
            destination: self.navigation.folder.clone().unwrap(),
            next: 0,
            moved: 0,
            skipped: 0,
            choice: None,
            changes: Vec::new(),
            sent: Vec::new(),
        });
        self.continue_paste(None, cx);
    }
    pub(super) fn continue_paste(&mut self, answer: Option<(ClashChoice, bool)>, cx: &mut EventCx) {
        let Some(carry) = &mut self.carry else { return };
        let Some(paste) = &mut carry.paste else { return };
        if let Some((choice, true)) = answer {
            paste.choice = Some(choice);
        }
        let mut once = answer.map(|(choice, _)| choice);
        while let Some(item) = carry.items.get(paste.next) {
            match item.move_to(&paste.destination, once.take().or(paste.choice)) {
                Ok(MoveOutcome::Clash) => {
                    self.overlay =
                        Some(Overlay::Clash(ClashSheet::new(cx.theme, self.screen, item, &paste.destination, cx.l10n)));
                    return;
                }
                Ok(MoveOutcome::Skipped) => paste.skipped += 1,
                Ok(MoveOutcome::Moved(to)) => {
                    paste.changes.push(PathChange::Move(item.path().to_owned(), to));
                    paste.moved += 1;
                }
                Err(e) => {
                    let error = format!("{}: {e:#}", item.path().display());
                    self.finish_paste(PasteEnd::Failed(error), cx);
                    return;
                }
            }
            paste.next += 1;
        }
        self.finish_paste(PasteEnd::Done, cx);
    }
    /// A paste is underway, possibly waiting on a clash answer.
    pub(super) fn pasting(&self) -> bool {
        self.carry.as_ref().is_some_and(|c| c.paste.is_some())
    }
    /// The only way a paste ends: it saves the finished moves and resumes the
    /// library worker paused by `start_paste`.
    pub(super) fn finish_paste(&mut self, end: PasteEnd, cx: &mut EventCx) {
        self.overlay = None;
        let Some(carry) = self.carry.take() else { return };
        let Some(mut paste) = carry.paste else { return };
        self.selection = None;
        // Recheck source parents once the entire batch has finished.
        let parents: std::collections::BTreeSet<_> = carry.items.iter().filter_map(|i| i.path().parent()).collect();
        paste
            .changes
            .extend(parents.into_iter().filter(|p| files::is_empty(p)).map(|p| PathChange::AddEmpty(p.to_owned())));
        let mut changes = std::mem::take(&mut paste.sent);
        if !paste.changes.is_empty() {
            changes.extend(self.library.change_paths(std::mem::take(&mut paste.changes)));
        }
        if !changes.is_empty() {
            self.apply_changes(changes, cx);
        }
        self.library.pause(false);
        cx.refresh(self.screen, RefreshMode::Clean);
        let total = carry.items.len();
        if let PasteEnd::Failed(error) = end {
            // Also reconcile the very rare case where a sidecar error and its
            // rollback both failed. The error names the surviving book path.
            self.library.rescan();
            let header = cx.l10n.fmt(
                "library-move-failed-header",
                &[("moved", paste.moved.into()), ("total", total.into()), ("skipped", paste.skipped.into())],
            );
            let report = format!("{header}\n\n{error}");
            let toast_msg =
                cx.l10n.fmt("library-move-partial-toast", &[("moved", paste.moved.into()), ("total", total.into())]);
            let title = cx.l10n.t("library-move-incomplete-title");
            cx.toast(toast_msg, None);
            self.overlay = Some(Overlay::Details(Details::from_text(cx.theme, self.screen, &title, report)));
        } else if end == PasteEnd::Cancelled {
            let msg = cx.l10n.fmt(
                "library-move-cancelled",
                &[("moved", paste.moved.into()), ("total", total.into()), ("skipped", paste.skipped.into())],
            );
            cx.toast(msg, None);
        } else {
            let items = counted(paste.moved, CountNoun::Item, cx.l10n);
            let msg = cx.l10n.fmt("library-moved-items", &[("items", items.into()), ("skipped", paste.skipped.into())]);
            cx.toast(msg, None);
        }
    }
}

/// The clash sheet with a long name, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    let book = MoveItem::Book("/books/A rather long book title, with its subtitle too.epub".into());
    let clash = ClashSheet::new(t, screen, &book, Path::new("/books/Destination"), l10n);
    let needed = crate::ui::fit::text_h(text, &clash.message, t.body, clash.text.w);
    vec![
        crate::ui::fit::Parts::new(
            "ClashSheet",
            clash.sheet.rect(),
            [clash.all_label, clash.skip.rect(), clash.keep.rect()],
        )
        .body(clash.text, needed),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::tests::{tap, with_cx};
    use super::*;
    use crate::library::selection_tests::book;

    fn fixture(label: &str) -> anyhow::Result<(Books, Store, PathBuf, Theme, Rect)> {
        let root = std::env::temp_dir().join(format!(
            "verso-move-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let library = root.join("Library");
        for folder in ["Source/Tree/Child", "Destination", "Other"] {
            std::fs::create_dir_all(library.join(folder))?;
        }
        let store = Store::at(root.join("state"));
        let mut settings = store.settings();
        settings.library_folders = Some(vec![library.clone()]);
        store.save_settings(&settings)?;
        let mut entries = Vec::new();
        for (i, name) in
            ["Source/A.epub", "Source/B.epub", "Source/C.epub", "Source/Tree/Nested.epub"].into_iter().enumerate()
        {
            let mut b = book(i);
            b.path = library.join(name);
            std::fs::copy(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"), &b.path)?;
            // The real stamp keeps the library worker's startup scan from
            // reading the copies as changed books and giving them new IDs,
            // which would orphan book 0's saved position.
            b.stamp = crate::library::worker::stamp(&std::fs::metadata(&b.path)?)?;
            entries.push(b);
        }
        std::fs::create_dir(library.join("Source/A.sdr"))?;
        std::fs::write(library.join("Source/A.sdr/metadata.epub.lua"), b"original metadata")?;
        store.save_library(&LibraryIndex {
            books: entries,
            empty_folders: vec![library.join("Destination"), library.join("Other"), library.join("Source/Tree/Child")],
            ..Default::default()
        })?;
        store.save_book(
            "0",
            &BookState {
                position: crate::document::Position("exact-anchor".into()),
                progress: 3700,
                last_opened: 1,
                ..Default::default()
            },
        )?;
        store.rebuild_home_summary(&store.library())?;
        let t = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
        books.home_active = false;
        books.navigation.folder = Some(library.join("Source"));
        books.refresh(&t);
        Ok((books, store, root, t, screen))
    }
    #[test]
    fn carrying_freezes_selection_but_allows_navigation_and_new_folder() -> anyhow::Result<()> {
        let (mut b, _, root, t, screen) = fixture("carrying")?;
        let library = root.join("Library");
        b.scanning = false;
        with_cx(&t, screen, |cx| {
            b.start_selection(Target::Book("0".into()), cx);
            assert!(!b.show_new_folder(), "New folder hides during multi-select");
            let p = b.selection.as_ref().unwrap().move_items.rect().center();
            tap(&mut b, p, cx);
            assert!(b.carrying());
            assert!(b.show_new_folder(), "New folder stays visible while carrying");
            assert_eq!(b.paste_reason().as_deref(), Some("Choose a different folder"));
            assert_eq!(b.library_subtitle(), "Choose a different folder");
            // Even while scanning, paste_reason() takes precedence in the folder subtitle slot.
            b.scanning = true;
            assert_eq!(b.library_subtitle(), "Choose a different folder");
            b.scanning = false;
            // Home icon position cannot leave Library while carrying.
            let home_pt = b.home_action.rect().center();
            tap(&mut b, home_pt, cx);
            assert!(!b.is_home() && b.carrying());
            let frozen = b.selection.as_ref().unwrap().items.clone();
            let book_cell = b.grid.cells().into_iter().find(|(i, _)| b.grid_book(*i).is_some()).unwrap().1.center();
            tap(&mut b, book_cell, cx);
            assert!(b.reader.is_none());
            assert_eq!(b.selection.as_ref().unwrap().items, frozen);
            let back = b.back.rect().center();
            tap(&mut b, back, cx);
            assert_eq!(b.navigation.folder, Some(library.clone()));
            assert_eq!(b.selection.as_ref().unwrap().items, frozen);
            assert!(b.show_new_folder());
            let create = b.new_folder.rect().center();
            tap(&mut b, create, cx);
            b.on_text_input(&TextInput::Insert("New destination".into()), cx);
            b.on_text_input(&TextInput::Submit, cx);
            assert!(library.join("New destination").is_dir());
            assert!(b.carrying());
            // Multi-root top level (`folder == None`) hides New folder and requires choosing a destination folder.
            b.navigation.folder = None;
            assert!(!b.show_new_folder());
            assert_eq!(b.paste_reason().as_deref(), Some("Choose a destination folder"));
            assert_eq!(b.library_subtitle(), "Choose a destination folder");
            b.navigate(Some(library.join("New destination")), cx);
            assert!(b.paste_reason().is_none());
            assert_eq!(b.library_subtitle(), "Empty", "valid destination restores folder counts");
            assert!(b.show_new_folder());
            let cancel = b.selection.as_ref().unwrap().cancel.rect().center();
            tap(&mut b, cancel, cx);
            assert!(!b.carrying() && b.selection.is_none());
            assert!(library.join("Source/A.epub").exists());
            b.navigate(Some(library.join("Source")), cx);
            b.start_move(vec![Target::Folder(library.join("Source/Tree"))], cx);
            b.navigate(Some(library.join("Source/Tree/Child")), cx);
            assert_eq!(b.paste_reason().as_deref(), Some("Cannot paste inside a moving folder"));
            assert_eq!(b.library_subtitle(), "Cannot paste inside a moving folder");
            b.start_paste(cx);
            assert!(library.join("Source/Tree").is_dir());
            b.end_selection(cx);
            b.toggle_search(cx);
            b.on_text_input(&TextInput::Submit, cx);
            let all = b.search.as_ref().unwrap().all.rect().center();
            tap(&mut b, all, cx);
            assert_eq!(b.search_action.icon, Icon::Close);
            b.start_move(vec![Target::Book("0".into())], cx);
            assert!(b.search.is_none() && b.carrying());
            assert_eq!(b.search_action.icon, Icon::Search);
            assert!(!b.is_home());
        });
        drop(b);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn clash_choices_apply_to_all_and_next_free_names() -> anyhow::Result<()> {
        for (label, first, all) in [
            ("skip-one", ClashChoice::Skip, false),
            ("skip-all", ClashChoice::Skip, true),
            ("keep-one", ClashChoice::KeepBoth, false),
            ("keep-all", ClashChoice::KeepBoth, true),
        ] {
            let (mut b, store, root, t, screen) = fixture(label)?;
            let library = root.join("Library");
            let dest = library.join("Destination");
            for name in ["A.epub", "A (2).epub", "B.epub", "C.sdr"] {
                std::fs::write(dest.join(name), b"existing")?;
            }
            with_cx(&t, screen, |cx| {
                let original = (*b.index).clone();
                b.start_move(vec![Target::Book("0".into()), Target::Book("1".into()), Target::Book("2".into())], cx);
                b.navigate(Some(dest.clone()), cx);
                b.start_paste(cx);
                assert!(b.clash().is_some());
                let sheet = b.clash().unwrap();
                if all {
                    let p = sheet.all.rect().center();
                    tap(&mut b, p, cx);
                }
                let sheet = b.clash().unwrap();
                let p =
                    if first == ClashChoice::Skip { sheet.skip.rect().center() } else { sheet.keep.rect().center() };
                tap(&mut b, p, cx);
                if all {
                    assert!(b.clash().is_none() && !b.carrying());
                } else {
                    assert!(b.clash().is_some(), "the second clash asks again");
                    let p = b.clash().unwrap().keep.rect().center();
                    tap(&mut b, p, cx);
                    assert!(b.clash().is_some(), "a sidecar-only clash also asks");
                    let p = b.clash().unwrap().skip.rect().center();
                    tap(&mut b, p, cx);
                }
                assert!(!b.carrying() && b.selection.is_none());
                assert_eq!(std::fs::read(dest.join("A.epub")).unwrap(), b"existing");
                let moved_a = first == ClashChoice::KeepBoth;
                assert_eq!(dest.join("A (3).epub").exists(), moved_a);
                assert_eq!(dest.join("A (3).sdr/metadata.epub.lua").exists(), moved_a);
                let moved_b = !all || first == ClashChoice::KeepBoth;
                assert_eq!(dest.join("B (2).epub").exists(), moved_b);
                assert_eq!(dest.join("C (2).epub").exists(), all && first == ClashChoice::KeepBoth);
                assert_eq!(store.book("0").progress, 3700);
                assert!(
                    b.index.books.iter().find(|e| e.id == "0").unwrap().path.is_file(),
                    "a rewritten book path must open as a file, without a trailing slash"
                );
                assert_eq!(store.book("0").position.0, "exact-anchor");
                assert_eq!(
                    b.index.books.iter().find(|e| e.id == "0").unwrap().path,
                    if moved_a { dest.join("A (3).epub") } else { library.join("Source/A.epub") }
                );
                // Replaying an older in-flight publication cannot undo paths.
                b.pending = Some(Snapshot { index: Arc::new(original), ..Default::default() });
                b.apply_pending(cx);
                assert_eq!(
                    b.index.books.iter().find(|e| e.id == "0").unwrap().path,
                    if moved_a { dest.join("A (3).epub") } else { library.join("Source/A.epub") }
                );
            });
            drop(b);
            let saved = store.library();
            if let Some(summary) = store.home_summary() {
                assert_eq!(summary.resume().unwrap().book.path, saved.books.iter().find(|e| e.id == "0").unwrap().path);
            }
            std::fs::remove_dir_all(root)?;
        }
        Ok(())
    }
    #[test]
    fn paste_stops_after_failure_and_keeps_finished_moves_and_progress() -> anyhow::Result<()> {
        let (mut b, store, root, t, screen) = fixture("partial")?;
        let dest = root.join("Library/Destination");
        with_cx(&t, screen, |cx| {
            b.start_move(vec![Target::Book("0".into()), Target::Book("1".into()), Target::Book("2".into())], cx);
            std::fs::remove_file(root.join("Library/Source/B.epub")).unwrap();
            b.navigate(Some(dest.clone()), cx);
            b.start_paste(cx);
            assert!(!b.carrying());
            assert!(dest.join("A.epub").is_file() && dest.join("A.sdr").is_dir());
            assert!(root.join("Library/Source/C.epub").is_file());
            assert!(b.details().unwrap().content.contains("Moved 1 of 3"));
            assert_eq!(b.index.books.iter().find(|e| e.id == "0").unwrap().path, dest.join("A.epub"));
            assert_eq!(store.book("0").progress, 3700);
            assert!(cx.forced.iter().any(|update| update.mode == RefreshMode::Clean));
        });
        drop(b);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn closing_a_clash_or_ending_the_selection_keeps_finished_moves() -> anyhow::Result<()> {
        for end_selection in [false, true] {
            let (mut b, store, root, t, screen) = fixture(if end_selection { "end-mid-paste" } else { "close-clash" })?;
            let dest = root.join("Library/Destination");
            std::fs::create_dir(dest.join("Tree"))?;
            with_cx(&t, screen, |cx| {
                let tree = root.join("Library/Source/Tree");
                b.start_move(
                    vec![Target::Book("0".into()), Target::Folder(tree.clone()), Target::Book("2".into())],
                    cx,
                );
                b.navigate(Some(dest.clone()), cx);
                b.start_paste(cx);
                let clash = b.clash().expect("the folder clashes");
                assert_eq!(clash.message, "A folder named “Tree” already exists here.");
                if end_selection {
                    b.end_selection(cx);
                } else {
                    tap(&mut b, Point::new(screen.x + 4, screen.y + 4), cx);
                }
                assert!(b.clash().is_none() && !b.carrying() && b.selection.is_none());
                assert!(b.details().is_none(), "cancelling is not reported as a failure");
                assert_eq!(cx.toast.as_ref().unwrap().text, "Moved 1 of 3 · rest left in place");
                assert!(tree.is_dir() && root.join("Library/Source/C.epub").is_file());
                assert_eq!(b.index.books.iter().find(|e| e.id == "0").unwrap().path, dest.join("A.epub"));
            });
            drop(b);
            assert_eq!(store.library().books.iter().find(|e| e.id == "0").unwrap().path, dest.join("A.epub"));
            std::fs::remove_dir_all(root)?;
        }
        Ok(())
    }
    #[test]
    fn a_plain_file_clash_and_earlier_skips_are_reported() -> anyhow::Result<()> {
        let (mut b, _store, root, t, screen) = fixture("file-clash")?;
        let dest = root.join("Library/Destination");
        std::fs::write(dest.join("B.epub"), b"existing")?;
        std::fs::write(dest.join("Tree"), b"a file, not a folder")?;
        with_cx(&t, screen, |cx| {
            let tree = root.join("Library/Source/Tree");
            b.start_move(
                vec![
                    Target::Book("0".into()),
                    Target::Book("1".into()),
                    Target::Folder(tree),
                    Target::Book("2".into()),
                ],
                cx,
            );
            b.navigate(Some(dest.clone()), cx);
            b.start_paste(cx);
            assert!(b.clash().is_some(), "B.epub clashes");
            b.continue_paste(Some((ClashChoice::Skip, false)), cx);
            assert_eq!(b.clash().expect("Tree clashes").message, "“Tree” already exists here.");
            tap(&mut b, Point::new(screen.x + 4, screen.y + 4), cx);
            assert_eq!(cx.toast.as_ref().unwrap().text, "Moved 1 of 4 · 1 skipped · rest left in place");
        });
        drop(b);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn completed_moves_are_saved_if_quitting_or_sleeping_during_a_later_clash() -> anyhow::Result<()> {
        for sleep in [false, true] {
            let (mut b, store, root, t, screen) = fixture(if sleep { "sleep-clash" } else { "quit-clash" })?;
            let dest = root.join("Library/Destination");
            std::fs::write(dest.join("B.epub"), b"existing")?;
            let saved_path = || store.library().books.iter().find(|e| e.id == "0").map(|e| e.path.clone());
            with_cx(&t, screen, |cx| {
                b.start_move(vec![Target::Book("0".into()), Target::Book("1".into())], cx);
                b.navigate(Some(dest.clone()), cx);
                b.start_paste(cx);
                assert!(b.clash().is_some() && dest.join("A.epub").exists());
                if !sleep {
                    b.on_quit().unwrap();
                    return;
                }
                b.on_sleep();
                // Saved while the clash sheet still waits.
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                while saved_path() != Some(dest.join("A.epub")) && std::time::Instant::now() < deadline {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                assert_eq!(saved_path(), Some(dest.join("A.epub")));
                // Ending the paste afterwards still shows the earlier move.
                b.continue_paste(Some((ClashChoice::Skip, false)), cx);
                assert!(!b.carrying());
                assert_eq!(b.index.books.iter().find(|e| e.id == "0").unwrap().path, dest.join("A.epub"));
            });
            drop(b);
            assert_eq!(saved_path(), Some(dest.join("A.epub")));
            if let Some(summary) = store.home_summary() {
                assert_eq!(summary.resume().unwrap().book.path, dest.join("A.epub"));
            }
            std::fs::remove_dir_all(root)?;
        }
        Ok(())
    }
}
