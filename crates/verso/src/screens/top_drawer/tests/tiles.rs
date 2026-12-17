//! Tiles: which show, their states and actions, the rotation panel,
//! closing, the light sliders and drawing.

use super::*;
use crate::screens::settings::PageId;

#[test]
fn saved_tiles_show_in_their_order_and_ask_for_their_actions() {
    let (t, mut d) = drawer(net(Some(true), false));
    d.chosen = vec![Tile::Report, Tile::Bluetooth, Tile::Sleep, Tile::Wifi, Tile::Exit, Tile::Settings];
    d.place(&t);
    // No Bluetooth reading: its tile stays out.
    assert_eq!(d.tile_kinds(), [Tile::Report, Tile::Sleep, Tile::Wifi, Tile::Exit, Tile::Settings]);
    assert_eq!(d.layout().tiles.len(), 5);
    let (report, sleep) = (tile_at(&d, Tile::Report), tile_at(&d, Tile::Sleep));
    assert!(report.y == sleep.y && report.x < sleep.x, "in reading order");
    assert_eq!(tap_tile(&mut d, Tile::Sleep), Some(DrawerEvent::Sleep));
    assert_eq!(tap_tile(&mut d, Tile::Exit), Some(DrawerEvent::Exit));
    assert_eq!(tap_tile(&mut d, Tile::Report), Some(DrawerEvent::Report));
    let mut canvas = Canvas::new(1272, 1696);
    let (mut text, mut icons, mut hints) = (TextRenderer::new(), IconRenderer::default(), Vec::new());
    d.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
    // Every tile, Bluetooth and Sync found: past the cap, the last ones
    // before Settings give way.
    d.chosen = crate::store::fix_drawer_tiles(Tile::ALL);
    d.sync = true;
    d.set_net(&t, NetState { bluetooth: Some(false), ..net(Some(true), false) }, Instant::now());
    let kinds = d.tile_kinds();
    assert_eq!(kinds.len(), MAX_DRAWER_TILES);
    let last = MAX_DRAWER_TILES - 1;
    assert_eq!(
        (kinds[0], kinds[1], kinds[last - 1], kinds[last]),
        (Tile::Wifi, Tile::Bluetooth, Tile::Sleep, Tile::Settings)
    );
    assert!(!kinds.contains(&Tile::About), "About, the last before Settings, gives way");
    assert_eq!(d.layout().tiles.len(), MAX_DRAWER_TILES);
}

#[test]
fn ssh_tile_is_always_shown_and_stays_when_the_server_stops() {
    let (t, mut d) = drawer(net(Some(true), false));
    assert_eq!(
        d.tile_kinds(),
        [Tile::Wifi, Tile::Ssh, Tile::DarkMode, Tile::Orientation, Tile::Refresh, Tile::Transfer, Tile::Settings]
    );
    assert_eq!(d.tile_view(Tile::Transfer, L10n::default()).2, "Transfer");
    let height = d.rect().h;
    d.set_net(&t, net(Some(true), true), Instant::now());
    assert_eq!(d.tile_kinds().len(), 7);
    assert_eq!(d.rect().h, height);
    d.set_net(&t, net(Some(true), false), Instant::now());
    assert_eq!(d.tile_kinds().len(), 7);
}

