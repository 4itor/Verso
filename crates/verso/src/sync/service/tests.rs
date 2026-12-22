use super::*;
use crate::document::Position;
use crate::sync::{Direction, Matching, Preset};
use std::path::Path;

mod clippings;
mod sign_in;

/// A server in memory: one record per key, and every request it saw.
#[derive(Default)]
pub(crate) struct Fake {
    records: Mutex<std::collections::HashMap<String, Remote>>,
    requests: Mutex<Vec<String>>,
    /// Answers every request while set.
    error: Mutex<Option<SyncError>>,
    /// Per-key error returned by `GET` (checked after `error`).
    pull_errors: Mutex<std::collections::HashMap<String, SyncError>>,
    /// Per-key error returned by `PUT` (checked after `error`).
    push_errors: Mutex<std::collections::HashMap<String, SyncError>>,
    clock: Mutex<u64>,
    /// The request timeout each server was built with.
    bounds: Mutex<Vec<Option<Duration>>>,
    /// The book details each `PUT` carried.
    details: Mutex<Vec<Option<Details>>>,
    /// A record a `PUT` with details links its key to, kept over ours (as
    /// CrossPoint Sync keeps a copy read further).
    linked: Mutex<Option<Remote>>,
    /// Answers a `PUT` with a timestamp and keeps nothing (another
    /// account's or server's record, as far as the reader can tell).
    forget: Mutex<bool>,
    /// Gives no times, as Komga: neither in a record nor for a `PUT`.
    undated: Mutex<bool>,
    highlights: clippings::FakeClippings,
}
impl Fake {
    pub(crate) fn requests(&self) -> Vec<String> {
        lock(&self.requests).clone()
    }
    fn answer(&self, what: String) -> Result<(), SyncError> {
        lock(&self.requests).push(what);
        lock(&self.error).clone().map_or(Ok(()), Err)
    }
}
/// The fake, this device's id, the matching and the preset: file name keys
/// get `name:`; Readest keeps its own records read as `readest`/`Readest`.
struct Handle(Arc<Fake>, String, Matching, Preset);
impl Server for Handle {
    fn book_key(&self, path: &Path) -> std::io::Result<Key> {
        let name = path.file_name().unwrap().to_string_lossy();
        Ok(Key(match self.2 {
            Matching::Contents => name.into_owned(),
            Matching::Filename => format!("name:{name}"),
        }))
    }
    fn pull(&self, key: &Key) -> Result<Option<Remote>, SyncError> {
        self.0.answer(format!("GET {}", key.0))?;
        if let Some(err) = lock(&self.0.pull_errors).get(&key.0).cloned() {
            return Err(err);
        }
        Ok(lock(&self.0.records).get(&key.0).cloned().map(|mut remote| {
            if self.3 == Preset::Readest {
                remote.device = "Readest".into();
                remote.device_id = "readest".into();
            }
            if *lock(&self.0.undated) {
                (remote.timestamp, remote.undated) = (0, true);
            }
            remote
        }))
    }
    fn push(&self, key: &Key, local: &Local, details: Option<&Details>) -> Result<Option<u64>, SyncError> {
        self.0.answer(format!("PUT {} {}", key.0, local.position.0))?;
        lock(&self.0.details).push(details.cloned());
        if let Some(err) = lock(&self.0.push_errors).get(&key.0).cloned() {
            return Err(err);
        }
        let timestamp = {
            let mut clock = lock(&self.0.clock);
            *clock += 1000;
            *clock
        };
        if *lock(&self.0.forget) {
            return Ok(Some(timestamp));
        }
        let readest = self.3 == Preset::Readest;
        if readest && lock(&self.0.records).get(&key.0).is_some_and(|r| r.timestamp >= timestamp) {
            return Ok(Some(timestamp));
        }
        let remote = Remote {
            position: Some(local.position.clone()),
            percent: Some(f64::from(local.progress) / 10_000.0),
            device: if readest { "Readest" } else { "Verso" }.into(),
            device_id: if readest { "readest".into() } else { self.1.clone() },
            timestamp,
            ..Default::default()
        };
        let linked = lock(&self.0.linked).clone().filter(|_| details.is_some() || readest);
        lock(&self.0.records).insert(key.0.clone(), linked.unwrap_or(remote));
        Ok((!*lock(&self.0.undated)).then_some(timestamp))
    }
    fn check(&self) -> Result<(), SyncError> {
        self.0.answer("check".into())
    }
    fn send_clippings(&self, key: &Key, items: &[crate::sync::clippings::Item]) -> Result<usize, SyncError> {
        self.0.take_clippings(key, items)
    }
}

pub(crate) struct Setup {
    _dir: tempfile::TempDir,
    pub data: PathBuf,
    pub book: Book,
    pub fake: Arc<Fake>,
    pub config: Arc<Mutex<Config>>,
    /// What `books/<id>.json` has seen, as the `seen` hook answers.
    pub stored: Arc<Mutex<Option<Seen>>>,
    /// What `opened_books` returns during backfill.
    pub opened: Arc<Mutex<Option<Vec<OpenedBook>>>>,
    /// The Readest API root the hooks use.
    pub readest_base: Arc<Mutex<String>>,
    /// A fake clock for sign-in deadlines, when set.
    pub clock: Arc<Mutex<Option<Instant>>>,
    pub service: Arc<Service>,
}

/// A service with sync On and both directions `direction` (Off for
/// `None`), the device id KINDLE and one book, a.epub,
/// whose requests may always go out.
fn setup(direction: Option<Direction>) -> Setup {
    setup_with(direction, Box::new(|_, _, _| Ok(None)))
}

/// The same, with Wi-Fi's rules in `reach`.
pub(crate) fn setup_with(direction: Option<Direction>, reach: Box<Reach>) -> Setup {
    setup_then(direction, reach, |_| ())
}

/// `setup_with`, running `before` on the data folder before the service starts.
fn setup_then(direction: Option<Direction>, reach: Box<Reach>, before: impl FnOnce(&Path)) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().to_path_buf();
    let mut state = State::load(&State::path(&data)).unwrap();
    state.device_id = "KINDLE".into();
    state.save(&State::path(&data)).unwrap();
    let path = data.join("a.epub");
    std::fs::write(&path, b"a book").unwrap();
    let book = Book { id: "a".into(), path, seen: None, details: Details::default() };
    let fake = Arc::new(Fake::default());
    let config = Arc::new(Mutex::new(Config {
        on: direction.is_some(),
        check: direction.unwrap_or_default(),
        send: direction.unwrap_or_default(),
        preset: Preset::Other,
        address: "https://sync.example".into(),
        username: "reader".into(),
        key: "5f4d".into(),
        ..Config::default()
    }));
    let stored = Arc::new(Mutex::new(None));
    let opened = Arc::new(Mutex::new(None));
    let readest_base = Arc::new(Mutex::new(crate::sync::kosync::READEST_SERVER.to_owned()));
    let clock = Arc::new(Mutex::new(None));
    before(&data);
    let hooks = hooks(&fake, &config, &stored, &opened, reach, &readest_base, &clock);
    let service = Arc::new(Service::with(State::path(&data), hooks));
    Setup { _dir: dir, data, book, fake, config, stored, opened, readest_base, clock, service }
}

/// The service's view of the test's world.
pub(super) fn hooks(
    fake: &Arc<Fake>,
    config: &Arc<Mutex<Config>>,
    stored: &Arc<Mutex<Option<Seen>>>,
    opened: &Arc<Mutex<Option<Vec<OpenedBook>>>>,
    reach: Box<Reach>,
    readest_base: &Arc<Mutex<String>>,
    clock: &Arc<Mutex<Option<Instant>>>,
) -> Hooks {
    let (server, settings, saved, read, library) =
        (fake.clone(), config.clone(), config.clone(), stored.clone(), opened.clone());
    let paths = opened.clone();
    let readest = readest_base.clone();
    let clock = clock.clone();
    Hooks {
        config: Box::new(move || lock(&settings).clone()),
        server: Box::new(move |config, device_id, bound| {
            lock(&server.bounds).push(bound);
            Box::new(Handle(server.clone(), device_id.into(), config.matching, config.preset))
        }),
        reach,
        seen: Box::new(move |_| lock(&read).clone()),
        opened_books: Box::new(move || lock(&library).clone()),
        book_paths: Box::new(move || {
            let books = lock(&paths).clone().unwrap_or_default();
            books.into_iter().map(|b| (b.id, b.path)).collect()
        }),
        save_readest: Box::new(move |login| {
            lock(&saved).readest = login;
            true
        }),
        readest_base: Box::new(move || lock(&readest).clone()),
        clock: Box::new(move || lock(&clock).unwrap_or_else(Instant::now)),
        highlights: clippings::hooks(fake),
    }
}
impl Setup {
    /// Switches the setup to Readest, signed in with its own login.
    fn use_readest(&self) {
        let mut config = lock(&self.config);
        config.preset = Preset::Readest;
        config.readest = crate::sync::ReadestLogin {
            username: "reader@example.com".into(),
            key: "readest-key".into(),
            key_id: "00000000-0000-0000-0000-000000000000".into(),
        };
    }

    fn push(&self, position: &str) {
        self.push_for(position, Trigger::Close);
    }
    pub(crate) fn push_for(&self, position: &str, trigger: Trigger) {
        let local = Local { position: Position(position.into()), progress: 5000, at: 1 };
        self.service.send(Job::Push { book: self.book.clone(), local, trigger, battery: None });
        self.service.wait_idle();
    }
    fn pull(&self, trigger: Trigger) {
        self.service.send(Job::Pull { book: self.book.clone(), generation: 1, trigger, battery: None });
        self.service.wait_idle();
    }
    pub(crate) fn state(&self) -> State {
        State::load(&State::path(&self.data)).unwrap()
    }
    pub(crate) fn record(&self, device_id: &str, timestamp: u64) {
        self.record_for("a.epub", device_id, timestamp);
    }
    fn record_for(&self, key: &str, device_id: &str, timestamp: u64) {
        let remote = Remote {
            position: Some(Position("/body/p[9]".into())),
            percent: Some(0.9),
            device: "Phone".into(),
            device_id: device_id.into(),
            timestamp,
            ..Default::default()
        };
        lock(&self.fake.records).insert(key.into(), remote);
    }
    fn file(&self, name: &str) -> PathBuf {
        let path = self.data.join(name);
        std::fs::write(&path, format!("book {name}")).unwrap();
        path
    }
    fn sync_now(&self) -> Result<(), SyncError> {
        let id = self.service.ask(Asker::Settings, Ask::SyncNow);
        self.service.wait_idle();
        self.service.answer(id).expect("answered")
    }
}

