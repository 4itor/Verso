//! The shared service and its clients: settings edits, migration, saved
//! preferences and sets, discovery limits, retry and rescan.

use super::*;

#[test]
fn shared_service_is_lazy_and_routes_overlapping_requests_and_cancellation_per_client() {
    let f = Fixture::new();
    let (settings, _) = Fixture::worker(&f.store);
    assert!(Arc::ptr_eq(&f.worker.service, &settings.service));
    assert!(!f.store.dictionary_preferences().exists(), "client construction does not discover dictionaries");
    install(&f.join("dictionaries/a.ifo"), "A", "word");
    let lookup = f.worker.lookup("word".into(), false);
    let catalog = settings.catalog(false);
    let reply = wait_client(&settings, catalog);
    assert!(reply.state.is_none());
    let reply = wait_client(&f.worker, lookup);
    assert!(matches!(reply.state, Some(State::Definition { .. })));
    assert!(settings.receive().is_none());
    let lookup = f.worker.lookup("word".into(), false);
    settings.catalog(false);
    settings.flush().unwrap(); // Does not cancel another client's lookup.
    assert!(matches!(wait_client(&f.worker, lookup).state, Some(State::Definition { .. })));
    let catalog = settings.catalog(false);
    f.worker.cancel();
    assert!(wait_client(&settings, catalog).state.is_none());
    // Preference changes cancel obsolete lookups; management keeps its own mailbox.
    let lookup = f.worker.lookup("word".into(), false);
    let created = settings.edit(Edit::Create { id: "set".into(), name: "Set".into() });
    f.store.save_dictionary_folders(&[]).unwrap();
    let reply = wait_client(&settings, created);
    // An already completed reply may be waiting; there is no later publication.
    if let Some(old) = f.worker.receive() {
        assert_eq!(old.id, lookup);
    }
    let lookup = f.worker.lookup("word".into(), false);
    assert!(matches!(wait_client(&f.worker, lookup).state, Some(State::Definition { .. })));
    assert_eq!(reply.active_set, "set", "an edit replies with the edited set");
    assert!(reply.dictionaries.iter().all(|d| d.disabled));
}
#[test]
fn bounded_flush_returns_while_the_thread_is_busy_and_the_edit_still_saves() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "word");
    // Hold the thread in its first publication, as an uncancellable install
    // or scan would; dropping `release` lets every later one through.
    let (woke, wake) = mpsc::channel();
    let (release, blocked) = mpsc::channel::<()>();
    let blocked = Mutex::new(blocked);
    let worker = Worker::new(
        f.store.clone(),
        Waker::new(move || {
            let _ = woke.send(());
            let _ = blocked.lock().unwrap().recv();
        }),
    );
    worker.catalog(false);
    wake.recv_timeout(Duration::from_secs(5)).unwrap();
    worker.edit(Edit::Create { id: "set".into(), name: "Set".into() });
    assert_eq!(worker.flush_within(Duration::from_millis(50)).unwrap(), Flushed::StillSaving);
    drop(release);
    assert_eq!(worker.flush_within(Duration::from_secs(5)).unwrap(), Flushed::Saved);
    assert_eq!(read_preferences(&f.store.dictionary_preferences()).unwrap().0.set("set").name, "Set");
}
#[test]
fn migration_new_dictionary_placement_and_missing_positions_survive_restart() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "word");
    let legacy = vec![
        crate::dictionary::Preference { id: "gone.ifo".into(), disabled: true },
        crate::dictionary::Preference { id: "a.ifo".into(), disabled: true },
    ];
    atomic(&f.store.dictionary_preferences(), &legacy).unwrap();
    let reply = f.catalog();
    assert_eq!(reply.sets[0].dictionaries, legacy);
    set(&f.worker, "english", "en", "a.ifo");
    install(&f.join("dictionaries/b.ifo"), "B", "word");
    let reply = f.reply(f.worker.catalog(true)).0;
    let saved: Preferences = serde_json::from_slice(&fs::read(f.store.dictionary_preferences()).unwrap()).unwrap();
    // New enabled dictionaries join the end of the enabled ones; turning one
    // on in a set does the same; new disabled ones go last.
    assert_eq!(
        saved.set(DEFAULT).dictionaries.iter().map(|d| (&*d.id, d.disabled)).collect::<Vec<_>>(),
        [("b.ifo", false), ("gone.ifo", true), ("a.ifo", true)]
    );
    assert_eq!(
        saved.set("english").dictionaries.iter().map(|d| (&*d.id, d.disabled)).collect::<Vec<_>>(),
        [("a.ifo", false), ("gone.ifo", true), ("b.ifo", true)]
    );
    assert_eq!(reply.sets, saved.sets);
    // A new Store models a process restart, not just another client.
    let restarted = Worker::new(Store::at(f.root.clone()), Waker::new(|| {}));
    let reply = wait_client(&restarted, restarted.catalog(false));
    assert_eq!(reply.sets, saved.sets);
    install(&f.join("dictionaries/gone.ifo"), "Gone", "word");
    let reply = wait_client(&restarted, restarted.catalog(true));
    assert_eq!(
        reply.dictionaries.iter().map(|d| (&*d.id, d.disabled)).collect::<Vec<_>>(),
        [("b.ifo", false), ("gone.ifo", true), ("a.ifo", true)]
    );
}
#[test]
fn set_language_gates_forms_and_script_fallback_uses_the_resulting_sets_languages() {
    let f = Fixture::new();
    install_entries(
        &f.join("dictionaries/a.ifo"),
        "A",
        &[("box", "base"), ("boxes", "exact"), ("thunder", "form"), ("слово", "word")],
        &[],
    );
    f.catalog();
    set(&f.worker, "english", "en", "a.ifo");
    set(&f.worker, "french", "fr", "a.ifo");
    set(&f.worker, "russian", "ru", "a.ifo");
    for (language, query, expected_set, definition, base_form) in [
        ("", "thunders", DEFAULT, true, true),
        ("eng-US", "thunders", "english", true, true),
        ("fr", "thunders", "french", false, false),
        ("fr", "boxes", "french", true, false),
        ("en", "слово", "russian", true, false),
        ("ru", "thunders", "english", true, true),
    ] {
        let selection = Selection { language: language.into(), ..Default::default() };
        let reply = f.complete(f.worker.lookup_in(query.into(), false, selection));
        assert_eq!(reply.active_set, expected_set);
        assert_eq!(matches!(&reply.state, Some(State::Definition { .. })), definition, "{language} {query}");
        assert_eq!(matches!(&reply.state, Some(State::Definition { base_forms: Some(_), .. })), base_form);
    }
}
#[test]
fn settings_edits_apply_to_retained_reader_client_and_are_durable_before_reply() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "word");
    install(&f.join("dictionaries/b.ifo"), "B", "word");
    assert_eq!(f.lookup("word").selected.as_deref(), Some("a.ifo"));
    let (settings, _) = Fixture::worker(&f.store);
    set(&settings, "english", "en-US", "a.ifo");
    edit(&settings, Edit::Disabled { set: "english".into(), dictionary: "b.ifo".into(), disabled: false });
    edit(&settings, Edit::MoveDictionary { set: "english".into(), dictionary: "b.ifo".into(), position: 0 });
    edit(&settings, Edit::Rename { set: "english".into(), name: "English books".into() });
    let reply = edit(&settings, Edit::MoveSet { set: "english".into(), position: 0 });
    assert_eq!(reply.sets[0].name, "English books");
    let persisted: Preferences = serde_json::from_slice(&fs::read(f.store.dictionary_preferences()).unwrap()).unwrap();
    assert_eq!(persisted.sets, reply.sets);
    let selection = Selection { book_set: Some("english".into()), language: "ru".into() };
    let lookup = || f.complete(f.worker.lookup_in("word".into(), false, selection.clone()));
    assert_eq!(lookup().selected.as_deref(), Some("b.ifo"));
    edit(&settings, Edit::Disabled { set: "english".into(), dictionary: "b.ifo".into(), disabled: true });
    assert_eq!(lookup().selected.as_deref(), Some("a.ifo"));
    // Editing a set never changes Default.
    edit(&settings, Edit::Disabled { set: "english".into(), dictionary: "a.ifo".into(), disabled: true });
    assert_eq!(lookup().state, Some(State::Disabled));
    assert_eq!(f.lookup("word").selected.as_deref(), Some("a.ifo"));
    edit(&settings, Edit::Delete { set: "english".into() });
    assert_eq!(lookup().active_set, DEFAULT);
    let reply = wait_client(&settings, settings.edit(Edit::Delete { set: DEFAULT.into() }));
    assert!(reply.change_error.is_some());
    assert_eq!(reply.sets.len(), 1);
}
#[test]
fn unreadable_preferences_use_empty_default_and_failed_saves_retry_at_barrier() {
    let f = Fixture::new();
    let path = f.store.dictionary_preferences();
    fs::write(&path, b"{broken").unwrap();
    install(&f.join("dictionaries/a.ifo"), "A", "word");
    install(&f.join("dictionaries/b.ifo"), "B", "word");
    let reply = f.lookup("word");
    assert_eq!(reply.active_set, DEFAULT);
    assert!(!reply.dictionaries[0].disabled);
    assert!(
        reply.warnings.iter().any(|w| w.text(L10n::english()).contains("preferences couldn't be read")),
        "{:?}",
        reply.warnings
    );
    // Discovery never replaces a damaged file; a repaired one is picked up.
    assert_eq!(fs::read(&path).unwrap(), b"{broken");
    let repaired = vec![crate::dictionary::Preference { id: "b.ifo".into(), disabled: false }];
    atomic(&path, &repaired).unwrap();
    // An edit chosen on the defaults is refused once the file reads again.
    let reply = wait_client(
        &f.worker,
        f.worker.edit(Edit::Disabled { set: DEFAULT.into(), dictionary: "b.ifo".into(), disabled: true }),
    );
    assert!(reply.change_error.is_some());
    let reply = f.complete(f.worker.lookup("word".into(), true));
    assert_eq!(reply.selected.as_deref(), Some("b.ifo"));
    assert!(reply.warnings.is_empty(), "{:?}", reply.warnings);
    let saved: Preferences = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved.set(DEFAULT).dictionaries.len(), 2, "migrated and new dictionary saved");
    // A user's change replaces a damaged file and clears the warning.
    fs::write(&path, b"[{\"id\":7}]").unwrap();
    f.reply(f.worker.catalog(true));
    assert_eq!(fs::read(&path).unwrap(), b"[{\"id\":7}]");
    edit(&f.worker, Edit::Disabled { set: DEFAULT.into(), dictionary: "a.ifo".into(), disabled: true });
    let reply = f.lookup("word");
    assert!(reply.warnings.is_empty(), "{:?}", reply.warnings);
    let saved: Preferences = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert!(saved.set(DEFAULT).dictionaries.iter().any(|d| d.id == "a.ifo" && d.disabled));
    fs::remove_file(f.store.dictionary_preferences()).unwrap();
    fs::create_dir(f.store.dictionary_preferences()).unwrap();
    let reply = wait_client(&f.worker, f.worker.edit(Edit::Create { id: "set".into(), name: "Set".into() }));
    assert!(reply.save_error.is_some());
    assert!(f.worker.flush().is_err());
    fs::remove_dir(f.store.dictionary_preferences()).unwrap();
    f.worker.flush().unwrap();
    let saved: Preferences = serde_json::from_slice(&fs::read(f.store.dictionary_preferences()).unwrap()).unwrap();
    assert_eq!(saved.set("set").name, "Set");
    // A file unreadable at load whose replacement failed to save too is read
    // again before a later edit or flush replaces it.
    let kept = fs::read(&path).unwrap();
    for later_flush in [true, false] {
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let worker = Worker::new(Store::at(f.root.clone()), Waker::new(|| {}));
        let reply = wait_client(&worker, worker.edit(Edit::Create { id: "lost".into(), name: "Lost".into() }));
        assert!(reply.save_error.is_some());
        fs::remove_dir(&path).unwrap();
        fs::write(&path, &kept).unwrap();
        if later_flush {
            assert!(worker.flush().is_err());
        } else {
            let reply = wait_client(&worker, worker.edit(Edit::Create { id: "other".into(), name: "Other".into() }));
            assert!(reply.change_error.is_some());
        }
        worker.flush().unwrap();
        assert_eq!(fs::read(&path).unwrap(), kept);
    }
}

