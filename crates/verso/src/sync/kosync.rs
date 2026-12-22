//! The KOReader sync protocol (kosync), which BookOrbit serves under
//! `/api/v1/koreader` and Readest at its CrossPoint Server. A book is named
//! as KOReader's *Document matching method* says ([`Matching`]): by the
//! partial MD5 of its file, so only byte-identical copies match across
//! devices, or by the MD5 of its file name. Requests carry the username and
//! the password's (or Readest key's) MD5 in `x-auth-user` and `x-auth-key`.
//! A record's `progress` is an XPointer, or for paged formats KOReader's
//! 1-based page number as text, which maps to Verso's 0-based `pdf:<page>`.
//! A push may carry the book's `metadata` ([`Details`]). Only an `http://`
//! address gets a client that allows plain HTTP; any other refuses it,
//! redirects included.
use super::clippings::Item;
use super::{Config, Details, Key, Local, Matching, Preset, Remote, Server, SyncError};
use crate::document::{Position, pdf};
use crate::net::{Answer, Client, FetchError};
use md5::{Digest, Md5};
use serde_json::Value;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

/// Where BookOrbit serves kosync, under its address.
pub const BOOKORBIT_PATH: &str = "/api/v1/koreader";
/// KOReader's public sync server.
pub const KOREADER_SERVER: &str = "https://sync.koreader.rocks";
/// CrossPoint Sync's hosted server, kosync at its root.
pub const CROSSPOINT_SERVER: &str = "https://sync.crosspointreader.com";
/// Readest's CrossPoint Server, kosync under this root.
pub const READEST_SERVER: &str = "https://web.readest.com/api/crosspoint";
/// The `device` our records carry.
const DEVICE: &str = "Verso";
/// What KOReader's client asks for.
const ACCEPT: &str = "application/vnd.koreader.v1+json";
const CONNECT: Duration = Duration::from_secs(10);
const TOTAL: Duration = Duration::from_secs(20);
/// A progress record is a few hundred bytes.
const MAX_REPLY: u64 = 64 * 1024;

/// The kosync root the settings point at, without a trailing slash.
pub fn base(config: &Config) -> String {
    let address = config.address.trim().trim_end_matches('/');
    match config.preset {
        Preset::BookOrbit => format!("{address}{BOOKORBIT_PATH}"),
        Preset::Koreader => KOREADER_SERVER.to_owned(),
        Preset::CrossPoint => CROSSPOINT_SERVER.to_owned(),
        Preset::Readest => READEST_SERVER.to_owned(),
        Preset::Other => address.to_owned(),
    }
}

/// Whether `url` is plain HTTP, which only the sync client allows.
pub fn is_plain_http(url: &str) -> bool {
    url.get(..7).is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://"))
}

/// A kosync server and the login for it.
pub struct Kosync {
    base: String,
    client: Client,
    username: String,
    /// The password's MD5.
    key: String,
    /// This device's id (`State::device_id`), sent with every push.
    device_id: String,
    matching: Matching,
}

impl Kosync {
    pub fn new(config: &Config, device_id: &str) -> Self {
        Self::bounded(config, device_id, TOTAL)
    }

    /// Each request gives up after `total` (sleep's short send).
    pub fn bounded(config: &Config, device_id: &str, total: Duration) -> Self {
        let base = base(config);
        let client = Client::new(CONNECT.min(total), total, !is_plain_http(&base));
        let login = config.login();
        Self {
            base,
            client,
            username: login.username,
            key: login.key,
            device_id: device_id.to_owned(),
            matching: login.matching,
        }
    }

    fn headers(&self) -> [(&str, &str); 3] {
        [("Accept", ACCEPT), ("x-auth-user", &self.username), ("x-auth-key", &self.key)]
    }

    fn get(&self, path: &str) -> Result<Answer, SyncError> {
        let url = format!("{}{path}", self.base);
        self.client.get_answer(&url, &self.headers(), MAX_REPLY).map_err(fetch_error)
    }
}

impl Server for Kosync {
    fn book_key(&self, path: &Path) -> io::Result<Key> {
        match self.matching {
            Matching::Contents => partial_md5(path),
            Matching::Filename => filename_md5(path),
        }
    }

