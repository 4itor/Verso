//! One catalogue open: its feeds as text rows — sections to tap into, books
//! whose sheet arrives with downloads — paging through the feed's entries
//! locally and through the server's *Previous* and *Next* links, Back up the
//! visited stack, and 🔍 where the server offers search. Fetches run on
//! short-lived threads through [`CatalogueClient`], at most three at a time,
//! each worker with its own mailbox so a description fetch never cancels a
//! feed fetch; only the newest request's reply arrives, by generation, so a
//! stale reply after Back is dropped. Parsing happens on the thread; the UI
//! gets a finished [`Feed`]. An open catalogue holds Wi-Fi in Automatic
//! mode, like an open Wikipedia tab, dropping the hold on sleep and taking
//! it again on wake; with Automatic mode off and Wi-Fi off nothing is
//! requested and the page shows lookup's Wi-Fi-off note.
//!
//! The stack keeps its parsed feeds until they would pass [`STACK_BYTES`];
//! beyond that only the URL (and the page's local list page, and its server
//! neighbours kept in the entry) is kept, and Back fetches that feed again.
//! Turning the screen goes back to the Library: the page is not in
//! `RelayoutState`.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::geom::Rect;
use crate::gfx::{HAlign, Icon};
use crate::i18n::L10n;
use crate::library::format::BookFormat;
use crate::lock::MutexExt;
use crate::net::FetchError;
use crate::opds::atom::{self, FEED_LIMIT};
use crate::opds::client::{Auth, CatalogueClient, ClientError, log_host};
use crate::opds::feed::{Acquisition, EntryKind, Feed, Search};
use crate::opds::opensearch::{DESCRIPTION_LIMIT, Template};
use crate::platform::wifi::{Hold, Keeper, Link, Wait};
use crate::platform::{KeyAction, TextInput, Waker};
use crate::screens::{Action, EventCx, Screen};
use crate::store::{Catalog as SavedCatalog, Store};
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, IconButton, Keyboard, List, ListEvent, Pager, TextField, TopBar};

/// The most parsed-feed bytes the Back stack keeps: titles, entries and the
/// links they retain, as the plan counts them.
const STACK_BYTES: usize = 2 * 1024 * 1024;
/// Bounds fetch threads, as in `online::worker`.
const MAX_THREADS: usize = 3;
/// How long a fetch waits for Automatic Wi-Fi to join a network.
const WIFI_WAIT: Duration = crate::platform::wifi::CONNECT_WAIT;

/// Why a fetch couldn't reach the catalogue. The client errors, an HTML
/// body and an unreadable feed map onto lookup's words; `NotCatalog` is the
/// plan's "This address isn't an OPDS catalog".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchFail {
    WifiOff,
    Connecting,
    NoConnection,
    Fetch(FetchError),
    Login,
    Forbidden,
    NotFound,
    Status(u16),
    NotCatalog,
}

impl FetchFail {
    fn message(&self, l10n: L10n) -> String {
        use FetchError as F;
        let dev = crate::platform::device_name();
        match self {
            FetchFail::WifiOff => l10n.fmt("online-err-wifi-off", &[("device", dev.into())]),
            FetchFail::Connecting => l10n.t("online-err-connecting").into_owned(),
            FetchFail::NoConnection => l10n.t("online-err-no-connection").into_owned(),
            FetchFail::Fetch(F::Tls(_)) => l10n.fmt("online-err-tls", &[("device", dev.into())]),
            FetchFail::Fetch(F::Timeout) => l10n.t("online-err-timeout").into_owned(),
            FetchFail::Fetch(F::Unreachable(_)) => l10n.t("online-err-unreachable").into_owned(),
            FetchFail::Fetch(F::Status(429)) => l10n.t("online-err-busy").into_owned(),
            FetchFail::Fetch(F::Status(code)) => l10n.fmt("online-err-status", &[("code", (*code).into())]),
            FetchFail::Fetch(F::TooLarge(_)) => l10n.t("online-err-too-large").into_owned(),
            FetchFail::Fetch(_) => l10n.t("online-err-unreadable").into_owned(),
            FetchFail::Login => l10n.t("catalog-test-login").into_owned(),
            FetchFail::Forbidden => l10n.t("catalog-test-forbidden").into_owned(),
            FetchFail::NotFound | FetchFail::NotCatalog => l10n.t("catalog-test-not-a-catalog").into_owned(),
            FetchFail::Status(code) => l10n.fmt("online-err-status", &[("code", (*code).into())]),
        }
    }

    /// For the log: the kind only, never a URL (a search URL holds what the
    /// reader typed; a Kavita address holds its API key).
    fn kind(&self) -> String {
        match self {
            FetchFail::WifiOff => "wifi off".into(),
            FetchFail::Connecting => "connecting".into(),
            FetchFail::NoConnection => "no connection".into(),
            FetchFail::Fetch(e) => ClientError::Fetch(e.clone()).kind(),
            FetchFail::Login => "login refused".into(),
            FetchFail::Forbidden => "403".into(),
            FetchFail::NotFound => "404".into(),
            FetchFail::NotCatalog => "not a catalogue".into(),
            FetchFail::Status(code) => code.to_string(),
        }
    }
}

