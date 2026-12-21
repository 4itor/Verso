//! View-layer formatting of domain types into localized strings.
//!
//! Domain crates and modules (`clock`, `library`, `page_layout`, `store`,
//! `update`, `dictionary`) stay language-neutral; screens call these helpers
//! with their current [`L10n`].

use std::borrow::Cow;

use fluent_bundle::FluentValue;
use verso_update::Error as ReleaseError;
use verso_update::check::ModuleRefusal;
use verso_update::launcher::Reason;

use crate::annotations::{Color, Style};
use crate::clock::LocalDateTime;
use crate::dictionary::downloads::InstallError;
use crate::dictionary::languages::normalize_language;
use crate::home_card::HomeItem;
use crate::i18n::L10n;
use crate::library::Metadata;
use crate::library::groups::{Browse, Group, ReadingStatus};
use crate::library::language::DetectedLanguage;
use crate::library::sort::Sort;
use crate::net::FetchError;
use crate::online::Error as OnlineError;
use crate::online::translate::KeyError;
use crate::page_layout::BarItem;
use crate::platform::{NetError, ssh};
use crate::store::AutoRotate;
use crate::sync::service::SignInError;
use crate::sync::{AddressError, Preset, SyncError};
use crate::update::download::{DownloadError, MIN_BATTERY};
use crate::update::{CheckError, CheckFailure, OfferSource, Status};

const SHORT_MONTH_KEYS: [&str; 12] = [
    "month-short-1",
    "month-short-2",
    "month-short-3",
    "month-short-4",
    "month-short-5",
    "month-short-6",
    "month-short-7",
    "month-short-8",
    "month-short-9",
    "month-short-10",
    "month-short-11",
    "month-short-12",
];

const LONG_MONTH_KEYS: [&str; 12] = [
    "month-long-1",
    "month-long-2",
    "month-long-3",
    "month-long-4",
    "month-long-5",
    "month-long-6",
    "month-long-7",
    "month-long-8",
    "month-long-9",
    "month-long-10",
    "month-long-11",
    "month-long-12",
];

const GENITIVE_MONTH_KEYS: [&str; 12] = [
    "month-genitive-1",
    "month-genitive-2",
    "month-genitive-3",
    "month-genitive-4",
    "month-genitive-5",
    "month-genitive-6",
    "month-genitive-7",
    "month-genitive-8",
    "month-genitive-9",
    "month-genitive-10",
    "month-genitive-11",
    "month-genitive-12",
];

/// Browse view label (`Folders`, `All books`, `Authors`, ...).
pub fn browse_label(browse: Browse, l10n: L10n) -> Cow<'static, str> {
    let key = match browse {
        Browse::Folders => "browse-folders",
        Browse::Books => "browse-all-books",
        Browse::Authors => "browse-authors",
        Browse::Series => "browse-series",
        Browse::Genres => "browse-genres",
        Browse::Status => "browse-status",
    };
    l10n.t(key)
}

/// Counted label for a browse view (`3 authors`, `1 series`, ...).
pub fn browse_counted(browse: Browse, count: usize, l10n: L10n) -> String {
    let key = match browse {
        Browse::Folders => "browse-count-folders",
        Browse::Books => "browse-count-books",
        Browse::Authors => "browse-count-authors",
        Browse::Series => "browse-count-series",
        Browse::Genres => "browse-count-genres",
        Browse::Status => "browse-count-groups",
    };
    l10n.count(key, count)
}

/// Reading status category name.
pub fn reading_status_name(status: ReadingStatus, l10n: L10n) -> Cow<'static, str> {
    let key = match status {
        ReadingStatus::Reading => "status-reading",
        ReadingStatus::Unread => "status-unread",
        ReadingStatus::Finished => "status-finished",
        ReadingStatus::DidNotFinish => "status-did-not-finish",
    };
    l10n.t(key)
}

/// A library group's name: Status, Unknown author and Standalones are worded
/// here, the others named by their books.
pub fn group_display_name<'a>(browse: Browse, group: &'a Group, l10n: L10n) -> Cow<'a, str> {
    if browse == Browse::Status
        && let Some(status) = ReadingStatus::from_key(&group.key)
    {
        return reading_status_name(status, l10n);
    }
    if browse == Browse::Authors && group.key.is_empty() {
        return l10n.t("library-unknown-author");
    }
    if browse == Browse::Series && group.key.is_empty() {
        return l10n.t("library-standalones");
    }
    Cow::Borrowed(&group.name)
}

