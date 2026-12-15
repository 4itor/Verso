//! Sleep screens and pictures, wake cleanup, timers across sleep and the
//! initial frontlight.

use super::*;

#[test]
fn sleep_screens_do_not_replace_the_awake_frame_and_coverless_books_get_a_title() {
    let mut app = book_app(true);
    app.frame();
    app.on_sleep();
    app.draw_sleep_screen();
    assert_eq!(app.canvas.gray_data()[0], 119);
    assert!(app.frame().is_empty());
    app.on_wake();
    assert_eq!(app.frame(), vec![Update { rect: app.canvas.bounds(), mode: RefreshMode::Full }]);
    assert_eq!(app.canvas.gray_data()[0], 51);
    // Without art, Verso's own title page: paper with text on it.
    let mut coverless = book_app(false);
    coverless.draw_sleep_screen();
    let pixels = coverless.canvas.gray_data();
    assert_eq!(pixels[0], PAPER);
    assert!(pixels.iter().any(|&p| p < 0x80), "the title is drawn");
}
#[test]
fn sleep_pictures_show_their_background_through_see_through_pixels() {
    struct Pictured(SleepBackground);
    impl Screen for Pictured {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn sleep_art(&mut self, width: u32, height: u32) -> Option<SleepArt> {
            // Pixel 0 see-through, pixel 1 half a 100 gray (50 on black), the rest opaque 100.
            let mut image = image::GrayImage::from_pixel(width, height, image::Luma([100]));
            let mut alpha = image::GrayImage::from_pixel(width, height, image::Luma([255]));
            image.as_mut()[..2].copy_from_slice(&[0, 50]);
            alpha.as_mut()[..2].copy_from_slice(&[0, 128]);
            let image = crate::library::covers::CoverImage::Gray(image);
            Some(SleepArt::Picture(crate::library::sleep::Picture { image, alpha: Some(alpha) }, self.0))
        }
    }
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    // What the panel shows at pixels 0, 1 and 2, over an awake frame of 200,
    // before the picture is dithered to the panel's grays.
    for (background, dark, panel) in [
        (SleepBackground::Transparent, false, [200, 150, 100]),
        (SleepBackground::Transparent, true, [55, 77, 100]),
        (SleepBackground::White, false, [255, 177, 100]),
        (SleepBackground::White, true, [255, 177, 100]),
        (SleepBackground::Black, true, [0, 50, 100]),
    ] {
        let mut app = App::new(&info, Theme::for_dpi(150), Box::new(Pictured(background)));
        app.canvas.fill(200);
        app.canvas.set_dark(dark);
        app.draw_sleep_screen();
        let flip = if dark { 0xff } else { 0 };
        let shown: Vec<u8> = app.canvas.gray_data()[..3].iter().map(|&p| p ^ flip).collect();
        let mut panel = panel;
        crate::gfx::dither_row(&mut panel, 0, 0);
        assert_eq!(shown, panel, "{background:?} dark {dark}");
    }
}
#[test]
fn landscape_sleep_cover_stands_upright_on_the_panel() {
    struct Marked;
    impl Screen for Marked {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn sleep_art(&mut self, width: u32, height: u32) -> Option<SleepArt> {
            assert_eq!((width, height), (600, 800), "covers are made for the portrait panel");
            let mut cover = image::GrayImage::from_pixel(width, height, image::Luma([119]));
            cover.put_pixel(0, 0, image::Luma([0]));
            Some(SleepArt::Cover(crate::library::covers::CoverImage::Gray(cover)))
        }
    }
    let info =
        DeviceInfo { name: "test".into(), width: 800, height: 600, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    // The marked corner is the cover's top left: the panel's top left in
    // either landscape, and its bottom right only in portrait upside down.
    for orientation in Orientation::ALL {
        let (w, h) = orientation.screen_size(600, 800);
        let info = DeviceInfo { width: w, height: h, ..info.clone() };
        let mut app = App::new(&info, Theme::for_dpi(150), Box::new(Marked));
        app.set_orientation(orientation);
        app.draw_sleep_screen();
        let mut panel = vec![255u8; 600 * 800];
        let scratch = &mut crate::gfx::RotateScratch::default();
        app.canvas.copy_gray_oriented(app.canvas.bounds(), orientation, &mut panel, 600, scratch, false);
        let upside_down = orientation == Orientation::PortraitFlipped;
        let (corner, next) = if upside_down { (600 * 800 - 1, 600 * 800 - 2) } else { (0, 1) };
        assert_eq!((panel[corner], panel[next]), (0, 119), "{orientation:?}");
    }

    // Dark mode keeps sleep covers identical after panel inversion, with black margins intact.
    for orientation in [Orientation::Portrait, Orientation::Landscape] {
        for mode in [crate::gfx::ColorMode::Gray8, crate::gfx::ColorMode::Color32] {
            let (w, h) = orientation.screen_size(600, 800);
            struct ColorMarked;
            impl Screen for ColorMarked {
                fn draw(&mut self, _: &mut DrawCx) {}
                fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
                    Action::None
                }
                fn sleep_art(&mut self, width: u32, height: u32) -> Option<SleepArt> {
                    let mut img = image::RgbImage::from_pixel(width, height, image::Rgb([0, 0, 0]));
                    img.put_pixel(10, 20, image::Rgb([40, 130, 210]));
                    Some(SleepArt::Cover(crate::library::covers::CoverImage::Rgb(img)))
                }
            }
            let info = DeviceInfo { name: "test".into(), width: w, height: h, dpi: 150, color: mode };
            let screen_light: Box<dyn Screen> =
                if mode == crate::gfx::ColorMode::Gray8 { Box::new(Marked) } else { Box::new(ColorMarked) };
            let screen_dark: Box<dyn Screen> =
                if mode == crate::gfx::ColorMode::Gray8 { Box::new(Marked) } else { Box::new(ColorMarked) };
            let mut light_app = App::new(&info, Theme::for_dpi(150), screen_light);
            let mut dark_app = App::new(&info, Theme::for_dpi(150), screen_dark);
            light_app.set_orientation(orientation);
            dark_app.set_orientation(orientation);
            dark_app.set_dark(true);
            light_app.draw_sleep_screen();
            dark_app.draw_sleep_screen();

            let bpp = light_app.canvas.bytes_per_pixel();
            let read_panel = |app: &App, invert: bool| {
                let mut out = vec![9u8; 600 * 800 * bpp];
                let (bounds, scratch) = (app.canvas.bounds(), &mut crate::gfx::RotateScratch::default());
                match mode {
                    crate::gfx::ColorMode::Gray8 => {
                        app.canvas.copy_gray_oriented(bounds, orientation, &mut out, 600, scratch, invert)
                    }
                    crate::gfx::ColorMode::Color32 => {
                        app.canvas.copy_rgba_oriented(bounds, orientation, &mut out, 600, scratch, invert, false)
                    }
                };
                out
            };
            let fb_l = read_panel(&light_app, false);
            let fb_d = read_panel(&dark_app, true);
            assert_eq!(fb_d, fb_l, "sleep cover {orientation:?} {mode:?}");
            assert_eq!(fb_d[0], 0, "black margin stays black ({orientation:?} {mode:?})");
        }
    }
}