impl From<ClientError> for FetchFail {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Login => FetchFail::Login,
            ClientError::Forbidden => FetchFail::Forbidden,
            ClientError::NotFound => FetchFail::NotFound,
            ClientError::Status(code) => FetchFail::Status(code),
            ClientError::Fetch(e) => FetchFail::Fetch(e),
            ClientError::Save(_) => FetchFail::NoConnection,
        }
    }
}

/// What one fetch thread was asked for: a feed at `url`, or the OpenSearch
/// description a feed's search still needs. The id is the mailbox's
/// generation, so a reply for a superseded request is dropped.
#[derive(Clone, Debug)]
enum Ask {
    Feed(String),
    Description(String),
}

/// What a fetch thread answers.
#[derive(Clone, Debug)]
enum Got {
    Feed(Box<Feed>),
    /// The description's template, when it yields one. `None` hides 🔍.
    Description(Option<Template>),
}

struct Mailbox {
    inner: Mutex<Inbox>,
    waker: Waker,
}

#[derive(Default)]
struct Inbox {
    latest: u64,
    reply: Option<(u64, Result<Got, FetchFail>)>,
}

/// Runs catalogue fetches on short-lived threads, at most [`MAX_THREADS`]
/// at a time, with one mailbox per [`Worker`] so only its newest request's
/// reply arrives.
struct Service {
    keeper: Arc<Keeper>,
    /// For tests: how `wifi::link` reads. Production reads the device.
    link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
    wait: Duration,
    auth: Arc<Auth>,
    address: String,
    queue: Mutex<Queue>,
}

#[derive(Default)]
struct Queue {
    threads: usize,
    waiting: std::collections::VecDeque<Job>,
}

struct Job {
    id: u64,
    ask: Ask,
    mailbox: Arc<Mailbox>,
}

impl Job {
    fn is_current(&self) -> bool {
        self.mailbox.inner.lock_unpoisoned().latest == self.id
    }

    fn finish(&self, result: Result<Got, FetchFail>) {
        {
            let mut inbox = self.mailbox.inner.lock_unpoisoned();
            if inbox.latest != self.id {
                return;
            }
            inbox.reply = Some((self.id, result));
        }
        self.mailbox.waker.wake();
    }
}

impl Service {
    fn new(keeper: Arc<Keeper>, catalog: &SavedCatalog) -> Arc<Self> {
        Self::with(
            keeper,
            Box::new(crate::platform::wifi::link),
            WIFI_WAIT,
            Arc::new(Auth::new(&catalog.url, catalog.username.clone(), catalog.password.clone())),
            catalog.url.clone(),
        )
    }

    #[cfg(test)]
    fn for_test(
        keeper: Arc<Keeper>,
        link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
        wait: Duration,
        catalog: &SavedCatalog,
    ) -> Arc<Self> {
        Self::with(
            keeper,
            link,
            wait,
            Arc::new(Auth::new(&catalog.url, catalog.username.clone(), catalog.password.clone())),
            catalog.url.clone(),
        )
    }

    fn with(
        keeper: Arc<Keeper>,
        link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
        wait: Duration,
        auth: Arc<Auth>,
        address: String,
    ) -> Arc<Self> {
        Arc::new(Self { keeper, link, wait, auth, address, queue: Mutex::default() })
    }

    /// Holds Wi-Fi in Automatic mode while the catalogue page is open:
    /// `None` in manual mode, where the reader's switch stands.
    fn hold_wifi(&self) -> Option<Hold> {
        self.keeper.auto().then(|| self.keeper.hold("a catalogue"))
    }