/// Sort menu label.
pub fn sort_label(sort: Sort, l10n: L10n) -> Cow<'static, str> {
    let key = match sort {
        Sort::Title => "sort-title",
        Sort::Author => "sort-author",
        Sort::Series => "sort-series",
        Sort::RecentlyRead => "sort-recently-read",
        Sort::RecentlyAdded => "sort-recently-added",
    };
    l10n.t(key)
}

/// Page bar item name in Settings.
pub fn bar_item_label(item: BarItem, l10n: L10n) -> Cow<'static, str> {
    let key = match item {
        BarItem::ChapterTitle => "bar-item-chapter-title",
        BarItem::ChapterPagesLeft => "bar-item-chapter-pages-left",
        BarItem::BookTitle => "bar-item-book-title",
        BarItem::Author => "bar-item-author",
        BarItem::PagesLeft => "bar-item-pages-left",
        BarItem::PageInChapter => "bar-item-page-in-chapter",
        BarItem::TimeLeftChapter => "bar-item-time-left-chapter",
        BarItem::Percent => "bar-item-percent",
        BarItem::PageTotal => "bar-item-page-total",
        BarItem::BookPage => "bar-item-book-page",
        BarItem::TimeLeftBook => "bar-item-time-left-book",
        BarItem::Clock24 => "bar-item-clock-24",
        BarItem::Clock12 => "bar-item-clock-12",
        BarItem::Battery => "bar-item-battery",
    };
    l10n.t(key)
}

/// Home card item name in Settings: the reader bar's own name where it has
/// one, and Series and Synopsis their own.
pub fn home_item_label(item: HomeItem, l10n: L10n) -> Cow<'static, str> {
    match item.bar_item() {
        Some(bar) => bar_item_label(bar, l10n),
        None if item == HomeItem::Series => l10n.t("home-item-series"),
        None => l10n.t("home-item-synopsis"),
    }
}

/// Annotation style label.
pub fn style_name(style: Style, l10n: L10n) -> Cow<'static, str> {
    let key = match style {
        Style::Highlight => "annotation-style-highlight",
        Style::Underline => "annotation-style-underline",
        Style::Strikethrough => "annotation-style-strikethrough",
    };
    l10n.t(key)
}

/// Annotation highlight colour label.
pub fn color_name(color: Color, l10n: L10n) -> Cow<'static, str> {
    let key = match color {
        Color::Yellow => "color-yellow",
        Color::Orange => "color-orange",
        Color::Blue => "color-blue",
        Color::Pink => "color-pink",
        Color::Green => "color-green",
    };
    l10n.t(key)
}

/// Auto-rotate option label.
pub fn auto_rotate_label(rotate: AutoRotate, l10n: L10n) -> Cow<'static, str> {
    let key = match rotate {
        AutoRotate::Off => "auto-rotate-off",
        AutoRotate::Portrait => "auto-rotate-portrait",
        AutoRotate::Landscape => "auto-rotate-landscape",
        AutoRotate::All => "auto-rotate-all",
    };
    l10n.t(key)
}

/// Compact reading duration (`< 1 min`, `12 min`, `1 h`, `1 h 5 min`).
pub fn duration(seconds: f32, l10n: L10n) -> String {
    let minutes = (seconds / 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, 0) => l10n.t("duration-under-min").into_owned(),
        (0, m) => l10n.fmt("duration-min", &[("minutes", FluentValue::from(m))]),
        (h, 0) => l10n.fmt("duration-hours", &[("hours", FluentValue::from(h))]),
        (h, m) => l10n.fmt("duration-hours-min", &[("hours", FluentValue::from(h)), ("minutes", FluentValue::from(m))]),
    }
}

/// `value` with `places` decimals and the language's decimal separator
/// (`6.1`, `6,1`). Fluent prints numbers with a dot whatever the language,
/// so screens pass decimals to messages as text made here.
pub fn decimal(value: f64, places: usize, l10n: L10n) -> String {
    let text = format!("{value:.places$}");
    match l10n.t("decimal-separator") {
        sep if sep == "." => text,
        sep => text.replace('.', &sep),
    }
}

/// `6.1 MB`, never `0.0 MB`; `2.4 GB` from a gigabyte.
pub fn file_size(bytes: u64, l10n: L10n) -> String {
    if bytes >= 1_000_000_000 {
        let value = decimal(bytes as f64 / 1e9, 1, l10n);
        return l10n.fmt("size-gb", &[("value", value.into())]);
    }
    let value = decimal((bytes as f64 / 1e6).max(0.1), 1, l10n);
    l10n.fmt("size-mb", &[("value", value.into())])
}

