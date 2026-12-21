//! Auto brightness in the app: the level the Kindle picked moves the app's
//! light and an open drawer's slider, and is never written back; samples
//! while asleep, off, or without a frontlight do nothing; drags leave auto
//! on, a brightness drag giving the Kindle its level, and switching the light
//! by its label turns it off.

use super::*;
use crate::platform::ambient::Sample;
use crate::platform::{Frontlight, StartupLight};

fn at(level: u8) -> Sample {
    Sample { level, lux: Some(50), auto: Some(true) }
}

fn ambient_app() -> crate::app::drawer::tests::DrawerApp {
    let mut d = drawer_app(true, true);
    d.app.set_initial_frontlight(StartupLight {
        light: Some(Frontlight { brightness: 12, warmth: Some(4) }),
        sensor: true,
    });
    d.app.set_auto_brightness(true);
    d
}

/// Lets the time after a drag pass in which samples are skipped.
fn settle(d: &mut crate::app::drawer::tests::DrawerApp) {
    let (_, moved) = d.app.auto_dragged.as_mut().expect("a drag with auto on");
    *moved -= AUTO_DRAG_SETTLE;
}

#[test]
fn the_kindles_level_is_taken_in_with_warmth_unchanged_and_never_written_back() {
    let mut d = ambient_app();
    d.app.on_auto_light(at(8));
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 8, warmth: Some(4) }));
    assert_eq!(d.app.light_request(), None, "a write would compete with powerd");
}

#[test]
fn a_level_moves_an_open_drawers_slider_and_refreshes_only_its_row() {
    let mut d = ambient_app();
    tap(&mut d.app, Point::new(300, 600));
    let row = d.app.drawer.as_ref().unwrap().layout().sliders[0];
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), Some(12.0));
    d.app.frame();
    d.app.on_auto_light(at(8));
    assert!(d.app.needs_redraw);
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), Some(8.0));
    let updates = d.app.frame();
    // The frame diff refreshes what moved (the knob, the fill, the value)
    // with Ui, in tiles at the row: less than the row itself.
    assert!(!updates.is_empty());
    for u in &updates {
        assert_eq!(u.mode, RefreshMode::Ui, "{updates:?}");
        assert!(u.rect.intersect(&row).is_some() && u.rect.h <= row.h, "at the row {row:?}: {updates:?}");
    }
    let area: i64 = updates.iter().map(|u| i64::from(u.rect.w) * i64::from(u.rect.h)).sum();
    assert!(area < i64::from(row.w) * i64::from(row.h), "tighter than the row {row:?}: {updates:?}");
}

#[test]
fn levels_asleep_off_or_without_a_frontlight_do_nothing() {
    let twelve = Some(Frontlight { brightness: 12, warmth: Some(4) });
    let mut d = ambient_app();
    d.app.set_auto_brightness(false);
    d.app.on_auto_light(at(8));
    assert_eq!(d.app.frontlight, twelve, "off");

    let mut d = ambient_app();
    d.app.on_sleep();
    d.app.on_auto_light(at(8));
    assert_eq!(d.app.frontlight, twelve, "asleep: a queued sample is dropped");
    d.app.on_wake();
    d.app.on_auto_light(at(8));
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 8, warmth: Some(4) }));

    let mut d = drawer_app(true, true);
    d.app.set_auto_brightness(true);
    d.app.on_auto_light(at(8));
    assert_eq!(d.app.frontlight, None, "no frontlight reading yet");
}

#[test]
fn drags_leave_auto_on_and_switching_the_light_by_its_label_turns_it_off() {
    let mut d = ambient_app();
    let store = d.store.clone();
    store.update_settings(|s| s.auto_brightness = true).unwrap();
    tap(&mut d.app, Point::new(300, 600));
    d.app.on_auto_light(at(8));
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 8, warmth: Some(4) }));
    assert!(d.app.auto_brightness());

    // Warmth drag: carries the new brightness, so auto stays on. (Inside the
    // Warmth slider's own rect, right of its knob.)
    let warmth = d.app.drawer.as_ref().unwrap().slider_rects().1.expect("warmth slider");
    let mid = Point::new(warmth.x + warmth.w * 3 / 4, warmth.center().y);
    d.app.on_gesture(Gesture::Down(mid));
    let after_warmth = d.app.frontlight.unwrap();
    assert_ne!(after_warmth.warmth, Some(4), "the touch moved the warmth slider");
    assert_eq!(after_warmth.brightness, 8, "the slider follows auto, so warmth keeps its level");
    assert!(d.app.auto_brightness(), "warmth-only drag leaves auto on");
    assert!(store.settings().auto_brightness);
    assert_eq!(d.app.auto_brightness_request(), None);
    d.app.on_gesture(Gesture::Tap(mid));
    assert!(d.app.auto_brightness());
    assert_eq!(d.app.auto_level_request(), None, "nor is the brightness written");

    // Brightness drag: the platform gets the level, and auto stays on.
    let light = d.app.drawer.as_ref().unwrap().slider_rects().0.expect("light slider");
    let right = Point::new(light.x + light.w * 3 / 4, light.center().y);
    d.app.on_gesture(Gesture::Down(right));
    let after_light = d.app.frontlight.unwrap();
    assert!(after_light.brightness > 8, "{after_light:?}");
    assert_eq!(d.app.auto_level_request(), Some(after_light.brightness));
    d.app.on_gesture(Gesture::Tap(right));
    assert!(d.app.auto_brightness() && store.settings().auto_brightness, "a brightness drag leaves auto on");
    assert_eq!(d.app.auto_brightness_request(), None);
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(true));

    // The word Light switches the light off, and auto with it.
    d.app.light_request();
    let row = d.app.drawer.as_ref().unwrap().layout().sliders[0];
    tap(&mut d.app, Point::new(row.x + (light.x - row.x) / 2, row.center().y));
    assert_eq!(d.app.light_request().map(|l| l.brightness), Some(0));
    assert!(!d.app.auto_brightness());
    assert!(!store.settings().auto_brightness, "saved off");
    assert_eq!(d.app.auto_brightness_request(), Some(false), "the platform is told");
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false), "and the button turned off in place");
}