    /// Gets on the network: in Automatic mode a hold that waits for it, in
    /// slices so an obsolete request lets its thread go; otherwise the link
    /// is read and Wi-Fi off is its own note. Nothing is requested with
    /// Wi-Fi off in manual mode.
    fn reach(&self, current: &dyn Fn() -> bool) -> Result<Option<Hold>, FetchFail> {
        if !self.keeper.auto() {
            match (self.link)() {
                Ok(Link::Off) => return Err(FetchFail::WifiOff),
                Ok(Link::Connecting) => return Err(FetchFail::Connecting),
                Ok(Link::Connected) => return Ok(None),
                Err(e) => {
                    log::warn!("catalogues: reading Wi-Fi state: {e:#}");
                    return Ok(None);
                }
            }
        }
        let hold = self.keeper.hold("a catalogue fetch");
        let deadline = Instant::now() + self.wait;
        loop {
            let slice = deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(500));
            match hold.wait_connected(slice) {
                Ok(()) => return Ok(Some(hold)),
                Err(Wait::Failed) => return Err(FetchFail::NoConnection),
                Err(Wait::TimedOut) if Instant::now() >= deadline => return Err(FetchFail::NoConnection),
                Err(Wait::TimedOut) if !current() => return Err(FetchFail::NoConnection),
                Err(Wait::TimedOut) => {}
            }
        }
    }

    fn submit(self: &Arc<Self>, job: Job) {
        let mut queue = self.queue.lock_unpoisoned();
        queue.waiting.retain(Job::is_current);
        queue.waiting.push_back(job);
        if queue.threads == MAX_THREADS {
            return;
        }
        queue.threads += 1;
        let this = self.clone();
        let spawned = std::thread::Builder::new().name("catalogue-fetch".into()).spawn(move || this.run());
        if let Err(e) = spawned {
            log::error!("starting a catalogue fetch: {e}");
            queue.threads -= 1;
            if queue.threads == 0 {
                let jobs = std::mem::take(&mut queue.waiting);
                drop(queue);
                for job in jobs {
                    job.finish(Err(FetchFail::NoConnection));
                }
            }
        }
    }

    fn run(&self) {
        loop {
            let job = {
                let mut queue = self.queue.lock_unpoisoned();
                queue.waiting.retain(Job::is_current);
                let Some(job) = queue.waiting.pop_front() else {
                    queue.threads -= 1;
                    return;
                };
                job
            };
            let started = Instant::now();
            let result = self.answer(&job);
            match &result {
                Ok(_) => log::info!("catalogues: fetch at {} in {:?}", log_host(&self.address), started.elapsed()),
                Err(e) => {
                    log::info!(
                        "catalogues: fetch at {}: {} after {:?}",
                        log_host(&self.address),
                        e.kind(),
                        started.elapsed()
                    )
                }
            }
            job.finish(result);
        }
    }

    fn answer(&self, job: &Job) -> Result<Got, FetchFail> {
        let _hold = self.reach(&|| job.is_current())?;
        if !job.is_current() {
            return Err(FetchFail::NoConnection);
        }
        let client = CatalogueClient::new(&self.address, self.auth.clone());
        match &job.ask {
            Ask::Feed(url) => {
                let answer = client.get(url, FEED_LIMIT).map_err(FetchFail::from)?;
                let content_type = answer.content_type.as_deref().unwrap_or("");
                if looks_html(content_type, &answer.body) {
                    log::info!("catalogues: feed at {}: not a catalogue", log_host(url));
                    return Err(FetchFail::NotCatalog);
                }
                let feed = atom::parse(&answer.body, &answer.final_url, Some(content_type))
                    .map_err(|_| FetchFail::NotCatalog)?;
                Ok(Got::Feed(Box::new(feed)))
            }
            Ask::Description(url) => {
                let answer = client.get(url, DESCRIPTION_LIMIT).map_err(FetchFail::from)?;
                let template = crate::opds::opensearch::parse(&answer.body, &answer.final_url).ok().flatten();
                Ok(Got::Description(template))
            }
        }
    }
}

/// An HTML body (a login page, a captive portal) is not a catalogue.
fn looks_html(content_type: &str, body: &[u8]) -> bool {
    content_type.to_ascii_lowercase().contains("html")
        || body.windows(5).any(|w| w.eq_ignore_ascii_case(b"<html") || w.eq_ignore_ascii_case(b"<!doc"))
}

/// One worker's requests (feeds, or descriptions). Only the newest one's
/// reply arrives; [`cancel`](Worker::cancel) (or dropping the worker)
/// forgets it, though its thread may run on until its timeout.
struct Worker {
    service: Arc<Service>,
    mailbox: Arc<Mailbox>,
}

impl Worker {
    fn new(service: Arc<Service>, waker: Waker) -> Self {
        Self { service, mailbox: Arc::new(Mailbox { inner: Mutex::default(), waker }) }
    }

    fn request(&self, ask: Ask) -> u64 {
        let id = self.advance();
        self.service.submit(Job { id, ask, mailbox: self.mailbox.clone() });
        id
    }

    fn receive(&self) -> Option<(u64, Result<Got, FetchFail>)> {
        self.mailbox.inner.lock_unpoisoned().reply.take()
    }

    fn cancel(&self) {
        self.advance();
    }

