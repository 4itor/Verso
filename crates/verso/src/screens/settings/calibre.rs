//! Settings → Library → Calibre: Connect (the Calibre screen),
//! calibre's address (found on the network when empty), the password calibre
//! asks for, and the folder books go to. The address and the password are
//! typed in a panel above the keyboard, as on the sync Server page.
use crate::calibre::connection::{DEFAULT_PORT, parse_address};
use crate::geom::Rect;
use crate::i18n::L10n;
use crate::platform::TextInput;
use crate::screens::calibre::CalibreScreen;
use crate::screens::{Action, EventCx};
use crate::store::Settings;
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widgets::ButtonKind;

use super::input_panel::{InputPanel, PanelEvent};
use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, catalogs, save};

/// The Calibre row's value: Automatic, or the typed address.
pub(super) fn summary(s: &Settings, l10n: L10n) -> String {
    match s.calibre.address.trim() {
        "" => l10n.t("calibre-address-automatic").into_owned(),
        typed => typed.to_owned(),
    }
}

/// The message for a typed address that can't be saved. The content server's
/// address (`http://host:8080/opds`) is easy to type here by mistake, so a web
/// address or a path points to Catalogs, unless its port is this connection's.
fn address_problem(typed: &str) -> Option<&'static str> {
    if typed.is_empty() || parse_address(typed).is_some() {
        None
    } else if typed.contains('/') && !typed.contains(&format!(":{DEFAULT_PORT}")) {
        Some("calibre-address-is-catalog")
    } else {
        Some("calibre-address-invalid")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Address,
    Password,
}

pub(super) struct CalibrePage {
    env: Env,
    screen: Rect,
    /// The field being typed, with its panel open.
    pub(super) editing: Option<(Field, InputPanel)>,
}

impl CalibrePage {
    pub(super) fn new(screen: Rect, env: Env) -> Self {
        Self { env, screen, editing: None }
    }

    /// Opens `field`'s panel with its saved value.
    fn edit(&mut self, field: Field, t: &Theme, l10n: L10n) {
        let s = self.env.store.settings();
        let (heading, placeholder, value) = match field {
            Field::Address => {
                (l10n.t("calibre-address"), l10n.t("calibre-address-automatic"), s.calibre.address.clone())
            }
            Field::Password => (l10n.t("calibre-password"), l10n.t("calibre-password"), s.calibre.password.clone()),
        };
        let mut panel = InputPanel::new(t, self.screen, &s.keyboard_layouts, heading, placeholder, l10n);
        if field == Field::Password {
            panel = panel.masked();
        }
        panel.open(t, &value, 256);
        self.editing = Some((field, panel));
    }

    /// Saves what was typed; an address that can't be one stays, with a
    /// toast. Empty is Automatic, or no password. The password is kept as
    /// typed: calibre hashes its spaces too.
    fn save_field(&mut self, cx: &mut EventCx) {
        let Some((field, panel)) = &self.editing else { return };
        let field = *field;
        let typed = match field {
            Field::Address => panel.field.value().trim().to_owned(),
            Field::Password => panel.field.value().to_owned(),
        };
        let store = &self.env.store;
        let saved = match field {
            Field::Address if let Some(why) = address_problem(&typed) => return cx.toast(cx.l10n.t(why), None),
            Field::Address => save(store, cx, "settings-what-calibre-address", |s| s.calibre.address = typed),
            Field::Password => save(store, cx, "settings-what-calibre-password", |s| s.calibre.password = typed),
        };
        if saved {
            self.editing = None;
        }
    }

    fn apply_input(&mut self, input: &TextInput, cx: &mut EventCx) {
        if matches!(input, TextInput::Submit) {
            self.save_field(cx);
        } else if let Some((_, panel)) = &mut self.editing {
            panel.field.edit(input);
        }
    }
}

impl Page for CalibrePage {
    fn id(&self) -> PageId {
        PageId::Calibre
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.env.store.settings();
        let l10n = self.env.store.l10n();
        let password = match s.calibre.password.is_empty() {
            true => l10n.t("calibre-password-none").into_owned(),
            false => "••••••••".into(),
        };
        vec![
            Section::new(vec![
                Row::button("connect", l10n.t("calibre-connect"), ButtonKind::Primary)
                    .note(l10n.t("calibre-connect-note"))
                    .keywords(l10n.keywords("calibre-kw-connect")),
            ]),
            Section::new(vec![
                Row::link("address", l10n.t("calibre-address"))
                    .value(summary(&s, l10n))
                    .keywords(l10n.keywords("calibre-kw-address")),
                Row::text("address_note", l10n.t("calibre-address-note")),
                Row::link("password", l10n.t("calibre-password"))
                    .value(password)
                    .keywords(l10n.keywords("calibre-kw-password")),
                Row::link("folder", PageId::CalibreFolder.title(l10n))
                    .value(catalogs::calibre_folder_summary(&self.env.store))
                    .keywords(l10n.keywords("settings-kw-calibre-folder"))
                    .opens(PageId::CalibreFolder),
            ]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("connect", RowEvent::Tap) => {
                let (store, waker) = (self.env.store.clone(), self.env.waker.clone());
                return Action::Push(Box::new(CalibreScreen::new(cx.theme, cx.screen, store, waker)));
            }
            ("address", RowEvent::Tap) => self.edit(Field::Address, cx.theme, cx.l10n),
            ("password", RowEvent::Tap) => self.edit(Field::Password, cx.theme, cx.l10n),
            ("folder", RowEvent::Tap) => {
                return Action::Push(PageId::CalibreFolder.open(cx.theme, cx.screen, &self.env));
            }
            _ => {}
        }
        Action::None
    }

    fn has_overlay(&self) -> bool {
        self.editing.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some((_, panel)) = &mut self.editing {
            panel.draw(cx);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        let Some((_, panel)) = &mut self.editing else { return Action::None };
        match panel.on_gesture(g, cx.theme) {
            Some(PanelEvent::Input(input)) => self.apply_input(&input, cx),
            Some(PanelEvent::Cancel) => self.editing = None,
            Some(PanelEvent::Save) => self.save_field(cx),
            None => {}
        }
        Action::None
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        if self.editing.is_none() {
            return false;
        }
        cx.redraw();
        self.apply_input(input, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalogue_address_points_to_catalogs() {
        for (typed, problem) in [
            ("", None),
            ("192.168.1.20:9090", None),
            ("10.0.0.5:8080/opds", Some("calibre-address-is-catalog")),
            ("http://10.0.0.5:8080", Some("calibre-address-is-catalog")),
            ("http://192.168.1.20:9090", Some("calibre-address-invalid")),
            ("desk:port", Some("calibre-address-invalid")),
        ] {
            assert_eq!(address_problem(typed), problem, "{typed}");
        }
    }
}