#[test]
fn device_only_tiles_appear_only_on_devices_with_them() {
    let l10n = L10n::default();
    let (t, mut d) = drawer(net(Some(true), false));
    assert!(!d.tile_kinds().contains(&Tile::Bluetooth));
    d.set_net(&t, NetState { bluetooth: Some(false), ..net(Some(true), false) }, Instant::now());
    assert_eq!(d.tile_kinds()[..3], [Tile::Wifi, Tile::Bluetooth, Tile::Ssh]);
    assert_eq!(d.layout().tiles.len(), 8);
    assert_eq!(tap_tile(&mut d, Tile::Bluetooth), Some(DrawerEvent::Bluetooth(true)));
    let pending = NetState { bluetooth: Some(false), bluetooth_pending: Some(true), ..net(Some(true), false) };
    d.set_net(&t, pending, Instant::now());
    assert_eq!(d.tile_view(Tile::Bluetooth, l10n).0, TileState::Pending);
    assert_eq!(tap_tile(&mut d, Tile::Bluetooth), None, "turning on ignores taps");
    let pending = NetState { bluetooth: Some(true), bluetooth_pending: Some(false), ..net(Some(true), false) };
    d.set_net(&t, pending, Instant::now());
    let view = d.tile_view(Tile::Bluetooth, l10n);
    assert_eq!((view.0, view.3.as_ref()), (TileState::Off, "Off"), "turning off shows as off at once");
    assert_eq!(tap_tile(&mut d, Tile::Bluetooth), Some(DrawerEvent::Bluetooth(true)));
    // Page turn animation: saved, but shown only where the display can.
    d.chosen = vec![Tile::Wifi, Tile::PageAnimation, Tile::Settings];
    d.place(&t);
    assert_eq!(d.tile_kinds(), [Tile::Wifi, Tile::Settings]);
    let mut d = d.with_page_animation(&t, Some(false));
    assert_eq!(d.tile_kinds(), [Tile::Wifi, Tile::PageAnimation, Tile::Settings]);
    assert_eq!(
        d.tile_view(Tile::PageAnimation, l10n),
        (TileState::Off, Icon::BookOpen, "Animation".into(), "Off".into())
    );
    assert_eq!(tap_tile(&mut d, Tile::PageAnimation), Some(DrawerEvent::PageAnimation(true)));
    assert_eq!(d.tile_view(Tile::PageAnimation, l10n).0, TileState::On, "switches at once");
    d.set_page_animation(false);
    assert_eq!(d.tile_view(Tile::PageAnimation, l10n).0, TileState::Off, "back after a failed save");
    // Swap page buttons: only with page buttons.
    d.chosen = vec![Tile::SwapPageButtons, Tile::Settings];
    d.place(&t);
    assert_eq!(d.tile_kinds(), [Tile::Settings]);
    let mut d = d.with_swap_page_buttons(&t, Some(false));
    assert_eq!(
        d.tile_view(Tile::SwapPageButtons, l10n),
        (TileState::Off, Icon::Sort, "Swap keys".into(), "Off".into())
    );
    assert_eq!(tap_tile(&mut d, Tile::SwapPageButtons), Some(DrawerEvent::SwapPageButtons(true)));
    assert_eq!(d.tile_view(Tile::SwapPageButtons, l10n).0, TileState::On);
}

