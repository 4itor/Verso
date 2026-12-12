//! Settings → Updates & downloads: while an update is available, a card
//! offering it; the installed version (tap it five times for developer
//! mode); Check for updates with when it last checked; What's new; the
//! automatic check; Go back to the previous version; and Downloads.
use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::clock::LocalDateTime;
use crate::geom::Rect;
use crate::gfx::{HAlign, TextRenderer};
use crate::i18n::L10n;
use crate::platform::{RefreshMode, awake};
use crate::screens::downloads::DownloadsScreen;
use crate::screens::format;
use crate::screens::update::{GoBackSheet, OfferEvent, OfferSheet, UpdateScreen, WhatsNewSheet};
use crate::screens::{Action, EventCx};
use crate::store::{Settings, Store};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{FILL, INK, INK2, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{Button, ButtonKind};
use crate::update::{self, OfferSource, Updates, whats_new};
use verso_update::Version;
use verso_update::check::{CHECK_EVERY, Offer};
use verso_update::files::Reason;

use super::layout::CONTROL_MM;
use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, join, relabel_due, save};

/// Refused files told about: the page has room for this many lines in its tightest layout.
const MAX_REFUSED: usize = 3;

/// The version line's height.
const VERSION_MM: f32 = 6.0;

pub(super) fn summary(s: &Settings, store: &Store) -> String {
    let l10n = store.l10n();
    let status = store.updates().status();
    if let Some((offer, _)) = status.update() {
        return l10n.fmt("updates-summary-available", &[("version", offer.version.to_string().into())]);
    }
    let check = l10n.t(if s.check_updates { "updates-summary-auto" } else { "updates-summary-manual" });
    join(&[Some(format!("Verso {}", status.current)), Some(check.into_owned())])
}

pub(super) struct UpdatesPage {
    env: Env,
    updates: Arc<Updates>,
    status: update::Status,
    /// The installed version and the previous one, while "Go back" can
    /// restore it.
    go_back: Option<(Version, Version)>,
    /// This build has this version's notes.
    has_notes: bool,
    /// The card's Update button, and a press on the rest of the card.
    update: Button,
    card_press: Press,
    /// Taps on the version line: five in a row turn developer mode on or
    /// off (more access in Wi-Fi transfer's Files).
    version_press: Press,
    version_taps: (u8, Instant),
    offer: Option<OfferSheet>,
    go_back_sheet: Option<GoBackSheet>,
    whats_new_sheet: Option<WhatsNewSheet>,
    /// When "Checked …" next changes. Stored, not worked out from now in
    /// `deadline`: a deadline recomputed on every call never comes due.
    relabel_at: Cell<Option<Instant>>,
}

impl UpdatesPage {
    pub(super) fn new(env: Env) -> Self {
        let updates = env.store.updates();
        let l10n = env.store.l10n();
        Self {
            status: updates.status(),
            go_back: updates.previous(),
            updates,
            env,
            has_notes: whats_new::notes_for(&update::app_version()).is_some(),
            update: Button::new(l10n.t("updates-button"), ButtonKind::Primary),
            card_press: Press::default(),
            version_press: Press::default(),
            version_taps: (0, Instant::now()),
            offer: None,
            go_back_sheet: None,
            whats_new_sheet: None,
            relabel_at: Cell::new(None),
        }
    }

    /// The page was opened (not just searched): look for update files.
    pub(super) fn opened(self) -> Self {
        self.updates.scan_files(&self.env.waker);
        self
    }

    /// "Checked today at 14:02" becomes "yesterday" at midnight: the next
    /// whole minute of the clock, while the page shows when it checked.
    fn schedule_relabel(&self) {
        let state = &self.status.state;
        self.relabel_at.set(state.checked.or(state.attempted).map(|_| relabel_due(0, update::unix_now())));
    }

    fn refresh(&mut self) {
        self.status = self.updates.status();
    }