#[test]
fn a_level_while_the_light_slider_is_held_does_nothing() {
    let mut d = ambient_app();
    tap(&mut d.app, Point::new(300, 600));
    // Press on the slider (held, even without moving: the press alone is a
    // drag).
    let light = d.app.drawer.as_ref().unwrap().slider_rects().0.expect("light slider");
    let p = Point::new(light.x + light.w * 3 / 4, light.center().y);
    d.app.on_gesture(Gesture::Down(p));
    assert!(d.app.drawer.as_ref().unwrap().light_dragging());
    let before = d.app.frontlight;
    let slider_before = d.app.drawer.as_ref().unwrap().light_value();
    d.app.on_auto_light(at(3));
    assert_eq!(d.app.frontlight, before, "the level doesn't move under the thumb");
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), slider_before);
    d.app.on_gesture(Gesture::Tap(p));
    d.app.on_auto_light(at(3));
    assert_eq!(d.app.frontlight, before, "nor just after: it may be from before the drag");
    settle(&mut d);
    d.app.on_auto_light(at(3));
    assert_eq!(d.app.frontlight.map(|l| l.brightness), Some(3), "then it does");
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), Some(3.0), "and the slider follows");
}

#[test]
fn the_auto_button_tap_saves_and_requests_the_platform() {
    let mut d = ambient_app();
    let store = d.store.clone();
    // Start off: the button shows off.
    d.app.set_auto_brightness(false);
    store.update_settings(|s| s.auto_brightness = false).unwrap();
    tap(&mut d.app, Point::new(300, 600));
    let button = d.app.drawer.as_ref().unwrap().auto_button_rect().expect("sensor: button shows");
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false));
    // Tap on: saved and the platform told.
    tap(&mut d.app, button.center());
    assert!(d.app.auto_brightness());
    assert!(store.settings().auto_brightness, "saved on");
    assert_eq!(d.app.auto_brightness_request(), Some(true), "the platform is told");
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(true));
    d.app.on_auto_light(at(8));
    // Tap off: saved off, platform told, drawer stays open.
    tap(&mut d.app, button.center());
    assert!(!d.app.auto_brightness());
    assert!(!store.settings().auto_brightness, "saved off");
    assert_eq!(d.app.auto_brightness_request(), Some(false));
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false));
    assert!(d.app.drawer.is_some(), "the drawer stays open");
    // The light moved after the last sample: its last level still lands, once.
    d.app.on_light_level(10);
    assert_eq!(d.app.frontlight.map(|l| l.brightness), Some(10));
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), Some(10.0));
    d.app.on_light_level(11);
    assert_eq!(d.app.frontlight.map(|l| l.brightness), Some(10));
    // Off again, then dragged before the level arrives: the drag's own stays.
    tap(&mut d.app, button.center());
    tap(&mut d.app, button.center());
    assert!(!d.app.auto_brightness());
    let light = d.app.drawer.as_ref().unwrap().slider_rects().0.expect("light slider");
    let p = Point::new(light.x + light.w * 3 / 4, light.center().y);
    d.app.on_gesture(Gesture::Down(p));
    d.app.on_gesture(Gesture::Tap(p));
    assert_eq!(d.app.auto_level_request(), None, "auto is off: an ordinary level");
    let dragged = d.app.frontlight;
    d.app.on_light_level(8);
    assert_eq!(d.app.frontlight, dragged);
}

#[test]
fn a_kindle_that_refuses_auto_brightness_turns_the_button_off_with_a_message() {
    let mut d = ambient_app();
    d.store.update_settings(|s| s.auto_brightness = true).unwrap();
    tap(&mut d.app, Point::new(300, 600));
    d.app.on_auto_brightness_refused();
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false));
    assert!(!d.store.settings().auto_brightness, "saved off");
    assert_eq!(d.app.auto_brightness_request(), Some(false));
    assert!(d.app.toast.is_some());
}

#[test]
fn a_drawer_opened_before_the_startup_reading_gets_the_auto_button_showing_the_apps_state() {
    // Auto on in the app but not in the saved settings (as after a failed
    // save): the button shows what the app does.
    let mut d = drawer_app(true, true);
    d.app.set_auto_brightness(true);
    tap(&mut d.app, Point::new(300, 600));
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), None, "no probe yet: no button");
    d.app.set_initial_frontlight(StartupLight {
        light: Some(Frontlight { brightness: 12, warmth: Some(4) }),
        sensor: true,
    });
    let drawer = d.app.drawer.as_ref().unwrap();
    assert!(drawer.auto_button_rect().is_some(), "the probe landed: the button shows");
    assert_eq!(drawer.auto_brightness_on(), Some(true));
    // Reopened, it still shows the app's state, not the saved one.
    d.app.drawer = None;
    tap(&mut d.app, Point::new(300, 600));
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(true));
}
