//! The `verso-sync` thread behind `Store::sync()`: the only owner of
//! `sync-state.json` and `sync-clippings.json` (highlights: `clippings`,
//! below this module) and the only place that talks to the server. The UI
//! only sends [`Job`]s and drains [`Reply`]s; it never waits. Only exit
//! waits, briefly ([`Service::quit`]), so the page quitting
//! queued ([`Job::Queue`]) is saved for the next launch to send.
//!
//! - A push is queued in `pending` first (the newest position per book), then
//!   sent when a request may go out. Every send reads the server's record
//!   first and drops the push when [`may_push`] finds a newer position
//!   from another device; the next open offers that position instead. A send to
//!   a key that had no record reads the record back. Finding none is
//!   `NotKept` (the server answered but kept nothing, as under another
//!   login): the book stays pending, like an unreadable record; under
//!   Readest it drops the push instead (Readest kept its own position
//!   without an XPointer). With the book's details, a server may link the
//!   key to another copy's record and keep that one, which is then
//!   remembered like a refusal (below) and not as ours; under Readest the
//!   read-back compares positions instead (the position sent is ours, any
//!   other is refused). Under Readest a send whose earlier record's
//!   timestamp is at or after the PUT's answer also reads back: our
//!   position there means sent, anything else is `NotKept`. A Readest record
//!   holding another position than the one last sent counts as new whatever
//!   its time ([`State::pushed_for`]), unless it is at or just behind that
//!   one or the one being sent ([`READEST_ECHO`]): Readest saves the top of
//!   its own page when a book opens there, so that is our position back.
//! - A refused page is dropped from `pending`, and the reader sends it again
//!   once its offer is dealt with ([`Service::stopped`]).
//! - Pending positions go out with the open book first, then newest first.
//!   A `PUT` the server rejects with 404 or 422 (a book BookOrbit doesn't
//!   have), or 400 under Readest, drops only that book; the rest still go,
//!   nothing backs off, and BookOrbit and Readest don't report it when
//!   every book was rejected. A book whose record can't be read is skipped
//!   the same way but stays pending; *Sync now* reports it only when no book
//!   went through. So is a 409: Komga holds two copies of the book and can't
//!   tell which is meant.
//! - Readest takes EPUB books only ([`Config::takes`]): pulls, pushes,
//!   backfill and wake sends skip a book it doesn't take, so PDFs and comics
//!   cost no request; a pending PDF or comic found under Readest is dropped
//!   silently with its details.
//! - A login's first *Sync now* that reaches the server backfills: it queues
//!   every opened syncable book the server takes from `library.json` and
//!   `books/<id>.json` (`Hooks::opened_books`, read once) that isn't pending
//!   or pushed yet, and sets `backfilled`. An empty library index leaves it
//!   unset.
//! - The record that stopped a send is remembered (`refused`) and offered
//!   when an open or wake doesn't reach the server (checking off, offline,
//!   back-off, battery, the 401 stop, a book it can't name), without the
//!   network. It is dropped once seen or older than our last push, when our
//!   push for the book goes through, when a check gets any other record or
//!   none, and with the login.
//! - *Sync now* first queues the open book's page on screen, which the
//!   reader hands over (`Service::set_page`) whenever a new one reaches the
//!   screen, moved since the open or not: the user asked to send it. Its
//!   send reads the server first like any other, so a record from another
//!   device that we haven't seen stops it and the check offers that.
//! - **Off** does nothing. Checking and sending are each Automatic or
//!   Manual: Manual waits for *Sync now* (pushes still queue), Automatic
//!   pulls or sends on its triggers. Automatic checking asks at an open or
//!   a wake only while that moment's toggle (`check_on_open`,
//!   `check_on_wake`) is on.
//! - Network errors back off (1, 5, 15 min, or the server's longer
//!   `Retry-After`, at most an hour)
//!   and keep `pending`; when the back-off ends the thread retries a flush,
//!   or the open book's check if its open or wake check failed (with the
//!   flush's sends).
//!   A 401 stops automatic sync until the login changes. *Sync now* tries
//!   regardless of both.
//! - Whether a request may go out, and whether to hold Wi-Fi for it, is the
//!   [`Reach`] hook's call, made from the job's [`Trigger`] and the
//!   [`WifiRule`] setting ([`reach`] on the device): in Automatic Wi-Fi mode,
//!   opening, waking and closing hold Wi-Fi and wait for a network when the
//!   rule allows it; *Sync now* always holds; everything else goes out only
//!   over Wi-Fi that's already connected. A wake's pull also sends what is
//!   pending while sending is Automatic, whether or not it checks.
//! - Sleep's send gets [`SLEEP_SEND`] in all, and its network errors don't
//!   back off: sleep is turning Wi-Fi off, and the wake's pull should go.
//!   Highlights go last, so at sleep they often meet Wi-Fi already off (on a
//!   PW6, loading a 3,000-highlight book alone takes about 1.5 s): they stay
//!   due and the wake's send carries them.
//! - Replies to a pull carry the reader's open generation, so the reader
//!   drops answers for a book it has since closed. *Sync now* and *Test
//!   connection* are asked through [`Service::ask`] and answered by id, so
//!   Settings and the Top Drawer each take only their own answer; they are
//!   answered whatever the settings (Off answers an error). At most [`MAX_REPLIES`]
//!   wait to be taken: older ones nobody took are dropped.
//! - Readest sign-in and sign-out (`sign_in`) run before the Off, login and
//!   state gates. The Server page sends them through [`Service::sign_in`],
//!   [`Service::cancel_sign_in`], [`Service::sign_out`] and
//!   [`Service::forget_readest`], which set the step as they send the job so
//!   older queued jobs don't overwrite it; a sign-in or sign-out queued
//!   before a sleep doesn't start after it. Signing in holds Wi-Fi as *Sync
//!   now* does and polls on a deadline in the wait loop, 5 s slower after a
//!   429 or `slow_down` (at most 60 s) and never once quitting; an approved
//!   login is saved through `Hooks::save_readest` (its key revoked, best
//!   effort, if saving fails) and its step is read from `Shared` by the
//!   Server page (`Service::sign_in_step`). *Sign out anyway* clears the
//!   login locally with no network or Wi-Fi hold. Their failures never reach
//!   `outcome()` and change no sync back-off, `Status.last` or 401 stop;
//!   codes, keys, key ids, usernames and device codes are never logged.
//!
//! The address, username and key never go into the log.
use super::state::State;
use super::{
    Config, Details, Key, Local, Login, Preset, ReadestLogin, Remote, Seen, Server, SyncError, WifiRule, fresh,
    may_push, next_number,
};
use crate::document::Position;
use crate::lock::MutexExt;
use crate::platform::wifi::{self, Hold, Keeper, Link};
use crate::platform::{Battery, Waker};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

mod clippings;
mod sign_in;
pub use crate::sync::readest::Error as SignInError;
pub use sign_in::SignInStep;

/// Network errors wait this long before the next try, step by step.
const BACKOFF: [Duration; 3] = [Duration::from_secs(60), Duration::from_secs(5 * 60), Duration::from_secs(15 * 60)];
/// The longest `Retry-After` honoured: the header is the server's to set,
/// and a huge value would overflow `Instant` (an abort) or stop sync.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60 * 60);
/// How far behind our own position, in code points of the same chapter, a
/// Readest record still counts as that position: about one large page there.
const READEST_ECHO: u32 = 4000;
/// How long sleep's send may take, all requests together.
pub const SLEEP_SEND: Duration = Duration::from_secs(3);
/// Replies waiting to be taken; older ones are dropped (a pull for a book
/// since closed, an answer whose page was left).
const MAX_REPLIES: usize = 8;
/// How many completed books `flush` batches before writing `sync-state.json`.
const SAVE_BATCH: usize = 10;

/// Why a job runs. [`Reach`] decides from it whether a request may go out
/// and whether it may hold Wi-Fi on for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// A book opened.
    Open,
    /// The Kindle woke.
    Wake,
    /// A book closed.
    Close,
    /// The Kindle is going to sleep.
    Sleep,
    /// The position changed while reading.
    Reading,
    /// Wi-Fi joined a network.
    Joined,
    /// The back-off ended with positions still to send, or with the open
    /// book's check still due.
    Retry,
    /// *Sync now*.
    SyncNow,
}