#[test]
fn tile_states_follow_wifi_ssh_and_orientation() {
    let l10n = L10n::default();
    let (_, mut d) = drawer(net(None, false));
    d.net.probing = true;
    assert_eq!(d.tile_view(Tile::Wifi, l10n).0, TileState::Off);
    assert_eq!(d.tile_view(Tile::Wifi, l10n).3, "Checking…");
    d.net.probing = false;
    assert_eq!(d.tile_view(Tile::Wifi, l10n).3, "Unknown");
    d.net = net(Some(false), false);
    assert_eq!((d.tile_view(Tile::Wifi, l10n).0, d.tile_view(Tile::Wifi, l10n).3.as_ref()), (TileState::Off, "Off"));
    d.net.wifi_pending = Some(true);
    assert_eq!(
        (d.tile_view(Tile::Wifi, l10n).0, d.tile_view(Tile::Wifi, l10n).3.as_ref()),
        (TileState::Pending, "Turning on…")
    );
    d.net = net(Some(true), false);
    assert_eq!((d.tile_view(Tile::Wifi, l10n).0, d.tile_view(Tile::Wifi, l10n).3.as_ref()), (TileState::On, "On"));
    d.net.wifi_pending = Some(false);
    assert_eq!(d.tile_view(Tile::Wifi, l10n).3, "Turning off…");
    assert_eq!((d.tile_view(Tile::Ssh, l10n).0, d.tile_view(Tile::Ssh, l10n).3.as_ref()), (TileState::Off, "Off"));
    d.net.ssh_pending = Some(true);
    assert_eq!(
        (d.tile_view(Tile::Ssh, l10n).0, d.tile_view(Tile::Ssh, l10n).3.as_ref()),
        (TileState::Pending, "Starting…")
    );
    d.net = net(Some(true), true);
    assert_eq!(
        (d.tile_view(Tile::Ssh, l10n).0, d.tile_view(Tile::Ssh, l10n).3.as_ref()),
        (TileState::On, "On · :2222")
    );
    d.net.ssh_pending = Some(false);
    assert_eq!(d.tile_view(Tile::Ssh, l10n).3, "Stopping…");
    assert_eq!(d.tile_view(Tile::DarkMode, l10n), (TileState::Off, Icon::Moon, "Dark mode".into(), "Off".into()));
    d.dark = true;
    assert_eq!(d.tile_view(Tile::DarkMode, l10n), (TileState::On, Icon::Moon, "Dark mode".into(), "On".into()));
    assert_eq!(d.tile_view(Tile::Orientation, l10n).0, TileState::Off);
    assert_eq!(d.tile_view(Tile::Orientation, l10n).1, Icon::Portrait);
    assert_eq!(d.tile_view(Tile::Orientation, l10n).3, "Portrait");
    for (o, icon, name) in [
        (Orientation::Landscape, Icon::Landscape, "Landscape"),
        (Orientation::PortraitFlipped, Icon::Portrait, "Upside down"),
        (Orientation::LandscapeFlipped, Icon::Landscape, "Landscape left"),
    ] {
        d.orientation = o;
        assert_eq!(d.tile_view(Tile::Orientation, l10n), (TileState::Off, icon, "Orientation".into(), name.into()));
    }
    assert_eq!(d.tile_view(Tile::Refresh, l10n).0, TileState::Off);
}

#[test]
fn status_strip_names_the_ssh_address_while_it_runs() {
    let l10n = L10n::default();
    let (_, mut d) = drawer(net(Some(true), false));
    assert_eq!(d.net_note(l10n), None);
    d.net = net(Some(true), true);
    assert_eq!(d.net_note(l10n).as_deref(), Some("verso-2.local · 10.0.0.2"));
    d.net.ssh.hostname = None;
    assert_eq!(d.net_note(l10n).as_deref(), Some("10.0.0.2"));
    d.net.ssh.address = None;
    assert_eq!(d.net_note(l10n).as_deref(), Some("Waiting for Wi-Fi…"));
    d.net.wifi = Some(false);
    assert_eq!(d.net_note(l10n).as_deref(), Some("Wi-Fi is off"));
}

#[test]
fn orientation_tile_opens_the_rotation_panel_whose_arrows_turn_the_screen() {
    use crate::platform::Edge;
    let (t, mut d) = drawer(net(Some(true), false));
    let tiles = d.rect();
    assert_eq!(tap_tile(&mut d, Tile::Orientation), None, "opens the panel, no event");
    let left = d.rotation_arrow(Edge::Left).expect("panel open");
    assert!(left.w >= t.target && left.h >= t.target);
    assert_eq!(d.rect(), tiles, "portrait: in the tiles' place");
    // Tiles don't take taps under the panel; back returns to them.
    let back = d.rotation_back().unwrap();
    assert_eq!(tap(&mut d, back.center()), None);
    assert_eq!(d.rotation_arrow(Edge::Left), None);
    assert_eq!(tap_tile(&mut d, Tile::Orientation), None);
    assert_eq!(tap(&mut d, left.center()), Some(DrawerEvent::Orientation(Orientation::Landscape)));
    // From upside-down landscape, the bottom edge turns it to Landscape.
    d.orientation = Orientation::LandscapeFlipped;
    d.place(&t);
    let bottom = d.rotation_arrow(Edge::Bottom).unwrap();
    assert_eq!(tap(&mut d, bottom.center()), Some(DrawerEvent::Orientation(Orientation::Landscape)));
    // Landscape's single row of tiles makes room for the picker, and the
    // panel ends above the handle.
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1696, 1272);
    let mut l = DrawerLayout::new(&t, screen, 2, 7, false, false, false);
    let closed = l.clone();
    l.show_rotation(true, screen);
    assert!(l.rotation.h >= RotationPicker::size(&t).1 && l.rotation.bottom() < l.handle.y);
    assert!(l.panel.h > closed.panel.h);
    l.show_rotation(false, screen);
    assert_eq!(l, closed);
}

