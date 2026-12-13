//! One catalogue open: its feeds as text rows — sections to tap into, books
//! opening a sheet with the cover, details, summary and one *Download*
//! button per readable format (or *Open* for a book already in the
//! library) — paging through the feed's entries locally
//! and through the server's *Previous* and *Next* links, Back up the
//! visited stack, and 🔍 where the server offers search. Fetches run on
//! short-lived threads through [`CatalogueClient`], at most three at a time,
//! each worker with its own mailbox so a description fetch never cancels a
//! feed fetch and a cover fetch never cancels either; only the newest
//! request's reply arrives, by generation, so a stale reply after Back is
//! dropped. Parsing and cover decoding happen on the thread; the UI gets a
//! finished [`Feed`] or a scaled cover. Downloads run on
//! [`crate::opds::downloads::Downloads`], shared through the store; opening
//! the page activates it (with the page's waker) so the cold records load on
//! its thread, and rows and the sheet follow its `Status::revision`. An
//! open catalogue holds Wi-Fi in Automatic mode, like an open Wikipedia
//! tab, dropping the hold on sleep and taking it again on wake; with
//! Automatic mode off and Wi-Fi off nothing is requested and the page shows
//! lookup's Wi-Fi-off note.
//!
//! The stack keeps its parsed feeds until they would pass [`STACK_BYTES`];
//! beyond that only the URL (and the page's local list page, and its server
//! neighbours kept in the entry) is kept, and Back fetches that feed again.
//! Turning the screen goes back to the Library: the page is not in
//! `RelayoutState`.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::geom::Rect;
use crate::gfx::{ColorMode, HAlign, Icon};
use crate::i18n::L10n;
use crate::library::covers::{self, CoverImage};
use crate::library::format::BookFormat;
use crate::lock::MutexExt;
use crate::net::FetchError;
use crate::opds::atom::{self, FEED_LIMIT};
use crate::opds::client::{Auth, CatalogueClient, ClientError, log_host};
use crate::opds::downloads::{Download, DownloadError, Downloads, Key, Status, Step};
use crate::opds::feed::{Access, Acquisition, ENTRY_LIMIT, Entry, EntryKind, Feed, Search};
use crate::opds::opensearch::{DESCRIPTION_LIMIT, Template};
use crate::platform::wifi::{Hold, Keeper, Link, Wait};
use crate::platform::{KeyAction, TextInput, Waker};
use crate::screens::books::{cover_title_style, synopsis_html};
use crate::screens::dictionary::styled_blocks;
use crate::screens::paged_text::PagedText;
use crate::screens::{Action, EventCx, Screen};
use crate::store::{Catalog as SavedCatalog, Store};
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{INK, INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, ButtonKind, IconButton, Keyboard, List, ListEvent, Pager, Sheet, TextField, TopBar};

/// The most bytes one cover fetch may hold (the thumbnail link preferred).
const COVER_LIMIT: u64 = 2 * 1024 * 1024;
/// The most pixels a cover may decode to (about 4 MP, as the plan bounds).
const COVER_PIXELS: u64 = 4 * 1024 * 1024;
/// The cover slot in the book sheet, on a monochrome screen.
const COVER_W: u32 = covers::WIDTH;
const COVER_H: u32 = covers::HEIGHT;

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

/// What one fetch thread was asked for: a feed at `url`, the OpenSearch
/// description a feed's search still needs, or a book's cover. The id is
/// the mailbox's generation, so a reply for a superseded request is
/// dropped.
#[derive(Clone, Debug)]
enum Ask {
    Feed(String),
    Description(String),
    Cover(String),
}

/// What a fetch thread answers. A cover that fails to fetch, or decodes
/// past the pixel cap, or isn't an image at all, is `Ok(None)`: the sheet
/// shows its placeholder, as it does for a book with no cover link.
#[derive(Clone, Debug)]
enum Got {
    Feed(Box<Feed>),
    /// The description's template, when it yields one. `None` hides 🔍.
    Description(Option<Template>),
    Cover(Option<CoverImage>),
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
    /// The colour mode covers decode to.
    color: ColorMode,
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
    fn new(store: &Store, catalog: &SavedCatalog) -> Arc<Self> {
        Self::with(
            store.wifi(),
            Box::new(crate::platform::wifi::link),
            WIFI_WAIT,
            store.catalog_auth(catalog),
            catalog.url.clone(),
            store.color_mode(),
        )
    }

    #[cfg(test)]
    fn for_test(
        keeper: Arc<Keeper>,
        link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
        wait: Duration,
        catalog: &SavedCatalog,
        auth: Arc<Auth>,
    ) -> Arc<Self> {
        Self::with(keeper, link, wait, auth, catalog.url.clone(), ColorMode::Gray8)
    }

    fn with(
        keeper: Arc<Keeper>,
        link: Box<dyn Fn() -> anyhow::Result<Link> + Send + Sync>,
        wait: Duration,
        auth: Arc<Auth>,
        address: String,
        color: ColorMode,
    ) -> Arc<Self> {
        Arc::new(Self { keeper, link, wait, auth, address, color, queue: Mutex::default() })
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
                let answer = client.get_feed(url, FEED_LIMIT).map_err(FetchFail::from)?;
                let content_type = answer.content_type.as_deref().unwrap_or("");
                if atom::looks_like_html(content_type, &answer.body) {
                    log::info!("catalogues: feed at {}: not a catalogue", log_host(url));
                    return Err(FetchFail::NotCatalog);
                }
                let feed = crate::opds::json::parse_any(&answer.body, &answer.final_url, content_type)
                    .map_err(|_| FetchFail::NotCatalog)?;
                Ok(Got::Feed(Box::new(feed)))
            }
            Ask::Description(url) => {
                let answer = client.get(url, DESCRIPTION_LIMIT).map_err(FetchFail::from)?;
                let template = crate::opds::opensearch::parse(&answer.body, &answer.final_url).ok().flatten();
                Ok(Got::Description(template))
            }
            Ask::Cover(url) => {
                // A failed or undecodable cover is no cover, never an
                // error the sheet must explain: the placeholder stands.
                let cover = client.get(url, COVER_LIMIT).ok().and_then(|answer| scale_cover(&answer.body, self.color));
                Ok(Got::Cover(cover))
            }
        }
    }
}

/// Decodes a fetched cover to the sheet's slot, on white: the byte cap
/// is the fetch's, the pixel cap (about 4 MP) is checked on the
/// decoder's dimensions before any pixel is decoded, so a small file
/// claiming a huge image is refused cheaply. SVG covers go through the
/// library's renderer (`covers::from_bytes`), which bounds them itself.
fn scale_cover(bytes: &[u8], color: ColorMode) -> Option<CoverImage> {
    use image::{ImageDecoder, ImageReader};
    use std::io::Cursor;
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let is_svg = bytes.iter().take(1024).any(|b| *b == b'<') && bytes.windows(4).take(64).any(|w| w == b"<svg");
    if !is_svg {
        if !matches!(
            reader.format(),
            Some(
                image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP | image::ImageFormat::Gif
            )
        ) {
            return None;
        }
        let decoder = reader.into_decoder().ok()?;
        let (w, h) = decoder.dimensions();
        if w == 0 || h == 0 || w as u64 * h as u64 > COVER_PIXELS {
            return None;
        }
    }
    covers::from_bytes(bytes, COVER_W, COVER_H, color).ok()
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
/// list page within the feed, kept either way. The feed is an `Arc` shared
/// with the shown page, so showing and caching never clone it; a description
/// reply that resolves the feed's search replaces both with a fresh `Arc`.
#[derive(Clone)]
struct Visited {
    url: String,
    feed: Option<Arc<Feed>>,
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
        self.feed.as_ref().map_or(0, |feed| feed_bytes(feed))
    }

    fn record(&mut self, feed: &Arc<Feed>) {
        self.previous = feed.previous.clone();
        self.next = feed.next.clone();
        self.feed = Some(feed.clone());
    }
}