#[test]
fn oversized_set_edits_preserve_saved_sets_and_survive_restart() {
    let f = Fixture::new();
    let mut preferences = Preferences::default();
    // A large collection's retained IDs are copied into each custom set.
    preferences.sets[0].dictionaries = (0..1024)
        .map(|i| crate::dictionary::Preference { id: format!("{i:04}{}", "d".repeat(96)), disabled: false })
        .collect();
    for i in 0.. {
        let mut candidate = preferences.clone();
        candidate.edit(Edit::Create { id: format!("set-{i}"), name: format!("Set {i}") }).unwrap();
        if preference_bytes(&candidate).is_err() {
            break;
        }
        preferences = candidate;
    }
    assert!(preferences.sets.len() > 1);
    let path = f.store.dictionary_preferences();
    atomic(&path, &preferences).unwrap();
    let saved = fs::read(&path).unwrap();
    assert_eq!(f.catalog().sets, preferences.sets);
    let reply = wait_client(&f.worker, f.worker.edit(Edit::Create { id: "overflow".into(), name: "Extra".into() }));
    assert!(reply.change_error.as_ref().is_some_and(|e| e.contains("1 MiB")));
    assert!(reply.save_error.is_none());
    assert_eq!(reply.sets, preferences.sets, "rejected candidate never becomes active");
    f.worker.flush().unwrap();
    assert_eq!(fs::read(&path).unwrap(), saved);

    let restarted = Worker::new(Store::at(f.root.clone()), Waker::new(|| {}));
    let reply = wait_client(&restarted, restarted.catalog(false));
    assert!(reply.warnings.is_empty());
    assert_eq!(reply.sets, preferences.sets);
    // A later valid edit retains every custom set instead of replacing them.
    let reply = edit(
        &restarted,
        Edit::Disabled {
            set: DEFAULT.into(),
            dictionary: preferences.sets[0].dictionaries[0].id.clone(),
            disabled: true,
        },
    );
    assert_eq!(reply.sets.len(), preferences.sets.len());
    assert_eq!(read_preferences(&path).unwrap().0.sets, reply.sets);
}

