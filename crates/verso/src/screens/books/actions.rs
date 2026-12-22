//! Book, folder and group menus, marking finished, naming folders, and
//! deleting books and folders.
use super::selection::selection_delete_message;
use super::*;

impl Books {
    pub(super) fn open_menu(&mut self, id: String, anchor: Point, t: &Theme) {
        let state = match self.states.get(&id) {
            Some(state) => state.clone(),
            None if self.states_loaded => BookState::default(),
            None => self.store.book(&id),
        };
        let mut actions = Vec::new();
        let mut items = Vec::new();
        let mut push = |action: BookAction, icon: Icon, key: &str| {
            actions.push(action);
            items.push((Some(icon), self.l10n.t(key).into_owned()));
        };
        push(BookAction::Open, Icon::BookOpen, "library-action-open");
        push(BookAction::Details, Icon::Info, "library-action-details");
        if self.book(&id).is_some_and(|b| b.metadata.synopsis == Some(true)) {
            push(BookAction::Synopsis, Icon::List, "library-action-synopsis");
        }
        if state.finished {
            push(BookAction::MarkUnfinished, Icon::Close, "library-action-mark-unfinished");
        } else if state.did_not_finish {
            push(BookAction::MarkFinished, Icon::Check, "library-action-mark-finished");
            push(BookAction::MarkUnfinished, Icon::Close, "library-action-mark-unfinished");
        } else {
            push(BookAction::MarkFinished, Icon::Check, "library-action-mark-finished");
            if !state.position.0.is_empty() || state.last_opened > 0 {
                push(BookAction::MarkDidNotFinish, Icon::Close, "library-action-mark-dnf");
            }
        }
        // Pinning never changes a reading status: did-not-finish books can't be
        // pinned, and with Recent books off a pin would show nowhere.
        if state.pinned() {
            push(BookAction::UnpinFromHome, Icon::PinOff, "library-action-unpin");
        } else if !state.did_not_finish && self.home_recent_books {
            push(BookAction::PinToHome, Icon::Pin, "library-action-pin");
        }
        if self.is_home()
            && (state.continues()
                || (state.last_opened > 0
                    && !state.hidden_from_continue
                    && !state.did_not_finish
                    && (!state.finished || state.rereading)))
        {
            push(BookAction::RemoveFromHome, Icon::Close, "library-action-remove-home");
        }
        // Store books are read-only: no Select, Move or Delete.
        let store_book = self.book(&id).is_some_and(|b| crate::library::format::is_store_book(&b.path));
        if !self.is_home() && !store_book {
            push(BookAction::Select, Icon::SquareCheck, "library-action-select");
        }
        // Moving is about folders: not in Search's or Browse by's groups.
        if !store_book && !self.is_home() && !(self.search.is_none() && self.in_groups()) {
            push(BookAction::Move, Icon::FolderInput, "library-action-move");
        }
        if !store_book {
            push(BookAction::Delete, Icon::Trash, "library-action-delete-dots");
        }
        // Keep the top bar readable; on a short screen the menu opens beside the book.
        let area = Rect { y: self.screen.y + t.top_bar, h: self.screen.h - t.top_bar, ..self.screen };
        let menu = PopupMenu::open(items, anchor, area, t);
        self.overlay = Some(Overlay::Menu(MenuTarget::Book(id, actions), menu));
        self.home_view.continue_press = Press::default();
        self.grid.on_gesture(&Gesture::Cancel(anchor));
    }
    pub(super) fn book_menu_chosen(&mut self, id: String, action: BookAction, cx: &mut EventCx) {
        match action {
            BookAction::Open => self.open(id, cx),
            BookAction::Details => {
                // Home entries are stripped summaries; show the full record,
                // reading library.json if no index is in memory yet (rare).
                if let Some(book) = self.full_book(&id, true) {
                    self.overlay = Some(Overlay::Details(Details::new(
                        cx.theme,
                        self.screen,
                        &book,
                        &self.store.book(&id),
                        cx.l10n,
                    )));
                }
            }
            BookAction::Synopsis => self.show_synopsis(&id, cx),
            BookAction::MarkFinished => self.mark_book(&id, true, cx),
            BookAction::MarkUnfinished => self.mark_book(&id, false, cx),
            BookAction::MarkDidNotFinish => self.mark_did_not_finish(&id, cx),
            BookAction::PinToHome => self.set_pinned(&id, true, cx),
            BookAction::UnpinFromHome => self.set_pinned(&id, false, cx),
            BookAction::RemoveFromHome => self.hide_from_continue(&id, cx),
            BookAction::Select => self.start_selection(Target::Book(id), cx),
            BookAction::Move => self.start_move(vec![Target::Book(id)], cx),
            BookAction::Delete => {
                if let Some(book) = self.book(&id) {
                    let title: String = book.metadata.title.chars().take(160).collect();
                    let bidi = crate::gfx::isolate_bidi(&title);
                    let message = cx.l10n.fmt("library-delete-book-body", &[("title", bidi.as_ref().into())]);
                    self.overlay = Some(Overlay::Confirm(ConfirmDelete::new(
                        cx.theme,
                        self.screen,
                        ConfirmRequest::Item(Target::Book(id)),
                        cx.l10n.t("library-delete-book-title"),
                        message,
                        cx.l10n,
                    )));
                }
            }
        }
    }
    /// Reads the book's synopsis from its file and shows it.
    pub(super) fn show_synopsis(&mut self, id: &str, cx: &mut EventCx) {
        let Some(book) = self.book(id) else { return };
        let started = std::time::Instant::now();
        match library::read_synopsis(&book.path) {
            Ok(Some(text)) => {
                let sheet =
                    Sheet::open(cx.l10n.t("library-synopsis-title"), self.screen.h * 3 / 4, self.screen, cx.theme);
                let html = synopsis_html(&text);
                self.overlay = Some(Overlay::Synopsis(StyledSheet::new(
                    sheet,
                    self.screen,
                    &html,
                    &cx.l10n.t("library-synopsis-empty-sheet"),
                    "synopsis",
                    crate::gfx::Family::Serif,
                    cx.theme,
                    cx.l10n,
                )));
                log::debug!("synopsis read in {:?}", started.elapsed());
            }
            Ok(None) => cx.toast(cx.l10n.t("library-synopsis-empty"), None),
            Err(e) => {
                let err = format!("{e:#}");
                cx.toast(cx.l10n.fmt("library-synopsis-error", &[("error", err.as_str().into())]), None);
            }
        }
    }
    /// Whether the reading states of `ids` are all cached. A few missing
    /// records are read here; more are left to a worker warm-up, since a
    /// large folder's reads would hold the UI thread, and callers make do
    /// without them until it lands (`relabel_mark_all`).
    pub(super) fn ensure_states(&mut self, ids: &[String]) -> bool {
        if self.states_loaded {
            return true;
        }
        let mut missing: Vec<_> = ids.iter().map(String::as_str).filter(|id| !self.states.contains_key(*id)).collect();
        missing.sort_unstable();
        missing.dedup();
        if missing.len() > LISTED_STATES {
            self.request_states(missing.len());
            return false;
        }
        for id in missing {
            self.states.insert(id.to_owned(), self.store.book(id));
        }
        true
    }
    /// Whether a book is finished, from the cached states: call
    /// `ensure_states` first.
    pub(super) fn is_finished(&self, id: &str) -> bool {
        self.states.get(id).is_some_and(|state| state.finished)
    }
    /// A folder or group menu's "Mark all" action flag and item for its books
    /// `ids`. Until their states are known it offers Mark all finished.
    pub(super) fn mark_all_item(&mut self, ids: &[String], l10n: L10n) -> (bool, (Option<Icon>, String)) {
        if self.ensure_states(ids) && !ids.is_empty() && ids.iter().all(|id| self.is_finished(id)) {
            (false, (Some(Icon::Close), l10n.t("library-action-mark-all-unfinished").into_owned()))
        } else {
            (true, (Some(Icon::Check), l10n.t("library-action-mark-all-finished").into_owned()))
        }
    }
    /// Corrects an open folder or group menu's "Mark all" item once every
    /// state is loaded; true when it changed.
    pub(super) fn relabel_mark_all(&mut self) -> bool {
        if !self.states_loaded {
            return false;
        }
        let Some(Overlay::Menu(target, _)) = &self.overlay else { return false };
        let (i, ids) = match target {
            MenuTarget::Folder(path, actions) => {
                let Some(i) = actions.iter().position(|a| matches!(a, FolderAction::MarkAll(_))) else {
                    return false;
                };
                (i, self.folder_book_ids(path))
            }
            MenuTarget::Group(group, series, actions) => {
                let Some(i) = actions.iter().position(|a| matches!(a, GroupAction::MarkAll(_))) else {
                    return false;
                };
                let Some(tile) = self.tiles.iter().find(|t| &t.group == group && &t.series == series) else {
                    return false;
                };
                (i, self.tile_ids(tile))
            }
            MenuTarget::Book(..) => return false,
        };
        let (finished, item) = self.mark_all_item(&ids, self.l10n);
        let Some(Overlay::Menu(target, menu)) = &mut self.overlay else { return false };
        let changed = match target {
            MenuTarget::Folder(_, actions) => {
                let prev = std::mem::replace(&mut actions[i], FolderAction::MarkAll(finished));
                prev != FolderAction::MarkAll(finished)
            }
            MenuTarget::Group(_, _, actions) => {
                let prev = std::mem::replace(&mut actions[i], GroupAction::MarkAll(finished));
                prev != GroupAction::MarkAll(finished)
            }
            MenuTarget::Book(..) => false,
        };
        if menu.items[i] == item && !changed {
            return false;
        }
        menu.items[i] = item;
        true
    }
    pub(super) fn mark_book(&mut self, id: &str, finished: bool, cx: &mut EventCx) {
        if let Some(book) = self.book(id) {
            self.store.select_home_book(book);
        }
        let old = match self.store.book_to_edit(id) {
            Ok(old) => old,
            Err(e) => {
                toast_save_status_error(cx, &format!("{e:#}"));
                return;
            }
        };
        let mut state = old.clone();
        state.mark_finished(finished, crate::update::unix_now());
        match self.store.save_book(id, &state) {
            Ok(()) => {
                if let Some(finish) = crate::stats::store::Finish::between(id, &old, &state, crate::clock::utc_offset) {
                    self.store.record_finished(&[(finish, self.book(id).map(crate::stats::Title::of))]);
                }
                self.set_book_state(id.to_owned(), state);
                self.state_changed(cx);
                let key = if finished { "library-marked-finished" } else { "library-marked-unfinished" };
                cx.toast(cx.l10n.t(key), None);
            }
            Err(e) => toast_save_status_error(cx, &e.to_string()),
        }
    }
    /// From a book's Details: asks before resetting its reading stats.
    pub(super) fn ask_reset_stats(&mut self, id: String, cx: &mut EventCx) {
        let name = self.book(&id).map(|b| b.metadata.title.clone()).unwrap_or_default();
        let message = cx.l10n.fmt("stats-reset-book-message", &[("title", crate::gfx::isolate_bidi(&name).into())]);
        self.overlay = Some(Overlay::Confirm(ConfirmDelete::with_action(
            cx.theme,
            self.screen,
            ConfirmRequest::ResetStats(id),
            cx.l10n.t("stats-reset-book-title"),
            message,
            cx.l10n.t("stats-reset"),
            Icon::Trash,
            cx.l10n,
        )));
    }
    /// Takes in a book's stats reset once its thread is done: its state
    /// and the Reading stats card are read again.
    pub(super) fn apply_stats_reset(&mut self, cx: &mut EventCx) {
        if !crate::screens::stats::reset_ended(&mut self.stats_reset, cx) {
            return;
        }
        let id = std::mem::take(&mut self.stats_reset_book);
        self.set_book_state(id.clone(), self.store.book(&id));
        self.reload_stats_card();
        self.state_changed(cx);
        cx.redraw();
    }
    pub(super) fn mark_did_not_finish(&mut self, id: &str, cx: &mut EventCx) {
        if let Some(book) = self.book(id) {
            self.store.select_home_book(book);
        }
        let mut state = match self.store.book_to_edit(id) {
            Ok(state) => state,
            Err(e) => {
                toast_save_status_error(cx, &format!("{e:#}"));
                return;
            }
        };
        state.mark_did_not_finish(true, crate::update::unix_now());
        match self.store.save_book(id, &state) {
            Ok(()) => {
                self.set_book_state(id.to_owned(), state);
                self.state_changed(cx);
                cx.toast(cx.l10n.t("library-marked-dnf"), None);
            }
            Err(e) => toast_save_status_error(cx, &e.to_string()),
        }
    }
    /// Both counts can fall short (a partial Home before its first rebuild,
    /// states still warming up), so the cap takes the larger.
    pub(super) fn pinned_count(&self) -> usize {
        let known = self
            .index
            .books
            .iter()
            .filter(|b| b.available && self.states.get(&b.id).is_some_and(BookState::pinned))
            .count();
        known.max(self.home.pinned_count())
    }
    pub(super) fn set_pinned(&mut self, id: &str, pinned: bool, cx: &mut EventCx) {
        if let Some(book) = self.book(id) {
            self.store.select_home_book(book);
        }
        let mut state = match self.store.book_to_edit(id) {
            Ok(state) => state,
            Err(e) => {
                toast_save_status_error(cx, &format!("{e:#}"));
                return;
            }
        };
        if pinned && state.did_not_finish {
            return;
        }
        if pinned && !state.pinned() && self.pinned_count() >= library::home::MAX_PINNED {
            let msg = cx.l10n.fmt("library-pin-limit", &[("max", library::home::MAX_PINNED.into())]);
            cx.toast(msg, None);
            return;
        }
        if pinned {
            let max_pinned = self.home.books.iter().map(|e| e.status.pinned_at).max().unwrap_or(0);
            state.pinned_at = crate::update::unix_now().max(max_pinned + 1);
            state.hidden_from_continue = false;
        } else {
            state.pinned_at = 0;
        }
        match self.store.save_book(id, &state) {
            Ok(()) => {
                self.set_book_state(id.to_owned(), state);
                self.state_changed(cx);
                let key = if pinned { "library-pinned" } else { "library-unpinned" };
                cx.toast(cx.l10n.t(key), None);
            }
            Err(e) => toast_save_status_error(cx, &e.to_string()),
        }
    }
    pub(super) fn hide_from_continue(&mut self, id: &str, cx: &mut EventCx) {
        if let Some(book) = self.book(id) {
            self.store.select_home_book(book);
        }
        let mut state = match self.store.book_to_edit(id) {
            Ok(state) => state,
            Err(e) => {
                toast_save_status_error(cx, &format!("{e:#}"));
                return;
            }
        };
        state.hidden_from_continue = true;
        state.pinned_at = 0;
        match self.store.save_book(id, &state) {
            Ok(()) => {
                self.set_book_state(id.to_owned(), state);
                self.state_changed(cx);
                cx.toast(cx.l10n.t("library-removed-from-home"), None);
            }
            Err(e) => toast_save_status_error(cx, &e.to_string()),
        }
    }
    /// After the KOReader import wrote many states (and rebuilt Home and the
    /// opened order): forget every cached state and reload what's shown. A
    /// warm-up still under way would bring old states back, so it's dropped.
    pub(super) fn reload_bulk_states(&mut self, cx: &mut EventCx) {
        let saves = self.store.bulk_saves();
        if saves == self.bulk_saves_seen {
            return;
        }
        self.bulk_saves_seen = saves;
        self.states.clear();
        self.states_loaded = false;
        self.index_states_changed();
        self.warm_seq = self.warm_seq.wrapping_add(1);
        self.warm_due = true;
        self.previews.forget_order();
        self.opened_touched = true;
        // A summary the worker is about to leave predates the import: the
        // fresh one asked for follows it.
        self.reload_home();
        self.library.refresh_home();
        // An open book's return to the library reloads the rest then.
        if self.reader.is_none() && !self.apply_pending(cx) {
            self.refresh(cx.theme);
        }
    }
    /// Home and the open list follow a finished or hidden flag.
    fn state_changed(&mut self, cx: &mut EventCx) {
        self.reload_home();
        self.library.refresh_home();
        if !self.apply_pending(cx) && self.reader.is_none() && !self.overlay_open() {
            self.refresh(cx.theme);
        }
    }
    /// Ids of the available books in `folder` and its subfolders, including
    /// the store folder's books when the tree hangs it from `folder` (the
    /// folder's counts include them, but they are not beneath it on disk).
    pub(super) fn folder_book_ids(&self, folder: &std::path::Path) -> Vec<String> {
        let store_books = self.collections.store_books_under(folder, &self.index);
        self.index
            .books
            .iter()
            .filter(|b| {
                b.available
                    && (b.path.starts_with(folder) || store_books.as_ref().is_some_and(|paths| paths.contains(&b.path)))
            })
            .map(|b| b.id.clone())
            .collect()
    }
    pub(super) fn ask_mark_folder(&mut self, path: PathBuf, finished: bool, cx: &mut EventCx) {
        let ids = self.folder_book_ids(&path);
        self.ask_mark_books(folder_name(&path, self.l10n), ids, finished, true, cx);
    }
    /// Asks before marking `ids`, the books of the folder or group `name`
    /// (a folder's include its subfolders').
    pub(super) fn ask_mark_books(
        &mut self,
        name: String,
        ids: Vec<String>,
        finished: bool,
        folder: bool,
        cx: &mut EventCx,
    ) {
        // The choice follows the menu's label; without the states (the
        // worker still loading them) the count is left out.
        let title_key = match (finished, folder) {
            (true, true) => "library-mark-folder-finished-title",
            (true, false) => "library-mark-group-finished-title",
            (false, true) => "library-mark-folder-unfinished-title",
            (false, false) => "library-mark-group-unfinished-title",
        };
        let message = if self.ensure_states(&ids) {
            let count = ids.iter().filter(|id| self.is_finished(id) != finished).count();
            let key = match (finished, folder) {
                (true, true) => "library-mark-folder-finished-body",
                (true, false) => "library-mark-group-finished-body",
                (false, true) => "library-mark-folder-unfinished-body",
                (false, false) => "library-mark-group-unfinished-body",
            };
            cx.l10n.fmt(key, &[("name", name.as_str().into()), ("count", count.into())])
        } else {
            let key = match (finished, folder) {
                (true, true) => "library-mark-folder-finished-unknown-body",
                (true, false) => "library-mark-group-finished-unknown-body",
                (false, true) => "library-mark-folder-unfinished-unknown-body",
                (false, false) => "library-mark-group-unfinished-unknown-body",
            };
            cx.l10n.fmt(key, &[("name", name.as_str().into())])
        };
        let (action_key, icon) = if finished {
            ("library-mark-confirm-finished", Icon::Check)
        } else {
            ("library-mark-confirm-unfinished", Icon::Close)
        };
        self.overlay = Some(Overlay::Confirm(ConfirmDelete::with_action(
            cx.theme,
            self.screen,
            ConfirmRequest::Mark(name, ids, finished),
            cx.l10n.t(title_key),
            message,
            cx.l10n.t(action_key),
            icon,
            cx.l10n,
        )));
    }
    /// Dispatches the whole batch to the library worker. Only titles are
    /// resolved here; all directory and record I/O belongs to the worker.
    pub(super) fn mark_books(&mut self, name: &str, ids: &[String], finished: bool) {
        // A folder's subfolders and a group's books aren't all shown: name
        // them from the index for the reading statistics.
        let titles = {
            let lookup = self.batch_books(ids.len(), &self.index.books);
            ids.iter().filter_map(|id| lookup(id).map(|book| (id.clone(), crate::stats::Title::of(book)))).collect()
        };
        self.mark_seq = self.mark_seq.wrapping_add(1);
        self.pending_marks.push_back(self.mark_seq);
        self.library.mark_finished(MarkFinishedRequest {
            seq: self.mark_seq,
            name: name.to_owned(),
            ids: ids.to_vec(),
            finished,
            titles,
        });
    }
    /// Applies a finished-state worker reply on the UI thread, including the
    /// states written before a partial failure.
    pub(super) fn apply_mark_finished(&mut self, result: MarkFinishedResult, cx: &mut EventCx) {
        if self.pending_marks.front() != Some(&result.seq) {
            return;
        }
        self.pending_marks.pop_front();
        let closed = self
            .overlay
            .take_if(|o| matches!(o, Overlay::Confirm(c) if c.working && matches!(c.target, ConfirmRequest::Mark(..))))
            .is_some();
        let MarkFinishedResult { name, finished, changed, error, .. } = result;
        let count = changed.len();
        for (id, state) in changed {
            self.set_book_state(id, state);
        }
        if count > 0 {
            self.state_changed(cx);
        }
        if closed {
            cx.redraw();
        }
        let books = counted(count, CountNoun::Book, cx.l10n);
        let msg = match error {
            None => {
                let key = if finished { "library-marked-group-finished" } else { "library-marked-group-unfinished" };
                cx.l10n.fmt(key, &[("books", books.as_str().into()), ("name", name.as_str().into())])
            }
            Some(e) => {
                let err = format!("{e:#}");
                cx.l10n.fmt(
                    "library-marked-group-partial",
                    &[("error", err.as_str().into()), ("books", books.as_str().into())],
                )
            }
        };
        cx.toast(msg, None);
    }
    /// Folders that can be neither selected, moved nor deleted: the
    /// ancestors of a library root (moving one would move the root) and the
    /// read-only store books folder.
    pub(super) fn folder_protected(&self, path: &std::path::Path) -> bool {
        self.roots.iter().any(|r| r.starts_with(path)) || files::is_store_books_folder(path)
    }
    /// A new folder must land inside a library folder, or no scan would ever
    /// show it. A folder that only contains a root lies outside every one,
    /// nothing can be made in a library folder that is missing, and the store
    /// books folder is read-only.
    pub(super) fn folder_creatable(&self, path: &std::path::Path) -> bool {
        self.roots.iter().any(|r| path.starts_with(r) && !self.missing_roots.contains(r))
            && !files::is_store_books_folder(path)
    }
    pub(super) fn open_folder_menu(&mut self, path: PathBuf, anchor: Point, t: &Theme) {
        let ids = self.folder_book_ids(&path);
        let (mark_finished, mark_all) = self.mark_all_item(&ids, self.l10n);
        let actions = vec![
            FolderAction::Open,
            FolderAction::Details,
            FolderAction::Search,
            FolderAction::MarkAll(mark_finished),
            FolderAction::Select,
            FolderAction::Move,
            FolderAction::NewFolder,
            FolderAction::Rename,
            FolderAction::Delete,
        ];
        let items = vec![
            (Some(Icon::Folder), self.l10n.t("library-action-open").into_owned()),
            (Some(Icon::Info), self.l10n.t("library-action-folder-details").into_owned()),
            (Some(Icon::Search), self.l10n.t("library-action-search-folder").into_owned()),
            mark_all,
            (Some(Icon::SquareCheck), self.l10n.t("library-action-select").into_owned()),
            (Some(Icon::FolderInput), self.l10n.t("library-action-move").into_owned()),
            (Some(Icon::FolderPlus), self.l10n.t("library-action-new-folder").into_owned()),
            (Some(Icon::Pencil), self.l10n.t("library-action-rename").into_owned()),
            (Some(Icon::Trash), self.l10n.t("library-action-delete-dots").into_owned()),
        ];
        let area = Rect { y: self.screen.y + t.top_bar, h: self.screen.h - t.top_bar, ..self.screen };
        let mut menu = PopupMenu::open(items, anchor, area, t);
        let protected = self.folder_protected(&path);
        menu.set_enabled(3, !ids.is_empty());
        menu.set_enabled(4, !protected);
        menu.set_enabled(5, !protected);
        menu.set_enabled(6, self.folder_creatable(&path));
        menu.set_enabled(7, !protected);
        menu.set_enabled(8, !protected);
        self.overlay = Some(Overlay::Menu(MenuTarget::Folder(path, actions), menu));
        self.grid.on_gesture(&Gesture::Cancel(anchor));
    }
    pub(super) fn folder_menu_chosen(&mut self, path: PathBuf, action: FolderAction, cx: &mut EventCx) {
        match action {
            FolderAction::Open => self.navigate(Some(path), cx),
            FolderAction::Details => self.folder_details(&path, cx.theme),
            FolderAction::Search => {
                self.navigate(Some(path), cx);
                self.toggle_search(cx);
            }
            FolderAction::MarkAll(finished) => self.ask_mark_folder(path, finished, cx),
            FolderAction::Select => self.start_selection(Target::Folder(path), cx),
            FolderAction::Move => self.start_move(vec![Target::Folder(path)], cx),
            FolderAction::NewFolder => self.start_name(NameOperation::Create(path), cx.theme),
            FolderAction::Rename => self.start_name(NameOperation::Rename(path), cx.theme),
            FolderAction::Delete => self.ask_delete_folder(path, cx),
        }
    }
    pub(super) fn folder_details(&mut self, path: &std::path::Path, t: &Theme) {
        let count = self.collections.folders.get(path).map_or(0, |f| f.count);
        let books = counted(count, CountNoun::Book, self.l10n);
        let books_line =
            self.l10n.fmt("library-folder-books-including-subfolders", &[("books", books.as_str().into())]);
        let name = folder_name(path, self.l10n);
        // The store folder's real path (.kobo/kepub) stays hidden: the name
        // alone identifies it.
        let body = if files::is_store_books_folder(path) {
            format!("{name}\n\n{books_line}")
        } else {
            format!("{name}\n\n{books_line}\n\n{}", path.display())
        };
        self.overlay = Some(Overlay::Details(Details::from_text(
            t,
            self.screen,
            &self.l10n.t("library-folder-details-title"),
            body,
        )));
    }
    pub(super) fn start_name(&mut self, operation: NameOperation, t: &Theme) {
        self.overlay = Some(Overlay::Name(NameSheet::new(
            t,
            self.screen,
            operation,
            &self.store.settings().keyboard_layouts,
            self.l10n,
        )));
    }
    pub(super) fn submit_name(&mut self, cx: &mut EventCx) {
        let Some(Overlay::Name(sheet)) = &self.overlay else { return };
        let operation = sheet.operation.clone();
        let name = sheet.field.value().to_owned();
        let result = match &operation {
            NameOperation::Create(parent) => {
                if !self.folder_creatable(parent) {
                    return;
                }
                files::create_folder(parent, &name)
            }
            NameOperation::Rename(path) => {
                if self.folder_protected(path) {
                    return;
                }
                files::rename_folder(path, &name)
            }
        };
        match result {
            // An unchanged name: nothing moved, so there is nothing to rescan.
            Ok(path) if matches!(&operation, NameOperation::Rename(from) if *from == path) => {
                self.overlay = None;
                cx.redraw();
            }
            Ok(path) => {
                let (changes, key) = match operation {
                    NameOperation::Create(_) => (self.library.add_empty_folder(path), "library-folder-created"),
                    NameOperation::Rename(from) => {
                        (self.library.move_paths(vec![(from, path)]), "library-folder-renamed")
                    }
                };
                self.overlay = None;
                self.apply_changes(changes, cx);
                cx.toast(cx.l10n.t(key), None);
            }
            Err(e) => {
                let Some(Overlay::Name(sheet)) = &mut self.overlay else { unreachable!() };
                sheet.error = format!("{e:#}");
                sheet.field.focused = true;
                sheet.keyboard.visible = true;
                cx.redraw();
            }
        }
    }
    /// Applies queued edits to this view. A Home delete before browsing leaves
    /// the index unloaded; `prepare_browsing` replays the edits when it loads.
    pub(super) fn apply_changes(&mut self, changes: Vec<(u64, PathChange)>, cx: &mut EventCx) {
        self.warm_seq = self.warm_seq.wrapping_add(1);
        let text_files = self.store.settings().text_files();
        // One copy-on-write for the whole batch: `make_mut` clones only
        // while the snapshot Settings took (or another holder) is still
        // alive, never once per change.
        if self.browsing_ready {
            self.books.clear_indexed();
            let index = Arc::make_mut(&mut self.index);
            for (_, change) in &changes {
                change.apply(index);
            }
        }
        for (_, change) in &changes {
            change.apply_home(&mut self.home, &self.roots, &text_files);
            if let PathChange::Move(from, to) = change {
                self.navigation.move_path(from, to);
            }
        }
        self.changes.extend(changes);
        if self.browsing_ready {
            self.rebuild_collections();
            self.navigation.folder = self.collections.restore_for(self.navigation.folder.as_deref(), &self.roots);
            self.navigation.folder_pages.retain(|p, _| self.collections.folders.contains_key(p));
            self.restore_group();
            self.home.set_library_counts(self.collections.top_level_counts(&self.roots));
            if let Some(search) = &mut self.search {
                search.cache.sync(&self.index);
            }
        }
        let old_grid = self.grid.rect();
        self.refresh(cx.theme);
        self.save_navigation();
        if self.is_home() {
            cx.refresh(self.screen, RefreshMode::Clean);
        } else {
            self.refresh_grid(cx, old_grid);
        }
    }
    pub(super) fn ask_delete_folder(&mut self, path: PathBuf, cx: &mut EventCx) {
        if self.folder_protected(&path) {
            return;
        }
        let mut confirm = ConfirmDelete::new(
            cx.theme,
            self.screen,
            ConfirmRequest::CountItem(Target::Folder(path)),
            cx.l10n.t("library-delete-folder-title"),
            String::new(),
            cx.l10n,
        );
        confirm.start_counting();
        self.overlay = Some(Overlay::Confirm(confirm));
    }
    pub(super) fn request_delete(&mut self, operation: DeleteOperation) {
        self.delete_seq = self.delete_seq.wrapping_add(1);
        self.pending_deletes.push_back(self.delete_seq);
        self.library.delete_files(DeleteRequest { seq: self.delete_seq, operation });
    }
    pub(super) fn count_delete_target(&mut self, request: ConfirmRequest, cx: &EventCx) {
        let text_files = self.store.settings().text_files();
        let operation = match request {
            ConfirmRequest::CountItem(Target::Folder(path)) => DeleteOperation::CountFolder { path, text_files },
            ConfirmRequest::CountSelection(targets) => {
                DeleteOperation::CountSelection { items: self.delete_items(&targets), text_files }
            }
            _ => unreachable!("only a new folder or selection delete counts first"),
        };
        self.count_held_until = Some(cx.now + COUNT_SETTLE);
        self.request_delete(operation);
    }
    /// Applies the worker's count and delete replies, unless a count's sheet
    /// is still being refreshed: `on_tick` then takes them.
    pub(super) fn take_deletes(&mut self, cx: &mut EventCx) {
        if self.count_held_until.is_some_and(|at| cx.now < at) {
            return;
        }
        self.count_held_until = None;
        while let Some(result) = self.library.take_delete() {
            self.apply_delete(result, cx);
        }
    }
    /// Applies one ordered worker reply. A stale or duplicate reply changes nothing.
    pub(super) fn apply_delete(&mut self, result: DeleteResult, cx: &mut EventCx) {
        if self.pending_deletes.front() != Some(&result.seq()) {
            return;
        }
        self.pending_deletes.pop_front();
        match result {
            DeleteResult::Contents { result, .. } => self.apply_delete_contents(result, cx),
            DeleteResult::Folder { path, parent_empty, deletion, .. } => {
                self.apply_folder_delete(path, parent_empty, deletion, cx)
            }
            DeleteResult::Selection { item_count, result, .. } => self.apply_selection_delete(item_count, result, cx),
        }
    }
    fn apply_delete_contents(&mut self, result: anyhow::Result<files::Contents>, cx: &mut EventCx) {
        let request = match &self.overlay {
            Some(Overlay::Confirm(confirm))
                if confirm.working
                    && matches!(confirm.target, ConfirmRequest::CountItem(_) | ConfirmRequest::CountSelection(_)) =>
            {
                confirm.target.clone()
            }
            _ => return,
        };
        let contents = match result {
            Ok(contents) => contents,
            Err(e) => {
                self.overlay = None;
                cx.redraw();
                cx.toast(format!("{e:#}"), None);
                return;
            }
        };
        let (request, message) = match request {
            ConfirmRequest::CountItem(Target::Folder(path)) => {
                let message = folder_delete_message(&folder_name(&path, cx.l10n), &contents, cx.l10n);
                (ConfirmRequest::Item(Target::Folder(path)), message)
            }
            ConfirmRequest::CountSelection(targets) => {
                let has_folders = targets.iter().any(|t| matches!(t, Target::Folder(_)));
                let message = selection_delete_message(&contents, has_folders, cx.l10n);
                (ConfirmRequest::Selection(targets), message)
            }
            _ => unreachable!("only folders and selections have their contents counted"),
        };
        let Some(Overlay::Confirm(confirm)) = &mut self.overlay else { return };
        confirm.finish_counting(request, message);
        cx.redraw();
    }
    pub(super) fn delete_target(&mut self, request: ConfirmRequest, cx: &mut EventCx) {
        let target = match request {
            ConfirmRequest::Item(target) => target,
            ConfirmRequest::Selection(targets) => {
                self.delete_selection(targets, cx);
                return;
            }
            ConfirmRequest::Mark(name, ids, finished) => {
                self.mark_books(&name, &ids, finished);
                return;
            }
            ConfirmRequest::ResetStats(id) => {
                self.overlay = None;
                if self.stats_reset.is_none() {
                    let waker = self.worker.waker();
                    self.stats_reset = crate::screens::stats::start_reset(&self.store, Some(id.clone()), &waker);
                    self.stats_reset_book = id;
                }
                return;
            }
            ConfirmRequest::CountItem(_) | ConfirmRequest::CountSelection(_) => return,
        };
        match target {
            Target::Book(id) => {
                self.overlay = None;
                self.delete(&id, cx);
            }
            Target::Folder(path) => {
                if !self.folder_protected(&path) {
                    self.request_delete(DeleteOperation::Folder(path));
                } else if self.overlay.take().is_some() {
                    cx.redraw();
                }
            }
        }
    }
    fn apply_folder_delete(&mut self, path: PathBuf, parent_empty: bool, deletion: files::Deletion, cx: &mut EventCx) {
        let closed = self
            .overlay
            .take_if(|o| {
                matches!(o, Overlay::Confirm(c) if c.working && matches!(c.target, ConfirmRequest::Item(Target::Folder(_))))
            })
            .is_some();
        for (id, _) in &deletion.books {
            self.forget_deleted(id);
        }
        match deletion.error {
            None => {
                let mut changes = self.library.remove_paths(vec![path.clone()]);
                if parent_empty && let Some(parent) = path.parent() {
                    changes.extend(self.library.add_empty_folder(parent.to_owned()));
                }
                self.apply_changes(changes, cx);
                let name = folder_name(&path, cx.l10n);
                let msg = cx.l10n.fmt("library-deleted-name", &[("name", name.as_str().into())]);
                cx.toast(msg, None);
            }
            Some(e) => {
                // remove_dir_all can stop partway. Drop the books already
                // gone now; the rescan settles subfolders and the rest.
                let removed = deletion.books.len();
                if removed > 0 {
                    let changes = self.library.remove_paths(deletion.books.into_iter().map(|(_, p)| p).collect());
                    self.apply_changes(changes, cx);
                } else if closed {
                    cx.redraw();
                }
                self.library.rescan();
                cx.toast(
                    match removed {
                        0 => format!("{e:#}"),
                        n => {
                            let err = format!("{e:#}");
                            let books = counted(n, CountNoun::Book, cx.l10n);
                            cx.l10n.fmt(
                                "library-delete-folder-partial",
                                &[("error", err.as_str().into()), ("books", books.as_str().into())],
                            )
                        }
                    },
                    None,
                );
            }
        }
    }
    /// Deletes the book file and its reading state. The library worker drops it
    /// from the index and removes its cached cover; this view updates at once.
    pub(super) fn delete(&mut self, id: &str, cx: &mut EventCx) {
        let Some(book) = self.book(id).cloned() else { return };
        let deletion = match files::delete_book(&book.id, &book.path, &self.store) {
            Ok(deletion) => deletion,
            Err(e) => {
                log::warn!("deleting {}: {e:#}", book.path.display());
                let err = format!("{e:#}");
                cx.toast(cx.l10n.fmt("library-delete-book-error", &[("error", err.as_str().into())]), None);
                return;
            }
        };
        let changes = self.library.change_paths(deletion.changes);
        self.forget_deleted(&book.id);
        self.apply_changes(changes, cx);
        let title = crate::gfx::isolate_bidi(&book.metadata.title);
        let key = match deletion.sidecar_error {
            None => "library-deleted-name",
            Some(_) => "library-deleted-book-keep-sidecar",
        };
        cx.toast(cx.l10n.fmt(key, &[("name", title.as_ref().into())]), None);
    }
}

fn toast_save_status_error(cx: &mut EventCx, err: &str) {
    cx.toast(cx.l10n.fmt("library-save-status-error", &[("error", err.into())]), None);
}
