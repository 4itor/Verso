use super::*;
use crate::annotations::{Annotation, Color, Kind, Style};
use crate::document::{Position, TextRange};
use crate::sync::Key;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// A plain highlight starting at `start`.
pub(crate) fn record(start: &str) -> Annotation {
    Annotation {
        version: 1,
        kind: Kind::Highlight,
        style: Style::Highlight,
        color: Color::Yellow,
        id: "record".into(),
        book: "book".into(),
        fingerprint: String::new(),
        range: TextRange { start: Position(start.into()), end: Position::default() },
        quotation: "A quote".into(),
        created: "2026-11-15 03:08:00 UTC".into(),
        chapter: "Chapter".into(),
        note: None,
        provenance: None,
    }
}

fn marked(start: &str, quotation: &str, created: &str) -> Annotation {
    let mut annotation = record(start);
    annotation.quotation = quotation.into();
    annotation.created = created.into();
    annotation
}

/// The id the formula gives: `verso-` plus the first 16 hex of the SHA-256
/// of `created` and `start` joined by a newline. The plain row pins the
/// literal instead of calling this.
fn want_id(created: &str, start: &str) -> String {
    format!("verso-{}", &sha256_hex(format!("{created}\n{start}").as_bytes())[..16])
}

fn want(id: String, spine: u32, text: &str, note: Option<&str>, color: &str, chapter: &str, created_at: u64) -> Value {
    json!({
        "id": id,
        "spine": spine,
        "text": text,
        "note": note,
        "color": color,
        "chapter": chapter,
        "created_at": created_at,
    })
}

