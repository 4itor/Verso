use super::state::State;
use super::*;
use crate::library::Stamp;
use md5::{Digest, Md5};

fn remote(timestamp: u64, device_id: &str, position: Option<&str>, percent: Option<f64>) -> Remote {
    Remote {
        position: position.map(|p| Position(p.into())),
        percent,
        device: "Phone".into(),
        device_id: device_id.into(),
        timestamp,
        ..Default::default()
    }
}
fn seen(timestamp: u64, position: Option<&str>) -> Seen {
    Seen { timestamp, device_id: "PHONE".into(), position: position.map(|p| Position(p.into())), ..Default::default() }
}

/// Read under a file name key, logged in as "A".
fn named(remote: Remote, key: &str) -> Remote {
    remote.read_under(Matching::Filename, &Key(key.into()), "A")
}
fn named_seen(timestamp: u64, key: &str) -> Seen {
    Seen::of(&named(remote(timestamp, "PHONE", None, None), key))
}

#[test]
fn book_keys_match_koreader() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // KOReader's Filename key for this name, as a kosync server stored it.
    let named = Path::new("/mnt/us/documents/Heart in Winter, The - Kevin Barry (269).epub");
    assert_eq!(kosync::filename_md5(named)?.0, "f4f9f043531f8d9ce4964c10e20be969");
    // `partial_md5_checksum` from KOReader's sidecar for this book. The
    // file is in the private testbooks/, so other checkouts skip it.
    let real = root.join("../../testbooks/kun-myths-ru.epub");
    if real.is_file() {
        assert_eq!(kosync::partial_md5(&real)?.0, "4d46c7391048f3488de9d01de1594a8b");
    } else {
        eprintln!("skipping {}: not here", real.display());
    }
    // Shorter than the later offsets (3565 bytes): samples at 0, 1024 and 4096.
    assert_eq!(kosync::partial_md5(&root.join("tests/fixtures/reader.epub"))?.0, "df8c1371a02f46fbf877e3027d6dc730");
    // A sample that would start at the very end stops the hash.
    let dir = tempfile::tempdir()?;
    let bytes: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8).collect();
    let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    for (len, samples) in [(0, vec![]), (1024, vec![(0, 1024)]), (5000, vec![(0, 1024), (1024, 2048), (4096, 5000)])] {
        let path = dir.path().join(format!("{len}.epub"));
        std::fs::write(&path, &bytes[..len])?;
        let mut want = Md5::new();
        for (start, end) in samples {
            want.update(&bytes[start..end]);
        }
        assert_eq!(kosync::partial_md5(&path)?.0, hex(&want.finalize()), "{len} bytes");
    }
    Ok(())
}

