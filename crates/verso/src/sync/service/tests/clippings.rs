//! Sending highlights, against the fake server.
use super::super::clippings::{BATCHES_PER_JOB, BOOKS_PER_JOB, Hooks as HighlightHooks, LibraryBook};
use super::*;
use crate::annotations::Annotation;
use crate::sync::clippings::{ClippingsState, Item, tests::record};
use std::collections::HashMap;

type OnBatch = Arc<dyn Fn() + Send + Sync>;

/// The fake's clippings API, and the library and highlights here.
#[derive(Default)]
pub(super) struct FakeClippings {
    /// Answers every batch while set, after the server took it.
    error: Mutex<Option<SyncError>>,
    /// Counts one item fewer than it got.
    short: Mutex<bool>,
    /// Runs while a batch is being sent.
    on_batch: Mutex<Option<OnBatch>>,
    library: Mutex<HashMap<String, LibraryBook>>,
    /// By `annotation_id`; None can't be read.
    records: Mutex<HashMap<String, Option<Vec<Annotation>>>>,
    /// How long reading one book's records takes.
    slow: Mutex<Duration>,
    reads: Mutex<usize>,
    /// Every batch sent, as the items were.
    sent: Mutex<Vec<Vec<Item>>>,
}
impl Fake {
    pub(super) fn take_clippings(&self, key: &Key, items: &[Item]) -> Result<usize, SyncError> {
        let removed = items.iter().filter(|item| matches!(item, Item::Removal { .. })).count();
        lock(&self.requests).push(format!("CLIP {} +{} -{removed}", key.0, items.len() - removed));
        lock(&self.highlights.sent).push(items.to_vec());
        let on_batch = lock(&self.highlights.on_batch).clone();
        if let Some(on_batch) = on_batch {
            on_batch();
        }
        if let Some(error) = lock(&self.highlights.error).clone() {
            return Err(error);
        }
        Ok(items.len() - usize::from(*lock(&self.highlights.short)))
    }
}

pub(super) fn hooks(fake: &Arc<Fake>) -> HighlightHooks {
    let (library, annotated, records) = (fake.clone(), fake.clone(), fake.clone());
    HighlightHooks {
        library: Box::new(move || Some(lock(&library.highlights.library).clone()).filter(|books| !books.is_empty())),
        annotated: Box::new(move || Some(lock(&annotated.highlights.records).keys().cloned().collect())),
        records: Box::new(move |id| {
            *lock(&records.highlights.reads) += 1;
            let slow = *lock(&records.highlights.slow);
            std::thread::sleep(slow);
            let found = lock(&records.highlights.records).get(id).cloned().unwrap_or_default();
            found.ok_or_else(|| anyhow::anyhow!("unreadable"))
        }),
    }
}

/// Sending Automatic and checking Manual, book a pushed, its highlight
/// switched on and the backfill done: nothing is due.
fn sending() -> Setup {
    sending_over(Box::new(|_, _, _| Ok(None)))
}

/// The same over Readest, signed in there with its highlights switch on
/// and the backfill done for that login: nothing is due.
fn sending_readest() -> Setup {
    let t = setup_with(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)));
    lock(&t.config).check = Direction::Manual;
    t.use_readest();
    t.add("a", "a.epub");
    t.push("/body/p[1]");
    lock(&t.config).set_send_highlights(true);
    t.push("/body/p[2]");
    assert!(lock(&t.config).send_highlights() && t.clippings().backfilled && t.due().is_empty());
    lock(&t.fake.requests).clear();
    t
}

/// The same, with Wi-Fi's rules in `reach`.
fn sending_over(reach: Box<Reach>) -> Setup {
    let t = setup_with(Some(Direction::Automatic), reach);
    lock(&t.config).check = Direction::Manual;
    t.add("a", "a.epub");
    t.push("/body/p[1]");
    lock(&t.config).set_send_highlights(true);
    t.push("/body/p[2]");
    assert!(t.clippings().backfilled && t.clippings().due.is_empty());
    lock(&t.fake.requests).clear();
    t
}