/// The bytes a parsed feed retains: titles, authors, summaries and every
/// retained link's href (the plan's counting rule), plus the `Vec` storage
/// behind them (capacity, not length: a vector that grew then shrank still
/// holds its allocation) and each entry's own storage.
fn feed_bytes(feed: &Feed) -> usize {
    let mut bytes = std::mem::size_of::<Feed>();
    bytes += feed.title.len();
    bytes += feed.next.as_deref().map_or(0, str::len);
    bytes += feed.previous.as_deref().map_or(0, str::len);
    bytes += feed.up.as_deref().map_or(0, str::len);
    bytes += feed.start.as_deref().map_or(0, str::len);
    bytes += match &feed.search {
        Some(Search::Template(t)) => t.as_str().len() + std::mem::size_of::<Template>(),
        Some(Search::Description(u)) => u.capacity(),
        None => 0,
    };
    bytes += feed.entries.capacity() * std::mem::size_of::<Entry>();
    for entry in &feed.entries {
        bytes += std::mem::size_of::<Entry>();
        bytes += entry.id.capacity() + entry.title.capacity();
        bytes += entry.summary.as_deref().map_or(0, str::len);
        bytes += entry.series.as_deref().map_or(0, str::len);
        bytes += entry.language.as_deref().map_or(0, str::len);
        bytes += entry.cover.as_deref().map_or(0, str::len);
        bytes += entry.thumbnail.as_deref().map_or(0, str::len);
        bytes += entry.authors.capacity() * std::mem::size_of::<String>();
        for author in &entry.authors {
            bytes += author.capacity();
        }
        match &entry.kind {
            EntryKind::Navigation { href } => bytes += href.capacity(),
            EntryKind::Publication { acquisitions } => {
                bytes += acquisitions.capacity() * std::mem::size_of::<Acquisition>();
                for acquisition in acquisitions {
                    bytes += std::mem::size_of::<Acquisition>();
                    bytes += acquisition.href.capacity();
                    bytes += acquisition.title.as_deref().map_or(0, str::len);
                }
            }
        }
    }
    bytes
}

/// What the page shows: the feed loading, its rows, or its failure. The feed
/// is the stack top's `Arc`, shared with the cache rather than cloned; a
/// description reply replaces both with a fresh `Arc`.
#[derive(Clone, Debug)]
enum Showing {
    Loading,
    Feed(Arc<Feed>),
    Failed(FetchFail),
}

/// Search's field and keyboard, while the keyboard is up.
struct SearchBox {
    field: TextField,
    keyboard: Keyboard,
}

/// What the book sheet shows, from the download service's status: the
/// book is in the library, a download is queued or running, it failed
/// (with why), or nothing yet. `Gone` is a recorded download whose book
/// is no longer in the library: the sheet says so and offers *Download*
/// again, like a failure. The `sample` on a busy or failed state says
/// the job in flight (or just failed) is a sample file, so the sheet
/// can tell a sample downloading from the full book downloading — and
/// while a sample is in flight the full formats stay offered, since a
/// sample in flight is not the book.
#[derive(Clone, Debug, PartialEq)]
enum BookState {
    Available,
    InLibrary,
    Gone,
    Waiting { sample: bool },
    Working(Step, bool),
    Failed(DownloadError, bool),
}

impl BookState {
    /// The sheet's and rows' state from the status. A live job or a
    /// failure outranks a record: a retry queued after the book it
    /// replaces went gone must show its progress (and its failure),
    /// never *In library* off the stale record — which the sheet
    /// forgets when it turns out gone, so the retry records afresh.
    /// Whether a recorded book is still there is the library's to
    /// say; `from_status` doesn't know, so it never returns `Gone`.
    fn from_status(status: &Status, catalog_id: &str, entry_id: &str) -> Self {
        Self::from_status_sample(status, catalog_id, entry_id, false)
    }

    /// As [`from_status`](Self::from_status), with whether the entry's
    /// job in flight is a sample — the sheet knows which acquisition
    /// the reader tapped; the rows, which only render the entry, pass
    /// `false` (a sample's row reads like any download's, and its
    /// value is the step's line either way).
    fn from_status_sample(status: &Status, catalog_id: &str, entry_id: &str, sample: bool) -> Self {
        let key = Key { catalog: catalog_id.to_owned(), entry: entry_id.to_owned() };
        if let Some((working, step)) = &status.working
            && *working == key
        {
            return BookState::Working(step.clone(), sample);
        }
        if status.queued.contains(&key) {
            return BookState::Waiting { sample };
        }
        if let Some((_, error)) = status.failed.iter().find(|(failed, _)| *failed == key) {
            return BookState::Failed(error.clone(), sample);
        }
        if status.book(catalog_id, entry_id).is_some() {
            return BookState::InLibrary;
        }
        BookState::Available
    }

    fn busy(&self) -> bool {
        matches!(self, BookState::Waiting { .. } | BookState::Working(..))
    }

    /// Whether a full (non-sample) download is queued or running: the
    /// sheet then shows progress with *Cancel* and no format buttons.
    /// A sample in flight keeps the full formats offered instead.
    fn busy_full(&self) -> bool {
        self.busy() && !self.sample()
    }

    /// Whether the job this state describes is a sample file.
    fn sample(&self) -> bool {
        match self {
            BookState::Waiting { sample } => *sample,
            BookState::Working(_, sample) => *sample,
            BookState::Failed(_, sample) => *sample,
            _ => false,
        }
    }
}

/// One format button in the sheet: the acquisition it downloads (an index
/// into the entry's acquisitions), its label, and whether it's a sample.
#[derive(Clone, Debug)]
struct FormatButton {
    acquisition: usize,
    label: String,
    sample: bool,
}

/// The sheet's format buttons: one per readable format (the first free
/// file of each, EPUB first, then the format rank — a second file in the
/// same format, which some servers list twice, gets no second button
/// saying the same thing), plus one *Sample* button per format that has
/// a sample file (the first sample of it — a server listing the sample
/// twice gets one button, not two saying *Sample*). A format Verso
/// doesn't read, and a buy/borrow link, get no button; with none at all
/// the sheet shows *Not available in Verso*.
fn format_buttons(entry: &Entry, l10n: L10n) -> Vec<FormatButton> {
    let mut buttons: Vec<FormatButton> = Vec::new();
    let mut seen: Vec<BookFormat> = Vec::new();
    let mut seen_samples: Vec<BookFormat> = Vec::new();
    for (i, a) in entry.acquisitions().iter().enumerate() {
        if !a.downloadable() {
            continue;
        }
        let format = a.format.expect("downloadable has a format");
        let sample = a.access == Access::Sample;
        if sample {
            if seen_samples.contains(&format) {
                continue;
            }
            seen_samples.push(format);
        } else {
            if seen.contains(&format) {
                continue;
            }
            seen.push(format);
        }
        let label = if sample {
            l10n.fmt("catalog-sample", &[])
        } else if entry.acquisitions().iter().filter(|x| x.downloadable()).count() == 1 {
            l10n.t("catalog-download").into_owned()
        } else {
            l10n.fmt("catalog-download-format", &[("format", format_name(format).into())])
        };
        buttons.push(FormatButton { acquisition: i, label, sample });
    }
    buttons.sort_by_key(|b| {
        let a = &entry.acquisitions()[b.acquisition];
        (format_rank(a.format.unwrap_or(BookFormat::Text)), u8::from(b.sample), b.acquisition)
    });
    buttons
}

