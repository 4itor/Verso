//! Shared helpers for the app tests: book screens, `book_app`, `tap` and
//! `TimedScreen`; `app/drawer.rs` also uses them. The tests are in
//! `tests/`, plus the user guide's in this file.

use super::drawer::tests::drawer_app;
pub(super) use super::*;
use crate::geom::Point;
use std::{cell::Cell, rc::Rc};

mod ambient;
mod exit_usb;
mod refreshes;
mod relayouts;
mod sleep_wake;

struct BookScreen {
    touches: Rc<Cell<usize>>,
    backgrounds: Rc<Cell<usize>>,
    saves: Rc<Cell<usize>>,
    cover: bool,
}
impl Screen for BookScreen {
    fn draw(&mut self, cx: &mut DrawCx) {
        cx.canvas.fill(51);
    }
    fn on_gesture(&mut self, g: Gesture, _: &mut EventCx) -> Action {
        if matches!(g, Gesture::Tap(_)) {
            self.touches.set(self.touches.get() + 1);
        }
        Action::None
    }
    fn on_background(&mut self, _: &mut EventCx) {
        self.backgrounds.set(self.backgrounds.get() + 1);
    }
    fn after_present(&mut self) {
        self.saves.set(self.saves.get() + 1);
    }
    fn sleep_art(&mut self, width: u32, height: u32) -> Option<SleepArt> {
        self.cover.then(|| {
            SleepArt::Cover(crate::library::covers::CoverImage::Gray(image::GrayImage::from_pixel(
                width,
                height,
                image::Luma([119]),
            )))
        })
    }
}
fn book_app(cover: bool) -> App {
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    App::new(
        &info,
        Theme::for_dpi(150),
        Box::new(BookScreen {
            touches: Rc::new(Cell::new(0)),
            backgrounds: Rc::new(Cell::new(0)),
            saves: Rc::new(Cell::new(0)),
            cover,
        }),
    )
}
pub(super) fn tap(app: &mut App, p: crate::geom::Point) {
    app.on_gesture(Gesture::Down(p));
    app.on_gesture(Gesture::Tap(p));
}

struct TimedScreen {
    ticks: Rc<Cell<usize>>,
    backgrounds: Rc<Cell<usize>>,
    due: Instant,
}
impl Screen for TimedScreen {
    fn draw(&mut self, _: &mut DrawCx) {}
    fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
        Action::None
    }
    fn deadline(&self) -> Option<Instant> {
        Some(self.due)
    }
    fn on_tick(&mut self, _: &mut EventCx) -> Action {
        self.ticks.set(self.ticks.get() + 1);
        Action::None
    }
    fn on_background(&mut self, cx: &mut EventCx) {
        self.backgrounds.set(self.backgrounds.get() + 1);
        cx.refresh(cx.screen, RefreshMode::Full);
    }
}

