//! Lookups against the catalog: sources and warnings, preferences, base
//! forms, open indexes, prepare and cancellation.

use super::*;

#[test]
fn catalog_without_a_query_lists_dictionaries_and_sources() {
    let f = Fixture::new();
    install(&f.join("dictionaries/n.ifo"), "Native", "word");
    install(&f.join("koreader/en/e.ifo"), "External", "word");
    f.store.save_dictionary_folders(&[f.join("koreader")]).unwrap();
    let reply = f.catalog();
    assert_eq!(reply.state, None, "no lookup was made");
    assert_eq!(reply.selected, None);
    assert_eq!(names(&reply), ["External", "Native"]);
    assert_eq!(reply.dictionaries[0].id, f.join("koreader/en/e.ifo").to_string_lossy());
    assert_eq!((reply.dictionaries[0].source, reply.dictionaries[0].relative.as_path()), (2, Path::new("en/e.ifo")));
    let sources: Vec<_> =
        reply.sources.iter().map(|s| (s.root.clone(), s.native, s.downloads, s.status.clone())).collect();
    assert_eq!(
        sources,
        [
            (f.store.dictionary_dir(), true, false, SourceStatus::Available),
            (f.store.dictionary_downloads_dir(), false, true, SourceStatus::Absent),
            (f.join("koreader"), false, false, SourceStatus::Available)
        ]
    );
    assert!(reply.warnings.is_empty());
    // Cached until invalidated or rescanned.
    install(&f.join("koreader/later.ifo"), "Later", "word");
    assert_eq!(f.catalog().dictionaries.len(), 2);
    assert_eq!(f.reply(f.worker.catalog(true)).0.dictionaries.len(), 3);
}

#[test]
fn deleting_a_native_dictionary_removes_its_files_cache_and_set_entries() {
    let f = Fixture::new();
    install(&f.join("dictionaries/nested/n.ifo"), "Native", "word");
    install(&f.join("ext/e.ifo"), "External", "word");
    f.store.save_dictionary_folders(&[f.join("ext")]).unwrap();
    // The native dictionary is searched, so its index cache is built.
    assert!(matches!(f.lookup("word").state, Some(State::Definition { .. })));
    let indexes = || {
        fs::read_dir(f.store.dictionary_cache())
            .map(|r| r.flatten().filter(|e| e.path().extension().is_some_and(|e| e == "index")).count())
            .unwrap_or(0)
    };
    assert_eq!(indexes(), 2, "both searched dictionaries built an index");
    edit(&f.worker, Edit::Create { id: "bits".into(), name: "Bits".into() });
    let reply = f.catalog();
    assert!(reply.sets.iter().any(|s| s.id == "bits" && s.dictionaries.iter().any(|p| p.id == "nested/n.ifo")));

    // An external dictionary refuses, and nothing changes.
    let external = f.join("ext/e.ifo").to_string_lossy().into_owned();
    let refused = wait_client(&f.worker, f.worker.delete(DEFAULT, &external));
    assert_eq!(refused.change_error, Some(DeleteError::NotNative.text(f.store.l10n())));
    assert!(f.join("ext/e.ifo").is_file());

    // Deleting from another set's page replies with that set applied.
    let reply = wait_client(&f.worker, f.worker.delete("bits", "nested/n.ifo"));
    assert!(reply.change_error.is_none(), "{:?}", reply.change_error);
    assert_eq!(reply.active_set, "bits");
    assert!(reply.dictionaries.iter().any(|d| d.id == external && d.disabled), "{:?}", reply.dictionaries);
    assert!(!f.join("dictionaries/nested/n.ifo").exists(), "its files are gone");
    assert!(!f.join("dictionaries/nested").exists(), "its emptied folder is pruned");
    assert_eq!(indexes(), 1, "its index cache is gone; the external dictionary's stays");
    assert!(reply.dictionaries.iter().all(|d| d.id != "nested/n.ifo"), "{:?}", reply.dictionaries);
    assert!(reply.sets.iter().all(|s| s.dictionaries.iter().all(|p| p.id != "nested/n.ifo")), "{:?}", reply.sets);
    let saved = fs::read_to_string(f.store.dictionary_preferences()).unwrap();
    assert!(!saved.contains("nested/n.ifo"), "{saved}");
}