/// The book sheet: the cover, the details and the paged summary, and
/// below them the format buttons, progress with *Cancel*, or *Open*
/// for a book already in the library. A recorded book that's gone
/// shows the gone note and the format buttons again.
struct BookSheet {
    entry: Entry,
    cover: Option<CoverImage>,
    pending_cover: bool,
    text: PagedText,
    sheet: Sheet,
    format_buttons: Vec<(Button, usize)>,
    /// The button page showing, when the formats don't all fit (see
    /// `place`): buttons are paged so every format stays reachable
    /// on a small screen instead of running off the sheet's top.
    buttons_page: usize,
    /// Whether the format buttons need paging at the placed size.
    buttons_paged: bool,
    /// Which format-page prev/next arrows are on show.
    pager_row: Option<(Button, Button)>,
    /// The acquisition the reader tapped to download, until the job
    /// settles: it tells the sheet whether that job is a sample.
    /// The status alone keys by entry, not by acquisition.
    pending_acquisition: Option<usize>,
    cancel_button: Button,
    open_button: Button,
    note: Option<String>,
    note_rect: Rect,
    cover_rect: Rect,
    text_rect: Rect,
    buttons_rect: Rect,
    state: BookState,
}

impl BookSheet {
    #[allow(clippy::too_many_arguments)]
    fn new(
        t: &Theme,
        screen: Rect,
        entry: &Entry,
        catalog_id: &str,
        status: &Status,
        cover: Option<CoverImage>,
        pending_cover: bool,
        l10n: L10n,
    ) -> Self {
        let state = BookState::from_status(status, catalog_id, &entry.record_id());
        let mut details = String::new();
        if !entry.authors.is_empty() {
            details.push_str(&l10n.fmt("book-details-author", &[("author", entry.authors.join(", ").into())]));
        }
        if let Some(series) = &entry.series
            && !series.trim().is_empty()
        {
            if !details.is_empty() {
                details.push_str("\n\n");
            }
            details.push_str(&l10n.fmt("book-details-series", &[("series", series.clone().into())]));
        }
        if let Some(language) = &entry.language
            && !language.trim().is_empty()
        {
            if !details.is_empty() {
                details.push_str("\n\n");
            }
            let name = crate::screens::format::language_label(language, l10n).into_owned();
            details.push_str(&l10n.fmt("book-details-language", &[("language", name.into())]));
        }
        let formats = format_list(entry.acquisitions());
        if !formats.is_empty() {
            if !details.is_empty() {
                details.push_str("\n\n");
            }
            details.push_str(&formats);
        }
        let summary = entry.summary.as_deref().unwrap_or("").trim();
        let html = if summary.is_empty() {
            String::new()
        } else {
            let markup = summary
                .match_indices('<')
                .any(|(i, _)| summary[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!'));
            if markup { summary.to_owned() } else { synopsis_html(summary) }
        };
        // A missing summary is just no summary: the details lead and
        // the text is the details alone. Nothing is loading here —
        // the feed is parsed whole before the sheet opens — so no
        // *Loading…* placeholder stands in for an absent one.
        let blocks: Vec<_> = styled_blocks(&crate::dictionary::html_blocks(&html), t, l10n).collect();
        // The details lead the paged text, so they never share its lines.
        let mut lead: Vec<_> = styled_blocks(&[crate::dictionary::Block::plain(details.clone())], t, l10n).collect();
        lead.extend(blocks);
        let blocks = lead;
        let text = PagedText::new(blocks, "catalogue summary");
        let height = if screen.w > screen.h { screen.h } else { screen.h * 3 / 4 };
        let sheet = crate::screens::update::sheet(entry.title.clone(), height, screen, t);
        let mut this = Self {
            entry: entry.clone(),
            cover,
            pending_cover,
            text,
            sheet,
            format_buttons: Vec::new(),
            buttons_page: 0,
            buttons_paged: false,
            pager_row: None,
            pending_acquisition: None,
            cancel_button: Button::new(l10n.t("common-cancel"), ButtonKind::Secondary),
            open_button: Button::new(l10n.t("library-action-open"), ButtonKind::Primary),
            note: None,
            note_rect: Rect::default(),
            cover_rect: Rect::default(),
            text_rect: Rect::default(),
            buttons_rect: Rect::default(),
            state: BookState::Available,
        };
        this.set_state(state, status, t, l10n);
        let _ = (catalog_id, pending_cover);
        this
    }

    /// Rebuilds the buttons for `state` (the format buttons, progress
    /// with *Cancel*, or *Open*) and lays the sheet out again.
    fn set_state(&mut self, state: BookState, status: &Status, t: &Theme, l10n: L10n) {
        self.state = state.clone();
        self.note = match &state {
            BookState::Available => {
                if format_buttons(&self.entry, l10n).is_empty() {
                    Some(l10n.t("catalog-not-available").into_owned())
                } else {
                    None
                }
            }
            BookState::InLibrary => Some(l10n.t("catalog-in-library").into_owned()),
            BookState::Gone => Some(l10n.t("catalog-book-gone").into_owned()),
            BookState::Waiting { .. } => Some(l10n.t("catalog-state-waiting").into_owned()),
            BookState::Working(step, _) => Some(state_line(step, l10n)),
            BookState::Failed(error, _) => Some(download_error_line(error, l10n)),
        };
        let _ = status;
        self.place(t, l10n);
    }

    /// The format buttons the sheet offers in `state`: all of them when
    /// untried, failed or gone; while a *full* download is busy, none
    /// (the busy row carries *Cancel* instead); while a *sample* is
    /// busy or has just failed, the full formats stay offered — a
    /// sample in flight is not the book, and downloading it must not
    /// hide *Download EPUB* behind its progress. *Sample* itself is
    /// never offered twice: the tapped sample's button goes, the
    /// others stay (a second sample format is its own button).
    fn visible_format_buttons(&self, l10n: L10n) -> Vec<FormatButton> {
        let buttons = format_buttons(&self.entry, l10n);
        match &self.state {
            BookState::InLibrary => Vec::new(),
            BookState::Waiting { .. } | BookState::Working(..) if !self.state.sample() => Vec::new(),
            BookState::Waiting { .. } | BookState::Working(..) | BookState::Failed(_, true) => {
                buttons.into_iter().filter(|b| !(b.sample && Some(b.acquisition) == self.pending_acquisition)).collect()
            }
            _ => buttons,
        }
    }

    fn place(&mut self, t: &Theme, l10n: L10n) {
        let c = self.sheet.content(t);
        let gap = t.mm(3.0);
        let bottom = t.mm(3.0);
        let offered = self.visible_format_buttons(l10n);
        let busy_full = self.state.busy_full();
        // Buttons at the bottom: the format buttons in a column, else
        // Cancel (while busy with a full download) or Open (in the
        // library) at the right. A column taller than the sheet can
        // hold pages: the first page fills what's here, *Previous* /
        // *Next* page through the rest, so every format is reachable
        // on a small screen instead of running off the top. The note
        // always stands clear of the text, and the text keeps a
        // minimum strip, below.
        let in_library = self.state == BookState::InLibrary;
        // What the column may use: the sheet's content height less the
        // note row (and its gaps) and less a minimum text strip. The
        // pager row, when paged, takes one more button-height slot, so
        // a paged column budgets for it: estimate the page size from
        // the height without it, and if that already pages, shrink by
        // the row (the estimate without it can stand one button too
        // tall). Two passes settle it; the note and the text strip
        // then always stand inside the sheet.
        let step = t.button_h + gap;
        let note_h = gap + t.row + gap;
        let min_text = t.row * 2;
        let room = (c.h - bottom - note_h - min_text).max(step);
        let mut per_page = (room / step).max(1) as usize;
        if offered.len() > per_page {
            per_page = ((room - step) / step).max(1) as usize;
        }
        let paged = offered.len() > per_page;
        let pages = if paged { offered.len().div_ceil(per_page).max(1) } else { 1 };
        self.buttons_page = self.buttons_page.min(pages - 1);
        let shown: &[FormatButton] = if paged {
            let start = self.buttons_page * per_page;
            &offered[start..(start + per_page).min(offered.len())]
        } else {
            &offered
        };
        self.buttons_paged = paged;
        self.pager_row = None;
        // The column's height: the shown buttons, plus the pager row.
        let column_h = if busy_full || in_library {
            t.button_h
        } else {
            let mut h = shown.len().max(1) as i32 * t.button_h + (shown.len().max(1) as i32 - 1) * gap;
            if paged {
                h += gap + t.button_h;
            }
            h
        };
        self.buttons_rect = Rect::new(c.x, c.bottom() - bottom - column_h, c.w, column_h);
        let y = self.buttons_rect.y;
        self.format_buttons.clear();
        if !busy_full && !in_library {
            for (k, b) in shown.iter().enumerate() {
                let first_full = !b.sample && shown.iter().all(|x| x.sample || x.acquisition >= b.acquisition);
                let kind =
                    if first_full && self.buttons_page == 0 { ButtonKind::Primary } else { ButtonKind::Secondary };
                let mut button = Button::new(b.label.clone(), kind);
                button.place(Rect::new(c.x, y + k as i32 * step, c.w, t.button_h), t);
                self.format_buttons.push((button, b.acquisition));
            }
            if paged {
                let pager_y = y + shown.len() as i32 * step;
                let half = (c.w - gap) / 2;
                let mut prev = Button::new(l10n.t("catalog-prev"), ButtonKind::Secondary);
                prev.place(Rect::new(c.x, pager_y, half, t.button_h), t);
                prev.enabled = self.buttons_page > 0;
                let mut next = Button::new(l10n.t("catalog-next"), ButtonKind::Secondary);
                next.place(Rect::new(c.right() - half, pager_y, half, t.button_h), t);
                next.enabled = self.buttons_page + 1 < pages;
                self.pager_row = Some((prev, next));
            }
        }
        let half = (c.w - gap) / 2;
        self.cancel_button.place(Rect::new(c.x, y, half, t.button_h), t);
        self.cancel_button.enabled = self.state.busy();
        self.open_button.place(Rect::new(c.right() - half, y, half, t.button_h), t);
        self.open_button.enabled = in_library;
        // The note (progress, failure, …) over the buttons, always
        // inside the sheet: the column was capped to leave it room
        // (and the text its strip) above.
        self.note_rect = Rect::new(c.x, y - gap - t.row, c.w, t.row);
        // The cover at the top left; the paged text (details first, then
        // the summary) beside it, running down past the cover's bottom,
        // so a tall cover never squeezes it into a strip. The slot is
        // reserved whenever the sheet has a cover to show — fetched,
        // still fetching, or known to have failed (the placeholder):
        // the text's width never jumps when a cover lands or fails.
        // A book with no cover link at all reserves nothing, and the
        // text takes the full width.
        let cover_w = (COVER_W as i32).min(c.w / 3).max(t.mm(20.0));
        let cover_h = cover_w * 3 / 2;
        self.cover_rect = Rect::new(c.x, c.y, cover_w, cover_h);
        let has_side =
            self.cover.is_some() || self.pending_cover || self.entry.thumbnail.is_some() || self.entry.cover.is_some();
        let floor = self.note_rect.y - gap;
        self.text_rect = if has_side {
            let x = self.cover_rect.right() + gap;
            Rect::new(x, c.y, c.right() - x, (floor - c.y).max(1))
        } else {
            Rect::new(c.x, c.y, c.w, (floor - c.y).max(1))
        };
        self.text.place(self.text_rect, t);
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.sheet.draw(cx);
        let has_cover_slot =
            self.cover.is_some() || self.pending_cover || self.entry.thumbnail.is_some() || self.entry.cover.is_some();
        if let Some(cover) = &self.cover {
            cover.blit(cx.canvas, self.cover_rect);
            cx.canvas.stroke_rounded_rect(self.cover_rect, t.radius, t.border as f32, INK);
        } else if has_cover_slot {
            cx.canvas.fill_rounded_rect(self.cover_rect, t.radius, PAPER);
            cx.canvas.stroke_rounded_rect(self.cover_rect, t.radius, t.border as f32, INK);
            let inset = t.mm(2.0).min(self.cover_rect.w / 12);
            let title = Rect::new(
                self.cover_rect.x + inset,
                self.cover_rect.y + self.cover_rect.h / 8,
                self.cover_rect.w - 2 * inset,
                self.cover_rect.h * 3 / 5,
            );
            let style = cover_title_style(cx.text, &self.entry.title, title.w, t);
            cx.paragraph(&self.entry.title, style, title, HAlign::Center);
            cx.hline(
                self.cover_rect.y + self.cover_rect.h * 3 / 4,
                self.cover_rect.x + self.cover_rect.w * 2 / 5,
                self.cover_rect.x + self.cover_rect.w * 3 / 5,
                t.hairline,
                INK,
            );
            if !self.entry.authors.is_empty() {
                cx.line(
                    &self.entry.authors.join(", "),
                    t.caption.gray(INK2),
                    Rect::new(
                        self.cover_rect.x + inset,
                        self.cover_rect.bottom() - self.cover_rect.h / 6,
                        self.cover_rect.w - 2 * inset,
                        self.cover_rect.h / 8,
                    ),
                    HAlign::Center,
                );
            }
        }
        self.text.draw(cx);
        if let Some(note) = &self.note {
            cx.line(
                note,
                t.small.gray(if matches!(self.state, BookState::Failed(..)) { INK } else { INK2 }),
                self.note_rect,
                HAlign::Left,
            );
        }
        for (button, _) in &self.format_buttons {
            button.draw(cx);
        }
        if let Some((prev, next)) = &self.pager_row {
            prev.draw(cx);
            next.draw(cx);
        }
        if self.state.busy_full() {
            self.cancel_button.draw(cx);
        }
        if self.state == BookState::InLibrary {
            self.open_button.draw(cx);
        }
    }

    /// The format button tapped, as its acquisition's index; `None` for
    /// a tap elsewhere. *Cancel* cancels, *Open* opens the downloaded
    /// book, `Close` closes.
    fn on_gesture(&mut self, g: &Gesture) -> Option<SheetChoice> {
        if self.sheet.on_gesture(g) {
            return Some(SheetChoice::Close);
        }
        for (button, acquisition) in &mut self.format_buttons {
            if button.on_gesture(g) {
                return Some(SheetChoice::Download(*acquisition));
            }
        }
        // The format column's pager: taps on its arrows only — a swipe
        // here belongs to the summary's pages, never to the buttons.
        if let Some((prev, next)) = &mut self.pager_row {
            if prev.enabled && prev.on_gesture(g) {
                self.buttons_page = self.buttons_page.saturating_sub(1);
                return Some(SheetChoice::Repage);
            }
            if next.enabled && next.on_gesture(g) {
                self.buttons_page += 1;
                return Some(SheetChoice::Repage);
            }
        }
        if self.state.busy_full() && self.cancel_button.on_gesture(g) {
            return Some(SheetChoice::Cancel);
        }
        if self.state == BookState::InLibrary && self.open_button.on_gesture(g) {
            return Some(SheetChoice::Open);
        }
        self.text.on_gesture(g);
        None
    }

    fn on_key(&mut self, key: KeyAction) -> bool {
        self.text.on_key(key)
    }
}

/// What a tap on the book sheet asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SheetChoice {
    Close,
    Download(usize),
    Cancel,
    Open,
    /// The format column paged: re-lay the sheet out.
    Repage,
}

/// A working step as the sheet's note.
fn state_line(step: &Step, l10n: L10n) -> String {
    match step {
        Step::Preparing => l10n.t("catalog-state-preparing").into_owned(),
        Step::Downloading { done, total } => {
            l10n.fmt("catalog-state-downloading", &[("percent", (*done * 100 / (*total).max(1)).into())])
        }
        Step::Finishing => l10n.t("catalog-state-finishing").into_owned(),
    }
}

/// A download failure as the sheet shows it. `Invalid` and `HiddenText`
/// carry intake's own wording; the rest map onto the catalogue's words.
fn download_error_line(error: &DownloadError, l10n: L10n) -> String {
    use crate::update::CheckError;
    match error {
        DownloadError::Network(CheckError::WifiOff) => l10n.t("catalog-err-wifi-off").into_owned(),
        DownloadError::Network(CheckError::NotConnected) => l10n.t("catalog-err-not-connected").into_owned(),
        DownloadError::Network(_) => l10n.t("catalog-err-no-connection").into_owned(),
        DownloadError::Login => l10n.t("catalog-err-login").into_owned(),
        DownloadError::Forbidden => l10n.t("catalog-err-forbidden").into_owned(),
        DownloadError::NotFound => l10n.t("catalog-err-not-found").into_owned(),
        DownloadError::Status(code) => l10n.fmt("catalog-err-status", &[("code", (*code).into())]),
        DownloadError::Fetch(e) => match e {
            FetchError::Timeout => l10n.t("catalog-err-timeout").into_owned(),
            FetchError::Status(429) => l10n.t("catalog-err-busy").into_owned(),
            FetchError::Status(code) => l10n.fmt("catalog-err-status", &[("code", (*code).into())]),
            FetchError::TooLarge(_) => l10n.t("catalog-err-too-large").into_owned(),
            _ => l10n.t("catalog-err-unreachable").into_owned(),
        },
        DownloadError::TooLarge => l10n.t("catalog-err-too-large").into_owned(),
        DownloadError::SpaceFull => l10n.fmt("catalog-err-space", &[("device", crate::platform::device_name().into())]),
        DownloadError::Invalid(msg) => l10n.fmt("catalog-sheet-error", &[("error", msg.clone().into())]),
        DownloadError::HiddenText(msg) => l10n.fmt("catalog-sheet-error", &[("error", msg.clone().into())]),
        DownloadError::Io(_) => l10n.t("catalog-err-disk").into_owned(),
        DownloadError::LiveDataEdited => l10n.t("catalog-err-live-edited").into_owned(),
        DownloadError::UnsupportedFormat => l10n.t("catalog-err-unsupported").into_owned(),
        DownloadError::UnknownCatalog => l10n.t("catalog-err-unknown-catalog").into_owned(),
        DownloadError::Cancelled => l10n.t("common-cancel").into_owned(),
    }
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
    covers: Worker,
    /// The catalogue whose page this is (its id keys downloads).
    catalog_id: String,
    /// Book downloads, shared through the store.
    downloads: Arc<Downloads>,
    /// The last [`Status`] revision the rows and sheet were laid out
    /// for; the page refreshes when it moves.
    seen_revision: u64,
    /// The visited stack, bottom first; the last is showing.
    stack: Vec<Visited>,
    showing: Showing,
    /// The in-flight feed request's id.
    pending_feed: Option<u64>,
    /// A description fetch in flight for the showing feed, if any.
    pending_description: Option<u64>,
    /// A cover fetch in flight for the open sheet, if any.
    pending_cover: Option<u64>,
    /// 🔍 was tapped while its description was still fetched.
    search_asked: bool,
    /// The description fetch failed: 🔍 stays with a *Try again* note
    /// under the rows until it succeeds or the feed leaves.
    search_failed: Option<FetchFail>,
    /// Search's field, while the keyboard is up.
    searching: Option<SearchBox>,
    /// The book sheet, while a book is open.
    sheet: Option<BookSheet>,
    top: TopBar,
    search_button: IconButton,
    list: List,
    list_rect: Rect,
    /// The local paging of the showing feed's entries.
    pager: Pager,
    prev_button: Button,
    next_button: Button,
    retry_button: Button,
    /// *Try again* for a failed OpenSearch description fetch, beside the
    /// note under the rows.
    search_retry_button: Button,
    /// The Wi-Fi hold while the page is open (dropped on sleep).
    hold: Option<Hold>,
    /// The waker the workers and downloads wake the page with.
    waker: Waker,
}

impl Catalog {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker, catalog: SavedCatalog) -> Self {
        let service = Service::new(&store, &catalog);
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
        Self::with_downloads(t, screen, store, waker, service, catalog, None)
    }