/// Abbreviated month name (`month` is 1..=12).
pub fn short_month(month: u8, l10n: L10n) -> Cow<'static, str> {
    let index = usize::from(month.clamp(1, 12) - 1);
    l10n.t(SHORT_MONTH_KEYS[index])
}

/// Full month name on its own, as in a heading (`month` is 1..=12).
pub fn long_month(month: u8, l10n: L10n) -> Cow<'static, str> {
    let index = usize::from(month.clamp(1, 12) - 1);
    l10n.t(LONG_MONTH_KEYS[index])
}

/// Full month name after the day in a date: Russian puts it in the
/// genitive («5 мая»).
pub fn date_month(month: u8, l10n: L10n) -> Cow<'static, str> {
    let index = usize::from(month.clamp(1, 12) - 1);
    l10n.t(GENITIVE_MONTH_KEYS[index])
}

/// First uppercase character of the month's short name (UTF-8 safe).
pub fn month_initial(month: u8, l10n: L10n) -> String {
    short_month(month, l10n).chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// Calendar date (`23 Nov 2026`).
pub fn date_ymd(year: i32, month: u8, day: u8, l10n: L10n) -> String {
    l10n.fmt("clock-date", &[("day", day.into()), ("month", short_month(month, l10n).into()), ("year", year.into())])
}

/// Calendar date (`23 Nov 2026`, or `23 Nov` when in `today_year`).
pub fn date_short_or_year(year: i32, month: u8, day: u8, today_year: i32, l10n: L10n) -> String {
    if year == today_year {
        l10n.fmt("clock-date-short", &[("day", day.into()), ("month", short_month(month, l10n).into())])
    } else {
        date_ymd(year, month, day, l10n)
    }
}

/// Calendar date of a [`LocalDateTime`].
pub fn date(dt: LocalDateTime, l10n: L10n) -> String {
    date_ymd(dt.year, dt.month, dt.day, l10n)
}

/// Relative timestamp (`today at 14:02`, `yesterday at 23:59`, `on 27 Feb`, `on 3 Nov 2025`).
pub fn since(dt: LocalDateTime, now: LocalDateTime, l10n: L10n) -> String {
    let time = dt.time.h24();
    match now.days() - dt.days() {
        0 => l10n.fmt("clock-since-today", &[("time", time.into())]),
        1 => l10n.fmt("clock-since-yesterday", &[("time", time.into())]),
        _ if dt.year == now.year => {
            l10n.fmt("clock-since-month-day", &[("day", dt.day.into()), ("month", short_month(dt.month, l10n).into())])
        }
        _ => l10n.fmt(
            "clock-since-date",
            &[("day", dt.day.into()), ("month", short_month(dt.month, l10n).into()), ("year", dt.year.into())],
        ),
    }
}

/// Short relative day label (`today`, `yesterday`, `3 days ago`, `21 Feb`, `3 Nov 2025`).
pub fn ago(dt: LocalDateTime, now: LocalDateTime, l10n: L10n) -> String {
    match now.days() - dt.days() {
        0 => l10n.t("clock-ago-today").into_owned(),
        1 => l10n.t("clock-ago-yesterday").into_owned(),
        days @ 2..=7 => l10n.count("clock-ago-days", days as usize),
        _ => date_short_or_year(dt.year, dt.month, dt.day, now.year, l10n),
    }
}

/// Localized [`since`] from a Unix timestamp when positive and convertible.
pub fn since_unix(timestamp: u64, now: Option<LocalDateTime>, l10n: L10n) -> Option<String> {
    if timestamp == 0 {
        return None;
    }
    let dt = LocalDateTime::at(timestamp)?;
    Some(match now {
        Some(now) => since(dt, now, l10n),
        None => date(dt, l10n),
    })
}

/// A normalized language's name in the interface language, worded to sit
/// inside a sentence (Russian `немецкий`). A language without a message
/// keeps its English name from the table, or its code when unknown. Logs
/// and saved data use the table's English name, never this.
pub fn language_name(code: &str, l10n: L10n) -> Cow<'_, str> {
    l10n.get(&format!("language-name-{code}"))
        .unwrap_or_else(|| Cow::Borrowed(crate::dictionary::languages::language_name(code)))
}

