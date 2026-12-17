//! The open drawer's state: building and placing it, and what changes it
//! apart from touches (settings, the frontlight, the network and the clock).

use super::*;

impl TopDrawer {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        t: &Theme,
        screen: Rect,
        orientation: Orientation,
        dark: bool,
        light: Option<Frontlight>,
        range: LightRange,
        net: NetState,
        tiles: Vec<Tile>,
        book: Option<TopDrawerBook>,
        now: Instant,
        l10n: L10n,
    ) -> Self {
        let mut drawer = Self {
            range,
            chosen: tiles,
            screen,
            orientation,
            dark,
            book,
            back: None,
            search: None,
            search_slot: Rect::default(),
            layout: DrawerLayout::new(t, screen, 0, 7, false, false, false),
            light: None,
            warmth: None,
            auto_button: None,
            auto_rect: None,
            auto_hit: Rect::default(),
            light_on: None,
            warmth_on: None,
            saved_on: None,
            switches: [Press::default(); 2],
            switch_hits: [Rect::default(); 2],
            tiles: Vec::new(),
            rotation: RotationPanel::new(t, Rect::default(), orientation, None, l10n),
            rotation_open: false,
            auto_rotate: None,
            page_animation: None,
            swap_page_buttons: None,
            sync: false,
            net,
            clock: None,
            clock_due: now,
            outside: false,
            l10n,
            press_net: None,
            ssh_recheck: SshRecheck::new(now),
        };
        drawer.read_clock(now);
        if let Some(light) = light {
            drawer.make_sliders(light);
        }
        drawer.place(t);
        drawer
    }

    /// On devices with a motion sensor: auto-rotate's mode.
    pub fn with_auto_rotate(mut self, t: &Theme, auto_rotate: Option<AutoRotate>) -> Self {
        self.auto_rotate = auto_rotate;
        self.place(t);
        self
    }

    /// Where the display can: whether the page turn animation is on.
    pub fn with_page_animation(mut self, t: &Theme, page_animation: Option<bool>) -> Self {
        self.page_animation = page_animation;
        self.place(t);
        self
    }

    /// Puts the tile back after a failed save.
    pub fn set_page_animation(&mut self, on: bool) {
        if self.page_animation.is_some() {
            self.page_animation = Some(on);
        }
    }

    /// With an ambient light sensor: the Light row's Auto button, on or off
    /// (`Settings::auto_brightness`). `None` without a sensor.
    pub fn with_auto_brightness(mut self, t: &Theme, on: Option<bool>) -> Self {
        self.auto_button = on.map(|on| (on, Press::default()));
        self.place(t);
        self
    }

    /// The on levels saved when the drawer last closed
    /// (`Settings::light_on`), for a row that opens at 0.
    pub fn with_on_levels(mut self, saved: Option<KeptLight>) -> Self {
        self.saved_on = saved;
        self.fill_on_levels();
        self
    }

    fn fill_on_levels(&mut self) {
        let Some(saved) = self.saved_on else { return };
        let level = |v: u8, max: u8| (v > 0).then_some(v.min(max));
        self.light_on = self.light_on.or(level(saved.brightness, self.range.brightness));
        self.warmth_on = self.warmth_on.or(saved.warmth.and_then(|w| level(w, self.range.warmth)));
    }

    /// The on levels to save (`Settings::light_on`) as the drawer closes,
    /// if they changed while it was open.
    pub fn changed_on_levels(&self) -> Option<KeptLight> {
        let levels = KeptLight { brightness: self.light_on?, warmth: self.warmth_on };
        (self.saved_on != Some(levels)).then_some(levels)
    }

    /// With page buttons: whether they are swapped.
    pub fn with_swap_page_buttons(mut self, t: &Theme, swapped: Option<bool>) -> Self {
        self.swap_page_buttons = swapped;
        self.place(t);
        self
    }

    /// Shows the Sync tile: progress sync isn't Off.
    pub fn with_sync(mut self, t: &Theme, sync: bool) -> Self {
        self.sync = sync;
        self.place(t);
        self
    }

    /// Puts the tile back after a failed save.
    pub fn set_swap_page_buttons(&mut self, on: bool) {
        if self.swap_page_buttons.is_some() {
            self.swap_page_buttons = Some(on);
        }
    }

    /// Puts the choice back after a failed save.
    pub fn set_auto_rotate(&mut self, mode: AutoRotate) {
        if self.auto_rotate.is_some() {
            self.auto_rotate = Some(mode);
            if let Some((modes, _)) = &mut self.rotation.auto {
                modes.selected = AutoRotate::ALL.iter().position(|&m| m == mode).unwrap_or(0);
            }
        }
    }

    /// The Auto-rotate mode's segment, while the panel is open.
    #[cfg(test)]
    pub fn auto_rotate_choice(&self, mode: AutoRotate) -> Option<Rect> {
        let i = AutoRotate::ALL.iter().position(|&m| m == mode)?;
        let (modes, _) = self.rotation.auto.as_ref().filter(|_| self.rotation_open)?;
        modes.segments().nth(i)
    }

    /// The visible panel.
    pub fn rect(&self) -> Rect {
        self.layout.panel
    }

    pub fn net(&self) -> &NetState {
        &self.net
    }

    /// Snapshot of visible control state that `on_gesture` can change without
    /// emitting an event (pressed header buttons or non-pending tiles, and
    /// the rotation panel: open, its back arrow or an arrow pressed).
    pub(crate) fn visual_state(&self) -> (bool, bool, u32, Option<(bool, Option<Edge>)>) {
        let back = self.back.as_ref().is_some_and(IconButton::is_pressed);
        let search = self.search.as_ref().is_some_and(IconButton::is_pressed);
        let mut tiles = 0u32;
        for (i, (tile, press)) in self.tiles.iter().enumerate() {
            if press.is_down() && self.tile_view(*tile, self.l10n).0 != TileState::Pending {
                tiles |= 1 << i;
            }
        }
        let r = &self.rotation;
        let rotation = self.rotation_open.then(|| (r.back.is_pressed(), r.picker.pressed()));
        (back, search, tiles, rotation)
    }

    #[cfg(test)]
    pub fn rotation_arrow(&self, edge: Edge) -> Option<Rect> {
        self.rotation_open.then(|| self.rotation.picker.arrow_rect(edge))
    }

    #[cfg(test)]
    pub fn rotation_back(&self) -> Option<Rect> {
        self.rotation_open.then(|| self.rotation.back.rect())
    }

    #[cfg(test)]
    pub fn layout(&self) -> &DrawerLayout {
        &self.layout
    }

    /// The Light slider's value, for tests.
    #[cfg(test)]
    pub fn light_value(&self) -> Option<f32> {
        self.light.as_ref().map(|s| s.value)
    }

    /// The Light and Warmth sliders' placed rects, for tests.
    #[cfg(test)]
    pub fn slider_rects(&self) -> (Option<Rect>, Option<Rect>) {
        (self.light.as_ref().map(Slider::rect), self.warmth.as_ref().map(Slider::rect))
    }

    /// Whether the Light slider is being dragged (held, even without moving).
    pub fn light_dragging(&self) -> bool {
        self.light.as_ref().is_some_and(Slider::is_dragging)
    }

    /// The Auto button's rect, placed in `place` like the tiles'; `None`
    /// without a sensor or a frontlight reading.
    pub(crate) fn auto_button_rect(&self) -> Option<Rect> {
        self.auto_rect
    }

    /// Its tap rect (at least a target each way), for tests.
    #[cfg(test)]
    pub fn auto_button_hit(&self) -> Rect {
        self.auto_hit
    }

    /// Whether the Auto button is pressed (for the app's redraw check).
    pub(crate) fn auto_pressed(&self) -> bool {
        self.auto_button.as_ref().is_some_and(|(_, press)| press.is_down())
    }

    /// Whether the Auto button shows on, for tests.
    #[cfg(test)]
    pub fn auto_brightness_on(&self) -> Option<bool> {
        self.auto_button.map(|(on, _)| on)
    }

    /// Turns the Auto button off in the open drawer (a brightness drag ended
    /// auto brightness): true if it was on, so only its area refreshes.
    pub fn set_auto_brightness(&mut self, on: bool) -> bool {
        let Some(button) = self.auto_button.as_mut() else { return false };
        if button.0 == on {
            return false;
        }
        button.0 = on;
        true
    }

    #[cfg(test)]
    pub fn back_rect(&self) -> Option<Rect> {
        self.back.as_ref().map(IconButton::rect)
    }

    #[cfg(test)]
    pub fn search_rect(&self) -> Option<Rect> {
        self.search.as_ref().map(IconButton::rect)
    }

    /// The saved tiles in their order, without those the device can't use
    /// (Bluetooth until a reading finds it), as `shown_tiles`.
    pub fn tile_kinds(&self) -> Vec<Tile> {
        let support = TileSupport {
            bluetooth: self.net.bluetooth.is_some(),
            page_animation: self.page_animation.is_some(),
            page_buttons: self.swap_page_buttons.is_some(),
            sync: self.sync,
        };
        shown_tiles(&self.chosen, support)
    }

    /// One step per powerd step, like the Kindle's own sliders.
    fn make_sliders(&mut self, light: Frontlight) {
        let (b, w) = (self.range.brightness as f32, self.range.warmth as f32);
        self.light = Some(Slider::new(0.0, b, 1.0, (light.brightness as f32).min(b)));
        self.warmth = light.warmth.map(|v| Slider::new(0.0, w, 1.0, (v as f32).min(w)));
        // A light that is on now is what its switch restores.
        if light.brightness > 0 {
            self.light_on = Some(light.brightness.min(self.range.brightness));
        }
        if let Some(v) = light.warmth.filter(|&v| v > 0) {
            self.warmth_on = Some(v.min(self.range.warmth));
        }
        self.fill_on_levels();
    }

    pub(super) fn book_narrow(&self, t: &Theme) -> bool {
        self.screen.w < t.mm(100.0)
    }

    pub(super) fn place(&mut self, t: &Theme) {
        let kinds = self.tile_kinds();
        let sliders = usize::from(self.light.is_some()) + usize::from(self.warmth.is_some());
        let in_book = self.book.is_some();
        let ssh_note = in_book && self.net.ssh.running;
        let sensor = self.auto_button.is_some() && self.light.is_some();
        self.layout = DrawerLayout::new(t, self.screen, sliders, kinds.len(), in_book, ssh_note, sensor);
        if in_book {
            let s = self.layout.status;
            let mut back = IconButton::new(Icon::ArrowLeft);
            back.place_at(Point::new(self.screen.x + t.margin + t.target / 2 - t.mm(2.0), s.center().y), t);
            let bat_w = t.mm(13.0);
            let search_right = if self.book_narrow(t) {
                s.right() - bat_w - t.mm(1.0)
            } else {
                s.right() - bat_w - t.mm(2.2) - t.mm(8.5) - t.mm(0.5)
            };
            let mut search = IconButton::new(Icon::Search);
            search.place_at(Point::new(search_right - t.target / 2, s.center().y), t);
            self.back = Some(back);
            self.search_slot = search.rect();
            self.search = self.book.as_ref().is_some_and(|b| b.searchable).then_some(search);
        } else {
            self.back = None;
            self.search = None;
        }
        self.tiles = kinds.into_iter().map(|k| (k, Press::default())).collect();
        let need = RotationPanel::height(t, self.auto_rotate.is_some());
        self.layout.rotation.h = self.layout.rotation.h.max(need);
        self.layout.show_rotation(self.rotation_open, self.screen);
        self.rotation = RotationPanel::new(t, self.layout.rotation, self.orientation, self.auto_rotate, self.l10n);
        let wide = self.screen.w > self.screen.h;
        let rows = self.layout.sliders.clone();
        let has_auto = self.auto_button.is_some() && self.light.is_some();
        // Where the Auto button sits and is tapped, for its draw and touch.
        self.auto_rect =
            if has_auto { rows.first().and_then(|row| row_parts_auto(t, *row, wide, true).auto) } else { None };
        self.auto_hit = self.auto_rect.map_or(Rect::default(), |r| r.at_least(t.target, t.target));
        for (i, (slider, row)) in [&mut self.light, &mut self.warmth].into_iter().zip(&rows).enumerate() {
            if let Some(s) = slider {
                let parts = slider_parts(t, &rows, i, wide, has_auto);
                s.place(parts.slider, t);
                // The icon and label switch the row off and on.
                let switch = Rect::new(parts.icon.x, row.y, parts.label.right() - parts.icon.x, row.h);
                self.switch_hits[i] = switch.at_least(0, t.target);
            }
        }
    }

    /// The ambient reading moved the level: the Light slider (and its value)
    /// follow. True if the slider moved; the frame diff refreshes just the
    /// knob and the value with `Ui` (the slider hints `Fast` only while
    /// dragged). A slider being dragged is left alone.
    pub fn set_light_level(&mut self, brightness: u8) -> bool {
        let Some(slider) = self.light.as_mut().filter(|s| !s.is_dragging()) else { return false };
        let value = (brightness as f32).min(self.range.brightness as f32);
        if slider.value == value {
            return false;
        }
        slider.value = value;
        true
    }

    /// Adds the light controls if the drawer opened before the startup
    /// frontlight reading arrived. True if the drawer changed.
    pub fn set_frontlight(&mut self, t: &Theme, light: Frontlight) -> bool {
        if self.light.is_some() {
            return false;
        }
        self.make_sliders(light);
        self.place(t);
        true
    }

    /// New Wi-Fi/SSH state from the worker.
    pub fn set_net(&mut self, t: &Theme, net: NetState, now: Instant) {
        let finished = net.finished != self.net.finished;
        let before = self.tile_kinds();
        let had_note = self.layout.ssh_note.is_some();
        self.net = net;
        let wants_note = self.book.is_some() && self.net.ssh.running;
        if self.tile_kinds() != before || wants_note != had_note {
            self.place(t);
        }
        if finished {
            // A switch just finished: Wi-Fi may still be connecting.
            self.ssh_recheck.reset(now);
        }
    }

    fn read_clock(&mut self, now: Instant) {
        self.clock = crate::clock::LocalTime::now().map(|t| t.h24());
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.clock_due = now + Duration::from_secs(60 - unix % 60);
    }

    /// The next minute (for the clock), or the next SSH re-read.
    pub fn deadline(&self) -> Option<Instant> {
        Some(self.ssh_recheck.due(&self.net).map_or(self.clock_due, |d| d.min(self.clock_due)))
    }

    /// Updates the clock and re-reads an incomplete SSH status when due.
    /// True if anything visible changed.
    pub fn on_tick(&mut self, now: Instant, worker: &DrawerWorker) -> bool {
        let mut changed = false;
        if now >= self.clock_due {
            let before = self.clock.clone();
            self.read_clock(now);
            changed |= self.clock != before;
        }
        if self.ssh_recheck.take_due(now, &self.net) {
            let ssh = worker.read_ssh();
            if ssh != self.net.ssh {
                self.net.ssh = ssh;
                changed = true;
            }
        }
        changed
    }
}