    fn with_downloads(
        t: &Theme,
        screen: Rect,
        store: Store,
        waker: Waker,
        service: Arc<Service>,
        catalog: SavedCatalog,
        downloads: Option<Arc<Downloads>>,
    ) -> Self {
        let l10n = store.l10n();
        let mut top = TopBar::new(catalog.name.clone(), true);
        if top.title.trim().is_empty() {
            top.title = catalog.url.clone();
        }
        top.place(screen, t);
        let downloads = downloads.unwrap_or_else(|| store.catalog_downloads());
        let seen_revision = downloads.revision();
        let covers = Worker::new(service.clone(), waker.clone());
        let mut this = Self {
            screen,
            store,
            service: service.clone(),
            feeds: Worker::new(service.clone(), waker.clone()),
            descriptions: Worker::new(service, waker.clone()),
            covers,
            catalog_id: catalog.id.clone(),
            downloads: downloads.clone(),
            seen_revision,
            stack: vec![Visited::new(catalog.url.trim().to_owned())],
            showing: Showing::Loading,
            pending_feed: None,
            pending_description: None,
            pending_cover: None,
            search_asked: false,
            search_failed: None,
            searching: None,
            sheet: None,
            top,
            search_button: IconButton::new(Icon::Search),
            list: List::new(Vec::new()),
            list_rect: Rect::default(),
            pager: Pager::new(1),
            prev_button: Button::new(l10n.t("catalog-prev"), ButtonKind::Secondary),
            next_button: Button::new(l10n.t("catalog-next"), ButtonKind::Secondary),
            retry_button: Button::new(l10n.t("common-try-again"), ButtonKind::Primary),
            search_retry_button: Button::new(l10n.t("common-try-again"), ButtonKind::Secondary),
            hold: None,
            waker: waker.clone(),
        };
        // The cold records load on the download thread, woken here.
        downloads.activate(&waker);
        this.hold = this.service.hold_wifi();
        this.place(t);
        this.fetch_top(t);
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
        let (list_top, list_bottom) = if let Some(search) = &mut self.searching {
            // Below the search field, above the keyboard.
            let gap = t.mm(2.0);
            let field = Rect::new(content.x, below.y + gap, content.w, t.target);
            search.field.place(field);
            search.keyboard.place(self.screen, t);
            (field.bottom() + gap, search.keyboard.rect().y)
        } else {
            (below.y, below.bottom() - t.margin - footer_h)
        };
        // Whether the entries paginate locally decides if the pager row
        // is reserved — but that is counted from the rows' height, which
        // the reservation itself shrinks. Measure once with the space
        // reserved, so the page count is final the first time and the
        // wanted page is never clamped by a preliminary taller height.
        let pager_reserved = footer_visible && {
            let per_page = ((list_bottom - t.mm(2.0) - t.mm(11.0) - below.y).max(0) / t.row2.max(1)).max(1) as usize;
            self.entry_count() > per_page
        };
        if pager_reserved {
            let pager_h = t.mm(11.0);
            self.pager.place(Rect::new(content.x, footer_y - t.mm(2.0) - pager_h, content.w, pager_h), t);
        }
        self.list_rect = Rect::new(
            below.x,
            list_top,
            below.w,
            ((if pager_reserved { self.pager.rect().y - t.mm(2.0) } else { list_bottom }) - list_top).max(0),
        );
        self.reload_rows(t);
        if let Some(fail) = &self.search_failed {
            let _ = fail;
            let note_y = self.list_rect.bottom() + t.mm(2.0);
            let btn_w = t.mm(40.0).min(content.w);
            self.search_retry_button.place(Rect::new(content.x, note_y, btn_w, t.button_h), t);
        }
        self.list.place(self.list_rect, t.row2, t.margin);
        self.pager.set(self.list.page, self.list.paging().pages());
        self.list.page = self.pager.page;
    }