/// A language's name standing alone, as a row or button label: with a
/// capital, as Russian names are lowercase inside a sentence.
/// An unknown code stays as it is.
pub fn language_label(code: &str, l10n: L10n) -> Cow<'_, str> {
    let Some(name) = l10n.get(&format!("language-name-{code}")) else { return language_name(code, l10n) };
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => Cow::Owned(first.to_uppercase().chain(chars).collect()),
        _ => name,
    }
}

/// Human-readable description of a book's language and detected fallback.
pub fn language_describe(tag: &str, detected: Option<&DetectedLanguage>, l10n: L10n) -> String {
    let tag = tag.trim();
    let tagged = normalize_language(tag);
    let tag_name = if crate::dictionary::languages::language_name(&tagged) == tagged {
        tag.to_owned()
    } else {
        language_name(&tagged, l10n).into_owned()
    };
    match detected.and_then(DetectedLanguage::trusted) {
        Some(code) if code == tagged => tag_name,
        Some(code) => {
            let name = language_name(code, l10n);
            if tag.is_empty() {
                l10n.fmt("library-language-detected", &[("language", name.into())])
            } else {
                l10n.fmt("library-language-detected-tagged", &[("language", name.into()), ("tagged", tag_name.into())])
            }
        }
        None if tag.is_empty() => l10n.t("library-language-unknown").into_owned(),
        None => tag_name,
    }
}

/// Book series label (`Mistborn · Book 1` or just `Mistborn`).
pub fn series_label(meta: &Metadata, l10n: L10n) -> Option<String> {
    if meta.series.is_empty() {
        return None;
    }
    let number = crate::library::series_number(&meta.series_index);
    Some(if number.is_empty() {
        meta.series.clone()
    } else {
        let series = crate::gfx::isolate_bidi(&meta.series);
        l10n.fmt("book-series-number", &[("series", series.into()), ("number", number.into())])
    })
}

/// Settings update-check error explanation.
pub fn check_error_plain(error: &CheckError, l10n: L10n) -> String {
    check_failure(error.failure(), l10n)
}

/// A failed update check, as `state.json` remembers it.
pub fn check_failure(failure: CheckFailure, l10n: L10n) -> String {
    let key = match failure {
        CheckFailure::Tls => {
            return l10n.fmt("update-err-tls", &[("device", crate::platform::device_name().into())]);
        }
        CheckFailure::Status(code) => return l10n.fmt("update-err-http-status", &[("code", code.into())]),
        CheckFailure::WifiOff => "update-err-wifi-off",
        CheckFailure::NotConnected => "update-err-not-connected",
        CheckFailure::NoConnection => "update-err-no-connection",
        CheckFailure::Timeout => "update-err-timeout",
        CheckFailure::Unreachable => "update-err-unreachable",
        CheckFailure::NotFound => "update-err-not-found",
        CheckFailure::TooLarge => "update-err-too-large",
        CheckFailure::Insecure => "update-err-insecure",
        CheckFailure::Download => "update-err-fetch-other",
        CheckFailure::NoKeys => "update-err-no-keys",
        CheckFailure::NeedsNewer => "update-err-needs-newer",
        CheckFailure::Manifest => "update-err-manifest",
        CheckFailure::Unsigned => "update-err-unsigned",
        CheckFailure::Stale => "update-err-stale",
        CheckFailure::Unread => "update-err-unread",
        CheckFailure::Unknown => "update-err-unknown",
    };
    l10n.t(key).into_owned()
}

/// Summary line shown under the version in Updates settings. `when` says
/// when a Unix time was (`today at 14:02`, see [`since_unix`]).
pub fn update_status_note(status: &Status, when: impl Fn(u64) -> String, l10n: L10n) -> String {
    if status.checking {
        return l10n.t("update-status-checking").into_owned();
    }
    if let Some((offer, OfferSource::File)) = status.update() {
        let args = [("version", offer.version.to_string().into()), ("device", crate::platform::device_name().into())];
        let blocked = status.file.as_deref().is_some_and(|f| f.blocked());
        return l10n.fmt(if blocked { "update-status-from-file-blocked" } else { "update-status-from-file" }, &args);
    }
    if let Some(problem) = &status.problem {
        return check_error_plain(problem, l10n);
    }
    let when = |at: u64| FluentValue::from(when(at));
    let s = &status.state;
    if let Some(error) = &s.error {
        let error = check_failure(CheckFailure::parse(error), l10n);
        let (key, mut args) = match (s.attempted, s.checked) {
            (None, None) => return error,
            (Some(tried), None) => ("update-status-error-tried", vec![("tried", when(tried))]),
            (None, Some(checked)) => ("update-status-error-checked", vec![("checked", when(checked))]),
            (Some(tried), Some(checked)) => {
                ("update-status-error-tried-checked", vec![("tried", when(tried)), ("checked", when(checked))])
            }
        };
        args.push(("error", error.into()));
        return l10n.fmt(key, &args);
    }
    if let Some(offer) = s.available.as_ref().filter(|o| o.version > status.current) {
        let key = match (s.is_skipped(&offer.version), s.checked.is_some()) {
            (false, false) => "update-status-available",
            (false, true) => "update-status-available-checked",
            (true, false) => "update-status-available-skipped",
            (true, true) => "update-status-available-skipped-checked",
        };
        let mut args =
            vec![("version", offer.version.to_string().into()), ("size", file_size(offer.download, l10n).into())];
        args.extend(s.checked.map(|at| ("checked", when(at))));
        return l10n.fmt(key, &args);
    }
    match s.checked {
        Some(at) => l10n.fmt("update-status-up-to-date", &[("checked", when(at))]),
        None => l10n.t("update-status-never-checked").into_owned(),
    }
}