/// The book a job is about.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub id: String,
    pub path: PathBuf,
    /// `BookState::sync_seen` as the reader knows it.
    pub seen: Option<Seen>,
    pub details: Details,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// Asks for the open book's record (checking Automatic only; otherwise,
    /// or when that fails, a remembered refusal answers); a wake's
    /// also sends what is pending (positions and highlights) while sending
    /// is Automatic. `generation` comes back with the reply. `battery`: the
    /// last reading, for whether Wi-Fi may be turned on.
    Pull { book: Book, generation: u64, trigger: Trigger, battery: Option<Battery> },
    /// Queues a position read here and, while sending is Automatic, sends
    /// what is pending.
    Push { book: Book, local: Local, trigger: Trigger, battery: Option<Battery> },
    /// Sends what is pending, positions and highlights (sending Automatic
    /// only). `battery` as for [`Job::Pull`].
    Flush { trigger: Trigger, battery: Option<Battery> },
    /// Queues a position without sending it: quitting can't wait for the
    /// network. The next send, after the next launch, takes it.
    Queue { book: Book, local: Local },
    /// Queues `page`, the open book's page on screen, sends what is pending, then asks for the
    /// open book's record, in Manual too. `id` comes back with the answer.
    /// `sleeps`: `Shared::sleeps` when it was asked; a sleep since then, even
    /// before the job starts, ends its highlights.
    SyncNow { id: u64, open: Option<(Book, u64)>, page: Option<Local>, sleeps: u64 },
    /// *Test connection*: checks the address and login (Manual too). A
    /// server that didn't take highlights is tried again after it.
    Check { id: u64 },
    /// Starts a Readest sign-in: fetches a code to scan or type and polls
    /// until it is approved, expired, cancelled or slept. Runs with sync Off
    /// and no login; a second one replaces the first. `sleeps`:
    /// `Shared::sleeps` when it was asked; a sleep since then stops it
    /// before it starts and leaves the step matching the saved login.
    SignIn { sleeps: u64 },
    /// Cancels a Readest sign-in under way and lets go of Wi-Fi. Leaves an
    /// approval that already saved its login signed in.
    CancelSignIn,
    /// Signs out of Readest: revokes `key_id` on Readest, then clears the
    /// saved login. A 404 counts as already revoked. Runs with sync Off and
    /// no login. `sleeps` as for [`Job::SignIn`].
    SignOut { key_id: String, sleeps: u64 },
    /// *Sign out anyway*: clears the saved Readest login locally, with no
    /// network and no Wi-Fi hold. Runs with sync Off and no login.
    ForgetReadest,
    /// The highlights of the book with this id changed and are saved. Marks
    /// it to send, with no network; taken with sync Off too, so they go
    /// once it is on.
    Annotated { book: String },
    /// *Send highlights* was turned on (after the setting is saved):
    /// highlights from before go with the next sends.
    HighlightsOn,
}

/// What Settings or the Top Drawer asks for; [`Service::ask`] sends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    SyncNow,
    Check,
}

/// Who asked, so a rebuilt Settings page finds its own question again
/// ([`Service::waiting`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    Settings,
    Drawer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// The server's record of the open book. `pushed` is our last push's
    /// timestamp and `ours` this device's id, for [`super::offer`].
    Pulled { generation: u64, id: String, remote: Option<Remote>, pushed: u64, ours: String },
    /// *Sync now* or *Test connection* `id` finished.
    Answered { id: u64, result: Result<(), SyncError> },
}

/// How the last request ended, for Settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// Unix seconds and the outcome.
    pub last: Option<(u64, Result<(), SyncError>)>,
    /// The login and server `last` was for: another's result isn't shown.
    pub last_login: Option<Login>,
    /// The login a 401 answered: automatic sync waits until it changes.
    pub stopped: Option<Login>,
    /// The account ([`Login::account`]) whose server has no clippings API.
    pub clippings_unsupported: Option<String>,
}
impl Status {
    /// A 401 stopped automatic sync for `config`'s login (a changed login
    /// lifts it before any request goes out).
    pub fn stopped_for(&self, config: &Config) -> bool {
        self.stopped.as_ref() == Some(&config.login())
    }

    /// `config`'s server doesn't take highlights, as far as the last send
    /// showed.
    pub fn clippings_unsupported_for(&self, config: &Config) -> bool {
        self.clippings_unsupported.as_ref().is_some_and(|account| *account == config.login().account())
    }

    /// How the last request with `config`'s login and server ended.
    pub fn last_for(&self, config: &Config) -> Option<&(u64, Result<(), SyncError>)> {
        self.last.as_ref().filter(|_| self.last_login.as_ref() == Some(&config.login()))
    }
}

/// No request may go out now: a pull is skipped and a push stays pending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offline;

/// Whether a request may go out for a job, and the Wi-Fi hold to keep
/// while it runs (Automatic Wi-Fi). Runs on `verso-sync` and may wait.
pub type Reach = dyn Fn(Trigger, Option<Battery>, WifiRule) -> Result<Option<Hold>, Offline> + Send;
/// Builds the server for a configuration and this device's id; each
/// request gives up after the duration (None: the adapter's own).
pub(crate) type MakeServer = dyn Fn(&Config, &str, Option<Duration>) -> Box<dyn Server> + Send;
/// A book's `sync_seen` by id.
pub(crate) type ReadSeen = dyn Fn(&str) -> Option<Seen> + Send;

/// A previously opened syncable book, for the first *Sync now* backfill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenedBook {
    pub id: String,
    pub path: PathBuf,
    pub local: Local,
    pub details: Details,
}

/// What the service asks of the rest of Verso; tests replace it.
pub(crate) struct Hooks {
    /// `Settings::progress_sync` now.
    pub config: Box<dyn Fn() -> Config + Send>,
    /// The server for a configuration and this device's id.
    pub server: Box<MakeServer>,
    pub reach: Box<Reach>,
    /// `BookState::sync_seen` from `books/<id>.json`, for pending pushes
    /// sent with no reader around.
    pub seen: Box<ReadSeen>,
    /// Previously opened syncable books from `library.json` and
    /// `books/<id>.json`. `None` when the library index is empty.
    pub opened_books: Box<dyn Fn() -> Option<Vec<OpenedBook>> + Send>,
    /// Each available library book's file by id, to name again a pending
    /// book whose key no longer holds.
    pub book_paths: Box<dyn Fn() -> HashMap<String, PathBuf> + Send>,
    /// Saves Readest's login in settings.json, or clears it when the login
    /// is empty: through `Store::update_settings` in the app, serialized
    /// with other writers and off the UI thread. False when it couldn't be
    /// saved.
    pub save_readest: Box<dyn Fn(ReadestLogin) -> bool + Send>,
    /// Readest's API root; tests point it at a local server.
    pub readest_base: Box<dyn Fn() -> String + Send>,
    /// Now, for sign-in polling and expiry deadlines; tests use a fake clock.
    pub clock: Box<dyn Fn() -> Instant + Send + Sync>,
    pub highlights: clippings::Hooks,
}

enum Message {
    Job(Box<Job>),
    /// A sign-in action from `Service`: `call` is the newest action's
    /// number and `sleeps` the count when it was asked.
    SignIn {
        call: u64,
        sleeps: u64,
        job: Box<Job>,
    },
    /// Answers once every job before it has run.
    Ping(mpsc::Sender<()>),
    /// The device is going to sleep: cancels a Readest sign-in and lets go
    /// of its Wi-Fi hold.
    Sleep,
    /// The sign-in polling or expiry deadline is due (tests wake the loop
    /// after moving their fake clock).
    #[cfg(test)]
    SignInTick,
    /// The back-off ends now.
    #[cfg(test)]
    Retry,
}

#[derive(Default)]
struct Shared {
    replies: VecDeque<Reply>,
    /// Questions sent and not answered yet.
    asked: Vec<(u64, Asker, Ask)>,
    next_id: u64,
    waker: Option<Waker>,
    status: Status,
    /// The book the reader has open, and its open generation, for *Sync
    /// now* from Settings or the Top Drawer.
    open: Option<(Book, u64)>,
    /// The open's page on screen, with that open's generation, for *Sync
    /// now*.
    page: Option<(u64, Local)>,
    /// Books whose last send a newer record stopped, until the next one is
    /// queued.
    stopped: HashSet<String>,
    /// Verso is quitting: sending highlights stops for the jobs behind it.
    quitting: bool,
    /// How many times the device went to sleep: each ends *Sync now*'s
    /// highlights, and stops a queued Readest sign-in or sign-out.
    sleeps: u64,
    /// What the Server page shows for Readest signing in or out.
    sign_in: SignInStep,
    /// The newest Readest sign-in action asked for; older queued jobs don't
    /// change `sign_in`.
    sign_in_call: u64,
}

/// The handle in `Store`. Dropping it ends the thread after its job.
pub struct Service {
    jobs: Mutex<Option<mpsc::Sender<Message>>>,
    shared: Arc<Mutex<Shared>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock_unpoisoned()
}

/// Saves Readest's login through `Store::update_settings`, serialized with
/// the UI's settings writes, so a stale copy never overwrites other edits and
/// the cached settings the UI reads change with it. Call on `verso-sync`, not
/// the UI thread, and with no sync lock held across the write.
fn save_readest_login(store: &crate::store::Store, login: ReadestLogin) -> bool {
    match store.update_settings(|settings| settings.progress_sync.readest = login) {
        Ok(_) => true,
        Err(e) => {
            log::error!("saving the Readest login: {e:#}");
            false
        }
    }
}