    fn entry_count(&self) -> usize {
        match &self.showing {
            Showing::Feed(feed) => feed.entries.len(),
            _ => 0,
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

    /// Starts a fetch for the stack's top entry, replacing any in flight.
    /// The top entry's remembered list page is restored when its feed
    /// lands (`receive_feed`), so Back after a refetch and a search
    /// reached by following a link come back where the reader was.
    fn fetch_top(&mut self, t: &Theme) {
        self.feeds.cancel();
        self.descriptions.cancel();
        self.pending_description = None;
        self.search_asked = false;
        self.search_failed = None;
        self.showing = Showing::Loading;
        let url = self.stack.last().map_or_else(String::new, |top| top.url.clone());
        self.pending_feed = Some(self.feeds.request(Ask::Feed(url)));
        self.place(t);
    }

    /// Pushes `url` onto the stack and fetches it, shedding parsed feeds
    /// from the bottom first so a push never stands over the cap.
    fn push(&mut self, url: String, t: &Theme) {
        self.stack.push(Visited::new(url));
        self.shed();
        self.fetch_top(t);
    }

    /// Drops parsed feeds from the bottom of the stack until they fit
    /// [`STACK_BYTES`] again, keeping their URLs and list pages. The top
    /// (showing) entry is never shed.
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
        self.search_failed = None;
        if self.stack.len() <= 1 {
            return Action::Pop;
        }
        self.stack.pop();
        match self.stack.last().and_then(|top| top.feed.clone()) {
            Some(feed) => {
                let page = self.stack.last().map_or(0, |top| top.page);
                self.showing = Showing::Feed(feed);
                self.list.page = page;
                self.pager.page = page;
                self.place(t);
                Action::None
            }
            None => {
                self.fetch_top(t);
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
    /// Only the label, sub and value decide a row's identity: a
    /// download-status change touches just the rows whose value moved
    /// (progress is a value), never the whole list — and never an armed
    /// touch on a row that did not change.
    fn reload_rows(&mut self, t: &Theme) {
        let status = self.downloads.status();
        let l10n = self.store.l10n();
        let rows = match &self.showing {
            Showing::Feed(feed) => feed.entries.iter().map(|e| row_for(e, &self.catalog_id, &status, l10n)).collect(),
            _ => Vec::new(),
        };
        if rows.len() != self.list.rows.len() {
            self.list.cancel_press();
            self.list.rows = rows;
        } else {
            let mut moved = false;
            let mut updates: Vec<(usize, crate::ui::widgets::list::Row)> = Vec::new();
            let mut value_updates: Vec<(usize, Option<String>)> = Vec::new();
            for (i, (new, old)) in rows.iter().zip(self.list.rows.iter()).enumerate() {
                if new.label != old.label || new.sub != old.sub {
                    moved = true;
                    updates.push((i, new.clone()));
                } else if new.value != old.value {
                    value_updates.push((i, new.value.clone()));
                }
            }
            if moved {
                self.list.cancel_press();
            }
            for (i, row) in updates {
                self.list.rows[i] = row;
            }
            for (i, value) in value_updates {
                self.list.rows[i].value = value;
            }
        }
        self.list.place(self.list_rect, t.row2, t.margin);
    }

    /// Takes a download-status change in: rows and the open sheet follow
    /// the new revision. Returns whether anything changed. A progress
    /// tick updates only the rows whose value moved (and the sheet's
    /// note) — no full rebuild, and an armed touch on an unchanged row
    /// survives. The sheet's state stamps whether its in-flight job is
    /// a sample (`pending_acquisition`, set when the reader tapped);
    /// a settled job (failed, or recorded) clears that stamp, so a
    /// later failure line or retry reads as the full book again.
    fn receive_status(&mut self, t: &Theme) -> bool {
        let status = self.downloads.status();
        if status.revision == self.seen_revision {
            return false;
        }
        self.seen_revision = status.revision;
        let l10n = self.store.l10n();
        if let Some(sheet) = &mut self.sheet {
            let entry_id = sheet.entry.record_id();
            let sample = sheet
                .pending_acquisition
                .is_some_and(|a| sheet.entry.acquisitions().get(a).is_some_and(|x| x.access == Access::Sample));
            let state = BookState::from_status_sample(&status, &self.catalog_id, &entry_id, sample);
            if !matches!(state, BookState::Waiting { .. } | BookState::Working(..))
                && sheet.pending_acquisition.is_some()
                && !matches!(state, BookState::Failed(_, true))
            {
                sheet.pending_acquisition = None;
            }
            if sheet.state != state {
                sheet.set_state(state, &status, t, l10n);
            }
        }
        if self.sheet.is_none() {
            self.update_row_values(&status, l10n);
            self.list.place(self.list_rect, t.row2, t.margin);
        } else {
            // The sheet covers the rows; keep their values fresh for
            // when it closes, without a full place.
            self.update_row_values(&status, l10n);
        }
        true
    }

    /// Updates only the rows whose download value changed under `status`
    /// (progress, waiting, in-library): no rebuild, no press cancel for
    /// rows that did not move.
    fn update_row_values(&mut self, status: &Status, l10n: L10n) {
        let Showing::Feed(feed) = &self.showing else { return };
        if feed.entries.len() != self.list.rows.len() {
            return;
        }
        for (entry, row) in feed.entries.iter().zip(self.list.rows.iter_mut()) {
            let value = match BookState::from_status(status, &self.catalog_id, &entry.record_id()) {
                BookState::Available | BookState::Failed(..) | BookState::Gone => None,
                BookState::InLibrary => Some(l10n.t("catalog-in-library").into_owned()),
                BookState::Waiting { .. } => Some(l10n.t("catalog-state-waiting").into_owned()),
                BookState::Working(step, _) => Some(state_line(&step, l10n)),
            };
            if row.value != value {
                row.value = value;
            }
        }
    }

    /// Opens the book sheet for `entry`: its cover fetch starts (the
    /// thumbnail preferred), and the sheet follows the download status.
    fn open_sheet(&mut self, entry: &Entry, t: &Theme) {
        let url = entry.thumbnail.clone().or_else(|| entry.cover.clone());
        self.pending_cover = url.map(|u| self.covers.request(Ask::Cover(u)));
        let status = self.downloads.status();
        let l10n = self.store.l10n();
        let mut sheet =
            BookSheet::new(t, self.screen, entry, &self.catalog_id, &status, None, self.pending_cover.is_some(), l10n);
        sheet.place(t, l10n);
        self.sheet = Some(sheet);
    }

    fn close_sheet(&mut self) {
        self.sheet = None;
        self.covers.cancel();
        self.pending_cover = None;
    }

    /// Queues `entry`'s `acquisition` for download.
    fn start_download(&mut self, entry: &Entry, acquisition: usize, waker: &Waker) {
        let Some(job_entry) = entry.acquisitions().get(acquisition) else { return };
        let job = Download::from_entry(&self.catalog_id, entry, job_entry);
        self.downloads.download(job, waker);
    }

    /// A tap on the open sheet: download, cancel a queued or running
    /// download, open the downloaded book, or close.
    fn sheet_choice(&mut self, choice: SheetChoice, cx: &mut EventCx) -> Action {
        match choice {
            SheetChoice::Close => {
                self.close_sheet();
                Action::None
            }
            SheetChoice::Download(acquisition) => {
                let entry = self.sheet.as_ref().map(|s| s.entry.clone());
                if let Some(entry) = entry {
                    // Remember which acquisition is now in flight: the
                    // status keys by entry, and the sheet needs to
                    // know whether that job is a sample (see
                    // `visible_format_buttons`).
                    if let Some(sheet) = &mut self.sheet {
                        sheet.pending_acquisition = Some(acquisition);
                    }
                    let waker = self.waker.clone();
                    self.start_download(&entry, acquisition, &waker);
                }
                Action::None
            }
            SheetChoice::Repage => {
                let t = cx.theme;
                let l10n = cx.l10n;
                if let Some(sheet) = &mut self.sheet {
                    sheet.place(t, l10n);
                }
                cx.redraw();
                Action::None
            }
            SheetChoice::Cancel => {
                if let Some(sheet) = &self.sheet {
                    let key = Key { catalog: self.catalog_id.clone(), entry: sheet.entry.record_id() };
                    self.downloads.cancel(&key);
                }
                Action::None
            }
            SheetChoice::Open => self.open_downloaded(cx),
        }
    }

    /// *Open* tapped: the recorded book opens, resolved by id through
    /// the library worker's published index — never waited on, so the
    /// UI thread stays free. The published index outranks the Book
    /// this session's download cached in the status: once the worker
    /// has published, it is the library's current truth, so a book
    /// renamed or deleted since the download resolves as it stands
    /// now (the file it moved to, or gone), never as the cached copy
    /// pointed. The cached Book stands only where no index is
    /// published yet — the instant after a download, before the
    /// worker's snapshot lands — which keeps *Open* immediate there.
    ///
    /// A published index with no available book of that id means the
    /// book is gone: the sheet turns to *Gone*, says so, offers
    /// *Download* again, and the stale record is forgotten so it
    /// stops hiding the retry (its progress and its failures show).
    /// No published index and no cached book is not gone: nothing
    /// has contradicted the record yet. The screen is left waiting
    /// in *In library* with a redraw — the next published index is
    /// what `receive_status` (and any fresh *Open* tap) resolves
    /// against, and a book Books can't open pops back here with the
    /// gone toast if it truly has vanished by then.
    ///
    /// Returning the book leaves the sheet open: `App` accepts or
    /// refuses it (`App::open_downloaded` truncates the stack —
    /// disposing this page and its sheet — only on success), so a
    /// refusal, e.g. an unreadable saved state, finds the sheet as
    /// it was.
    fn open_downloaded(&mut self, cx: &mut EventCx) -> Action {
        let Some(sheet) = &self.sheet else { return Action::None };
        let t = cx.theme;
        let l10n = cx.l10n;
        let entry_id = sheet.entry.record_id();
        let status = self.downloads.status();
        let recorded = status.book(&self.catalog_id, &entry_id).map(str::to_owned);
        let published = self.store.running_library_worker().and_then(|worker| worker.current_nowait()).map(|index| {
            index.books.iter().find(|b| recorded.as_deref() == Some(b.id.as_str()) && b.available).cloned()
        });
        let is_published = published.is_some();
        let book = match recorded.as_deref() {
            Some(id) => match published {
                Some(Some(book)) => Some(book),
                Some(None) => None,
                None => status.downloaded_book(&self.catalog_id, &entry_id).cloned().filter(|b| b.id == id),
            },
            None => status.downloaded_book(&self.catalog_id, &entry_id).cloned(),
        };
        match book {
            Some(book) => Action::OpenBook(Box::new(book)),
            None if is_published => {
                // Published, and the book isn't in it: gone.
                let key = Key { catalog: self.catalog_id.clone(), entry: entry_id };
                self.downloads.forget_entry(&key);
                if let Some(sheet) = &mut self.sheet {
                    sheet.set_state(BookState::Gone, &status, t, l10n);
                }
                cx.redraw();
                Action::None
            }
            None => {
                cx.redraw();
                Action::None
            }
        }
    }

    /// Takes a cover reply in: the sheet's picture lands, or stays the
    /// placeholder when the fetch or decode failed.
    fn receive_cover(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.covers.receive() else { return false };
        if self.pending_cover != Some(id) {
            return false;
        }
        self.pending_cover = None;
        let cover = match result {
            Ok(Got::Cover(cover)) => cover,
            _ => None,
        };
        let Some(sheet) = &mut self.sheet else { return true };
        sheet.cover = cover;
        sheet.pending_cover = false;
        let l10n = self.store.l10n();
        sheet.place(t, l10n);
        true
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
    /// page size, counted from its start index. Without a start index
    /// the current page is unknown, so no counter shows rather than a
    /// bogus page 1.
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
        let start = feed.start_index?;
        let current = ((start.saturating_sub(1) / per) + 1).min(pages);
        let l10n = self.store.l10n();
        Some(l10n.fmt("pager-counter", &[("current", current.into()), ("total", pages.into())]))
    }

    /// Takes a feed reply in: a reply for a request this page no longer
    /// waits on (after Back, or a newer fetch) is stale and dropped. The
    /// stack top's remembered list page is restored, so Back after a
    /// refetch and a searched feed reached through `follow` come back
    /// where the reader was; a fresh push starts at page 0.
    fn receive_feed(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.feeds.receive() else { return false };
        if self.pending_feed != Some(id) {
            return false;
        }
        self.pending_feed = None;
        match result {
            Ok(Got::Feed(feed)) => {
                let feed = Arc::new(*feed);
                let page = self.stack.last().map_or(0, |top| top.page);
                if let Some(top) = self.stack.last_mut() {
                    top.record(&feed);
                }
                self.showing = Showing::Feed(feed);
                self.list.page = page;
                self.pager.page = page;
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
    /// A network failure leaves 🔍 with a localized *Try again* note under
    /// the rows instead of silently hiding search.
    fn receive_description(&mut self, t: &Theme) -> bool {
        let Some((id, result)) = self.descriptions.receive() else { return false };
        if self.pending_description != Some(id) {
            return false;
        }
        self.pending_description = None;
        let template = match result {
            Ok(Got::Description(template)) => template,
            Err(fail) => {
                self.search_failed = Some(fail);
                self.search_asked = false;
                self.place(t);
                return true;
            }
            _ => return true,
        };
        self.search_failed = None;
        let applied = if let Showing::Feed(feed) = &self.showing
            && matches!(feed.search, Some(Search::Description(_)))
        {
            let mut fresh = (**feed).clone();
            fresh.search = template.map(Search::Template);
            let fresh = Arc::new(fresh);
            self.showing = Showing::Feed(fresh.clone());
            if let Some(top) = self.stack.last_mut() {
                top.feed = Some(fresh);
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
        self.search_failed = None;
        self.search_asked = true;
        self.pending_description = Some(self.descriptions.request(Ask::Description(url.clone())));
        cx.redraw();
    }

    /// Retries a failed description fetch (the *Try again* under the rows).
    fn retry_description(&mut self, t: &Theme, cx: &mut EventCx) {
        self.search_failed = None;
        self.ask_search(t, cx);
    }

    fn open_search(&mut self, t: &Theme) {
        let l10n = self.store.l10n();
        let mut keyboard = Keyboard::new(&self.store.settings().keyboard_layouts);
        keyboard.set_submit(l10n.t("action-done"));
        keyboard.place(self.screen, t);
        keyboard.visible = false;
        let field = TextField::new(l10n.t("catalog-search-placeholder"));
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

    /// A row tapped: a section pushes its feed, a book opens its sheet.
    fn tapped(&mut self, index: usize, t: &Theme) {
        let Showing::Feed(feed) = &self.showing else { return };
        let Some(entry) = feed.entries.get(index).cloned() else { return };
        if let Some(href) = entry.navigation_href() {
            let href = href.to_owned();
            self.follow(&href, t);
            return;
        }
        self.open_sheet(&entry, t);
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
/// book (authors and formats under its title, and its download state on
/// the right: progress while it downloads, *In library* once it has).
fn row_for(
    entry: &crate::opds::feed::Entry,
    catalog_id: &str,
    status: &Status,
    l10n: L10n,
) -> crate::ui::widgets::list::Row {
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
            match BookState::from_status(status, catalog_id, &entry.record_id()) {
                BookState::Available | BookState::Failed(..) | BookState::Gone => {}
                BookState::InLibrary => {
                    row = row.value(l10n.t("catalog-in-library").into_owned());
                }
                BookState::Waiting { .. } => {
                    row = row.value(l10n.t("catalog-state-waiting").into_owned());
                }
                BookState::Working(step, _) => {
                    row = row.value(state_line(&step, l10n));
                }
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
        if self.searchable() && self.searching.is_none() && self.sheet.is_none() {
            self.search_button.draw(cx);
        }
        if let Some(sheet) = &mut self.sheet {
            sheet.draw(cx);
            return;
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
        if self.sheet.is_some() {
            let choice = self.sheet.as_mut().unwrap().on_gesture(&g);
            if let Some(choice) = choice {
                return self.sheet_choice(choice, cx);
            }
            return Action::None;
        }
        if self.searching.is_some() {
            // The keyboard consumes touches that started on it (`None`
            // input is a press in flight — Down, drag, shift, symbols —
            // never a submit); only the explicit *Done* key submits.
            // Consuming without a relayout keeps an armed key press
            // alive. A touch outside the keyboard on the field raises
            // it; Back (or a Cancel gesture) closes search without
            // submitting.
            let keyboard_visible = self.searching.as_ref().is_some_and(|search| search.keyboard.visible);
            if keyboard_visible {
                let input = match &mut self.searching {
                    Some(search) => search.keyboard.on_gesture_inside(&g, t),
                    None => None,
                };
                match input {
                    Some(Some(TextInput::Submit)) => {
                        self.submit_search(t);
                        return Action::None;
                    }
                    Some(Some(TextInput::Dismiss)) => {
                        self.searching = None;
                        self.place(t);
                        return Action::None;
                    }
                    Some(Some(input)) => {
                        if let Some(search) = &mut self.searching {
                            search.field.edit(&input);
                        }
                    }
                    Some(None) => {}
                    None => {
                        if self.top.on_gesture(&g) {
                            self.searching = None;
                            self.place(t);
                            return Action::None;
                        }
                        if matches!(g, Gesture::Cancel(_)) {
                            if let Some(search) = &mut self.searching {
                                search.keyboard.visible = false;
                                search.field.focused = false;
                            }
                            self.place(t);
                            return Action::None;
                        }
                        if self.searching.as_mut().is_some_and(|search| search.field.on_gesture(&g)) {
                            return Action::None;
                        }
                    }
                }
                return Action::None;
            }
            if self.searching.as_mut().is_some_and(|search| search.field.on_gesture(&g)) {
                if let Some(search) = &mut self.searching {
                    search.keyboard.visible = true;
                    search.field.focused = true;
                }
                self.place(t);
                return Action::None;
            }
            if self.top.on_gesture(&g) {
                self.searching = None;
                self.place(t);
                return Action::None;
            }
            if matches!(g, Gesture::Cancel(_)) {
                self.searching = None;
                self.place(t);
                return Action::None;
            }
            return Action::None;
        }
        if self.top.on_gesture(&g) {
            return self.back(t);
        }
        if self.searchable() && self.pending_description.is_none() && self.search_button.on_gesture(&g) {
            self.ask_search(t, cx);
            return Action::None;
        }
        if self.search_failed.is_some() && self.search_retry_button.on_gesture(&g) {
            self.retry_description(t, cx);
            return Action::None;
        }
        if matches!(self.showing, Showing::Failed(_)) && self.retry_button.on_gesture(&g) {
            self.fetch_top(t);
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
        if let Some(sheet) = &mut self.sheet {
            sheet.on_key(key);
            return Action::None;
        }
        if self.searching.is_some() {
            // Page-turn keys do nothing while typing; the keyboard owns
            // the screen. Back is a gesture, not a key here.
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
        if self.searching.is_none() {
            return false;
        }
        match input {
            TextInput::Submit => self.submit_search(cx.theme),
            TextInput::Dismiss => {
                self.searching = None;
                self.place(cx.theme);
            }
            _ => {
                if let Some(search) = &mut self.searching {
                    search.field.edit(input);
                }
            }
        }
        cx.redraw();
        true
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        let mut changed = self.receive_feed(cx.theme);
        changed |= self.receive_description(cx.theme);
        changed |= self.receive_cover(cx.theme);
        changed |= self.receive_status(cx.theme);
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
        self.pending_feed.is_some() || self.pending_description.is_some() || self.pending_cover.is_some()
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
    /// the server's *n of m* between them when its total is known. A feed
    /// cut at the entry cap says so above the pager, and a failed
    /// description fetch shows its note with *Try again*.
    fn draw_footer(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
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
        if self.pager.visible() {
            self.pager.draw(cx);
        }
        if let Showing::Feed(feed) = &self.showing
            && feed.truncated
        {
            let note = cx.l10n.fmt("catalog-truncated", &[("limit", ENTRY_LIMIT.into())]);
            let y = if self.pager.visible() {
                self.pager.rect().y - t.mm(2.0) - t.row
            } else {
                self.list_rect.bottom() + t.mm(2.0)
            };
            let rect = Rect::new(self.screen.x + t.margin, y, self.screen.w - 2 * t.margin, t.row);
            cx.line(&note, t.small.gray(INK2), rect, HAlign::Left);
        }
        if let Some(fail) = &self.search_failed {
            let note = fail.message(cx.l10n);
            let btn = self.search_retry_button.rect();
            let label = Rect::new(
                btn.right() + t.mm(2.0),
                btn.y,
                (self.screen.x + self.screen.w - t.margin - (btn.right() + t.mm(2.0))).max(0),
                t.button_h,
            );
            self.search_retry_button.draw(cx);
            cx.line(&note, t.small.gray(INK2), label, HAlign::Left);
        }
    }
}

#[cfg(test)]
mod tests;