#[test]
fn a_failed_file_removal_leaves_the_dictionary_listed_to_delete_again() {
    let f = Fixture::new();
    install(&f.join("dictionaries/n.ifo"), "Native", "word");
    // A directory where the .idx file belongs can't be removed as a file.
    // The .ifo goes last, so the dictionary stays listed (with an error)
    // instead of vanishing with hidden leftovers behind.
    fs::remove_file(f.join("dictionaries/n.idx")).unwrap();
    fs::create_dir(f.join("dictionaries/n.idx")).unwrap();
    let refused = wait_client(&f.worker, f.worker.delete(DEFAULT, "n.ifo"));
    assert!(refused.change_error.is_some(), "{:?}", refused.change_error);
    assert!(f.join("dictionaries/n.ifo").is_file(), "the .ifo stays, so the dictionary stays listed");
    assert!(
        refused.dictionaries.iter().any(|d| d.id == "n.ifo"),
        "still listed after the failed delete: {:?}",
        refused.dictionaries
    );
    // Clearing the blocker lets the same delete finish.
    fs::remove_dir(f.join("dictionaries/n.idx")).unwrap();
    fs::write(f.join("dictionaries/n.idx"), b"").unwrap();
    let reply = wait_client(&f.worker, f.worker.delete(DEFAULT, "n.ifo"));
    assert!(reply.change_error.is_none(), "{:?}", reply.change_error);
    assert!(reply.dictionaries.iter().all(|d| d.id != "n.ifo"), "{:?}", reply.dictionaries);
}