    fn advance(&self) -> u64 {
        let mut inbox = self.mailbox.inner.lock_unpoisoned();
        inbox.latest += 1;
        inbox.reply = None;
        inbox.latest
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// One visited feed: its parsed form while the stack can keep it, else only
/// its URL and neighbours, so Back fetches it again. `page` is the local
/// list page within the feed, kept either way.
#[derive(Clone)]
struct Visited {
    url: String,
    feed: Option<Feed>,
    page: usize,
    /// The server neighbours, kept when the feed itself is shed.
    previous: Option<String>,
    next: Option<String>,
}

impl Visited {
    fn new(url: String) -> Self {
        Self { url, feed: None, page: 0, previous: None, next: None }
    }

    fn bytes(&self) -> usize {
        self.feed.as_ref().map_or(0, feed_bytes)
    }

    fn record(&mut self, feed: &Feed) {
        self.previous = feed.previous.clone();
        self.next = feed.next.clone();
        self.feed = Some(feed.clone());
    }
}

/// The bytes a parsed feed retains: titles, authors, summaries and every
/// retained link's href (the plan's counting rule).
fn feed_bytes(feed: &Feed) -> usize {
    let mut bytes = feed.title.len();
    bytes += feed.next.as_deref().map_or(0, str::len);
    bytes += feed.previous.as_deref().map_or(0, str::len);
    bytes += feed.up.as_deref().map_or(0, str::len);
    bytes += feed.start.as_deref().map_or(0, str::len);
    bytes += match &feed.search {
        Some(Search::Template(t)) => t.as_str().len(),
        Some(Search::Description(u)) => u.len(),
        None => 0,
    };
    for entry in &feed.entries {
        bytes += entry.id.len() + entry.title.len() + entry.summary.as_deref().map_or(0, str::len);
        bytes += entry.series.as_deref().map_or(0, str::len);
        bytes += entry.language.as_deref().map_or(0, str::len);
        bytes += entry.cover.as_deref().map_or(0, str::len);
        bytes += entry.thumbnail.as_deref().map_or(0, str::len);
        for author in &entry.authors {
            bytes += author.len();
        }
        match &entry.kind {
            EntryKind::Navigation { href } => bytes += href.len(),
            EntryKind::Publication { acquisitions } => {
                for acquisition in acquisitions {
                    bytes += acquisition.href.len();
                    bytes += acquisition.title.as_deref().map_or(0, str::len);
                }
            }
        }
    }
    bytes
}

/// What the page shows: the feed loading, its rows, or its failure.
#[derive(Clone, Debug)]
enum Showing {
    Loading,
    Feed(Feed),
    Failed(FetchFail),
}

/// Search's field and keyboard, while the keyboard is up.
struct SearchBox {
    field: TextField,
    keyboard: Keyboard,
}

/// The catalogue page. `new` opens the catalogue's own address; a section
/// or a paging link pushes another visited feed onto the stack.
pub struct Catalog {
    screen: Rect,
    /// Kept for the keyboard's layouts and language when 🔍 opens.
    store: Store,
    service: Arc<Service>,
    feeds: Worker,
    descriptions: Worker,
    /// The visited stack, bottom first; the last is showing.
    stack: Vec<Visited>,
    showing: Showing,
    /// The in-flight feed request's id.
    pending_feed: Option<u64>,
    /// A description fetch in flight for the showing feed, if any.
    pending_description: Option<u64>,
    /// 🔍 was tapped while its description was still fetched.
    search_asked: bool,
    /// Search's field, while the keyboard is up.
    searching: Option<SearchBox>,
    top: TopBar,
    search_button: IconButton,
    list: List,
    list_rect: Rect,
    /// The local paging of the showing feed's entries.
    pager: Pager,
    prev_button: Button,
    next_button: Button,
    retry_button: Button,
    /// The Wi-Fi hold while the page is open (dropped on sleep).
    hold: Option<Hold>,
}

impl Catalog {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker, catalog: SavedCatalog) -> Self {
        let service = Service::new(store.wifi(), &catalog);
        Self::with_service(t, screen, store, waker, service, catalog)
    }

    fn with_service(
        t: &Theme,
        screen: Rect,
        store: Store,
        waker: Waker,
        service: Arc<Service>,
        catalog: SavedCatalog,
    ) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(catalog.name.clone(), true);
        if top.title.trim().is_empty() {
            top.title = catalog.url.clone();
        }
        top.place(screen, t);
        let mut this = Self {
            screen,
            store,
            service: service.clone(),
            feeds: Worker::new(service.clone(), waker.clone()),
            descriptions: Worker::new(service, waker),
            stack: vec![Visited::new(catalog.url.trim().to_owned())],
            showing: Showing::Loading,
            pending_feed: None,
            pending_description: None,
            search_asked: false,
            searching: None,
            top,
            search_button: IconButton::new(Icon::Search),
            list: List::new(Vec::new()),
            list_rect: Rect::default(),
            pager: Pager::new(1),
            prev_button: Button::new(l10n.t("catalog-prev"), ButtonKind::Secondary),
            next_button: Button::new(l10n.t("catalog-next"), ButtonKind::Secondary),
            retry_button: Button::new(l10n.t("common-try-again"), ButtonKind::Primary),
            hold: None,
        };
        this.hold = this.service.hold_wifi();
        this.place(t);
        let url = this.stack[0].url.clone();
        this.fetch(url, t);
        this
    }

