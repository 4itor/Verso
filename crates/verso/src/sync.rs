//! Reading-position sync with a server, opt in (Settings → Reading →
//! *Progress sync*). The core is protocol-free: a [`Server`] names books
//! and moves positions, and the pure rules here decide when a remote
//! position is offered ([`offer`]) and when ours may overwrite it
//! ([`may_push`]). Both compare only server timestamps, so the Kindle's
//! clock can be wrong. Komga gives none: its records are numbered instead
//! ([`Remote::number`]). `sync-state.json` (`state`) keeps this device's id,
//! the cached book keys and what is still to send; the last remote position
//! offered for a book is `BookState::sync_seen`. `service` is the
//! `verso-sync` thread that applies them. `kosync` is the one adapter: the
//! KOReader sync protocol, which BookOrbit and Readest speak too.
//! `clippings` carries highlights to CrossPoint Sync or Readest (upload
//! only). `readest` is Readest's sign-in with a code; its login
//! ([`ReadestLogin`]) is kept apart from the other servers'.
use crate::document::Position;
use crate::library::format::BookFormat;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

pub mod clippings;
pub mod kosync;
pub mod readest;
pub mod service;
pub mod state;
#[cfg(test)]
mod tests;

/// How a server names a book (kosync: the partial MD5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key(pub String);

/// Optional metadata sent when [`Config::send_details`] is on. Servers can
/// use it to name a book and link copies of it. Empty fields are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    pub filename: String,
    pub title: String,
    pub authors: String,
    /// The book's language tag (`dc:language`).
    pub language: String,
}
impl Details {
    /// The most bytes of each field. A book file can claim a title of any
    /// length, and these are kept in `sync-state.json` and sent.
    const FIELD_BYTES: usize = 1024;

    pub fn of(path: &Path, metadata: &crate::library::Metadata) -> Self {
        let cap = |text: &str| crate::opds::feed::cap_bytes(text, Self::FIELD_BYTES).to_owned();
        Self {
            filename: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            title: cap(&metadata.title),
            authors: cap(&metadata.authors),
            language: cap(&metadata.language),
        }
    }
}

/// A server's record of a book.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Remote {
    /// An XPointer, or `pdf:<page>` for paged formats.
    pub position: Option<Position>,
    /// 0–1.
    pub percent: Option<f64>,
    /// The device's name, else its kind ("KOReader", "web").
    pub device: String,
    pub device_id: String,
    /// The server's clock, Unix seconds; a number in order when `undated`.
    pub timestamp: u64,
    /// The server gave no time (Komga): `timestamp` is from [`Self::number`]
    /// and never shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undated: bool,
    /// The matching, key and login ([`Login::fingerprint`]) the record was
    /// read under (`service` sets them).
    #[serde(default, skip_serializing_if = "is_contents")]
    pub matching: Matching,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
}
impl Remote {
    /// Holds nothing to go to.
    pub fn is_empty(&self) -> bool {
        self.position.is_none() && self.percent.is_none()
    }
    /// Numbers an undated record against what was offered and what we sent.
    /// The server keeps one record per book, so one from another device after
    /// our send is newer than it, and one that isn't the record seen is newer
    /// than that. Call it once read under its key ([`Self::read_under`]).
    pub fn number(mut self, seen: Option<&Seen>, pushed: u64) -> Self {
        if self.undated {
            let same = |s: &&Seen| {
                s.timestamp >= pushed && s.covers(&self) && s.device_id == self.device_id && s.position == self.position
            };
            self.timestamp = seen.filter(same).map_or_else(|| next_number(seen, pushed), |s| s.timestamp);
        }
        self
    }
    /// Notes the matching, key and login fingerprint it was read under.
    pub fn read_under(mut self, matching: Matching, key: &Key, login: &str) -> Self {
        self.matching = matching;
        self.key = Some(key.clone());
        self.login = Some(login.to_owned());
        self
    }
}

/// A position read here, to send.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Local {
    pub position: Position,
    /// As `BookState::progress` (0–10000).
    pub progress: u32,
    /// When it was read, Unix seconds on this device's clock.
    pub at: u64,
}