#[test]
fn a_newer_remote_from_another_device_blocks_the_push() {
    let t = setup(Some(Direction::Automatic));
    t.record("PHONE", 500);
    t.push("/body/p[1]");
    assert_eq!(t.fake.requests(), ["GET a.epub"], "read, and not overwritten");
    assert!(t.state().pending.is_empty(), "dropped from pending: the next open offers the phone's position");
}

#[test]
fn sync_now_reports_the_open_books_conflict_even_when_another_book_sends() {
    let t = setup(Some(Direction::Manual));
    t.service.set_open(t.book.clone(), 1);
    t.record("PHONE", 500);
    t.push("/body/p[1]");
    *lock(&t.opened) = Some(vec![opened("b", t.file("b.epub"), "/other", 20)]);
    assert_eq!(t.sync_now(), Err(SyncError::Conflict));
    assert!(t.state().pushed.contains_key("b"));
    assert_eq!(t.service.status().last.unwrap().1, Err(SyncError::Conflict));
}

/// A push carries the book's details only with Send book details on, and
/// they leave the state file with the sent position.
#[test]
fn book_details_go_with_a_push_only_when_switched_on() {
    let mut t = setup(Some(Direction::Automatic));
    t.book.details = Details { title: "Dune".into(), ..Details::default() };
    t.push("/body/p[1]");
    lock(&t.config).preset = Preset::CrossPoint;
    t.push("/body/p[2]");
    assert_eq!(*lock(&t.fake.details), [None, Some(t.book.details.clone())]);
    assert!(t.state().details.is_empty(), "dropped once sent");
    assert_eq!(
        t.fake.requests(),
        ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub", "GET a.epub", "PUT a.epub /body/p[2]"]
    );
}

/// A push with details to a key without a record reads it back: a server
/// that linked the key to a copy read further on another device and kept
/// that copy's record has the record remembered as a refusal, not our
/// timestamp as pushed, so the next open still offers it.
#[test]
fn a_push_linked_to_a_copy_read_further_keeps_offering_it() {
    let mut t = setup(Some(Direction::Automatic));
    t.book.details = Details { filename: "a.epub".into(), ..Details::default() };
    lock(&t.config).set_send_details(true);
    let phone = Remote {
        position: Some(Position("/body/p[9]".into())),
        device_id: "PHONE".into(),
        timestamp: 500,
        ..Default::default()
    };
    *lock(&t.fake.linked) = Some(phone);
    t.push("/body/p[1]");
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    let state = t.state();
    let refused = state.refused.get("a").map(|r| (r.device_id.as_str(), r.timestamp));
    assert_eq!((state.pushed.get("a"), refused), (None, Some(("PHONE", 500))));
    assert!(state.pending.is_empty());
}

/// A state file that can't be read is read again before each job; until
/// it reads, nothing is sent under a new device id or saved over it.
#[test]
fn an_unreadable_state_file_is_read_again_and_never_saved_over() {
    let unreadable = |data: &Path| {
        let path = State::path(data);
        std::fs::rename(&path, data.join("saved")).unwrap();
        std::fs::create_dir(&path).unwrap();
    };
    let t = setup_then(Some(Direction::Automatic), Box::new(|_, _, _| Ok(None)), unreadable);
    t.push("/body/p[1]");
    assert_eq!(t.sync_now(), Err(SyncError::Storage));
    assert!(t.fake.requests().is_empty());
    let path = State::path(&t.data);
    assert!(path.is_dir(), "not saved over");
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(t.data.join("saved"), &path).unwrap();
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[2]", "GET a.epub"]);
    assert_eq!(lock(&t.fake.records)["a.epub"].device_id, "KINDLE", "the saved device id");
}

#[test]
fn our_own_record_is_overwritten_and_a_pull_carries_the_generation() {
    let t = setup(Some(Direction::Automatic));
    t.record("KINDLE", 500);
    t.push("/body/p[1]");
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]"]);
    let state = t.state();
    assert!(state.pending.is_empty());
    assert_eq!(state.pushed.get("a"), Some(&1000), "the server's timestamp is kept");
    t.service.send(Job::Pull { book: t.book.clone(), generation: 7, trigger: Trigger::Open, battery: None });
    t.service.wait_idle();
    let [Reply::Pulled { generation: 7, id, remote: Some(remote), pushed: 1000, .. }] = &t.service.take_replies()[..]
    else {
        panic!("one pull reply for generation 7");
    };
    assert_eq!((id.as_str(), remote.device_id.as_str()), ("a", "KINDLE"));
}

/// Komga gives no times: our own record never stops a send, another
/// device's stops it and is offered until dealt with, and after our next
/// send that device is offered again, even back at the same place.
#[test]
fn a_server_without_times_still_orders_records() {
    let mut t = setup(Some(Direction::Automatic));
    *lock(&t.fake.undated) = true;
    let offered = |t: &Setup| {
        t.service.take_replies();
        t.pull(Trigger::Open);
        let [Reply::Pulled { remote: Some(remote), pushed, ours, .. }] = &t.service.take_replies()[..] else {
            panic!("one record");
        };
        fresh(remote, ours, t.book.seen.as_ref(), *pushed).then(|| remote.clone())
    };
    t.push("/body/p[1]");
    t.push("/body/p[2]");
    assert_eq!(lock(&t.fake.records)["a.epub"].position, Some(Position("/body/p[2]".into())));
    assert!(t.state().pending.is_empty() && offered(&t).is_none(), "ours");

    for round in 0..2 {
        t.record("PHONE", 0);
        t.push("/body/p[3]");
        assert_eq!(lock(&t.fake.records)["a.epub"].device_id, "PHONE", "not overwritten, round {round}");
        let phone = offered(&t).expect("offered");
        assert_eq!(t.state().refused.get("a"), Some(&phone), "the same record is still remembered");
        t.book.seen = Some(Seen::of(&phone));
        assert!(offered(&t).is_none(), "dealt with, round {round}");
        t.push("/body/p[4]");
        assert_eq!(lock(&t.fake.records)["a.epub"].device_id, "KINDLE", "sent over it, round {round}");
    }

    // Two moves of the phone without a send between.
    t.record("PHONE", 0);
    t.book.seen = offered(&t).as_ref().map(Seen::of);
    lock(&t.fake.records).get_mut("a.epub").unwrap().position = Some(Position("/body/p[1]".into()));
    assert!(offered(&t).is_some(), "moved back");
}

/// Each direction works on its own: checking asks at open and wake, sending
/// goes at close and wake, and Manual waits for *Sync now*.
#[test]
fn each_direction_works_by_itself_and_manual_waits_for_sync_now() {
    use Direction::{Automatic as A, Manual as M};
    let (get, put1, put2) = ("GET a.epub", "PUT a.epub /body/p[1]", "PUT a.epub /body/p[2]");
    // The requests each moment makes: open, close, and the wake after a
    // sleep with Wi-Fi off.
    let rows = [
        (A, A, &[get][..], &[get, put1, get][..], &[get, get, put2][..]),
        (A, M, &[get], &[], &[get]),
        (M, A, &[], &[get, put1, get], &[get, put2]),
        (M, M, &[], &[], &[]),
    ];
    for (check, send, open, close, wake) in rows {
        let offline_sleep: Box<Reach> =
            Box::new(|trigger, _, _| if trigger == Trigger::Sleep { Err(Offline) } else { Ok(None) });
        let t = setup_with(Some(A), offline_sleep);
        let mut config = lock(&t.config);
        (config.check, config.send) = (check, send);
        drop(config);
        let mut seen = 0;
        let mut step = |what: &str, expected: &[&str]| {
            let requests = t.fake.requests();
            assert_eq!(requests[seen..], *expected, "{check:?} checking, {send:?} sending: {what}");
            seen = requests.len();
        };
        t.pull(Trigger::Open);
        step("open", open);
        t.push("/body/p[1]");
        step("close", close);
        t.push_for("/body/p[2]", Trigger::Sleep);
        t.pull(Trigger::Wake);
        step("wake", wake);
        let pulled = t.service.take_replies().len();
        assert_eq!(pulled, if check == A { 2 } else { 0 }, "{check:?} checking: replies");
        let id = t.service.ask(Asker::Drawer, Ask::SyncNow);
        t.service.wait_idle();
        assert_eq!(t.service.answer(id), Some(Ok(())));
        assert!(t.state().pending.is_empty(), "{check:?} checking, {send:?} sending: Sync now sends the rest");
    }
}

/// A wake with checking Manual still sends what is pending, under the
/// battery rule, and holds no Wi-Fi when nothing is.
#[test]
fn a_wake_sends_what_is_pending_under_the_battery_rule() {
    use crate::platform::wifi::{Radio, tests::FakeRadio};
    let (radio, keeper) = FakeRadio::auto_keeper();
    let (wifi, link) = (keeper.clone(), radio.clone());
    let reach = Box::new(move |trigger, battery, rule| {
        reach(&wifi, &|| link.link(), Duration::from_secs(5), trigger, battery, rule)
    });
    let t = setup_with(Some(Direction::Automatic), reach);
    lock(&t.config).check = Direction::Manual;
    let wake = |battery| {
        t.service.send(Job::Pull { book: t.book.clone(), generation: 1, trigger: Trigger::Wake, battery });
        t.service.send(Job::Flush { trigger: Trigger::Wake, battery });
        t.service.wait_idle();
    };
    wake(None);
    assert!(radio.calls().is_empty(), "nothing pending: no hold");
    t.push_for("/body/p[1]", Trigger::Sleep);
    assert!(t.state().pending.contains_key("a"), "sleep never turns Wi-Fi on");
    wake(Some(Battery { percent: 19, charging: false }));
    assert!(radio.calls().is_empty() && t.fake.requests().is_empty(), "below the default 20% rule");
    lock(&t.config).wifi = WifiRule::Never;
    wake(Some(Battery { percent: 90, charging: true }));
    assert!(radio.calls().is_empty() && t.fake.requests().is_empty(), "Never keeps Wi-Fi off");
    lock(&t.config).wifi = WifiRule::Battery10;
    wake(Some(Battery { percent: 15, charging: false }));
    assert_eq!(radio.calls(), ["wifi true"]);
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"], "sent once, without checking");
}