    /// Places the top bar (with 🔍 when the showing feed offers search),
    /// the rows, and the footer: the local pager, and *Previous*/*Next*
    /// where the server links them.
    fn place(&mut self, t: &Theme) {
        // The title is the showing feed's, else the catalogue's.
        if let Showing::Feed(feed) = &self.showing
            && !feed.title.trim().is_empty()
        {
            self.top.title = feed.title.clone();
        }
        self.top.place(self.screen, t);
        let show_search = self.searchable() && self.searching.is_none();
        self.top.trailing = if show_search { t.target + t.mm(2.0) } else { 0 };
        self.top.place(self.screen, t);
        let search_rect =
            Rect::new(self.top.rect().right() - t.margin - t.target, self.top.rect().y, t.target, self.top.rect().h);
        self.search_button.place(search_rect);
        self.search_button.enabled = show_search;
        // The rows fill what's left under the top bar, down to the local
        // pager and the server footer at the bottom. The pager is measured
        // from the rows as they stand, so it is placed after them and the
        // list re-placed into the height it leaves.
        let below = self.screen.split_top(t.top_bar).1;
        let content = below.inset_xy(t.margin, 0);
        let footer_visible = matches!(self.showing, Showing::Feed(_)) && self.searching.is_none();
        let footer_y = below.bottom() - t.margin - t.button_h;
        let footer_h = if footer_visible { t.button_h + t.mm(2.0) } else { 0 };
        if footer_visible {
            let btn_w = (content.w / 3).max(t.mm(28.0)).min(content.w);
            self.prev_button.place(Rect::new(content.x, footer_y, btn_w, t.button_h), t);
            self.next_button.place(Rect::new(content.right() - btn_w, footer_y, btn_w, t.button_h), t);
        }
        self.retry_button.place(
            Rect::new(content.x + (content.w - t.mm(40.0)) / 2, footer_y, t.mm(40.0).min(content.w), t.button_h),
            t,
        );
        let list_bottom = if let Some(search) = &mut self.searching {
            // Below the search field, above the keyboard.
            search.keyboard.place(self.screen, t);
            search.keyboard.rect().y
        } else {
            below.bottom() - t.margin - footer_h
        };
        self.list_rect = Rect::new(below.x, below.y, below.w, (list_bottom - below.y).max(0));
        self.reload_rows(t);
        self.list.place(self.list_rect, t.row2, t.margin);
        self.pager.set(self.list.page, self.list.paging().pages());
        self.list.page = self.pager.page;
        // The local pager footer, when the feed's entries paginate: it sits
        // above the server footer, and the rows give way to it.
        if self.pager.visible() && footer_visible {
            let pager_h = t.mm(11.0);
            self.pager.place(Rect::new(content.x, footer_y - t.mm(2.0) - pager_h, content.w, pager_h), t);
            self.list_rect.h = (self.pager.rect().y - t.mm(2.0) - self.list_rect.y).max(0);
            self.list.place(self.list_rect, t.row2, t.margin);
            self.pager.set(self.list.page, self.list.paging().pages());
            self.list.page = self.pager.page;
        }
    }

    /// Whether 🔍 shows: the showing feed carries a search template, or a
    /// description still to fetch (which resolves on first tap). A template
    /// whose URL can't be built hides it too.
    fn searchable(&self) -> bool {
        match (&self.showing, self.template()) {
            (Showing::Feed(feed), Some(_)) => {
                let _ = feed;
                true
            }
            (Showing::Feed(feed), None) => matches!(feed.search, Some(Search::Description(_))),
            _ => false,
        }
    }

    /// The template the showing feed searches with, once a description has
    /// resolved. A direct template searches at once; one that builds no URL
    /// (an unknown required parameter) is no template.
    fn template(&self) -> Option<Template> {
        let Showing::Feed(feed) = &self.showing else { return None };
        match &feed.search {
            Some(Search::Template(t)) => t.search_url("x").map(|_| t.clone()),
            _ => None,
        }
    }

    /// Starts a feed fetch for `url`, replacing any in flight. The stack
    /// already carries `url` as its top entry.
    fn fetch(&mut self, url: String, t: &Theme) {
        self.feeds.cancel();
        self.descriptions.cancel();
        self.pending_description = None;
        self.search_asked = false;
        self.showing = Showing::Loading;
        self.pending_feed = Some(self.feeds.request(Ask::Feed(url)));
        self.place(t);
    }

    /// Pushes `url` onto the stack and fetches it.
    fn push(&mut self, url: String, t: &Theme) {
        self.stack.push(Visited::new(url.clone()));
        self.fetch(url, t);
    }

    /// Drops parsed feeds from the bottom of the stack until they fit
    /// [`STACK_BYTES`] again, keeping their URLs and list pages.
    fn shed(&mut self) {
        let mut total: usize = self.stack.iter().map(Visited::bytes).sum();
        let mut i = 0;
        while total > STACK_BYTES && i + 1 < self.stack.len() {
            if self.stack[i].feed.is_some() {
                total -= self.stack[i].bytes();
                self.stack[i].feed = None;
            }
            i += 1;
        }
    }

    /// Back: pop the stack. Inside the cap the popped-to feed shows as it
    /// was, with no refetch; beyond it, its URL is fetched again. At the
    /// bottom, Back leaves the catalogue.
    fn back(&mut self, t: &Theme) -> Action {
        self.searching = None;
        self.feeds.cancel();
        self.descriptions.cancel();
        self.pending_feed = None;
        self.pending_description = None;
        self.search_asked = false;
        if self.stack.len() <= 1 {
            return Action::Pop;
        }
        self.stack.pop();
        match self.stack.last().and_then(|v| v.feed.clone()) {
            Some(feed) => {
                let page = self.stack.last().map_or(0, |v| v.page);
                self.showing = Showing::Feed(feed);
                self.list.page = page;
                self.pager.page = page;
                self.place(t);
                Action::None
            }
            None => {
                let url = self.stack.last().map_or_else(String::new, |v| v.url.clone());
                self.fetch(url, t);
                Action::None
            }
        }
    }

    /// *Next* / *Previous* / a section: follow a link from the showing
    /// feed, remembering the local list page in the stack entry left.
    fn follow(&mut self, url: &str, t: &Theme) {
        if let Some(top) = self.stack.last_mut() {
            top.page = self.list.page;
        }
        self.push(url.to_owned(), t);
    }

