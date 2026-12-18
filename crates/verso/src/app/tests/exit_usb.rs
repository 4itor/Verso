//! Exit and SSH dialogs, USB mode, and the device buttons.

use super::*;

#[test]
fn failed_exit_keeps_the_app_and_error_visible_for_retry() {
    struct FailsOnce(bool);
    impl Screen for FailsOnce {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn on_quit(&mut self) -> anyhow::Result<()> {
            anyhow::ensure!(std::mem::replace(&mut self.0, true), "Couldn't save your place");
            Ok(())
        }
    }
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let mut app = App::new(&info, Theme::for_dpi(150), Box::new(FailsOnce(false)));
    app.frame();
    app.exit = true;
    assert!(!app.on_quit());
    assert!(!app.wants_exit());
    assert!(app.toast.is_some());
    assert!(!app.frame().is_empty());
    assert!(app.on_quit());
}
#[test]
fn refused_exit_from_pending_work_does_not_loop_without_input() {
    struct Leaving(bool);
    impl Screen for Leaving {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn has_pending_work(&self) -> bool {
            self.0
        }
        fn run_pending_work(&mut self, _: &mut EventCx) -> Action {
            Action::ExitWith(86)
        }
        fn exit_refused(&mut self) {
            self.0 = false;
        }
        fn on_quit(&mut self) -> anyhow::Result<()> {
            anyhow::bail!("Couldn't save your place")
        }
    }
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let mut app = App::new(&info, Theme::for_dpi(150), Box::new(Leaving(true)));
    app.frame();
    assert!(app.has_pending_work());
    app.run_pending_work();
    assert!(app.wants_exit());
    assert!(!app.on_quit());
    assert!(!app.wants_exit() && !app.has_pending_work(), "the main loop reaches next_event again");
    assert_eq!(app.exit_code(), 0, "no stale launcher code");
}

#[test]
fn ssh_exit_dialog_captures_input_and_dismissal_cancels_exit() {
    let mut app = book_app(false);
    app.frame();
    app.show_exit_prompt(true);
    assert!(!app.wants_exit());
    assert!(!app.frame().is_empty());
    // Background work and persistence keep running under the modal.
    app.on_background();
    app.after_present();
    assert!(app.on_text_input(&TextInput::Insert("q".into())));
    assert!(!app.wants_exit());
    // Close button, outside tap, and Escape each cancel the exit.
    let close = crate::geom::Point::new(
        600 - app.theme.margin - app.theme.mm(2.0),
        800 - app.theme.mm(63.0) + app.theme.mm(6.5),
    );
    for p in [close, crate::geom::Point::new(300, 100)] {
        tap(&mut app, p);
        assert!(app.exit_prompt.is_none());
        assert!(!app.wants_exit());
        app.show_exit_prompt(true);
    }
    app.on_sleep();
    app.on_wake();
    assert!(app.exit_prompt.is_some());
    assert!(app.on_text_input(&TextInput::Dismiss));
    assert!(app.exit_prompt.is_none());
    assert!(!app.wants_exit());
    app.show_exit_prompt(true);
    let exit = crate::geom::Point::new(300, 800 - app.theme.mm(12.0) + app.theme.button_h / 2);
    tap(&mut app, exit);
    assert!(app.wants_exit());
    assert!(!app.stop_ssh_on_exit);
    assert!(app.on_quit());
}

#[test]
fn stop_ssh_exit_saves_first_and_keeps_the_dialog_on_save_failure() {
    struct SavesOnce(bool);
    impl Screen for SavesOnce {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn on_quit(&mut self) -> anyhow::Result<()> {
            anyhow::ensure!(std::mem::replace(&mut self.0, true), "Couldn't save your place");
            Ok(())
        }
    }
    let mut app = book_app(false);
    app.stack = vec![Box::new(SavesOnce(false))];
    app.show_exit_prompt(true);
    let stop = crate::geom::Point::new(300, 800 - app.theme.mm(24.0) + app.theme.button_h / 2);
    tap(&mut app, stop);
    assert!(app.wants_exit() && app.stop_ssh_on_exit);
    assert!(!app.frame().is_empty(), "show Stopping SSH before the save and stop");
    assert!(!app.on_quit());
    assert!(!app.wants_exit() && !app.stop_ssh_on_exit);
    assert!(app.exit_prompt.is_some());
    // Retrying the same choice is enabled after a failed save.
    tap(&mut app, stop);
    assert!(app.wants_exit() && app.stop_ssh_on_exit);
    assert!(app.on_quit());
    assert!(!app.stop_ssh_on_exit);
}
#[test]
fn usb_controls_keep_immediate_press_and_cancel_feedback() {
    let mut app = book_app(false);
    app.frame();
    app.on_usb(true);
    app.frame();
    let p = crate::geom::Point::new(300, 800 - app.theme.mm(12.0) + app.theme.button_h / 2);
    app.on_gesture(Gesture::Down(p));
    assert!(app.frame().iter().any(|u| u.mode == RefreshMode::Fast));
    app.on_gesture(Gesture::Cancel(p));
    assert!(app.frame().iter().any(|u| u.mode == RefreshMode::Ui));
    assert!(app.usb_prompt.is_some());
    app.on_gesture(Gesture::Down(p));
    app.frame();
    app.on_gesture(Gesture::Tap(p));
    assert!(!app.frame().is_empty());
    assert!(app.usb_prompt.is_none());
}
#[test]
fn usb_is_modal_but_keeps_worker_results_and_saves_running() {
    let touches = Rc::new(Cell::new(0));
    let backgrounds = Rc::new(Cell::new(0));
    let saves = Rc::new(Cell::new(0));
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let mut app = App::new(
        &info,
        Theme::for_dpi(150),
        Box::new(BookScreen {
            touches: touches.clone(),
            backgrounds: backgrounds.clone(),
            saves: saves.clone(),
            cover: false,
        }),
    );
    app.on_usb(true);
    app.on_background();
    app.frame();
    app.after_present();
    assert_eq!(backgrounds.get(), 1);
    assert_eq!(saves.get(), 1);
    let p = crate::geom::Point::new(300, 400);
    app.on_gesture(Gesture::Down(p));
    app.on_gesture(Gesture::Tap(p)); // outside the sheet: dismiss, no page turn
    assert_eq!(touches.get(), 0);
    assert!(app.usb_prompt.is_none());
    app.on_usb(true); // duplicates must not reopen a dismissed prompt
    assert!(app.usb_prompt.is_none());
    app.on_usb(false);
    app.on_sleep();
    app.on_usb(true);
    assert!(app.frame().is_empty());
    app.on_wake();
    assert!(app.usb_prompt.is_some());
    app.on_usb(false);
    assert!(app.usb_prompt.is_none());
    app.on_usb(true);
    let exit = crate::geom::Point::new(300, 800 - app.theme.mm(24.0) + app.theme.button_h / 2);
    app.on_gesture(Gesture::Down(exit));
    app.on_gesture(Gesture::Tap(exit));
    assert!(app.wants_exit());
    assert_eq!(touches.get(), 0);
}