    /// The card's parts at `rect`: the card, its title and sub line, and
    /// the Update button on the right.
    fn card(&self, t: &Theme, text: &mut TextRenderer, rect: Rect, offer: &Offer, from_file: bool, l10n: L10n) -> Card {
        let (pad_x, pad_y, gap_x) = (t.mm(3.0), t.mm(2.2), t.mm(3.0));
        let button_h = t.mm(CONTROL_MM);
        let widest = text.width(&l10n.t("updates-button"), t.button).ceil() as i32 + t.mm(8.0);
        let button_w = widest.min((rect.w - 2 * pad_x) / 2);
        let text_w = (rect.w - 2 * pad_x - button_w - gap_x).max(0);
        let title = l10n.fmt("updates-summary-available", &[("version", offer.version.to_string().into())]);
        let size = format::file_size(offer.download, l10n);
        let sub = if from_file {
            let blocked = self.status.file.as_deref().is_some_and(|f| f.blocked());
            let key = if blocked { "updates-card-from-file-blocked" } else { "updates-card-from-file" };
            l10n.fmt(key, &[("device", crate::platform::device_name().into())])
        } else if self.status.state.is_skipped(&offer.version) {
            l10n.fmt("updates-card-download-skipped", &[("size", size.into())])
        } else if let Some(at) = self.status.state.checked {
            let when = format::since_unix(at, LocalDateTime::at(update::unix_now()), l10n)
                .unwrap_or_else(|| l10n.t("sync-ago-earlier").into_owned());
            l10n.fmt("updates-card-download-checked", &[("size", size.into()), ("when", when.into())])
        } else {
            l10n.fmt("updates-card-download", &[("size", size.into())])
        };
        let title_h = text.measure(&title, t.button, Some(text_w as f32)).1.ceil() as i32;
        let sub_h = text.measure(&sub, t.small.gray(INK2), Some(text_w as f32)).1.ceil() as i32;
        let text_gap = t.mm(0.6);
        let text_h = title_h + text_gap + sub_h;
        let card = Rect { h: text_h.max(button_h) + 2 * pad_y, ..rect };
        let (x, y) = (card.x + pad_x, card.y + (card.h - text_h) / 2);
        Card {
            card,
            title_rect: Rect::new(x, y, text_w, title_h),
            sub_rect: Rect::new(x, y + title_h + text_gap, text_w, sub_h),
            button: Rect::new(card.right() - pad_x - button_w, card.y + (card.h - button_h) / 2, button_w, button_h),
            title,
            sub,
        }
    }

    /// Five taps on the version, each within 1.5 s of the last. Leaving
    /// developer mode turns off what its screen turned on: no switch is
    /// left for it.
    fn tap_version(&mut self, cx: &mut EventCx) {
        let (count, last) = self.version_taps;
        let count = if cx.now.duration_since(last) < Duration::from_millis(1500) { count + 1 } else { 1 };
        self.version_taps = (count, cx.now);
        if count < 5 {
            return;
        }
        self.version_taps.0 = 0;
        let store = &self.env.store;
        let developer = !store.settings().developer;
        if !save(store, cx, "settings-what-settings", |s| s.developer = developer) {
            return;
        }
        let text = cx.l10n.t(if developer { "updates-dev-on" } else { "updates-dev-off" });
        if !developer
            && awake::kept_awake().unwrap_or(false)
            && let Err(e) = awake::keep_awake(false)
        {
            log::error!("turning off keep-awake: {e:#}");
            let msg = cx.l10n.fmt("updates-dev-off-restart", &[("device", crate::platform::device_name().into())]);
            cx.toast(msg, None);
            return;
        }
        cx.toast(text, None);
    }

    fn open_offer(&mut self, cx: &EventCx) {
        if let Some((offer, source)) = self.status.update() {
            let file = self.status.file.clone().filter(|_| source == OfferSource::File);
            self.offer = Some(OfferSheet::new(cx.theme, cx.screen, offer.clone(), file, cx.l10n));
        }
    }

    #[cfg(test)]
    pub(super) fn set_status(&mut self, status: update::Status, go_back: Option<(Version, Version)>) {
        (self.status, self.go_back) = (status, go_back);
    }
}