    /// The rows for the showing feed: sections with a chevron, books with
    /// their authors and formats. A tap's index is the feed entry's.
    fn reload_rows(&mut self, t: &Theme) {
        let rows = match &self.showing {
            Showing::Feed(feed) => feed.entries.iter().map(row_for).collect(),
            _ => Vec::new(),
        };
        let moved = rows.len() != self.list.rows.len()
            || rows.iter().zip(&self.list.rows).any(|(new, old)| new.label != old.label);
        if moved {
            self.list.cancel_press();
        }
        self.list.rows = rows;
        self.list.place(self.list_rect, t.row2, t.margin);
    }

    /// The server neighbours of the showing feed (its own links, or the
    /// shed stack entry's kept ones).
    fn neighbours(&self) -> (bool, bool) {
        let (has_prev, has_next) = match &self.showing {
            Showing::Feed(feed) => (feed.previous.is_some(), feed.next.is_some()),
            _ => {
                let top = self.stack.last();
                (top.is_some_and(|v| v.previous.is_some()), top.is_some_and(|v| v.next.is_some()))
            }
        };
        (has_prev, has_next)
    }

    /// The server page line: *n of m* when the feed gives its total and
    /// page size, counted from its start index.
    fn server_counter(&self) -> Option<String> {
        let Showing::Feed(feed) = &self.showing else { return None };
        let (total, per) = (feed.total?, feed.per_page?);
        if per == 0 || total == 0 {
            return None;
        }
        let pages = total.div_ceil(per).max(1);
        if pages <= 1 {
            return None;
        }
        let start = feed.start_index.unwrap_or(1);
        let current = ((start.saturating_sub(1) / per) + 1).min(pages);
        Some(format!("{current} of {pages}"))
    }

    /// Takes a feed reply in: a reply for a request this page no longer
    /// waits on (after Back, or a newer fetch) is stale and dropped.
    fn receive_feed(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.feeds.receive() else { return false };
        if self.pending_feed != Some(id) {
            return false;
        }
        self.pending_feed = None;
        match result {
            Ok(Got::Feed(feed)) => {
                let feed = *feed;
                if let Some(top) = self.stack.last_mut() {
                    top.record(&feed);
                }
                self.showing = Showing::Feed(feed);
                self.list.page = 0;
                self.pager.page = 0;
                self.shed();
                self.place(t);
                true
            }
            Ok(_) => false,
            Err(fail) => {
                self.showing = Showing::Failed(fail);
                self.place(t);
                true
            }
        }
    }

    /// Takes a description reply in: the showing feed's search becomes its
    /// template (or none, hiding 🔍 when the description yields nothing).
    fn receive_description(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.descriptions.receive() else { return false };
        if self.pending_description != Some(id) {
            return false;
        }
        self.pending_description = None;
        let template = match result {
            Ok(Got::Description(template)) => template,
            _ => return true,
        };
        let applied = if let Showing::Feed(feed) = &mut self.showing
            && matches!(feed.search, Some(Search::Description(_)))
        {
            feed.search = template.map(Search::Template);
            if let Some(top) = self.stack.last_mut()
                && let Some(kept) = &mut top.feed
            {
                kept.search = feed.search.clone();
            }
            true
        } else {
            false
        };
        if applied {
            self.place(t);
        }
        true
    }

    /// 🔍 tapped: with a template, the keyboard opens; with a description,
    /// it is fetched first and the keyboard opens when its template lands
    /// (or stays hidden when it yields none).
    fn ask_search(&mut self, t: &Theme, cx: &mut EventCx) {
        if self.template().is_some() {
            self.open_search(t);
            return;
        }
        let Showing::Feed(feed) = &self.showing else { return };
        let Some(Search::Description(url)) = &feed.search else { return };
        self.search_asked = true;
        self.pending_description = Some(self.descriptions.request(Ask::Description(url.clone())));
        cx.redraw();
    }

    fn open_search(&mut self, t: &Theme) {
        let l10n = self.store.l10n();
        let mut keyboard = Keyboard::new(&self.store.settings().keyboard_layouts);
        keyboard.set_submit(l10n.t("action-done"));
        keyboard.place(self.screen, t);
        keyboard.visible = false;
        let mut field = TextField::new(l10n.t("catalog-search-placeholder"));
        field.place(Rect::new(
            self.screen.x + t.margin,
            self.screen.y + t.top_bar + t.mm(2.0),
            self.screen.w - 2 * t.margin,
            t.target,
        ));
        self.searching = Some(SearchBox { field, keyboard });
        self.place(t);
        if let Some(search) = &mut self.searching {
            search.keyboard.visible = true;
            search.field.focused = true;
            self.place(t);
        }
    }

    /// Submits the typed query: its URL is built from the template and
    /// pushed like any other feed. An empty query just closes the keyboard.
    fn submit_search(&mut self, t: &Theme) {
        let Some(search) = &self.searching else { return };
        let query = search.field.value().trim().to_owned();
        self.searching = None;
        if query.is_empty() {
            self.place(t);
            return;
        }
        match self.template().and_then(|template| template.search_url(&query)) {
            Some(url) => self.push(url, t),
            None => self.place(t),
        }
    }

