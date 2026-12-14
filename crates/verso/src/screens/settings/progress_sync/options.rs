//! Settings → Reading → Progress sync → Sync options: when Automatic
//! checking runs (at book open, on wake), how often Automatic sending pushes
//! while reading, when opening, waking and closing may turn Wi-Fi on
//! under Automatic Wi-Fi, and how books are matched across devices.
use std::borrow::Cow;

use crate::i18n::L10n;
use crate::screens::{Action, EventCx};
use crate::store::{Settings, Store};
use crate::sync::{Direction, Matching, SEND_EVERY, WifiRule};

use super::super::model::{Page, Row, RowEvent, RowId, Section};
use super::super::{PageId, join, save};
use super::index;

fn send_every_names(l10n: L10n) -> [Cow<'static, str>; 4] {
    [
        l10n.t("switch-off"),
        l10n.count("sync-opt-minutes", 1).into(),
        l10n.count("sync-opt-minutes", 5).into(),
        l10n.count("sync-opt-minutes", 15).into(),
    ]
}

const WIFI_RULES: [WifiRule; 5] =
    [WifiRule::Never, WifiRule::Battery10, WifiRule::Battery20, WifiRule::Battery30, WifiRule::Always];
fn wifi_rule_names(l10n: L10n) -> [Cow<'static, str>; 5] {
    [l10n.t("sync-opt-never"), "10%+".into(), "20%+".into(), "30%+".into(), l10n.t("sync-opt-always")]
}

const MATCHINGS: [Matching; 2] = [Matching::Contents, Matching::Filename];
fn matching_names(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("sync-opt-match-contents"), l10n.t("sync-opt-match-filename")]
}

/// The Sync options row's value: "Default" when every option has its default,
/// else a short summary of what changed.
pub(in crate::screens::settings) fn options_summary(s: &Settings, l10n: L10n) -> String {
    let sync = &s.progress_sync;
    let checks = match (sync.check_on_open, sync.check_on_wake) {
        (true, true) => None,
        (true, false) => Some(l10n.t("sync-opt-open-only").into_owned()),
        (false, true) => Some(l10n.t("sync-opt-wake-only").into_owned()),
        (false, false) => Some(l10n.t("sync-opt-checks-off").into_owned()),
    };
    let interval = match sync.send_every {
        5 => None,
        0 => Some(l10n.t("sync-opt-no-reading-send").into_owned()),
        m => Some(l10n.count("sync-opt-every-min", usize::try_from(m).unwrap_or(usize::MAX))),
    };
    let wifi = match sync.wifi {
        WifiRule::Battery20 => None,
        WifiRule::Never => Some(l10n.t("sync-opt-wifi-never").into_owned()),
        WifiRule::Battery10 => Some("Wi-Fi 10%+".into()),
        WifiRule::Battery30 => Some("Wi-Fi 30%+".into()),
        WifiRule::Always => Some(l10n.t("sync-opt-wifi-always").into_owned()),
    };
    let matching = (sync.matching == Matching::Filename).then(|| l10n.t("sync-opt-by-filename").into_owned());
    let line = join(&[checks, interval, wifi, matching]);
    if line.is_empty() { l10n.t("sync-opt-default").into_owned() } else { line }
}

pub(in crate::screens::settings) struct SyncOptionsPage {
    store: Store,
}

impl SyncOptionsPage {
    pub(in crate::screens::settings) fn new(store: Store) -> Self {
        Self { store }
    }
}

impl Page for SyncOptionsPage {
    fn id(&self) -> PageId {
        PageId::ProgressSyncOptions
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store.settings();
        let l10n = self.store.l10n();
        let sync = &s.progress_sync;
        let check_auto = sync.check == Direction::Automatic;
        let send_auto = sync.send == Direction::Automatic;

        let open_row = Row::switch("check_on_open", l10n.t("sync-opt-check-open"), sync.check_on_open)
            .enabled(check_auto)
            .keywords(l10n.keywords("sync-opt-kw-check-open"));
        let wake_label = l10n.fmt("sync-opt-check-wake", &[("device", crate::platform::device_name().into())]);
        let mut wake_row = Row::switch("check_on_wake", wake_label, sync.check_on_wake)
            .enabled(check_auto)
            .keywords(l10n.keywords("sync-opt-kw-check-wake"));
        if !check_auto {
            wake_row = wake_row.note(l10n.t("sync-opt-check-manual-note"));
        } else if !sync.check_on_open && !sync.check_on_wake {
            wake_row = wake_row.note(l10n.t("sync-opt-both-checks-off-note"));
        }

        let send_row = Row::choice(
            "send_every",
            l10n.t("sync-opt-send-reading"),
            send_every_names(l10n),
            Some(index(&SEND_EVERY, &sync.send_every)),
        )
        .enabled(send_auto)
        .note(l10n.t(if send_auto { "sync-opt-send-every-note" } else { "sync-opt-send-manual-note" }))
        .keywords(l10n.keywords("sync-opt-kw-send-every"));

        let wifi_auto = s.wifi_auto && self.store.wifi().auto_available();
        let wifi_row = Row::choice(
            "wifi",
            l10n.t("sync-opt-turn-wifi"),
            wifi_rule_names(l10n),
            Some(index(&WIFI_RULES, &sync.wifi)),
        )
        .proportional()
        .enabled(wifi_auto)
        .note(l10n.t(if wifi_auto { "sync-opt-wifi-auto-note" } else { "sync-opt-wifi-manual-note" }))
        .keywords(l10n.keywords("sync-opt-kw-wifi"));

        let matching_row = Row::choice(
            "matching",
            l10n.t("sync-opt-match"),
            matching_names(l10n),
            Some(index(&MATCHINGS, &sync.matching)),
        )
        .note(l10n.t("sync-opt-match-note"))
        .keywords(l10n.keywords("sync-opt-kw-match"));

        vec![
            Section::new(vec![open_row, wake_row]),
            Section::new(vec![send_row]),
            Section::new(vec![wifi_row, matching_row]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("check_on_open", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-sync-options", |s| s.progress_sync.check_on_open = on);
            }
            ("check_on_wake", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-sync-options", |s| s.progress_sync.check_on_wake = on);
            }
            ("send_every", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-sync-options", |s| s.progress_sync.send_every = SEND_EVERY[i]);
            }
            ("wifi", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-sync-options", |s| s.progress_sync.wifi = WIFI_RULES[i]);
            }
            ("matching", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-sync-options", |s| s.progress_sync.matching = MATCHINGS[i]);
            }
            _ => {}
        }
        Action::None
    }
}