impl Setup {
    /// A library book with one highlight.
    fn add(&self, id: &str, name: &str) {
        let book = LibraryBook { path: self.file(name), annotation_id: format!("ann-{id}"), available: true };
        lock(&self.fake.highlights.library).insert(id.into(), book);
        self.highlight(id, &["1"]);
    }
    /// Book `id`'s highlights, at these paragraphs.
    fn highlight(&self, id: &str, at: &[&str]) {
        let records = at.iter().map(|p| record(&format!("/body/DocFragment[1]/p[{p}]"))).collect();
        lock(&self.fake.highlights.records).insert(format!("ann-{id}"), Some(records));
    }
    fn annotated(&self, id: &str) {
        self.service.send(Job::Annotated { book: id.into() });
    }
    fn push_book(&self, id: &str, name: &str) {
        let book = Book { id: id.into(), path: self.data.join(name), ..self.book.clone() };
        let local = Local { position: Position("/body/p[1]".into()), progress: 1, at: 1 };
        self.service.send(Job::Push { book, local, trigger: Trigger::Close, battery: None });
        self.service.wait_idle();
    }
    fn flush(&self, trigger: Trigger) {
        self.service.send(Job::Flush { trigger, battery: None });
        self.service.wait_idle();
    }
    fn clippings(&self) -> ClippingsState {
        ClippingsState::load(&ClippingsState::path(&self.data)).unwrap()
    }
    fn due(&self) -> Vec<String> {
        self.clippings().due.into_iter().collect()
    }
    /// The requests since the last call.
    fn new_requests(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.fake.requests))
    }
    fn fail(&self, error: Option<SyncError>) {
        *lock(&self.fake.highlights.error) = error;
    }
    /// Book b too, and both due.
    fn two_due(&self) {
        self.add("b", "b.epub");
        self.push_book("b", "b.epub");
        self.highlight("a", &["2"]);
        self.annotated("a");
        self.annotated("b");
        self.service.wait_idle();
        self.new_requests();
    }
    /// Runs `then` while the next batch is being sent.
    fn during_a_batch(&self, then: impl FnOnce() + Send + 'static) {
        let then = Mutex::new(Some(then));
        *lock(&self.fake.highlights.on_batch) = Some(Arc::new(move || {
            let then = lock(&then).take();
            if let Some(then) = then {
                then();
            }
        }));
    }
    fn unsupported(&self) -> bool {
        self.service.status().clippings_unsupported_for(&lock(&self.config))
    }
}

#[test]
fn a_change_marks_its_book_due_while_off_or_without_a_login() {
    let t = setup(None);
    t.annotated("a");
    t.service.wait_idle();
    assert_eq!(t.due(), ["a"]);
    lock(&t.config).on = true;
    lock(&t.config).key.clear();
    t.annotated("b");
    t.service.wait_idle();
    assert_eq!(t.due(), ["a", "b"]);
    assert!(t.fake.requests().is_empty());
}

#[test]
fn a_flush_a_wake_and_a_retry_send_highlights_alone() {
    let t = sending();
    let moments: [(&str, &dyn Fn()); 3] = [
        ("flush", &|| t.flush(Trigger::Close)),
        ("wake", &|| t.pull(Trigger::Wake)),
        ("retry", &|| {
            t.service.end_backoff();
            t.service.wait_idle();
        }),
    ];
    for (i, (moment, run)) in moments.into_iter().enumerate() {
        t.highlight("a", &[["2", "3", "4"][i]]);
        t.annotated("a");
        run();
        assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"], "{moment}");
        run();
        assert!(t.new_requests().is_empty() && t.due().is_empty(), "{moment}: sent once");
    }
    // Manual sending waits for Sync now.
    lock(&t.config).send = Direction::Manual;
    t.highlight("a", &["5"]);
    t.annotated("a");
    t.flush(Trigger::Close);
    t.pull(Trigger::Wake);
    assert!(t.new_requests().is_empty());
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"]);
}