#[test]
fn tiles_ask_for_their_actions_and_pending_tiles_ignore_taps() {
    let (t, mut d) = drawer(net(Some(false), false));
    assert_eq!(tap_tile(&mut d, Tile::Wifi), Some(DrawerEvent::Wifi(true)));
    assert_eq!(tap_tile(&mut d, Tile::Ssh), Some(DrawerEvent::Ssh(true)));
    assert_eq!(tap_tile(&mut d, Tile::DarkMode), Some(DrawerEvent::DarkMode(true)));
    d.dark = true;
    assert_eq!(tap_tile(&mut d, Tile::DarkMode), Some(DrawerEvent::DarkMode(false)));
    assert_eq!(tap_tile(&mut d, Tile::Refresh), Some(DrawerEvent::Refresh));
    assert_eq!(tap_tile(&mut d, Tile::Transfer), Some(DrawerEvent::Transfer));
    assert_eq!(tap_tile(&mut d, Tile::Settings), Some(DrawerEvent::Settings));
    d.net.wifi_pending = Some(true);
    d.net.ssh_pending = Some(true);
    assert_eq!(tap_tile(&mut d, Tile::Wifi), None, "a switch in flight ignores taps");
    assert_eq!(tap_tile(&mut d, Tile::Ssh), None);
    d.net = net(None, false);
    d.net.probing = true;
    assert_eq!(tap_tile(&mut d, Tile::Wifi), None, "still checking");
    d.net.probing = false;
    assert_eq!(tap_tile(&mut d, Tile::Wifi), Some(DrawerEvent::Probe), "unreadable: read again");
    d.net = net(Some(true), true);
    assert_eq!(tap_tile(&mut d, Tile::Wifi), Some(DrawerEvent::Wifi(false)));
    assert_eq!(tap_tile(&mut d, Tile::Ssh), Some(DrawerEvent::Ssh(false)));
    d.net = net(Some(true), false);
    d.net.ssh.unavailable = Some(crate::platform::ssh::Unavailable::NotInstalled);
    assert_eq!(tap_tile(&mut d, Tile::Ssh), None);
    // A switch finishing under a held press doesn't turn a dashed tile live.
    d.net = net(Some(false), false);
    d.net.wifi_pending = Some(true);
    let p = tile_at(&d, Tile::Wifi);
    d.on_gesture(&Gesture::Down(p));
    d.net.wifi_pending = None;
    assert_eq!(d.on_gesture(&Gesture::Tap(p)), None, "acts on the state at Down");
    assert_eq!(tap_tile(&mut d, Tile::Wifi), Some(DrawerEvent::Wifi(true)), "the next press is live");
    // Sliding off a tile cancels it.
    let p = tile_at(&d, Tile::Refresh);
    d.on_gesture(&Gesture::Down(p));
    d.on_gesture(&Gesture::Move(Point::new(p.x + 200, p.y)));
    assert_eq!(d.on_gesture(&Gesture::Cancel(Point::new(p.x + 200, p.y))), None);
    // About is opt-in, so it is tapped only once it has been chosen.
    d.chosen = vec![Tile::About, Tile::Settings];
    d.place(&t);
    assert_eq!(tap_tile(&mut d, Tile::About), Some(DrawerEvent::OpenSettings(PageId::About)));
}

