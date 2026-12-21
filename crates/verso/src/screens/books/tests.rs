//! Shared helpers and fixtures for the Books tests: the test `impl Books`
//! accessors, `with_cx`, `tap`, `wait_warm` and the `*_fixture` libraries.
//! The tests are in `tests/`.
use super::home::{HOME_CARD_GAP_MM, HomeCard, continue_cover_rect, stats_subtitle, stats_subtitles};
use super::*;
use crate::library::selection_tests::book;
use crate::platform::KeyAction;

mod book_actions;
mod catalogs;
mod covers_warm;
mod fits;
mod home;
mod lifecycle;
mod navigating;
mod searching;
mod selecting;

/// The open overlay, when it is the one asked for.
impl Books {
    pub(super) fn menu(&self) -> Option<&PopupMenu> {
        match &self.overlay {
            Some(Overlay::Menu(_, menu)) => Some(menu),
            _ => None,
        }
    }
    pub(super) fn sort_menu(&self) -> Option<&PopupMenu> {
        match &self.overlay {
            Some(Overlay::Sort(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn browse_menu(&self) -> Option<&PopupMenu> {
        match &self.overlay {
            Some(Overlay::Browse(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn catalogs_menu(&self) -> Option<&PopupMenu> {
        match &self.overlay {
            Some(Overlay::Catalogs(_, it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn name_sheet(&self) -> Option<&NameSheet> {
        match &self.overlay {
            Some(Overlay::Name(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn details(&self) -> Option<&Details> {
        match &self.overlay {
            Some(Overlay::Details(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn synopsis(&self) -> Option<&StyledSheet> {
        match &self.overlay {
            Some(Overlay::Synopsis(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn confirm(&self) -> Option<&ConfirmDelete<ConfirmRequest>> {
        match &self.overlay {
            Some(Overlay::Confirm(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn clash(&self) -> Option<&ClashSheet> {
        match &self.overlay {
            Some(Overlay::Clash(it)) => Some(it),
            _ => None,
        }
    }
    pub(super) fn jump(&self) -> Option<&PageJump> {
        match &self.overlay {
            Some(Overlay::Jump(it)) => Some(it),
            _ => None,
        }
    }
    /// `Screen::open_book` (a catalogue sheet's *Open*), as the app
    /// calls it on Books after popping back to it.
    pub(super) fn open_book_via_screen(&mut self, book: &Book, cx: &mut EventCx) -> bool {
        <Self as Screen>::open_book(self, book, cx)
    }
}

fn browsing_books(t: &Theme, screen: Rect, worker: Rc<Worker>, store: Store) -> Books {
    // The stubbed library worker never scans or saves, so synthetic
    // fixtures cannot be rewritten mid-test by its startup pass.
    let mut books = Books::with_library(t, screen, worker, store, Some(LibraryWorker::stub()));
    books.home_active = false;
    books.refresh(t);
    books
}

/// Like [`browsing_books`], but with the real background worker, for tests
/// that wait for its saves, snapshots or status replies.
fn browsing_books_live(t: &Theme, screen: Rect, worker: Rc<Worker>, store: Store) -> Books {
    let mut books = Books::with_store(t, screen, worker, store);
    books.home_active = false;
    books.refresh(t);
    books
}

pub(super) fn with_cx(t: &Theme, screen: Rect, f: impl FnOnce(&mut EventCx)) {
    f(&mut EventCx {
        theme: t,
        screen,
        l10n: L10n::default(),
        now: std::time::Instant::now(),
        toast: &mut None,
        forced: &mut Vec::new(),
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
    });
}

pub(super) fn tap(books: &mut Books, p: Point, cx: &mut EventCx) {
    books.on_gesture(Gesture::Down(p), cx);
    books.on_gesture(Gesture::Tap(p), cx);
}

/// A fresh folder under the system temp dir.
fn temp_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "verso-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ))
}

/// A blank canvas with text and icon renderers, for drawing Books.
fn renderers(w: i32, h: i32) -> (crate::gfx::Canvas, crate::gfx::TextRenderer, crate::gfx::IconRenderer) {
    (crate::gfx::Canvas::new(w as u32, h as u32), crate::gfx::TextRenderer::new(), crate::gfx::IconRenderer::default())
}

/// The Paperwhite, for tests that run Books inside the app.
fn paperwhite() -> crate::platform::DeviceInfo {
    crate::platform::DeviceInfo {
        name: "test".into(),
        width: 1272,
        height: 1696,
        dpi: 300,
        color: crate::gfx::ColorMode::Gray8,
    }
}

/// Passes on the library worker's replies while `busy` holds (30 s at
/// most: a first scan takes over 4 s in a debug build, longer under a loaded
/// full suite), and returns the toasts they raised.
fn wait_while(books: &mut Books, t: &Theme, screen: Rect, busy: impl Fn(&Books) -> bool) -> Vec<String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut toasts = Vec::new();
    while busy(books) {
        assert!(std::time::Instant::now() < deadline, "the library worker never finished");
        std::thread::sleep(std::time::Duration::from_millis(5));
        with_cx(t, screen, |cx| {
            books.on_background(cx);
            toasts.extend(cx.toast.take().map(|t| t.text));
        });
    }
    toasts
}

/// Passes on library replies until the finished-state batch is applied.
fn wait_marking(books: &mut Books, cx: &mut EventCx) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !books.pending_marks.is_empty() {
        assert!(std::time::Instant::now() < deadline, "finished-state worker never replied");
        std::thread::sleep(std::time::Duration::from_millis(5));
        books.on_background(cx);
    }
}

/// Passes on library replies until the recursive count or delete is applied.
fn wait_deleting(books: &mut Books, cx: &mut EventCx) {
    if let Some(at) = books.count_held_until {
        cx.now = cx.now.max(at);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !books.pending_deletes.is_empty() {
        assert!(std::time::Instant::now() < deadline, "delete worker never replied");
        std::thread::sleep(std::time::Duration::from_millis(5));
        books.on_background(cx);
    }
}

/// The off-thread warm-up's result (5 s at most).
fn wait_warm(books: &mut Books) -> crate::library::worker::WarmResult {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if let Some(warm) = books.library.take_warm() {
            return warm;
        }
        assert!(std::time::Instant::now() < deadline, "off-thread warm-up never finished");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn collection_fixture(label: &str) -> anyhow::Result<(Store, PathBuf)> {
    let root = temp_root(&format!("collections-{label}"));
    let store = Store::at(root.clone());
    let mut settings = store.settings();
    settings.library_folders = Some(vec!["/books".into(), "/books/Fiction".into(), "/other/books".into()]);
    store.save_settings(&settings)?;
    let mut books: Vec<_> = (0..20)
        .map(|i| {
            let mut b = book(i);
            b.path = format!("/books/Fiction/Nested/{i}.epub").into();
            b
        })
        .collect();
    let mut loose = book(20);
    loose.path = "/books/loose.epub".into();
    books.push(loose);
    let mut other = book(21);
    other.path = "/other/books/Nested/other.epub".into();
    books.push(other);
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    Ok((store, root))
}

/// One library folder `/books` whose tree hangs a store folder `/store`
/// outside it (a Kobo whose `.kobo/kepub` is not under the library root):
/// ids 0–19 are the folder's books, 20–21 the store's, and 22 lies outside
/// every root. Set `override_store_books(Path::new("/store"))` before
/// building Books.
fn store_books_fixture(label: &str) -> anyhow::Result<(Store, PathBuf)> {
    let root = temp_root(&format!("store-{label}"));
    let store = Store::at(root.clone());
    let mut settings = store.settings();
    settings.library_folders = Some(vec!["/books".into()]);
    store.save_settings(&settings)?;
    let mut books: Vec<_> = (0..20)
        .map(|i| {
            let mut b = book(i);
            b.path = if i < 10 { format!("/books/{i}.epub").into() } else { format!("/books/Fiction/{i}.epub").into() };
            b
        })
        .collect();
    for i in 20..23 {
        let mut b = book(i);
        b.path = if i < 22 { format!("/store/{i}").into() } else { "/other/stray.epub".into() };
        books.push(b);
    }
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    Ok((store, root))
}

/// Twelve folders of four books with art (ids 0–47, full covers gray 128
/// and small ones gray 50), and a thirteenth whose books have none.
fn preview_fixture(label: &str) -> anyhow::Result<(Store, PathBuf)> {
    let root = temp_root(&format!("previews-{label}"));
    let store = Store::at(root.clone());
    let mut settings = store.settings();
    settings.library_folders = Some(vec!["/books".into()]);
    store.save_settings(&settings)?;
    std::fs::create_dir_all(store.cover_path("0").parent().unwrap())?;
    let mut books: Vec<_> = (0..52)
        .map(|i| {
            let mut b = book(i);
            b.path = format!("/books/F{:02}/{i}.epub", i / 4).into();
            b.cover = Cover::Unavailable("no art".into());
            b
        })
        .collect();
    for b in &mut books[..48] {
        image::GrayImage::from_pixel(288, 432, image::Luma([136]))
            .save(crate::library::covers::in_shard(store.cover_path(&b.id)))?;
        image::GrayImage::from_pixel(144, 216, image::Luma([51]))
            .save(crate::library::covers::in_shard(store.small_cover_path(&b.id)))?;
        b.cover = Cover::Ready(b.id.clone());
    }
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    Ok((store, root))
}

/// Like `preview_fixture`, using real [`covers::key`] cache files so the
/// live `LibraryWorker` confirms every cover instead of replacing them.
fn warm_fixture(label: &str, extra: usize) -> anyhow::Result<(Store, PathBuf)> {
    let root = temp_root(&format!("warm-{label}"));
    let store = Store::at(root.clone());
    let mut settings = store.settings();
    settings.library_folders = Some(vec!["/books".into()]);
    store.save_settings(&settings)?;
    std::fs::create_dir_all(store.cover_path("0").parent().unwrap())?;
    let mut books: Vec<_> = (0..36 + extra)
        .map(|i| {
            let mut b = book(i);
            b.path = if i < 36 {
                format!("/books/F{}/{i}.epub", i / 4).into()
            } else {
                format!("/books/F0/extra-{i:02}.epub").into()
            };
            b.cover = Cover::Unavailable("no art".into());
            b
        })
        .collect();
    for (i, b) in books.iter_mut().enumerate() {
        if !(32..36).contains(&i) {
            let key = covers::key(b, crate::gfx::ColorMode::Gray8, false);
            image::GrayImage::from_pixel(288, 432, image::Luma([128]))
                .save(crate::library::covers::in_shard(store.cover_path(&key)))?;
            image::GrayImage::from_pixel(144, 216, image::Luma([50]))
                .save(crate::library::covers::in_shard(store.small_cover_path(&key)))?;
            b.cover = Cover::Ready(key);
        }
    }
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    Ok((store, root))
}

/// Robin Hobb: 14 loose books and a two-book series (two pages inside
/// her), all Fantasy; Ann Leckie: one book, in the folder `Leckie`.
fn browse_fixture(label: &str) -> anyhow::Result<(Store, PathBuf)> {
    let root = temp_root(&format!("browse-{label}"));
    let store = Store::at(root.clone());
    let mut settings = store.settings();
    settings.library_folders = Some(vec!["/books".into()]);
    store.save_settings(&settings)?;
    let books = (0..17)
        .map(|i| {
            let mut b = book(i);
            b.path = if i == 16 { "/books/Leckie/16.epub".into() } else { format!("/books/{i}.epub").into() };
            let m = &mut b.metadata;
            if i != 16 {
                m.subjects = vec!["Fantasy".into()];
            }
            m.creators = vec![if i == 16 {
                library::Creator { name: "Ann Leckie".into(), sort: String::new() }
            } else {
                library::Creator { name: "Robin Hobb".into(), sort: "Hobb, Robin".into() }
            }];
            if (14..16).contains(&i) {
                // Numbered against their order in the index.
                (m.series, m.series_index) = ("Farseer".into(), (16 - i).to_string());
            }
            b
        })
        .collect();
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    Ok((store, root))
}