/// A record that stopped our send is offered when a pull doesn't reach the
/// server, with no request and no Wi-Fi, until it is seen, our push goes
/// through, or a check finds any other record.
#[test]
fn a_refused_push_is_answered_from_memory_until_dealt_with() {
    let reached = Arc::new(Mutex::new(0));
    let counter = reached.clone();
    let t = setup_with(
        Some(Direction::Automatic),
        Box::new(move |trigger, _, _| {
            *lock(&counter) += 1;
            if trigger == Trigger::Sleep { Err(Offline) } else { Ok(None) }
        }),
    );
    let pull = |book: &Book| {
        t.service.send(Job::Pull { book: book.clone(), generation: 4, trigger: Trigger::Open, battery: None });
        t.service.wait_idle();
        t.service.take_replies()
    };
    t.record("PHONE", 500);
    t.push("/body/p[1]");
    lock(&t.config).check = Direction::Manual;
    let (requests, reaches) = (t.fake.requests().len(), *lock(&reached));
    let [Reply::Pulled { generation: 4, remote: Some(remote), pushed: 0, .. }] = &pull(&t.book)[..] else {
        panic!("answered from memory");
    };
    assert_eq!((remote.device_id.as_str(), remote.timestamp), ("PHONE", 500));
    assert_eq!((t.fake.requests().len(), *lock(&reached)), (requests, reaches), "no request, no hold");
    // Seen by the reader: dropped.
    let seen = Book { seen: Some(Seen::of(remote)), ..t.book.clone() };
    assert!(pull(&seen).is_empty() && t.state().refused.is_empty());
    // Seen as books/<id>.json stores it: dropped.
    t.push("/body/p[1]");
    assert!(t.state().refused.contains_key("a"));
    *lock(&t.stored) = t.state().refused.get("a").map(Seen::of);
    assert!(pull(&t.book).is_empty() && t.state().refused.is_empty(), "stored as seen");
    *lock(&t.stored) = None;

    // Our later push, once allowed, drops it.
    t.record("PHONE", 600);
    t.push("/body/p[2]");
    assert!(t.state().refused.contains_key("a"));
    let seen = Book {
        seen: Some(Seen { timestamp: 600, device_id: "PHONE".into(), position: None, ..Default::default() }),
        ..t.book.clone()
    };
    t.service.send(Job::Push {
        book: seen,
        local: Local { position: Position("/body/p[3]".into()), progress: 1, at: 2 },
        trigger: Trigger::Close,
        battery: None,
    });
    t.service.wait_idle();
    assert!(t.state().refused.is_empty(), "sent over it");

    // A check that finds a newer record drops it: that reply offers it.
    t.record("PHONE", 5000);
    t.push("/body/p[4]");
    t.record("PHONE", 6000);
    lock(&t.config).check = Direction::Automatic;
    let [Reply::Pulled { remote: Some(checked), .. }] = &pull(&t.book)[..] else { panic!("checked") };
    assert_eq!(checked.timestamp, 6000);
    assert!(t.state().refused.is_empty());
    // A check that finds the same record keeps it; one that finds none
    // drops it.
    t.record("PHONE", 6500);
    t.push("/body/p[5]");
    assert_eq!(pull(&t.book).len(), 1);
    assert!(t.state().refused.contains_key("a"), "the same record");
    lock(&t.fake.records).clear();
    let [Reply::Pulled { remote: None, .. }] = &pull(&t.book)[..] else { panic!("checked") };
    assert!(t.state().refused.is_empty(), "the server has none");

    // A wake whose own send (left pending by sleep) is refused offers that
    // record at once.
    lock(&t.config).check = Direction::Manual;
    t.record("PHONE", 7000);
    t.push_for("/body/p[5]", Trigger::Sleep);
    t.service.send(Job::Pull { book: t.book.clone(), generation: 5, trigger: Trigger::Wake, battery: None });
    t.service.wait_idle();
    let [Reply::Pulled { remote: Some(woke), .. }] = &t.service.take_replies()[..] else { panic!("offered") };
    assert_eq!(woke.timestamp, 7000);
}

/// With checking Automatic, an open or a wake whose toggle is off is
/// answered from memory without a request; the other moment still checks.
#[test]
fn a_check_toggle_off_answers_that_moment_from_memory() {
    for (open, wake) in [(false, true), (true, false)] {
        let t = setup(Some(Direction::Automatic));
        t.record("PHONE", 500);
        t.push("/body/p[1]");
        let mut config = lock(&t.config);
        (config.check_on_open, config.check_on_wake) = (open, wake);
        drop(config);
        for (trigger, checks) in [(Trigger::Open, open), (Trigger::Wake, wake)] {
            let requests = t.fake.requests().len();
            t.pull(trigger);
            let replies = t.service.take_replies();
            assert!(matches!(&replies[..], [Reply::Pulled { remote: Some(_), .. }]), "{trigger:?} offers it");
            assert_eq!(t.fake.requests().len() - requests, usize::from(checks), "{trigger:?} checks: {checks}");
        }
    }
}

/// An open that can't reach the server falls back to the remembered record,
/// and a new login forgets every one.
#[test]
fn an_offline_open_falls_back_to_memory_and_a_new_login_forgets_it() {
    let offline = Arc::new(Mutex::new(false));
    let switch = offline.clone();
    let t = setup_with(
        Some(Direction::Automatic),
        Box::new(move |_, _, _| if *lock(&switch) { Err(Offline) } else { Ok(None) }),
    );
    t.record("PHONE", 500);
    t.push("/body/p[1]");
    *lock(&offline) = true;
    t.pull(Trigger::Open);
    assert!(matches!(&t.service.take_replies()[..], [Reply::Pulled { remote: Some(_), .. }]), "offline: from memory");
    // An option isn't the login; the username is.
    lock(&t.config).send_every = 15;
    t.pull(Trigger::Wake);
    assert_eq!(t.service.take_replies().len(), 1);
    // Online, a book that can't be named is answered from memory too.
    *lock(&offline) = false;
    let requests = t.fake.requests().len();
    let gone = Book { path: t.data.join("gone.epub"), ..t.book.clone() };
    t.service.send(Job::Pull { book: gone, generation: 1, trigger: Trigger::Open, battery: None });
    t.service.wait_idle();
    assert!(matches!(&t.service.take_replies()[..], [Reply::Pulled { remote: Some(_), .. }]), "unnamed: from memory");
    assert_eq!(t.fake.requests().len(), requests);
    *lock(&offline) = true;
    lock(&t.config).username = "someone".into();
    t.pull(Trigger::Open);
    assert!(t.service.take_replies().is_empty());
    assert!(t.state().refused.is_empty(), "forgotten with the old login");
}

#[test]
fn a_401_stops_automatic_sync_until_the_login_changes() {
    let t = setup(Some(Direction::Automatic));
    // Sending alone is Automatic: a 401 stops it.
    lock(&t.config).check = Direction::Manual;
    *lock(&t.fake.error) = Some(SyncError::Unauthorized);
    t.push("/body/p[1]");
    assert_eq!(t.fake.requests().len(), 1);
    assert!(t.service.status().stopped_for(&lock(&t.config)));
    *lock(&t.fake.error) = None;
    // Only the login lifts it: not an option or a direction.
    lock(&t.config).send_every = 15;
    t.push("/body/p[2]");
    t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
    t.pull(Trigger::Wake);
    assert_eq!(t.fake.requests().len(), 1, "nothing goes out with the same login");
    assert_eq!(t.state().pending.get("a").map(|l| l.position.0.as_str()), Some("/body/p[2]"), "kept to send");
    // Checking alone is Automatic: stopped too.
    let mut config = lock(&t.config);
    (config.check, config.send) = (Direction::Automatic, Direction::Manual);
    drop(config);
    assert!(t.service.status().stopped_for(&lock(&t.config)), "a direction isn't the login");
    t.pull(Trigger::Open);
    assert_eq!(t.fake.requests().len(), 1, "checking waits too");
    lock(&t.config).send = Direction::Automatic;
    lock(&t.config).key = "a1b2".into();
    assert!(!t.service.status().stopped_for(&lock(&t.config)), "Settings stops saying so at once");
    t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
    t.service.wait_idle();
    assert_eq!(t.fake.requests()[1..], ["GET a.epub", "PUT a.epub /body/p[2]", "GET a.epub"]);
    assert_eq!(t.service.status().stopped, None);
}