#[test]
fn source_problems_are_warnings_next_to_working_lookups() {
    let f = Fixture::new();
    install(&f.join("dictionaries/n.ifo"), "Native", "word");
    fs::write(f.join("dictionaries/broken.ifo"), b"broken").unwrap();
    install(&f.join("locked/l.ifo"), "Locked", "word");
    fs::set_permissions(f.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let readable = fs::read_dir(f.join("locked")).is_ok(); // running as root
    f.store.save_dictionary_folders(&[f.join("gone"), f.join("locked")]).unwrap();
    let reply = f.lookup("word");
    fs::set_permissions(f.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        matches!(&reply.state, Some(State::Definition { entries: t, .. }) if t.iter().any(|e| e.blocks.iter().any(|b| b.text.contains("Native text"))))
    );
    assert!(reply.dictionaries.iter().any(|d| d.name == "broken" && d.error.is_some()), "broken stays listed");
    let english = |w: &Warning| w.text(L10n::english());
    assert!(english(&reply.warnings[0]).contains("gone") && english(&reply.warnings[0]).contains("not available"));
    // The screen words it in its own language, so a switch shows the new one.
    let russian = reply.warnings[0].text(crate::i18n::locale("ru"));
    assert!(russian.contains("gone") && russian != english(&reply.warnings[0]), "{russian}");
    if !readable {
        assert_eq!(reply.warnings.len(), 2);
        assert!(english(&reply.warnings[1]).contains("locked"), "{:?}", reply.warnings);
    }

    // An invalid configuration is a warning; the native folder still works.
    fs::write(f.join("dictionary-folders.json"), b"{broken").unwrap();
    let reply = f.complete(f.worker.lookup("word".into(), true));
    assert!(matches!(reply.state, Some(State::Definition { .. })));
    assert_eq!(reply.sources.len(), 2, "Verso's folder and Downloads");
    assert!(english(&reply.warnings[0]).contains("only Verso's folder"), "{:?}", reply.warnings);

    // Only broken sources: Missing, with the reasons alongside.
    fs::remove_dir_all(f.store.dictionary_dir()).unwrap();
    f.store.save_dictionary_folders(&[f.join("gone")]).unwrap();
    let reply = f.lookup("word");
    assert_eq!(reply.state, Some(State::Missing));
    assert_eq!(reply.warnings.len(), 1);
}

#[test]
fn invalidation_cancels_in_flight_work_and_drops_removed_sources() {
    let f = Fixture::new();
    install(&f.join("dictionaries/n.ifo"), "Native", "native");
    install(&f.join("ext/e.ifo"), "External", "word");
    f.store.save_dictionary_folders(&[f.join("ext")]).unwrap();
    assert!(
        matches!(f.lookup("word").state, Some(State::Definition { entries: t, .. }) if t.iter().any(|e| e.blocks.iter().any(|b| b.text.contains("External"))))
    );
    // A lookup in flight when the folder is removed must not be published
    // after the new catalog, nor answer from the removed source.
    let stale = f.worker.lookup("word".into(), true);
    f.store.save_dictionary_folders(&[]).unwrap();
    let id = f.worker.lookup("word".into(), false);
    let (mut reply, earlier) = f.reply(id);
    while !reply.complete {
        reply = f.reply(id).0;
    }
    assert!(earlier.iter().all(|&e| e == stale));
    assert_eq!(reply.state, Some(State::NoResult), "removed source no longer answers");
    assert_eq!(names(&reply), ["Native"]);
    assert_eq!(reply.sources.len(), 2, "Verso's folder and Downloads");
    std::thread::sleep(Duration::from_millis(50));
    assert!(f.worker.receive().is_none(), "nothing published after the latest reply");
}

#[test]
fn preferences_survive_source_removal_and_re_adding() {
    let f = Fixture::new();
    install(&f.join("dictionaries/n.ifo"), "Native", "word");
    install(&f.join("ext/a.ifo"), "A", "word");
    install(&f.join("ext/b.ifo"), "B", "word");
    f.store.save_dictionary_folders(&[f.join("ext")]).unwrap();
    assert_eq!(names(&f.catalog()), ["A", "B", "Native"]);
    let b = f.join("ext/b.ifo").to_string_lossy().into_owned();
    let a = f.join("ext/a.ifo").to_string_lossy().into_owned();
    edit(&f.worker, Edit::MoveDictionary { set: DEFAULT.into(), dictionary: b.clone(), position: 0 }); // B, A, Native
    // Disabled dictionaries follow the enabled ones.
    edit(&f.worker, Edit::Disabled { set: DEFAULT.into(), dictionary: a.clone(), disabled: true }); // B, Native, A
    assert_eq!(names(&f.catalog()), ["B", "Native", "A"]);

    f.store.save_dictionary_folders(&[]).unwrap();
    assert_eq!(names(&f.catalog()), ["Native"]);
    // A change while the folder is gone keeps the removed dictionaries' preferences.
    edit(&f.worker, Edit::Disabled { set: DEFAULT.into(), dictionary: "n.ifo".into(), disabled: true });
    f.worker.flush().unwrap();

    // Re-adding restores flags and relative order, also after a restart.
    f.store.save_dictionary_folders(&[f.join("ext")]).unwrap();
    let mut f = f;
    (f.worker, f.wake) = Fixture::worker(&f.store);
    let reply = f.catalog();
    assert_eq!(names(&reply), ["B", "Native", "A"]);
    let flags: Vec<_> = reply.dictionaries.iter().map(|d| d.disabled).collect();
    assert_eq!(flags, [false, true, true]);
}

#[test]
fn preferred_base_form_beats_lower_exact_and_selection_and_disabled_are_respected() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "box");
    install(&f.join("dictionaries/b.ifo"), "B", "boxes");
    let reply = f.lookup("boxes");
    assert_eq!(reply.selected.as_deref(), Some("a.ifo"));
    assert!(matches!(reply.state, Some(State::Definition { base_forms: Some(_), .. })));
    f.worker.open("b.ifo");
    let reply = f.reply(reply.id).0;
    assert_eq!(reply.selected.as_deref(), Some("b.ifo"));
    assert!(matches!(reply.state, Some(State::Definition { base_forms: None, .. })));
    edit(&f.worker, Edit::MoveDictionary { set: DEFAULT.into(), dictionary: "b.ifo".into(), position: 0 });
    assert_eq!(f.lookup("boxes").selected.as_deref(), Some("b.ifo"), "preference changes apply immediately");
    edit(&f.worker, Edit::Disabled { set: DEFAULT.into(), dictionary: "b.ifo".into(), disabled: true });
    let reply = f.lookup("boxes");
    assert_eq!(reply.selected.as_deref(), Some("a.ifo"), "disabled dictionaries are not searched");
    assert_eq!(reply.matches.len(), 1);
    edit(&f.worker, Edit::Disabled { set: DEFAULT.into(), dictionary: "a.ifo".into(), disabled: true });
    assert_eq!(f.lookup("boxes").state, Some(State::Disabled));
}