/// The last remote position offered or answered for a book
/// (`BookState::sync_seen`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// The server's timestamp.
    pub timestamp: u64,
    pub device_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// The record's matching and key. One saved before they were noted
    /// reads as a file contents one with any key: that was the only
    /// matching then.
    #[serde(default, skip_serializing_if = "is_contents")]
    pub matching: Matching,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    /// The login it was seen under ([`Login::fingerprint`]). One saved
    /// before it was noted matches any login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
}
impl Seen {
    pub fn of(remote: &Remote) -> Self {
        Self {
            timestamp: remote.timestamp,
            device_id: remote.device_id.clone(),
            position: remote.position.clone(),
            matching: remote.matching,
            key: remote.key.clone(),
            login: remote.login.clone(),
        }
    }
    /// Whether it was seen under the record's matching, key and login: one
    /// seen under another (after the matching changed, a renamed file got
    /// a new name key, or the server or account changed) says nothing
    /// about this record. An unknown key or login matches any.
    fn covers(&self, remote: &Remote) -> bool {
        let same = |a: Option<&str>, b: Option<&str>| a.is_none() || b.is_none() || a == b;
        self.matching == remote.matching
            && same(self.key.as_ref().map(|k| k.0.as_str()), remote.key.as_ref().map(|k| k.0.as_str()))
            && same(self.login.as_deref(), remote.login.as_deref())
    }
}

/// The number after everything offered and sent for a book, for a record or
/// a send the server gives no time for.
pub fn next_number(seen: Option<&Seen>, pushed: u64) -> u64 {
    seen.map_or(0, |s| s.timestamp).max(pushed).saturating_add(1)
}

fn is_contents(matching: &Matching) -> bool {
    *matching == Matching::Contents
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncError {
    /// 401: wrong username or password. Automatic sync stops until the
    /// login changes.
    Unauthorized,
    /// 403.
    Forbidden,
    /// 429, with `Retry-After` in seconds when the server gave one.
    TooManyRequests { retry_after: Option<u64> },
    /// Any other status the server answered with.
    Status(u16),
    /// No answer: no network, a timeout, a refused connection. The text
    /// never names the server (`FetchError::reason`): it is logged.
    Network(String),
    /// An answer that isn't what the protocol says.
    Unreadable,
    /// The login check got a page, not a kosync answer: the address is a
    /// website, not the sync server's root.
    NotSyncServer,
    /// The server accepted a book's first position, but reading it back
    /// found no record: it didn't keep it.
    NotKept,
    /// A newer remote position stopped the send. The connection worked.
    Conflict,
    /// *Sync now* or *Test connection* with sync Off.
    Off,
    /// *Sync now* or *Test connection* without a complete server login.
    NoLogin,
    /// `sync-state.json` couldn't be read.
    Storage,
}
impl std::fmt::Display for SyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("Wrong username or password"),
            Self::Forbidden => f.write_str("The server refused access"),
            Self::TooManyRequests { .. } => f.write_str("The server is busy"),
            Self::Status(code) => write!(f, "The server answered {code}"),
            Self::Network(e) => write!(f, "Couldn't reach the server: {e}"),
            Self::Unreadable => f.write_str("The server's answer couldn't be read"),
            Self::NotSyncServer => f.write_str("The address doesn't answer as a sync server"),
            Self::NotKept => f.write_str("The server didn't keep the position"),
            Self::Conflict => f.write_str("Another device has a newer position"),
            Self::Off => f.write_str("Progress sync is off"),
            Self::NoLogin => f.write_str("Server login isn't set"),
            Self::Storage => f.write_str("Couldn't read the saved sync state"),
        }
    }
}
impl std::error::Error for SyncError {}

/// A sync server, behind one protocol. URLs, headers and how a book is
/// named stay in the adapter.
pub trait Server: Send + Sync {
    /// How this server names a book; cached per file stamp (`state`).
    fn book_key(&self, path: &Path) -> io::Result<Key>;
    fn pull(&self, key: &Key) -> Result<Option<Remote>, SyncError>;
    /// Sends a position, with the book's details when given; returns the
    /// server's timestamp for it, None when it gives none.
    fn push(&self, key: &Key, local: &Local, details: Option<&Details>) -> Result<Option<u64>, SyncError>;
    /// Sends a batch of highlight items for the book `key` named; returns
    /// how many the server accepted. The default answers 404 (no clippings
    /// API), which is what a server without one says.
    fn send_clippings(&self, _key: &Key, _items: &[clippings::Item]) -> Result<usize, SyncError> {
        Err(SyncError::Status(404))
    }
    /// *Test connection*.
    fn check(&self) -> Result<(), SyncError>;
}