/// Test connection answers for the login: a 401 stops automatic sync, and a
/// success lifts the stop and a back-off, so a fixed address syncs again.
#[test]
fn test_connection_sets_and_lifts_the_stop_and_the_back_off() {
    let t = setup(Some(Direction::Automatic));
    *lock(&t.fake.error) = Some(SyncError::Network("no route".into()));
    t.push("/body/p[1]");
    *lock(&t.fake.error) = Some(SyncError::Unauthorized);
    let refused = t.service.ask(Asker::Settings, Ask::Check);
    t.service.wait_idle();
    assert!(t.service.status().stopped_for(&lock(&t.config)));
    *lock(&t.fake.error) = None;
    let accepted = t.service.ask(Asker::Settings, Ask::Check);
    t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
    t.service.wait_idle();
    assert_eq!(t.fake.requests()[1..], ["check", "check", "GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    assert_eq!(t.service.status().stopped, None);
    assert_eq!(
        [t.service.answer(refused), t.service.answer(accepted)],
        [Some(Err(SyncError::Unauthorized)), Some(Ok(()))]
    );
}

/// A wake whose check can't reach the server, as when the network doesn't
/// carry traffic yet, checks again when the back-off ends, sending what is
/// pending too, but only while that open lasts.
#[test]
fn a_failed_wake_check_is_retried_while_the_book_is_open() {
    let t = setup(Some(Direction::Automatic));
    t.service.set_open(t.book.clone(), 1);
    *lock(&t.fake.error) = Some(SyncError::Network("network unreachable".into()));
    t.push_for("/body/p[1]", Trigger::Sleep);
    t.pull(Trigger::Wake);
    t.service.take_replies();
    *lock(&t.fake.error) = None;
    let before = t.fake.requests().len();
    t.service.end_backoff();
    t.service.wait_idle();
    assert_eq!(
        t.fake.requests()[before..],
        ["GET a.epub", "GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"],
        "check, then send"
    );
    assert!(
        matches!(&t.service.take_replies()[..], [Reply::Pulled { generation: 1, .. }]),
        "the reader gets its check"
    );
    // A closed book's check isn't due any more.
    *lock(&t.fake.error) = Some(SyncError::Network("network unreachable".into()));
    t.pull(Trigger::Wake);
    t.service.closed(1);
    *lock(&t.fake.error) = None;
    let before = t.fake.requests().len();
    t.service.end_backoff();
    t.service.wait_idle();
    assert_eq!(t.fake.requests().len(), before, "nothing to check or send");
}

/// A due check outlives a wake that doesn't check, and runs at once when a
/// successful Test connection ends the back-off early.
#[test]
fn a_due_check_survives_a_wake_without_checks_and_an_early_end_of_the_back_off() {
    let t = setup(Some(Direction::Automatic));
    lock(&t.config).check_on_wake = false;
    t.service.set_open(t.book.clone(), 1);
    *lock(&t.fake.error) = Some(SyncError::Network("network unreachable".into()));
    t.pull(Trigger::Open);
    t.pull(Trigger::Wake);
    *lock(&t.fake.error) = None;
    let before = t.fake.requests().len();
    t.service.end_backoff();
    t.service.wait_idle();
    assert_eq!(t.fake.requests()[before..], ["GET a.epub"], "the open's check, after the wake");

    *lock(&t.fake.error) = Some(SyncError::Network("network unreachable".into()));
    t.pull(Trigger::Open);
    *lock(&t.fake.error) = None;
    let before = t.fake.requests().len();
    let check = t.service.ask(Asker::Settings, Ask::Check);
    t.service.wait_idle();
    assert_eq!(t.fake.requests()[before..], ["check", "GET a.epub"], "checked without waiting");
    assert_eq!(t.service.answer(check), Some(Ok(())));
}

/// Each asker takes only its own answer, a rebuilt page finds its question
/// again, Off answers too, and answers nobody takes don't pile up.
#[test]
fn answers_go_to_their_asker_and_never_pile_up() {
    // The thread waits for the test, so questions stay on their way.
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let t = setup_with(
        Some(Direction::Manual),
        Box::new(move |_, _, _| {
            let _ = lock(&gate).recv_timeout(Duration::from_secs(10));
            Ok(None)
        }),
    );
    let check = t.service.ask(Asker::Settings, Ask::Check);
    let sync = t.service.ask(Asker::Drawer, Ask::SyncNow);
    assert_eq!(t.service.waiting(Asker::Settings), Some((check, Ask::Check)));
    assert_eq!(t.service.answer(check), None, "on its way");
    release.send(()).unwrap();
    release.send(()).unwrap();
    t.service.wait_idle();
    assert_eq!(t.service.waiting(Asker::Settings), None);
    assert_eq!(t.service.answer(sync), Some(Ok(())), "the drawer's, not Settings'");
    assert_eq!(t.service.answer(check), Some(Ok(())));

    lock(&t.config).on = false;
    let ids: Vec<u64> = (0..=MAX_REPLIES).map(|_| t.service.ask(Asker::Settings, Ask::Check)).collect();
    t.service.wait_idle();
    assert_eq!(t.service.answer(ids[MAX_REPLIES]), Some(Err(SyncError::Off)));
    assert!(matches!(t.service.answer(ids[0]), Some(Err(SyncError::Network(_)))), "dropped, not waited for");
    assert!(t.service.take_replies().len() < MAX_REPLIES);
}

/// Fixing a mistyped address (a new login) leaves the old failure's back-off
/// behind, so the next push goes out at once instead of waiting it out.
#[test]
fn fixing_the_login_lifts_the_back_off_at_once() {
    let t = setup(Some(Direction::Automatic));
    *lock(&t.fake.error) = Some(SyncError::Network("no route".into()));
    t.push("/body/p[1]");
    assert_eq!(t.fake.requests(), ["GET a.epub"], "the failure arms the back-off");
    *lock(&t.fake.error) = None;
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests().len(), 1, "same login: still backed off, position kept");
    lock(&t.config).address = "https://fixed.example".into();
    let before = t.fake.requests().len();
    t.push("/body/p[3]");
    assert_eq!(
        t.fake.requests()[before..],
        ["GET a.epub", "PUT a.epub /body/p[3]", "GET a.epub"],
        "the new login sends at once"
    );
}

/// A pull for an open that has been replaced is skipped before reach: no
/// Wi-Fi hold, no request, no reply (the reader would drop it anyway).
#[test]
fn a_stale_pull_is_skipped_before_reach() {
    let reached = Arc::new(Mutex::new(0));
    let counter = reached.clone();
    let t = setup_with(
        Some(Direction::Automatic),
        Box::new(move |_, _, _| {
            *lock(&counter) += 1;
            Ok(None)
        }),
    );
    t.service.set_open(t.book.clone(), 2);
    t.service.send(Job::Pull { book: t.book.clone(), generation: 1, trigger: Trigger::Open, battery: None });
    t.service.wait_idle();
    assert_eq!(*lock(&reached), 0, "no reach for the stale open");
    assert!(t.fake.requests().is_empty(), "no server request");
    assert!(t.service.take_replies().is_empty(), "no reply");
    // The current open's own pull still runs.
    t.service.send(Job::Pull { book: t.book.clone(), generation: 2, trigger: Trigger::Open, battery: None });
    t.service.wait_idle();
    assert_eq!(*lock(&reached), 1, "the open generation reaches");
    assert_eq!(t.fake.requests(), ["GET a.epub"]);
}

#[test]
fn network_errors_back_off_in_steps_and_retry_after_only_lengthens_them() {
    let now = Instant::now();
    let mut backoff = Backoff::default();
    let mins = |m: u64| Duration::from_secs(m * 60);
    for (i, step) in [1, 5, 15, 15].into_iter().enumerate() {
        backoff.fail(now, None);
        assert_eq!(backoff.until, Some(now + mins(step)), "failure {}", i + 1);
        assert!(backoff.blocked(now + mins(step) - Duration::from_secs(1)));
        assert!(!backoff.blocked(now + mins(step)));
    }
    // A crafted or broken header: too short, too long, past `Instant`'s range.
    for (wish, wait) in [(30, mins(15)), (0, mins(15)), (40 * 60, mins(40)), (u64::MAX, MAX_RETRY_AFTER)] {
        backoff.fail(now, Some(Duration::from_secs(wish)));
        assert_eq!(backoff.until, Some(now + wait), "Retry-After: {wish}");
    }
    backoff.succeed();
    assert!(!backoff.blocked(now));
    backoff.fail(now, None);
    assert_eq!(backoff.until, Some(now + mins(1)), "a success starts the steps again");
}

#[test]
fn an_offline_read_is_pushed_on_the_next_join() {
    use crate::platform::wifi::{Radio, tests::FakeRadio};
    let (radio, keeper) = FakeRadio::auto_keeper();
    let (wifi, link) = (keeper.clone(), radio.clone());
    let reach = Box::new(move |trigger, battery, rule| {
        reach(&wifi, &|| link.link(), Duration::from_secs(5), trigger, battery, rule)
    });
    let t = setup_with(Some(Direction::Automatic), reach);
    t.push_for("/body/p[1]", Trigger::Reading);
    assert!(t.fake.requests().is_empty() && radio.calls().is_empty(), "reading never turns Wi-Fi on");
    assert!(t.state().pending.contains_key("a"));
    // Something else holds Wi-Fi; main.rs sends the flush once it joined.
    let hold = keeper.hold("a lookup");
    hold.wait_connected(Duration::from_secs(5)).unwrap();
    assert!(keeper.take_joined());
    t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
    t.service.wait_idle();
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    assert!(t.state().pending.is_empty());
}

#[test]
fn the_battery_rule_stops_a_hold() {
    use crate::platform::wifi::{Keeper, Radio, tests::FakeRadio};
    use Trigger::*;
    use WifiRule::*;
    let at = |percent, charging| Some(Battery { percent, charging });
    let wait = Duration::from_secs(5);
    let cases = [
        // Never never holds, even charging or with unknown battery.
        (Open, at(90, false), Never, false),
        (Close, at(90, true), Never, false),
        (Wake, None, Never, false),
        // 15% against 10% and 20%, plus 30% boundary, charging and unknown.
        (Open, at(15, false), Battery10, true),
        (Open, at(15, false), Battery20, false),
        (Wake, at(29, false), Battery30, false),
        (Close, at(30, false), Battery30, true),
        (Open, at(15, true), Battery20, true),
        (Close, None, Battery30, true),
        // Always holds at any battery.
        (Open, at(5, false), Always, true),
        // Sync now holds whatever the battery or rule.
        (SyncNow, at(5, false), Never, true),
        // Everything else never holds Wi-Fi on.
        (Sleep, at(90, true), Always, false),
        (Reading, at(90, true), Always, false),
        (Joined, at(90, true), Always, false),
        (Retry, at(90, true), Always, false),
    ];
    for (trigger, battery, rule, holds) in cases {
        let (radio, keeper) = FakeRadio::auto_keeper();
        let got = reach(&keeper, &|| radio.link(), wait, trigger, battery, rule).map(|h| h.is_some());
        if holds {
            assert_eq!(got, Ok(true), "{trigger:?} {battery:?} {rule:?}");
            assert_eq!(radio.calls(), ["wifi true"], "{trigger:?} {battery:?} {rule:?}");
        } else {
            assert_eq!(got, Err(Offline), "{trigger:?} {battery:?} {rule:?}");
            assert!(radio.calls().is_empty() && !keeper.held(), "{trigger:?} {battery:?} {rule:?}");
        }
    }
    // Never (or below the battery rule) still uses Wi-Fi that is already connected.
    let (radio, keeper) = FakeRadio::auto_keeper();
    *radio.wifi.lock().unwrap() = true;
    assert_eq!(reach(&keeper, &|| radio.link(), wait, Open, at(5, false), Never).map(|h| h.is_some()), Ok(false));
    assert_eq!(reach(&keeper, &|| radio.link(), wait, Close, at(5, false), Battery20).map(|h| h.is_some()), Ok(false));
    assert!(radio.calls().is_empty() && !keeper.held());
    // With Automatic Wi-Fi off, Wi-Fi is the reader's.
    let radio = FakeRadio::new(true);
    let manual = Keeper::new(radio.clone(), false);
    assert_eq!(reach(&manual, &|| radio.link(), wait, Close, None, Always).map(|h| h.is_some()), Err(Offline));
    assert!(radio.calls().is_empty());
}

#[test]
fn sleep_sends_within_its_bound_and_doesnt_back_off() {
    let t = setup(Some(Direction::Automatic));
    *lock(&t.fake.error) = Some(SyncError::Network("Wi-Fi went off".into()));
    t.push_for("/body/p[1]", Trigger::Sleep);
    let bound = *lock(&t.fake.bounds).last().unwrap();
    assert!(bound.is_some_and(|b| b <= SLEEP_SEND), "the request gives up in time: {bound:?}");
    *lock(&t.fake.error) = None;
    t.pull(Trigger::Wake);
    assert_eq!(
        t.fake.requests()[1..],
        ["GET a.epub", "GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"],
        "the wake pulls, then sends"
    );
    assert_eq!(lock(&t.fake.bounds).last(), Some(&None), "and its requests have the usual timeout");
}

/// With sync On but an incomplete login, automatic jobs never call `reach`,
/// never hit the server and never queue `pending`, while `SyncNow` and
/// `Check` answer `NoLogin` without calling `reach`.
#[test]
fn without_a_login_nothing_reaches_or_queues_and_asks_answer_no_login() {
    let reached = Arc::new(Mutex::new(0));
    let counter = reached.clone();
    let t = setup_with(
        Some(Direction::Automatic),
        Box::new(move |_, _, _| {
            *lock(&counter) += 1;
            Ok(None)
        }),
    );
    lock(&t.config).key.clear();
    t.pull(Trigger::Open);
    t.push("/body/p[1]");
    t.service.send(Job::Flush { trigger: Trigger::Close, battery: None });
    let sync_id = t.service.ask(Asker::Settings, Ask::SyncNow);
    let check_id = t.service.ask(Asker::Settings, Ask::Check);
    t.service.wait_idle();
    assert_eq!(*lock(&reached), 0, "reach is never called");
    assert!(t.fake.requests().is_empty(), "server is never hit");
    assert!(t.state().pending.is_empty(), "nothing queued");
    assert_eq!(t.service.answer(sync_id), Some(Err(SyncError::NoLogin)));
    assert_eq!(t.service.answer(check_id), Some(Err(SyncError::NoLogin)));
}

fn opened(id: &str, path: PathBuf, pos: &str, at: u64) -> OpenedBook {
    OpenedBook {
        id: id.into(),
        path,
        local: Local { position: Position(pos.into()), progress: 2500, at },
        details: Details::default(),
    }
}

/// First Sync now backfills opened syncable books not already pending or
/// pushed, skips missing/unreadable files, respects `may_push`, and a second
/// Sync now for the same login does not re-queue pushed or refused books.
#[test]
fn sync_now_backfills_once_per_login_skips_unreadable_and_respects_may_push() {
    let t = setup(Some(Direction::Manual));
    // `a` is already pushed; `b` is already pending with a newer local position;
    // `c` will be backfilled and pushed; `d` is ahead on another device (refused);
    // `missing` does not exist; `dir` is a directory, not a regular file.
    let b_path = t.file("b.epub");
    let c_path = t.file("c.epub");
    let d_path = t.file("d.pdf");
    let dir_path = t.data.join("folder.epub");
    std::fs::create_dir(&dir_path).unwrap();

    // Push `a` first so it's in `pushed`, and queue `b` into `pending`.
    lock(&t.config).send = Direction::Automatic;
    t.push("/body/p[1]");
    lock(&t.config).send = Direction::Manual;
    t.service.send(Job::Push {
        book: Book { id: "b".into(), path: b_path.clone(), seen: None, details: Details::default() },
        local: Local { position: Position("/body/p[pending]".into()), progress: 4000, at: 50 },
        trigger: Trigger::Close,
        battery: None,
    });
    t.service.wait_idle();
    t.record_for("d.pdf", "PHONE", 500);

    *lock(&t.opened) = Some(vec![
        opened("a", t.book.path.clone(), "/body/p[old]", 10),
        opened("b", b_path, "/body/p[stale]", 20),
        opened("c", c_path, "/body/p[3]", 30),
        opened("d", d_path, "pdf:2", 40),
        opened("missing", t.data.join("missing.epub"), "/body/p[1]", 60),
        opened("dir", dir_path, "/body/p[1]", 70),
    ]);

    let before = t.fake.requests().len();
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(
        t.fake.requests()[before..],
        [
            "GET b.epub",
            "PUT b.epub /body/p[pending]",
            "GET b.epub",
            "GET d.pdf",
            "GET c.epub",
            "PUT c.epub /body/p[3]",
            "GET c.epub",
        ],
        "b kept its pending position, d was refused without overwriting, c was pushed, a/missing/dir were skipped"
    );
    let state = t.state();
    assert!(state.backfilled);
    assert!(state.pending.is_empty());
    assert!(state.pushed.contains_key("a") && state.pushed.contains_key("b") && state.pushed.contains_key("c"));
    assert!(!state.pushed.contains_key("d"));
    assert_eq!(state.refused.get("d").map(|r| r.timestamp), Some(500));

    // A second Sync now for the same login does not re-queue pushed or refused books.
    let after_first = t.fake.requests().len();
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.fake.requests().len(), after_first);
}

