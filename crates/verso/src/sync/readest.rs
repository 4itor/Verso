//! Readest's sign-in and sign-out API: the device-code flow and key
//! revocation at [`READEST_SERVER`]. Answers are outside input: each is
//! bounded like a sync answer and checked before use. `user_code` is two
//! groups of four capital letters; the QR link is built from the server's
//! origin and the code, never from the answer's link; `interval` is clamped
//! to 5–60 s and `expires_in` to at most 30 minutes; the key id (`id`) must
//! be a UUID; and the username has control characters stripped, at most 256
//! bytes, and [`READEST_FALLBACK_USERNAME`] when empty. A poll gives up after
//! 10 s in all (start and revoke after 20 s); 408 keeps polling as pending,
//! and 429 or `slow_down` tell the caller to slow down. The device code and
//! key are secrets and are never logged; the saved login holds only the key's
//! MD5 ([ReadestLogin]).
use super::kosync::{READEST_SERVER, is_plain_http};
use super::{READEST_FALLBACK_USERNAME, ReadestLogin, password_key};
use crate::net::{Client, FetchError};
use serde_json::Value;
use std::fmt;
use std::time::Duration;

/// A sign-in answer is a few hundred bytes.
const MAX_REPLY: u64 = 64 * 1024;
const CONNECT: Duration = Duration::from_secs(10);
const TOTAL: Duration = Duration::from_secs(20);
const POLL_TOTAL: Duration = Duration::from_secs(10);
/// Readest's stated interval and expiry bounds.
const MIN_INTERVAL: f64 = 5.0;
const MAX_INTERVAL: f64 = 60.0;
const MAX_EXPIRES: f64 = 30.0 * 60.0;
const MAX_USERNAME_BYTES: usize = 256;

/// Why a Readest sign-in or sign-out request didn't finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The device code expired before it was approved.
    Expired,
    /// Readest refused the request (`invalid_request`, `access_denied`, ...).
    Refused,
    /// No answer: no network, a timeout or a refused connection. The text
    /// names no host (`FetchError::reason`).
    Network(String),
    /// Another HTTP status.
    Status(u16),
    /// An answer that isn't what the protocol says.
    Unreadable,
    /// The saved login couldn't be written to settings.
    Storage,
    /// A saved key id isn't a UUID.
    InvalidKeyId,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expired => f.write_str("The sign-in code expired"),
            Self::Refused => f.write_str("Readest refused the sign-in"),
            Self::Network(e) => write!(f, "Couldn't reach Readest: {e}"),
            Self::Status(code) => write!(f, "Readest answered {code}"),
            Self::Unreadable => f.write_str("Readest's answer couldn't be read"),
            Self::Storage => f.write_str("Couldn't save the Readest login"),
            Self::InvalidKeyId => f.write_str("The saved Readest key id isn't valid"),
        }
    }
}
impl std::error::Error for Error {}

/// A started device-code sign-in. The device code is a secret and lives only
/// in memory; the debug output leaves both codes out.
pub struct Started {
    pub device_code: String,
    pub user_code: String,
    pub link: String,
    pub interval: Duration,
    pub expires: Duration,
}
impl fmt::Debug for Started {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Started")
            .field("interval", &self.interval)
            .field("expires", &self.expires)
            .field("device_code", &"<redacted>")
            .field("user_code", &"<redacted>")
            .field("link", &"<redacted>")
            .finish()
    }
}

/// What one token poll found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Poll {
    /// Readest says the code hasn't been approved yet.
    Pending,
    /// Readest asked the client to poll less often (429 or `slow_down`).
    SlowDown,
    /// Approved, with the account and the key's MD5 saved as the login.
    Approved(ReadestLogin),
}

/// Readest's HTTP API at a server root.
pub struct Readest {
    base: String,
    client: Client,
    poll_client: Client,
}
impl Readest {
    /// A root at `base`: HTTPS unless it's plain HTTP (tests).
    pub fn at(base: &str) -> Self {
        let base = base.trim().trim_end_matches('/').to_owned();
        let https_only = !is_plain_http(&base);
        let client = Client::new(CONNECT.min(TOTAL), TOTAL, https_only);
        let poll_client = Client::new(CONNECT.min(POLL_TOTAL), POLL_TOTAL, https_only);
        Self { base, client, poll_client }
    }

    /// `POST /device/code`.
    pub fn start(&self) -> Result<Started, Error> {
        let url = format!("{}/device/code", self.base);
        let answer = self.client.post_json(&url, &[], b"{}", MAX_REPLY).map_err(fetch_error)?;
        if !(200..300).contains(&answer.status) {
            return Err(Error::Status(answer.status));
        }
        parse_start(&answer.body)
    }