/// The builder as one table: limits, skipping, duplicates, spine and both
/// created forms.
#[test]
fn builder_table() {
    let zoneless = "2026-11-20 08:00:00";
    let zoneless_at = crate::clock::parse_local(zoneless).unwrap();

    let mut limited = marked("/body/DocFragment[1]/p[1]", &format!("a{}", "é".repeat(3000)), zoneless);
    limited.style = Style::Underline;
    limited.color = Color::Blue;
    limited.chapter = "é".repeat(100);
    limited.note = Some("n".repeat(5000));
    let mut limited_readest = limited.clone();
    limited_readest.chapter = format!("{}😀", "é".repeat(63));

    let mut bookmark = marked("/body/DocFragment[5]/p", "Marked page", "2026-11-15 03:08:00 UTC");
    bookmark.kind = Kind::Bookmark;
    let mut empty = record("/body/DocFragment[6]/p");
    empty.quotation = String::new();

    let mut first = record("/body/DocFragment[2]/p[1]");
    first.quotation = "first".into();
    first.color = Color::Orange;
    first.note = Some("old".into());
    let mut second = first.clone();
    second.quotation = "second".into();
    second.color = Color::Pink;
    second.chapter = "Later".into();
    second.note = None;

    let cases: Vec<(&str, usize, Vec<Annotation>, Vec<Value>)> = vec![
        (
            "a plain highlight (the id is pinned literally)",
            TEXT_BYTES,
            vec![record("/body/DocFragment[3]/body/p[2]/text().0")],
            vec![want(
                // SHA-256 of "2026-11-15 03:08:00 UTC\n/body/DocFragment[3]/body/p[2]/text().0",
                // first 16 hex.
                "verso-ff62f332ea021cc5".into(),
                2,
                "A quote",
                None,
                "yellow",
                "Chapter",
                1_794_712_080,
            )],
        ),
        (
            "text, note and chapter cut at character boundaries (zone-less created)",
            TEXT_BYTES,
            vec![limited],
            vec![want(
                want_id(zoneless, "/body/DocFragment[1]/p[1]"),
                0,
                &format!("a{}", "é".repeat(1023)),
                Some(&"n".repeat(4096)),
                "blue",
                &"é".repeat(64),
                zoneless_at,
            )],
        ),
        (
            "Readest cuts text at 4096 bytes, and a chapter before a character over its 64 UTF-16 units",
            READEST_TEXT_BYTES,
            vec![limited_readest],
            vec![want(
                want_id(zoneless, "/body/DocFragment[1]/p[1]"),
                0,
                &format!("a{}", "é".repeat(2047)),
                Some(&"n".repeat(4096)),
                "blue",
                &"é".repeat(63),
                zoneless_at,
            )],
        ),
        (
            "bookmarks and empty quotations are skipped",
            TEXT_BYTES,
            vec![bookmark, empty, marked("/body/DocFragment[2]/p", "Kept", "2026-11-15 03:08:00 UTC")],
            vec![want(
                want_id("2026-11-15 03:08:00 UTC", "/body/DocFragment[2]/p"),
                1,
                "Kept",
                None,
                "yellow",
                "Chapter",
                1_794_712_080,
            )],
        ),
        (
            "duplicate ids keep the later record",
            TEXT_BYTES,
            vec![first, second],
            vec![want(
                want_id("2026-11-15 03:08:00 UTC", "/body/DocFragment[2]/p[1]"),
                1,
                "second",
                None,
                "pink",
                "Later",
                1_794_712_080,
            )],
        ),
        (
            "spine is 0 with no numbered DocFragment",
            TEXT_BYTES,
            vec![
                marked("/body/DocFragment[0]/p", "zero", "2026-11-15 03:08:00 UTC"),
                marked("/body/p[4]", "none", "2026-11-15 03:08:00 UTC"),
                marked("/body/DocFragment[NonLinear]/p", "nonlinear", "2026-11-15 03:08:00 UTC"),
            ],
            vec![
                want(
                    want_id("2026-11-15 03:08:00 UTC", "/body/DocFragment[0]/p"),
                    0,
                    "zero",
                    None,
                    "yellow",
                    "Chapter",
                    1_794_712_080,
                ),
                want(
                    want_id("2026-11-15 03:08:00 UTC", "/body/p[4]"),
                    0,
                    "none",
                    None,
                    "yellow",
                    "Chapter",
                    1_794_712_080,
                ),
                want(
                    want_id("2026-11-15 03:08:00 UTC", "/body/DocFragment[NonLinear]/p"),
                    0,
                    "nonlinear",
                    None,
                    "yellow",
                    "Chapter",
                    1_794_712_080,
                ),
            ],
        ),
        (
            "an unreadable created time, or one past 32 bits, is 0",
            TEXT_BYTES,
            vec![
                marked("/body/DocFragment[4]/p", "Kept", "whenever"),
                marked("/body/DocFragment[4]/p", "Kept", "2200-01-01 00:00:00 UTC"),
            ],
            vec![
                want(want_id("whenever", "/body/DocFragment[4]/p"), 3, "Kept", None, "yellow", "Chapter", 0),
                want(
                    want_id("2200-01-01 00:00:00 UTC", "/body/DocFragment[4]/p"),
                    3,
                    "Kept",
                    None,
                    "yellow",
                    "Chapter",
                    0,
                ),
            ],
        ),
    ];
    for (name, text_bytes, annotations, want) in cases {
        let got: Vec<Value> = build_items(&annotations, None, text_bytes)
            .iter()
            .map(|item| serde_json::to_value(item).unwrap())
            .collect();
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn edited_note_keeps_the_id_and_changes_the_digest() {
    let original = record("/body/DocFragment[3]/p");
    let edited = original.with_note(Some("a note".into()));
    let before = build_items(std::slice::from_ref(&original), None, TEXT_BYTES).into_iter().next().unwrap();
    let after = build_items(std::slice::from_ref(&edited), None, TEXT_BYTES).into_iter().next().unwrap();
    assert_eq!(after.id(), before.id(), "the record id changes, the clipping id does not");
    assert_ne!(digest(&after), digest(&before));
    assert_eq!(serde_json::to_value(&after).unwrap()["note"], json!("a note"));
}

#[test]
fn a_removed_id_is_never_reused() {
    let annotation = record("/body/DocFragment[3]/p");
    let created = annotation.created.clone();
    let start = annotation.range.start.0.clone();
    let first = build_items(std::slice::from_ref(&annotation), None, TEXT_BYTES)[0].id().to_owned();
    assert_eq!(first, want_id(&created, &start));
    for (removed_count, counter) in [(1, 1), (2, 2)] {
        let mut removed: BTreeSet<String> = (0..removed_count).map(|_| first.clone()).collect();
        // Seed each counter id below this round's, as earlier removals would have.
        for earlier in 1..counter {
            removed.insert(format!("verso-{}", &sha256_hex(format!("{created}\n{start}\n{earlier}").as_bytes())[..16]));
        }
        let next = build_items(std::slice::from_ref(&annotation), Some(&removed), TEXT_BYTES)[0].id().to_owned();
        let want = format!("verso-{}", &sha256_hex(format!("{created}\n{start}\n{counter}").as_bytes())[..16]);
        assert_eq!(next, want, "{removed_count} removed");
        assert!(!removed.contains(&next));
    }
}

#[test]
fn diff_upserts_new_and_changed_and_removes_absent() {
    let mut changed = record("/body/DocFragment[2]/p");
    changed.quotation = "changed".into();
    let unchanged = record("/body/DocFragment[3]/p");
    let new = record("/body/DocFragment[4]/p");
    let items = build_items(&[changed.clone(), unchanged.clone(), new.clone()], None, TEXT_BYTES);
    let mut sent = BTreeMap::new();
    sent.insert(items[0].id().to_owned(), "a stale digest".into());
    sent.insert(items[1].id().to_owned(), digest(&items[1]));
    sent.insert("verso-gone".into(), "whatever".into());
    let result = diff(items.clone(), &sent);
    assert_eq!(result.upserts, vec![items[0].clone(), items[2].clone()]);
    assert_eq!(result.removals, ["verso-gone"]);
    // Everything as sent: nothing to do.
    let sent: BTreeMap<String, String> = items.iter().map(|item| (item.id().to_owned(), digest(item))).collect();
    assert_eq!(diff(items, &sent), Diff::default());
}

#[test]
fn batches_hold_at_most_fifty_items() {
    let items: Vec<Item> = (0..51).map(|i| Item::removal(format!("verso-{i}"))).collect();
    let split = batches(items);
    assert_eq!(split.iter().map(Vec::len).collect::<Vec<_>>(), [50, 1]);
    assert!(batches(Vec::<Item>::new()).is_empty());
}

#[test]
fn batches_hold_about_sixty_four_kib_of_json() {
    let annotations: Vec<Annotation> = (0..40)
        .map(|i| marked(&format!("/body/DocFragment[1]/p[{i}]"), &"é".repeat(1100), "2026-11-15 03:08:00 UTC"))
        .collect();
    let items = build_items(&annotations, None, TEXT_BYTES);
    let batches = batches(items.clone());
    assert!(
        batches.len() > 1,
        "the size cap splits before the count cap: {:?}",
        batches.iter().map(Vec::len).collect::<Vec<_>>()
    );
    for batch in &batches {
        assert!(batch.len() <= 50);
        let json = serde_json::to_vec(&json!({ "items": batch })).unwrap();
        assert!(json.len() <= 64 * 1024, "{} bytes", json.len());
    }
    assert_eq!(batches.concat(), items);
}

#[test]
fn record_accepted_stores_digests_and_remembers_removals() {
    let mut state = ClippingsState::default();
    state.for_login("login");
    let key = Key("key".into());
    let item = build_items(&[record("/body/DocFragment[3]/p")], None, TEXT_BYTES).into_iter().next().unwrap();
    state.record_accepted("book", &key, "ann", std::slice::from_ref(&item));
    assert_eq!(state.sent_digests("book", &key, "ann"), BTreeMap::from([(item.id().to_owned(), digest(&item))]));
    state.record_accepted("book", &key, "ann", &[Item::removal(item.id())]);
    assert!(state.sent_digests("book", &key, "ann").is_empty());
    assert_eq!(state.removed["book"], BTreeSet::from([item.id().to_owned()]));
}

#[test]
fn a_login_change_clears_the_scoped_fields_but_keeps_due() -> anyhow::Result<()> {
    let mut state = ClippingsState::default();
    assert!(!state.for_login("login-a"), "an empty state clears nothing");
    state.sent.insert("b1".into(), Sent::default());
    state.removed.insert("b1".into(), BTreeSet::from(["verso-x".into()]));
    state.due.insert("b1".into());
    state.unsupported = true;
    state.backfilled = true;
    assert!(!state.for_login("login-a"), "the same login clears nothing");
    assert_eq!(state.sent.len(), 1);
    assert!(state.for_login("login-b"));
    assert_eq!(state.login, "login-b");
    assert!(state.sent.is_empty() && state.removed.is_empty());
    assert!(!state.unsupported && !state.backfilled);
    assert_eq!(state.due, BTreeSet::from(["b1".into()]), "due is not login-scoped");
    assert!(!state.for_login("login-c"), "nothing scoped is left to clear");
    Ok(())
}

#[test]
fn a_changed_key_or_annotation_id_starts_the_book_over() {
    let mut state = ClippingsState::default();
    state.for_login("login");
    let (key1, key2) = (Key("key1".into()), Key("key2".into()));
    let item = build_items(&[record("/body/DocFragment[3]/p")], None, TEXT_BYTES).into_iter().next().unwrap();
    state.record_accepted("book", &key1, "ann1", std::slice::from_ref(&item));
    assert_eq!(state.sent_digests("book", &key1, "ann1").len(), 1, "the same key and annotation keep the digests");

    // A changed key: the old digests are gone, so the diff owes no removals for them.
    let rebuilt = build_items(&[record("/body/DocFragment[4]/p")], None, TEXT_BYTES);
    let diff = diff(rebuilt.clone(), &state.sent_digests("book", &key2, "ann1"));
    assert_eq!(diff.upserts, rebuilt);
    assert!(diff.removals.is_empty(), "no removals for the old key");
    state.record_accepted("book", &key2, "ann1", &diff.upserts);
    assert_eq!(state.sent_digests("book", &key2, "ann1").len(), 1);

    // A changed annotation_id starts over again, whichever key.
    assert!(state.sent_digests("book", &key2, "ann2").is_empty());
    assert!(state.sent_digests("book", &key1, "ann2").is_empty());
}

#[test]
fn missing_and_broken_files_load_empty_and_a_broken_one_is_set_aside() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = ClippingsState::path(dir.path());
    assert_eq!(path, dir.path().join("sync-clippings.json"));
    assert_eq!(ClippingsState::load(&path)?, ClippingsState::default(), "missing loads empty");

    std::fs::write(&path, "{not json")?;
    assert_eq!(ClippingsState::load(&path)?, ClippingsState::default(), "broken loads empty");
    assert!(dir.path().join("sync-clippings.json.bad").exists(), "set aside");
    assert!(!path.exists());

    let mut state = ClippingsState { login: "login".into(), ..Default::default() };
    state.due.insert("b1".into());
    state.unsupported = true;
    state.save(&path)?;
    assert_eq!(ClippingsState::load(&path)?, state, "round trip");

    std::fs::remove_file(&path)?;
    std::fs::create_dir(&path)?;
    assert!(ClippingsState::load(&path).is_err(), "one that can't be read isn't taken for empty");
    Ok(())
}