#[test]
fn a_long_press_opens_the_tiles_page_and_the_lift_does_nothing() {
    let (t, mut d) = drawer(net(Some(false), false));
    // Every tile can show.
    d.net.bluetooth = Some(false);
    d.page_animation = Some(false);
    d.swap_page_buttons = Some(false);
    d.sync = true;
    for tile in Tile::ALL {
        d.chosen = if tile == Tile::Settings { vec![tile] } else { vec![tile, Tile::Settings] };
        d.place(&t);
        let p = tile_at(&d, tile);
        assert_eq!(d.on_gesture(&Gesture::Down(p)), None);
        let opened = tile.settings_page().map(DrawerEvent::OpenSettings);
        assert_eq!(d.on_gesture(&Gesture::LongPress(p)), opened, "{tile:?}");
        assert_eq!(d.on_gesture(&Gesture::End(p)), None, "{tile:?}: the lift does nothing");
        assert!(!d.rotation_open, "{tile:?}: no rotation panel");
        assert_eq!((d.page_animation, d.swap_page_buttons), (Some(false), Some(false)), "{tile:?}: not switched");
    }
    assert_eq!(Tile::DarkMode.settings_page(), Some(PageId::DarkMode));
    // A switch in flight ignores taps, not the way to its settings.
    d.chosen = vec![Tile::Wifi, Tile::Settings];
    d.place(&t);
    d.net.wifi_pending = Some(true);
    let p = tile_at(&d, Tile::Wifi);
    d.on_gesture(&Gesture::Down(p));
    assert_eq!(d.on_gesture(&Gesture::LongPress(p)), Some(DrawerEvent::OpenSettings(PageId::Wifi)));
}

#[test]
fn swipe_up_and_taps_below_close_but_taps_on_the_panel_do_not() {
    let (_, mut d) = drawer(net(Some(true), false));
    let panel = d.rect();
    assert_eq!(tap(&mut d, Point::new(600, panel.bottom() + 200)), Some(DrawerEvent::Close));
    let (status, handle) = (d.layout().status.center().y, d.layout().handle.y);
    assert_eq!(tap(&mut d, Point::new(600, status)), None);
    assert_eq!(tap(&mut d, Point::new(600, handle)), None);
    let up = |from: Point| Gesture::Swipe { dir: Direction::Up, from, to: Point::new(from.x, 10) };
    for from in [Point::new(600, panel.bottom() - 20), Point::new(600, panel.bottom() + 300)] {
        d.on_gesture(&Gesture::Down(from));
        assert_eq!(d.on_gesture(&up(from)), Some(DrawerEvent::Close), "from {from:?}");
    }
    let from = Point::new(600, 50);
    d.on_gesture(&Gesture::Down(from));
    let down = Gesture::Swipe { dir: Direction::Down, from, to: Point::new(600, 900) };
    assert_eq!(d.on_gesture(&down), None, "pulling down again does nothing");
}

#[test]
fn light_sliders_drag_and_report_the_frontlight() {
    let (t, mut d) = drawer(net(Some(true), false));
    let light = row_parts(&t, d.layout().sliders[0], false).slider;
    let warmth = row_parts(&t, d.layout().sliders[1], false).slider;
    let right = Point::new(light.right() - 2, light.center().y);
    assert_eq!(
        d.on_gesture(&Gesture::Down(right)),
        Some(DrawerEvent::Light(Frontlight { brightness: 24, warmth: Some(6) }))
    );
    let left = Point::new(light.x + 2, light.center().y);
    assert_eq!(
        d.on_gesture(&Gesture::Move(left)),
        Some(DrawerEvent::Light(Frontlight { brightness: 0, warmth: Some(6) }))
    );
    // Lifting with an upward flick finishes the drag; it doesn't close.
    let lift = Gesture::Swipe { dir: Direction::Up, from: right, to: Point::new(left.x, 10) };
    assert_eq!(d.on_gesture(&lift), Some(DrawerEvent::Light(Frontlight { brightness: 0, warmth: Some(6) })));
    // Swiping up across a slider puts the light back and closes the drawer.
    let above = Point::new(right.x, right.y - 60);
    d.on_gesture(&Gesture::Down(right));
    let back = Some(DrawerEvent::Light(Frontlight { brightness: 0, warmth: Some(6) }));
    assert_eq!(d.on_gesture(&Gesture::Move(above)), back);
    let swipe = Gesture::Swipe { dir: Direction::Up, from: right, to: Point::new(right.x, 10) };
    assert_eq!(d.on_gesture(&swipe), Some(DrawerEvent::Close));
    let mid = Point::new(warmth.center().x, warmth.center().y);
    assert_eq!(
        d.on_gesture(&Gesture::Down(mid)),
        Some(DrawerEvent::Light(Frontlight { brightness: 0, warmth: Some(12) }))
    );
    assert_eq!(
        d.on_gesture(&Gesture::Tap(mid)),
        Some(DrawerEvent::Light(Frontlight { brightness: 0, warmth: Some(12) }))
    );
}