#[test]
fn exact_homographs_and_aliases_stay_together_without_base_forms() {
    let f = Fixture::new();
    install_entries(
        &f.join("dictionaries/a.ifo"),
        "A",
        &[("boxes", "First exact"), ("boxes", "Second exact"), ("box", "Base form")],
        &[("boxes", 0), ("containers", 1)],
    );
    install(&f.join("dictionaries/b.ifo"), "B", "boxes");
    let reply = f.lookup("boxes");
    assert_eq!(reply.selected.as_deref(), Some("a.ifo"));
    let Some(State::Definition { entries, base_forms }) = reply.state else { panic!("expected exact entries") };
    assert_eq!(base_forms, None);
    assert_eq!(entries.iter().map(|e| e.headword.as_str()).collect::<Vec<_>>(), ["boxes", "boxes"]);
    assert_eq!(entries[0].blocks[0].text, "First exact");
    assert_eq!(entries[1].blocks[0].text, "Second exact");
    let reply = f.lookup("containers");
    let Some(State::Definition { entries, base_forms }) = reply.state else { panic!("expected alias") };
    assert_eq!(base_forms, None);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].headword, "boxes");
    assert_eq!(entries[0].blocks[0].text, "Second exact");
}

#[test]
fn worker_forms_exceptions_possessives_function_words_and_non_english_exact() {
    let f = Fixture::new();
    install_entries(
        &f.join("dictionaries/a.ifo"),
        "A",
        &[
            ("box", "container"),
            ("study", "learn"),
            ("run", "move"),
            ("hope", "expect"),
            ("tree", "plant"),
            ("lie", "recline"),
            ("lye", "decoy"),
            ("good", "fine"),
            ("well", "fine"),
            ("be", "decoy"),
            ("ax", "tool"),
            ("axe", "tool"),
            ("axis", "line"),
            ("hi", "decoy for his"),
            ("again", "decoy for against"),
            ("Слово", "word"),
        ],
        &[],
    );
    for (query, expected) in [
        ("boxes", vec!["box"]),
        ("studies", vec!["study"]),
        ("running", vec!["run"]),
        ("hoping", vec!["hope"]),
        ("tree's", vec!["tree"]),
        ("trees’", vec!["tree"]),
        ("lying", vec!["lie"]),
        ("best", vec!["good", "well"]),
        ("axes", vec!["ax", "axe", "axis"]),
    ] {
        let reply = f.lookup(query);
        let Some(State::Definition { entries, base_forms }) = reply.state else { panic!("no forms for {query}") };
        assert_eq!(entries.iter().map(|e| e.headword.as_str()).collect::<Vec<_>>(), expected, "{query}");
        assert_eq!(base_forms, Some(BaseForms { query: query.into(), count: expected.len(), parts: false }));
    }
    for query in ["zzqxyings", "his", "against", "this", "two words"] {
        assert_eq!(f.lookup(query).state, Some(State::NoResult), "{query}");
    }
    let reply = f.lookup("СЛОВО");
    let Some(State::Definition { entries, base_forms }) = reply.state else { panic!("no non-English exact") };
    assert_eq!(base_forms, None);
    assert_eq!(entries[0].headword, "Слово");
}