impl Service {
    /// The service for the device. `store` is a clone without the service
    /// handles, so the thread holds no cycle back to it.
    pub fn new(store: crate::store::Store, wifi: Arc<Keeper>) -> Arc<Self> {
        let path = State::path(&store.root());
        let books = store.clone();
        let library = store.clone();
        let paths = store.clone();
        let login_store = store.clone();
        let highlights = clippings::Hooks::new(&store);
        let hooks = Hooks {
            config: Box::new(move || store.settings().progress_sync),
            server: Box::new(|config, device_id, total| {
                Box::new(match total {
                    Some(total) => super::kosync::Kosync::bounded(config, device_id, total),
                    None => super::kosync::Kosync::new(config, device_id),
                })
            }),
            reach: Box::new(move |trigger, battery, rule| {
                reach(&wifi, &wifi::link, wifi::CONNECT_WAIT, trigger, battery, rule)
            }),
            seen: Box::new(move |id| books.book(id).sync_seen),
            opened_books: Box::new(move || opened_books(&library)),
            book_paths: Box::new(move || book_paths(&paths)),
            save_readest: Box::new(move |login| save_readest_login(&login_store, login)),
            readest_base: Box::new(|| super::kosync::READEST_SERVER.to_owned()),
            clock: Box::new(Instant::now),
            highlights,
        };
        Arc::new(Self::with(path, hooks))
    }

    pub(crate) fn with(path: PathBuf, hooks: Hooks) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = mpsc::channel();
        let thread_shared = shared.clone();
        let spawned = std::thread::Builder::new().name("verso-sync".into()).spawn(move || {
            let worker = Worker::new(path, hooks, thread_shared, rx);
            worker.publish_highlights();
            worker.run()
        });
        let jobs = match spawned {
            Ok(_) => Some(tx),
            Err(e) => {
                log::error!("starting progress sync: {e}");
                None
            }
        };
        Self { jobs: Mutex::new(jobs), shared }
    }

    /// Sends `job`; false when the thread isn't running.
    pub fn send(&self, job: Job) -> bool {
        lock(&self.jobs).as_ref().is_some_and(|tx| tx.send(Message::Job(Box::new(job))).is_ok())
    }

    /// Sends a sign-in action while recording `call` and showing `step`
    /// (if any) before the worker can publish anything for it. False when
    /// the thread isn't running, leaving the step as it was.
    fn send_sign_in_action(&self, step: Option<SignInStep>, job: impl FnOnce(u64) -> Job) -> bool {
        let mut shared = lock(&self.shared);
        let call = shared.sign_in_call + 1;
        let sleeps = shared.sleeps;
        let job = job(sleeps);
        let sent = lock(&self.jobs)
            .as_ref()
            .is_some_and(|tx| tx.send(Message::SignIn { call, sleeps, job: Box::new(job) }).is_ok());
        if !sent {
            return false;
        }
        shared.sign_in_call = call;
        let waker = match step {
            Some(step) if shared.sign_in != step => {
                shared.sign_in = step;
                shared.waker.clone()
            }
            _ => None,
        };
        drop(shared);
        if let Some(waker) = waker {
            waker.wake();
        }
        true
    }

    /// Asks Readest for a sign-in code and polls until it ends. Shows
    /// `Waiting` as it sends the job; false when the thread isn't running.
    pub fn sign_in(&self) -> bool {
        self.send_sign_in_action(Some(SignInStep::Waiting), |sleeps| Job::SignIn { sleeps })
    }

    /// Cancels a Readest sign-in under way; false when the thread isn't
    /// running.
    pub fn cancel_sign_in(&self) -> bool {
        self.send_sign_in_action(None, |_| Job::CancelSignIn)
    }

    /// Signs out of Readest by revoking `key_id`. Shows `SigningOut` as it
    /// sends the job; false when the thread isn't running.
    pub fn sign_out(&self, key_id: String) -> bool {
        self.send_sign_in_action(Some(SignInStep::SigningOut), |sleeps| Job::SignOut { key_id, sleeps })
    }

    /// *Sign out anyway*: clears the saved Readest login locally; false when
    /// the thread isn't running.
    pub fn forget_readest(&self) -> bool {
        self.send_sign_in_action(None, |_| Job::ForgetReadest)
    }

    /// Called when a reply is ready to take.
    pub fn set_waker(&self, waker: Waker) {
        lock(&self.shared).waker = Some(waker);
    }

    /// The pull replies, oldest first; answers stay for [`Self::answer`].
    pub fn take_pulls(&self) -> Vec<Reply> {
        let mut shared = lock(&self.shared);
        let (taken, rest) =
            std::mem::take(&mut shared.replies).into_iter().partition(|r| matches!(r, Reply::Pulled { .. }));
        shared.replies = rest;
        taken.into()
    }

    /// Sends *Sync now* (with the reader's open book and its unsent page) or *Test connection*
    /// for `asker`; returns the id its answer comes back with.
    pub fn ask(&self, asker: Asker, ask: Ask) -> u64 {
        let (id, open, page, sleeps) = {
            let mut shared = lock(&self.shared);
            shared.next_id += 1;
            let id = shared.next_id;
            shared.asked.push((id, asker, ask));
            let open = shared.open.clone();
            let page = match ask {
                Ask::SyncNow => shared.page.clone().filter(|(g, _)| open.as_ref().is_some_and(|(_, o)| o == g)),
                Ask::Check => None,
            };
            (id, open, page.map(|(_, local)| local), shared.sleeps)
        };
        let sent = match ask {
            Ask::SyncNow => self.send(Job::SyncNow { id, open, page, sleeps }),
            Ask::Check => self.send(Job::Check { id }),
        };
        if !sent {
            let error = SyncError::Network("progress sync didn't start".into());
            answer(&self.shared, Reply::Answered { id, result: Err(error) });
        }
        id
    }

    /// `asker`'s newest question still waiting for its answer, so a page
    /// rebuilt for a turn or a new font keeps waiting for it.
    pub fn waiting(&self, asker: Asker) -> Option<(u64, Ask)> {
        let shared = lock(&self.shared);
        shared.asked.iter().rev().find(|(_, from, _)| *from == asker).map(|&(id, _, ask)| (id, ask))
    }

    /// Takes question `id`'s answer: None while it is on its way. One
    /// dropped unanswered (too many waiting) answers that it was lost.
    pub fn answer(&self, id: u64) -> Option<Result<(), SyncError>> {
        let mut shared = lock(&self.shared);
        let found =
            shared.replies.iter().position(|r| matches!(r, Reply::Answered { id: answered, .. } if *answered == id));
        match found.and_then(|i| shared.replies.remove(i)) {
            Some(Reply::Answered { result, .. }) => Some(result),
            _ if shared.asked.iter().any(|(asked, ..)| *asked == id) => None,
            _ => Some(Err(SyncError::Network("the answer was lost".into()))),
        }
    }

    /// The reader opened a book that syncs, or learned its `sync_seen`.
    pub fn set_open(&self, book: Book, generation: u64) {
        lock(&self.shared).open = Some((book, generation));
    }

    /// The reader closed the open with `generation`.
    pub fn closed(&self, generation: u64) {
        let mut shared = lock(&self.shared);
        shared.open.take_if(|(_, open)| *open == generation);
        shared.page.take_if(|(open, _)| *open == generation);
    }

    /// The open with `generation` shows `page`, for *Sync now*. Only pages
    /// that reached the screen.
    pub fn set_page(&self, generation: u64, page: Local) {
        lock(&self.shared).page = Some((generation, page));
    }

    /// A newer record stopped the last send of book `id`, so the server
    /// doesn't have that page.
    pub fn stopped(&self, id: &str) -> bool {
        lock(&self.shared).stopped.contains(id)
    }

    /// The book the reader has open, for [`Job::SyncNow`].
    pub fn open(&self) -> Option<(Book, u64)> {
        lock(&self.shared).open.clone()
    }

    #[cfg(test)]
    pub fn take_replies(&self) -> Vec<Reply> {
        lock(&self.shared).replies.drain(..).collect()
    }

    pub fn status(&self) -> Status {
        lock(&self.shared).status.clone()
    }

    /// What the Server page shows for Readest signing in or out. Changes
    /// wake the page like replies do.
    pub fn sign_in_step(&self) -> SignInStep {
        lock(&self.shared).sign_in.clone()
    }

    #[cfg(test)]
    pub(crate) fn set_status(&self, status: Status) {
        lock(&self.shared).status = status;
    }

    /// Sends the sign-in deadline tick without waiting (tests that hold a
    /// poll request open).
    #[cfg(test)]
    pub(crate) fn nudge_sign_in(&self) {
        if let Some(jobs) = lock(&self.jobs).as_ref() {
            let _ = jobs.send(Message::SignInTick);
        }
    }

    /// Lets the wait loop act on its sign-in deadlines after a test moved
    /// the fake clock.
    #[cfg(test)]
    pub(crate) fn tick_sign_in(&self) {
        self.nudge_sign_in();
        self.wait_idle();
    }

    /// Ends the back-off as its timer would.
    #[cfg(test)]
    pub(crate) fn end_backoff(&self) {
        if let Some(jobs) = lock(&self.jobs).as_ref() {
            let _ = jobs.send(Message::Retry);
        }
    }

    /// The device is going to sleep: *Sync now*'s highlights end after the
    /// request under way and let go of Wi-Fi (what is left stays due), and
    /// a Readest sign-in is cancelled.
    pub fn sleeping(&self) {
        lock(&self.shared).sleeps += 1;
        if let Some(jobs) = lock(&self.jobs).as_ref() {
            let _ = jobs.send(Message::Sleep);
        }
    }

    #[cfg(test)]
    pub(crate) fn sleeps(&self) -> u64 {
        lock(&self.shared).sleeps
    }

    /// For exit: stops sending highlights after the request under way (what
    /// is left stays due), then waits like [`Self::wait_idle_for`].
    pub fn quit(&self, timeout: Duration) -> bool {
        lock(&self.shared).quitting = true;
        self.wait_idle_for(timeout)
    }

    /// Waits up to `timeout` until every job sent before has run, all of a
    /// *Sync now*'s highlights included; false when one still runs (a
    /// request waiting on the network).
    pub fn wait_idle_for(&self, timeout: Duration) -> bool {
        let (tx, rx) = mpsc::channel();
        if !lock(&self.jobs).as_ref().is_some_and(|jobs| jobs.send(Message::Ping(tx)).is_ok()) {
            return true;
        }
        rx.recv_timeout(timeout).is_ok()
    }

    /// Waits until every job sent before has run.
    #[cfg(test)]
    pub(crate) fn wait_idle(&self) {
        self.wait_idle_for(Duration::from_secs(10));
    }
}