/// A batch counts only when every item was accepted. One whose answer was
/// lost (or that a crash kept from being noted) may be on the server: it
/// goes again, and a highlight removed meanwhile is removed there.
#[test]
fn only_a_full_acceptance_counts_and_a_lost_answer_leaves_no_orphan() {
    let t = sending();
    t.highlight("a", &["1", "2"]);
    t.annotated("a");
    *lock(&t.fake.highlights.short) = true;
    t.flush(Trigger::Close);
    *lock(&t.fake.highlights.short) = false;
    assert_eq!(t.due(), ["a"]);
    t.fail(Some(SyncError::Network("timed out".into())));
    t.flush(Trigger::Close);
    t.fail(None);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -0", "CLIP a.epub +1 -0"]);
    t.highlight("a", &["1"]);
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +0 -1"]);
    let state = t.clippings();
    assert_eq!((state.sent["a"].digests.len(), state.removed["a"].len()), (1, 1));
    // A removal whose answer is lost counts as used: the highlight coming
    // back gets an id the server hasn't deleted.
    t.highlight("a", &[]);
    t.annotated("a");
    t.fail(Some(SyncError::Network("timed out".into())));
    t.flush(Trigger::Close);
    t.fail(None);
    t.highlight("a", &["1"]);
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +0 -1", "CLIP a.epub +1 -1"]);
}

#[test]
fn an_edit_during_its_books_send_keeps_it_due() {
    let t = sending();
    t.highlight("a", &["2"]);
    t.annotated("a");
    let (service, fake) = (t.service.clone(), t.fake.clone());
    *lock(&t.fake.highlights.on_batch) = Some(Arc::new(move || {
        let edited = vec![record("/body/DocFragment[1]/p[3]")];
        lock(&fake.highlights.records).insert("ann-a".into(), Some(edited));
        service.send(Job::Annotated { book: "a".into() });
    }));
    t.flush(Trigger::Close);
    *lock(&t.fake.highlights.on_batch) = None;
    // The mark was queued behind the flush.
    t.service.wait_idle();
    assert_eq!(t.due(), ["a"]);
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "CLIP a.epub +1 -1"]);
    assert!(t.due().is_empty());
}

#[test]
fn sync_now_answers_first_and_a_failed_send_changes_nothing_else() {
    let t = sending();
    let answered = Arc::new(Mutex::new(Vec::new()));
    let (service, seen) = (t.service.clone(), answered.clone());
    *lock(&t.fake.highlights.on_batch) =
        Some(Arc::new(move || lock(&seen).push(service.waiting(Asker::Settings).is_none())));
    let errors = [
        SyncError::Network("no route".into()),
        SyncError::TooManyRequests { retry_after: Some(600) },
        SyncError::Status(500),
        SyncError::Unauthorized,
        SyncError::Forbidden,
    ];
    for error in errors {
        t.fail(Some(error.clone()));
        t.highlight("a", &["2"]);
        t.annotated("a");
        assert_eq!(t.sync_now(), Ok(()), "{error:?}");
        assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"], "{error:?}");
        let status = t.service.status();
        assert_eq!((status.last.unwrap().1, status.stopped), (Ok(()), None), "{error:?}");
        assert!(!t.unsupported(), "{error:?}: no position went out to tell a 401 by");
        t.fail(None);
        // No back-off and no stop: a push goes out at once.
        t.push("/body/p[3]");
        assert!(t.new_requests().contains(&"PUT a.epub /body/p[3]".to_owned()), "{error:?}");
        t.highlight("a", &["1"]);
        t.annotated("a");
        t.flush(Trigger::Close);
        t.new_requests();
    }
    *lock(&t.fake.highlights.on_batch) = None;
    assert!(lock(&answered).iter().all(|&answered| answered));
}