#[test]
fn forms_search_dictionary_order_and_passages_get_no_base_forms() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    install(&f.join("dictionaries/b.ifo"), "B", "thunder");
    let reply = f.lookup("THUNDERS");
    assert_eq!(reply.selected.as_deref(), Some("a.ifo"));
    assert!(
        matches!(reply.state, Some(State::Definition { base_forms: Some(ref forms), .. }) if forms.query == "THUNDERS")
    );
    for query in ["two thunders", "привет", "café"] {
        assert_eq!(f.lookup(query).state, Some(State::NoResult), "{query:?}");
    }
    // Surrounding whitespace is trimmed for base forms as for the index.
    let reply = f.lookup("thunders\n");
    assert!(
        matches!(reply.state, Some(State::Definition { base_forms: Some(ref forms), .. }) if forms.query == "thunders")
    );
}

#[test]
fn oversized_queries_are_misses_without_dictionary_errors() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    for query in ["a".repeat(4097), "İ".repeat(1366)] {
        let reply = f.lookup(&query);
        assert!(reply.matches.is_empty());
        assert_eq!(reply.selected, None);
        assert_eq!(reply.state, Some(State::NoResult));
        assert!(reply.dictionaries.iter().all(|d| d.error.is_none()));
    }
}

#[test]
fn misses_and_failures_are_skipped_and_diagnostics_remain_separate() {
    for query in ["absent", "thunders", "two words"] {
        let f = Fixture::new();
        install(&f.join("dictionaries/a.ifo"), "A", "other");
        install(&f.join("dictionaries/b.ifo"), "B", "other");
        fs::write(f.join("dictionaries/a.idx"), b"broken").unwrap();
        let reply = f.lookup(query);
        assert_eq!(reply.selected, None);
        assert_eq!(reply.state, Some(State::NoResult));
        assert!(reply.matches.is_empty());
        assert!(reply.dictionaries[0].error.is_some());
        fs::write(f.join("dictionaries/b.idx"), b"broken").unwrap();
        let reply = f.complete(f.worker.lookup(query.into(), true));
        assert_eq!(reply.state, Some(State::NoResult));
        assert!(reply.dictionaries.iter().all(|d| d.error.is_some()));
    }
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    install(&f.join("dictionaries/b.ifo"), "B", "thunder");
    fs::write(f.join("dictionaries/a.idx"), b"broken").unwrap();
    let reply = f.lookup("thunders");
    assert_eq!(reply.selected.as_deref(), Some("b.ifo"));
    assert_eq!(reply.matches.len(), 1);
    assert!(matches!(reply.state, Some(State::Definition { base_forms: Some(_), .. })));
}

#[test]
fn lookup_cancelled_before_it_starts_publishes_nothing() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    // Gate the thread at its catalog wake so cancellation is deterministic,
    // rather than racing a very short fixture lookup against the test thread.
    let (woke, wake) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let blocked = Mutex::new(blocked);
    let worker = Worker::new(
        f.store.clone(),
        Waker::new(move || {
            woke.send(()).unwrap();
            blocked.lock().unwrap().recv().unwrap();
        }),
    );
    worker.catalog(false);
    wake.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(worker.receive().is_some());
    // No edit pending: a flush doesn't wait behind the busy thread.
    worker.flush().unwrap();
    worker.lookup("thunders".into(), false);
    worker.cancel();
    release.send(()).unwrap();
    worker.service.close_sync(""); // Waits for the thread.
    assert!(worker.receive().is_none());
    assert!(wake.try_recv().is_err(), "a cancelled lookup never wakes the UI");
}