/// Update screen heading for a download error.
pub fn download_error_title(error: &DownloadError, l10n: L10n) -> Cow<'static, str> {
    use FetchError as F;
    let key = match error {
        DownloadError::Check(CheckError::WifiOff) => "update-dl-title-wifi-off",
        DownloadError::Check(CheckError::NotConnected) => "update-dl-title-not-connected",
        DownloadError::Check(CheckError::NoConnection) => "update-dl-title-no-connection",
        DownloadError::Check(CheckError::Fetch(F::Tls(_))) => "update-dl-title-tls",
        DownloadError::Check(CheckError::Fetch(_)) => "update-dl-title-server",
        DownloadError::Check(CheckError::Release(_)) | DownloadError::Damaged(_) => "update-dl-title-verification",
        DownloadError::PartDamaged(_) => "update-dl-title-part-damaged",
        DownloadError::FilesChanged => "update-dl-title-files-changed",
        DownloadError::Blocked(_) => "update-dl-title-blocked",
        DownloadError::Check(CheckError::Refused(_)) => "update-dl-title-refused",
        DownloadError::Check(CheckError::Unread) => "update-dl-title-unread",
        DownloadError::LowBattery(_) => "update-dl-title-low-battery",
        DownloadError::NotEnoughSpace { .. } | DownloadError::DiskFull => "update-dl-title-no-space",
        DownloadError::UpToDate => "update-dl-title-up-to-date",
        DownloadError::ReleaseChanged(_) => "update-dl-title-newer",
        DownloadError::Module(ModuleRefusal::UpdateFirst) => "update-dl-title-update-first",
        DownloadError::Module(ModuleRefusal::Installed) => "update-dl-title-already-installed",
        DownloadError::Module(ModuleRefusal::Unknown) => "update-dl-title-unavailable",
        DownloadError::NotInstalled => "update-dl-title-already-removed",
        DownloadError::Network(_) => "update-dl-title-stopped",
        DownloadError::Storage(_) => "update-dl-title-save",
        DownloadError::Cancelled => "update-dl-title-cancelled",
    };
    l10n.t(key)
}