/// What `Action::OpenUserGuide` (Help's guide row) does to the stack: with
/// a book open under Settings, it leaves the book through the normal path
/// (the worker is told `Close` before the guide's `Open`, and the book's
/// presented page's position is flushed) and opens the guide on the Books
/// screen with Settings gone; with the guide itself open, it pops back to
/// it without reopening or closing it. The row tap itself is covered in
/// the settings tests.
#[test]
fn opening_the_guide_leaves_the_book_under_settings() {
    use crate::document::Position;
    use crate::document::thread::{Command, Page, Reply, Worker};
    use crate::geom::Rect;
    use crate::platform::Waker;
    use crate::screens::books::Books;
    use crate::screens::settings::{Env, PageId};
    use crate::store::Store;
    use std::sync::Arc;

    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    let theme = Theme::for_dpi(150);
    let screen = Rect::new(0, 0, 600, 800);
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let ops = Arc::new(crate::screens::top_drawer::tests::FakeNet::new(false, false));
    let services = || Services { store: store.clone(), waker: Waker::new(|| {}), net: ops.clone(), wifi: ops.keeper() };
    let settings_over = |app: &mut App, open_book: Option<String>| {
        let net = Arc::new(crate::screens::top_drawer::DrawerWorker::new(ops.clone(), ops.keeper(), Waker::new(|| {})));
        let env = Env { store: store.clone(), waker: Waker::new(|| {}), net, open_book, library: None };
        app.push_screen(crate::screens::settings::open_list(&theme, screen, &env));
        app.push_screen(PageId::Help.open(&theme, screen, &env));
    };

    // A book open under Settings: leaving it flushes its place, then the
    // guide opens where it was.
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reader.epub");
    let book_path = dir.path().join("book.epub");
    std::fs::copy(&fixture, &book_path).unwrap();
    let (worker, commands) = Worker::recording_stub();
    let mut books = Books::with_store(&theme, screen, Rc::new(worker), store.clone());
    books.open_path(book_path.clone(), &theme).unwrap();
    let book_id = books.open_book_id().unwrap().to_owned();
    {
        let mut cx = EventCx {
            theme: &theme,
            screen,
            now: Instant::now(),
            battery: None,
            dark: false,
            l10n: crate::i18n::L10n::default(),
            toast: &mut None,
            forced: &mut Vec::new(),
            needs_redraw: &mut false,
            swipe: &mut None,
        };
        let reader = books.reader_mut().unwrap();
        reader.receive(
            Reply::Page(Arc::new(Page {
                generation: reader.generation(),
                number: 0,
                part: 0,
                parts: 1,
                color: crate::gfx::ColorMode::Gray8,
                pixels: vec![255; 600 * 800].into(),
                position: Position("page-7".into()),
                progress: 700,
                offset: None,
                images: false,
                panels: false,
                grid: false,
                part_at: None,
                annotation_revision: 0,
                contrast: 0,
                hinting: Default::default(),
                dark: false,
                annotations: vec![],
                painted: vec![],
                links: vec![],
                image_rects: vec![],
            })),
            &mut cx,
        );
        reader.after_present();
    }
    let _ = commands.try_iter().count(); // the book's Open

    let mut app = App::new(&info, theme.clone(), Box::new(books));
    app.set_services(services());
    settings_over(&mut app, Some(book_id.clone()));
    assert_eq!(app.stack.len(), 3, "Books, the list, Help");
    app.apply(Action::OpenUserGuide);
    assert_eq!(app.stack.len(), 1, "back on the Books screen");
    assert_eq!(app.relayout_state().open_book.as_deref(), Some(crate::guide::ID), "the guide is open");
    let sent: Vec<Command> = commands.try_iter().collect();
    let close = sent.iter().position(|c| matches!(c, Command::Close)).expect("the book's worker was closed");
    let open = sent
        .iter()
        .position(|c| matches!(c, Command::Open { path, .. } if *path == crate::guide::path()))
        .expect("the guide was opened");
    assert!(close < open, "the book was left before the guide opened");
    assert_eq!(store.book(&book_id).position.0, "page-7", "leaving flushed the presented page's position");

    // The guide itself open under Settings: the row pops back to it, with
    // no reopen (no second Open, no Close).
    let (worker, commands) = Worker::recording_stub();
    let mut books = Books::with_store(&theme, screen, Rc::new(worker), store.clone());
    books.open_guide(&theme).unwrap();
    let mut app = App::new(&info, theme.clone(), Box::new(books));
    app.set_services(services());
    settings_over(&mut app, Some(crate::guide::ID.into()));
    assert_eq!(app.stack.len(), 3);
    let _ = commands.try_iter().count(); // the guide's Open
    app.apply(Action::OpenUserGuide);
    assert_eq!(app.stack.len(), 1, "back on the Books screen");
    assert_eq!(app.relayout_state().open_book.as_deref(), Some(crate::guide::ID), "still the guide, as it was");
    assert_eq!(commands.try_iter().count(), 0, "the guide was neither reopened nor closed");
}