/// Offline Sync now does not run backfill or mark `backfilled`; an empty
/// library index (`None`) also leaves `backfilled = false` so a later Sync now
/// after scanning still backfills; a non-empty library with zero opened books
/// (`Some([])`) marks `backfilled = true`.
#[test]
fn offline_and_empty_library_sync_now_do_not_mark_backfilled() {
    let offline = Arc::new(Mutex::new(true));
    let switch = offline.clone();
    let t = setup_with(
        Some(Direction::Manual),
        Box::new(move |_, _, _| if *lock(&switch) { Err(Offline) } else { Ok(None) }),
    );
    let b_path = t.file("b.epub");
    *lock(&t.opened) = Some(vec![opened("b", b_path.clone(), "/body/p[1]", 10)]);

    assert!(matches!(t.sync_now(), Err(SyncError::Network(_))));
    assert!(!t.state().backfilled);
    assert!(t.state().pending.is_empty());

    // Online with an empty library index (`None`): does not set `backfilled`.
    *lock(&offline) = false;
    *lock(&t.opened) = None;
    assert_eq!(t.sync_now(), Ok(()));
    assert!(!t.state().backfilled);
    assert!(t.fake.requests().is_empty());

    // Once the library is scanned, the next Sync now backfills.
    *lock(&t.opened) = Some(vec![opened("b", b_path, "/body/p[1]", 10)]);
    assert_eq!(t.sync_now(), Ok(()));
    assert!(t.state().backfilled);
    assert_eq!(t.fake.requests(), ["GET b.epub", "PUT b.epub /body/p[1]", "GET b.epub"]);

    // Non-empty library with zero opened syncable books sets `backfilled = true`.
    let t2 = setup(Some(Direction::Manual));
    *lock(&t2.opened) = Some(vec![]);
    assert_eq!(t2.sync_now(), Ok(()));
    assert!(t2.state().backfilled);
    assert!(t2.fake.requests().is_empty());
}

/// Mid-backfill network error / 429 stops the flush, persists completed books,
/// keeps unsent books in `pending`, and does not re-queue already-sent books on
/// retry or next Sync now.
#[test]
fn mid_backfill_error_persists_completed_books_and_resumes_cleanly() {
    let t = setup(Some(Direction::Automatic));
    let b_path = t.file("b.epub");
    let c_path = t.file("c.epub");
    *lock(&t.opened) = Some(vec![
        opened("a", t.book.path.clone(), "/body/p[1]", 30),
        opened("b", b_path, "/body/p[2]", 20),
        opened("c", c_path, "/body/p[3]", 10),
    ]);
    lock(&t.fake.push_errors).insert("b.epub".into(), SyncError::TooManyRequests { retry_after: Some(60) });

    assert_eq!(t.sync_now(), Err(SyncError::TooManyRequests { retry_after: Some(60) }));
    let state = t.state();
    assert!(state.backfilled);
    assert!(state.pushed.contains_key("a"), "completed book persisted");
    assert!(!state.pending.contains_key("a"));
    assert!(state.pending.contains_key("b") && state.pending.contains_key("c"), "unsent books kept in pending");

    // Clear the error and run Sync now again: sends only b and c, not a.
    lock(&t.fake.push_errors).clear();
    let before_resume = t.fake.requests().len();
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(
        t.fake.requests()[before_resume..],
        ["GET b.epub", "PUT b.epub /body/p[2]", "GET b.epub", "GET c.epub", "PUT c.epub /body/p[3]", "GET c.epub"]
    );
    assert!(t.state().pending.is_empty());
}

/// Switching login (server, username or matching) clears
/// `pushed`/`refused`/`backfilled` and backfills again on the new login's
/// first Sync now, sending a position queued under the old matching under
/// the new key; an incomplete login does not clear state.
#[test]
fn switching_login_clears_state_and_backfills_again_while_incomplete_login_keeps_it() {
    let t = setup(Some(Direction::Manual));
    let b_path = t.file("b.epub");
    t.record_for("b.epub", "PHONE", 500);
    *lock(&t.opened) =
        Some(vec![opened("a", t.book.path.clone(), "/body/p[1]", 20), opened("b", b_path, "/body/p[2]", 10)]);
    assert_eq!(t.sync_now(), Ok(()));
    let state = t.state();
    assert!(state.backfilled && state.pushed.contains_key("a") && state.refused.contains_key("b"));

    // Editing the login to an incomplete state must not clear pushed/refused/backfilled.
    lock(&t.config).username.clear();
    assert_eq!(t.sync_now(), Err(SyncError::NoLogin));
    let state = t.state();
    assert!(state.backfilled && state.pushed.contains_key("a") && state.refused.contains_key("b"));

    // Switching to another complete login clears them and backfills on its first Sync now.
    lock(&t.config).username = "other".into();
    lock(&t.fake.records).clear();
    let before_switch = t.fake.requests().len();
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(
        t.fake.requests()[before_switch..],
        ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub", "GET b.epub", "PUT b.epub /body/p[2]", "GET b.epub"]
    );
    let state = t.state();
    assert!(state.backfilled && state.pushed.contains_key("a") && state.pushed.contains_key("b"));
    assert!(state.refused.is_empty());

    // A position queued under file contents goes out under the file name.
    t.service.send(Job::Push {
        book: t.book.clone(),
        local: Local { position: Position("/body/p[pending]".into()), progress: 4000, at: 50 },
        trigger: Trigger::Close,
        battery: None,
    });
    t.service.wait_idle();
    lock(&t.config).matching = Matching::Filename;
    let before_matching = t.fake.requests().len();
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(
        t.fake.requests()[before_matching..],
        [
            "GET name:a.epub",
            "PUT name:a.epub /body/p[pending]",
            "GET name:a.epub",
            "GET name:b.epub",
            "PUT name:b.epub /body/p[2]",
            "GET name:b.epub"
        ]
    );
}