/// Update screen explanation for a download error.
pub fn download_error_plain(error: &DownloadError, l10n: L10n) -> String {
    let device = crate::platform::device_name();
    match error {
        DownloadError::Check(CheckError::WifiOff) => l10n.t("update-dl-err-wifi-off").into_owned(),
        DownloadError::Check(CheckError::NotConnected) => l10n.t("update-dl-err-not-connected").into_owned(),
        DownloadError::Check(CheckError::Release(ReleaseError::Manifest(_))) => {
            l10n.t("update-dl-err-manifest").into_owned()
        }
        DownloadError::Check(CheckError::Release(_)) => l10n.t("update-dl-err-unsigned").into_owned(),
        DownloadError::Check(e) => check_error_plain(e, l10n),
        DownloadError::LowBattery(percent) => {
            l10n.fmt("update-dl-err-low-battery", &[("percent", (*percent).into()), ("min", MIN_BATTERY.into())])
        }
        DownloadError::NotEnoughSpace { needed, free } => l10n.fmt(
            "update-dl-err-no-space",
            &[("size", file_size(needed.saturating_sub(*free), l10n).into()), ("device", device.into())],
        ),
        DownloadError::DiskFull => l10n.fmt("update-dl-err-disk-full", &[("device", device.into())]),
        DownloadError::UpToDate => l10n.t("update-dl-err-up-to-date").into_owned(),
        DownloadError::ReleaseChanged(v) => {
            l10n.fmt("update-dl-err-release-changed", &[("version", v.to_string().into())])
        }
        DownloadError::Module(ModuleRefusal::UpdateFirst) => l10n.t("update-dl-err-module-update-first").into_owned(),
        DownloadError::Module(ModuleRefusal::Installed) => l10n.t("update-dl-err-module-installed").into_owned(),
        DownloadError::Module(ModuleRefusal::Unknown) => l10n.t("update-dl-err-module-unknown").into_owned(),
        DownloadError::NotInstalled => l10n.t("update-dl-err-not-installed").into_owned(),
        DownloadError::Network(_) => l10n.t("update-dl-err-network").into_owned(),
        DownloadError::Damaged(_) => l10n.t("update-dl-err-damaged").into_owned(),
        DownloadError::PartDamaged(file) => l10n.fmt("update-dl-err-part-damaged", &[("file", file.as_str().into())]),
        DownloadError::FilesChanged => l10n.fmt("update-dl-err-files-changed", &[("device", device.into())]),
        DownloadError::Blocked(files) => l10n.fmt("update-dl-err-blocked", &[("files", files.join(", ").into())]),
        DownloadError::Storage(_) => l10n.fmt("update-dl-err-storage", &[("device", device.into())]),
        DownloadError::Cancelled => l10n.t("update-dl-err-cancelled").into_owned(),
    }
}

/// Why the launcher went back, for the rollback sheet; None when the person
/// asked.
pub fn rollback_reason(reason: &Reason, l10n: L10n) -> Option<String> {
    Some(match reason {
        Reason::Requested => return None,
        Reason::Exit(code) => l10n.fmt("rollback-reason-exit", &[("code", (*code).into())]),
        // An abort: a Rust panic, or a failed check in a library.
        Reason::Signal(6) => l10n.t("rollback-reason-abort").into_owned(),
        Reason::Signal(signal) => l10n.fmt("rollback-reason-signal", &[("signal", (*signal).into())]),
        Reason::Hang => l10n.t("rollback-reason-hang").into_owned(),
        Reason::Interrupted => l10n.t("rollback-reason-interrupted").into_owned(),
        Reason::Install => l10n.t("rollback-reason-install").into_owned(),
        Reason::Other(other) => l10n.fmt("rollback-reason-other", &[("reason", other.as_str().into())]),
    })
}

/// A lookup card's heading for a failed online request; `service` is
/// "Wikipedia", "Google Translate" or "DeepL".
pub fn online_error_title(error: &OnlineError, service: &str, l10n: L10n) -> Cow<'static, str> {
    use FetchError as F;
    let service = || [("service", FluentValue::from(service))];
    match error {
        OnlineError::WifiOff => l10n.t("online-err-title-wifi-off"),
        OnlineError::Connecting => l10n.t("online-err-title-connecting"),
        OnlineError::NoConnection => l10n.t("online-err-title-no-connection"),
        OnlineError::Fetch(F::Tls(_)) => l10n.t("online-err-title-tls"),
        OnlineError::Fetch(F::Timeout) => l10n.fmt("online-err-title-timeout", &service()).into(),
        OnlineError::Fetch(F::Unreachable(_)) => l10n.fmt("online-err-title-unreachable", &service()).into(),
        OnlineError::Fetch(F::Status(429)) => l10n.fmt("online-err-title-busy", &service()).into(),
        OnlineError::Unauthorized => l10n.fmt("online-err-title-unauthorized", &service()).into(),
        OnlineError::QuotaExceeded => l10n.fmt("online-err-title-quota", &service()).into(),
        OnlineError::NoArticle => l10n.t("online-err-title-no-article"),
        OnlineError::QueryTooLong => l10n.t("online-err-title-query-too-long"),
        OnlineError::TextTooLong => l10n.t("online-err-title-text-too-long"),
        OnlineError::SameLanguage => l10n.t("online-err-title-same-language"),
        OnlineError::Language(_) => l10n.fmt("online-err-title-language", &service()).into(),
        OnlineError::Fetch(_) | OnlineError::Refused(_) | OnlineError::Unreadable | OnlineError::Obsolete => {
            l10n.fmt("online-err-title-problem", &service()).into()
        }
    }
}