struct Card {
    card: Rect,
    title_rect: Rect,
    sub_rect: Rect,
    button: Rect,
    title: String,
    sub: String,
}

impl Page for UpdatesPage {
    fn id(&self) -> PageId {
        PageId::Updates
    }

    fn sections(&self) -> Vec<Section> {
        self.schedule_relabel();
        let l10n = self.env.store.l10n();
        let mut sections = Vec::new();
        let available = self.status.update().is_some();
        if available {
            sections.push(Section::new(vec![
                Row::custom("update_card", l10n.t("updates-button")).search(l10n.t("updates-install-search")),
            ]));
        }
        let mut rows =
            vec![Row::custom("version", l10n.t("updates-version")).keywords(l10n.keywords("updates-kw-version"))];
        if !available {
            let now = LocalDateTime::at(update::unix_now());
            let when = |at| format::since_unix(at, now, l10n).unwrap_or_default();
            let note = format::update_status_note(&self.status, when, l10n);
            rows.push(
                Row::button("check", l10n.t("updates-check"), ButtonKind::Secondary)
                    .keywords(l10n.keywords("updates-kw-check"))
                    .note(note)
                    .enabled(!self.status.checking),
            );
        }
        if self.has_notes {
            rows.push(
                Row::button("whats_new", l10n.t("updates-whats-new"), ButtonKind::Secondary)
                    .keywords(l10n.keywords("updates-kw-whats-new")),
            );
        }
        sections.push(Section::new(rows));
        // One line for each update file that can't be used, and why.
        let refused: Vec<String> = self
            .status
            .file
            .iter()
            .flat_map(|f| &f.found.refused)
            .take(MAX_REFUSED)
            .map(|r| {
                let name = r.file.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let key = match r.reason {
                    Reason::OlderVersion => "updates-refused-older",
                    Reason::NotReleaseZip => "updates-refused-not-release",
                    Reason::NeedsNewer => "updates-refused-needs-newer",
                    Reason::NotSigned => "updates-refused-not-signed",
                    Reason::Damaged => "updates-refused-damaged",
                };
                l10n.fmt(key, &[("name", name.into())])
            })
            .collect();
        if !refused.is_empty() {
            sections.push(Section::new(vec![Row::text("refused_files", refused.join("\n"))]));
        }
        let hours = CHECK_EVERY / 3600;
        let on = self.env.store.settings().check_updates;
        let auto = if !on {
            l10n.t("updates-auto-off").into_owned()
        } else if self.status.dev {
            l10n.t("updates-auto-dev").into_owned()
        } else {
            l10n.fmt("updates-auto-every", &[("hours", hours.into())])
        };
        sections.push(Section::new(vec![
            Row::switch("auto_check", l10n.t("updates-auto-check"), on)
                .search(l10n.t("updates-auto-check-search"))
                .note(auto),
        ]));
        let mut links = Vec::new();
        if let Some((_, previous)) = &self.go_back {
            let lbl = l10n.fmt("updates-go-back", &[("version", previous.to_string().into())]);
            links.push(Row::link("go_back", lbl).keywords(l10n.keywords("updates-kw-go-back")));
        }
        links.push(Row::link("downloads", l10n.t("updates-downloads")));
        sections.push(Section::new(links));
        sections
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("check", RowEvent::Tap) => {
                self.updates.check_now(&self.env.waker);
                self.refresh();
            }
            ("whats_new", RowEvent::Tap) => {
                self.whats_new_sheet =
                    Some(WhatsNewSheet::for_version(cx.theme, cx.screen, &update::app_version(), cx.l10n));
            }
            ("auto_check", RowEvent::Switch(on)) => {
                save(&self.env.store, cx, "settings-what-update-checks", |s| s.check_updates = on);
            }
            ("go_back", RowEvent::Tap) => {
                if let Some((current, previous)) = &self.go_back {
                    self.go_back_sheet = Some(GoBackSheet::new(cx.theme, cx.screen, current, previous, cx.l10n));
                }
            }
            ("downloads", RowEvent::Tap) => {
                let (store, waker) = (self.env.store.clone(), self.env.waker.clone());
                return Action::Push(Box::new(DownloadsScreen::new(cx.theme, cx.screen, store, waker)));
            }
            _ => {}
        }
        Action::None
    }

    fn custom_height(&self, id: RowId, w: i32, t: &Theme, text: &mut TextRenderer) -> i32 {
        match (id, self.status.update()) {
            ("update_card", Some((offer, source))) => {
                let from_file = source == OfferSource::File;
                self.card(t, text, Rect::new(0, 0, w, 0), offer, from_file, self.env.store.l10n()).card.h
            }
            _ => t.mm(VERSION_MM),
        }
    }

    fn draw_custom(&mut self, id: RowId, rect: Rect, cx: &mut DrawCx) {
        let t = cx.theme;
        match (id, self.status.update().map(|(offer, source)| (offer.clone(), source == OfferSource::File))) {
            ("update_card", Some((offer, from_file))) => {
                let card = self.card(t, cx.text, rect, &offer, from_file, cx.l10n);
                if self.card_press.is_down() {
                    cx.canvas.fill_rounded_rect(card.card, t.radius, FILL);
                    cx.hint(card.card, RefreshMode::Fast);
                }
                cx.canvas.stroke_rounded_rect(card.card, t.radius, t.border as f32, INK);
                cx.paragraph(&card.title, t.button.gray(INK), card.title_rect, HAlign::Left);
                cx.paragraph(&card.sub, t.small.gray(INK2), card.sub_rect, HAlign::Left);
                self.update.place(card.button, t);
                self.update.draw(cx);
            }
            _ => {
                // The installed release, which a data-only release moves past the app's own version.
                let ver = self.status.current.to_string();
                let label = if self.status.update().is_some() {
                    cx.l10n.fmt("updates-installed-version", &[("version", ver.into())])
                } else {
                    format!("Verso {ver}")
                };
                cx.line(&label, t.body, rect, HAlign::Left);
            }
        }
    }

    fn custom_pressed(&self) -> u32 {
        u32::from(self.card_press.is_down()) | u32::from(self.update.is_pressed()) << 1
    }

    /// The download checks again anyway, so the card offers the update
    /// rather than checking.
    fn custom_gesture(&mut self, id: RowId, rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        if id == "version" {
            if self.version_press.on_gesture(g, rect) == Some(PressEvent::Tap) {
                self.tap_version(cx);
            }
            return Action::None;
        }
        let body = Rect { w: (self.update.rect().x - rect.x).max(0), ..rect };
        let tapped = self.update.on_gesture(g);
        if tapped || self.card_press.on_gesture(g, body) == Some(PressEvent::Tap) {
            self.open_offer(cx);
        }
        Action::None
    }

    fn has_overlay(&self) -> bool {
        self.offer.is_some() || self.go_back_sheet.is_some() || self.whats_new_sheet.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some(offer) = &mut self.offer {
            offer.draw(cx);
        }
        if let Some(sheet) = &self.go_back_sheet {
            sheet.draw(cx);
        }
        if let Some(sheet) = &mut self.whats_new_sheet {
            sheet.draw(cx);
        }
    }

    /// The open sheet's notes turn, as a swipe would turn them.
    fn overlay_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) {
        let turned = match (&mut self.whats_new_sheet, &self.go_back_sheet, &mut self.offer) {
            (Some(sheet), _, _) => sheet.on_key(key),
            (None, Some(_), _) => false,
            (None, None, Some(offer)) => offer.on_key(key),
            (None, None, None) => false,
        };
        if turned {
            cx.redraw();
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if let Some(sheet) = &mut self.whats_new_sheet {
            if sheet.on_gesture(g) {
                self.whats_new_sheet = None;
            }
            return Action::None;
        }
        if let Some(sheet) = &mut self.go_back_sheet {
            if sheet.on_gesture(g) == Some(false) {
                self.go_back_sheet = None;
            }
            return Action::None;
        }
        if let Some(offer) = &mut self.offer
            && let Some(event) = offer.on_gesture(g)
        {
            let offer = self.offer.take().expect("open");
            offer.apply(&event, &self.updates);
            self.refresh();
            if event == OfferEvent::Update {
                let (updates, waker) = (self.updates.clone(), self.env.waker.clone());
                let job = offer.job();
                return Action::Push(Box::new(UpdateScreen::new(cx.theme, cx.screen, updates, waker, job, cx)));
            }
        }
        Action::None
    }

    /// The update check finished.
    fn on_background(&mut self, cx: &mut EventCx) {
        if self.updates.revision() != self.status.revision {
            self.refresh();
            cx.redraw();
        }
    }

    /// Back from updating or Downloads.
    fn on_return(&mut self, _cx: &mut EventCx) {
        self.refresh();
    }

    fn deadline(&self) -> Option<Instant> {
        self.relabel_at.get()
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        self.schedule_relabel();
        cx.redraw();
        Action::None
    }

    fn has_pending_work(&self) -> bool {
        self.go_back_sheet.as_ref().is_some_and(|s| s.exit().is_some())
    }

    /// "Going back…" is on screen: the launcher does the rest.
    fn run_pending_work(&mut self, _cx: &mut EventCx) -> Action {
        self.go_back_sheet.as_ref().and_then(GoBackSheet::exit).unwrap_or(Action::None)
    }

    fn exit_refused(&mut self) {
        self.go_back_sheet = None;
        self.whats_new_sheet = None;
    }

    /// Scripted screenshots wait for a running check.
    fn busy(&self) -> bool {
        self.status.checking
    }
}