#[test]
fn late_wake_cleanup_rewrites_unchanged_pixels_and_cancels_on_resleep() {
    let mut app = book_app(false);
    app.frame();
    app.on_sleep();
    app.on_wake();
    app.frame();
    let due = app.wake_cleanup.unwrap();
    app.on_tick(due);
    assert_eq!(app.frame(), vec![Update { rect: Rect::new(0, 719, 600, 81), mode: RefreshMode::Ui }]);
    assert!(app.wake_cleanup.is_none());
    app.on_sleep();
    app.on_wake();
    app.on_sleep();
    app.schedule_wake_cleanup();
    assert!(app.deadline().is_none());
    assert!(app.wake_cleanup.is_none());
}
#[test]
fn wake_cleanup_targets_the_panel_bottom() {
    for (orientation, strip) in [
        (Orientation::Portrait, Rect::new(0, 719, 600, 81)),
        (Orientation::Landscape, Rect::new(0, 0, 81, 600)),
        (Orientation::PortraitFlipped, Rect::new(0, 0, 600, 81)),
        (Orientation::LandscapeFlipped, Rect::new(719, 0, 81, 600)),
    ] {
        let (width, height) = orientation.screen_size(600, 800);
        let info = DeviceInfo { name: "test".into(), width, height, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
        let mut app = App::new(
            &info,
            Theme::for_dpi(150),
            Box::new(BookScreen {
                touches: Rc::new(Cell::new(0)),
                backgrounds: Rc::new(Cell::new(0)),
                saves: Rc::new(Cell::new(0)),
                cover: false,
            }),
        );
        app.set_orientation(orientation);
        app.frame();
        app.on_sleep();
        app.on_wake();
        app.frame();
        app.on_tick(app.wake_cleanup.unwrap());
        assert_eq!(app.frame(), vec![Update { rect: strip, mode: RefreshMode::Ui }], "{orientation:?}");
    }
}
#[test]
fn sleep_suspends_timers_and_worker_results_until_wake() {
    let ticks = Rc::new(Cell::new(0));
    let backgrounds = Rc::new(Cell::new(0));
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let screen = TimedScreen { ticks: ticks.clone(), backgrounds: backgrounds.clone(), due: Instant::now() };
    let mut app = App::new(&info, Theme::for_dpi(150), Box::new(screen));
    app.on_sleep();
    assert!(app.deadline().is_none());
    app.on_tick(Instant::now());
    app.on_background();
    assert_eq!(ticks.get(), 0);
    assert_eq!(backgrounds.get(), 0);
    app.on_wake();
    app.on_tick(Instant::now());
    assert_eq!(ticks.get(), 1);
    assert_eq!(backgrounds.get(), 1);
    let updates = app.frame();
    assert_eq!(updates.len(), 1, "wake and layout completion share one full refresh");
    assert_eq!(updates[0].mode, RefreshMode::Full);
}

#[test]
fn initial_frontlight_notifies_screen_once_without_overwriting_user_choice() {
    let backgrounds = Rc::new(Cell::new(0));
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let screen = BookScreen {
        touches: Rc::new(Cell::new(0)),
        backgrounds: backgrounds.clone(),
        saves: Rc::new(Cell::new(0)),
        cover: false,
    };
    let mut app = App::new(&info, Theme::for_dpi(150), Box::new(screen));
    assert_eq!(app.frontlight, None);
    app.set_initial_frontlight(StartupLight::default());
    assert_eq!(app.frontlight, None);
    assert_eq!(backgrounds.get(), 0);
    let hw = Frontlight { brightness: 9, warmth: Some(4) };
    app.set_initial_frontlight(StartupLight { light: Some(hw), sensor: false });
    assert_eq!(app.frontlight, Some(hw));
    assert_eq!(backgrounds.get(), 1);
    // A later delivery must never overwrite an existing value.
    app.set_initial_frontlight(StartupLight {
        light: Some(Frontlight { brightness: 1, warmth: Some(0) }),
        sensor: false,
    });
    assert_eq!(app.frontlight, Some(hw));
    assert_eq!(backgrounds.get(), 1);
}

/// A reading that found a sensor reaches the store. `main` hands both
/// arrival paths (`initial_frontlight` before the first frame, after
/// `set_services`, and `Event::Frontlight`) to `set_initial_frontlight`.
#[test]
fn a_sensor_reading_reaches_the_store() {
    use crate::platform::Waker;
    use crate::store::Store;
    use std::sync::Arc;

    let hw = Frontlight { brightness: 9, warmth: Some(4) };
    let reading = StartupLight { light: Some(hw), sensor: true };

    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    assert!(!store.has_light_sensor());
    let ops = Arc::new(crate::screens::top_drawer::tests::FakeNet::new(false, false));
    let mut app = book_app(false);
    app.set_services(Services { store: store.clone(), waker: Waker::new(|| {}), net: ops.clone(), wifi: ops.keeper() });
    app.set_initial_frontlight(reading);
    assert!(store.has_light_sensor());
    assert_eq!(app.frontlight, Some(hw));

    // No sensor: nothing is recorded, and no light means no frontlight.
    let store = Store::at(dir.path().join("data2"));
    let ops = Arc::new(crate::screens::top_drawer::tests::FakeNet::new(false, false));
    let mut app = book_app(false);
    app.set_services(Services { store: store.clone(), waker: Waker::new(|| {}), net: ops.clone(), wifi: ops.keeper() });
    app.set_initial_frontlight(StartupLight { light: None, sensor: false });
    assert!(!store.has_light_sensor());
    assert_eq!(app.frontlight, None);
}

/// Waking on Home sends what a sleep with Wi-Fi off left waiting while
/// sending is Automatic; over a book, the reader's wake pull does.
#[test]
fn a_wake_without_a_book_sends_what_is_waiting() {
    use crate::sync::Direction;
    use crate::sync::service::{Offline, Reach, Trigger, tests::setup_with};
    let reach: Box<Reach> = Box::new(|trigger, _, _| if trigger == Trigger::Sleep { Err(Offline) } else { Ok(None) });
    let sync = setup_with(Some(Direction::Automatic), reach);
    sync.config.lock().unwrap().check = Direction::Manual;
    sync.push_for("/body/p[1]", Trigger::Sleep);
    let store = crate::store::Store::at(sync.data.join("app")).with_sync(sync.service.clone());
    let config = sync.config.lock().unwrap().clone();
    store.update_settings(|s| s.progress_sync = config).unwrap();
    let net = std::sync::Arc::new(crate::screens::top_drawer::tests::FakeNet::new(false, false));
    let mut app = book_app(false);
    let waker = crate::platform::Waker::new(|| {});
    app.set_services(Services { store, waker, net: net.clone(), wifi: net.keeper() });
    app.on_sleep();
    assert_eq!(sync.service.sleeps(), 1, "a Sync now's highlights end, with no book open too");
    app.on_wake();
    sync.service.wait_idle();
    assert_eq!(sync.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
}