/// A pending position whose key no longer holds (the matching changed, or a
/// file name key's file was renamed) is named again from the library's file
/// before it goes out, not dropped.
#[test]
fn a_pending_book_is_named_again_from_its_file_now() {
    let t = setup(Some(Direction::Manual));
    let queue = |position: &str| {
        t.service.send(Job::Push {
            book: t.book.clone(),
            local: Local { position: Position(position.into()), progress: 4000, at: 50 },
            trigger: Trigger::Close,
            battery: None,
        });
        t.service.wait_idle();
    };
    let flush = || {
        lock(&t.config).send = Direction::Automatic;
        t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
        t.service.wait_idle();
        lock(&t.config).send = Direction::Manual;
    };
    *lock(&t.opened) = Some(vec![opened("a", t.book.path.clone(), "/body/p[1]", 20)]);
    queue("/body/p[1]");
    lock(&t.config).matching = Matching::Filename;
    flush();
    assert_eq!(
        t.fake.requests(),
        ["GET name:a.epub", "PUT name:a.epub /body/p[1]", "GET name:a.epub"],
        "the other matching"
    );

    queue("/body/p[2]");
    let renamed = t.data.join("renamed.epub");
    std::fs::rename(&t.book.path, &renamed).unwrap();
    *lock(&t.opened) = Some(vec![opened("a", renamed, "/body/p[2]", 30)]);
    let before = t.fake.requests().len();
    flush();
    assert_eq!(
        t.fake.requests()[before..],
        ["GET name:renamed.epub", "PUT name:renamed.epub /body/p[2]", "GET name:renamed.epub"]
    );

    // A book deleted since keeps the name it was read with.
    let renamed = t.data.join("renamed.epub");
    t.service.send(Job::Push {
        book: Book { path: renamed.clone(), ..t.book.clone() },
        local: Local { position: Position("/body/p[3]".into()), progress: 4000, at: 60 },
        trigger: Trigger::Close,
        battery: None,
    });
    t.service.wait_idle();
    std::fs::remove_file(&renamed).unwrap();
    *lock(&t.opened) = Some(Vec::new());
    let before = t.fake.requests().len();
    flush();
    assert_eq!(t.fake.requests()[before..], ["GET name:renamed.epub", "PUT name:renamed.epub /body/p[3]"]);
}

/// `flush()` sends the open book first (even over a newer `local.at`), then
/// pending books newest `local.at` first (tie-broken by `id` ascending), both
/// in `SyncNow` and `Job::Flush`.
#[test]
fn flush_sends_open_book_first_then_newest_at_first_tie_broken_by_id() {
    for use_sync_now in [true, false] {
        let t = setup(Some(Direction::Manual));
        let b_path = t.file("b.epub");
        let c_path = t.file("c.epub");
        let d_path = t.file("d.epub");
        let books = [
            ("a", t.book.path.clone(), 10), // oldest, but currently open
            ("d", d_path, 50),              // tie at 50 (after c)
            ("c", c_path, 50),              // tie at 50 (before d)
            ("b", b_path, 90),              // newest non-open
        ];
        for (id, path, at) in books {
            t.service.send(Job::Push {
                book: Book { id: id.into(), path, seen: None, details: Details::default() },
                local: Local { position: Position(format!("/{id}")), progress: 1000, at },
                trigger: Trigger::Close,
                battery: None,
            });
        }
        t.service.wait_idle();
        t.service.set_open(t.book.clone(), 1);

        if use_sync_now {
            assert_eq!(t.sync_now(), Ok(()));
        } else {
            lock(&t.config).send = Direction::Automatic;
            t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
            t.service.wait_idle();
        }

        let puts: Vec<String> = t.fake.requests().into_iter().filter(|r| r.starts_with("PUT ")).collect();
        assert_eq!(
            puts,
            ["PUT a.epub /a", "PUT b.epub /b", "PUT c.epub /c", "PUT d.epub /d"],
            "use_sync_now={use_sync_now}"
        );
    }
}

/// `opened_books` against a real `Store` includes opened syncable books
/// (including `progress == 0`) and skips unopened books, unavailable
/// tombstones, duplicate IDs, and non-syncable formats.
#[test]
fn opened_books_filters_real_store_entries() -> anyhow::Result<()> {
    use crate::library::{Book as LibraryBook, Cover, LibraryIndex, Metadata, Stamp};
    use crate::store::{BookState, Store};

    let dir = tempfile::tempdir()?;
    let store = Store::at(dir.path().to_path_buf());
    // Empty library index returns None.
    assert_eq!(opened_books(&store), None);

    let entry = |id: &str, name: &str, available: bool| LibraryBook {
        path: dir.path().join(name),
        id: id.into(),
        annotation_id: String::new(),
        legacy_id: String::new(),
        fingerprint: String::new(),
        fingerprint_attempted: false,
        stamp: Stamp::default(),
        metadata: Metadata::default(),
        error: None,
        cover: Cover::default(),
        available,
        metadata_pending: false,
        drm_protected: false,
    };
    let index = LibraryIndex {
        books: vec![
            entry("epub-zero", "zero.epub", true),
            entry("pdf-open", "doc.pdf", true),
            entry("pdf-open", "doc-dup.pdf", true), // duplicate ID
            entry("cbz-open", "comic.cbz", true),
            entry("cbt-open", "comic.cbt", true),
            entry("unopened", "never.epub", true),
            entry("empty-pos", "empty.epub", true),
            entry("tombstone", "gone.epub", false),
            entry("fb2", "book.fb2", true),
            entry("txt", "notes.txt", true),
            entry("md", "readme.md", true),
        ],
        ..Default::default()
    };
    store.save_library(&index)?;

    let save_state = |id: &str, pos: &str, progress: u32, last_opened: u64| -> anyhow::Result<()> {
        store
            .save_book(id, &BookState { position: Position(pos.into()), progress, last_opened, ..BookState::default() })
    };
    save_state("epub-zero", "/body/p[1]", 0, 100)?;
    save_state("pdf-open", "pdf:4", 2000, 200)?;
    save_state("cbz-open", "pdf:1", 500, 300)?;
    save_state("cbt-open", "pdf:2", 750, 400)?;
    save_state("empty-pos", "", 0, 500)?;
    save_state("tombstone", "/body/p[2]", 1000, 600)?;
    save_state("fb2", "/body/p[1]", 1000, 700)?;
    save_state("txt", "/body/p[1]", 1000, 800)?;
    save_state("md", "/body/p[1]", 1000, 900)?;

    let got = opened_books(&store).expect("non-empty library");
    let ids: Vec<&str> = got.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["epub-zero", "pdf-open", "cbz-open", "cbt-open"]);
    assert_eq!(got[0].local, Local { position: Position("/body/p[1]".into()), progress: 0, at: 100 });
    assert_eq!(got[1].path, dir.path().join("doc.pdf"), "first entry wins on duplicate ID");
    // Highlights go whatever the format here, and for unavailable books too.
    let library = (super::clippings::Hooks::new(&store).library)().expect("non-empty library");
    assert!(library["epub-zero"].available && library.contains_key("txt") && !library["tombstone"].available);
    assert_eq!(library["pdf-open"].path, dir.path().join("doc.pdf"));
    assert_eq!(library["pdf-open"].annotation_id, "pdf-open", "an index without one uses the id");
    // With notes left out of progress, the whole text's percentage goes out.
    let main = BookState { progress: 5000, raw_progress: Some(4000), ..store.book("epub-zero") };
    store.save_book("epub-zero", &main)?;
    assert_eq!(opened_books(&store).expect("non-empty library")[0].local.progress, 4000);
    Ok(())
}

/// A `PUT` `Status(404)` or `Status(422)` drops that book from `pending` and
/// continues flushing the rest without arming back-off; if every book in a
/// flush gets `404`/`422`, `Preset::BookOrbit` still succeeds while
/// `Preset::Other` surfaces the error.
#[test]
fn put_404_and_422_drop_book_without_backoff_and_surface_only_for_other_when_all_rejected() {
    let t = setup(Some(Direction::Automatic));
    let b_path = t.file("b.epub");
    let c_path = t.file("c.epub");
    *lock(&t.opened) = Some(vec![
        opened("a", t.book.path.clone(), "/body/p[1]", 30),
        opened("b", b_path.clone(), "/body/p[2]", 20),
        opened("c", c_path.clone(), "/body/p[3]", 10),
    ]);
    {
        let mut errs = lock(&t.fake.push_errors);
        errs.insert("a.epub".into(), SyncError::Status(404));
        errs.insert("b.epub".into(), SyncError::Status(422));
    }
    assert_eq!(t.sync_now(), Ok(()), "c succeeded, so flush succeeds");
    let state = t.state();
    assert!(state.pending.is_empty(), "rejected books dropped from pending");
    assert!(!state.pushed.contains_key("a") && !state.pushed.contains_key("b"));
    assert!(state.pushed.contains_key("c"));

    // No back-off was armed: an automatic push goes out immediately.
    let before_auto = t.fake.requests().len();
    lock(&t.fake.push_errors).clear();
    t.push("/body/p[4]");
    assert_eq!(t.fake.requests()[before_auto..], ["GET a.epub", "PUT a.epub /body/p[4]", "GET a.epub"]);

    // When every book in a flush gets 404/422: BookOrbit succeeds, Other surfaces the error.
    for (preset, want) in [(Preset::BookOrbit, Ok(())), (Preset::Other, Err(SyncError::Status(404)))] {
        let t = setup(Some(Direction::Manual));
        lock(&t.config).preset = preset;
        lock(&t.fake.push_errors).insert("a.epub".into(), SyncError::Status(404));
        t.push("/body/p[1]");
        assert_eq!(t.sync_now(), want, "preset={preset:?}");
        assert!(t.state().pending.is_empty(), "dropped from pending for {preset:?}");
    }
}