#[test]
fn a_server_without_the_api_is_remembered_until_test_connection() {
    let t = sending();
    // (its answer, whether a position goes out in the same job)
    let rows = [
        (SyncError::Status(404), false),
        (SyncError::Status(405), false),
        (SyncError::Unreadable, true),
        (SyncError::Unauthorized, true),
    ];
    for (i, (error, push)) in rows.into_iter().enumerate() {
        t.highlight("a", &[&format!("{}", i + 2)]);
        t.annotated("a");
        t.fail(Some(error.clone()));
        if push {
            t.push("/body/p[5]")
        } else {
            t.flush(Trigger::Close)
        }
        assert!(t.unsupported() && t.clippings().unsupported, "{error:?}");
        assert_eq!(t.due(), ["a"], "{error:?}: kept");
        t.new_requests();
        t.flush(Trigger::Close);
        assert!(t.new_requests().is_empty(), "{error:?}: not tried again");
        t.fail(None);
        let check = t.service.ask(Asker::Settings, Ask::Check);
        t.service.wait_idle();
        assert_eq!(t.service.answer(check), Some(Ok(())));
        assert_eq!(t.new_requests(), ["check", "CLIP a.epub +1 -1"], "{error:?}");
        assert!(!t.unsupported() && t.due().is_empty(), "{error:?}");
    }
    // A Wi-Fi login page answers anything with its own 200: without a
    // position request that worked, it says nothing about the server.
    t.highlight("a", &["9"]);
    t.annotated("a");
    t.fail(Some(SyncError::Unreadable));
    t.flush(Trigger::Close);
    t.service.ask(Asker::Settings, Ask::Check);
    t.service.wait_idle();
    assert!(!t.unsupported() && t.due() == ["a"]);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "check", "CLIP a.epub +1 -1"]);
    // Saved, and shown for that account only.
    t.fail(Some(SyncError::Status(404)));
    t.flush(Trigger::Close);
    let again = Service::with(State::path(&t.data), t.hooks());
    again.wait_idle();
    assert!(again.status().clippings_unsupported_for(&lock(&t.config)));
    lock(&t.config).key = "changed".into();
    assert!(t.unsupported());
    lock(&t.config).address = "https://other.example".into();
    assert!(!t.unsupported());
}

impl Setup {
    fn hooks(&self) -> Hooks {
        super::hooks(
            &self.fake,
            &self.config,
            &self.stored,
            &self.opened,
            Box::new(|_, _, _| Ok(None)),
            &self.readest_base,
            &self.clock,
        )
    }
}

#[test]
fn a_refused_book_waits_for_a_change_or_sync_now() {
    // A 403, and Readest's 400 for an invalid batch, refuse the book the
    // same way.
    for (readest, error) in [(false, SyncError::Forbidden), (true, SyncError::Status(400))] {
        let t = if readest { sending_readest() } else { sending() };
        let refuse = |at: &str| {
            t.highlight("a", &[at]);
            t.annotated("a");
            t.fail(Some(error.clone()));
            t.flush(Trigger::Close);
            t.fail(None);
            t.flush(Trigger::Close);
            assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"], "not sent again on its own");
            assert!(t.due().is_empty());
        };
        refuse("2");
        t.annotated("a");
        t.flush(Trigger::Close);
        assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"]);
        refuse("3");
        assert_eq!(t.sync_now(), Ok(()));
        assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"]);
        assert!(t.clippings().refused.is_empty());
    }
    // Another preset's 400 is not a refused batch: the book stays due and
    // goes again on its own.
    let t = sending();
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.fail(Some(SyncError::Status(400)));
    t.flush(Trigger::Close);
    t.fail(None);
    assert_eq!(t.due(), ["a"]);
    assert!(t.clippings().refused.is_empty());
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "CLIP a.epub +1 -1"]);
    assert!(t.due().is_empty());
}

/// Readest gets the chapter's code-point offsets with a new highlight; the
/// file then gone, the same highlight isn't sent again because the digest
/// doesn't include those offsets.
#[test]
fn a_readest_send_carries_offsets_and_a_missing_file_does_not_resend_it() -> anyhow::Result<()> {
    let t = sending_readest();
    let opf = r#"<package><manifest><item id="ch" href="ch.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="ch"/></spine></package>"#;
    let chapter = r#"<html><body><p>Intro</p><p>A quote</p></body></html>"#;
    crate::library::epub::tests::fixture(&t.data.join("a.epub"), opf, &[("OPS/ch.xhtml", chapter.as_bytes())])?;
    lock(&t.fake.highlights.records)
        .insert("ann-a".into(), Some(vec![record("/body/DocFragment[1]/body/p[2]/text().0")]));
    t.annotated("a");
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"]);
    let sent = lock(&t.fake.highlights.sent).last().cloned().expect("a batch was sent");
    let item = sent.iter().find(|item| matches!(item, Item::Upsert { .. })).expect("an upsert");
    let json = serde_json::to_value(item)?;
    assert_eq!(
        (json["start_offset"].clone(), json["end_offset"].clone()),
        (serde_json::json!(5), serde_json::json!(12))
    );
    std::fs::remove_file(t.data.join("a.epub"))?;
    t.annotated("a");
    t.flush(Trigger::Close);
    assert!(t.new_requests().is_empty(), "the missing file isn't a changed highlight");
    assert!(t.due().is_empty());
    Ok(())
}

