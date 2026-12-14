//! Fetch threads and mailboxes for one catalogue page: feeds,
//! OpenSearch descriptions and covers, at most three at a time.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{COVER_H, COVER_W};
use crate::gfx::ColorMode;
use crate::i18n::L10n;
use crate::library::covers::{self, CoverImage};
use crate::lock::MutexExt;
use crate::net::FetchError;
use crate::opds::atom::{self, FEED_LIMIT};
use crate::opds::client::{Auth, CatalogueClient, ClientError, log_host};
use crate::opds::feed::Feed;
use crate::opds::opensearch::{DESCRIPTION_LIMIT, Template};
use crate::platform::Waker;
use crate::platform::wifi::{Hold, Keeper, Link, Wait};
use crate::store::{Catalog as SavedCatalog, Store};

/// The most bytes one cover fetch may hold (the thumbnail link preferred).
pub(super) const COVER_LIMIT: u64 = 2 * 1024 * 1024;
/// The most pixels a cover may decode to (about 4 MP, as the plan bounds).
const COVER_PIXELS: u64 = 4 * 1024 * 1024;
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
    pub(super) fn message(&self, l10n: L10n) -> String {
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
    pub(super) fn kind(&self) -> String {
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
pub(super) enum Ask {
    Feed(String),
    Description(String),
    Cover(String),
}

/// What a fetch thread answers. A cover that fails to fetch, or decodes
/// past the pixel cap, or isn't an image at all, is `Ok(None)`: the sheet
/// shows its placeholder, as it does for a book with no cover link.
#[derive(Clone, Debug)]
pub(super) enum Got {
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
pub(super) struct Service {
    pub(super) keeper: Arc<Keeper>,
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
    pub(super) fn new(store: &Store, catalog: &SavedCatalog) -> Arc<Self> {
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
    pub(super) fn for_test(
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
    pub(super) fn hold_wifi(&self) -> Option<Hold> {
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
pub(super) struct Worker {
    service: Arc<Service>,
    mailbox: Arc<Mailbox>,
}

impl Worker {
    pub(super) fn new(service: Arc<Service>, waker: Waker) -> Self {
        Self { service, mailbox: Arc::new(Mailbox { inner: Mutex::default(), waker }) }
    }

    pub(super) fn request(&self, ask: Ask) -> u64 {
        let id = self.advance();
        self.service.submit(Job { id, ask, mailbox: self.mailbox.clone() });
        id
    }

    pub(super) fn receive(&self) -> Option<(u64, Result<Got, FetchFail>)> {
        self.mailbox.inner.lock_unpoisoned().reply.take()
    }

    pub(super) fn cancel(&self) {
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