/// What to do with a pulled position when a book opens or the Kindle wakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Ours, old, or already dealt with.
    Nothing,
    /// New, but on the page shown (or Readest just behind it) or not in the
    /// book: recorded as seen without asking.
    Record,
    /// New and elsewhere: the card or the pill offers it.
    Show,
}

/// How many pages behind the page shown a Readest record may be and still be
/// recorded as seen without asking. Readest saves the top of its own, larger
/// page as soon as a book opens there, so a book opened in Readest and then
/// read on in Verso comes back from Readest a little behind the page Verso
/// shows; offering it would say "Readest: p. 10, behind this page" though
/// nobody moved. Further behind, or ahead by any amount, is still offered.
const READEST_BEHIND: usize = 3;

/// Whether a remote position on `page` is elsewhere than `here`, the page
/// shown, and so should be offered rather than recorded silently. `remote`
/// is the server record, or None for a KOReader sidecar, which keeps the
/// plain page rule. A Readest record at most [`READEST_BEHIND`] pages behind
/// `here` counts as on the same page.
pub fn elsewhere(remote: Option<&Remote>, page: usize, here: usize) -> bool {
    if page == here {
        return false;
    }
    if let Some(remote) = remote
        && remote.device_id == "readest"
        && page < here
        && here - page <= READEST_BEHIND
    {
        return false;
    }
    true
}

/// Decides an offer, as KOReader's check does. `ours` is this device's id,
/// `pushed` the server's timestamp of our last push for the book, `here`
/// the page shown and `page` the remote's page: by its position, else by
/// its percentage, None with neither.
pub fn offer(remote: &Remote, ours: &str, seen: Option<&Seen>, pushed: u64, here: usize, page: Option<usize>) -> Offer {
    if !fresh(remote, ours, seen, pushed) {
        return Offer::Nothing;
    }
    // 4. On another page.
    match page {
        Some(page) if elsewhere(Some(remote), page, here) => Offer::Show,
        _ => Offer::Record,
    }
}

/// Rules 1–3 of [`offer`], which need no page: a remote worth locating.
pub fn fresh(remote: &Remote, ours: &str, seen: Option<&Seen>, pushed: u64) -> bool {
    // 1. Somewhere to go, from another device.
    if remote.is_empty() || remote.device_id == ours {
        return false;
    }
    // 2. Newer than what was offered and what we sent.
    let seen = seen.filter(|s| s.covers(remote));
    let seen_at = seen.map_or(0, |s| s.timestamp);
    if remote.timestamp <= seen_at.max(pushed) {
        return false;
    }
    // 3. Ignore a resend of the position we acknowledged. If we pushed
    // since then, the other reader may have deliberately returned to it.
    // A percentage alone can't establish that the position is unchanged.
    pushed > seen_at || remote.position.is_none() || seen.and_then(|s| s.position.as_ref()) != remote.position.as_ref()
}

/// Formats a position syncs for: EPUB's XPointers, and the page of a PDF
/// or comic (CBZ, CBT). Leaving out Markdown also keeps the user guide
/// (`crate::guide`) from syncing. Goes by `BookFormat`, so a store book
/// (an extensionless EPUB) syncs too.
pub fn syncable(path: &Path) -> bool {
    matches!(BookFormat::from_path(path), Some(BookFormat::Epub | BookFormat::Pdf | BookFormat::Comic))
}

/// Only a record the reader can be offered may block a send.
pub fn may_push(remote: Option<&Remote>, ours: &str, seen: Option<&Seen>, pushed: u64) -> bool {
    remote.is_none_or(|r| !fresh(r, ours, seen, pushed))
}

/// How one direction of progress sync runs: checking the server, or
/// sending our position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// On its own, at the moments the settings name.
    #[default]
    Automatic,
    /// Only with *Sync now*.
    Manual,
}