#[test]
fn only_pushed_syncable_library_books_are_sent() {
    let t = sending();
    t.add("unpushed", "unpushed.epub");
    t.add("text", "text.txt");
    t.add("gone", "gone.epub");
    t.push_book("text", "text.txt");
    t.push_book("gone", "gone.epub");
    lock(&t.fake.highlights.library).remove("gone");
    t.new_requests();
    t.highlight("a", &["2"]);
    for id in ["a", "gone", "text", "unpushed"] {
        t.annotated(id);
    }
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"]);
    assert_eq!(t.due(), ["unpushed"], "the first push sends it");
    t.push_book("unpushed", "unpushed.epub");
    assert_eq!(t.new_requests().last().unwrap(), "CLIP unpushed.epub +1 -0");
}

/// A detached or hidden folder, or a deleted file: the saved key and records
/// are enough. The backfill takes only books that are there.
#[test]
fn an_unavailable_book_is_still_sent_but_not_backfilled() {
    let t = sending();
    t.add("b", "b.epub");
    t.push_book("b", "b.epub");
    lock(&t.fake.highlights.library).get_mut("a").unwrap().available = false;
    std::fs::remove_file(t.data.join("a.epub")).unwrap();
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests().last().unwrap(), "CLIP a.epub +1 -1");
    t.highlight("a", &["3"]);
    t.service.send(Job::HighlightsOn);
    t.push_book("b", "b.epub");
    assert_eq!(t.new_requests().last().unwrap(), "CLIP b.epub +1 -0");
    assert!(t.due().is_empty());
}

/// A server error may be one book's: it mustn't stop the same job at the
/// same book every time.
#[test]
fn a_book_that_fails_lets_the_others_go_first() {
    let t = sending();
    t.add("b", "b.epub");
    t.push_book("b", "b.epub");
    t.new_requests();
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.annotated("b");
    t.fail(Some(SyncError::Status(500)));
    t.flush(Trigger::Close);
    t.fail(None);
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "CLIP b.epub +1 -0", "CLIP a.epub +1 -1"]);
}

/// Exit waits briefly: a long send stops so the marks behind it are saved.
#[test]
fn quitting_stops_a_long_send_and_saves_the_marks_behind_it() {
    let t = sending();
    t.add("b", "b.epub");
    t.push_book("b", "b.epub");
    t.new_requests();
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.annotated("b");
    let service = t.service.clone();
    *lock(&t.fake.highlights.on_batch) = Some(Arc::new(move || {
        service.send(Job::Annotated { book: "late".into() });
        service.quit(Duration::ZERO);
    }));
    assert_eq!(t.sync_now(), Ok(()));
    t.service.wait_idle();
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1"]);
    assert_eq!(t.due(), ["b", "late"]);
    *lock(&t.fake.highlights.on_batch) = None;
}

#[test]
fn a_book_that_cant_be_read_twice_is_dropped_until_it_changes() {
    let t = sending();
    lock(&t.fake.highlights.records).insert("ann-a".into(), None);
    t.annotated("a");
    t.flush(Trigger::Close);
    assert_eq!(t.due(), ["a"]);
    t.flush(Trigger::Close);
    assert!(t.due().is_empty() && t.new_requests().is_empty());
}

#[test]
fn a_job_sends_a_few_books_and_sync_now_the_rest() {
    let t = sending();
    let ids: Vec<String> = (0..BOOKS_PER_JOB * 2 + 2).map(|i| format!("b{i:02}")).collect();
    for id in &ids {
        t.add(id, &format!("{id}.epub"));
        t.push_book(id, &format!("{id}.epub"));
    }
    t.new_requests();
    for id in &ids {
        t.annotated(id);
    }
    let last = Book { id: "b11".into(), path: t.data.join("b11.epub"), ..t.book.clone() };
    t.service.set_open(last, 1);
    t.flush(Trigger::Close);
    let sent = t.new_requests();
    assert_eq!((sent.len(), sent[0].as_str()), (BOOKS_PER_JOB, "CLIP b11.epub +1 -0"), "the open book first");
    t.service.closed(1);
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.new_requests().len(), ids.len() - BOOKS_PER_JOB);
}