#[test]
fn discovery_respects_the_preference_read_limit_without_partial_updates() {
    let f = Fixture::new();
    let mut preferences = Preferences::default();
    preferences.sets[0].name.clear();
    let overhead = preference_bytes(&preferences).unwrap().len();
    preferences.sets[0].name = "x".repeat(PREFERENCES_LIMIT - overhead);
    assert_eq!(preference_bytes(&preferences).unwrap().len(), PREFERENCES_LIMIT);
    let path = f.store.dictionary_preferences();
    atomic(&path, &preferences).unwrap();
    assert_eq!(read_preferences(&path).unwrap().0, preferences, "exactly the limit is readable");
    assert_eq!(f.catalog().sets, preferences.sets);
    let saved = fs::read(&path).unwrap();

    install(&f.join("dictionaries/a.ifo"), "A", "word");
    install(&f.join("dictionaries/b.ifo"), "B", "word");
    let reply = f.reply(f.worker.catalog(true)).0;
    assert!(reply.warnings.iter().any(|w| w.text(L10n::english()).contains("1 MiB")));
    // Kept as what went wrong, so the screen words it in its own language.
    assert!(reply.warnings.contains(&Warning::SetsNotAdded(PrefsError::TooBig)), "{:?}", reply.warnings);
    assert_eq!(reply.sets, preferences.sets);
    assert_eq!(reply.dictionaries.len(), 2, "the catalog remains available");
    f.worker.flush().unwrap();
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert_eq!(read_preferences(&path).unwrap().0, preferences);

    // Make space and rescan: both additions can now be accepted and reopened.
    edit(&f.worker, Edit::Rename { set: DEFAULT.into(), name: "Default".into() });
    let reply = f.reply(f.worker.catalog(true)).0;
    assert!(reply.warnings.is_empty());
    assert_eq!(reply.sets[0].dictionaries.len(), 2);
    assert!(reply.dictionaries.iter().all(|d| !d.disabled));
    assert_eq!(read_preferences(&path).unwrap().0.sets, reply.sets);
}