    /// An empty record (`{}`) or a 404 is no progress.
    fn pull(&self, key: &Key) -> Result<Option<Remote>, SyncError> {
        let answer = self.get(&format!("/syncs/progress/{}", key.0))?;
        match answer.status {
            200 => remote(&answer.body),
            404 => Ok(None),
            _ => Err(status_error(&answer)),
        }
    }

    fn push(&self, key: &Key, local: &Local, details: Option<&Details>) -> Result<Option<u64>, SyncError> {
        let mut body = serde_json::json!({
            "document": key.0,
            "progress": progress(&local.position),
            "percentage": f64::from(local.progress) / 10_000.0,
            "device": DEVICE,
            "device_id": self.device_id,
        });
        if let Some(metadata) = details.and_then(metadata) {
            body["metadata"] = metadata;
        }
        let url = format!("{}/syncs/progress", self.base);
        let answer =
            self.client.put_json(&url, &self.headers(), body.to_string().as_bytes(), MAX_REPLY).map_err(fetch_error)?;
        if !matches!(answer.status, 200 | 202) {
            return Err(status_error(&answer));
        }
        let timestamp = serde_json::from_slice::<Value>(&answer.body).ok().and_then(|v| timestamp(v.get("timestamp")?));
        match timestamp {
            Some(timestamp) => Ok(Some(timestamp)),
            // Not every server answers with the record's time: read it back.
            None => match self.pull(key)? {
                Some(remote) if remote.device_id == self.device_id => Ok((!remote.undated).then_some(remote.timestamp)),
                _ => Err(SyncError::Unreadable),
            },
        }
    }

    fn check(&self) -> Result<(), SyncError> {
        let answer = self.get("/users/auth")?;
        if answer.status != 200 {
            return Err(status_error(&answer));
        }
        // A web app can answer every path with its page and a 200 (BookOrbit's
        // address under Other does): only JSON is a kosync answer.
        match serde_json::from_slice::<Value>(&answer.body) {
            Ok(_) => Ok(()),
            Err(_) => Err(SyncError::NotSyncServer),
        }
    }

    /// PUTs one batch to the clippings API; a batch counts as sent only
    /// when the server's `accepted` equals its item count (the caller
    /// compares). A 2xx without that count is unreadable.
    fn send_clippings(&self, key: &Key, items: &[Item]) -> Result<usize, SyncError> {
        let url = format!("{}/api/v1/clippings/{}", self.base, key.0);
        let body = serde_json::json!({ "items": items });
        let answer =
            self.client.put_json(&url, &self.headers(), body.to_string().as_bytes(), MAX_REPLY).map_err(fetch_error)?;
        if !(200..300).contains(&answer.status) {
            if answer.status == 403
                && let Some(code) = refusal_code(&answer.body)
            {
                log::info!("sync: clippings: the server refused a batch of {} (code {code})", items.len());
            }
            return Err(status_error(&answer));
        }
        let accepted = serde_json::from_slice::<Value>(&answer.body)
            .ok()
            .and_then(|v| v.get("accepted").and_then(Value::as_u64))
            .and_then(|n| usize::try_from(n).ok());
        accepted.ok_or(SyncError::Unreadable)
    }
}

/// A position as kosync's `progress`: KOReader's 1-based page for a paged
/// format, else the XPointer.
fn progress(position: &Position) -> String {
    match pdf::parse_position(position) {
        Some((page, _)) => (page + 1).to_string(),
        None => position.0.clone(),
    }
}

/// kosync's `progress` as a position. A page number is all digits, which
/// an XPointer never is.
fn position(progress: &str) -> Option<Position> {
    if !progress.is_empty() && progress.bytes().all(|b| b.is_ascii_digit()) {
        let page = progress.parse::<usize>().ok()?.checked_sub(1)?;
        return Some(pdf::position(page, 0));
    }
    (!progress.is_empty()).then(|| Position(progress.to_owned()))
}