/// A renamed file under File name matching is a new document on the server:
/// its highlights go there too, though none changed.
#[test]
fn a_books_new_key_gets_its_highlights() {
    let mut t = sending();
    lock(&t.config).matching = Matching::Filename;
    t.push("/body/p[3]");
    assert_eq!(t.new_requests().last().unwrap(), "CLIP name:a.epub +1 -0");
    let renamed = t.data.join("renamed.epub");
    std::fs::rename(&t.book.path, &renamed).unwrap();
    lock(&t.fake.highlights.library).get_mut("a").unwrap().path = renamed.clone();
    t.book.path = renamed;
    t.push("/body/p[4]");
    assert_eq!(t.new_requests().last().unwrap(), "CLIP name:renamed.epub +1 -0");
    assert!(t.due().is_empty());
}

/// A book too large for one job stays due and goes on where it stopped.
#[test]
fn a_job_sends_a_limited_number_of_batches_and_the_next_goes_on() {
    let t = sending();
    let at: Vec<String> = (1..=BATCHES_PER_JOB * 50 + 11).map(|i| i.to_string()).collect();
    t.highlight("a", &at.iter().map(String::as_str).collect::<Vec<_>>());
    t.annotated("a");
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), vec!["CLIP a.epub +50 -0"; BATCHES_PER_JOB]);
    assert_eq!(t.due(), ["a"]);
    t.flush(Trigger::Close);
    assert_eq!(t.new_requests(), ["CLIP a.epub +10 -0"]);
    assert!(t.due().is_empty());
}

/// Jobs that come during *Sync now*'s highlights run after the request under
/// way, then the rest goes on, over the same Wi-Fi hold.
#[test]
fn sync_now_makes_way_for_other_jobs_and_goes_on() {
    use crate::platform::wifi::{Radio, tests::FakeRadio};
    let (radio, keeper) = FakeRadio::auto_keeper();
    let (wifi, held) = (keeper.clone(), Arc::new(Mutex::new(Vec::new())));
    let during = held.clone();
    let t = sending_over(Box::new(move |trigger, battery, rule| {
        if trigger == Trigger::Joined {
            lock(&during).push(wifi.held());
        }
        reach(&wifi, &|| radio.link(), Duration::from_secs(5), trigger, battery, rule)
    }));
    t.two_due();
    t.add("late", "late.epub");
    lock(&t.config).check = Direction::Automatic;
    let (service, book) = (t.service.clone(), t.book.clone());
    t.during_a_batch(move || {
        service.send(Job::Annotated { book: "late".into() });
        service.send(Job::Pull { book, generation: 1, trigger: Trigger::Joined, battery: None });
    });
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "GET a.epub", "CLIP b.epub +1 -0"]);
    assert_eq!(t.due(), ["late"]);
    assert_eq!((&lock(&held)[..], keeper.held()), (&[true][..], false), "held for the rest, let go at the end");
    // A book that can't be sent gets one try, however often others cut in.
    t.highlight("a", &["3"]);
    t.highlight("b", &["3"]);
    t.annotated("a");
    t.annotated("b");
    *lock(&t.fake.highlights.short) = true;
    let service = t.service.clone();
    *lock(&t.fake.highlights.on_batch) = Some(Arc::new(move || {
        service.send(Job::Annotated { book: "late".into() });
    }));
    assert_eq!(t.sync_now(), Ok(()));
    *lock(&t.fake.highlights.on_batch) = None;
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "CLIP b.epub +1 -1"]);
    assert!(!keeper.held());
}

/// Thousands of highlights take minutes: a Readest sign-in polls meanwhile,
/// or its approval waits and its code can run out.
#[test]
fn sync_now_makes_way_for_a_readest_sign_in_poll() {
    use crate::net::tests::{Reply as NetReply, Server as NetServer};
    let t = sending();
    let fake = t.fake.clone();
    let server = NetServer::answering(move |r| {
        let (status, body) = if r.path == "/device/code" {
            (200, r#"{"device_code":"d","user_code":"ABCD-EFGH","expires_in":600,"interval":5}"#)
        } else {
            lock(&fake.requests).push("POLL".into());
            (400, r#"{"error":"authorization_pending"}"#)
        };
        NetReply::Answer(status, String::new(), body.into())
    });
    *lock(&t.readest_base) = server.base.clone();
    let start = Instant::now();
    *lock(&t.clock) = Some(start);
    t.two_due();
    t.service.sign_in();
    let clock = t.clock.clone();
    t.during_a_batch(move || *lock(&clock) = Some(start + Duration::from_secs(5)));
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "POLL", "CLIP b.epub +1 -0"]);
}