/// Whether a job may reach the server now, and the Wi-Fi hold to keep while
/// it runs. In Automatic Wi-Fi mode, opening, waking and closing hold Wi-Fi
/// and wait up to `wait` for a network when `rule` allows it (`BatteryN`
/// holds when charging, at N% or more, or when the level is unknown); *Sync
/// now* holds it whatever the battery, as a lookup does. Otherwise Wi-Fi
/// must be connected already. Waits, so `verso-sync` only.
pub(crate) fn reach(
    keeper: &Keeper,
    link: &dyn Fn() -> anyhow::Result<Link>,
    wait: Duration,
    trigger: Trigger,
    battery: Option<Battery>,
    rule: WifiRule,
) -> Result<Option<Hold>, Offline> {
    let allowed = match rule {
        WifiRule::Never => false,
        WifiRule::Battery10 => battery.is_none_or(|b| b.charging || b.percent >= 10),
        WifiRule::Battery20 => battery.is_none_or(|b| b.charging || b.percent >= 20),
        WifiRule::Battery30 => battery.is_none_or(|b| b.charging || b.percent >= 30),
        WifiRule::Always => true,
    };
    let holds = match trigger {
        Trigger::Open | Trigger::Wake | Trigger::Close => allowed,
        Trigger::SyncNow => true,
        Trigger::Sleep | Trigger::Reading | Trigger::Joined | Trigger::Retry => false,
    };
    if holds && keeper.auto() {
        let hold = keeper.hold("progress sync");
        return match hold.wait_connected(wait) {
            Ok(()) => Ok(Some(hold)),
            Err(e) => {
                log::info!("sync: no Wi-Fi ({e:?})");
                Err(Offline)
            }
        };
    }
    match link() {
        Ok(Link::Connected) => Ok(None),
        Ok(_) => Err(Offline),
        Err(e) => {
            log::warn!("sync: reading Wi-Fi state: {e:#}");
            Err(Offline)
        }
    }
}

/// Network errors in a row and when the next try may go.
#[derive(Debug, Default)]
struct Backoff {
    failures: usize,
    until: Option<Instant>,
}
impl Backoff {
    fn blocked(&self, now: Instant) -> bool {
        self.until.is_some_and(|until| now < until)
    }
    /// `retry_after`: the server's wish, which may lengthen the step up to
    /// [`MAX_RETRY_AFTER`] but never shorten it (a `0` would retry in a loop).
    fn fail(&mut self, now: Instant, retry_after: Option<Duration>) {
        let step = BACKOFF[self.failures.min(BACKOFF.len() - 1)];
        self.failures += 1;
        self.until = Some(now + retry_after.map_or(step, |wish| wish.clamp(step, MAX_RETRY_AFTER.max(step))));
    }
    fn succeed(&mut self) {
        *self = Self::default();
    }
}

/// `sync-state.json`, or None (logged) when it can't be read.
fn load_state(path: &Path) -> Option<State> {
    State::load(path).map_err(|e| log::warn!("sync: {e:#}; reading it again before the next job")).ok()
}

/// An error for the log. A network error's text names no server
/// (`FetchError::reason`), so it says why the server couldn't be reached.
fn loggable(e: &SyncError) -> String {
    match e {
        SyncError::Network(why) => format!("couldn't reach the server: {why}"),
        other => other.to_string(),
    }
}