/// When opening, waking and closing may turn Wi-Fi on to sync (with
/// Automatic Wi-Fi only). `BatteryN`: while charging, at N% or more, or
/// when the level is unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WifiRule {
    #[serde(rename = "never")]
    Never,
    #[serde(rename = "battery_10")]
    Battery10,
    #[default]
    #[serde(rename = "battery_20")]
    Battery20,
    #[serde(rename = "battery_30")]
    Battery30,
    #[serde(rename = "always")]
    Always,
}

/// The reading send intervals, in minutes; 0 sends only at close and sleep.
pub const SEND_EVERY: [u32; 4] = [0, 1, 5, 15];

/// Which kind of server the address points at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// kosync under `/api/v1/koreader` of the address.
    #[default]
    BookOrbit,
    /// KOReader's public server.
    Koreader,
    /// CrossPoint Sync's hosted server.
    #[serde(rename = "crosspoint")]
    CrossPoint,
    /// Readest's CrossPoint Server, kosync under a fixed address.
    Readest,
    /// Another kosync server, at the address as given.
    Other,
}
impl Preset {
    /// The server's address is built in: the typed one isn't used.
    pub fn fixed_address(self) -> bool {
        matches!(self, Self::Koreader | Self::CrossPoint | Self::Readest)
    }
}

/// How books are named on the server, as KOReader's *Document matching
/// method*. Every device reading a book must use the same one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Matching {
    /// KOReader's partial MD5 of the file: only byte-identical copies match.
    #[default]
    Contents,
    /// The MD5 of the file's name: copies with the same name match, whatever
    /// their bytes (Calibre sends each device its own conversion).
    Filename,
}

/// The kosync key for a password: its MD5 in lowercase hex. The password
/// itself is never stored.
pub fn password_key(password: &str) -> String {
    use md5::{Digest, Md5};
    Md5::digest(password.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Why [`parse_address`] refused an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    /// Spaces or control characters.
    Spaces,
    /// No `https://` or `http://` (or nothing after it).
    Scheme,
}

/// A typed or pasted server address, trimmed; an empty one clears it. It
/// needs its scheme, and holds no spaces or control characters.
pub fn parse_address(typed: &str) -> Result<String, AddressError> {
    let address = typed.trim();
    if address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AddressError::Spaces);
    }
    let scheme = ["https://", "http://"]
        .into_iter()
        .find(|s| address.get(..s.len()).is_some_and(|start| start.eq_ignore_ascii_case(s)));
    match scheme {
        _ if address.is_empty() => Ok(String::new()),
        Some(s) if address.len() > s.len() => Ok(address.to_owned()),
        _ => Err(AddressError::Scheme),
    }
}

/// Separate preferences keep switching servers from carrying permission to
/// share titles across presets. CrossPoint and Readest default on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BookDetails {
    pub crosspoint: bool,
    pub readest: bool,
    pub other: bool,
}

impl Default for BookDetails {
    fn default() -> Self {
        Self { crosspoint: true, readest: true, other: false }
    }
}

/// Whether highlights go to the server, per preset. Its own type because
/// they all start off, unlike [`BookDetails`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SendHighlights {
    pub crosspoint: bool,
    pub readest: bool,
    pub other: bool,
}

/// What a Readest login's account is called when the token reply names no
/// account.
pub const READEST_FALLBACK_USERNAME: &str = "Readest";

/// The Readest account and session key: `settings.json`
/// `progress_sync.readest`. The key is stored only as its MD5; the key id is
/// what sign-out removes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ReadestLogin {
    /// The account label from the token reply: control characters stripped,
    /// at most 256 bytes, [`READEST_FALLBACK_USERNAME`] when empty.
    pub username: String,
    /// The MD5 of the key, in hex.
    pub key: String,
    /// The key's id (a UUID), for signing out.
    pub key_id: String,
}