    /// A row tapped: a section pushes its feed. A book's sheet arrives with
    /// downloads, so a book row does nothing yet.
    fn tapped(&mut self, index: usize, t: &Theme) {
        let href = match &self.showing {
            Showing::Feed(feed) => feed.entries.get(index).and_then(|e| e.navigation_href().map(str::to_owned)),
            _ => None,
        };
        if let Some(href) = href {
            self.follow(&href, t);
        }
    }

    /// The showing feed's server link for `next`.
    fn server_link(&self, next: bool) -> Option<String> {
        match &self.showing {
            Showing::Feed(feed) => {
                if next {
                    feed.next.clone()
                } else {
                    feed.previous.clone()
                }
            }
            _ => self.stack.last().and_then(|v| if next { v.next.clone() } else { v.previous.clone() }),
        }
    }
}

/// One feed entry as a row: a section (chevron, its summary as text) or a
/// book (authors and formats under its title).
fn row_for(entry: &crate::opds::feed::Entry) -> crate::ui::widgets::list::Row {
    let mut row = crate::ui::widgets::list::Row::new(entry.title.clone());
    match &entry.kind {
        EntryKind::Navigation { .. } => {
            row = row.chevron();
            if let Some(summary) = entry.summary.as_deref().map(plain_summary).filter(|s| !s.is_empty()) {
                row = row.sub(summary);
            }
        }
        EntryKind::Publication { acquisitions } => {
            let mut sub = String::new();
            if !entry.authors.is_empty() {
                sub.push_str(&entry.authors.join(", "));
            }
            let formats = format_list(acquisitions);
            if !formats.is_empty() {
                if !sub.is_empty() {
                    sub.push_str(" · ");
                }
                sub.push_str(&formats);
            }
            if !sub.is_empty() {
                row = row.sub(sub);
            }
        }
    }
    row
}