#[test]
fn a_tap_on_a_slider_label_switches_it_off_and_back_on() {
    let (t, mut d) = drawer(net(Some(true), false));
    let label = |d: &TopDrawer, i: usize| row_parts(&t, d.layout().sliders[i], false).label.center();
    let levels = |brightness, warmth| Frontlight { brightness, warmth: Some(warmth) };
    let light = |brightness, warmth| Some(DrawerEvent::LightSwitch(levels(brightness, warmth)));
    let warm = |brightness, warmth| Some(DrawerEvent::Light(levels(brightness, warmth)));
    let (l, w) = (label(&d, 0), label(&d, 1));
    assert_eq!(tap(&mut d, l), light(0, 6));
    assert_eq!(tap(&mut d, w), warm(0, 0), "Warmth switches on its own");
    assert_eq!(tap(&mut d, l), light(12, 0));
    assert_eq!(tap(&mut d, w), warm(12, 6));
    // A level left by a drag is what comes back, even after dragging to 0.
    let track = row_parts(&t, d.layout().sliders[0], false).slider;
    let (right, left) = (Point::new(track.right() - 2, track.center().y), Point::new(track.x + 2, track.center().y));
    d.on_gesture(&Gesture::Down(right));
    d.on_gesture(&Gesture::Tap(right));
    d.on_gesture(&Gesture::Down(left));
    d.on_gesture(&Gesture::Tap(left));
    assert_eq!(tap(&mut d, l), light(24, 6));
    assert_eq!(d.changed_on_levels(), Some(KeptLight { brightness: 24, warmth: Some(6) }));
    // Opening at 0: the saved levels, or half the range without them.
    let off = Frontlight { brightness: 0, warmth: Some(0) };
    let open = |saved| {
        let d = TopDrawer::new(
            &t,
            Rect::new(0, 0, 1272, 1696),
            Orientation::Portrait,
            false,
            Some(off),
            LightRange::default(),
            net(Some(true), false),
            LEGACY_DRAWER_TILES.to_vec(),
            None,
            Instant::now(),
            crate::i18n::L10n::english(),
        );
        d.with_on_levels(saved)
    };
    let saved = KeptLight { brightness: 7, warmth: Some(3) };
    let mut d = open(Some(saved));
    assert_eq!(d.changed_on_levels(), None, "unchanged levels aren't saved again");
    assert_eq!(tap(&mut d, l), light(7, 0));
    assert_eq!(tap(&mut d, w), warm(7, 3));
    let mut d = open(None);
    assert_eq!(tap(&mut d, l), light(12, 0));
}

#[test]
fn light_sliders_follow_the_model_range() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let range = LightRange { brightness: 10, warmth: 5 };
    let mut d = TopDrawer::new(
        &t,
        screen,
        Orientation::Portrait,
        false,
        Some(LIGHT),
        range,
        net(Some(true), false),
        LEGACY_DRAWER_TILES.to_vec(),
        None,
        Instant::now(),
        crate::i18n::L10n::english(),
    );
    let light = row_parts(&t, d.layout().sliders[0], false).slider;
    let warmth = row_parts(&t, d.layout().sliders[1], false).slider;
    // A reading above the range starts at the top step; the far right is the top step.
    let left = Point::new(light.x + 2, light.center().y);
    let right = Point::new(light.right() - 2, light.center().y);
    assert_eq!(
        d.on_gesture(&Gesture::Down(left)),
        Some(DrawerEvent::Light(Frontlight { brightness: 0, warmth: Some(5) }))
    );
    assert_eq!(
        d.on_gesture(&Gesture::Move(right)),
        Some(DrawerEvent::Light(Frontlight { brightness: 10, warmth: Some(5) }))
    );
    d.on_gesture(&Gesture::Tap(right));
    let mid = Point::new(warmth.center().x, warmth.center().y);
    let Some(DrawerEvent::Light(l)) = d.on_gesture(&Gesture::Down(mid)) else { panic!("no light event") };
    assert!((2..=3).contains(&l.warmth.unwrap()), "{l:?}");
}