/// Under [`online_error_title`]: what to do about it.
pub fn online_error_plain(error: &OnlineError, l10n: L10n) -> Cow<'static, str> {
    use FetchError as F;
    let device = || [("device", FluentValue::from(crate::platform::device_name()))];
    match error {
        OnlineError::WifiOff => l10n.fmt("online-err-wifi-off", &device()).into(),
        OnlineError::Connecting => l10n.t("online-err-connecting"),
        OnlineError::NoConnection => l10n.t("online-err-no-connection"),
        OnlineError::Fetch(F::Tls(_)) => l10n.fmt("online-err-tls", &device()).into(),
        OnlineError::Fetch(F::Timeout) => l10n.t("online-err-timeout"),
        OnlineError::Fetch(F::Unreachable(_)) => l10n.t("online-err-unreachable"),
        OnlineError::Fetch(F::Status(429)) => l10n.t("online-err-busy"),
        OnlineError::Unauthorized => l10n.t("online-err-unauthorized"),
        OnlineError::QuotaExceeded => l10n.t("online-err-quota"),
        OnlineError::Fetch(F::Status(code)) => l10n.fmt("online-err-status", &[("code", (*code).into())]).into(),
        OnlineError::Fetch(F::TooLarge(_)) => l10n.t("online-err-too-large"),
        OnlineError::Refused(code) => l10n.fmt("online-err-refused", &[("code", code.as_str().into())]).into(),
        OnlineError::Fetch(_) | OnlineError::Unreadable | OnlineError::Obsolete => l10n.t("online-err-unreadable"),
        OnlineError::NoArticle => l10n.t("online-err-no-article"),
        OnlineError::QueryTooLong => l10n.t("online-err-query-too-long"),
        OnlineError::TextTooLong => l10n.t("online-err-text-too-long"),
        OnlineError::SameLanguage | OnlineError::Language(_) => l10n.t("online-err-choose-another-language"),
    }
}

/// Explanation for a dictionary pack download/install error.
pub fn install_error_plain(error: &InstallError, l10n: L10n) -> String {
    match error {
        InstallError::Network(CheckError::Fetch(FetchError::Status(404))) => {
            l10n.t("dict-dl-err-not-found").into_owned()
        }
        InstallError::Network(CheckError::Fetch(FetchError::Status(code))) => {
            l10n.fmt("dict-dl-err-http-status", &[("code", (*code).into())])
        }
        InstallError::Network(CheckError::Fetch(FetchError::Timeout | FetchError::Unreachable(_))) => {
            l10n.t("dict-dl-err-unreachable").into_owned()
        }
        InstallError::Network(e) => check_error_plain(e, l10n),
        InstallError::Catalog(ReleaseError::UnsupportedFormat(_)) => l10n.t("dict-dl-err-catalog-newer").into_owned(),
        InstallError::Catalog(ReleaseError::Catalog(_)) => l10n.t("dict-dl-err-catalog-damaged").into_owned(),
        InstallError::Catalog(_) => l10n.t("dict-dl-err-catalog-unsigned").into_owned(),
        InstallError::Stale(..) => l10n.t("dict-dl-err-stale").into_owned(),
        InstallError::NotOffered => l10n.t("dict-dl-err-not-offered").into_owned(),
        InstallError::UpdateVerso(version) => {
            l10n.fmt("dict-dl-err-update-verso", &[("version", version.to_string().into())])
        }
        InstallError::LowBattery(percent) => {
            l10n.fmt("dict-dl-err-low-battery", &[("percent", (*percent).into()), ("min", MIN_BATTERY.into())])
        }
        InstallError::NotEnoughSpace { needed, free } => l10n.fmt(
            "dict-dl-err-no-space",
            &[("needed", file_size(*needed, l10n).into()), ("free", file_size(*free, l10n).into())],
        ),
        InstallError::DiskFull => l10n.t("dict-dl-err-disk-full").into_owned(),
        InstallError::Download(_) => l10n.t("dict-dl-err-download").into_owned(),
        InstallError::Damaged(_) => l10n.t("dict-dl-err-damaged").into_owned(),
        InstallError::Storage(e) => l10n.fmt("dict-dl-err-storage", &[("error", e.as_str().into())]),
        InstallError::NotInstalled => l10n.t("dict-dl-err-not-installed").into_owned(),
        InstallError::Cancelled => l10n.t("dict-dl-err-cancelled").into_owned(),
    }
}

