//! Preparing the remembered browsing page and Home's hero cover off the UI
//! thread: `Background::warm`, `render_hero` and `load_warm_states`.
use super::background::hierarchy;
use super::*;

impl Background {
    /// Prepares the remembered browsing page off the UI thread: loads saved
    /// reading states and `opened.json`, picks folder previews, and selects
    /// only the single page's books without cloning the whole index.
    pub(super) fn warm(&mut self, request: WarmRequest) {
        let started = Instant::now();
        let cancelled = || {
            let state = self.channel.lock();
            state.paused || state.stop || !state.changes.is_empty()
        };
        if cancelled() {
            return;
        }
        let collections = hierarchy(&mut self.collections, &self.index, &self.roots, self.store_books.as_deref());
        if request.navigation.browse != Browse::Folders || request.per_page == 0 {
            // Only Folders prepares a page; group views and state-only
            // requests (`per_page == 0`) ask for every book's reading state
            // (Status groups and large folder menus need them all) and no page.
            let members = groups::members(&collections);
            let Some((loaded, complete, reads, listed)) =
                load_warm_states(&self.store, &self.index.books, &members, &cancelled)
            else {
                return;
            };
            self.channel.warm(WarmResult {
                seq: request.seq,
                page: 0,
                total_items: 0,
                tiles: Vec::new(),
                states: Some(loaded),
                states_complete: complete,
                opened_ranks: None,
                reads,
                listed,
                elapsed: started.elapsed(),
            });
            return;
        }
        let mut navigation = request.navigation;
        navigation.folder = collections.restore_for(navigation.folder.as_deref(), &self.roots);
        let folders = collections.children(navigation.folder.as_deref());
        let folder_node = navigation.folder.as_ref().and_then(|p| collections.folders.get(p));
        let book_indices: Vec<usize> = folder_node.map_or_else(Vec::new, |f| f.indices.clone());

        let (mut states, mut states_complete, mut reads, mut listed) = (None, false, 0, false);
        if request.need_states && !book_indices.is_empty() {
            let Some((loaded, complete, r, l)) =
                load_warm_states(&self.store, &self.index.books, &book_indices, &cancelled)
            else {
                return;
            };
            states = Some(loaded);
            states_complete = complete;
            reads = r;
            listed = l;
        }

        let total_items = folders.len() + book_indices.len();
        let per_page = request.per_page.max(1);
        let pages = total_items.div_ceil(per_page).max(1);
        let page = navigation.page().min(pages - 1);
        let start = page * per_page;
        let end = (start + per_page).min(total_items);

        let page_folders_end = end.min(folders.len());
        let page_folders = if start < page_folders_end { &folders[start..page_folders_end] } else { &[] };
        let b_start = start.saturating_sub(folders.len());
        let b_end = end.saturating_sub(folders.len());
        let previews = request.folder_preview != FolderPreview::Icon && !page_folders.is_empty();
        let mut opened_ranks = None;
        // Recently read needs the opened order even when folders show icons or fill page 1.
        let ranks = if previews || (request.sort == Sort::RecentlyRead && !book_indices.is_empty()) {
            if let Some(known) = request.known_ranks {
                Some(known)
            } else {
                if cancelled() {
                    return;
                }
                let opened = self.store.opened().unwrap_or_default();
                let ranks = Arc::new(opened.ranks());
                opened_ranks = Some(ranks.clone());
                Some(ranks)
            }
        } else {
            None
        };
        let ranks_for_picks = ranks.as_ref().filter(|_| previews);

        let shared_names = if navigation.folder.is_none() && !page_folders.is_empty() {
            collections.shared_names(&folders)
        } else {
            HashSet::new()
        };

        let mut tiles = Vec::with_capacity(end.saturating_sub(start));
        for path in page_folders {
            let parent_line = shared_names.contains(&collections::name(path));
            let picks = match &ranks_for_picks {
                Some(ranks) => previews::pick(&self.index, &collections, path, ranks)
                    .into_iter()
                    .take(request.folder_preview.slots())
                    .filter_map(|i| self.index.books.get(i))
                    .map(|b| (b.id.clone(), b.cover.clone()))
                    .collect(),
                None => Vec::new(),
            };
            tiles.push(WarmTile::Folder { parent_line, picks });
        }

        if b_start < b_end {
            let ranks = ranks.unwrap_or_default();
            let selected = sort::select_page(&self.index.books, book_indices, b_start, b_end, request.sort, &ranks);
            for i in selected {
                let book = &self.index.books[i];
                tiles.push(WarmTile::Book { id: book.id.clone(), cover: book.cover.clone() });
            }
        }

        if cancelled() {
            return;
        }
        self.channel.warm(WarmResult {
            seq: request.seq,
            page,
            total_items,
            tiles,
            states,
            states_complete,
            opened_ranks,
            reads,
            listed,
            elapsed: started.elapsed(),
        });
    }

    /// Renders Home's single high-resolution Continue reading cover off the UI thread.
    pub(super) fn render_hero(&self, id: &str, width: u32, height: u32) {
        let Some(book) = self.index.books.iter().find(|b| b.id == id && b.available) else { return };
        let key = covers::key(book, self.store.color_mode(), self.stretch_covers);
        match covers::generate_hero(book, &self.store, width, height, self.stretch_covers) {
            Ok(true) => {
                let mut state = self.channel.lock();
                let entry = (key, width, height);
                if !state.hero_ready.contains(&entry) {
                    state.hero_ready.push(entry);
                }
                drop(state);
                self.channel.waker.wake();
            }
            Ok(false) => {}
            Err(e) => log::debug!("hero cover for {}: {e:#}", book.path.display()),
        }
    }
}

/// Loads reading states off the UI thread. Above [`LISTED_STATES`] books, a
/// single `books/` directory listing reads only existing records (so unread
/// books never take map space) and returns `complete = true`. Stops early on
/// `cancelled`.
fn load_warm_states(
    store: &Store,
    books: &[Book],
    indices: &[usize],
    cancelled: &dyn Fn() -> bool,
) -> Option<(HashMap<String, BookState>, bool, usize, bool)> {
    let mut states = HashMap::new();
    let mut reads = 0;
    if indices.len() > LISTED_STATES
        && let Some(saved) = store.book_state_ids()
    {
        for id in saved {
            if cancelled() {
                return None;
            }
            reads += 1;
            states.insert(id.clone(), store.book(&id));
        }
        return Some((states, true, reads, true));
    }
    let mut seen = HashSet::new();
    for &i in indices {
        let id = &books[i].id;
        if !seen.insert(id.as_str()) {
            continue;
        }
        if cancelled() {
            return None;
        }
        reads += 1;
        states.insert(id.clone(), store.book(id));
    }
    Some((states, false, reads, false))
}
