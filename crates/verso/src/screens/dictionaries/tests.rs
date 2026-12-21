//! Tests for the Dictionaries screen: editing sets, paging, views that
//! disappear, and the word-forms and Hunspell rows.

use super::*;
use crate::geom::Point;
use crate::ui::gesture::Direction;
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn with_cx<R>(t: &Theme, screen: Rect, f: impl FnOnce(&mut EventCx) -> R) -> R {
    f(&mut EventCx {
        theme: t,
        screen,
        now: Instant::now(),
        toast: &mut None,
        forced: &mut vec![],
        needs_redraw: &mut false,
        swipe: &mut None,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    })
}
/// Runs `f` with its own toast slot and returns the toast text it raised,
/// if any.
fn with_toast(t: &Theme, screen: Rect, f: impl FnOnce(&mut EventCx)) -> Option<String> {
    let mut toast = None;
    let mut forced = vec![];
    let mut needs_redraw = false;
    let mut swipe = None;
    f(&mut EventCx {
        theme: t,
        screen,
        now: Instant::now(),
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut needs_redraw,
        swipe: &mut swipe,
        battery: None,
        dark: false,
        l10n: L10n::default(),
    });
    toast.map(|t| t.text)
}
fn wait(s: &mut Dictionaries, t: &Theme) {
    let until = Instant::now() + Duration::from_secs(5);
    while s.pending {
        with_cx(t, s.screen, |cx| s.on_background(cx));
        assert!(Instant::now() < until, "management reply timed out");
        std::thread::yield_now();
    }
}
fn tap(s: &mut Dictionaries, p: Point, t: &Theme) -> Action {
    with_cx(t, s.screen, |cx| {
        s.on_gesture(Gesture::Down(p), cx);
        s.on_gesture(Gesture::Tap(p), cx)
    })
}
/// Taps row `index` of the current list.
fn row(s: &mut Dictionaries, index: usize, t: &Theme) {
    let p = Point::new(s.list_rect.center().x, s.list_rect.y + (index as i32 * t.row2) + t.row2 / 2);
    tap(s, p, t);
}
#[derive(Clone, Copy)]
enum Part {
    Lead,
    Up,
    Down,
}
/// Taps the rank circle or an arrow of the `index`th visible row.
fn part(s: &mut Dictionaries, index: usize, part: Part, t: &Theme) {
    let y = s.list_rect.y + index as i32 * t.row2 + t.row2 / 2;
    let x = match part {
        Part::Lead => s.list_rect.x + t.target / 2,
        Part::Up => s.list_rect.right() - t.target * 3 / 2,
        Part::Down => s.list_rect.right() - t.target / 2,
    };
    tap(s, Point::new(x, y), t);
}
/// Waits for the worker's reply to the latest quick edit.
fn confirm(s: &mut Dictionaries, t: &Theme) {
    s.pending = true;
    wait(s, t);
}
fn order(s: &Dictionaries) -> Vec<(&str, Option<usize>)> {
    s.dictionaries
        .iter()
        .zip(&s.list.rows)
        .map(|(d, r)| {
            let rank = match r.lead {
                crate::ui::widgets::list::Lead::Rank(rank) => rank,
                _ => panic!("set rows have a rank"),
            };
            (d.id(), rank)
        })
        .collect()
}
fn submit(s: &mut Dictionaries, value: &str, t: &Theme) {
    with_cx(t, s.screen, |cx| {
        s.on_text_input(&TextInput::Clear, cx);
        s.on_text_input(&TextInput::Insert(value.into()), cx);
        s.on_text_input(&TextInput::Submit, cx);
    });
    wait(s, t);
}
fn install(store: &Store, names: &[&str]) {
    fs::create_dir_all(store.dictionary_dir()).unwrap();
    for name in names {
        fs::write(store.dictionary_dir().join(format!("{name}.ifo")), format!("StarDict's dict ifo file\nversion=2.4.2\nbookname={name}\nwordcount=1\nidxfilesize=14\nsametypesequence=m\n")).unwrap();
        fs::write(store.dictionary_dir().join(format!("{name}.idx")), b"Hello\0\0\0\0\0\0\0\0\x07").unwrap();
        fs::write(store.dictionary_dir().join(format!("{name}.dict")), b"meaning").unwrap();
    }
}
fn temp_store(name: &str) -> (std::path::PathBuf, Store) {
    let root = std::env::temp_dir().join(format!(
        "verso-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let store = Store::at(root.clone());
    store.save_dictionary_folders(&[]).unwrap();
    (root, store)
}
/// Every button label of the toolbars (a set other than Default has three
/// in a row, the tightest) and the bottom row, and the editor's submit key,
/// for `screens/fit_tests.rs`. Laid out without waiting for the catalog:
/// the buttons depend only on the view.
pub(in crate::screens) fn fit_samples(
    t: &Theme,
    screen: Rect,
    text: &mut crate::gfx::TextRenderer,
    l10n: L10n,
) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::Parts;
    let (root, store) = temp_store("fit");
    store.update_settings(|s| s.language = l10n.code().into()).unwrap();
    let mut s = Dictionaries::new(t, screen, store, Waker::new(|| {}), None);
    let mut samples = Vec::new();
    let mut labels = |s: &Dictionaries, name: &'static str, samples: &mut Vec<Parts>| {
        for b in s.toolbar.iter().chain([&s.rescan, &s.folders]) {
            let (rect, needed) = b.label_fit(text, t);
            samples.push(Parts::new(name, screen, [b.rect()]).title(rect, needed));
        }
    };
    for (name, view) in [
        ("Dictionaries sets", View::Sets),
        ("Dictionaries set", View::Set("custom".into())),
        ("Dictionaries languages", View::Languages("custom".into())),
    ] {
        s.view = view;
        s.layout(t);
        labels(&s, name, &mut samples);
    }
    s.view = View::Card;
    s.layout(t);
    let body = s.size_hint;
    samples.push(Parts::new("Dictionaries lookup card", screen, s.size_row.targets()).body(body, body.h));
    s.start_editor(Field::Rename("custom".into()), "Name".into(), t);
    let editor = s.editor.as_ref().unwrap();
    let (key, needed) = editor.keyboard.submit_fit(text, l10n, t);
    samples.push(Parts::new("Dictionaries editor submit key", screen, []).title(key, needed));
    drop(s);
    let _ = fs::remove_dir_all(root);
    samples
}
#[test]
fn management_edits_sets_languages_order_and_flags_and_returns_from_folders() {
    let root = std::env::temp_dir().join(format!(
        "verso-management-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let store = Store::at(root.clone());
    store.save_dictionary_folders(&[]).unwrap();
    install(&store, &["a", "b", "c"]);
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut s = Dictionaries::new(&t, screen, store.clone(), Waker::new(|| {}), None);
    wait(&mut s, &t);
    // Default, Options heading, Word forms, Lookup card.
    let rows: Vec<_> = s.list.rows.iter().map(|r| (r.label.as_str(), r.sub.as_deref())).collect();
    assert_eq!(
        rows,
        [
            ("Default", Some("Fallback for books without an assigned set")),
            ("", None),
            ("Word forms", Some("English")),
            ("Lookup card", Some("Always at the bottom")),
        ]
    );
    // Get dictionaries is the primary top button.
    let get = s.toolbar[0].rect().center();
    assert!(matches!(tap(&mut s, get, &t), Action::Push(_)));
    s.returning = false;
    // Lookup card: its switch saves the placement the reader reads and updates the subtitle.
    row(&mut s, 3, &t);
    assert!(matches!(s.view, View::Card));
    row(&mut s, 0, &t);
    assert!(!store.settings().dictionary_at_bottom);
    // Its text size, too.
    let [_, more, automatic] = s.size_row.targets().map(|r| r.center());
    tap(&mut s, more, &t);
    assert_eq!(store.settings().dictionary_size_pt, Some(10));
    tap(&mut s, automatic, &t);
    assert_eq!(store.settings().dictionary_size_pt, None);
    s.back(&t);
    assert!(matches!(s.view, View::Sets));
    assert_eq!(s.list.rows[3].sub.as_deref(), Some("Opens away from the word"));
    // Word forms opens its sub-view; Rescan updates both the sub-view and the summary.
    row(&mut s, 2, &t);
    assert!(matches!(s.view, View::WordForms));
    let forms_rows: Vec<_> = s.list.rows.iter().map(|r| (r.label.as_str(), r.sub.as_deref())).collect();
    assert_eq!(forms_rows, [("English word forms", Some("Built-in")), ("Russian word forms", Some("Not installed"))]);
    row(&mut s, 1, &t);
    assert!(s.details.is_some(), "the row opens its details");
    assert!(matches!(s.view, View::WordForms));
    s.details = None;
    crate::dictionary::write_pack(&store.wordforms_dir().join("ru.vwf"), "ru", &[("кошки", &["кошка"])]);
    let rescan = s.rescan.rect().center();
    tap(&mut s, rescan, &t);
    wait(&mut s, &t);
    assert_eq!(s.list.rows[1].sub.as_deref(), Some("Test pack, 2026-11-17"), "Rescan reopens the pack");
    s.back(&t);
    assert!(matches!(s.view, View::Sets));
    assert_eq!(s.list.rows[2].sub.as_deref(), Some("English, Russian"));
    let new = s.toolbar[1].rect().center();
    tap(&mut s, new, &t);
    submit(&mut s, "English and Russian", &t);
    assert_eq!(s.sets.len(), 2);
    let id = s.sets[1].id.clone();
    assert!(s.sets[1].dictionaries.iter().all(|d| d.disabled));
    assert_eq!(
        s.sets[1].dictionaries,
        s.sets[0]
            .dictionaries
            .iter()
            .map(|d| crate::dictionary::Preference { id: d.id.clone(), disabled: true })
            .collect::<Vec<_>>()
    );
    row(&mut s, 1, &t);
    wait(&mut s, &t);
    let rename = s.toolbar[0].rect().center();
    tap(&mut s, rename, &t);
    submit(&mut s, "Reading", &t);
    assert_eq!(s.current_set().unwrap().name, "Reading");
    let langs = s.toolbar[1].rect().center();
    tap(&mut s, langs, &t);
    row(&mut s, 0, &t);
    wait(&mut s, &t);
    row(&mut s, 1, &t);
    wait(&mut s, &t);
    assert_eq!(s.current_set().unwrap().languages, ["en", "ru"]);
    s.back(&t);
    wait(&mut s, &t);
    // The dictionary page can still turn one on.
    assert_eq!(order(&s), [("a.ifo", None), ("b.ifo", None), ("c.ifo", None)]);
    assert!(s.list.rows.iter().all(|r| r.dim));
    row(&mut s, 0, &t);
    row(&mut s, 1, &t);
    wait(&mut s, &t);
    assert!(!s.dictionary().unwrap().disabled());
    assert_eq!(s.list.rows.len(), 4);
    assert!(!s.list.rows[2].enabled, "Retry needs a read error");
    s.back(&t);
    wait(&mut s, &t);
    // Circles turn dictionaries on in tap order, at once and without
    // graying the list while the worker saves.
    assert_eq!(order(&s), [("a.ifo", Some(1)), ("b.ifo", None), ("c.ifo", None)]);
    part(&mut s, 2, Part::Lead, &t);
    assert_eq!(order(&s), [("a.ifo", Some(1)), ("c.ifo", Some(2)), ("b.ifo", None)]);
    assert!(!s.pending && s.list.rows.iter().all(|r| r.enabled));
    assert!(s.list.rows[2].dim && !s.list.rows[1].dim);
    part(&mut s, 2, Part::Lead, &t);
    assert_eq!(order(&s), [("a.ifo", Some(1)), ("c.ifo", Some(2)), ("b.ifo", Some(3))]);
    // Arrows move numbered ones; ▲ on the first and ▼ on the last do nothing.
    part(&mut s, 0, Part::Up, &t);
    part(&mut s, 2, Part::Down, &t);
    assert_eq!(order(&s), [("a.ifo", Some(1)), ("c.ifo", Some(2)), ("b.ifo", Some(3))]);
    part(&mut s, 0, Part::Down, &t);
    part(&mut s, 2, Part::Up, &t);
    assert_eq!(order(&s), [("c.ifo", Some(1)), ("b.ifo", Some(2)), ("a.ifo", Some(3))]);
    // Off moves it below the numbered ones.
    part(&mut s, 0, Part::Lead, &t);
    assert_eq!(order(&s), [("b.ifo", Some(1)), ("a.ifo", Some(2)), ("c.ifo", None)]);
    confirm(&mut s, &t);
    assert_eq!(order(&s), [("b.ifo", Some(1)), ("a.ifo", Some(2)), ("c.ifo", None)]);
    let saved: Vec<_> = s.current_set().unwrap().dictionaries.iter().map(|d| (d.id.as_str(), d.disabled)).collect();
    assert_eq!(saved, [("b.ifo", false), ("a.ifo", false), ("c.ifo", true)]);
    // The name still opens the dictionary page.
    row(&mut s, 0, &t);
    assert!(matches!(&s.view, View::Dictionary(_, d) if d == "b.ifo"));
    row(&mut s, 0, &t);
    assert!(s.details.is_some());
    s.details = None;
    s.back(&t);
    wait(&mut s, &t);
    let folders = s.folders.rect().center();
    assert!(matches!(tap(&mut s, folders, &t), Action::Push(_)));
    store.save_dictionary_folders(&[root.join("missing")]).unwrap();
    with_cx(&t, screen, |cx| s.on_background(cx));
    wait(&mut s, &t);
    assert!(!s.warnings.is_empty());
    assert_eq!(s.current_set().unwrap().id, id);
    // Delete asks first; Cancel keeps the set.
    let delete = s.toolbar[2].rect().center();
    tap(&mut s, delete, &t);
    let cancel = s.confirm.as_ref().unwrap().cancel.rect().center();
    tap(&mut s, cancel, &t);
    assert!(s.confirm.is_none() && !s.pending && s.sets.len() == 2);
    tap(&mut s, delete, &t);
    let confirm = s.confirm.as_ref().unwrap().delete.rect().center();
    tap(&mut s, confirm, &t);
    wait(&mut s, &t);
    assert_eq!(s.sets.len(), 1);
    row(&mut s, 0, &t);
    wait(&mut s, &t);
    assert_eq!(s.toolbar.len(), 1, "Default has neither delete nor language actions");
    s.worker.flush().unwrap();
    let prefs: crate::dictionary::sets::Preferences =
        serde_json::from_slice(&fs::read(store.dictionary_preferences()).unwrap()).unwrap();
    assert_eq!(prefs.sets.len(), 1);
    drop(s);
    let _ = fs::remove_dir_all(root);
}
#[test]
fn deleting_a_native_dictionary_shows_deleting_then_returns_to_the_list_without_it() {
    let (root, store) = temp_store("management-delete");
    install(&store, &["a", "b"]);
    let t = Theme::for_dpi(300);
    let mut s = Dictionaries::new(&t, Rect::new(0, 0, 1272, 1696), store.clone(), Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    row(&mut s, 0, &t);
    assert!(matches!(&s.view, View::Dictionary(_, d) if d == "a.ifo"));
    assert_eq!(s.list.rows[3].label, "Delete…");
    // Cancel keeps the dictionary and asks nothing of the worker.
    row(&mut s, 3, &t);
    assert!(s.confirm.is_some());
    let cancel = s.confirm.as_ref().unwrap().cancel.rect().center();
    tap(&mut s, cancel, &t);
    assert!(s.confirm.is_none() && !s.pending);
    assert!(store.dictionary_dir().join("a.ifo").is_file());
    // Confirming shows "Deleting…" until the worker's reply arrives.
    row(&mut s, 3, &t);
    let confirm = s.confirm.as_ref().unwrap().delete.rect().center();
    tap(&mut s, confirm, &t);
    assert!(matches!(&s.view, View::Dictionary(_, d) if d == "a.ifo"), "stays on the page while deleting");
    assert_eq!(s.list.rows[3].label, "Deleting…");
    assert!(s.deleting.as_deref() == Some("a.ifo"));
    row(&mut s, 3, &t);
    assert!(s.confirm.is_none(), "Deleting… can't be tapped into a second delete");
    wait(&mut s, &t);
    assert!(matches!(&s.view, View::Set(id) if id == DEFAULT), "back to the set's list");
    assert_eq!(s.dictionaries.iter().map(|d| d.id()).collect::<Vec<_>>(), ["b.ifo"]);
    assert!(!store.dictionary_dir().join("a.ifo").exists());
    assert!(s.deleting.is_none() && s.delete_request.is_none());
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn deleting_another_folders_dictionary_is_not_offered() {
    let (root, store) = temp_store("management-delete-external");
    install(&store, &["a"]);
    let outside = root.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(
        outside.join("e.ifo"),
        "StarDict's dict ifo file\nversion=2.4.2\nbookname=e\nwordcount=1\nidxfilesize=14\nsametypesequence=m\n",
    )
    .unwrap();
    fs::write(outside.join("e.idx"), b"Hello\0\0\0\0\0\0\0\0\x07").unwrap();
    fs::write(outside.join("e.dict"), b"meaning").unwrap();
    store.save_dictionary_folders(std::slice::from_ref(&outside)).unwrap();
    let t = Theme::for_dpi(300);
    let mut s = Dictionaries::new(&t, Rect::new(0, 0, 1272, 1696), store.clone(), Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    let index = s.dictionaries.iter().position(|d| d.id().ends_with("e.ifo")).unwrap();
    row(&mut s, index, &t);
    assert_eq!(s.list.rows.len(), 4);
    assert!(!s.list.rows[3].label.contains("Delete"), "{:?}", s.list.rows[3].label);
    assert!(s.list.rows[3].inert, "another folder's dictionary can only be turned off");
    row(&mut s, 3, &t);
    assert!(s.confirm.is_none() && !s.pending, "the note asks for nothing");
    assert!(outside.join("e.ifo").is_file());
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_newer_request_does_not_clear_a_running_delete() {
    let (root, store) = temp_store("management-delete-superseded");
    install(&store, &["a"]);
    let t = Theme::for_dpi(300);
    let mut s = Dictionaries::new(&t, Rect::new(0, 0, 1272, 1696), store.clone(), Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    row(&mut s, 0, &t);
    assert_eq!(s.list.rows[3].label, "Delete…");
    assert!(s.list.rows[..3].iter().any(|r| r.enabled), "On/Off starts enabled");
    row(&mut s, 3, &t);
    let confirm = s.confirm.as_ref().unwrap().delete.rect().center();
    tap(&mut s, confirm, &t);
    assert_eq!(s.list.rows[3].label, "Deleting…");
    // While the delete runs the page takes no other actions: not On/Off,
    // not Retry, not Deleting… again, and not Rescan or Folders either.
    assert!(!s.list.rows[1].enabled && !s.list.rows[2].enabled, "other rows are grayed while deleting");
    assert!(!s.folders.enabled, "Folders is grayed while deleting");
    row(&mut s, 1, &t);
    assert_eq!(s.request, s.delete_request.unwrap(), "tapping On/Off sent no newer request");
    row(&mut s, 2, &t);
    assert_eq!(s.request, s.delete_request.unwrap(), "tapping Retry sent no newer request");
    // A newer request sent anyway (the code path that used to clear the
    // state at once) leaves Deleting… up until a reply at or after the
    // delete's lands; its reply reflects the finished delete, so the page
    // returns quietly, with no “unavailable” toast.
    s.catalog(false);
    assert_eq!(s.deleting.as_deref(), Some("a.ifo"), "sending a newer request keeps deleting");
    assert_eq!(s.list.rows[3].label, "Deleting…");
    let toast = with_toast(&t, s.screen, |cx| s.on_background(cx));
    wait(&mut s, &t);
    assert!(
        matches!(&s.view, View::Set(id) if id == DEFAULT),
        "a post-delete reply that finds it gone returns to the list"
    );
    assert!(s.dictionaries.is_empty(), "the dictionary is gone");
    assert!(s.deleting.is_none() && s.delete_request.is_none());
    assert!(toast.is_none(), "no unavailable toast: {toast:?}");
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_failed_delete_stays_on_the_page_and_clears_deleting() {
    let (root, store) = temp_store("management-delete-failed");
    install(&store, &["a"]);
    // A directory where the .idx belongs can't be removed as a file, so the
    // delete fails part way and the dictionary stays listed.
    fs::remove_file(store.dictionary_dir().join("a.idx")).unwrap();
    fs::create_dir(store.dictionary_dir().join("a.idx")).unwrap();
    let t = Theme::for_dpi(300);
    let mut s = Dictionaries::new(&t, Rect::new(0, 0, 1272, 1696), store.clone(), Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    row(&mut s, 0, &t);
    row(&mut s, 3, &t);
    let confirm = s.confirm.as_ref().unwrap().delete.rect().center();
    tap(&mut s, confirm, &t);
    wait(&mut s, &t);
    assert!(matches!(&s.view, View::Dictionary(_, d) if d == "a.ifo"), "a failure stays on the page");
    assert!(s.deleting.is_none() && s.delete_request.is_none());
    assert_eq!(s.list.rows[3].label, "Delete…");
    assert!(store.dictionary_dir().join("a.ifo").is_file(), "still listed, so it can be deleted again");
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn moving_across_a_page_edge_follows_the_dictionary() {
    let (root, store) = temp_store("management-pages");
    install(&store, &["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
    let t = Theme::for_dpi(300);
    let mut s = Dictionaries::new(&t, Rect::new(0, 0, 1072, 1448), store, Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    let per_page = s.list.paging().range(0).len();
    assert!(s.list.paging().pages() > 1, "the test needs a second page");
    let last = s.dictionaries[per_page - 1].id().to_owned();
    part(&mut s, per_page - 1, Part::Down, &t);
    assert_eq!(s.dictionaries[per_page].id(), last);
    assert_eq!((s.list.page, s.pager.page), (1, 1));
    part(&mut s, 0, Part::Up, &t);
    assert_eq!(s.dictionaries[per_page - 1].id(), last);
    assert_eq!((s.list.page, s.pager.page), (0, 0));
    // Turning one on or off stays on the page.
    part(&mut s, 0, Part::Lead, &t);
    assert_eq!(s.list.page, 0);
    confirm(&mut s, &t);
    drop(s);
    let _ = fs::remove_dir_all(root);
}
#[test]
fn compact_orientations_page_many_sets_and_keep_editor_controls_above_keyboard() {
    let t = Theme::for_dpi(300);
    for screen in [Rect::new(0, 0, 1072, 1448), Rect::new(0, 0, 1448, 1072)] {
        let root = std::env::temp_dir().join(format!(
            "verso-management-layout-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let store = Store::at(root.clone());
        store.save_dictionary_folders(&[]).unwrap();
        let mut s = Dictionaries::new(&t, screen, store, Waker::new(|| {}), None);
        wait(&mut s, &t);
        for i in 0..20 {
            s.sets.push(Set {
                id: i.to_string(),
                name: "A very long multilingual dictionary set name".repeat(3),
                languages: vec!["en".into(), "ru".into()],
                dictionaries: vec![],
            });
        }
        s.layout(&t);
        assert!(s.pager.pages > 1);
        with_cx(&t, screen, |cx| {
            s.on_gesture(
                Gesture::Swipe { dir: Direction::Left, from: s.list_rect.center(), to: s.list_rect.center() },
                cx,
            )
        });
        assert_eq!(s.list.page, 1);
        s.start_editor(Field::New, "Unsubmitted".into(), &t);
        let e = s.editor.as_ref().unwrap();
        assert!(e.save.rect().bottom() < e.keyboard.rect().y);
        assert!(e.hint.bottom() < e.keyboard.rect().y);
        s.back(&t);
        assert_eq!(s.sets.len(), 21, "cancel never edits preferences");
        drop(s);
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn a_reply_that_moves_rows_drops_a_held_press() {
    let (root, store) = temp_store("management-held");
    install(&store, &["a", "b"]);
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut s = Dictionaries::new(&t, screen, store.clone(), Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    // A finger lands on "a"; a reply moves "b" into its row before the
    // finger lifts (an edit the screen didn't apply itself). The lift
    // opens nothing.
    let p = Point::new(s.list_rect.center().x, s.list_rect.y + t.row2 / 2);
    with_cx(&t, screen, |cx| s.on_gesture(Gesture::Down(p), cx));
    s.edit(Edit::MoveDictionary { set: DEFAULT.into(), dictionary: "b.ifo".into(), position: 0 });
    wait(&mut s, &t);
    assert_eq!(s.dictionaries[0].id(), "b.ifo");
    with_cx(&t, screen, |cx| s.on_gesture(Gesture::Tap(p), cx));
    assert!(matches!(&s.view, View::Set(id) if id == DEFAULT));
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn opens_at_a_set_and_leaves_views_that_disappear() {
    let (root, store) = temp_store("management-views");
    install(&store, &["a", "b"]);
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    // A lookup opens its own set; Back then lists every set.
    let mut s = Dictionaries::new(&t, screen, store.clone(), Waker::new(|| {}), Some(DEFAULT));
    wait(&mut s, &t);
    assert!(matches!(&s.view, View::Set(id) if id == DEFAULT));
    assert_eq!(s.list.rows.len(), 2);
    assert!(matches!(s.back(&t), Action::None));
    assert!(matches!(s.view, View::Sets));
    // A set deleted meanwhile falls back to the set list.
    let mut s = Dictionaries::new(&t, screen, store.clone(), Waker::new(|| {}), Some("gone"));
    wait(&mut s, &t);
    assert!(matches!(s.view, View::Sets));
    // An inconsistent order refuses to move instead of panicking.
    s.open(View::Set(DEFAULT.into()), &t);
    wait(&mut s, &t);
    row(&mut s, 0, &t);
    assert!(s.dictionary().is_some());
    s.sets[0].dictionaries.clear();
    row(&mut s, 9, &t);
    assert!(!s.pending, "no edit is sent");
    // A dictionary removed by a rescan returns to its set.
    fs::remove_file(store.dictionary_dir().join("a.ifo")).unwrap();
    s.catalog(true);
    wait(&mut s, &t);
    assert!(matches!(&s.view, View::Dictionary(id, _) if id == DEFAULT));
    assert!(matches!(s.dictionary(), Some(Item::Missing { id, .. }) if id == "a.ifo"));
    assert_eq!(s.list.rows[1].label, "Forget dictionary");
    row(&mut s, 1, &t);
    wait(&mut s, &t);
    assert!(matches!(&s.view, View::Set(id) if id == DEFAULT));
    assert_eq!(s.list.rows.len(), 1);
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn offered_russian_forms_replace_the_missing_pack_row_and_open_the_install_sheet() {
    let (root, store) = temp_store("management-ru-offer");
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut s = Dictionaries::new(&t, screen, store, Waker::new(|| {}), None);
    wait(&mut s, &t);
    assert_eq!(s.list.rows[2].sub.as_deref(), Some("English"));
    row(&mut s, 2, &t);
    assert!(matches!(s.view, View::WordForms));
    let russian = |s: &Dictionaries| s.list.rows[1].sub.clone().unwrap();
    assert_eq!(russian(&s), "Not installed", "not offered here: no launcher");
    row(&mut s, 1, &t);
    assert!(s.details.is_some() && s.install.is_none(), "details say where to find it");
    s.details = None;
    let set = |languages: &[&str]| Set {
        id: "x".into(),
        name: "X".into(),
        languages: languages.iter().map(|l| l.to_string()).collect(),
        dictionaries: vec![],
    };
    // A set covers Russian, and its pack isn't installed.
    assert!(wants_russian_forms(&[set(&["en", "ru"])], &s.word_forms));
    assert!(!wants_russian_forms(&[set(&["en"]), s.sets[0].clone()], &s.word_forms), "no set covers Russian");
    let pack = |source| [WordFormsStatus { language: "ru".into(), source, files: vec![], unused: vec![] }];
    let installed = pack(WordFormsSource::Pack(String::new()));
    assert!(!wants_russian_forms(&[set(&["ru"])], &installed), "the pack is installed");
    let broken = pack(WordFormsSource::Error(String::new()));
    assert!(!wants_russian_forms(&[set(&["ru"])], &broken), "a corrupt pack needs no download");
    let module = Module {
        id: RUSSIAN_FORMS.into(),
        name: "Russian word forms".into(),
        description: String::new(),
        download: 2_800_000,
        unpacked: 9_000_000,
        min_app: None,
        hash: String::new(),
        install: "verso/wordforms".into(),
    };
    s.offer = Some(module);
    s.back(&t);
    assert_eq!(s.list.rows[2].sub.as_deref(), Some("English · Russian available"));
    row(&mut s, 2, &t);
    assert_eq!(russian(&s), "Not installed · A 2.8 MB download");
    assert_eq!(s.list.rows[1].label, "Russian word forms");
    row(&mut s, 1, &t);
    assert!(s.install.is_some() && s.details.is_none(), "the row opens the install sheet, not details");
    assert!(matches!(tap(&mut s, Point::new(2, 2), &t), Action::None));
    assert!(s.install.is_none(), "a tap outside closes the sheet and stays here");
    drop(s);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn hunspell_languages_get_rows_with_their_files_and_errors() {
    let (root, store) = temp_store("management-hunspell");
    let dir = store.hunspell_dir();
    crate::dictionary::install_hunspell_fixture(&dir.join("de"), "de_DE");
    crate::dictionary::install_hunspell_fixture(&dir, "de_DE");
    fs::rename(dir.join("de_DE.aff"), dir.join("de_DE_frami.aff")).unwrap();
    fs::rename(dir.join("de_DE.dic"), dir.join("de_DE_frami.dic")).unwrap();
    crate::dictionary::write_hunspell(&dir, "fr_FR", "SET KOI8-R\n", "1\nmot\n");
    crate::dictionary::write_hunspell(&dir, "it_IT", "SET UTF-8\n", "no count\n");
    crate::dictionary::write_hunspell(&dir, "en_US", "SET UTF-8\n", "1\nword\n");
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut s = Dictionaries::new(&t, screen, store.clone(), Waker::new(|| {}), None);
    wait(&mut s, &t);
    assert_eq!(s.list.rows[2].sub.as_deref(), Some("English, German · 2 need attention"));
    row(&mut s, 2, &t);
    assert!(matches!(s.view, View::WordForms));
    let rows: Vec<_> = s.list.rows.iter().map(|r| (r.label.as_str(), r.sub.as_deref().unwrap_or(""))).collect();
    assert_eq!(
        rows,
        [
            ("English word forms", "Built-in"),
            ("French word forms", "Unsupported encoding KOI8-R · use a UTF-8 copy"),
            ("German word forms", "Hunspell de_DE"),
            ("Italian word forms", "Couldn’t be read · Tap for details"),
            ("Russian word forms", "Not installed"),
        ]
    );
    let details: Vec<_> = s.word_forms.iter().map(|f| word_forms_details(f, L10n::default())).collect();
    assert!(details[0].contains("Not used (English uses its own word forms): en_US.aff"), "{}", details[0]);
    assert!(details[1].contains("KOI8-R encoding") && details[1].contains("fr_FR.aff, fr_FR.dic"), "{}", details[1]);
    assert!(details[2].contains("Hunspell dictionary de_DE (UTF-8)"), "{}", details[2]);
    assert!(details[2].contains("Files in the hunspell folder: de/de_DE.aff, de/de_DE.dic"), "{}", details[2]);
    assert!(details[2].contains("only the first by name is used): de_DE_frami.aff"), "{}", details[2]);
    assert!(details[3].contains("doesn't start with a word count"), "{}", details[3]);
    row(&mut s, 2, &t);
    assert!(s.details.is_some(), "a Hunspell row opens its details");
    drop(s);
    let _ = fs::remove_dir_all(root);
}