/// What ends *Sync now*'s highlights early: the rest stays due and Wi-Fi is
/// let go.
#[test]
fn sleep_a_settings_change_or_a_failure_ends_sync_nows_highlights() {
    use crate::platform::wifi::{Radio, tests::FakeRadio};
    type Event = fn(&Service, &Mutex<Config>, &Fake, &Book);
    fn failing(service: &Service, fake: &Fake, book: &Book, error: SyncError) {
        *lock(&fake.error) = Some(error);
        service.send(Job::Pull { book: book.clone(), generation: 1, trigger: Trigger::Joined, battery: None });
    }
    // (what happens during the first batch, the requests after it)
    let rows: [(&str, Event, &[&str]); 7] = [
        ("sleep", |service, _, _, _| service.sleeping(), &[]),
        ("the switch", |_, config, _, _| lock(config).set_send_highlights(false), &[]),
        ("Off", |_, config, _, _| lock(config).on = false, &[]),
        ("the login", |_, config, _, _| lock(config).username = "other".into(), &[]),
        (
            "a back-off",
            |service, _, fake, book| failing(service, fake, book, SyncError::Network("no route".into())),
            &["GET a.epub"],
        ),
        ("a 401", |service, _, fake, book| failing(service, fake, book, SyncError::Unauthorized), &["GET a.epub"]),
        // It sends what the first one left, once.
        (
            "another Sync now",
            |service, _, _, _| {
                service.ask(Asker::Drawer, Ask::SyncNow);
            },
            &["CLIP b.epub +1 -0"],
        ),
    ];
    for (what, event, after) in rows {
        let (radio, keeper) = FakeRadio::auto_keeper();
        let wifi = keeper.clone();
        let t = sending_over(Box::new(move |trigger, battery, rule| {
            reach(&wifi, &|| radio.link(), Duration::from_secs(5), trigger, battery, rule)
        }));
        t.two_due();
        lock(&t.config).check = Direction::Automatic;
        let (service, config, fake, book) = (t.service.clone(), t.config.clone(), t.fake.clone(), t.book.clone());
        t.during_a_batch(move || event(&service, &config, &fake, &book));
        assert_eq!(t.sync_now(), Ok(()), "{what}");
        assert_eq!(t.new_requests(), [&["CLIP a.epub +1 -1"], after].concat(), "{what}");
        let left: &[&str] = if what == "another Sync now" { &[] } else { &["b"] };
        assert_eq!(t.due(), left, "{what}");
        assert!(!keeper.held(), "{what}");
    }
}

#[test]
fn the_backfill_runs_once_per_login_and_switch_on_but_not_at_sleep() {
    let t = setup(Some(Direction::Automatic));
    lock(&t.config).check = Direction::Manual;
    t.add("a", "a.epub");
    t.add("text", "text.txt");
    let plain = LibraryBook { path: t.file("plain.epub"), annotation_id: "none".into(), available: true };
    lock(&t.fake.highlights.library).insert("plain".into(), plain);
    t.push("/body/p[1]");
    assert!(!t.clippings().backfilled, "the switch is off");
    lock(&t.config).set_send_highlights(true);
    let clips = || t.new_requests().into_iter().filter(|r| r.starts_with("CLIP")).collect::<Vec<_>>();
    t.push_for("/body/p[2]", Trigger::Sleep);
    assert!(clips().is_empty() && !t.clippings().backfilled, "not at sleep");
    t.push("/body/p[3]");
    assert_eq!(clips(), ["CLIP a.epub +1 -0"]);
    t.highlight("a", &["2"]);
    t.push("/body/p[4]");
    assert!(clips().is_empty(), "once");

    // Off and on again: what changed meanwhile goes.
    t.service.send(Job::HighlightsOn);
    t.push("/body/p[5]");
    assert_eq!(clips(), ["CLIP a.epub +1 -1"]);

    // Another password is the same account: nothing is forgotten.
    lock(&t.config).key = "changed".into();
    t.highlight("a", &["2", "3"]);
    t.annotated("a");
    t.push("/body/p[5]");
    assert_eq!(clips(), ["CLIP a.epub +1 -0"]);
    assert_eq!(t.clippings().removed["a"].len(), 1);
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.push("/body/p[5]");
    assert_eq!(clips(), ["CLIP a.epub +0 -1"]);

    // Another account starts over, and keeps what is due.
    t.annotated("later");
    t.service.wait_idle();
    lock(&t.config).username = "other".into();
    t.flush(Trigger::Close);
    assert_eq!(t.due(), ["later"]);
    assert!(clips().is_empty(), "that server doesn't have the book yet");
    t.push("/body/p[6]");
    assert_eq!(clips(), ["CLIP a.epub +1 -0"]);
}