#[test]
fn the_auto_button_shows_only_with_a_sensor_and_a_frontlight_and_fits() {
    // With a sensor and a frontlight (small portrait and wide landscape):
    // the button is at the Light row's right end, at least a target wide and
    // tall, inside the row, clear of the value and the slider; Warmth's
    // slider ends where Light's does.
    for (dpi, screen, orientation) in [
        (167, Rect::new(0, 0, 600, 800), Orientation::Portrait),
        (300, Rect::new(0, 0, 1272, 1696), Orientation::Portrait),
        (300, Rect::new(0, 0, 1696, 1272), Orientation::Landscape),
    ] {
        let t = Theme::for_dpi(dpi);
        let mut d = TopDrawer::new(
            &t,
            screen,
            orientation,
            false,
            Some(LIGHT),
            LightRange::default(),
            net(Some(true), false),
            LEGACY_DRAWER_TILES.to_vec(),
            None,
            Instant::now(),
            crate::i18n::L10n::english(),
        )
        .with_auto_brightness(&t, Some(false));
        let wide = screen.w > screen.h;
        let light_row = d.layout().sliders[0];
        let parts = row_parts_auto(&t, light_row, wide, true);
        let auto = d.auto_button_rect().expect("sensor: button shows");
        assert_eq!(auto, parts.auto.unwrap(), "{screen:?}");
        let hit = d.auto_button_hit();
        assert!(hit.w >= t.target && hit.h >= t.target, "{hit:?} tap rect at least a target");
        assert!(hit.intersect(&auto).is_some(), "the tap rect covers the button");
        for s in [d.light.as_ref(), d.warmth.as_ref()].into_iter().flatten() {
            assert!(hit.intersect(&s.bounds()).is_none(), "{screen:?}: tap rect {hit:?} clear of {:?}", s.bounds());
        }
        assert_eq!(auto.right(), light_row.right(), "{auto:?} at the row's right end");
        assert!(light_row.contains_rect(&auto), "{auto:?} drawn inside the row {light_row:?}");
        let (before, after) = (parts.value.x - parts.slider.right(), auto.x - parts.value.right());
        assert!(
            0 <= before && before < after,
            "{screen:?}: the value is nearer the slider ({before}) than Auto ({after})"
        );
        // Stacked, Warmth's slider and value sit under Light's; side by side
        // (wide) they fill their own row, and Light's half grows by the
        // button so the tracks stay equal.
        let warmth_row = d.layout().sliders[1];
        let wparts = slider_parts(&t, &d.layout().sliders, 1, wide, true);
        assert!(wparts.auto.is_none(), "{screen:?}: no button on Warmth");
        let placed = d.warmth.as_ref().unwrap().rect();
        assert_eq!(placed, wparts.slider, "{screen:?}");
        if wide {
            assert_eq!(wparts.value.right(), warmth_row.right(), "{screen:?}: warmth fills its row");
            let light = d.light.as_ref().unwrap().rect();
            assert!(
                (light.w - placed.w).abs() <= t.mm(1.0),
                "{screen:?}: wide sliders about equal (light {light:?} warmth {placed:?})"
            );
            assert!(light_row.right() < warmth_row.x, "{screen:?}: halves don't overlap");
        } else {
            assert_eq!(placed.right(), parts.slider.right(), "warmth aligns: {placed:?} vs {:?}", parts.slider);
            assert_eq!(wparts.value.x, parts.value.x, "{screen:?}: the values line up");
        }
        // A tap toggles and reports.
        assert_eq!(tap(&mut d, auto.center()), Some(DrawerEvent::AutoBrightness(true)));
        assert_eq!(d.auto_brightness_on(), Some(true));
        assert_eq!(tap(&mut d, auto.center()), Some(DrawerEvent::AutoBrightness(false)));

        // Without a sensor: no button, and the sliders keep their full width.
        let plain = TopDrawer::new(
            &t,
            screen,
            orientation,
            false,
            Some(LIGHT),
            LightRange::default(),
            net(Some(true), false),
            LEGACY_DRAWER_TILES.to_vec(),
            None,
            Instant::now(),
            crate::i18n::L10n::english(),
        );
        assert_eq!(plain.auto_button_rect(), None, "{screen:?}: no sensor, no button");
        assert_eq!(plain.auto_brightness_on(), None);

        // With a sensor but no frontlight reading yet: no button (the row
        // doesn't exist); a late reading adds the sliders and the button.
        let mut late = TopDrawer::new(
            &t,
            screen,
            orientation,
            false,
            None,
            LightRange::default(),
            net(Some(true), false),
            LEGACY_DRAWER_TILES.to_vec(),
            None,
            Instant::now(),
            crate::i18n::L10n::english(),
        )
        .with_auto_brightness(&t, Some(true));
        assert_eq!(late.auto_button_rect(), None, "{screen:?}: no frontlight, no button");
        assert!(late.set_frontlight(&t, LIGHT));
        assert!(late.auto_button_rect().is_some(), "{screen:?}: the late reading adds it");
    }
}

