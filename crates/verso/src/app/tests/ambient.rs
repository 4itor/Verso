//! Auto brightness in the app: a reading becomes a light request with
//! warmth unchanged and moves an open drawer's slider; readings while
//! asleep, off, or without a frontlight do nothing; after an auto change a
//! warmth drag leaves auto on and a brightness drag turns it off.

use super::*;
use crate::platform::{Frontlight, StartupLight};

fn ambient_app() -> crate::app::drawer::tests::DrawerApp {
    let mut d = drawer_app(true, true);
    d.app.set_initial_frontlight(StartupLight {
        light: Some(Frontlight { brightness: 12, warmth: Some(4) }),
        sensor: true,
    });
    d.app.set_auto_brightness(true);
    d
}

#[test]
fn a_reading_becomes_a_light_request_with_warmth_unchanged() {
    let mut d = ambient_app();
    // First reading applies at once: dim's 8 on the default 0..=24 range.
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 8, warmth: Some(4) }));
    assert_eq!(d.app.light_request(), Some(Frontlight { brightness: 8, warmth: Some(4) }));
    // The next reading in the same bucket holds the level.
    d.app.on_ambient(60);
    assert_eq!(d.app.light_request(), None);
}

#[test]
fn a_reading_moves_an_open_drawers_slider_and_refreshes_only_its_row() {
    let mut d = ambient_app();
    tap(&mut d.app, Point::new(300, 600));
    let row = d.app.drawer.as_ref().unwrap().layout().sliders[0];
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), Some(12.0));
    d.app.frame();
    d.app.on_ambient(50);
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
fn readings_asleep_off_or_without_a_frontlight_do_nothing() {
    // Off: the follower never runs.
    let mut d = drawer_app(true, true);
    d.app.set_initial_frontlight(StartupLight {
        light: Some(Frontlight { brightness: 12, warmth: Some(4) }),
        sensor: true,
    });
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 12, warmth: Some(4) }));
    assert_eq!(d.app.light_request(), None);

    let mut d = ambient_app();
    // Asleep: a queued reading is dropped (and the writer was reset at sleep).
    d.app.on_sleep();
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 12, warmth: Some(4) }));
    d.app.on_wake();
    // Waking resets the follower: the first real reading applies at once.
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 8, warmth: Some(4) }));

    // No frontlight reading yet: nothing to set.
    let mut d = drawer_app(true, true);
    d.app.set_auto_brightness(true);
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight, None);
    assert_eq!(d.app.light_request(), None);
}

#[test]
fn after_an_auto_change_a_warmth_drag_leaves_auto_on_and_a_brightness_drag_turns_it_off() {
    let mut d = ambient_app();
    let store = d.store.clone();
    store.update_settings(|s| s.auto_brightness = true).unwrap();
    tap(&mut d.app, Point::new(300, 600));
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight, Some(Frontlight { brightness: 8, warmth: Some(4) }));
    assert!(d.app.auto_brightness());
    d.app.light_request();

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

    // Brightness drag: turns auto off, saves it, and tells the platform.
    let light = d.app.drawer.as_ref().unwrap().slider_rects().0.expect("light slider");
    let right = Point::new(light.x + light.w * 3 / 4, light.center().y);
    d.app.on_gesture(Gesture::Down(right));
    let after_light = d.app.frontlight.unwrap();
    assert!(after_light.brightness > 8, "{after_light:?}");
    assert!(!d.app.auto_brightness(), "a brightness drag turns auto off");
    assert!(!store.settings().auto_brightness, "saved off");
    assert_eq!(d.app.auto_brightness_request(), Some(false), "the platform is told");
    d.app.on_gesture(Gesture::Tap(right));
}

#[test]
fn a_reading_while_the_light_slider_is_held_does_nothing() {
    let mut d = ambient_app();
    tap(&mut d.app, Point::new(300, 600));
    // Press on the slider (held, even without moving: the press alone is a
    // drag; it also turns auto off, as a brightness drag does, so on again).
    let light = d.app.drawer.as_ref().unwrap().slider_rects().0.expect("light slider");
    let p = Point::new(light.x + light.w * 3 / 4, light.center().y);
    d.app.on_gesture(Gesture::Down(p));
    assert!(d.app.drawer.as_ref().unwrap().light_dragging());
    d.app.set_auto_brightness(true);
    d.app.light_request(); // the press's own request, drained
    let before = d.app.frontlight;
    let slider_before = d.app.drawer.as_ref().unwrap().light_value();
    d.app.on_ambient(3);
    assert_eq!(d.app.frontlight, before, "the light doesn't move under the thumb");
    assert_eq!(d.app.drawer.as_ref().unwrap().light_value(), slider_before);
    assert_eq!(d.app.light_request(), None);
    d.app.on_gesture(Gesture::Tap(p));
    // Released: the next reading applies (the follower is still fresh, the
    // held one didn't consume the start) and the slider follows it.
    d.app.on_ambient(3);
    assert_ne!(d.app.frontlight, before, "after release a reading applies");
    assert_eq!(
        d.app.drawer.as_ref().unwrap().light_value(),
        d.app.frontlight.map(|l| f32::from(l.brightness)),
        "and the slider follows"
    );
}

#[test]
fn the_auto_button_tap_saves_resets_and_requests_the_platform() {
    let mut d = ambient_app();
    let store = d.store.clone();
    // Start off: the button shows off.
    d.app.set_auto_brightness(false);
    store.update_settings(|s| s.auto_brightness = false).unwrap();
    tap(&mut d.app, Point::new(300, 600));
    let button = d.app.drawer.as_ref().unwrap().auto_button_rect().expect("sensor: button shows");
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false));
    // A reading while off does nothing (so the follower is primed only by the tap).
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight.map(|l| l.brightness), Some(12));
    // Tap on: saved, platform told, follower reset (first reading applies at once).
    tap(&mut d.app, button.center());
    assert!(d.app.auto_brightness());
    assert!(store.settings().auto_brightness, "saved on");
    assert_eq!(d.app.auto_brightness_request(), Some(true), "the platform is told");
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(true));
    d.app.on_ambient(50);
    assert_eq!(d.app.frontlight.map(|l| l.brightness), Some(8), "first reading jumps (dim)");
    // Tap off: saved off, platform told, drawer stays open.
    tap(&mut d.app, button.center());
    assert!(!d.app.auto_brightness());
    assert!(!store.settings().auto_brightness, "saved off");
    assert_eq!(d.app.auto_brightness_request(), Some(false));
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false));
    assert!(d.app.drawer.is_some(), "the drawer stays open");
    // A brightness drag turns the button off in the open drawer.
    tap(&mut d.app, button.center());
    assert!(d.app.auto_brightness());
    d.app.auto_brightness_request();
    let light = d.app.drawer.as_ref().unwrap().slider_rects().0.expect("light slider");
    let p = Point::new(light.x + light.w * 3 / 4, light.center().y);
    d.app.on_gesture(Gesture::Down(p));
    assert!(!d.app.auto_brightness(), "the drag turned auto off");
    assert_eq!(d.app.drawer.as_ref().unwrap().auto_brightness_on(), Some(false), "and the button turned off in place");
    d.app.on_gesture(Gesture::Tap(p));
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