/// `settings.json` `progress_sync`. Passwords are never stored: kosync
/// takes their MD5 as the key, and so does Readest. Problem reports redact the
/// address, usernames, keys and Readest's key id (`report.sh`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Config {
    pub on: bool,
    /// Kept while sync is Off, for turning it On again.
    pub check: Direction,
    pub send: Direction,
    /// While checking is Automatic.
    pub check_on_open: bool,
    pub check_on_wake: bool,
    /// Minutes between sends while reading, one of [`SEND_EVERY`].
    pub send_every: u32,
    pub wifi: WifiRule,
    pub preset: Preset,
    pub address: String,
    pub username: String,
    /// The MD5 of the password, in hex.
    pub key: String,
    pub matching: Matching,
    /// Sends each book's [`Details`] with its position.
    pub send_details: BookDetails,
    /// Sends highlights to the server.
    pub send_highlights: SendHighlights,
    /// Readest's separate login, used only while the preset is Readest.
    pub readest: ReadestLogin,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            on: false,
            check: Direction::Automatic,
            send: Direction::Automatic,
            check_on_open: true,
            check_on_wake: true,
            send_every: 5,
            wifi: WifiRule::default(),
            preset: Preset::default(),
            address: String::new(),
            username: String::new(),
            key: String::new(),
            matching: Matching::default(),
            send_details: BookDetails::default(),
            send_highlights: SendHighlights::default(),
            readest: ReadestLogin::default(),
        }
    }
}
impl Config {
    pub fn send_details(&self) -> bool {
        match self.preset {
            Preset::BookOrbit | Preset::Koreader => false,
            Preset::CrossPoint => self.send_details.crosspoint,
            Preset::Readest => self.send_details.readest,
            Preset::Other => self.send_details.other,
        }
    }

    pub fn set_send_details(&mut self, on: bool) {
        match self.preset {
            Preset::BookOrbit | Preset::Koreader => {}
            Preset::CrossPoint => self.send_details.crosspoint = on,
            Preset::Readest => self.send_details.readest = on,
            Preset::Other => self.send_details.other = on,
        }
    }

    pub fn send_highlights(&self) -> bool {
        match self.preset {
            Preset::BookOrbit | Preset::Koreader => false,
            Preset::CrossPoint => self.send_highlights.crosspoint,
            Preset::Readest => self.send_highlights.readest,
            Preset::Other => self.send_highlights.other,
        }
    }

    pub fn set_send_highlights(&mut self, on: bool) {
        match self.preset {
            Preset::BookOrbit | Preset::Koreader => {}
            Preset::CrossPoint => self.send_highlights.crosspoint = on,
            Preset::Readest => self.send_highlights.readest = on,
            Preset::Other => self.send_highlights.other = on,
        }
    }

    /// Whether the server takes the book at `path`: the syncable formats,
    /// except Readest takes EPUB only (its server takes XPointers).
    pub fn takes(&self, path: &Path) -> bool {
        match self.preset {
            Preset::Readest => BookFormat::from_path(path) == Some(BookFormat::Epub),
            _ => syncable(path),
        }
    }