#[cfg(test)]
mod tests {
    use super::super::advanced::AdvancedPage;
    use super::super::screen::SettingsPage;
    use super::super::screen::tests::{draw, env, tap};
    use super::super::tests::offer;
    use super::*;
    use crate::screens::Screen;

    /// The card heads the page while an update is available and offers it;
    /// without one, Check for updates checks, and What's new and Go back
    /// open their sheets, which hold a turn of the screen.
    #[test]
    fn update_card_and_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = SettingsPage::new(&t, screen, store.clone(), UpdatesPage::new(env(&store)));
        let mut status = store.updates().status();
        status.state.available = Some(offer());
        let go_back = Some(("0.2.0".parse().unwrap(), "0.1.0".parse().unwrap()));
        page.page.set_status(status.clone(), go_back);
        draw(&mut page, &t, screen);
        let card = page.control("update_card");
        assert_eq!(card.y, t.top_bar + t.margin, "the card heads the page");
        assert!(!page.row_ids().contains(&"check"), "the card offers the update instead");
        tap(&mut page, &t, screen, Rect { w: t.mm(10.0), ..card });
        assert!(page.page.offer.is_some() && !page.can_auto_turn());
        page.page.offer = None;
        let update = page.page.update.rect();
        tap(&mut page, &t, screen, update);
        assert!(page.page.offer.is_some());
        page.page.offer = None;

