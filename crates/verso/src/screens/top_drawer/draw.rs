//! Drawing the drawer, and how each tile looks and reads.

use super::*;

/// Sub-labels on an "on" (black) tile.
const ON_SUB: u8 = 0xdd;

impl TopDrawer {
    /// The look and labels of a tile. Transfer uses concise labels when tiles
    /// are narrow.
    pub fn tile_view(&self, tile: Tile, l10n: L10n) -> (TileState, Icon, Cow<'static, str>, Cow<'static, str>) {
        let narrow = self.tiles.len() >= 6;
        match tile {
            Tile::Wifi => {
                let (state, sub) = match (self.net.wifi_pending, self.net.wifi) {
                    (Some(true), _) => (TileState::Pending, l10n.t("drawer-turning-on")),
                    (Some(false), _) => (TileState::Pending, l10n.t("drawer-turning-off")),
                    // Automatic mode: "On" only for the reader's own hold.
                    (None, Some(true)) if self.net.wifi_auto && !self.net.wifi_manual => {
                        (TileState::On, l10n.t("drawer-auto"))
                    }
                    (None, Some(true)) => (TileState::On, l10n.t("drawer-on")),
                    (None, Some(false)) if self.net.wifi_auto => (TileState::Off, l10n.t("drawer-auto")),
                    (None, Some(false)) => (TileState::Off, l10n.t("drawer-off")),
                    (None, None) if self.net.probing => (TileState::Off, l10n.t("drawer-checking")),
                    (None, None) => (TileState::Off, l10n.t("drawer-unknown")),
                };
                (state, tile.icon(), "Wi-Fi".into(), sub)
            }
            Tile::Bluetooth => {
                let (state, sub) = match (self.net.bluetooth_pending, self.net.bluetooth) {
                    (Some(true), _) => (TileState::Pending, l10n.t("drawer-turning-on")),
                    (None, Some(true)) => (TileState::On, l10n.t("drawer-on")),
                    // Turning off shows as off at once: the firmware can take
                    // 20 s over it, and a failure turns the tile back on.
                    (Some(false), _) | (None, _) => (TileState::Off, l10n.t("drawer-off")),
                };
                (state, tile.icon(), "Bluetooth".into(), sub)
            }
            Tile::Ssh => {
                let (state, sub) = match self.net.ssh_pending {
                    Some(true) => (TileState::Pending, l10n.t("drawer-starting")),
                    Some(false) => (TileState::Pending, l10n.t("drawer-stopping")),
                    None if self.net.ssh.running => {
                        (TileState::On, format!("{} · :{}", l10n.t("drawer-on"), ssh::PORT).into())
                    }
                    None if self.net.ssh.unavailable.is_some() => (TileState::Off, l10n.t("drawer-unavailable")),
                    None => (TileState::Off, l10n.t("drawer-off")),
                };
                (state, tile.icon(), "SSH".into(), sub)
            }
            Tile::DarkMode => {
                let (state, sub) = if self.dark {
                    (TileState::On, l10n.t("drawer-on"))
                } else {
                    (TileState::Off, l10n.t("drawer-off"))
                };
                (state, tile.icon(), l10n.t("tile-dark-mode"), sub)
            }
            Tile::Orientation => {
                let icon = if self.orientation.is_landscape() { Icon::Landscape } else { Icon::Portrait };
                let (state, sub) = match self.auto_rotate {
                    Some(AutoRotate::Off) => (TileState::Off, l10n.t("drawer-locked")),
                    Some(AutoRotate::All) => (TileState::On, l10n.t("drawer-auto")),
                    Some(mode) => (TileState::On, format::auto_rotate_label(mode, l10n)),
                    None => (TileState::Off, orientation_name(self.orientation, false, l10n)),
                };
                (state, icon, l10n.t("tile-orientation"), sub)
            }
            Tile::Refresh => (TileState::Off, tile.icon(), l10n.t("tile-refresh"), l10n.t("drawer-clear-screen")),
            Tile::Transfer if narrow => {
                (TileState::Off, tile.icon(), l10n.t("tile-transfer-short"), l10n.t("drawer-web-app"))
            }
            Tile::Transfer => (TileState::Off, tile.icon(), l10n.t("tile-transfer"), l10n.t("drawer-books-files")),
            Tile::Calibre => (TileState::Off, tile.icon(), l10n.t("tile-calibre"), l10n.t("drawer-calibre-sub")),
            Tile::Settings => (TileState::Off, tile.icon(), l10n.t("tile-settings"), l10n.t("drawer-all-options")),
            Tile::Sleep => (TileState::Off, tile.icon(), l10n.t("tile-sleep"), l10n.t("drawer-now")),
            Tile::Exit => {
                let dev = crate::platform::device_name();
                let sub = l10n.fmt("drawer-to-device", &[("device", dev.into())]);
                (TileState::Off, tile.icon(), l10n.t("tile-exit"), sub.into())
            }
            Tile::Report => (TileState::Off, tile.icon(), l10n.t("tile-report"), l10n.t("drawer-problem-report")),
            Tile::About => (TileState::Off, tile.icon(), l10n.t("tile-about"), l10n.t("drawer-ram-cpu")),
            Tile::PageAnimation => {
                let (state, sub) = if self.page_animation == Some(true) {
                    (TileState::On, l10n.t("drawer-on"))
                } else {
                    (TileState::Off, l10n.t("drawer-off"))
                };
                (state, tile.icon(), l10n.t("drawer-tile-animation"), sub)
            }
            Tile::SwapPageButtons => {
                let (state, sub) = if self.swap_page_buttons == Some(true) {
                    (TileState::On, l10n.t("drawer-on"))
                } else {
                    (TileState::Off, l10n.t("drawer-off"))
                };
                (state, tile.icon(), l10n.t("drawer-tile-swap-keys"), sub)
            }
            Tile::Sync => (TileState::Off, tile.icon(), l10n.t("drawer-tile-sync"), l10n.t("drawer-now")),
            // What a tap does, as every other tile's sub-label says what its
            // tap does; a tap explains itself in the toast it raises.
            Tile::Screenshot => {
                let secs = super::SCREENSHOT_DELAY.as_secs();
                let sub = l10n.fmt("drawer-in-seconds", &[("seconds", secs.into())]);
                (TileState::Off, tile.icon(), l10n.t("tile-screenshot"), sub.into())
            }
        }
    }