    /// Sync is On and checks the server on its own.
    pub fn checks_automatically(&self) -> bool {
        self.on && self.check == Direction::Automatic
    }
    /// Sync is On and sends positions on its own.
    pub fn sends_automatically(&self) -> bool {
        self.on && self.send == Direction::Automatic
    }
    /// The server, account and book naming, without the directions and
    /// options. Readest uses its own username and key, and no address: the
    /// web app can edit the shared one, which mustn't lift Readest's 401 stop.
    pub fn login(&self) -> Login {
        let (address, username, key) = match self.preset {
            Preset::Readest => (String::new(), self.readest.username.clone(), self.readest.key.clone()),
            _ => (self.address.clone(), self.username.clone(), self.key.clone()),
        };
        Login { preset: self.preset, address, username, key, matching: self.matching }
    }
    /// The Readest login has a username, key hash and key id.
    pub fn readest_signed_in(&self) -> bool {
        !self.readest.username.is_empty() && !self.readest.key.is_empty() && !self.readest.key_id.is_empty()
    }
    /// The address (a built-in server has its own) and login are all set, so
    /// a request can be tried.
    pub fn has_login(&self) -> bool {
        match self.preset {
            Preset::Readest => self.readest_signed_in(),
            _ => {
                (self.preset.fixed_address() || !self.address.is_empty())
                    && !self.username.is_empty()
                    && !self.key.is_empty()
            }
        }
    }
}
/// The server, account and book naming of a [`Config`]: what a 401 stop,
/// the last result and the remembered refusals belong to. Changing a
/// direction or an option keeps them; changing the naming points every
/// book at another server record, so it doesn't.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Login {
    pub preset: Preset,
    pub address: String,
    pub username: String,
    pub key: String,
    pub matching: Matching,
}
impl Login {
    /// A hash of the login, for `sync-state.json`, which keeps no address,
    /// username or key. Readest's is the account (preset, username and
    /// matching), not its key, so signing in again or a revoked key keeps our
    /// records ours; only the `"Readest"` fallback name uses the key too.
    pub fn fingerprint(&self) -> String {
        use md5::{Digest, Md5};
        let mut hash = Md5::new();
        let mut feed = |part: &str| {
            hash.update(part.as_bytes());
            hash.update([0]);
        };
        feed(&format!("{:?}", self.preset));
        if self.preset == Preset::Readest {
            feed(&self.username);
            if self.username == READEST_FALLBACK_USERNAME {
                feed(&self.key);
            }
        } else {
            for part in [self.address.as_str(), &self.username, &self.key] {
                feed(part);
            }
        }
        // Only the non-default naming: fingerprints saved before it existed
        // stay valid.
        if self.matching != Matching::Contents {
            hash.update(format!("{:?}", self.matching).as_bytes());
        }
        hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The fingerprint without the password, for `sync-clippings.json`: a
    /// mistyped or changed password is still the same account, whose sent
    /// and removed highlights must not be forgotten. Readest's fingerprint
    /// already follows the account, so it is the same.
    pub fn account(&self) -> String {
        if self.preset == Preset::Readest {
            return self.fingerprint();
        }
        Self { key: String::new(), ..self.clone() }.fingerprint()
    }

    /// The login for the log, which never holds the address or username:
    /// the preset, short hashes of the address (trimmed, lowercase, without a
    /// trailing slash) and the username, and the start of the fingerprint,
    /// which also changes with the password (not with Readest's key). The hashes are salted with
    /// this device's id (`salt`, itself never logged), so a shared log
    /// can't be searched offline for a guessed password or username. Two
    /// log lines with the same label talked to the same account. A typed
    /// address adds its shape ([`address_shape`]).
    pub fn log_label(&self, salt: &str) -> String {
        use md5::{Digest, Md5};
        let short = |s: &str| {
            Md5::digest(format!("{salt}{s}").as_bytes())[..3].iter().map(|b| format!("{b:02x}")).collect::<String>()
        };
        let address = if self.preset.fixed_address() {
            String::new()
        } else {
            self.address.trim().trim_end_matches('/').to_lowercase()
        };
        let fingerprint = self.fingerprint();
        let login = Md5::digest(format!("{salt}{fingerprint}").as_bytes());
        let label = format!(
            "{:?} server {} user {} login {}",
            self.preset,
            short(&address),
            short(self.username.trim()),
            login[..4].iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        if self.preset.fixed_address() { label } else { format!("{label} address {}", address_shape(&self.address)) }
    }
}

/// Path parts the log may show: what kosync servers document. Any other part
/// shows as `*`, since some servers put an API key in the path.
const KNOWN_PATH_PARTS: &[&str] =
    &["api", "v1", "v2", "koreader", "kosync", "sync", "syncs", "progress", "users", "auth", "opds"];

/// An address's shape for the log, without its host or unknown path parts:
/// the scheme, the kind of host, any port and the path, as in
/// `https domain:8443/api/koreader/*`. Enough to see a missing scheme, a
/// LAN address over HTTPS or an endpoint pasted in place of the root.
pub fn address_shape(address: &str) -> String {
    let address = address.trim();
    let (scheme, rest) = match address.split_once("://") {
        Some((scheme, rest)) => (scheme.to_lowercase(), rest),
        None => ("no-scheme".to_owned(), address),
    };
    let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let (path, query) = path.split_once(['?', '#']).map_or((path, false), |(p, _)| (p, true));
    let (userinfo, host_port) = authority.rsplit_once('@').map_or((false, authority), |(_, h)| (true, h));
    let (host, port) = match host_port.strip_prefix('[') {
        Some(v6) => v6.split_once(']').map_or((v6, ""), |(h, rest)| (h, rest.trim_start_matches(':'))),
        None => host_port.rsplit_once(':').map_or((host_port, ""), |(h, p)| (h, p)),
    };
    let host = host.to_lowercase();
    let kind = match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) if ip.is_private() || ip.is_loopback() || ip.is_link_local() => "lan-ip",
        Ok(std::net::IpAddr::V6(ip)) if ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00 => "lan-ip",
        Ok(_) => "public-ip",
        Err(_) if host.is_empty() => "no-host",
        Err(_) if host.ends_with(".local") => "mdns-name",
        Err(_) if !host.contains('.') => "bare-name",
        Err(_) => "domain",
    };
    let mut shape = format!("{scheme} {kind}");
    if !port.is_empty() {
        let port = if port.bytes().all(|b| b.is_ascii_digit()) { port } else { "bad-port" };
        shape += &format!(":{port}");
    }
    for part in path.split('/').filter(|p| !p.is_empty()) {
        let known = KNOWN_PATH_PARTS.iter().find(|k| k.eq_ignore_ascii_case(part));
        shape += &format!("/{}", known.unwrap_or(&"*"));
    }
    if path.ends_with('/') {
        shape += "/";
    }
    if userinfo {
        shape += " with-userinfo";
    }
    if query {
        shape += " with-query";
    }
    shape
}