/// A book whose record can't be read, or that the server holds twice (409),
/// is skipped and kept pending while the rest go, without back-off; Sync now
/// reports it only when nothing went.
#[test]
fn an_unreadable_record_or_a_409_skips_only_its_book() {
    for error in [SyncError::Unreadable, SyncError::Status(409)] {
        skips_only_its_book(error);
    }
    // Nor does checking such a book back off.
    let t = setup(Some(Direction::Automatic));
    lock(&t.fake.pull_errors).insert("a.epub".into(), SyncError::Status(409));
    t.pull(Trigger::Open);
    t.pull(Trigger::Open);
    assert_eq!(t.fake.requests(), ["GET a.epub", "GET a.epub"]);
}
fn skips_only_its_book(error: SyncError) {
    let t = setup(Some(Direction::Automatic));
    let b_path = t.file("b.epub");
    let c_path = t.file("c.epub");
    *lock(&t.opened) = Some(vec![
        opened("a", t.book.path.clone(), "/body/p[1]", 30),
        opened("b", b_path, "/body/p[2]", 20),
        opened("c", c_path, "/body/p[3]", 10),
    ]);
    lock(&t.fake.pull_errors).insert("b.epub".into(), error.clone());
    assert_eq!(t.sync_now(), Ok(()));
    let state = t.state();
    assert!(state.pushed.contains_key("a") && state.pushed.contains_key("c"));
    assert_eq!(state.pending.keys().collect::<Vec<_>>(), ["b"], "kept for later");

    // No back-off: an automatic push goes out at once, and b is tried again.
    let before = t.fake.requests().len();
    t.push("/body/p[4]");
    assert_eq!(t.fake.requests()[before..], ["GET a.epub", "PUT a.epub /body/p[4]", "GET b.epub"]);

    // Nothing else to send: Sync now reports it.
    assert_eq!(t.sync_now(), Err(error));
    lock(&t.fake.pull_errors).clear();
    assert_eq!(t.sync_now(), Ok(()));
    assert!(t.state().pending.is_empty());
}

/// A server that answers a first push with a timestamp but keeps no record
/// isn't counted as synced: the book stays pending, Sync now reports it,
/// and with no book kept automatic sends back off.
#[test]
fn a_first_push_the_server_doesnt_keep_is_reported_and_kept() {
    let t = setup(Some(Direction::Manual));
    t.push("/body/p[1]");
    *lock(&t.fake.forget) = true;
    assert_eq!(t.sync_now(), Err(SyncError::NotKept));
    assert!(t.fake.requests().ends_with(&["GET a.epub".into(), "PUT a.epub /body/p[1]".into(), "GET a.epub".into()]));
    assert!(t.state().pending.contains_key("a") && !t.state().pushed.contains_key("a"));
    *lock(&t.fake.forget) = false;
    lock(&t.config).send = Direction::Automatic;
    let before = t.fake.requests().len();
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests().len(), before, "backed off");
    t.service.end_backoff();
    t.service.wait_idle();
    assert_eq!(t.fake.requests()[before..], ["GET a.epub", "PUT a.epub /body/p[2]", "GET a.epub"]);
    assert!(t.state().pushed.contains_key("a"));
}

/// Readest takes only EPUBs: pulls, pushes and the first *Sync now* backfill
/// skip a PDF or comic, and *Sync now* with a PDF open skips its check;
/// Other still syncs both.
#[test]
fn readest_syncs_only_epub_while_other_syncs_pdf_and_comic() {
    for (readest, taken) in [(true, false), (false, true)] {
        for (name, id) in [("b.pdf", "b"), ("c.cbz", "c")] {
            let t = setup(Some(Direction::Automatic));
            if readest {
                t.use_readest();
            }
            let book = Book { id: id.into(), path: t.file(name), ..t.book.clone() };
            let local = Local { position: Position("pdf:1".into()), progress: 2000, at: 1 };
            t.service.send(Job::Pull { book: book.clone(), generation: 1, trigger: Trigger::Open, battery: None });
            t.service.wait_idle();
            if taken {
                assert_eq!(t.fake.requests(), [format!("GET {name}")], "pull {name} under Other");
                t.service.take_replies();
                let before = t.fake.requests().len();
                t.service.send(Job::Push { book, local, trigger: Trigger::Close, battery: None });
                t.service.wait_idle();
                assert_eq!(
                    t.fake.requests()[before..],
                    [format!("GET {name}"), format!("PUT {name} pdf:1"), format!("GET {name}")],
                    "push {name} under Other"
                );
                assert!(t.state().pushed.contains_key(id));
            } else {
                assert!(t.fake.requests().is_empty(), "no pull of {name} under Readest");
                assert!(t.service.take_replies().is_empty());
                t.service.send(Job::Push { book, local, trigger: Trigger::Close, battery: None });
                t.service.wait_idle();
                assert!(t.fake.requests().is_empty(), "no push of {name} under Readest");
                let state = t.state();
                assert!(state.pending.is_empty() && state.details.is_empty());
                assert!(!state.pushed.contains_key(id));
            }
        }
    }

    // First Sync now under Readest backfills only the EPUB.
    let t = setup(Some(Direction::Manual));
    t.use_readest();
    let pdf = t.file("b.pdf");
    let comic = t.file("c.cbz");
    *lock(&t.opened) = Some(vec![
        opened("a", t.book.path.clone(), "/body/p[1]", 30),
        opened("b", pdf, "pdf:1", 20),
        opened("c", comic, "pdf:2", 10),
    ]);
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    let state = t.state();
    assert!(state.backfilled && state.pending.is_empty());
    assert!(state.pushed.contains_key("a") && state.pushed.len() == 1);

    // *Sync now* with a PDF open skips its check and answers from the rest.
    let t = setup(Some(Direction::Automatic));
    t.use_readest();
    let pdf = Book { id: "b".into(), path: t.file("b.pdf"), ..t.book.clone() };
    t.service.set_open(pdf, 1);
    t.service.set_page(1, Local { position: Position("pdf:3".into()), progress: 1000, at: 1 });
    *lock(&t.opened) = Some(vec![opened("a", t.book.path.clone(), "/body/p[1]", 30)]);
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    assert!(t.state().pending.is_empty());
}

/// A pending PDF or comic found under Readest is dropped silently with its
/// details, saved, and counts for no Wi-Fi hold or *Sync now* error.
#[test]
fn pending_pdf_and_comic_are_dropped_under_readest_without_error_or_hold() {
    let reached = Arc::new(Mutex::new(0));
    let counter = reached.clone();
    let t = setup_with(
        Some(Direction::Manual),
        Box::new(move |_, _, _| {
            *lock(&counter) += 1;
            Ok(None)
        }),
    );
    let pdf_path = t.file("b.pdf");
    let cbz_path = t.file("c.cbz");
    let queue = |id: &str, path: PathBuf| {
        let book = Book {
            id: id.into(),
            path,
            seen: None,
            details: Details { title: format!("Title {id}"), ..Default::default() },
        };
        let local = Local { position: Position("pdf:2".into()), progress: 1000, at: 1 };
        t.service.send(Job::Push { book, local, trigger: Trigger::Close, battery: None });
        t.service.wait_idle();
    };

    // Wake's flush: a dropped position holds no Wi-Fi.
    queue("b", pdf_path.clone());
    queue("c", cbz_path.clone());
    let state = t.state();
    assert!(state.pending.contains_key("b") && state.pending.contains_key("c") && state.details.len() == 2);
    t.use_readest();
    lock(&t.config).send = Direction::Automatic;
    t.service.send(Job::Flush { trigger: Trigger::Wake, battery: None });
    t.service.wait_idle();
    assert_eq!(*lock(&reached), 0, "no hold for dropped positions");
    assert!(t.fake.requests().is_empty());
    let state = t.state();
    assert!(state.pending.is_empty() && state.details.is_empty());
    assert!(state.refused.is_empty(), "dropped silently, not refused");

    // Wake's pull: the same for its sends.
    lock(&t.config).preset = Preset::Other;
    lock(&t.config).send = Direction::Manual;
    queue("b", pdf_path.clone());
    t.use_readest();
    lock(&t.config).send = Direction::Automatic;
    t.service.send(Job::Pull { book: t.book.clone(), generation: 1, trigger: Trigger::Wake, battery: None });
    t.service.wait_idle();
    assert_eq!(*lock(&reached), 0, "wake pull holds no Wi-Fi for a dropped PDF");
    assert!(t.fake.requests().is_empty());
    let state = t.state();
    assert!(state.pending.is_empty() && state.details.is_empty());

    // Sync now: no error, and the pending book is gone.
    lock(&t.config).preset = Preset::Other;
    lock(&t.config).send = Direction::Manual;
    queue("b", pdf_path);
    t.use_readest();
    assert_eq!(t.sync_now(), Ok(()));
    assert!(t.fake.requests().is_empty());
    let state = t.state();
    assert!(state.pending.is_empty() && state.details.is_empty() && state.refused.is_empty());
}