#[test]
fn swapping_turns_the_buttons_only_double_taps_need_their_setting_and_notices_turn_pages() -> anyhow::Result<()> {
    use KeyAction::{PageNext, PagePrev};
    struct Keys(Rc<std::cell::RefCell<Vec<KeyAction>>>);
    impl Screen for Keys {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn on_key(&mut self, key: KeyAction, _: &mut EventCx) -> Action {
            self.0.borrow_mut().push(key);
            Action::None
        }
    }
    let mut d = drawer_app(false, false);
    let keys = Rc::new(std::cell::RefCell::new(Vec::new()));
    d.app.push_screen(Box::new(Keys(keys.clone())));
    for on in [false, true] {
        let settings = crate::store::Settings { swap_page_buttons: on, double_tap_turn: on, ..d.store.settings() };
        d.store.save_settings(&settings)?;
        d.app.on_key(PageNext, KeyFrom::Button);
        d.app.on_key(PageNext, KeyFrom::Remote);
        d.app.on_key(PageNext, KeyFrom::FrameTap);
    }
    // Off: the double-tap is dropped. On: it goes forward, never swapped.
    assert_eq!(*keys.borrow(), [PageNext, PageNext, PagePrev, PageNext, PageNext]);
    // A What's new notice with pages turns them; the screen below gets nothing.
    let news = crate::update::whats_new::WhatsNew {
        version: "10.12.3".parse()?,
        from: None,
        notes: vec![("10.12.3".parse()?, "- A change that takes a line or two to describe on a small screen.\n"); 60],
    };
    let updates = std::sync::Arc::new(crate::update::Updates::new(
        crate::update::Paths::at("/nonexistent".into(), verso_update::Platform::Kindle),
        crate::update::Source::configured(),
        crate::screens::update::test_keeper(),
    ));
    let (t, screen) = (d.app.theme.clone(), d.app.canvas.bounds());
    let sheet = crate::screens::update::WhatsNewSheet::after_update(&t, screen, updates, &news, d.app.l10n);
    d.app.show_notice(Notice::WhatsNew(Box::new(sheet)));
    d.app.frame();
    d.app.on_key(PageNext, KeyFrom::Remote);
    let Some(Notice::WhatsNew(sheet)) = d.app.notices.front() else { panic!("the notice is shown") };
    assert_eq!(sheet.page(), 1);
    assert_eq!(keys.borrow().len(), 5);
    Ok(())
}

#[test]
fn passcode_exit_flushes_every_screen_and_keeps_exit_code_on_save_error() {
    use std::cell::Cell;
    struct ScreenStub {
        fail: bool,
        quit_calls: Rc<Cell<usize>>,
    }
    impl Screen for ScreenStub {
        fn draw(&mut self, _: &mut DrawCx) {}
        fn on_gesture(&mut self, _: Gesture, _: &mut EventCx) -> Action {
            Action::None
        }
        fn on_quit(&mut self) -> anyhow::Result<()> {
            self.quit_calls.set(self.quit_calls.get() + 1);
            anyhow::ensure!(!self.fail, "disk full");
            Ok(())
        }
    }
    let info =
        DeviceInfo { name: "test".into(), width: 600, height: 800, dpi: 150, color: crate::gfx::ColorMode::Gray8 };
    let calls = Rc::new(Cell::new(0));
    let mut app = App::new(&info, Theme::for_dpi(150), Box::new(ScreenStub { fail: true, quit_calls: calls.clone() }));
    app.push_screen(Box::new(ScreenStub { fail: false, quit_calls: calls.clone() }));
    app.on_sleep();
    app.on_passcode_exit(verso_update::launcher::EXIT_PASSCODE);
    assert_eq!(calls.get(), 2);
    assert!(app.wants_exit());
    assert_eq!(app.exit_code(), verso_update::launcher::EXIT_PASSCODE);
}