#[test]
fn unreadable_definition_keeps_its_index_hit_and_management_diagnostic() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    fs::write(f.join("dictionaries/a.dict"), [0xff; 6]).unwrap();
    let reply = f.lookup("thunders");
    // Not "no definition" next to "1 found": the match opens on its error page.
    assert_eq!(reply.selected.as_deref(), Some("a.ifo"));
    assert!(matches!(reply.state, Some(State::Error(_))));
    assert_eq!(reply.matches.len(), 1, "counts do not require readable definitions");
    assert!(reply.dictionaries[0].error.is_some());
    install(&f.join("dictionaries/b.ifo"), "B", "thunder");
    let reply = f.complete(f.worker.lookup("thunders".into(), true));
    assert_eq!(reply.selected.as_deref(), Some("b.ifo"));
    assert_eq!(reply.matches.len(), 2);
    assert!(matches!(reply.state, Some(State::Definition { .. })));
}

#[test]
fn single_dictionary_reuses_its_backend_for_exact_and_forms() {
    let f = Fixture::new();
    let path = f.join("dictionaries/a.ifo");
    install(&path, "A", "thunder");
    let mut inner = inner(&f);
    assert_eq!(inner.lookup("other", &|| true).1, State::NoResult);
    // The cached backend has everything needed. Reopening during either lookup
    // would fail because its metadata is no longer on disk.
    fs::remove_file(path).unwrap();
    let (selected, state) = inner.lookup("thunders", &|| true);
    assert_eq!(selected.as_deref(), Some("a.ifo"));
    assert!(matches!(state, State::Definition { base_forms: Some(_), .. }));
}

#[test]
fn open_indexes_outlive_the_lookup_and_definitions_open_only_to_show_one() {
    let f = Fixture::new();
    let a = f.join("dictionaries/a.ifo");
    install(&a, "A", "other");
    install(&f.join("dictionaries/b.ifo"), "B", "thunder");
    let mut inner = inner(&f);
    assert_eq!(inner.lookup("thunder", &|| true).0.as_deref(), Some("b.ifo"));
    assert_eq!(inner.probes.len(), 2);
    assert_eq!(inner.definitions.as_ref().map(|(id, _)| id.as_str()), Some("b.ifo"));
    // Closing the sheet releases the definitions file but keeps the indexes.
    inner.definitions = None;
    // A's files are gone: reopening its index or definitions would fail.
    let base = basename(&a).unwrap();
    for file in [a.clone(), sibling(&base, "idx"), sibling(&base, "dict")] {
        fs::remove_file(file).unwrap();
    }
    let (selected, state) = inner.lookup("thunders", &|| true);
    assert_eq!(selected.as_deref(), Some("b.ifo"));
    assert!(matches!(state, State::Definition { base_forms: Some(_), .. }));
    assert!(inner.catalog.dictionaries.iter().all(|d| d.error.is_none()));
    // Discovery drops every open file; A is no longer listed.
    assert!(inner.discover(&|| true));
    assert!(inner.probes.is_empty() && inner.definitions.is_none());
    assert_eq!(inner.lookup("thunder", &|| true).0.as_deref(), Some("b.ifo"));
    assert_eq!(inner.probes.len(), 1);
}

#[test]
fn prepare_opens_the_searched_indexes_and_stops_when_asked() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    install(&f.join("dictionaries/b.ifo"), "B", "other");
    install(&f.join("dictionaries/c.ifo"), "C", "third");
    let mut inner = inner(&f);
    inner.edit_preferences(Edit::Disabled { set: DEFAULT.into(), dictionary: "c.ifo".into(), disabled: true }).unwrap();
    // Cancelled before the first index: nothing opens.
    inner.prepare(&Selection::default(), &|| false);
    assert!(inner.probes.is_empty());
    inner.prepare(&Selection::default(), &|| true);
    let mut open: Vec<_> = inner.probes.keys().cloned().collect();
    open.sort();
    assert_eq!(open, ["a.ifo", "b.ifo"], "only dictionaries some set searches");
    assert!(inner.definitions.is_none(), "definitions open only to show an entry");
    // The lookup reuses them: A's index file is gone from disk.
    for e in fs::read_dir(f.store.dictionary_cache()).unwrap() {
        fs::remove_file(e.unwrap().path()).unwrap();
    }
    assert_eq!(inner.lookup("thunder", &|| true).0.as_deref(), Some("a.ifo"));
}

