//! Touches on the drawer, and the [`DrawerEvent`]s they ask for.

use super::*;
use crate::screens::settings::PageId;

impl TopDrawer {
    pub fn on_gesture(&mut self, g: &Gesture) -> Option<DrawerEvent> {
        if let Gesture::Down(p) = *g {
            self.outside = !self.layout.panel.contains(p);
            self.press_net = Some(self.net.clone());
        }
        // A slider owns a drag that started on it, wherever it ends (a vertical
        // swipe across it isn't a drag: that closes the drawer). Their touch
        // areas can overlap a little: light takes the touch first.
        let mut moved = false;
        if let Some(s) = &mut self.light {
            let event = s.on_gesture(g);
            // A level the finger leaves above 0 is what Light's switch restores.
            if let Some(SliderEvent::Released(v)) = event
                && v > 0.0
            {
                self.light_on = Some(v as u8);
            }
            moved |= event.is_some();
        }
        if !self.light.as_ref().is_some_and(Slider::is_dragging)
            && let Some(s) = &mut self.warmth
        {
            let event = s.on_gesture(g);
            if let Some(SliderEvent::Released(v)) = event
                && v > 0.0
            {
                self.warmth_on = Some(v as u8);
            }
            moved |= event.is_some();
        }
        if moved {
            return Some(DrawerEvent::Light(self.light_levels()));
        }
        if self.light.as_ref().is_some_and(Slider::is_dragging) || self.warmth.as_ref().is_some_and(Slider::is_dragging)
        {
            return None;
        }
        // A tap on a row's icon or label switches it off, or back on.
        let mut switched = None;
        for (i, press) in self.switches.iter_mut().enumerate() {
            if press.on_gesture(g, self.switch_hits[i]) == Some(PressEvent::Tap) {
                switched = Some(i);
            }
        }
        if let Some(i) = switched {
            return self.switch_light(i);
        }
        // The Light row's Auto button (after the sliders, so a drag that
        // started on the slider still owns the touch).
        if self.auto_button_rect().is_some()
            && let Some((on, press)) = &mut self.auto_button
            && press.on_gesture(g, self.auto_hit) == Some(PressEvent::Tap)
        {
            *on = !*on;
            return Some(DrawerEvent::AutoBrightness(*on));
        }
        if self.outside {
            return matches!(g, Gesture::Tap(_) | Gesture::Swipe { dir: Direction::Up, .. })
                .then_some(DrawerEvent::Close);
        }
        if matches!(g, Gesture::Swipe { dir: Direction::Up, .. }) {
            return Some(DrawerEvent::Close);
        }
        if let Some(back) = &mut self.back
            && back.on_gesture(g)
        {
            return Some(DrawerEvent::CloseBook);
        }
        if let Some(search) = &mut self.search
            && search.on_gesture(g)
        {
            return Some(DrawerEvent::Search);
        }
        if self.rotation_open {
            if self.rotation.back.on_gesture(g) {
                self.rotation_open = false;
                self.layout.show_rotation(false, self.screen);
                return None;
            }
            if let Some((modes, _)) = &mut self.rotation.auto
                && let Some(i) = modes.on_gesture(g)
            {
                let mode = AutoRotate::ALL[i];
                self.auto_rotate = Some(mode);
                return Some(DrawerEvent::AutoRotate(mode));
            }
            return self.rotation.picker.on_gesture(g).map(DrawerEvent::Orientation);
        }
        let (mut tapped, mut held) = (None, None);
        for (i, (tile, press)) in self.tiles.iter_mut().enumerate() {
            let area = self.layout.tiles.get(i).copied().unwrap_or_default();
            match press.on_gesture(g, area) {
                Some(PressEvent::Tap) => tapped = Some(*tile),
                Some(PressEvent::LongPress) => held = Some(*tile),
                _ => {}
            }
        }
        // A long press opens the tile's page while the finger is still down,
        // as the library's long-press menu does; the Moves and lift that
        // follow reach that page, whose widgets saw no Down. Not through
        // `activate`: it would open the rotation panel for Orientation.
        if let Some(tile) = held {
            return tile.settings_page().map(DrawerEvent::OpenSettings);
        }
        self.activate(tapped?)
    }

    fn light_levels(&self) -> Frontlight {
        Frontlight {
            brightness: self.light.as_ref().map_or(0, |s| s.value as u8),
            warmth: self.warmth.as_ref().map(|s| s.value as u8),
        }
    }

    /// Light (`row` 0) or Warmth (1) to 0, remembering where it was, or
    /// from 0 back to the remembered level (half the range if none is known).
    fn switch_light(&mut self, row: usize) -> Option<DrawerEvent> {
        let (slider, on, max) = if row == 0 {
            (&mut self.light, &mut self.light_on, self.range.brightness)
        } else {
            (&mut self.warmth, &mut self.warmth_on, self.range.warmth)
        };
        let slider = slider.as_mut()?;
        if slider.value > 0.0 {
            *on = Some(slider.value as u8);
            slider.value = 0.0;
        } else {
            slider.value = on.unwrap_or(max.div_ceil(2)).min(max) as f32;
        }
        let light = self.light_levels();
        Some(if row == 0 { DrawerEvent::LightSwitch(light) } else { DrawerEvent::Light(light) })
    }

    fn activate(&mut self, tile: Tile) -> Option<DrawerEvent> {
        let net = &self.press_net.take().unwrap_or_else(|| self.net.clone());
        match tile {
            Tile::Wifi if net.wifi_pending.is_some() => None,
            Tile::Wifi => match net.wifi {
                // Automatic mode: take the manual hold, or drop it (back to Auto).
                Some(_) if net.wifi_auto => Some(DrawerEvent::Wifi(!net.wifi_manual)),
                Some(on) => Some(DrawerEvent::Wifi(!on)),
                None if net.probing => None,
                None => Some(DrawerEvent::Probe),
            },
            Tile::Bluetooth => match net.bluetooth_pending {
                Some(true) => None,
                Some(false) => Some(DrawerEvent::Bluetooth(true)),
                None => net.bluetooth.map(|on| DrawerEvent::Bluetooth(!on)),
            },
            Tile::Ssh if net.ssh_pending.is_some() => None,
            Tile::Ssh if !net.ssh.running && net.ssh.unavailable.is_some() => None,
            Tile::Ssh => Some(DrawerEvent::Ssh(!net.ssh.running)),
            Tile::DarkMode => Some(DrawerEvent::DarkMode(!self.dark)),
            Tile::Orientation => {
                self.rotation_open = true;
                self.layout.show_rotation(true, self.screen);
                None
            }
            Tile::Refresh => Some(DrawerEvent::Refresh),
            Tile::Transfer => Some(DrawerEvent::Transfer),
            Tile::Calibre => Some(DrawerEvent::Calibre),
            Tile::Settings => Some(DrawerEvent::Settings),
            Tile::Sleep => Some(DrawerEvent::Sleep),
            Tile::Exit => Some(DrawerEvent::Exit),
            Tile::Report => Some(DrawerEvent::Report),
            Tile::About => Some(DrawerEvent::OpenSettings(PageId::About)),
            Tile::PageAnimation => {
                let on = !self.page_animation?;
                self.page_animation = Some(on);
                Some(DrawerEvent::PageAnimation(on))
            }
            Tile::SwapPageButtons => {
                let on = !self.swap_page_buttons?;
                self.swap_page_buttons = Some(on);
                Some(DrawerEvent::SwapPageButtons(on))
            }
            Tile::Sync => Some(DrawerEvent::Sync),
            Tile::Screenshot => Some(DrawerEvent::Screenshot),
        }
    }
}