        status.state.available = None;
        page.page.status = status;
        draw(&mut page, &t, screen);
        let check = page.control("check");
        assert!(check.y > page.control("version").bottom());
        let whats_new = page.control("whats_new");
        tap(&mut page, &t, screen, whats_new);
        assert!(page.page.whats_new_sheet.is_some() && !page.can_auto_turn());
        page.page.whats_new_sheet = None;
        let back = page.control("go_back");
        tap(&mut page, &t, screen, back);
        assert!(page.page.go_back_sheet.is_some());
        page.exit_refused();
        assert!(page.page.go_back_sheet.is_none() && page.can_auto_turn());
    }

    /// An update from a file says so on the card, and each refused file gets
    /// one line naming it and why (at most `MAX_REFUSED`).
    #[test]
    fn files_show_on_the_card_and_refused_ones_in_lines() {
        use crate::screens::update::sample_file;
        use verso_update::files::Reason::*;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = UpdatesPage::new(env(&store));
        let mut status = store.updates().status();
        let refused = [
            ("a.zip", OlderVersion),
            ("b.zip", NotReleaseZip),
            ("c.zip", NeedsNewer),
            ("d.zip", NotSigned),
            ("e.zip", Damaged),
        ];
        status.file = Some(sample_file(&[], &[], &refused));
        let ready = status.clone();
        page.set_status(status, None);
        let (offer, source) = page.status.update().map(|(o, s)| (o.clone(), s)).unwrap();
        assert_eq!(source, OfferSource::File);
        let card = page.card(&t, &mut TextRenderer::new(), screen, &offer, true, L10n::english());
        assert_eq!(card.sub, format!("Ready to install from a file on your {}", crate::platform::device_name()));
        // A part file still to copy: the update isn't ready.
        let mut waiting = page.status.clone();
        waiting.file = Some(sample_file(&[], &[("fonts", "fonts.tar.gz")], &[]));
        page.set_status(waiting, None);
        let card = page.card(&t, &mut TextRenderer::new(), screen, &offer, true, L10n::english());
        assert_eq!(card.sub, format!("On your {}, waiting for more files", crate::platform::device_name()));
        page.set_status(ready, None);
        let sections = page.sections();
        let note = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "refused_files").unwrap().note.as_deref();
        assert_eq!(
            note,
            Some(
                "a.zip is for an older Verso.\nb.zip isn’t a Verso release zip from 0.6.0 or later.\nc.zip needs a newer Verso."
            )
        );
        let more = [("d.zip", NotSigned), ("e.zip", Damaged)];
        page.status.file = Some(sample_file(&[], &[], &more));
        let sections = page.sections();
        let note = sections.iter().flat_map(|s| &s.rows).find(|r| r.id == "refused_files").unwrap().note.as_deref();
        assert_eq!(note, Some("d.zip isn’t signed by Verso, so it was ignored.\ne.zip is damaged."));

        // Tapping the card opens the sheet for the file.
        let mut page = SettingsPage::new(&t, screen, store.clone(), UpdatesPage::new(env(&store)));
        let mut status = store.updates().status();
        let shown = sample_file(&[], &[], &[]);
        status.file = Some(shown.clone());
        page.page.set_status(status, None);
        draw(&mut page, &t, screen);
        let card = page.control("update_card");
        tap(&mut page, &t, screen, Rect { w: t.mm(10.0), ..card });
        // The file goes meanwhile: the sheet still carries the offer it showed.
        let mut status = store.updates().status();
        status.file = None;
        page.page.set_status(status, None);
        let job = page.page.offer.as_ref().map(|o| o.job());
        assert!(matches!(job, Some(update::Job::UpdateFromFiles(a)) if Arc::ptr_eq(&a, &shown)));
    }

    /// Five taps on the version turn developer mode off, and the Developer
    /// screen's keep-awake with it; Advanced links to that screen only in
    /// developer mode.
    #[test]
    fn five_taps_on_the_version_switch_developer_mode() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        store.update_settings(|s| s.developer = true).unwrap();
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1264, 1680));
        let mut advanced = SettingsPage::new(&t, screen, store.clone(), AdvancedPage::new(store.clone()));
        draw(&mut advanced, &t, screen);
        let link = advanced.control("developer");
        let (Action::Push(mut developer), _) = tap(&mut advanced, &t, screen, link) else { panic!("no Developer") };
        // Its switch, below the top bar: keep awake.
        draw(developer.as_mut(), &t, screen);
        let x = screen.w - t.margin - t.mm(5.0);
        let y = t.top_bar + t.margin + t.mm(6.0);
        assert!(matches!(tap(developer.as_mut(), &t, screen, Rect::new(x, y, 1, 1)).0, Action::None));
        assert!(awake::kept_awake().unwrap());
        let mut updates = SettingsPage::new(&t, screen, store.clone(), UpdatesPage::new(env(&store)));
        draw(&mut updates, &t, screen);
        let version = updates.control("version");
        for _ in 0..5 {
            tap(&mut updates, &t, screen, version);
        }
        assert!(!store.settings().developer && !awake::kept_awake().unwrap());
        assert!(!advanced.row_ids().contains(&"developer"));
    }
}