#[test]
fn a_request_from_any_client_stops_a_running_prepare() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    let ticket = f.worker.service.sent.load(Ordering::Relaxed);
    f.worker.prepare(Selection::default());
    // A lookup sent after it moves the send count on, and still completes.
    assert!(matches!(f.lookup("thunder").state, Some(State::Definition { .. })));
    assert!(f.worker.service.sent.load(Ordering::Relaxed) > ticket);
}

#[test]
fn a_failed_read_closes_the_index_so_the_next_lookup_rebuilds_it() {
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "thunder");
    let mut inner = inner(&f);
    assert!(matches!(inner.lookup("thunder", &|| true).1, State::Definition { .. }));
    // Damage the open cache file in place: the kept handle now fails.
    let cache = fs::read_dir(f.store.dictionary_cache())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "index"))
        .unwrap();
    fs::OpenOptions::new().write(true).open(&cache).unwrap().set_len(70).unwrap();
    assert_eq!(inner.lookup("thunder", &|| true).1, State::NoResult);
    assert!(inner.catalog.dictionaries[0].error.is_some());
    assert!(inner.probes.is_empty(), "a failed index is closed");
    // Reopening finds the damaged cache invalid and rebuilds it.
    assert!(matches!(inner.lookup("thunder", &|| true).1, State::Definition { .. }));
    assert!(inner.catalog.dictionaries[0].error.is_none());
}

#[test]
fn cancellation_at_any_point_marks_no_errors() {
    use std::cell::Cell;
    let f = Fixture::new();
    install(&f.join("dictionaries/a.ifo"), "A", "other");
    install(&f.join("dictionaries/b.ifo"), "B", "thunder");
    install_entries(
        &f.join("dictionaries/c.ifo"),
        "C",
        &[("研究", "research"), ("研究生", "graduate student"), ("生命", "life")],
        &[],
    );
    let mut inner = inner(&f);
    // Cancel at the nth check, through index building, exact and forms, the
    // dictionary switches and every base-form candidate, until one completes.
    // A first definition may already have been published before a later
    // cancellation. The client clears that mailbox; cancellation must never
    // turn an interrupted read into a dictionary error.
    for n in 0.. {
        assert!(n < 1000, "the lookup never completed");
        let checks = Cell::new(0);
        let current = || {
            checks.set(checks.get() + 1);
            checks.get() <= n
        };
        let (_, state) = inner.lookup("thunders", &current);
        if checks.get() <= n {
            assert!(matches!(state, State::Definition { base_forms: Some(_), .. }), "{state:?}");
            break;
        }
        if let State::Definition { base_forms, .. } = state {
            assert!(base_forms.is_some(), "cancelled at check {n}");
        }
        assert!(inner.catalog.dictionaries.iter().all(|d| d.error.is_none()), "cancelled at check {n}");
    }
    // The same sweep through an all-Han window's split (dictionary C), which
    // probes many spans per dictionary: cancelling during the split must
    // likewise mark no dictionary failed.
    let text: Vec<std::ops::Range<usize>> = (0..4).map(|i| i * "研".len()..(i + 1) * "研".len()).collect();
    let context = ContextWindow { text: "研究生命".into(), units: text, anchor: 2 };
    let query = context.text[context.units[context.anchor].clone()].to_owned();
    for n in 0.. {
        assert!(n < 5000, "the split lookup never completed");
        let checks = Cell::new(0);
        let current = || {
            checks.set(checks.get() + 1);
            checks.get() <= n
        };
        let mailbox = Arc::new(Mailbox {
            result: Mutex::new(None),
            ready: Condvar::new(),
            session: Mutex::new(None),
            latest: AtomicU64::new(0),
            waker: Waker::new(|| {}),
        });
        let request = Request { id: 0, mailbox: mailbox.clone(), revision: 0 };
        inner.lookup_session(&request, &query, "zh", Some(&context), &current);
        if checks.get() <= n {
            break;
        }
        assert!(inner.catalog.dictionaries.iter().all(|d| d.error.is_none()), "cancelled at check {n}");
    }
}