/// The tap can wait behind a send: a sleep meanwhile ends its highlights
/// before they start, so they don't hold Wi-Fi through it.
#[test]
fn a_sync_now_asked_before_a_sleep_sends_no_highlights_after_it() {
    let t = sending();
    t.add("b", "b.epub");
    t.push_book("b", "b.epub");
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.service.wait_idle();
    t.new_requests();
    let service = t.service.clone();
    let asked = Mutex::new(false);
    *lock(&t.fake.highlights.on_batch) = Some(Arc::new(move || {
        if !std::mem::replace(&mut *lock(&asked), true) {
            service.send(Job::Annotated { book: "b".into() });
            service.ask(Asker::Drawer, Ask::SyncNow);
            service.sleeping();
        }
    }));
    t.flush(Trigger::Close);
    t.service.wait_idle();
    *lock(&t.fake.highlights.on_batch) = None;
    assert!(!t.new_requests().iter().any(|r| r.starts_with("CLIP b")));
    assert_eq!(t.due(), ["b"]);
}

/// Sleep's bound covers loading too, checked before each book and request.
#[test]
fn sleep_stops_at_its_deadline() {
    let t = sending();
    t.add("b", "b.epub");
    t.push_book("b", "b.epub");
    t.highlight("a", &["2"]);
    t.annotated("a");
    t.annotated("b");
    t.service.wait_idle();
    t.new_requests();
    *lock(&t.fake.highlights.reads) = 0;
    let config = lock(&t.config).clone();
    let mut worker = Worker::new(State::path(&t.data), t.hooks(), Arc::default(), mpsc::channel().1);
    *lock(&t.fake.highlights.slow) = Duration::from_millis(200);
    worker.deadline = Some(Instant::now() + Duration::from_millis(100));
    worker.send_highlights(&config, None);
    assert_eq!((*lock(&t.fake.highlights.reads), t.new_requests().len()), (1, 0), "b isn't even read");
    assert_eq!(t.due(), ["a", "b"]);

    *lock(&t.fake.highlights.slow) = Duration::ZERO;
    t.flush(Trigger::Sleep);
    assert_eq!(t.new_requests(), ["CLIP a.epub +1 -1", "CLIP b.epub +1 -0"]);
    let bound = *lock(&t.fake.bounds).last().unwrap();
    assert!(bound.is_some_and(|b| b <= SLEEP_SEND), "a flush at sleep is bounded: {bound:?}");
}

/// A file that can't be read is never saved over; marks and a switch-on
/// made meanwhile join it once it reads.
#[test]
fn an_unreadable_file_keeps_new_marks_until_it_reads() {
    let t = sending();
    t.annotated("old");
    t.service.wait_idle();
    let (path, saved) = (ClippingsState::path(&t.data), t.data.join("saved"));
    std::fs::rename(&path, &saved).unwrap();
    std::fs::create_dir(&path).unwrap();
    let service = Service::with(State::path(&t.data), t.hooks());
    t.highlight("a", &["2"]);
    service.send(Job::Annotated { book: "a".into() });
    service.send(Job::HighlightsOn);
    service.send(Job::Flush { trigger: Trigger::Close, battery: None });
    service.wait_idle();
    assert!(path.is_dir() && t.new_requests().is_empty());
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&saved, &path).unwrap();
    service.send(Job::Queue {
        book: t.book.clone(),
        local: Local { position: Position("/p".into()), progress: 1, at: 1 },
    });
    service.wait_idle();
    let state = t.clippings();
    assert_eq!(state.due.into_iter().collect::<Vec<_>>(), ["a", "old"]);
    assert!(!state.backfilled && !state.sent.is_empty());
}