/// A PUT 400 rejects only that book under Readest with no back-off and no
/// report; every other preset still fails the send as before.
#[test]
fn put_400_is_a_book_rejection_only_under_readest() {
    let t = setup(Some(Direction::Manual));
    t.use_readest();
    let b_path = t.file("b.epub");
    *lock(&t.opened) =
        Some(vec![opened("a", t.book.path.clone(), "/body/p[1]", 30), opened("b", b_path, "/body/p[2]", 20)]);
    lock(&t.fake.push_errors).insert("a.epub".into(), SyncError::Status(400));
    assert_eq!(t.sync_now(), Ok(()));
    let state = t.state();
    assert!(state.pending.is_empty());
    assert!(!state.pushed.contains_key("a") && state.pushed.contains_key("b"));
    assert!(state.refused.is_empty());
    lock(&t.fake.push_errors).clear();
    lock(&t.config).send = Direction::Automatic;
    let before = t.fake.requests().len();
    t.push("/body/p[3]");
    assert_eq!(
        t.fake.requests()[before..],
        ["GET a.epub", "PUT a.epub /body/p[3]", "GET a.epub"],
        "no back-off after a 400 rejection"
    );

    // Every book rejected with 400 is still not reported under Readest.
    let t = setup(Some(Direction::Manual));
    t.use_readest();
    lock(&t.fake.push_errors).insert("a.epub".into(), SyncError::Status(400));
    t.push("/body/p[1]");
    assert_eq!(t.sync_now(), Ok(()));
    assert!(t.state().pending.is_empty() && t.state().refused.is_empty());
    assert_eq!(t.service.status().last.unwrap().1, Ok(()));

    // Other presets keep today's behaviour: the send fails, backs off and
    // keeps the book pending.
    let t = setup(Some(Direction::Manual));
    lock(&t.fake.push_errors).insert("a.epub".into(), SyncError::Status(400));
    t.push("/body/p[1]");
    assert_eq!(t.sync_now(), Err(SyncError::Status(400)));
    assert!(t.state().pending.contains_key("a"));
    lock(&t.fake.push_errors).clear();
    lock(&t.config).send = Direction::Automatic;
    let before = t.fake.requests().len();
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests().len(), before, "backed off");
    t.service.end_backoff();
    t.service.wait_idle();
    assert_eq!(t.fake.requests()[before..], ["GET a.epub", "PUT a.epub /body/p[2]", "GET a.epub"]);
}

/// Under Readest a first push's read-back holding the position sent is done
/// and one holding another position is refused, whether details are on or
/// off; a read-back with no record drops the push without an error.
#[test]
fn readest_first_push_compares_the_read_back_position() {
    for details_on in [false, true] {
        for (name, kept_position) in [("ours", "/body/p[1]"), ("other", "/body/p[9]")] {
            let mut t = setup(Some(Direction::Automatic));
            t.use_readest();
            lock(&t.config).set_send_details(details_on);
            t.book.details = Details { title: "Dune".into(), ..Default::default() };
            if kept_position != "/body/p[1]" {
                *lock(&t.fake.linked) = Some(Remote {
                    position: Some(Position(kept_position.into())),
                    device: "Readest".into(),
                    device_id: "readest".into(),
                    timestamp: 500,
                    ..Default::default()
                });
            }
            t.push("/body/p[1]");
            assert_eq!(
                t.fake.requests(),
                ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"],
                "{name}, details {details_on}"
            );
            let state = t.state();
            assert!(state.pending.is_empty() && state.details.is_empty(), "{name}, details {details_on}");
            if kept_position == "/body/p[1]" {
                assert_eq!(state.pushed.get("a"), Some(&1000), "{name}, details {details_on}");
                assert!(state.refused.is_empty());
            } else {
                assert!(!state.pushed.contains_key("a"));
                let refused = &state.refused["a"];
                assert_eq!(refused.position.as_ref().map(|p| p.0.as_str()), Some("/body/p[9]"));
                assert!(crate::sync::fresh(refused, "KINDLE", None, 0), "the open offers it");
            }
        }
    }

    // A first push whose read-back is 404 (no record) drops the push with no
    // error and no back-off.
    let mut t = setup(Some(Direction::Manual));
    t.use_readest();
    t.book.details = Details { filename: "a.epub".into(), ..Default::default() };
    *lock(&t.fake.forget) = true;
    t.push("/body/p[1]");
    assert_eq!(t.sync_now(), Ok(()));
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    let state = t.state();
    assert!(state.pending.is_empty() && state.details.is_empty());
    assert!(!state.pushed.contains_key("a") && state.refused.is_empty());
    *lock(&t.fake.forget) = false;
    lock(&t.config).send = Direction::Automatic;
    let before = t.fake.requests().len();
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests()[before..], ["GET a.epub", "PUT a.epub /body/p[2]", "GET a.epub"]);
}

/// Under Readest a record pulled at or after the PUT answer is read back:
/// our position there is done, another is NotKept and kept pending.
#[test]
fn readest_reads_back_when_the_old_record_is_at_or_after_the_put_answer() {
    for (kept_position, done) in [("/body/p[1]", true), ("/body/p[9]", false)] {
        let t = setup(Some(Direction::Manual));
        t.use_readest();
        lock(&t.fake.records).insert(
            "a.epub".into(),
            Remote {
                position: Some(Position(kept_position.into())),
                percent: Some(0.5),
                device: "Readest".into(),
                device_id: "readest".into(),
                timestamp: 5000,
                ..Default::default()
            },
        );
        *lock(&t.stored) = Some(Seen {
            timestamp: 5000,
            device_id: "readest".into(),
            position: Some(Position(kept_position.into())),
            ..Default::default()
        });
        t.push("/body/p[1]");
        let result = t.sync_now();
        assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
        let state = t.state();
        if done {
            assert_eq!(result, Ok(()), "holding our position is sent");
            assert!(state.pending.is_empty() && state.details.is_empty());
            assert_eq!(state.pushed.get("a"), Some(&5000));
        } else {
            assert_eq!(result, Err(SyncError::NotKept), "holding another is NotKept");
            assert!(state.pending.contains_key("a"));
            assert!(!state.pushed.contains_key("a") && state.refused.is_empty());
        }
    }
}

/// Readest can link our copy to its own after our first push and keep its
/// position while answering the current time: the record then holds another
/// position than ours under an older time, and is offered, not overwritten.
#[test]
fn a_position_readest_kept_after_an_accepted_push_is_offered_and_stops_the_next_send() {
    let t = setup(Some(Direction::Automatic));
    t.use_readest();
    t.push("/body/p[1]");
    t.push("/body/p[2]");
    assert_eq!(t.state().pushed.get("a"), Some(&2000));
    let theirs = Remote {
        position: Some(Position("/body/p[9]".into())),
        device: "Readest".into(),
        device_id: "readest".into(),
        timestamp: 1500,
        ..Default::default()
    };
    lock(&t.fake.records).insert("a.epub".into(), theirs);

    t.pull(Trigger::Open);
    let replies = t.service.take_replies();
    let [Reply::Pulled { remote: Some(remote), pushed, .. }] = &replies[..] else {
        panic!("one pull reply");
    };
    assert!(crate::sync::fresh(remote, "KINDLE", None, *pushed), "the open offers it");

    let before = t.fake.requests().len();
    t.push("/body/p[3]");
    assert_eq!(t.fake.requests()[before..], ["GET a.epub"], "not written over");
    assert!(t.state().refused.contains_key("a"));
}

/// Readest saves the top of its own page when a book opens there. At or just
/// behind what we sent last, to any server, or are sending, that is our own
/// position: it neither stops a send nor is offered. Any other still is.
#[test]
fn readests_copy_of_our_position_does_not_stop_a_send() {
    let at = |p: u32| format!("/body/DocFragment[1]/body/p[{p}]/text().0");
    for (name, last, device, theirs, sending, sent) in [
        ("just behind the last send", Some(20), "readest", 18, 60, true),
        ("at the last send", Some(20), "readest", 20, 60, true),
        ("just behind this one", None, "readest", 58, 60, true),
        ("far behind", Some(20), "readest", 2, 60, false),
        ("ahead", Some(20), "readest", 22, 60, false),
        ("another device", Some(20), "PHONE", 18, 60, false),
    ] {
        let t = setup(Some(Direction::Automatic));
        let opf = r#"<package><manifest><item id="c" href="c.xhtml"/></manifest><spine><itemref idref="c"/></spine></package>"#;
        let chapter = format!("<html><body>{}</body></html>", format!("<p>{}</p>", "x".repeat(1000)).repeat(70));
        crate::library::epub::tests::fixture(&t.book.path, opf, &[("OPS/c.xhtml", chapter.as_bytes())]).unwrap();
        // The last send went to another server.
        if let Some(last) = last {
            t.push(&at(last));
        }
        if device == "readest" {
            t.use_readest();
        }
        t.record(device, 5000);
        lock(&t.fake.records).get_mut("a.epub").unwrap().position = Some(Position(at(theirs)));
        *lock(&t.fake.clock) = 6000;
        if last.is_some() {
            t.pull(Trigger::Open);
            let replies = t.service.take_replies();
            let [Reply::Pulled { remote: Some(remote), pushed, .. }] = &replies[..] else { panic!("one pull reply") };
            assert_eq!(crate::sync::fresh(remote, "KINDLE", None, *pushed), !sent, "{name}: offered");
        }
        t.push(&at(sending));
        let put = format!("PUT a.epub {}", at(sending));
        assert_eq!(t.fake.requests().contains(&put), sent, "{name}: sent");
        assert_eq!(t.service.stopped("a"), !sent, "{name}: stopped");
    }
}

/// Switching logins and back keeps Readest's `pushed`, so our own older
/// record isn't offered and a pending push isn't refused.
#[test]
fn switching_login_and_back_keeps_readests_pushed_timestamp() {
    let t = setup(Some(Direction::Automatic));
    t.use_readest();
    t.push("/body/p[1]");
    assert_eq!(t.fake.requests(), ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"]);
    assert_eq!(t.state().pushed.get("a"), Some(&1000));
    let record = lock(&t.fake.records)["a.epub"].clone();
    assert_eq!((record.device_id.as_str(), record.device.as_str()), ("readest", "Readest"));

    lock(&t.config).preset = Preset::Other;
    t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
    t.service.wait_idle();
    assert!(t.state().pushed.is_empty(), "parked for the other login");

    t.use_readest();
    t.service.send(Job::Pull { book: t.book.clone(), generation: 1, trigger: Trigger::Open, battery: None });
    t.service.wait_idle();
    let replies = t.service.take_replies();
    let [Reply::Pulled { remote: Some(remote), pushed, .. }] = &replies[..] else {
        panic!("one pull reply");
    };
    assert_eq!(*pushed, 1000, "pushed restored");
    assert_eq!(remote.timestamp, 1000);
    assert!(!crate::sync::fresh(remote, "KINDLE", None, *pushed), "our own older record isn't offered");

    let before = t.fake.requests().len();
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests()[before..], ["GET a.epub", "PUT a.epub /body/p[2]"]);
    let state = t.state();
    assert!(state.pending.is_empty() && state.refused.is_empty());
    assert_eq!(state.pushed.get("a"), Some(&2000));
}