/// A Sync now or Test connection answer for the log.
fn result_label(result: &Result<(), SyncError>) -> String {
    result.as_ref().map_or_else(loggable, |()| "ok".into())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Queues `reply` (dropping the oldest past [`MAX_REPLIES`]) and wakes the UI.
fn answer(shared: &Mutex<Shared>, reply: Reply) {
    let waker = {
        let mut shared = lock(shared);
        if let Reply::Answered { id, .. } = &reply {
            shared.asked.retain(|(asked, ..)| asked != id);
        }
        shared.replies.push_back(reply);
        if shared.replies.len() > MAX_REPLIES {
            shared.replies.pop_front();
        }
        shared.waker.clone()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
}

/// The files of the library's available books, by id (the first of a
/// duplicate id).
pub(crate) fn book_paths(store: &crate::store::Store) -> HashMap<String, PathBuf> {
    let mut paths = HashMap::new();
    for book in store.library().books {
        if book.available && !book.id.is_empty() {
            paths.entry(book.id).or_insert(book.path);
        }
    }
    paths
}

/// Reads previously opened syncable books from `library.json` and
/// `books/<id>.json`. Returns `None` when the library index is empty so a
/// backfill before the first scan doesn't mark `backfilled`.
pub(crate) fn opened_books(store: &crate::store::Store) -> Option<Vec<OpenedBook>> {
    let library = store.library();
    if library.books.is_empty() {
        return None;
    }
    let saved = store.book_state_ids();
    let mut seen_ids = HashSet::new();
    let mut opened = Vec::new();
    for book in library.books {
        if !book.available || book.id.is_empty() || !super::syncable(&book.path) {
            continue;
        }
        if !seen_ids.insert(book.id.clone()) {
            continue;
        }
        if saved.as_ref().is_some_and(|ids| !ids.contains(&book.id)) {
            continue;
        }
        let state = store.book(&book.id);
        if state.position.0.is_empty() {
            continue;
        }
        opened.push(OpenedBook {
            details: Details::of(&book.path, &book.metadata),
            id: book.id,
            path: book.path,
            // The percentage of the whole text, as the reader pushes it, not
            // the main-text one Home shows.
            local: Local { progress: state.raw_progress(), position: state.position, at: state.last_opened },
        });
    }
    Some(opened)
}

/// How sending one pending book ended without stopping the flush.
enum SendOutcome {
    /// Pushed, dropped, or already absent from `pending`.
    Done,
    /// Another device's position was kept.
    Refused,
    /// Server rejected `PUT` with 404 or 422, or 400 under Readest (e.g. a
    /// local-only book).
    Rejected(SyncError),
}

/// The thread's side: everything here lives on `verso-sync`.
struct Worker {
    path: PathBuf,
    state: State,
    /// `state` came from `sync-state.json`. Until it does (the file
    /// couldn't be read), jobs wait and nothing is saved.
    loaded: bool,
    hooks: Hooks,
    /// Built for this login and request timeout.
    server: Option<(Login, Option<Duration>, Box<dyn Server>)>,
    /// Sleep's send: requests stop at this moment.
    deadline: Option<Instant>,
    backoff: Backoff,
    /// The open generation whose open or wake check didn't reach the server
    /// (a network error or the back-off): the back-off's end checks again
    /// while that open lasts.
    check_due: Option<u64>,
    /// The login a 401 answered.
    stopped: Option<Login>,
    /// A position request in this job got a proper answer: what is wrong
    /// with a highlights answer isn't the login or a Wi-Fi login page.
    answered: bool,
    highlights: clippings::Highlights,
    /// *Sync now*'s highlights, set aside for the jobs that came meanwhile.
    rest: Option<clippings::Rest>,
    /// A Readest device-code sign-in waiting for approval. Its device code
    /// is a secret and stays only here in memory.
    sign_in: Option<sign_in::ActiveSignIn>,
    /// The login the last sync job ran under, so a changed one (including a
    /// new Readest key, which the account fingerprint leaves out) lifts the
    /// old login's back-off.
    last_login: Option<Login>,
    shared: Arc<Mutex<Shared>>,
    rx: mpsc::Receiver<Message>,
    /// A message `job_waiting` took from `rx`: the next to run.
    next: Option<Message>,
    /// Pings that came during a *Sync now*, answered once `rest` is done.
    pings: Vec<mpsc::Sender<()>>,
}

impl Worker {
    fn new(path: PathBuf, hooks: Hooks, shared: Arc<Mutex<Shared>>, rx: mpsc::Receiver<Message>) -> Self {
        let state = load_state(&path);
        let mut worker = Self {
            highlights: clippings::Highlights::new(&path),
            path,
            loaded: state.is_some(),
            state: state.unwrap_or_default(),
            hooks,
            server: None,
            deadline: None,
            backoff: Backoff::default(),
            check_due: None,
            stopped: None,
            answered: false,
            rest: None,
            sign_in: None,
            last_login: None,
            shared,
            rx,
            next: None,
            pings: Vec::new(),
        };
        worker.init_sign_in_step();
        worker
    }

    /// The current time's source (a fake clock in tests).
    fn now(&self) -> Instant {
        (self.hooks.clock)()
    }

    /// Whether a job waits behind the one running (or the handle is gone), or
    /// a Readest sign-in's poll or expiry is due, so *Sync now*'s highlights
    /// make way. Pings don't count: they wait for those highlights.
    fn job_waiting(&mut self) -> bool {
        if self.sign_in_deadline().is_some_and(|at| at <= self.now()) {
            return true;
        }
        while self.next.is_none() {
            match self.rx.try_recv() {
                Ok(Message::Ping(done)) => self.pings.push(done),
                Ok(message) => self.next = Some(message),
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => return true,
            }
        }
        true
    }

    fn run(mut self) {
        loop {
            if self.rest.is_none() {
                for done in self.pings.drain(..) {
                    let _ = done.send(());
                }
            }
            if self.cancel_sign_in_if_slept() {
                continue;
            }
            if self.cancel_sign_in_if_quitting() {
                continue;
            }
            let now = self.now();
            // A back-off with positions or highlights still to send or a
            // check due retries by itself. A check still due after the back-off
            // ended early (a successful Test connection) runs now.
            let retry = match self.backoff.until {
                Some(until) => {
                    let due = !self.state.pending.is_empty()
                        || self.check_due.is_some()
                        || self.highlights_due(&(self.hooks.config)());
                    due.then_some(until)
                }
                None => self.check_due.map(|_| now),
            };
            let retry_now = retry.is_some_and(|until| until <= now);
            // A Readest sign-in polls on its interval and ends at its
            // expiry, between other jobs.
            let sign_in_at = self.sign_in_deadline();
            let sign_in_now = sign_in_at.is_some_and(|at| at <= now);
            if !retry_now && !sign_in_now && self.rest.is_some() && !self.job_waiting() {
                self.resume_highlights();
                continue;
            }
            let message = match retry {
                _ if retry_now => Message::Job(Box::new(self.retry())),
                _ if sign_in_now => {
                    self.sign_in_due();
                    continue;
                }
                _ if self.next.is_some() => self.next.take().expect("just checked"),
                _ => match retry.into_iter().chain(sign_in_at).min() {
                    Some(until) => match self.rx.recv_timeout(until.saturating_duration_since(now)) {
                        Ok(message) => message,
                        // Recompute which deadline is due.
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    },
                    None => match self.rx.recv() {
                        Ok(message) => message,
                        Err(_) => break,
                    },
                },
            };
            match message {
                Message::Job(job) => self.job(*job),
                Message::SignIn { call, sleeps, job } => self.sign_in_action(*job, call, sleeps),
                Message::Ping(done) => {
                    self.cancel_sign_in_if_quitting();
                    let _ = done.send(());
                }
                Message::Sleep => self.sign_in_sleep(),
                #[cfg(test)]
                Message::SignInTick => self.sign_in_due(),
                #[cfg(test)]
                Message::Retry => {
                    let job = self.retry();
                    self.job(job);
                }
            }
        }
    }

    /// The job for the back-off's end: the open book's check when one is
    /// due for this open (it sends what is pending too), otherwise a flush.
    /// Neither holds Wi-Fi: the network the failed request joined is
    /// usually still up.
    fn retry(&mut self) -> Job {
        self.backoff.until = None;
        let open = lock(&self.shared).open.clone();
        match (self.check_due.take(), open) {
            (Some(due), Some((book, generation))) if due == generation => {
                Job::Pull { book, generation, trigger: Trigger::Retry, battery: None }
            }
            _ => Job::Flush { trigger: Trigger::Retry, battery: None },
        }
    }

    fn job(&mut self, job: Job) {
        // Before the gates: highlights made while sync is Off, or before
        // a login is set, still go later.
        self.load_highlights();
        match job {
            Job::Annotated { ref book } => return self.annotated(book),
            Job::HighlightsOn => return self.highlights_on(),
            // Before the Off, login and state gates.
            Job::SignIn { sleeps } => {
                let call = self.raw_sign_in_call();
                return self.sign_in_job(sleeps, call);
            }
            Job::CancelSignIn => {
                let call = self.raw_sign_in_call();
                return self.cancel_sign_in_job(call);
            }
            Job::SignOut { ref key_id, sleeps } => {
                let call = self.raw_sign_in_call();
                return self.sign_out_job(key_id, sleeps, call);
            }
            Job::ForgetReadest => {
                let sleeps = lock(&self.shared).sleeps;
                let call = self.raw_sign_in_call();
                return self.forget_readest_job(sleeps, call);
            }
            _ => {}
        }
        self.answered = false;
        let config = (self.hooks.config)();
        if let Err(error) = self.scope_login(&config) {
            // Settings and the Top Drawer wait for these.
            if let Job::SyncNow { id, .. } | Job::Check { id } = job {
                self.reply(Reply::Answered { id, result: Err(error) });
            }
            return;
        }
        match job {
            Job::Pull { book, generation, trigger, battery } => {
                // An open that has been replaced: its reply would be dropped
                // by the reader anyway, and reach may wait for Wi-Fi. (The
                // retry pull builds itself from `open`, so it still runs.)
                if lock(&self.shared).open.as_ref().is_some_and(|(open, g)| *g != generation || open.id != book.id) {
                    return;
                }
                // Each moment's own toggle; Manual checking ignores them.
                let toggle = match trigger {
                    Trigger::Open => config.check_on_open,
                    Trigger::Wake => config.check_on_wake,
                    _ => true,
                };
                let checks = config.takes(&book.path) && toggle && self.checks(&config);
                // A wake sends what is pending under the same hold, checking
                // or not: a sleep with Wi-Fi off left it waiting, as does a
                // retry's. Nothing pending holds no Wi-Fi.
                let sends = matches!(trigger, Trigger::Wake | Trigger::Retry)
                    && self.sends(&config)
                    && (!self.state.pending.is_empty() || self.highlights_due(&config));
                let blocked = self.backoff.blocked(Instant::now());
                // A check the back-off stops waits for its end. A trigger
                // that doesn't check keeps one already due.
                if checks {
                    self.check_due = blocked.then_some(generation);
                }
                // Reach only for a request: a pull answered from memory
                // holds no Wi-Fi.
                let wants = (checks || sends) && !blocked;
                let Some(_hold) = wants.then(|| (self.hooks.reach)(trigger, battery, config.wifi).ok()).flatten()
                else {
                    self.remembered(&book, generation);
                    return;
                };
                let replied = match checks.then(|| self.pull(&config, &book, generation)) {
                    Some(Ok(replied)) => replied,
                    Some(Err(e)) => {
                        // Right after a wake the network may not carry
                        // traffic yet: check again when the back-off ends.
                        if self.backoff.until.is_some()
                            && matches!(e, SyncError::Network(_) | SyncError::TooManyRequests { .. })
                        {
                            self.check_due = Some(generation);
                        }
                        self.remembered(&book, generation);
                        return;
                    }
                    None => false,
                };
                let sent = if sends { self.flush(&config, Some(&book)) } else { Ok(()) };
                // After the send, so a record that stopped this wake's own
                // send is offered now, not at the next open or wake.
                if !replied {
                    self.remembered(&book, generation);
                }
                if sends && clippings::went_through(&sent) {
                    self.send_highlights(&config, Some(&book.id));
                } else if replied {
                    self.backfill_highlights(&config);
                }
            }
            Job::Push { book, local, trigger, battery } => {
                if !self.queue(&config, &book, local) {
                    return;
                }
                if self.sends(&config) && !self.backoff.blocked(Instant::now()) {
                    let Ok(_hold) = (self.hooks.reach)(trigger, battery, config.wifi) else { return };
                    self.deadline = (trigger == Trigger::Sleep).then(|| Instant::now() + SLEEP_SEND);
                    if clippings::went_through(&self.flush(&config, Some(&book))) {
                        self.send_highlights(&config, Some(&book.id));
                    }
                    self.deadline = None;
                }
            }
            Job::Queue { book, local } => {
                self.queue(&config, &book, local);
            }
            Job::Flush { trigger, battery } => {
                let due = !self.state.pending.is_empty() || self.highlights_due(&config);
                if !due || !self.sends(&config) || self.backoff.blocked(Instant::now()) {
                    return;
                }
                let Ok(_hold) = (self.hooks.reach)(trigger, battery, config.wifi) else { return };
                let open = lock(&self.shared).open.as_ref().map(|(book, _)| book.clone());
                self.deadline = (trigger == Trigger::Sleep).then(|| Instant::now() + SLEEP_SEND);
                if clippings::went_through(&self.flush(&config, open.as_ref())) {
                    let open = open.as_ref().map(|book| book.id.as_str());
                    self.send_highlights(&config, open);
                }
                self.deadline = None;
            }
            Job::SyncNow { id, open, page, sleeps } => {
                // Queued first, so it waits in `pending` when offline.
                if let (Some((book, _)), Some(local)) = (&open, page) {
                    self.queue(&config, book, local);
                }
                let hold = (self.hooks.reach)(Trigger::SyncNow, None, config.wifi);
                // This one sends what an earlier one left. Its hold goes
                // after the new one is taken, so Wi-Fi stays on.
                self.rest = None;
                let result = match &hold {
                    Err(Offline) => Err(SyncError::Network("no Wi-Fi connection".into())),
                    Ok(_) => {
                        log::info!("sync: sync now: {}", config.login().log_label(&self.state.device_id));
                        self.backfill(&config);
                        self.sync_now(&config, open.as_ref())
                    }
                };
                log::info!("sync: sync now: {}", result_label(&result));
                // Answered before the highlights, which may take a while and
                // keep `hold` until they end.
                let reached = clippings::went_through(&result);
                self.reply(Reply::Answered { id, result });
                if reached {
                    self.recheck_highlights();
                    self.retry_refused_highlights();
                    let open = open.as_ref().map(|(book, _)| book.id.as_str());
                    self.sync_now_highlights(&config, open, sleeps, hold.ok().flatten());
                }
            }
            Job::Check { id } => {
                let hold = (self.hooks.reach)(Trigger::SyncNow, None, config.wifi);
                let result = match &hold {
                    Err(Offline) => Err(SyncError::Network("no Wi-Fi connection".into())),
                    Ok(_) => {
                        log::info!("sync: test connection: {}", config.login().log_label(&self.state.device_id));
                        self.server(&config).check()
                    }
                };
                // Every answer is logged, success and 401 too: a report must
                // tell a refused login from a working one.
                log::info!("sync: check: {}", result_label(&result));
                // The answer says whether this login works: a 401 stops
                // automatic sync as any request's would, and a success lifts
                // the stop and the back-off (the server is reachable again).
                match &result {
                    Ok(()) => {
                        self.stopped = None;
                        self.backoff.succeed();
                    }
                    Err(SyncError::Unauthorized) => {
                        self.stopped = Some(config.login());
                        self.rest = None;
                    }
                    Err(_) => {}
                }
                lock(&self.shared).status.stopped = self.stopped.clone();
                let works = result.is_ok();
                self.reply(Reply::Answered { id, result });
                if works {
                    self.recheck_highlights();
                    if self.sends(&config) {
                        let open = lock(&self.shared).open.as_ref().map(|(book, _)| book.id.clone());
                        self.send_highlights(&config, open.as_deref());
                    } else {
                        self.highlights_rechecked();
                    }
                }
            }
            // Taken before the gates.
            Job::Annotated { .. }
            | Job::HighlightsOn
            | Job::SignIn { .. }
            | Job::CancelSignIn
            | Job::SignOut { .. }
            | Job::ForgetReadest => {}
        }
    }

    /// A raw sign-in job sent through `Service::send` gets the next call
    /// number, as the `Service` methods do.
    fn raw_sign_in_call(&self) -> u64 {
        let mut shared = lock(&self.shared);
        shared.sign_in_call += 1;
        shared.sign_in_call
    }

    /// Scopes the state to `config`'s login as a sync job does: drops
    /// *Sync now*'s highlights for another login, lifts the old login's
    /// back-off, saves the login-scoped state and drops books the server
    /// doesn't take. Returns the login, or why a job can't go on.
    fn scope_login(&mut self, config: &Config) -> Result<Login, SyncError> {
        // Another login's job scopes the state to it.
        self.rest.take_if(|rest| !rest.allowed(config));
        if !config.on {
            return Err(SyncError::Off);
        }
        if !config.has_login() {
            return Err(SyncError::NoLogin);
        }
        if !self.loaded() {
            // Positions stay in `books/<id>.json`: the next open or close
            // queues them again.
            return Err(SyncError::Storage);
        }
        let login = config.login();
        let fingerprint = login.fingerprint();
        if self.state.login != fingerprint || self.last_login.as_ref().is_some_and(|old| *old != login) {
            // A corrected or new login leaves the old login's back-off
            // behind: the failure was never this login's.
            self.backoff.succeed();
        }
        self.last_login = Some(login.clone());
        if self.state.for_login(&fingerprint) {
            self.save();
        }
        self.highlights_login(&login.account());
        self.drop_untaken(config);
        Ok(login)
    }

    /// Whether `state` is the saved one, reading the file again if it
    /// couldn't be read before.
    fn loaded(&mut self) -> bool {
        if !self.loaded
            && let Some(state) = load_state(&self.path)
        {
            (self.state, self.loaded) = (state, true);
        }
        self.loaded
    }

    /// Checking is Automatic, and no 401 for this login.
    fn checks(&self, config: &Config) -> bool {
        config.checks_automatically() && self.stopped.as_ref() != Some(&config.login())
    }

    /// Sending is Automatic, and no 401 for this login.
    fn sends(&self, config: &Config) -> bool {
        config.sends_automatically() && self.stopped.as_ref() != Some(&config.login())
    }

    /// The server for this login. During sleep's send, its requests give up
    /// at the deadline, so it's built again for each one.
    fn server(&mut self, config: &Config) -> &dyn Server {
        let login = config.login();
        let total = self.deadline.map(|d| d.saturating_duration_since(Instant::now()));
        if self.server.as_ref().is_none_or(|(built, bound, _)| *built != login || *bound != total) {
            let server = (self.hooks.server)(config, &self.state.device_id, total);
            self.server = Some((login, total, server));
        }
        self.server.as_ref().map(|(_, _, server)| server.as_ref()).expect("just built")
    }

    /// Whether a request may start: always, except past sleep's deadline.
    fn in_time(&self) -> Result<(), SyncError> {
        match self.deadline {
            Some(deadline) if Instant::now() >= deadline => Err(SyncError::Network("out of time before sleep".into())),
            _ => Ok(()),
        }
    }

    /// The book's key, computed from the file when its stamp changed. Does not
    /// save `state`; returns `(key, changed)`, whether `state` needs saving.
    fn ensure_key(&mut self, config: &Config, id: &str, path: &Path) -> Option<(Key, bool)> {
        let stamp = std::fs::metadata(path).and_then(|m| {
            if !m.is_file() {
                return Err(std::io::Error::other("not a regular file"));
            }
            crate::library::worker::stamp(&m).map_err(std::io::Error::other)
        });
        let stamp = match stamp {
            Ok(stamp) => stamp,
            Err(e) => {
                log::warn!("sync: reading book {id}: {e}");
                return None;
            }
        };
        self.server(config);
        let server = &self.server.as_ref().expect("just built").2;
        match self.state.key(id, path, &stamp, config.matching, || server.book_key(path)) {
            Ok((key, changed)) => {
                if changed {
                    self.highlights_renamed(id, &key);
                }
                Some((key, changed))
            }
            Err(e) => {
                log::warn!("sync: naming book {id}: {e}");
                None
            }
        }
    }

    /// The book's key, computed from the file when its stamp changed.
    fn key(&mut self, config: &Config, book: &Book) -> Option<Key> {
        let (key, changed) = self.ensure_key(config, &book.id, &book.path)?;
        if changed {
            self.save();
        }
        Some(key)
    }

    /// Queues previously opened syncable books once per login, on the first
    /// online *Sync now*.
    fn backfill(&mut self, config: &Config) {
        if self.state.backfilled {
            return;
        }
        let Some(books) = (self.hooks.opened_books)() else {
            return;
        };
        let mut queued = 0usize;
        for book in books {
            if !config.takes(&book.path) {
                continue;
            }
            // A position queued under the other matching stays, named again.
            let pending = self.state.pending.contains_key(&book.id);
            let named = pending && self.state.known_key(&book.id, config.matching).is_some();
            if named || self.state.pushed.contains_key(&book.id) {
                continue;
            }
            if self.ensure_key(config, &book.id, &book.path).is_none() {
                continue;
            }
            if !pending {
                self.state.details.insert(book.id.clone(), book.details);
                self.state.pending.insert(book.id, book.local);
            }
            queued += 1;
        }
        self.state.backfilled = true;
        self.save();
        if queued > 0 {
            log::info!("sync: backfill queued {queued} books");
        }
    }

    /// Adds a position to `pending`; false when the server doesn't take the
    /// book or it can't be named.
    fn queue(&mut self, config: &Config, book: &Book, local: Local) -> bool {
        if !config.takes(&book.path) {
            let pending = self.state.pending.remove(&book.id).is_some();
            let details = self.state.details.remove(&book.id).is_some();
            if pending || details {
                self.save();
            }
            return false;
        }
        if self.ensure_key(config, &book.id, &book.path).is_none() {
            return false;
        }
        self.state.pending.insert(book.id.clone(), local);
        self.state.details.insert(book.id.clone(), book.details.clone());
        lock(&self.shared).stopped.remove(&book.id);
        self.save();
        true
    }

    /// Drops pending positions of books the server doesn't take (Readest:
    /// anything but EPUB), with their details, and saves when anything went.
    fn drop_untaken(&mut self, config: &Config) {
        let mut paths: Option<HashMap<String, PathBuf>> = None;
        let drop: Vec<String> = self
            .state
            .pending
            .keys()
            .filter(|id| {
                let name = self.state.details.get(*id).map(|d| Path::new(&d.filename));
                let taken = match self.state.cached_path(id).or(name.filter(|n| !n.as_os_str().is_empty())) {
                    Some(path) => config.takes(path),
                    // Last, as it reads library.json and this runs before
                    // every job. Unknown format: keep it for the flush to
                    // name again.
                    None => (paths.get_or_insert_with(|| (self.hooks.book_paths)()).get(*id))
                        .is_none_or(|path| config.takes(path)),
                };
                !taken
            })
            .cloned()
            .collect();
        if drop.is_empty() {
            return;
        }
        for id in &drop {
            self.state.pending.remove(id);
            self.state.details.remove(id);
            log::info!("sync: book {id}: dropping a position the server doesn't take");
        }
        self.save();
    }

    /// A conflict still needs a pull so the reader can offer the other
    /// position. Report it after the pull so Settings keeps the same result.
    fn sync_now(&mut self, config: &Config, open: Option<&(Book, u64)>) -> Result<(), SyncError> {
        let result = self.flush(config, open.map(|(book, _)| book));
        if matches!(result, Ok(()) | Err(SyncError::Conflict))
            && let Some((book, generation)) = open
        {
            self.pull(config, book, *generation)?;
            if result == Err(SyncError::Conflict) {
                self.outcome(config, result.clone());
            }
        }
        result
    }

    /// Sends every pending position (open book first, then newest `local.at`
    /// first, tie-broken by `id`), each after reading the server's record.
    /// Stops at the first error, keeping the rest pending, except a book's
    /// `PUT` 404/422 (or 400 under Readest) (dropped), or an unreadable
    /// record or a 409 (kept): those skip it.
    fn flush(&mut self, config: &Config, open: Option<&Book>) -> Result<(), SyncError> {
        let open_id = open.map(|b| b.id.as_str());
        let mut ids: Vec<String> = self.state.pending.keys().cloned().collect();
        ids.sort_by(|a, b| {
            let a_open = open_id == Some(a.as_str());
            let b_open = open_id == Some(b.as_str());
            b_open
                .cmp(&a_open)
                .then_with(|| {
                    let a_at = self.state.pending.get(a).map_or(0, |l| l.at);
                    let b_at = self.state.pending.get(b).map_or(0, |l| l.at);
                    b_at.cmp(&a_at)
                })
                .then_with(|| a.cmp(b))
        });
        let mut unsaved = 0usize;
        let mut succeeded = 0usize;
        let mut refused = false;
        let mut open_refused = false;
        let mut last_rejected: Option<SyncError> = None;
        let mut unreadable: Option<SyncError> = None;
        let (mut attempted, mut not_kept) = (0usize, 0usize);
        // Read once, only when a book needs naming again.
        let mut paths: Option<HashMap<String, PathBuf>> = None;
        for id in ids {
            // After the matching changed or a file name key's file was
            // renamed, the book is named again from its file now.
            let key = self.state.known_key(&id, config.matching).or_else(|| {
                let path = match open.filter(|book| book.id == id) {
                    Some(book) => Some(book.path.clone()),
                    None => paths.get_or_insert_with(|| (self.hooks.book_paths)()).get(&id).cloned(),
                };
                path.and_then(|path| self.ensure_key(config, &id, &path))
                    .map(|(key, _)| key)
                    .or_else(|| self.state.last_key(&id, config.matching))
            });
            let Some(key) = key else {
                log::warn!("sync: book {id} can't be named; dropping its position");
                self.state.pending.remove(&id);
                self.state.details.remove(&id);
                unsaved += 1;
                if unsaved >= SAVE_BATCH {
                    self.save();
                    unsaved = 0;
                }
                continue;
            };
            let seen = match open.filter(|book| book.id == id) {
                Some(book) => book.seen.clone(),
                None => (self.hooks.seen)(&id),
            };
            attempted += 1;
            match self.send_one(config, &id, &key, seen.as_ref()) {
                Ok(outcome) => {
                    match outcome {
                        SendOutcome::Done => {
                            succeeded += 1;
                            self.outcome(config, Ok(()));
                        }
                        SendOutcome::Refused => {
                            refused = true;
                            open_refused |= open_id == Some(&id);
                        }
                        SendOutcome::Rejected(e) => last_rejected = Some(e),
                    }
                    unsaved += 1;
                    if unsaved >= SAVE_BATCH {
                        self.save();
                        unsaved = 0;
                    }
                }
                // One book's record says nothing about the others, nor
                // about the network: no back-off (but see below).
                Err(e @ (SyncError::Unreadable | SyncError::NotKept | SyncError::Status(409))) => {
                    log::info!("sync: book {id}: {}; keeping it for later", loggable(&e));
                    not_kept += usize::from(e == SyncError::NotKept);
                    unreadable = Some(e);
                }
                Err(e) => {
                    if unsaved > 0 {
                        self.save();
                    }
                    self.outcome(config, Err(e.clone()));
                    return Err(e);
                }
            }
        }
        if unsaved > 0 {
            self.save();
        }
        // A successful background book mustn't hide the open book's conflict.
        if open_refused || (refused && succeeded == 0) {
            self.outcome(config, Err(SyncError::Conflict));
            return Err(SyncError::Conflict);
        }
        // Every book accepted and none kept: the login or address is likely
        // another than the one the user looks at, so back off rather than
        // send every book again at every flush.
        if attempted > 0 && not_kept == attempted {
            self.outcome(config, Err(SyncError::NotKept));
            return Err(SyncError::NotKept);
        }
        if succeeded == 0
            && let Some(err) = unreadable.or_else(|| {
                last_rejected.clone().filter(|_| !matches!(config.preset, Preset::BookOrbit | Preset::Readest))
            })
        {
            self.show(config, Err(err.clone()));
            return Err(err);
        }
        if succeeded == 0 && last_rejected.is_some() {
            // BookOrbit rejects books it doesn't have, and Readest a position
            // it can't take: not a failure.
            self.outcome(config, Ok(()));
        }
        Ok(())
    }

    fn send_one(
        &mut self,
        config: &Config,
        id: &str,
        key: &Key,
        seen: Option<&Seen>,
    ) -> Result<SendOutcome, SyncError> {
        let Some(local) = self.state.pending.get(id).cloned() else { return Ok(SendOutcome::Done) };
        let device_id = self.state.device_id.clone();
        self.in_time()?;
        let fingerprint = config.login().fingerprint();
        let remote = self.server(config).pull(key)?.map(|r| r.read_under(config.matching, key, &fingerprint));
        self.answered = true;
        let pushed = self.pushed(id, remote.as_ref(), Some(&local.position));
        let remote = remote.map(|r| r.number(seen, pushed));
        let pre_timestamp = remote.as_ref().map(|r| r.timestamp);
        let outcome = match remote.clone() {
            Some(remote) if !may_push(Some(&remote), &device_id, seen, pushed) => {
                log::info!("sync: book {id} has a newer position on another device; not sending");
                self.state.refuse(id, remote, &fingerprint);
                SendOutcome::Refused
            }
            _ => {
                self.in_time()?;
                let details = self.state.details.get(id).filter(|_| config.send_details()).cloned();
                // A key with no record is read back after the push: a server
                // may answer with a timestamp and keep nothing (a login or
                // address other than the one the user looks at), and with
                // details it may link the key to another copy's record
                // (CrossPoint Sync, by file name) and keep that one if it's
                // further on. Under Readest a record pulled with a timestamp
                // at or after the PUT's answer is read back too: Readest
                // answers the current time even when it kept that record.
                let first = remote.as_ref().is_none_or(Remote::is_empty);
                let readest = config.preset == Preset::Readest;
                match self.server(config).push(key, &local, details.as_ref()) {
                    Ok(timestamp) => {
                        let timestamp = timestamp.unwrap_or_else(|| next_number(seen, pushed));
                        let stale = readest && pre_timestamp.is_some_and(|t| t >= timestamp);
                        let kept = if first || stale {
                            self.in_time()?;
                            let back = match self.server(config).pull(key) {
                                Ok(remote) => Ok(remote),
                                Err(SyncError::Status(404)) if readest => Ok(None),
                                Err(e) => Err(e),
                            }?;
                            back.map(|r| r.read_under(config.matching, key, &fingerprint).number(seen, pushed))
                                .filter(|r| !r.is_empty())
                        } else {
                            None
                        };
                        let ours = |r: &Remote| match readest {
                            true => r.position.as_ref() == Some(&local.position),
                            false => details.is_none() || r.device_id == device_id,
                        };
                        match kept {
                            None if first && readest => {
                                log::info!("sync: book {id}: Readest kept its position, without an XPointer; dropping");
                                SendOutcome::Done
                            }
                            None if first || stale => return Err(SyncError::NotKept),
                            Some(r) if !ours(&r) => {
                                if !first {
                                    return Err(SyncError::NotKept);
                                }
                                log::info!("sync: book {id}: the server kept a position read further; not sent");
                                self.state.refuse(id, r, &fingerprint);
                                SendOutcome::Refused
                            }
                            kept => {
                                log::info!("sync: sent book {id}");
                                // Readest's record carries no device id: it
                                // is ours only up to this timestamp.
                                let at = kept.filter(|_| readest).map_or(timestamp, |r| timestamp.max(r.timestamp));
                                self.state.pushed.insert(id.to_owned(), at);
                                self.state.last_sent.insert(id.to_owned(), local.position.clone());
                                if readest {
                                    self.state.sent.insert(id.to_owned(), local.position.clone());
                                }
                                self.state.refused.remove(id);
                                SendOutcome::Done
                            }
                        }
                    }
                    Err(e @ SyncError::Status(code)) if matches!(code, 404 | 422) || (readest && code == 400) => {
                        log::info!("sync: book {id} was rejected by the server ({e}); dropping");
                        SendOutcome::Rejected(e)
                    }
                    Err(e) => return Err(e),
                }
            }
        };
        self.state.pending.remove(id);
        self.state.details.remove(id);
        if matches!(outcome, SendOutcome::Refused) {
            lock(&self.shared).stopped.insert(id.to_owned());
        }
        Ok(outcome)
    }

    /// The timestamp up to which `remote` counts as ours or older:
    /// [`State::pushed_for`], or the record's own when it is Readest's copy
    /// of the position we sent last, or of `sending` ([`READEST_ECHO`]).
    fn pushed(&self, id: &str, remote: Option<&Remote>, sending: Option<&Position>) -> u64 {
        let pushed = self.state.pushed_for(id, remote);
        let Some(remote) = remote.filter(|r| r.device_id == "readest" && r.timestamp > pushed) else { return pushed };
        let Some(theirs) = &remote.position else { return pushed };
        // `sent`: from a state saved before `last_sent` was.
        let last = self.state.last_sent.get(id).or_else(|| self.state.sent.get(id));
        let path = self.state.cached_path(id);
        let echo = last.into_iter().chain(sending).any(|ours| {
            ours == theirs
                || path
                    .and_then(|path| crate::library::epub::offsets::behind(path, &theirs.0, &ours.0))
                    .is_some_and(|behind| behind <= READEST_ECHO)
        });
        if !echo {
            return pushed;
        }
        log::info!("sync: book {id}: Readest's position is our own, saved again");
        remote.timestamp
    }

    /// Asks the server for the book's record and replies with it; false,
    /// with no reply, when the server doesn't take the book or it can't be
    /// named.
    fn pull(&mut self, config: &Config, book: &Book, generation: u64) -> Result<bool, SyncError> {
        if !config.takes(&book.path) {
            return Ok(false);
        }
        let Some(key) = self.key(config, book) else { return Ok(false) };
        let result = self
            .in_time()
            .and_then(|()| self.server(config).pull(&key))
            .map(|remote| remote.map(|r| r.read_under(config.matching, &key, &config.login().fingerprint())));
        self.outcome(config, result.as_ref().map(|_| ()).map_err(Clone::clone));
        let remote = result?;
        self.answered = true;
        if self.check_due == Some(generation) {
            self.check_due = None;
        }
        let pushed = self.pushed(&book.id, remote.as_ref(), None);
        let remote = remote.map(|r| r.number(book.seen.as_ref(), pushed));
        // The server is authoritative: what it has now, even nothing,
        // supersedes the record it had when it stopped our send.
        if self.state.refused.get(&book.id).is_some_and(|old| remote.as_ref() != Some(old)) {
            self.state.refused.remove(&book.id);
            self.save();
        }
        let ours = self.state.device_id.clone();
        self.reply(Reply::Pulled { generation, id: book.id.clone(), remote, pushed, ours });
        Ok(true)
    }

    /// Answers a pull that didn't reach the server with the record that
    /// stopped our send, while it is still new against what the reader and
    /// `books/<id>.json` have seen and our last push; otherwise forgets it.
    /// Needs no key and no network.
    fn remembered(&mut self, book: &Book, generation: u64) {
        let Some(remote) = self.state.refused.get(&book.id).cloned() else { return };
        // Read under a key the book no longer has (a renamed file's name).
        let current = self.state.known_key(&book.id, remote.matching);
        if remote.key.is_some() && remote.key != current {
            self.state.refused.remove(&book.id);
            self.save();
            return;
        }
        let pushed = self.pushed(&book.id, Some(&remote), None);
        let ours = self.state.device_id.clone();
        let stored = (self.hooks.seen)(&book.id);
        if !(fresh(&remote, &ours, book.seen.as_ref(), pushed) && fresh(&remote, &ours, stored.as_ref(), pushed)) {
            self.state.refused.remove(&book.id);
            self.save();
            return;
        }
        log::info!("sync: book {}: offering the position that stopped our send", book.id);
        self.reply(Reply::Pulled { generation, id: book.id.clone(), remote: Some(remote), pushed, ours });
    }

    /// Notes how a request ended: back-off, the 401 stop, and Settings' status.
    fn outcome(&mut self, config: &Config, result: Result<(), SyncError>) {
        let now = Instant::now();
        match &result {
            Ok(()) | Err(SyncError::Conflict) => {
                self.backoff.succeed();
                self.stopped = None;
            }
            Err(SyncError::Unauthorized) => {
                log::warn!("sync: wrong username or password; automatic sync stops until the login changes");
                self.stopped = Some(config.login());
            }
            Err(e @ SyncError::Network(_)) if self.deadline.is_some() => {
                log::info!("sync: before sleep: {}", loggable(e));
            }
            // About one book (two copies of it on Komga), not the server.
            Err(e @ SyncError::Status(409)) => {
                log::info!("sync: {}", loggable(e));
                self.backoff.succeed();
            }
            Err(SyncError::TooManyRequests { retry_after }) => {
                log::info!("sync: the server is busy");
                self.backoff.fail(now, retry_after.map(Duration::from_secs));
            }
            Err(e) => {
                log::info!("sync: {}", loggable(e));
                self.backoff.fail(now, None);
            }
        }
        // A back-off or a stop that came up ends *Sync now*'s highlights too.
        if !matches!(result, Ok(()) | Err(SyncError::Conflict)) {
            self.rest = None;
        }
        self.show(config, result);
    }

    /// Puts the last result in `Status`.
    fn show(&self, config: &Config, result: Result<(), SyncError>) {
        let mut shared = lock(&self.shared);
        shared.status.last = Some((unix_now(), result));
        shared.status.last_login = Some(config.login());
        shared.status.stopped = self.stopped.clone();
    }

    fn reply(&self, reply: Reply) {
        answer(&self.shared, reply);
    }

    fn save(&self) {
        if !self.loaded {
            return;
        }
        if let Err(e) = self.state.save(&self.path) {
            log::warn!("sync: saving {}: {e:#}", super::state::FILE);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