#[test]
fn late_frontlight_reading_adds_the_sliders_once() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut d = TopDrawer::new(
        &t,
        screen,
        Orientation::Portrait,
        false,
        None,
        LightRange::default(),
        net(Some(true), false),
        LEGACY_DRAWER_TILES.to_vec(),
        None,
        Instant::now(),
        crate::i18n::L10n::english(),
    );
    assert!(d.layout().sliders.is_empty());
    let short = d.rect().h;
    assert!(d.set_frontlight(&t, LIGHT));
    assert_eq!(d.layout().sliders.len(), 2);
    assert!(d.rect().h > short);
    assert!(!d.set_frontlight(&t, Frontlight { brightness: 1, warmth: None }));
    assert_eq!(d.light.as_ref().unwrap().value, 12.0);
}

#[test]
fn drawing_shows_on_pending_and_pressed_tiles() {
    let (t, mut d) = drawer(net(Some(true), true));
    d.net.ssh_pending = Some(false);
    let mut canvas = Canvas::new(1272, 1696);
    canvas.fill(0x77);
    let (mut text, mut icons, mut hints) = (TextRenderer::new(), IconRenderer::default(), Vec::new());
    let refresh = tile_at(&d, Tile::Refresh);
    d.on_gesture(&Gesture::Down(refresh));
    {
        let mut cx = DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints);
        d.draw(&mut cx);
    }
    let px = |p: Point| canvas.gray_data()[p.y as usize * 1272 + p.x as usize];
    let corner = |tile: Tile| {
        let i = d.tile_kinds().iter().position(|&k| k == tile).unwrap();
        let r = d.layout().tiles[i];
        Point::new(r.x + t.mm(2.0), r.y + t.mm(1.0))
    };
    assert_eq!(px(corner(Tile::Wifi)), INK_FILL, "Wi-Fi on: dark gray, never 0 (i.MX skips unchanged pixels)");
    assert_eq!(px(corner(Tile::Ssh)), FILL, "SSH stopping: light gray");
    assert_eq!(px(corner(Tile::Orientation)), PAPER, "portrait: white");
    assert_eq!(px(corner(Tile::Refresh)), INK_FILL, "pressed: inverted");
    assert!(hints.iter().any(|h| h.mode == RefreshMode::Fast && h.rect.contains(refresh)));
    assert_eq!(px(Point::new(600, d.rect().bottom() + 10)), 0x77, "nothing below the drawer");
    assert_eq!(px(Point::new(600, d.rect().bottom() - 2)), INK, "bottom border");
}