/// A `GET syncs/progress` body; None when it holds nothing to go to.
fn remote(body: &[u8]) -> Result<Option<Remote>, SyncError> {
    let record: Value = serde_json::from_slice(body).map_err(|_| SyncError::Unreadable)?;
    if !record.is_object() {
        return Err(SyncError::Unreadable);
    }
    let text = |name: &str| record.get(name).and_then(Value::as_str).filter(|s| !s.is_empty());
    let position = match record.get("progress") {
        Some(Value::String(s)) => position(s),
        Some(Value::Number(n)) => position(&n.to_string()),
        _ => None,
    };
    let percent = match record.get("percentage") {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.parse().ok(),
        _ => None,
    }
    .filter(|p| p.is_finite())
    .map(|p| p.clamp(0.0, 1.0));
    if position.is_none() && percent.is_none() {
        return Ok(None);
    }
    // Komga's records have no `timestamp`: the service numbers them.
    let sent = record.get("timestamp").filter(|t| !t.is_null());
    let timestamp = sent.map(|t| timestamp(t).ok_or(SyncError::Unreadable)).transpose()?;
    Ok(Some(Remote {
        position,
        percent,
        device: text("device_name").or_else(|| text("device")).unwrap_or_default().to_owned(),
        device_id: text("device_id").unwrap_or_default().to_owned(),
        timestamp: timestamp.unwrap_or(0),
        undated: timestamp.is_none(),
        ..Default::default()
    }))
}

/// A record's `timestamp` in whole seconds. A negative one is 0, never newer
/// than anything: Kavita gives a book nobody has read .NET's `DateTime.MinValue`
/// (-62135596800).
fn timestamp(value: &Value) -> Option<u64> {
    if let Some(t) = value.as_u64() {
        return Some(t);
    }
    if value.as_i64().is_some() {
        return Some(0);
    }
    // Whole seconds of a fractional time; saturating, so negative is 0.
    value.as_f64().filter(|t| t.is_finite()).map(|t| t as u64)
}

/// KOReader's `metadata` (filename, title, authors) plus CrossPoint's
/// `language`, without the empty fields; None when all are empty. Servers
/// that don't know it ignore it.
fn metadata(details: &Details) -> Option<Value> {
    let fields = [
        ("filename", &details.filename),
        ("title", &details.title),
        ("authors", &details.authors),
        ("language", &details.language),
    ];
    let object: serde_json::Map<String, Value> = fields
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, v)| (k.to_owned(), Value::String(v.clone())))
        .collect();
    (!object.is_empty()).then_some(Value::Object(object))
}

/// The server's own `code` in a 403's body. Only a number: the rest of the
/// body is the server's to write, and this is logged.
fn refusal_code(body: &[u8]) -> Option<u64> {
    serde_json::from_slice::<Value>(body).ok()?.get("code")?.as_u64()
}

fn status_error(answer: &Answer) -> SyncError {
    match answer.status {
        401 => SyncError::Unauthorized,
        403 => SyncError::Forbidden,
        429 => SyncError::TooManyRequests { retry_after: answer.retry_after },
        code => SyncError::Status(code),
    }
}

/// Statuses come back as answers, so what's left is the network (or a
/// plain-HTTP address or redirect where HTTPS is required), or an answer
/// too large to be a record.
fn fetch_error(e: FetchError) -> SyncError {
    match e {
        FetchError::TooLarge(_) => SyncError::Unreadable,
        FetchError::Status(code) => SyncError::Status(code),
        e => SyncError::Network(e.reason()),
    }
}

/// KOReader's `util.partialMD5`: the MD5 of up to 1 KiB at offset 0, then
/// at `1024 << 2i` for i = 0..10, stopping at the end of the file. About
/// 12 KB read. KOReader starts at `lshift(1024, -2)`, which LuaJIT's
/// masked shift makes 0: checked against 50 real sidecars'
/// `partial_md5_checksum`.
pub fn partial_md5(path: &Path) -> io::Result<Key> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Md5::new();
    let mut sample = Vec::with_capacity(1024);
    for offset in std::iter::once(0).chain((0..=10).map(|i| 1024u64 << (2 * i))) {
        file.seek(SeekFrom::Start(offset))?;
        sample.clear();
        (&mut file).take(1024).read_to_end(&mut sample)?;
        if sample.is_empty() {
            break;
        }
        hash.update(&sample);
    }
    Ok(Key(hash.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

/// KOReader's Filename matching: the MD5 of the file's name with its
/// extension, as the file system stores it.
pub fn filename_md5(path: &Path) -> io::Result<Key> {
    let name = path.file_name().ok_or_else(|| io::Error::other("no file name"))?;
    Ok(Key(Md5::digest(name.as_encoded_bytes()).iter().map(|b| format!("{b:02x}")).collect()))
}

#[cfg(test)]
mod tests;