/// The plain text of an HTML summary, for a section row's second line: the
/// full HTML is the book sheet's. Blocks' text joined, whitespace collapsed.
fn plain_summary(html: &str) -> String {
    let mut out = String::new();
    for block in crate::dictionary::html_blocks(html) {
        if !block.text.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(block.text.trim());
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The formats a book offers that Verso reads, named once each, EPUB first.
fn format_list(acquisitions: &[Acquisition]) -> String {
    let mut seen: Vec<BookFormat> = Vec::new();
    for acquisition in acquisitions {
        if let Some(format) = acquisition.format
            && acquisition.access != crate::opds::feed::Access::Other
            && !seen.contains(&format)
        {
            seen.push(format);
        }
    }
    seen.sort_by_key(|f| format_rank(*f));
    seen.iter().map(|f| format_name(*f)).collect::<Vec<_>>().join(", ")
}

fn format_name(format: BookFormat) -> &'static str {
    match format {
        BookFormat::Epub => "EPUB",
        BookFormat::Pdf => "PDF",
        BookFormat::Comic => "CBZ",
        BookFormat::Fb2 => "FB2",
        BookFormat::Text => "TXT",
        BookFormat::Markdown => "MD",
    }
}

fn format_rank(format: BookFormat) -> u8 {
    match format {
        BookFormat::Epub => 0,
        BookFormat::Pdf => 1,
        BookFormat::Comic => 2,
        BookFormat::Fb2 => 3,
        BookFormat::Text => 4,
        BookFormat::Markdown => 5,
    }
}

impl Screen for Catalog {
    fn name(&self) -> &'static str {
        "Catalogue"
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.top.draw(cx);
        if self.searchable() && self.searching.is_none() {
            self.search_button.draw(cx);
        }
        match &self.showing {
            Showing::Loading => {
                let line = Rect::new(
                    self.screen.x + t.margin,
                    self.screen.y + t.top_bar + t.mm(4.0),
                    self.screen.w - 2 * t.margin,
                    t.row,
                );
                cx.line(&cx.l10n.t("catalog-loading"), t.body.gray(INK2), line, HAlign::Left);
            }
            Showing::Feed(_) => {
                self.list.draw(cx);
            }
            Showing::Failed(fail) => {
                let line = Rect::new(
                    self.screen.x + t.margin,
                    self.screen.y + t.top_bar + t.mm(4.0),
                    self.screen.w - 2 * t.margin,
                    t.row,
                );
                cx.paragraph(&fail.message(cx.l10n), t.body.gray(INK2), line, HAlign::Left);
                self.retry_button.draw(cx);
            }
        }
        if let Some(search) = &self.searching {
            search.field.draw(cx);
            if search.keyboard.visible {
                search.keyboard.draw(cx);
            }
        } else if matches!(self.showing, Showing::Feed(_)) {
            self.draw_footer(cx);
        }
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        cx.redraw();
        let t = cx.theme;
        if self.top.on_gesture(&g) {
            return self.back(t);
        }
        if self.searching.is_some() {
            let mut submit = false;
            if self.searching.as_ref().is_some_and(|s| s.keyboard.visible) {
                let input = match &mut self.searching {
                    Some(search) => search.keyboard.on_gesture_inside(&g, t),
                    None => None,
                };
                match input {
                    Some(Some(TextInput::Submit)) => submit = true,
                    Some(Some(input)) => {
                        if let Some(search) = &mut self.searching {
                            search.field.edit(&input);
                        }
                    }
                    Some(None) => submit = true,
                    None => {}
                }
                if submit {
                    self.submit_search(t);
                    return Action::None;
                }
                self.place(t);
                return Action::None;
            }
            if self.searching.as_mut().is_some_and(|s| s.field.on_gesture(&g)) {
                if let Some(search) = &mut self.searching {
                    search.keyboard.visible = true;
                    search.field.focused = true;
                }
                self.place(t);
                return Action::None;
            }
            return Action::None;
        }
        if self.searchable() && self.pending_description.is_none() && self.search_button.on_gesture(&g) {
            self.ask_search(t, cx);
            return Action::None;
        }
        if matches!(self.showing, Showing::Failed(_)) && self.retry_button.on_gesture(&g) {
            let url = self.stack.last().map_or_else(String::new, |v| v.url.clone());
            self.fetch(url, t);
            return Action::None;
        }
        let (has_prev, has_next) = self.neighbours();
        if has_prev && self.prev_button.on_gesture(&g) {
            if let Some(url) = self.server_link(false) {
                self.follow(&url, t);
            }
            return Action::None;
        }
        if has_next && self.next_button.on_gesture(&g) {
            if let Some(url) = self.server_link(true) {
                self.follow(&url, t);
            }
            return Action::None;
        }
        // Local paging by swipe and the local pager, in the rows' area.
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.rect().contains(from)
        {
            match dir {
                Direction::Left => {
                    if let Some(page) = self.pager.on_swipe(dir) {
                        self.list.page = page;
                    } else if has_next && let Some(url) = self.server_link(true) {
                        self.follow(&url, t);
                    }
                    return Action::None;
                }
                Direction::Right => {
                    if let Some(page) = self.pager.on_swipe(dir) {
                        self.list.page = page;
                    } else if has_prev && let Some(url) = self.server_link(false) {
                        self.follow(&url, t);
                    }
                    return Action::None;
                }
                _ => {}
            }
        }
        if self.pager.visible()
            && let Some(crate::ui::widgets::PagerEvent::Changed(page)) = self.pager.on_gesture(&g)
        {
            self.list.page = page;
            return Action::None;
        }
        if let Some(ListEvent::Tapped(i)) = self.list.on_gesture(&g) {
            self.tapped(i, t);
        }
        Action::None
    }

    fn on_key(&mut self, key: KeyAction, cx: &mut EventCx) -> Action {
        cx.redraw();
        if self.searching.is_some() {
            return Action::None;
        }
        if !matches!(self.showing, Showing::Feed(_)) {
            return Action::None;
        }
        match key {
            KeyAction::PageNext => {
                if let Some(page) = self.pager.on_key(key) {
                    self.list.page = page;
                } else if let Some(url) = self.server_link(true) {
                    self.follow(&url, cx.theme);
                }
            }
            KeyAction::PagePrev => {
                if let Some(page) = self.pager.on_key(key) {
                    self.list.page = page;
                } else if let Some(url) = self.server_link(false) {
                    self.follow(&url, cx.theme);
                }
            }
        }
        Action::None
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        let Some(search) = &mut self.searching else { return false };
        match input {
            TextInput::Submit | TextInput::Dismiss => {
                self.submit_search(cx.theme);
            }
            _ => {
                search.field.edit(input);
            }
        }
        cx.redraw();
        true
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        let mut changed = self.receive_feed(cx.theme);
        changed |= self.receive_description(cx.theme);
        // A description that landed with a template opens the keyboard the
        // reader asked for when they tapped 🔍.
        if self.search_asked && self.pending_description.is_none() && self.template().is_some() {
            self.search_asked = false;
            self.open_search(cx.theme);
            changed = true;
        }
        if changed {
            cx.redraw();
        }
    }

    fn busy(&self) -> bool {
        self.pending_feed.is_some() || self.pending_description.is_some()
    }

    fn on_sleep(&mut self) {
        self.hold = None;
    }

    fn on_wake(&mut self, _now: Instant) {
        if self.hold.is_none() {
            self.hold = self.service.hold_wifi();
        }
    }
}

impl Catalog {
    /// The footer under the rows: the local pager (when the feed's entries
    /// paginate), *Previous* and *Next* where the server links them, and
    /// the server's *n of m* between them when its total is known.
    fn draw_footer(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        if self.pager.visible() {
            self.pager.draw(cx);
        }
        let (has_prev, has_next) = self.neighbours();
        if has_prev {
            self.prev_button.draw(cx);
        }
        if has_next {
            self.next_button.draw(cx);
        }
        if let Some(counter) = self.server_counter() {
            let footer = Rect::new(
                self.screen.x + t.margin,
                self.screen.bottom() - t.margin - t.button_h,
                self.screen.w - 2 * t.margin,
                t.button_h,
            );
            let line = Rect::new(footer.x + footer.w / 3, footer.y, footer.w / 3, footer.h);
            cx.line(&counter, t.small.gray(INK2), line, HAlign::Center);
        }
    }
}

#[cfg(test)]
mod tests;