#[test]
fn state_caches_keys_by_stamp_and_a_broken_file_loads_empty_but_an_unreadable_one_fails() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = State::path(dir.path());
    let book = dir.path().join("b1.epub");
    std::fs::write(&book, "a book")?;
    let mut state = State::load(&path)?;
    assert_eq!(state.device_id.len(), 32, "a new device id");
    let stamp = Stamp { size: 10, modified_secs: 1, modified_nanos: 0 };
    let key = |k: &str| Ok(Key(k.into()));
    let (contents, filename) = (Matching::Contents, Matching::Filename);
    assert_eq!(state.key("b1", &book, &stamp, contents, || key("first"))?.0.0, "first");
    assert_eq!(state.key("b1", &book, &stamp, contents, || panic!("cached"))?.0.0, "first");
    state.pushed.insert("b1".into(), 77);
    state.pending.insert("b1".into(), Local { position: Position("/p".into()), progress: 5000, at: 9 });
    state.refuse("b1", remote(300, "PHONE", Some("/a"), Some(0.5)), "login");
    state.save(&path)?;

    let mut loaded = State::load(&path)?;
    assert_eq!(loaded, state, "round trip, device id included");
    // A changed file gets a new key; a failed one leaves the cache alone.
    let changed = Stamp { modified_secs: 2, ..stamp.clone() };
    assert!(loaded.key("b1", &book, &changed, contents, || Err(std::io::ErrorKind::NotFound.into())).is_err());
    assert_eq!(loaded.key("b1", &book, &changed, contents, || key("second"))?.0.0, "second");
    assert_eq!(loaded.key("b1", &book, &changed, contents, || panic!("cached"))?.0.0, "second");
    // Keys follow the matching; a file name one is computed every time (a
    // renamed file keeps its stamp).
    assert_eq!(loaded.known_key("b1", filename), None);
    assert_eq!(loaded.key("b1", &book, &changed, filename, || key("name"))?.0.0, "name");
    assert_eq!(loaded.key("b1", &book, &changed, filename, || key("renamed"))?.0.0, "renamed");
    assert_eq!(
        (loaded.known_key("b1", contents), loaded.known_key("b1", filename)),
        (None, Some(Key("renamed".into())))
    );
    // A file name key holds while its file is there.
    std::fs::rename(&book, dir.path().join("moved.epub"))?;
    assert_eq!(loaded.known_key("b1", filename), None);
    // A new key forgets what was sent and refused under the old one.
    loaded.pushed.insert("b1".into(), 77);
    loaded.refuse("b1", remote(400, "PHONE", Some("/a"), Some(0.5)), "login");
    // The same key for the same file changes nothing, so nothing is saved.
    assert_eq!(loaded.key("b1", &book, &changed, filename, || key("renamed"))?, (Key("renamed".into()), false));
    assert!(loaded.pushed.contains_key("b1") && loaded.refused.contains_key("b1"), "same key");
    loaded.key("b1", &book, &changed, filename, || key("moved"))?;
    assert!(loaded.pushed.is_empty() && loaded.refused.is_empty());
    // A key saved before the matching was a choice is a file contents one.
    let stamp_json = serde_json::to_value(&stamp)?;
    std::fs::write(
        &path,
        serde_json::json!({"device_id": "ABC", "keys": {"b1": {"stamp": stamp_json, "key": "k"}}}).to_string(),
    )?;
    let mut old = State::load(&path)?;
    assert_eq!(old.key("b1", &book, &stamp, contents, || panic!("cached"))?.0.0, "k");

    // Parked pushed survives a save and load; a missing or broken field
    // loads empty without failing the file.
    let mut parked = State::default();
    parked.device_id = "ABC".into();
    parked.for_login("A");
    parked.pushed.insert("b1".into(), 7);
    assert!(parked.for_login("B"));
    parked.save(&path)?;
    let mut back = State::load(&path)?;
    assert_eq!(back, parked, "parked pushed round trip");
    assert!(back.for_login("A"));
    assert_eq!(back.pushed.get("b1"), Some(&7));
    std::fs::write(&path, r#"{"device_id":"ABC","pushed":{"b1":5},"parked_pushed":7}"#)?;
    let broken_parked = State::load(&path)?;
    assert_eq!((broken_parked.pushed.get("b1"), broken_parked.login.as_str()), (Some(&5), ""));

    // A file from before `refused` loads.
    std::fs::write(&path, r#"{"device_id":"ABC","pushed":{"b1":5}}"#)?;
    let old = State::load(&path)?;
    assert_eq!((old.device_id.as_str(), old.pushed.get("b1"), old.refused.len()), ("ABC", Some(&5), 0));
    // An older file with `refused_login` and no `backfilled` maps `refused_login`
    // into `login`, keeps `refused`, and defaults `backfilled` to `false`.
    let refused = serde_json::to_value(&state.refused["b1"])?;
    let legacy = serde_json::json!({
        "device_id": "ABC",
        "pushed": {"b1": 5},
        "refused": {"b1": refused},
        "refused_login": "old-login",
    });
    std::fs::write(&path, legacy.to_string())?;
    let migrated = State::load(&path)?;
    assert_eq!(migrated.login, "old-login");
    assert_eq!(migrated.refused.len(), 1);
    assert!(!migrated.backfilled);
    // A remembered record that doesn't parse goes alone.
    let json = serde_json::json!({"device_id": "ABC", "pushed": {"b1": 5}, "refused": {"b1": refused, "b2": {"timestamp": "x"}}});
    std::fs::write(&path, json.to_string())?;
    let partly = State::load(&path)?;
    assert_eq!(
        (partly.pushed.get("b1"), partly.refused.keys().map(String::as_str).collect::<Vec<_>>()),
        (Some(&5), vec!["b1"])
    );

    std::fs::write(&path, r#"{"device_id":"ABC","pending":{"b1":7}}"#)?;
    let broken = State::load(&path)?;
    assert!(broken.pending.is_empty() && broken.pushed.is_empty());
    assert_eq!(broken.device_id.len(), 32);
    assert_ne!(broken.device_id, state.device_id);
    assert!(dir.path().join(format!("{}.bad", super::state::FILE)).exists(), "set aside");

    // One that can't be read isn't taken for empty.
    std::fs::create_dir(&path)?;
    assert!(State::load(&path).is_err());
    Ok(())
}

#[test]
fn for_login_scopes_pushed_refused_and_backfilled_while_keeping_keys_and_pending() -> anyhow::Result<()> {
    let mut state = State::default();
    // Changing login on an empty state updates `login` but reports nothing cleared.
    assert!(!state.for_login("login-a"));
    assert_eq!(state.login, "login-a");
    // Same login never clears or reports a change.
    let stamp = Stamp { size: 10, modified_secs: 1, modified_nanos: 0 };
    state.key("b1", Path::new("b1.epub"), &stamp, Matching::Contents, || Ok(Key("k1".into())))?;
    state.pending.insert("b1".into(), Local { position: Position("/p".into()), progress: 100, at: 1 });
    state.pushed.insert("b1".into(), 50);
    state.refuse("b2", remote(200, "PHONE", Some("/a"), None), "login-a");
    state.backfilled = true;
    assert!(!state.for_login("login-a"));
    assert_eq!(state.pushed.len(), 1);
    assert_eq!(state.refused.len(), 1);
    assert!(state.backfilled);

    // Changing login clears pushed, refused, and backfilled, while keeping keys and pending.
    assert!(state.for_login("login-b"));
    assert_eq!(state.login, "login-b");
    assert!(state.pushed.is_empty());
    assert!(state.refused.is_empty());
    assert!(!state.backfilled);
    assert_eq!(state.known_key("b1", Matching::Contents), Some(Key("k1".into())));
    assert!(state.pending.contains_key("b1"));

    // Returns true even when only `backfilled` was set.
    state.backfilled = true;
    assert!(state.for_login("login-c"));
    assert!(!state.backfilled);
    // And false when everything login-scoped is empty again.
    assert!(!state.for_login("login-d"));

    // Returning to a login restores the pushed it parked.
    assert!(state.for_login("login-a"));
    assert_eq!(state.pushed.get("b1"), Some(&50));
    assert!(!state.for_login("login-a"));
    // A changed book key clears its parked pushed entries too.
    assert!(state.for_login("login-b"));
    let changed = Stamp { modified_secs: 2, ..stamp };
    state.key("b1", Path::new("b1.epub"), &changed, Matching::Contents, || Ok(Key("k2".into())))?;
    assert!(state.pushed.is_empty());
    assert!(!state.for_login("login-a"), "the parked entry was cleared");
    assert!(state.pushed.is_empty());

    // Only the newest 3 other logins' pushed are kept.
    let mut state = State::default();
    for (i, login) in ["l1", "l2", "l3", "l4"].into_iter().enumerate() {
        state.for_login(login);
        state.pushed.insert("b".into(), i as u64 + 1);
    }
    assert!(state.for_login("l5"));
    assert!(state.pushed.is_empty());
    assert!(!state.for_login("l1"), "the oldest was dropped");
    assert!(state.pushed.is_empty());
    assert!(state.for_login("l2"));
    assert_eq!(state.pushed.get("b"), Some(&2));
    assert!(state.for_login("l4"));
    assert_eq!(state.pushed.get("b"), Some(&4));
    Ok(())
}

/// Refusals keep the newest record per book and the newest
/// `MAX_REFUSED` books, under one login.
#[test]
fn refused_keeps_the_newest_and_follows_the_login() {
    let mut state = State::default();
    for i in 0..=state::MAX_REFUSED as u64 {
        state.refuse(&format!("b{i}"), remote(100 + i, "PHONE", Some("/a"), None), "me");
    }
    assert_eq!(state.refused.len(), state::MAX_REFUSED);
    assert!(!state.refused.contains_key("b0"), "the oldest went");
    state.refuse("b1", remote(50, "PHONE", Some("/b"), None), "me");
    assert_eq!(state.refused["b1"].timestamp, 101, "an older record doesn't replace a newer one");
    state.refuse("b1", remote(900, "PHONE", Some("/b"), None), "me");
    assert_eq!(state.refused["b1"].timestamp, 900);
    state.refuse("b1", remote(900, "TAB", Some("/c"), None), "me");
    assert_eq!(state.refused["b1"].device_id, "TAB", "undated records share a number: the last read stays");
    state.refuse("b2", remote(1, "PHONE", None, Some(0.1)), "you");
    assert_eq!(state.refused.keys().collect::<Vec<_>>(), ["b2"], "another login starts over");
    let long = "/body/p".repeat(state::MAX_REFUSED_BYTES / 7);
    state.refuse("b3", remote(2, "PHONE", Some(&long), None), "you");
    assert!(!state.refused.contains_key("b3"), "too large to keep");
}

#[test]
fn offer_follows_koreaders_rules() {
    use Offer::{Nothing, Record, Show};
    fn at(p: &str) -> Option<&str> {
        Some(p)
    }
    let cases = [
        ("new, elsewhere", remote(100, "PHONE", at("/a"), Some(0.5)), None, 0, 3, Some(9), Show),
        // 1. Somewhere to go, from another device.
        ("ours", remote(100, "KINDLE", at("/a"), None), None, 0, 3, Some(9), Nothing),
        ("empty", remote(100, "PHONE", None, None), None, 0, 3, Some(9), Nothing),
        // 2. Newer than what was offered and what was pushed.
        ("offered before", remote(100, "PHONE", at("/a"), None), Some(seen(100, at("/z"))), 0, 3, Some(9), Nothing),
        ("older than our push", remote(100, "PHONE", at("/a"), None), None, 100, 3, Some(9), Nothing),
        ("newer than both", remote(101, "PHONE", at("/a"), None), Some(seen(100, at("/z"))), 100, 3, Some(9), Show),
        // 3. Moved since it was offered; a percentage alone can't say.
        ("same position", remote(200, "PHONE", at("/a"), None), Some(seen(100, at("/a"))), 0, 3, Some(9), Nothing),
        (
            "returned after our push",
            remote(200, "PHONE", at("/a"), None),
            Some(seen(100, at("/a"))),
            150,
            3,
            Some(9),
            Show,
        ),
        ("percentage only", remote(200, "PHONE", None, Some(0.6)), Some(seen(100, None)), 0, 3, Some(9), Show),
        // 4. On another page, else recorded without asking.
        ("same page", remote(100, "PHONE", at("/a"), None), None, 0, 3, Some(3), Record),
        ("not in the book", remote(100, "PHONE", at("/a"), None), None, 0, 3, None, Record),
        ("ours, same page", remote(100, "KINDLE", at("/a"), None), None, 0, 3, Some(3), Nothing),
        // Readest's page a little behind is recorded; further behind, ahead
        // and other devices keep the page rule.
        ("Readest 3 behind", remote(100, "readest", at("/a"), None), None, 0, 3, Some(0), Record),
        ("Readest further behind", remote(100, "readest", at("/a"), None), None, 0, 4, Some(0), Show),
        ("Readest ahead", remote(100, "readest", at("/a"), None), None, 0, 3, Some(4), Show),
        ("another device 3 behind", remote(100, "PHONE", at("/a"), None), None, 0, 3, Some(0), Show),
        // Seen under another key (a renamed file, the other matching): not this record.
        (
            "seen under another name",
            named(remote(100, "PHONE", at("/a"), None), "x"),
            Some(named_seen(200, "y")),
            0,
            3,
            Some(9),
            Show,
        ),
        (
            "seen under this name",
            named(remote(100, "PHONE", at("/a"), None), "x"),
            Some(named_seen(200, "x")),
            0,
            3,
            Some(9),
            Nothing,
        ),
        // Seen under another server or account: not this record.
        (
            "seen under another login",
            remote(100, "PHONE", at("/a"), None).read_under(Matching::Filename, &Key("x".into()), "B"),
            Some(named_seen(200, "x")),
            0,
            3,
            Some(9),
            Show,
        ),
        (
            "seen before logins",
            named(remote(100, "PHONE", at("/a"), None), "x"),
            Some(Seen { login: None, ..named_seen(200, "x") }),
            0,
            3,
            Some(9),
            Nothing,
        ),
        (
            "seen before names",
            named(remote(100, "PHONE", at("/a"), None), "x"),
            Some(seen(200, None)),
            0,
            3,
            Some(9),
            Show,
        ),
    ];
    for (name, remote, seen, pushed, here, page, want) in cases {
        assert_eq!(offer(&remote, "KINDLE", seen.as_ref(), pushed, here, page), want, "{name}");
    }
}

#[test]
fn push_never_overwrites_a_newer_position_from_another_device() {
    let at = Some("/a");
    let cases = [
        ("nothing there", None, None, 0, true),
        ("an empty record", Some(remote(500, "PHONE", None, None)), None, 0, true),
        ("ours, however new", Some(remote(500, "KINDLE", at, None)), None, 0, true),
        ("same position re-sent", Some(remote(500, "PHONE", at, None)), Some(seen(400, at)), 400, true),
        ("returned after our push", Some(remote(500, "PHONE", at, None)), Some(seen(400, at)), 450, false),
        ("as old as our push", Some(remote(450, "PHONE", at, None)), None, 450, true),
        ("seen (Stay here)", Some(remote(500, "PHONE", at, None)), Some(seen(500, at)), 450, true),
        ("percentage only, newer", Some(remote(500, "PHONE", None, Some(0.4))), None, 0, false),
        (
            "seen under another name",
            Some(named(remote(500, "PHONE", at, None), "x")),
            Some(named_seen(500, "y")),
            0,
            false,
        ),
    ];
    for (name, remote, seen, pushed, want) in cases {
        assert_eq!(may_push(remote.as_ref(), "KINDLE", seen.as_ref(), pushed), want, "{name}");
    }
}

/// A title from a book file has no limit of its own.
#[test]
fn long_book_details_are_cut_at_a_character_boundary() {
    let metadata = crate::library::Metadata { title: "字".repeat(5000), authors: "Ann".into(), ..Default::default() };
    let details = Details::of(Path::new("/books/a.epub"), &metadata);
    assert_eq!((details.title, details.authors), ("字".repeat(341), "Ann".into()));
}

/// Store books are extensionless EPUBs, so both the syncable formats and
/// Readest (EPUB only) take them; a file with an extension in the same
/// folder is not a store book.
#[test]
fn sync_takes_store_books_as_epubs() {
    let store = Path::new("/mnt/onboard/.kobo/kepub");
    let _store = crate::platform::storage::override_store_books(store);
    let book = store.join("2edaaf40-6f9e-4f2e");
    assert!(syncable(&book));
    let config = Config { preset: Preset::Readest, ..Default::default() };
    assert!(config.takes(&book));
    assert!(!config.takes(&store.join("book.fb2")));
    assert!(!syncable(&store.join("notes.txt")), "text files never sync");
    assert!(!syncable(Path::new("/books/notes.txt")));
    assert!(!config.takes(Path::new("/books/novel.fb2")), "Readest takes EPUB only");
}

#[test]
fn book_details_follow_the_preset_across_restarts() -> anyhow::Result<()> {
    let mut config = Config::default();
    let presets = [Preset::BookOrbit, Preset::Koreader, Preset::CrossPoint, Preset::Other, Preset::Readest];
    for preset in presets {
        config.preset = preset;
        assert_eq!(config.send_details(), matches!(preset, Preset::CrossPoint | Preset::Readest));
        config.set_send_details(!config.send_details());
    }
    let mut saved: Config = serde_json::from_str(&serde_json::to_string(&config)?)?;
    for preset in presets {
        saved.preset = preset;
        assert_eq!(saved.send_details(), preset == Preset::Other);
    }
    Ok(())
}

#[test]
fn highlights_follow_the_preset_across_restarts() -> anyhow::Result<()> {
    let mut config = Config::default();
    let presets = [Preset::BookOrbit, Preset::Koreader, Preset::CrossPoint, Preset::Other, Preset::Readest];
    for preset in presets {
        config.preset = preset;
        assert!(!config.send_highlights(), "{preset:?} starts off");
    }
    config.preset = Preset::CrossPoint;
    config.set_send_highlights(true);
    config.preset = Preset::Other;
    config.set_send_highlights(true);
    config.preset = Preset::Readest;
    config.set_send_highlights(true);
    assert!(config.send_highlights(), "Readest's own switch saves");
    for preset in [Preset::BookOrbit, Preset::Koreader] {
        config.preset = preset;
        config.set_send_highlights(true);
        assert!(!config.send_highlights(), "{preset:?} always answers false");
    }
    let mut saved: Config = serde_json::from_str(&serde_json::to_string(&config)?)?;
    for preset in presets {
        saved.preset = preset;
        assert_eq!(
            saved.send_highlights(),
            matches!(preset, Preset::CrossPoint | Preset::Readest | Preset::Other),
            "{preset:?}"
        );
    }
    Ok(())
}

#[test]
fn an_old_settings_file_loads_highlights_off() -> anyhow::Result<()> {
    // No `send_highlights` at all (saved before it existed): off everywhere.
    for json in
        ["{}", r#"{"preset":"crosspoint"}"#, r#"{"preset":"other","send_details":{"crosspoint":true,"other":true}}"#]
    {
        let config: Config = serde_json::from_str(json)?;
        for preset in [Preset::BookOrbit, Preset::Koreader, Preset::CrossPoint, Preset::Other, Preset::Readest] {
            let mut config = config.clone();
            config.preset = preset;
            assert!(!config.send_highlights(), "{json} as {preset:?}");
        }
    }
    // A partial one reads field by field, like the rest. A missing
    // `readest` flag (saved before it existed) loads as off, keeping the
    // other presets' saved flags.
    let mut config: Config = serde_json::from_str(r#"{"preset":"crosspoint","send_highlights":{"other":true}}"#)?;
    assert!(!config.send_highlights());
    config.preset = Preset::Readest;
    assert!(!config.send_highlights(), "no readest flag saved: off");
    config.preset = Preset::Other;
    assert!(config.send_highlights());
    let mut config: Config = serde_json::from_str(r#"{"preset":"readest","send_highlights":{"readest":true}}"#)?;
    assert!(config.send_highlights());
    config.preset = Preset::Other;
    assert!(!config.send_highlights(), "Readest's flag is its own");
    Ok(())
}

#[test]
fn legacy_book_details_apply_only_to_the_saved_preset() -> anyhow::Result<()> {
    let mut config: Config = serde_json::from_str(r#"{"send_details":{"book_orbit":true,"koreader":true}}"#)?;
    for preset in [Preset::BookOrbit, Preset::Koreader] {
        config.preset = preset;
        assert!(!config.send_details());
    }
    let mut config: Config = serde_json::from_str(r#"{"preset":"other","send_details":true}"#)?;
    assert!(config.send_details());
    config.preset = Preset::BookOrbit;
    assert!(!config.send_details());
    let config: Config = serde_json::from_str(r#"{"preset":"crosspoint","send_details":false}"#)?;
    assert!(!config.send_details());
    let config: Config = serde_json::from_str(r#"{"preset":"readest","send_details":false}"#)?;
    assert!(!config.send_details());
    Ok(())
}

/// Before Readest existed a settings file has no `readest` object: under the
/// Readest preset it loads signed out, with book details on by default. A
/// missing field of the Readest login is signed out too, and the shared
/// login never signs Readest in.
#[test]
fn an_old_settings_file_loads_signed_out_of_readest_with_details_on() -> anyhow::Result<()> {
    assert_eq!(serde_json::to_value(Preset::Readest)?, "readest");
    for json in [
        "{}",
        r#"{"preset":"readest"}"#,
        r#"{"preset":"readest","send_details":{"crosspoint":true,"other":true}}"#,
        r#"{"preset":"readest","readest":{"username":"me","key":"abcd"}}"#,
        r#"{"preset":"readest","readest":{"username":"me","key":"abcd","key_id":7}}"#,
        r#"{"preset":"readest","address":"https://sync.example","username":"me","key":"abcd"}"#,
    ] {
        let mut config: Config = serde_json::from_str(json)?;
        config.preset = Preset::Readest;
        assert!(config.send_details(), "{json}: details on for Readest");
        assert!(!config.has_login(), "{json}: signed out");
        assert!(config.login().username.is_empty() && config.login().key.is_empty(), "{json}: no partial login");
    }
    let signed: Config = serde_json::from_str(
        r#"{"preset":"readest","readest":{"username":"me","key":"abcd","key_id":"uuid"},"send_details":{"readest":false}}"#,
    )?;
    assert!(signed.has_login());
    assert!(!signed.send_details(), "the Readest details switch saves");
    assert_eq!((signed.login().username.as_str(), signed.login().key.as_str()), ("me", "abcd"));
    Ok(())
}

/// Readest's fingerprint is the account: a new key for the same account
/// keeps it, another account or matching changes it, and only the "Readest"
/// fallback username uses the key. Login still holds the key, so a 401 stop
/// lifts on a new key.
#[test]
fn readest_fingerprint_follows_the_account_not_the_key() {
    let login = |username: &str, key: &str, matching: Matching| -> Login {
        Config {
            preset: Preset::Readest,
            readest: ReadestLogin { username: username.into(), key: key.into(), key_id: "id".into() },
            matching,
            ..Config::default()
        }
        .login()
    };
    let account = login("reader@example.com", "key-a", Matching::Contents);
    let new_key = login("reader@example.com", "key-b", Matching::Contents);
    assert_eq!(account.fingerprint(), new_key.fingerprint(), "same account, new key");
    assert_eq!(account.account(), new_key.account(), "highlights use the same fingerprint");
    assert_ne!(account, new_key, "Login holds the key, so the 401 stop lifts");
    assert_ne!(account.fingerprint(), login("other@example.com", "key-a", Matching::Contents).fingerprint());
    assert_ne!(account.fingerprint(), login("reader@example.com", "key-a", Matching::Filename).fingerprint());
    // The shared address is not part of Readest's account.
    let moved = Config {
        address: "https://elsewhere.example".into(),
        ..Config {
            preset: Preset::Readest,
            readest: ReadestLogin { username: "reader@example.com".into(), key: "key-a".into(), key_id: "id".into() },
            ..Config::default()
        }
    };
    assert_eq!(moved.login(), account, "nor of its 401 stop");
    // Without an account label the fallback name is not enough to tell
    // accounts apart, so the key is hashed.
    let fallback = login(READEST_FALLBACK_USERNAME, "key-a", Matching::Contents);
    assert_ne!(fallback.fingerprint(), login(READEST_FALLBACK_USERNAME, "key-b", Matching::Contents).fingerprint());
    assert_ne!(fallback.fingerprint(), login("reader", "key-a", Matching::Contents).fingerprint());
}

/// A v0.4.0 CrossPoint setup (Other at the hosted address, no
/// `send_details`) moves to the preset once, with book details on; a newer
/// config, another address or another preset stays.
#[test]
fn old_crosspoint_setups_move_to_the_preset() -> anyhow::Result<()> {
    for (json, moves) in [
        (r#"{"preset":"other","address":"https://sync.crosspointreader.com"}"#, true),
        (r#"{"preset":"other","address":" HTTPS://Sync.CrossPointReader.com/ "}"#, true),
        (r#"{"preset":"other","address":"http://sync.crosspointreader.com"}"#, true),
        (r#"{"preset":"other","address":"https://sync.crosspointreader.com/kosync"}"#, false),
        (r#"{"preset":"other","address":"https://sync.crosspointreader.com.evil"}"#, false),
        (r#"{"preset":"other","address":"https://sync.example.org"}"#, false),
        (r#"{"preset":"book_orbit","address":"https://sync.crosspointreader.com"}"#, false),
        (
            r#"{"preset":"other","address":"https://sync.crosspointreader.com","send_details":{"crosspoint":true,"other":false}}"#,
            false,
        ),
    ] {
        let config: Config = serde_json::from_str(json)?;
        assert_eq!(config.preset == Preset::CrossPoint, moves, "{json}");
        if moves {
            assert!(config.send_details(), "{json}");
            let saved: Config = serde_json::from_str(&serde_json::to_string(&config)?)?;
            assert_eq!(saved, config, "{json}");
        }
    }
    Ok(())
}

#[test]
fn config_reads_field_by_field() -> anyhow::Result<()> {
    let read = |json: &str| serde_json::from_str::<Config>(json);
    let full = r#"{"on":true,"check":"manual","send":"automatic","check_on_open":false,"check_on_wake":true,
        "send_every":15,"wifi":"battery_30","preset":"other","address":"http://pc:3000","username":"me","key":"k",
        "matching":"filename","send_details":{"crosspoint":true,"other":true,"readest":true},"send_highlights":{"crosspoint":true,"other":true,"readest":true},
        "readest":{"username":"readest-me","key":"rk","key_id":"kid"}}"#;
    let config = read(full)?;
    assert_eq!(
        (config.on, config.check, config.check_on_open, config.send_every, config.wifi, config.username.as_str()),
        (true, Direction::Manual, false, 15, WifiRule::Battery30, "me")
    );
    assert!(config.send_details());
    assert!(config.send_highlights());
    assert!(config.send_highlights.readest, "Readest's highlights flag reads and round-trips");
    assert_eq!(
        (config.readest.username.as_str(), config.readest.key.as_str(), config.readest.key_id.as_str()),
        ("readest-me", "rk", "kid")
    );
    assert_eq!(serde_json::to_value(&config)?, serde_json::from_str::<serde_json::Value>(full)?);
    // A newer build's value resets only itself, as does an interval not
    // offered; anything but an object is the default. The old `mode` is
    // ignored: sync reads as Off.
    let config = read(
        r#"{"mode":"automatic","check":"sometimes","send":"manual","send_every":7,"preset":"koreader","username":7,"address":"a"}"#,
    )?;
    let want = Config { send: Direction::Manual, preset: Preset::Koreader, address: "a".into(), ..Config::default() };
    assert_eq!(config, want);
    assert_eq!(
        (config.on, config.check, config.send_every, config.wifi),
        (false, Direction::Automatic, 5, WifiRule::Battery20)
    );
    assert_eq!(read(r#""on""#)?, Config::default());
    // File contents keeps the fingerprint saved before matching existed.
    let login = Config { username: "me".into(), key: "k".into(), ..Config::default() }.login();
    assert_eq!(login.fingerprint(), "328811e6792308e236e6fc2c07c04d25");
    assert_ne!(Login { matching: Matching::Filename, ..login.clone() }.fingerprint(), login.fingerprint());
    // Another password is the same account; anything else isn't.
    let other = |change: fn(&mut Login)| {
        let mut other = login.clone();
        change(&mut other);
        other.account() != login.account()
    };
    assert!(!other(|l| l.key = "other".into()));
    assert!(other(|l| l.preset = Preset::Koreader) && other(|l| l.address = "https://a.example".into()));
    assert!(other(|l| l.username = "you".into()) && other(|l| l.matching = Matching::Filename));
    Ok(())
}

/// The log's login label tells logins apart without naming the address or
/// username, and reads the same address typed differently as one.
#[test]
fn login_log_label_hides_the_login_and_tells_logins_apart() -> anyhow::Result<()> {
    let config = |address: &str, username: &str| Config {
        preset: Preset::Other,
        address: address.into(),
        username: username.into(),
        key: "k".into(),
        ..Config::default()
    };
    let label = config("https://sync.example.org", "reader").login().log_label("device-a");
    assert!(label.starts_with("Other server ") && !label.contains("example") && !label.contains("reader"), "{label}");
    // The login part also covers the password and the address as typed.
    let server = |label: &str| label.split(" login ").next().unwrap().to_owned();
    assert_eq!(server(&label), server(&config("HTTPS://sync.example.org/", "reader").login().log_label("device-a")));
    assert_ne!(label, config("https://sync.example.org", "reader2").login().log_label("device-a"));
    assert_ne!(label, config("https://other.example.org", "reader").login().log_label("device-a"));
    // Salted with this device's id: same salt, same label; another device's
    // log can't be searched offline for a guessed password or username.
    assert_eq!(label, config("https://sync.example.org", "reader").login().log_label("device-a"));
    assert_ne!(label, config("https://sync.example.org", "reader").login().log_label("device-b"));
    // A typed address adds its shape: never the host or an unknown path part
    // (Kavita's path holds an API key).
    assert!(label.ends_with(" address https domain"), "{label}");
    for (address, shape) in [
        ("https://sync.example.org", "https domain"),
        (" HTTPS://Sync.Example.org:8443/api/koreader/0123secretkey/ ", "https domain:8443/api/koreader/*/"),
        ("sync.example.org/users/auth", "no-scheme domain/users/auth"),
        ("http://192.168.1.20:7200", "http lan-ip:7200"),
        ("https://203.0.113.7", "https public-ip"),
        ("http://[fd00::1]:81/kosync", "http lan-ip:81/kosync"),
        ("http://nas.local", "http mdns-name"),
        ("http://nas:x/?k=secret", "http bare-name:bad-port with-query"),
        ("https://user:pass@sync.example.org", "https domain with-userinfo"),
        ("", "no-scheme no-host"),
    ] {
        assert_eq!(address_shape(address), shape, "{address}");
    }
    // The built-in CrossPoint server needs no address and reads back as itself.
    let crosspoint = serde_json::from_str::<Config>(r#"{"preset":"crosspoint","username":"u","key":"k"}"#)?;
    assert_eq!(crosspoint.preset, Preset::CrossPoint);
    assert!(crosspoint.has_login());
    assert_eq!(crate::sync::kosync::base(&crosspoint), crate::sync::kosync::CROSSPOINT_SERVER);
    Ok(())
}