/// Progress sync error explanation.
pub fn sync_error(error: &SyncError, l10n: L10n) -> String {
    match error {
        SyncError::Unauthorized => l10n.t("sync-err-unauthorized").into_owned(),
        SyncError::Forbidden => l10n.t("sync-err-forbidden").into_owned(),
        SyncError::TooManyRequests { .. } => l10n.t("sync-err-too-many-requests").into_owned(),
        SyncError::Status(code) => l10n.fmt("sync-err-status", &[("code", (*code).into())]),
        SyncError::Network(e) => l10n.fmt("sync-err-network", &[("error", e.as_str().into())]),
        SyncError::Unreadable => l10n.t("sync-err-unreadable").into_owned(),
        SyncError::NotSyncServer => l10n.t("sync-err-not-sync-server").into_owned(),
        SyncError::Conflict => l10n.t("sync-err-conflict").into_owned(),
        SyncError::NotKept => l10n.t("sync-err-not-kept").into_owned(),
        SyncError::Off => l10n.t("sync-err-off").into_owned(),
        SyncError::NoLogin => l10n.t("sync-err-no-login").into_owned(),
        SyncError::Storage => l10n.t("sync-err-storage").into_owned(),
    }
}

/// Progress sync error explanation for `preset`: Readest's refused key has
/// its own message, since signing in again is the fix rather than changing a
/// username or password.
pub fn sync_error_for(error: &SyncError, preset: Preset, l10n: L10n) -> String {
    if *error == SyncError::Unauthorized && preset == Preset::Readest {
        return l10n.fmt("sync-readest-signed-out", &[("device", crate::platform::device_name().into())]);
    }
    sync_error(error, l10n)
}

/// Why a Readest sign-in or sign-out failed. The error's own `Display` is
/// English for the log.
pub fn sign_in_error(error: &SignInError, l10n: L10n) -> String {
    match error {
        SignInError::Expired => l10n.t("sync-readest-err-expired").into_owned(),
        SignInError::Refused => l10n.t("sync-readest-err-refused").into_owned(),
        SignInError::Network(e) => l10n.fmt("sync-readest-err-network", &[("error", e.as_str().into())]),
        SignInError::Status(code) => l10n.fmt("sync-readest-err-status", &[("code", (*code).into())]),
        SignInError::Unreadable => l10n.t("sync-readest-err-unreadable").into_owned(),
        SignInError::Storage => l10n.t("sync-readest-err-storage").into_owned(),
        SignInError::InvalidKeyId => l10n.t("sync-readest-err-key-id").into_owned(),
    }
}

/// Why a typed sync server address was refused.
pub fn sync_address_error(why: AddressError, l10n: L10n) -> Cow<'static, str> {
    l10n.t(match why {
        AddressError::Spaces => "sync-addr-spaces",
        AddressError::Scheme => "sync-addr-scheme",
    })
}

/// A translation service's name (`Google Translate`, `DeepL`).
pub fn translate_service(provider: crate::online::translate::Provider, l10n: L10n) -> Cow<'static, str> {
    use crate::online::translate::Provider;
    match provider {
        Provider::Google => l10n.t("lookup-provider-google"),
        Provider::DeepL => Cow::Borrowed("DeepL"),
    }
}

/// Why a typed DeepL API key was refused.
pub fn deepl_key_error(why: KeyError, l10n: L10n) -> Cow<'static, str> {
    l10n.t(match why {
        KeyError::TooLong => "translate-key-too-long",
        KeyError::Invalid => "translate-key-invalid",
    })
}

/// A failed Wi-Fi, Bluetooth or SSH switch.
pub fn net_error(error: NetError, l10n: L10n) -> Cow<'static, str> {
    l10n.t(match error {
        NetError::WifiOff => "net-err-wifi-off",
        NetError::WifiOn => "net-err-wifi-on",
        NetError::BluetoothSwitch => "net-err-bluetooth-switch",
        NetError::BluetoothOn => "net-err-bluetooth-on",
        NetError::BluetoothOff => "net-err-bluetooth-off",
        NetError::WifiOrSsh => "net-err-wifi-ssh",
        NetError::SshStopWifiLeftOn => "net-err-ssh-stop-wifi-on",
        NetError::SshStart => "net-err-ssh-start",
        NetError::SshStop => "net-err-ssh-stop",
    })
}

/// Why the SSH server can't start, with the file to add over USB.
pub fn ssh_unavailable(why: ssh::Unavailable, l10n: L10n) -> String {
    let (key, path) = match why {
        ssh::Unavailable::NotInstalled => ("ssh-not-installed", ssh::Unavailable::BINARY),
        ssh::Unavailable::NoKeys => ("ssh-no-keys", ssh::Unavailable::KEYS),
    };
    l10n.fmt(key, &[("path", path.into())])
}

#[cfg(test)]
mod tests;