    pub fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let r = self.layout.panel;
        // Like a bottom sheet turned over: the top edge is off screen, and
        // the side borders just past the screen edges, so only the two
        // bottom corners show, rounded.
        let extra = t.radius_sheet as i32 * 2;
        let shape = Rect::new(r.x - t.border, r.y - extra, r.w + 2 * t.border, r.h + extra);
        cx.canvas.fill_rounded_rect(shape, t.radius_sheet, PAPER);
        cx.canvas.stroke_rounded_rect(shape, t.radius_sheet, t.border as f32, INK);
        self.draw_status(cx);
        for &y in &self.layout.dividers {
            cx.fill(Rect::new(self.layout.status.x, y, self.layout.status.w, t.hairline), LINE);
        }
        self.draw_sliders(cx);
        if self.rotation_open {
            self.draw_rotation(cx);
        } else {
            for i in 0..self.tiles.len() {
                self.draw_tile(cx, i);
            }
        }
        let h = self.layout.handle;
        cx.canvas.fill_rounded_rect(h, h.h as f32 / 2.0, LINE);
    }

    fn draw_status(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let s = self.layout.status;
        if let Some(book) = &self.book {
            if let Some(back) = &self.back {
                back.draw(cx);
            }
            if let Some(search) = &self.search {
                search.draw(cx);
            }
            let right = cx.battery_indicator_right(s.right(), s.y, s.h).map_or(s.right(), |x| x - t.mm(2.2));
            let search_right = self.search_slot.right();
            if !self.book_narrow(t)
                && let Some(clock) = &self.clock
            {
                let clock_x = search_right + t.mm(0.5);
                if right > clock_x {
                    cx.line(clock, t.small.gray(INK2), Rect::new(clock_x, s.y, right - clock_x, s.h), HAlign::Right);
                }
            }
            let title_x = self.screen.x + t.margin + t.target - t.mm(1.0);
            let title_right = self.search_slot.x - t.mm(1.0);
            if title_right > title_x {
                cx.line(&book.title, t.button, Rect::new(title_x, s.y, title_right - title_x, s.h), HAlign::Left);
            }
            if let (Some(note_rect), Some(note)) = (self.layout.ssh_note, self.net_note(cx.l10n)) {
                cx.line(&format!("SSH · {note}"), t.caption.gray(INK2), note_rect, HAlign::Left);
            }
            return;
        }
        let right = cx.battery_indicator_right(s.right(), s.y, s.h).map_or(s.right(), |x| x - t.mm(3.0));
        let mut x = s.x;
        if let Some(clock) = &self.clock {
            let style = t.heading;
            cx.line(clock, style, Rect::new(x, s.y, (right - x).max(0), s.h), HAlign::Left);
            x += cx.text.width(clock, style).ceil() as i32 + t.mm(2.4);
        }
        if let Some(net) = self.net_note(cx.l10n)
            && x < right
        {
            cx.line(&net, t.caption.gray(INK2), Rect::new(x, s.y, right - x, s.h), HAlign::Left);
        }
    }

    /// The SSH address beside the clock, while the server runs.
    pub(super) fn net_note(&self, l10n: L10n) -> Option<String> {
        let ssh = &self.net.ssh;
        if !ssh.running {
            return None;
        }
        Some(match (&ssh.hostname, &ssh.address) {
            (Some(host), Some(ip)) => format!("{host}.local · {ip}"),
            (None, Some(ip)) => ip.clone(),
            _ if self.net.wifi == Some(false) => l10n.t("drawer-wifi-off").into_owned(),
            _ => l10n.t("drawer-waiting-wifi").into_owned(),
        })
    }

    fn draw_sliders(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let wide = self.screen.w > self.screen.h;
        let has_auto = self.auto_button.is_some() && self.light.is_some();
        let rows = [
            (Icon::Sun, cx.l10n.t("drawer-light"), &self.light, has_auto),
            (Icon::Flame, cx.l10n.t("drawer-warmth"), &self.warmth, false),
        ];
        let light_parts = self.layout.sliders.first().map(|row| row_parts_auto(t, *row, wide, has_auto));
        for ((icon, label, slider, auto), row) in rows.into_iter().zip(&self.layout.sliders) {
            let Some(slider) = slider else { continue };
            // The slider draws in the rect `place` gave it (Warmth's aligned
            // with Light's there); only the icon, label and value come from here.
            let parts = if auto { light_parts.unwrap() } else { row_parts(t, *row, wide) };
            cx.icon(icon, parts.icon, t.mm(3.7), INK);
            cx.line(&label, t.body, parts.label, HAlign::Left);
            slider.draw(cx);
            let value = format!("{}", slider.value.round() as i32);
            cx.line(&value, t.small.weight(Weight::SemiBold).gray(INK2), parts.value, HAlign::Right);
            if auto && let (Some(rect), Some((on, press))) = (self.auto_rect, &self.auto_button) {
                self.draw_auto_button(cx, rect, *on, press.is_down());
            }
        }
    }

    /// The Light row's Auto button: filled when on, outlined when off, like
    /// the drawer's other two-state controls, with a check mark before the
    /// label when on, so its state doesn't rest on the fill alone; a press
    /// inverts it.
    fn draw_auto_button(&self, cx: &mut DrawCx, rect: Rect, on: bool, pressed: bool) {
        let t = cx.theme;
        let dark = on != pressed;
        let (fill, ink) = if dark { (INK_FILL, PAPER) } else { (PAPER, INK) };
        if dark {
            cx.canvas.fill_rounded_rect(rect, t.radius, fill);
        }
        cx.canvas.stroke_rounded_rect(rect, t.radius, t.border as f32, INK);
        let label = cx.l10n.t("drawer-auto-brightness");
        let style = t.button.gray(ink);
        if on {
            let (mark, gap) = (t.mm(3.0), t.mm(1.0));
            let text_w = (cx.text.width(&label, style).ceil() as i32).min(rect.w - mark - gap);
            let x = rect.x + (rect.w - mark - gap - text_w) / 2;
            cx.icon(Icon::Check, Rect::new(x, rect.y, mark, rect.h), mark, ink);
            cx.line(&label, style, Rect::new(x + mark + gap, rect.y, text_w, rect.h), HAlign::Left);
        } else {
            cx.line(&label, style, rect, HAlign::Center);
        }
        if pressed {
            cx.hint(rect, RefreshMode::Fast);
        }
    }

    fn draw_rotation(&self, cx: &mut DrawCx) {
        let t = cx.theme;
        let r = &self.rotation;
        r.back.draw(cx);
        cx.line(&cx.l10n.t("drawer-rotation"), t.button, r.title, HAlign::Left);
        let style = t.small.gray(INK2);
        let hint = rotation_picker::hint(cx.l10n);
        let h = cx.text.measure(&hint, style, Some(r.hint.w as f32)).1.ceil() as i32;
        cx.paragraph(&hint, style, Rect { h, ..r.hint }, HAlign::Left);
        r.picker.draw(cx);
        if let Some((modes, label)) = &r.auto {
            cx.line(&rotation_picker::auto(cx.l10n), t.body, *label, HAlign::Left);
            modes.draw(cx);
        }
    }

    fn draw_tile(&self, cx: &mut DrawCx, i: usize) {
        let t = cx.theme;
        let (tile, press) = &self.tiles[i];
        let Some(&rect) = self.layout.tiles.get(i) else { return };
        let (state, icon, mut title, mut sub) = self.tile_view(*tile, cx.l10n);
        let pressed = press.is_down() && state != TileState::Pending;
        // Pressed tiles invert, like buttons.
        let dark = (state == TileState::On) != pressed;
        let (fill, ink, sub_gray) = match state {
            TileState::Pending => (FILL, INK, INK2),
            _ if dark => (INK_FILL, PAPER, ON_SUB),
            _ => (PAPER, INK, INK2),
        };
        cx.canvas.fill_rounded_rect(rect, t.radius, fill);
        if state == TileState::Pending {
            cx.canvas.stroke_dashed_rounded_rect(rect, t.radius, t.border as f32, t.mm(1.2) as f32, INK2);
        } else {
            cx.canvas.stroke_rounded_rect(rect, t.radius, t.border as f32, INK);
        }
        let title_style = t.small.weight(Weight::SemiBold).gray(ink);
        let sub_style = t.caption.gray(sub_gray);
        let inner = rect.w - 2 * t.mm(1.2);
        if *tile == Tile::Transfer && cx.text.width(&title, title_style) > inner as f32 {
            (title, sub) = (cx.l10n.t("tile-transfer-short"), cx.l10n.t("drawer-web-app"));
        }
        if *tile == Tile::Report && cx.text.width(&sub, sub_style) > inner as f32 {
            sub = cx.l10n.t("drawer-problems");
        }
        if *tile == Tile::Orientation && self.auto_rotate.is_none() && cx.text.width(&sub, sub_style) > inner as f32 {
            sub = orientation_name(self.orientation, true, cx.l10n);
        }
        let icon_size = t.mm(3.9);
        let gap = t.mm(0.7);
        let title_h = title_style.line_height().ceil() as i32;
        let sub_h = sub_style.line_height().ceil() as i32;
        let total = icon_size + gap + title_h + sub_h;
        let mut y = rect.y + (rect.h - total) / 2;
        let x = rect.x + t.mm(1.2);
        cx.icon(icon, Rect::new(rect.x, y, rect.w, icon_size), icon_size, ink);
        y += icon_size + gap;
        cx.line(&title, title_style, Rect::new(x, y, inner, title_h), HAlign::Center);
        y += title_h;
        cx.line(&sub, sub_style, Rect::new(x, y, inner, sub_h), HAlign::Center);
        if pressed {
            cx.hint(rect, RefreshMode::Fast);
        }
    }
}

/// The Orientation tile's subtitle; `short` for narrow tiles (6" portrait).
pub(super) fn orientation_name(o: Orientation, short: bool, l10n: L10n) -> Cow<'static, str> {
    match o {
        Orientation::Portrait => l10n.t("orientation-portrait"),
        Orientation::Landscape => l10n.t("orientation-landscape"),
        Orientation::PortraitFlipped if short => l10n.t("orientation-flipped"),
        Orientation::PortraitFlipped => l10n.t("orientation-upside-down"),
        Orientation::LandscapeFlipped if short => l10n.t("orientation-left"),
        Orientation::LandscapeFlipped => l10n.t("orientation-landscape-left"),
    }
}