/// The hosted CrossPoint server's address, with any letter case, scheme or
/// trailing slash.
fn is_crosspoint_server(address: &str) -> bool {
    let host = kosync::CROSSPOINT_SERVER.trim_start_matches("https://");
    let address = address.trim().trim_end_matches('/');
    ["https://", "http://"].iter().any(|scheme| address.eq_ignore_ascii_case(&format!("{scheme}{host}")))
}

/// Field by field: one invalid value (a newer build's direction, after a
/// rollback) resets only itself, and anything but an object is the default.
/// A `mode` from before the two directions is ignored: sync reads as Off.
impl<'de> Deserialize<'de> for Config {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        fn field<T: serde::de::DeserializeOwned>(fields: &serde_json::Value, name: &str) -> Option<T> {
            fields.get(name).and_then(|v| T::deserialize(v).ok())
        }
        let v = serde_json::Value::deserialize(d)?;
        let d = Self::default();
        let details = &v["send_details"];
        let highlights = &v["send_highlights"];
        let readest = &v["readest"];
        let mut config = Self {
            on: field(&v, "on").unwrap_or(d.on),
            check: field(&v, "check").unwrap_or(d.check),
            send: field(&v, "send").unwrap_or(d.send),
            check_on_open: field(&v, "check_on_open").unwrap_or(d.check_on_open),
            check_on_wake: field(&v, "check_on_wake").unwrap_or(d.check_on_wake),
            send_every: field(&v, "send_every").filter(|m| SEND_EVERY.contains(m)).unwrap_or(d.send_every),
            wifi: field(&v, "wifi").unwrap_or(d.wifi),
            preset: field(&v, "preset").unwrap_or(d.preset),
            address: field(&v, "address").unwrap_or(d.address),
            username: field(&v, "username").unwrap_or(d.username),
            key: field(&v, "key").unwrap_or(d.key),
            matching: field(&v, "matching").unwrap_or(d.matching),
            send_details: BookDetails {
                crosspoint: field(details, "crosspoint").unwrap_or(d.send_details.crosspoint),
                readest: field(details, "readest").unwrap_or(d.send_details.readest),
                other: field(details, "other").unwrap_or(d.send_details.other),
            },
            send_highlights: SendHighlights {
                crosspoint: field(highlights, "crosspoint").unwrap_or(d.send_highlights.crosspoint),
                readest: field(highlights, "readest").unwrap_or(d.send_highlights.readest),
                other: field(highlights, "other").unwrap_or(d.send_highlights.other),
            },
            // Signed in only when every field is there; a missing field is
            // signed out.
            readest: match (
                field::<String>(readest, "username"),
                field::<String>(readest, "key"),
                field::<String>(readest, "key_id"),
            ) {
                (Some(username), Some(key), Some(key_id)) => ReadestLogin { username, key, key_id },
                _ => ReadestLogin::default(),
            },
        };
        // The old single switch only tells us the choice for the saved preset.
        if let Some(on) = details.as_bool() {
            config.set_send_details(on);
        }
        // Before the CrossPoint preset, its server was set up as Other. Only a
        // config without `send_details` (saved before it) moves, so choosing
        // Other with that address later stays Other.
        if config.preset == Preset::Other && details.is_null() && is_crosspoint_server(&config.address) {
            config.preset = Preset::CrossPoint;
        }
        Ok(config)
    }
}