#[test]
fn retry_reopens_a_repaired_dictionary_and_clears_errors_even_when_disabled() {
    let f = Fixture::new();
    let ifo = f.store.dictionary_dir().join("repair.ifo");
    install(&ifo, "Repair", "Hello");
    let data = ifo.with_extension("dict");
    fs::write(&data, b"").unwrap();
    let reply = f.lookup("Hello");
    assert!(reply.dictionaries[0].error.is_some());
    let reply =
        edit(&f.worker, Edit::Disabled { set: DEFAULT.into(), dictionary: "repair.ifo".into(), disabled: true });
    assert!(reply.dictionaries[0].disabled);
    let failed = wait_client(&f.worker, f.worker.retry(DEFAULT, "repair.ifo"));
    assert!(failed.dictionaries[0].error.is_some(), "retry must still read the failed entry");
    let rescan = wait_client(&f.worker, f.worker.catalog(true));
    assert!(rescan.dictionaries[0].error.is_some(), "rescan must not hide an unrepaired read error");
    fs::write(&data, b"Repair text").unwrap();
    let repaired = wait_client(&f.worker, f.worker.retry(DEFAULT, "repair.ifo"));
    assert!(repaired.dictionaries[0].error.is_none());
    assert!(repaired.dictionaries[0].disabled, "retry does not change set membership");
}