    /// `POST /device/token` with the device code.
    pub fn poll(&self, device_code: &str) -> Result<Poll, Error> {
        let body = serde_json::json!({ "device_code": device_code }).to_string();
        let url = format!("{}/device/token", self.base);
        let answer = self.poll_client.post_json(&url, &[], body.as_bytes(), MAX_REPLY).map_err(fetch_error)?;
        match answer.status {
            400 => return poll_error(&answer.body),
            408 => return Ok(Poll::Pending),
            429 => return Ok(Poll::SlowDown),
            200..=299 => {}
            code => return Err(Error::Status(code)),
        }
        parse_token(&answer.body).map(Poll::Approved)
    }

    /// `DELETE /keys/:id`. The key id is the capability. A 404 is already
    /// revoked and counts as signed out.
    pub fn revoke(&self, key_id: &str) -> Result<(), Error> {
        if !is_uuid(key_id) {
            return Err(Error::InvalidKeyId);
        }
        let url = format!("{}/keys/{}", self.base, key_id);
        let answer = self.client.delete(&url, &[], MAX_REPLY).map_err(fetch_error)?;
        match answer.status {
            200..=299 | 404 => Ok(()),
            code => Err(Error::Status(code)),
        }
    }
}

fn fetch_error(e: FetchError) -> Error {
    match e {
        FetchError::TooLarge(_) => Error::Unreadable,
        FetchError::Status(code) => Error::Status(code),
        e => Error::Network(e.reason()),
    }
}

/// The origin `READEST_SERVER` is served under.
fn server_origin() -> &'static str {
    let server = READEST_SERVER;
    let start = server.find("://").map_or(0, |i| i + 3);
    let rest = &server[start..];
    match rest.find('/') {
        Some(i) => &server[..start + i],
        None => server,
    }
}

fn is_uuid(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn valid_user_code(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 9 && b[4] == b'-' && b.iter().enumerate().all(|(i, &c)| i == 4 || c.is_ascii_uppercase())
}

fn clean_username(text: &str) -> String {
    let mut clean = String::new();
    for c in text.chars().filter(|c| !c.is_control()) {
        if clean.len() + c.len_utf8() > MAX_USERNAME_BYTES {
            break;
        }
        clean.push(c);
    }
    if clean.is_empty() { READEST_FALLBACK_USERNAME.to_owned() } else { clean }
}

fn seconds(value: &Value) -> Result<f64, Error> {
    value.as_f64().filter(|s| s.is_finite()).ok_or(Error::Unreadable)
}

/// `POST /device/code`'s answer.
pub(crate) fn parse_start(body: &[u8]) -> Result<Started, Error> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Error::Unreadable)?;
    let object = value.as_object().ok_or(Error::Unreadable)?;
    let device_code = object
        .get("device_code")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or(Error::Unreadable)?
        .to_owned();
    let user_code = object.get("user_code").and_then(Value::as_str).ok_or(Error::Unreadable)?;
    if !valid_user_code(user_code) {
        return Err(Error::Unreadable);
    }
    // The answer's link isn't used: Readest's web app lives at the server's
    // origin under /link.
    let link = format!("{}/link?code={user_code}", server_origin());
    let interval = match object.get("interval") {
        Some(v) => Duration::from_secs_f64(seconds(v)?.clamp(MIN_INTERVAL, MAX_INTERVAL)),
        None => Duration::from_secs_f64(MIN_INTERVAL),
    };
    let expires = seconds(object.get("expires_in").ok_or(Error::Unreadable)?)?;
    if expires < 0.0 {
        return Err(Error::Unreadable);
    }
    Ok(Started {
        device_code,
        user_code: user_code.to_owned(),
        link,
        interval,
        expires: Duration::from_secs_f64(expires.min(MAX_EXPIRES)),
    })
}

/// A 400 from `POST /device/token`: pending, expired or refused.
pub(crate) fn poll_error(body: &[u8]) -> Result<Poll, Error> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Error::Unreadable)?;
    let object = value.as_object().ok_or(Error::Unreadable)?;
    match object.get("error").and_then(Value::as_str) {
        Some("authorization_pending") => Ok(Poll::Pending),
        Some("slow_down") => Ok(Poll::SlowDown),
        Some("expired_token") => Err(Error::Expired),
        Some(_) => Err(Error::Refused),
        None => Err(Error::Unreadable),
    }
}

/// An approved `POST /device/token` answer.
pub(crate) fn parse_token(body: &[u8]) -> Result<ReadestLogin, Error> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Error::Unreadable)?;
    let object = value.as_object().ok_or(Error::Unreadable)?;
    let access_token =
        object.get("access_token").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or(Error::Unreadable)?;
    let key_id = object.get("id").and_then(Value::as_str).filter(|s| is_uuid(s)).ok_or(Error::Unreadable)?.to_owned();
    let username = match object.get("username") {
        Some(Value::String(text)) => clean_username(text),
        None | Some(Value::Null) => READEST_FALLBACK_USERNAME.to_owned(),
        Some(_) => return Err(Error::Unreadable),
    };
    Ok(ReadestLogin { username, key: password_key(access_token), key_id })
}