#[test]
fn rescan_retries_read_errors_and_refreshes_repaired_metadata() {
    let f = Fixture::new();
    let ifo = f.store.dictionary_dir().join("repair.ifo");
    install(&ifo, "Repair", "Hello");
    fs::write(ifo.with_extension("idx"), b"broken").unwrap();
    assert!(f.lookup("Hello").dictionaries[0].error.is_some());
    install(&ifo, "Renamed full dictionary", "Hello");
    let reply = wait_client(&f.worker, f.worker.catalog(true));
    assert!(reply.dictionaries[0].error.is_none());
    assert_eq!(reply.dictionaries[0].name, "Renamed full dictionary");
}

#[test]
fn edits_and_retries_publish_a_fresh_catalog_after_folder_changes() {
    let f = Fixture::new();
    install(&f.join("dictionaries/n.ifo"), "Native", "word");
    install(&f.join("ext/a.ifo"), "A", "word");
    assert_eq!(names(&f.catalog()), ["Native"]);
    f.store.save_dictionary_folders(&[f.join("ext")]).unwrap();
    let reply = edit(&f.worker, Edit::Rename { set: DEFAULT.into(), name: "All".into() });
    assert_eq!(names(&reply), ["Native", "A"], "the edit reply includes the added folder");
    f.store.save_dictionary_folders(&[]).unwrap();
    let reply = wait_client(&f.worker, f.worker.retry(DEFAULT, "n.ifo"));
    assert_eq!(names(&reply), ["Native"], "the retry reply drops the removed folder");
}

#[test]
fn sessions_count_index_hits_without_reading_other_definitions() {
    let f = Fixture::new();
    install_entries(&f.join("dictionaries/a.ifo"), "A", &[("box", "first"), ("box", "second")], &[("box", 0)]);
    install(&f.join("dictionaries/b.ifo"), "B", "boxes");
    // A text read would fail; counting its index hit must succeed.
    fs::write(f.join("dictionaries/b.dict"), [0xff; 6]).unwrap();
    install(&f.join("dictionaries/c.ifo"), "C", "absent");
    install(&f.join("dictionaries/d.ifo"), "D", "boxes");
    let path = f.join("dictionaries/d.ifo");
    fs::write(&path, fs::read_to_string(&path).unwrap().replace("sametypesequence=m", "sametypesequence=W")).unwrap();
    let reply = f.lookup("boxes");
    assert!(reply.complete);
    assert_eq!(reply.matches.len(), 2);
    assert_eq!(reply.matches[0].hits.records.len(), 2, "alias is deduplicated");
    assert_eq!(reply.matches[0].hits.forms, Some(1));
    assert_eq!(reply.matches[0].headwords(), ["box"]);
    assert_eq!(reply.matches[1].hits.forms, None);
    assert!(reply.dictionaries[1].error.is_none(), "unopened definition has not failed");
    let session = reply.id;
    f.worker.open("b.ifo");
    let opened = f.reply(session).0;
    assert_eq!(opened.matches, reply.matches);
    assert!(matches!(opened.state, Some(State::Error(_))));
    assert!(opened.dictionaries[1].error.is_some());
    f.worker.open("a.ifo");
    let opened = f.reply(session).0;
    assert!(matches!(opened.state, Some(State::Definition { entries, .. }) if entries.len() == 2));
    let reply = f.lookup("absent");
    assert_eq!(reply.matches.len(), 1);
    assert_eq!(reply.matches[0].dictionary, "c.ifo");
}
