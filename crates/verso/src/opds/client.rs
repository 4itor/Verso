//! Catalogue requests and login.
//!
//! One [`Auth`] per catalogue is shared by the fetch threads and the
//! download thread: it remembers the scheme the server challenged with
//! (Basic or Digest, with its nonce) so later requests log in at once,
//! and the first request goes without credentials.
//! A second `401` is a wrong password (`stale=true` is a new nonce, not
//! one); `403` and `404` have their own errors.
//!
//! Credentials go only to the catalogue's origin (scheme, host and port).
//! Redirects are followed here, one hop at a time: ureq's
//! `RedirectAuthHeaders::SameHost` compares hosts only and would carry
//! the login to another port, so the client follows redirects with
//! [`Client::get_no_redirect`] and compares the full origin itself.
//! Digest's `uri=` is the final path (after any redirect).
//!
//! Plain HTTP is allowed only for an `http://` catalogue, as for the sync
//! server. Logs name the host and the status only: a Kavita address holds
//! its API key and a search URL holds what the reader typed, so
//! [`FetchError`]s (whose text can carry the URL) are mapped before
//! logging, and [`ClientError`]'s `Display` and `Debug` name only the kind
//! of failure, never its text.
//!
//! [`CatalogueClient::run`] owns login for both GETs and downloads: it
//! generates the `Authorization` header for each hop's exact target (so a
//! redirect rebuilds Digest's `uri=` and takes the next nonce count), it
//! answers a `401` only on the catalogue's origin (an off-origin `401`
//! neither retries nor changes the remembered login), and it treats a
//! second non-`stale` `401` as a wrong password even under a fresh nonce,
//! while bounding `stale=true` retries.
use super::url::resolve;
use crate::lock::MutexExt;
use crate::net::{Answer, Client, FetchError, SaveError};
use base64::Engine;
use md5::{Digest, Md5};
use percent_encoding::percent_decode_str;
use std::fmt;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many redirects one request follows.
const MAX_REDIRECTS: usize = 5;
/// How many `stale=true` challenges one request answers before giving up
/// as a login error (a server handing out a fresh nonce every time must
/// not loop the request forever).
const MAX_STALE_ANSWERS: usize = 2;
/// The most bytes of one answer's headers, as text (a challenge longer
/// than this is not parsed).
const MAX_CHALLENGE: usize = 8 * 1024;
/// A nonce whose count has run out is answered again from its challenge.
const NC_MAX: u64 = 1 << 24;

/// Why a catalogue request failed. The UI translates each error kind.
///
/// `Display` and `Debug` never quote the wrapped [`FetchError`] or
/// [`SaveError`]: their text can carry the full URL twice over (a Kavita
/// API key, a search query), so both render the kind only ([`Self::kind`]),
/// for the `Save` fetch as much as for a bare fetch.
pub enum ClientError {
    /// A second `401`: the username or password is wrong.
    Login,
    /// The server refused (`403`).
    Forbidden,
    /// The address has no catalogue there (`404`).
    NotFound,
    /// Any other HTTP status.
    Status(u16),
    /// The network (or TLS, or a bad address): the `FetchError` without
    /// its URL-bearing text where that would leak a key or a query.
    Fetch(FetchError),
    /// Saving a download stopped: a network failure, too large, or
    /// cancelled by the reader.
    Save(SaveError),
}

impl Clone for ClientError {
    fn clone(&self) -> Self {
        match self {
            ClientError::Login => ClientError::Login,
            ClientError::Forbidden => ClientError::Forbidden,
            ClientError::NotFound => ClientError::NotFound,
            ClientError::Status(code) => ClientError::Status(*code),
            ClientError::Fetch(e) => ClientError::Fetch(e.clone()),
            ClientError::Save(SaveError::Fetch(e)) => ClientError::Save(SaveError::Fetch(e.clone())),
            ClientError::Save(SaveError::Cancelled) => ClientError::Save(SaveError::Cancelled),
            ClientError::Save(SaveError::Stalled) => ClientError::Save(SaveError::Stalled),
            ClientError::Save(SaveError::Io(e)) => {
                ClientError::Save(SaveError::Io(std::io::Error::new(e.kind(), e.to_string())))
            }
        }
    }
}

impl PartialEq for ClientError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ClientError::Login, ClientError::Login) => true,
            (ClientError::Forbidden, ClientError::Forbidden) => true,
            (ClientError::NotFound, ClientError::NotFound) => true,
            (ClientError::Status(a), ClientError::Status(b)) => a == b,
            (ClientError::Fetch(a), ClientError::Fetch(b)) => a == b,
            (ClientError::Save(a), ClientError::Save(b)) => format!("{a:?}") == format!("{b:?}"),
            _ => false,
        }
    }
}

impl fmt::Debug for ClientError {
    // The kind only, never the wrapped error's text (see the enum's comment):
    // a `FetchError::Insecure(url)` Debug would otherwise print the URL with
    // its key or query into any log that formats the error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The statuses keep their own words, as `Display` has them.
            ClientError::Login | ClientError::Forbidden | ClientError::NotFound | ClientError::Status(_) => {
                write!(f, "{self}")
            }
            other => write!(f, "ClientError({})", other.kind()),
        }
    }
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClientError::Login => write!(f, "Wrong username or password"),
            ClientError::Forbidden => write!(f, "The server refused this catalogue"),
            ClientError::NotFound => write!(f, "This address isn't an OPDS catalog"),
            ClientError::Status(code) => write!(f, "HTTP {code}"),
            // Never the wrapped text: it can carry the full URL. The kind's
            // words are the same ones a log line would use.
            ClientError::Fetch(_) | ClientError::Save(_) => write!(f, "{}", self.kind()),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<FetchError> for ClientError {
    fn from(e: FetchError) -> Self {
        ClientError::Fetch(e)
    }
}

impl ClientError {
    /// For the log: the host and the status only. A `FetchError`'s text
    /// can carry the full URL (with a Kavita key or a search query), so
    /// those variants are named, never quoted.
    pub fn kind(&self) -> String {
        match self {
            ClientError::Login => "login refused".into(),
            ClientError::Forbidden => "403".into(),
            ClientError::NotFound => "404".into(),
            ClientError::Status(code) => code.to_string(),
            ClientError::Fetch(FetchError::Timeout) => "timed out".into(),
            ClientError::Fetch(FetchError::TooLarge(_)) => "too large".into(),
            ClientError::Fetch(FetchError::Status(code)) => code.to_string(),
            ClientError::Fetch(FetchError::Insecure(_)) => "not HTTPS".into(),
            // Refused, no route or DNS: `reason` names it without the URL.
            ClientError::Fetch(e @ FetchError::Unreachable(_)) => match e.reason() {
                reason if reason == "unreachable" => reason,
                reason => format!("unreachable, {reason}"),
            },
            ClientError::Fetch(FetchError::Tls(_)) => "TLS failed".into(),
            ClientError::Fetch(FetchError::Other(_)) => "bad response".into(),
            ClientError::Save(SaveError::Fetch(e)) => ClientError::Fetch(e.clone()).kind(),
            ClientError::Save(SaveError::Io(_)) => "disk error".into(),
            ClientError::Save(SaveError::Cancelled) => "cancelled".into(),
            ClientError::Save(SaveError::Stalled) => "stalled".into(),
        }
    }
}

/// One catalogue's login, shared by its threads: the credentials, the
/// scheme the server challenged with, and the Digest nonce count.
pub struct Auth {
    username: String,
    password: String,
    /// The catalogue's origin; credentials never leave it.
    origin: Origin,
    state: Mutex<Option<Scheme>>,
}

impl Auth {
    /// An empty login (nothing saved): requests go out bare, as they
    /// would for a catalogue without users.
    pub fn anonymous(origin: &str) -> Arc<Self> {
        Arc::new(Self::new(origin, String::new(), String::new()))
    }

    /// The login for a saved catalogue: its address and credentials.
    pub fn for_catalog(catalog: &crate::store::Catalog) -> Self {
        Self::new(&catalog.url, catalog.username.clone(), catalog.password.clone())
    }

    /// A login for the catalogue at `origin` (its address or any URL on
    /// it; only the origin is kept).
    pub fn new(origin: &str, username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            origin: Origin::parse(origin).unwrap_or_default(),
            state: Mutex::new(None),
        }
    }

    fn has_credentials(&self) -> bool {
        !self.username.is_empty() || !self.password.is_empty()
    }

    /// Whether `url` is on this catalogue's origin.
    pub fn allows(&self, url: &str) -> bool {
        Origin::parse(url).is_some_and(|o| o == self.origin)
    }

    /// The remembered scheme, if login is remembered (the caller asks
    /// [`Self::allows`] first).
    fn scheme(&self) -> Option<Scheme> {
        self.state.lock_unpoisoned().clone()
    }

    /// Remembers the scheme a `401` challenged with, so later requests
    /// log in at once, and returns the scheme actually stored. A Digest
    /// challenge naming the nonce already active keeps that nonce's
    /// counter (a repeated challenge, or a `stale` one naming the same
    /// nonce), so counts never restart under a live nonce — and the caller
    /// answers from the returned merged state, never from its own fresh
    /// box, so two requests answering the same simultaneous challenge
    /// cannot both draw `nc=1` from separate counters.
    fn remember(&self, scheme: Scheme) -> Scheme {
        let mut state = self.state.lock_unpoisoned();
        match (&scheme, state.as_ref()) {
            (Scheme::Digest(next), Some(Scheme::Digest(active))) if active.challenge.nonce == next.challenge.nonce => {
                // Same nonce again: share the live counter itself, so
                // threads already holding the state and this one draw from
                // one series (copying its value would restart counts under
                // the holders). The incoming challenge is the remembered
                // one — its realm and opaque are the freshest — over the
                // shared count.
                let mut merged = (**next).clone();
                merged.nc = active.nc.clone();
                let merged = Scheme::Digest(Box::new(merged));
                *state = Some(merged.clone());
                merged
            }
            _ => {
                *state = Some(scheme.clone());
                scheme
            }
        }
    }

    /// The header a `401` asks for, remembering its scheme. Kept for the
    /// stale test; the request loop answers through [`Self::remember`]
    /// and [`Self::answer`] the same way, from the scheme `remember`
    /// returns.
    #[cfg(test)]
    fn answer_challenge(&self, challenge: &str, url: &str) -> Option<String> {
        let parsed = Challenge::parse(challenge)?;
        let scheme = match parsed.scheme {
            ChallengeScheme::Basic => Scheme::Basic,
            ChallengeScheme::Digest(d) => Scheme::Digest(Box::new(DigestState::new(d))),
        };
        let scheme = self.remember(scheme);
        Some(self.answer(&scheme, url))
    }

    fn answer(&self, scheme: &Scheme, url: &str) -> String {
        match scheme {
            Scheme::Basic => {
                let token =
                    base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.username, self.password));
                format!("Basic {token}")
            }
            Scheme::Digest(d) => digest_header(&self.username, &self.password, d, url),
        }
    }
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Auth")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .field("origin", &self.origin.render())
            .finish()
    }
}

/// The scheme a server challenged with, remembered for later requests.
#[derive(Clone, Debug)]
enum Scheme {
    Basic,
    Digest(Box<DigestState>),
}

/// A Digest challenge with its live nonce count. The count is an
/// [`Arc`] attached to this one active nonce: every thread answering it
/// takes the next number from the same counter, so counts stay monotonic
/// across threads without retaining a map of every historical nonce (a
/// `stale=true` challenge with a new nonce replaces the state, and the old
/// count goes with the old nonce; one naming the same nonce shares it).
#[derive(Debug)]
struct DigestState {
    challenge: DigestChallenge,
    nc: Arc<AtomicU64>,
}

impl Clone for DigestState {
    // Cloning the state (a remembered scheme handed to one request) shares
    // the nonce's counter, so counts stay monotonic across threads.
    fn clone(&self) -> Self {
        Self { challenge: self.challenge.clone(), nc: self.nc.clone() }
    }
}

impl DigestState {
    fn new(challenge: DigestChallenge) -> Self {
        Self { challenge, nc: Arc::new(AtomicU64::new(0)) }
    }

    /// The next nonce count for this nonce, starting at 1. A count that
    /// has run out is answered again from its challenge (the caller gets
    /// a `401` with `stale=true` and re-answers under the new nonce).
    fn next_nc(&self) -> u64 {
        let nc = self.nc.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        nc.min(NC_MAX)
    }
}

/// A parsed Digest challenge.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DigestChallenge {
    realm: String,
    nonce: String,
    opaque: Option<String>,
    algorithm: Algorithm,
    qop: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Algorithm {
    Md5,
    Md5Sess,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ChallengeScheme {
    Basic,
    Digest(DigestChallenge),
}

struct Challenge {
    scheme: ChallengeScheme,
    stale: bool,
}

impl Challenge {
    /// Parses one `WWW-Authenticate` value into the scheme this client
    /// answers. Unknown schemes and malformed challenges are `None`.
    ///
    /// Several challenges may share one value (one header, or several
    /// headers read as one): a challenge starts at its scheme token and
    /// runs to the next challenge or the end, carrying commas only inside
    /// quoted values. Each challenge's `stale` is read from its own
    /// parameters, so one scheme's `stale=true` never blesses another's.
    /// An unsupported Digest (SHA-256, `qop=auth-int`, a missing nonce)
    /// is skipped when a supported challenge follows it.
    fn parse(value: &str) -> Option<Self> {
        if value.len() > MAX_CHALLENGE {
            return None;
        }
        for (scheme, params) in challenges(value) {
            match scheme.to_ascii_lowercase().as_str() {
                "basic" => {
                    return Some(Self { scheme: ChallengeScheme::Basic, stale: param_bool(params, "stale") });
                }
                "digest" => {
                    if let Some(digest) = DigestChallenge::parse_params(params) {
                        return Some(Self {
                            scheme: ChallengeScheme::Digest(digest),
                            stale: param_bool(params, "stale"),
                        });
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// Splits a `WWW-Authenticate` value into `(scheme, params)` per
/// challenge, honouring quoted strings (a comma inside quotes, or a
/// scheme-shaped word inside a quoted realm, starts no challenge). A
/// scheme token is a `token` (RFC 9110 §5.6.2) at the start or right
/// after an unquoted comma; its parameters run to the next challenge.
fn challenges(value: &str) -> Vec<(&str, &str)> {
    let bytes = value.as_bytes();
    let mut starts: Vec<(usize, usize)> = Vec::new(); // (scheme start, scheme end)
    let mut i = 0;
    let mut boundary = true; // at the start, or just past an unquoted comma
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                // A quoted string is parameter data, never a boundary.
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 1;
                    } else if bytes[i] == b'"' {
                        break;
                    }
                    i += 1;
                }
                i += 1;
                boundary = false;
            }
            b',' => {
                i += 1;
                boundary = true;
            }
            b' ' | b'\t' => i += 1,
            c if boundary && is_token_char(c) => {
                let start = i;
                while i < bytes.len() && is_token_char(bytes[i]) {
                    i += 1;
                }
                // A token directly followed by `=` is a parameter name
                // (the previous challenge's params), not a scheme.
                if bytes.get(i) != Some(&b'=') {
                    starts.push((start, i));
                }
                boundary = false;
            }
            _ => {
                i += 1;
                boundary = false;
            }
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(n, &(start, end))| {
            let params_end = starts.get(n + 1).map_or(value.len(), |&(next, _)| next);
            (&value[start..end], value[end..params_end].trim_end_matches([',', ' ', '\t']))
        })
        .collect()
}

/// RFC 9110 `tchar`: the characters a scheme token may hold.
fn is_token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
        )
}

/// Whether challenge parameters carry `name=true` (quoted or bare). Only
/// this challenge's own slice is searched, and quoted values are skipped,
/// so a realm that mentions `stale=true` cannot set it.
fn param_bool(params: &str, name: &str) -> bool {
    let lower = params.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 1;
                } else if bytes[i] == b'"' {
                    break;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        if lower[i..].starts_with(name) {
            let after = lower[i + name.len()..].trim_start_matches([' ', '\t']);
            if let Some(after) = after.strip_prefix('=') {
                let after = after.trim_start_matches([' ', '\t']).trim_start_matches('"');
                if after.starts_with("true") {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

impl DigestChallenge {
    /// Parses the Digest parameters (`realm`, `nonce`, …), refusing a
    /// challenge without a nonce or with an algorithm MD5/MD5-sess
    /// cannot answer.
    fn parse_params(params: &str) -> Option<Self> {
        let map = parse_auth_params(params);
        let get = |name: &str| map.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
        let realm = get("realm")?;
        let nonce = get("nonce")?;
        if nonce.is_empty() {
            return None;
        }
        let algorithm = match get("algorithm").as_deref().unwrap_or("MD5").to_ascii_uppercase().as_str() {
            "MD5" => Algorithm::Md5,
            "MD5-SESS" => Algorithm::Md5Sess,
            _ => return None,
        };
        let qop = get("qop");
        if let Some(qop) = &qop
            && !qop.split(',').any(|v| v.trim().eq_ignore_ascii_case("auth"))
        {
            return None;
        }
        Some(Self { realm, nonce, opaque: get("opaque"), algorithm, qop })
    }
}

/// Splits auth parameters on commas, honouring quoted strings (a comma
/// inside quotes does not split). Quotes are stripped; backslash escapes
/// inside them are kept as the escaped character.
fn parse_auth_params(params: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = params.chars().peekable();
    while chars.peek().is_some() {
        // Skip separators and whitespace.
        while matches!(chars.peek(), Some(',') | Some(' ') | Some('\t')) {
            chars.next();
        }
        let mut name = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' {
                break;
            }
            name.push(c);
            chars.next();
        }
        if chars.next() != Some('=') {
            break;
        }
        while matches!(chars.peek(), Some(' ') | Some('\t')) {
            chars.next();
        }
        let mut value = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(escaped) = chars.next() {
                        value.push(escaped);
                    }
                } else if c == '"' {
                    break;
                } else {
                    value.push(c);
                }
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c == ',' {
                    break;
                }
                value.push(c);
                chars.next();
            }
        }
        // A flag without `=` is a scheme word, not a parameter.
        let name = name.trim();
        if !name.is_empty() && !name.contains(|c: char| c.is_whitespace()) {
            out.push((name.to_owned(), value.trim().to_owned()));
        }
        // Skip to the next comma.
        while let Some(&c) = chars.peek() {
            if c == ',' {
                chars.next();
                break;
            }
            chars.next();
        }
    }
    out
}

/// MD5 of `text`, as lowercase hex.
fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Digest's request target: the path (or `/`) with its query, as sent.
fn request_target(url: &str) -> String {
    let after = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let rest = &after[authority_end..];
    let rest = rest.split('#').next().unwrap_or(rest);
    if rest.starts_with('/') {
        if rest.is_empty() { "/".into() } else { rest.to_owned() }
    } else if let Some(query) = rest.strip_prefix('?') {
        format!("/?{query}")
    } else {
        "/".into()
    }
}

/// Builds the `Authorization: Digest …` header for `url` from the live
/// challenge state: each call takes the next nonce count for the state's
/// nonce and a fresh random `cnonce`, so a header built for one hop is
/// never reused for another target. Only `qop=auth` (or no `qop`) is
/// answered; a session (`MD5-sess`) challenge always sends its `cnonce`
/// and names its algorithm, qop or not.
fn digest_header(username: &str, password: &str, state: &DigestState, url: &str) -> String {
    let challenge = &state.challenge;
    let uri = request_target(url);
    let nc = state.next_nc();
    let cnonce = random_cnonce();
    digest_response(username, password, challenge, &uri, nc, &cnonce)
}

/// The Digest response for one header, with the count and client nonce
/// already chosen. Split out so a test can fix both, as RFC 2617 does.
fn digest_response(
    username: &str,
    password: &str,
    challenge: &DigestChallenge,
    uri: &str,
    nc: u64,
    cnonce: &str,
) -> String {
    let mut ha1 = md5_hex(&format!("{username}:{}:{password}", challenge.realm));
    if challenge.algorithm == Algorithm::Md5Sess {
        ha1 = md5_hex(&format!("{ha1}:{}:{cnonce}", challenge.nonce));
    }
    let ha2 = md5_hex(&format!("GET:{uri}"));
    let use_qop = challenge.qop.is_some();
    let nc_text = format!("{nc:08x}");
    let response = if use_qop {
        md5_hex(&format!("{ha1}:{}:{nc_text}:{cnonce}:auth:{ha2}", challenge.nonce))
    } else {
        md5_hex(&format!("{ha1}:{}:{ha2}", challenge.nonce))
    };
    let mut header = format!(
        "Digest username=\"{}\", realm=\"{}\", uri=\"{}\", response=\"{}\"",
        escape_quoted(username),
        escape_quoted(&challenge.realm),
        escape_quoted(uri),
        response
    );
    header.push_str(&format!(", nonce=\"{}\"", escape_quoted(&challenge.nonce)));
    if challenge.algorithm == Algorithm::Md5Sess {
        header.push_str(", algorithm=MD5-sess");
    }
    if use_qop {
        header.push_str(&format!(", nc={nc_text}, cnonce=\"{cnonce}\", qop=auth"));
    } else if challenge.algorithm == Algorithm::Md5Sess {
        // MD5-sess without qop still keys HA1 by the cnonce, so it goes out.
        header.push_str(&format!(", cnonce=\"{cnonce}\""));
    }
    if let Some(opaque) = &challenge.opaque {
        header.push_str(&format!(", opaque=\"{}\"", escape_quoted(opaque)));
    }
    header
}

/// A random client nonce: 8 bytes from `/dev/urandom`, hex. RNG failure is
/// not fatal here (unlike a login code, a guessable `cnonce` weakens one
/// header only): fall back to the time and the count, never panic.
fn random_cnonce() -> String {
    let mut bytes = [0u8; 8];
    if std::fs::File::open("/dev/urandom").is_ok_and(|mut f| f.read_exact(&mut bytes).is_ok()) {
        return bytes.iter().map(|b| format!("{b:02x}")).collect();
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    md5_hex(&format!("{nanos}"))[..16].to_owned()
}

fn escape_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A scheme, host and port. Default ports are normalized (`http` 80,
/// `https` 443), so `http://host` and `http://host:80` are one origin.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Origin {
    scheme: String,
    host: String,
    port: u16,
}

impl Origin {
    fn parse(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => return None,
        };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        // Userinfo (`user:pass@host`) is not part of the origin.
        let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
        let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
            // IPv6 literal: `[::1]:8080`.
            let end = stripped.find(']')?;
            let host = stripped[..end].to_ascii_lowercase();
            let after = &stripped[end + 1..];
            let port = if let Some(p) = after.strip_prefix(':') { p.parse().ok()? } else { default_port };
            (host, port)
        } else if let Some((host, port)) = authority.rsplit_once(':')
            && port.bytes().all(|b| b.is_ascii_digit())
            && !port.is_empty()
        {
            (host.to_ascii_lowercase(), port.parse().ok()?)
        } else {
            (authority.to_ascii_lowercase(), default_port)
        };
        if host.is_empty() {
            return None;
        }
        Some(Self { scheme, host, port })
    }

    fn render(&self) -> String {
        if self.scheme.is_empty() {
            return String::new();
        }
        let default_port = match self.scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => return String::new(),
        };
        let host = if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == default_port {
            format!("{}://{host}", self.scheme)
        } else {
            format!("{}://{host}:{}", self.scheme, self.port)
        }
    }

    /// The host for a log line (never a path or query).
    fn host_only(&self) -> &str {
        &self.host
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.render())
    }
}

/// Whether `url` is plain HTTP (only an `http://` catalogue may be).
pub fn is_plain_http(url: &str) -> bool {
    url.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("http://"))
}

/// The file name a `Content-Disposition` header carries, preferring the
/// RFC 5987 `filename*` (UTF-8 percent-encoded) over `filename`. The
/// name is a path on the server's say-so, so directory parts are cut.
pub fn content_disposition_filename(header: &str) -> Option<String> {
    // `filename*=UTF-8''…` wins over `filename=…`.
    if let Some(at) = header.to_ascii_lowercase().find("filename*=") {
        let rest = header[at + 9..].trim();
        let value = rest.split(';').next().unwrap_or(rest).trim().trim_matches('"');
        let value = value.split_once('\'').map_or(value, |(_, rest)| rest.split_once('\'').map_or(value, |(_, v)| v));
        let decoded = percent_decode_str(value).decode_utf8_lossy().into_owned();
        let name = file_name_only(&decoded);
        if !name.is_empty() {
            return Some(name);
        }
    }
    if let Some(at) = header.to_ascii_lowercase().find("filename=") {
        let rest = header[at + 9..].trim();
        let value = if let Some(rest) = rest.strip_prefix('"') {
            let mut out = String::new();
            let mut escaped = false;
            for c in rest.chars() {
                if escaped {
                    out.push(c);
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    break;
                } else {
                    out.push(c);
                }
            }
            out
        } else {
            rest.split(';').next().unwrap_or(rest).trim().to_owned()
        };
        let name = file_name_only(&value);
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

/// The last path component of a server-supplied name, with control
/// characters dropped.
fn file_name_only(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or(name);
    last.chars().filter(|c| !c.is_control()).collect()
}

/// One hop of a catalogue request: the URL and the `Authorization`
/// header to send with it (if any) go in, the answer comes out.
type SendHop<'a> = dyn FnMut(&str, Option<String>) -> Result<Answer, ClientError> + 'a;

/// A catalogue client: one [`Auth`] and a pooled [`Client`]. Requests
/// block; they belong on worker threads.
pub struct CatalogueClient {
    auth: Arc<Auth>,
    client: Client,
}

impl CatalogueClient {
    /// A fetch client for the catalogue at `address` (its root URL).
    /// Plain HTTP is allowed only when the address is `http://`.
    pub fn new(address: &str, auth: Arc<Auth>) -> Self {
        let https_only = !is_plain_http(address);
        Self { auth, client: Client::new(Duration::from_secs(8), Duration::from_secs(20), https_only) }
    }

    /// A download client (no total limit, an idle limit instead).
    pub fn for_downloads(address: &str, auth: Arc<Auth>) -> Self {
        let https_only = !is_plain_http(address);
        Self { auth, client: Client::for_downloads(Duration::from_secs(8), Duration::from_secs(30), https_only) }
    }

    /// Test-only: installs the net client's before-write hook (run
    /// between a chunk check and its write in chunked saves).
    #[cfg(test)]
    pub(crate) fn set_before_write(&self, hook: std::sync::Arc<dyn Fn() + Send + Sync>) {
        self.client.set_before_write(hook);
    }

    /// GETs `url` (a feed, a description or a cover), following redirects
    /// one hop at a time and answering challenges. Bodies longer than
    /// `limit` are refused. The answer's `final_url` is the last URL.
    pub fn get(&self, url: &str, limit: u64) -> Result<Answer, ClientError> {
        within(self.fetch(url, &[], limit)?, limit)
    }

    /// GETs a feed `url`, asking for OPDS 2 first (see
    /// [`super::json::ACCEPT`]): a catalogue that serves both answers
    /// JSON, and the parser is then chosen by its `Content-Type`.
    ///
    /// A web page over `limit` comes back cut instead of refused as too
    /// large: the parser calls it no catalogue, which is what is wrong.
    /// (Calibre's own page, at its address without `/opds`, is over 4 MB.)
    pub fn get_feed(&self, url: &str, limit: u64) -> Result<Answer, ClientError> {
        let answer = self.fetch(url, &[("Accept", super::json::ACCEPT)], limit)?;
        if super::atom::opens_html_document(&answer.body) { Ok(answer) } else { within(answer, limit) }
    }

    /// The answer, its body cut just past `limit` when longer.
    fn fetch(&self, url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Answer, ClientError> {
        let extra: Vec<(String, String)> = headers.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect();
        self.run(url, &mut |current, auth| {
            let mut request_headers = extra.clone();
            if let Some(header) = auth {
                request_headers.retain(|(n, _)| !n.eq_ignore_ascii_case("authorization"));
                request_headers.push(("Authorization".into(), header));
            }
            let borrowed: Vec<(&str, &str)> = request_headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
            self.client.get_no_redirect(current, &borrowed, limit).map_err(ClientError::from)
        })
    }

    /// One request, following redirects one hop at a time and answering
    /// challenges. `run` itself builds the `Authorization` header for each
    /// hop's exact target — from the remembered scheme, or from a scheme
    /// this request just answered — so Digest's `uri=` and nonce count are
    /// regenerated per hop and both `get` and `save` share the accounting.
    /// `send` performs a single hop.
    ///
    /// A `401` is answered only on the catalogue's origin: off-origin it is
    /// a login error at once, with no retry and no change to the remembered
    /// login. On the origin it is answered once; a second non-`stale` `401`
    /// (even under a changed nonce) stops as a login error, while
    /// `stale=true` answers are bounded by [`MAX_STALE_ANSWERS`]. Redirects
    /// are followed only as far as the full origin allows credentials to
    /// follow, and never from `https` down to `http`.
    fn run(&self, url: &str, send: &mut SendHop) -> Result<Answer, ClientError> {
        let mut current = url.to_owned();
        let mut pending: Option<Scheme> = None;
        let mut sent = false;
        let mut stale_answers = 0usize;
        let mut redirects = 0usize;
        loop {
            // The plan, not a cached header: rebuild for this hop's target.
            let scheme = if self.auth.allows(&current) { pending.clone().or_else(|| self.auth.scheme()) } else { None };
            let header = scheme.as_ref().map(|s| self.auth.answer(s, &current));
            let on_origin = self.auth.allows(&current);
            let answer = send(&current, header)?;
            if answer.status == 401 {
                // Off-origin or credential-less: never answer it, never let
                // it rewrite the remembered login.
                let challenge = answer.www_authenticate.as_deref().unwrap_or_default();
                if !on_origin || !self.auth.has_credentials() {
                    return Err(ClientError::Login);
                }
                let parsed = Challenge::parse(challenge).ok_or(ClientError::Login)?;
                if sent && !parsed.stale {
                    // Already answered on this request and refused again:
                    // the password is wrong, whatever nonce this names.
                    return Err(ClientError::Login);
                }
                if parsed.stale {
                    stale_answers += 1;
                    if stale_answers > MAX_STALE_ANSWERS {
                        return Err(ClientError::Login);
                    }
                }
                let next = match parsed.scheme {
                    ChallengeScheme::Basic => Scheme::Basic,
                    ChallengeScheme::Digest(d) => Scheme::Digest(Box::new(DigestState::new(d))),
                };
                // Answer from the merged state `remember` stored: under a
                // simultaneous repeated 401 for the same nonce, this
                // request's own fresh box would draw nc=1 a second time.
                pending = Some(self.auth.remember(next));
                sent = true;
                continue;
            }
            if answer.status == 200 {
                return Ok(answer);
            }
            if is_redirect(answer.status) {
                let Some(location) = &answer.location else { return Err(status_error(answer.status)) };
                if redirects >= MAX_REDIRECTS {
                    return Err(ClientError::Fetch(FetchError::Other("too many redirects".into())));
                }
                redirects += 1;
                let next = resolve(&current, location)
                    .ok_or_else(|| ClientError::Fetch(FetchError::Other("bad redirect".into())))?;
                // Never downgrade, even through a chain that came back up:
                // an https catalogue (or an https hop) never falls to http.
                if is_https(&current) && !is_https(&next) {
                    return Err(ClientError::Fetch(FetchError::Insecure(next)));
                }
                current = next;
                continue;
            }
            return Err(status_error(answer.status));
        }
    }
}

/// Whether `status` is a redirect a GET follows.
fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// The error a status becomes.
fn status_error(status: u16) -> ClientError {
    match status {
        401 => ClientError::Login,
        403 => ClientError::Forbidden,
        404 => ClientError::NotFound,
        code => ClientError::Status(code),
    }
}

/// Whether `url` is an `https://` address (for the no-downgrade rule).
fn is_https(url: &str) -> bool {
    url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"))
}

/// Saves `url` (a book file) to `path`, following redirects one hop at a
/// time and answering challenges, up to `cap` bytes. `progress` hears the
/// byte count and returns false to stop. On a `401` the challenge is
/// answered once; a second one is a login error. The returned `Answer`
/// carries the headers (and the final URL) of the saved body.
pub fn save_url(
    client: &CatalogueClient,
    url: &str,
    path: &Path,
    cap: u64,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<Answer, ClientError> {
    // The chunked save, with a chunk check that always agrees.
    save_url_chunked(client, url, path, cap, &mut |_, _| true, progress)
}

/// Like [`save_url`], but `chunk` is asked about each chunk (its bytes and
/// the running total including it) before it is written; returning false
/// stops with [`SaveError::Stalled`], the chunk unwritten. Whatever
/// `chunk` holds for the chunk is released by dropping it, and
/// `progress` then hears each written total, as in `save_url`.
pub fn save_url_chunked(
    client: &CatalogueClient,
    url: &str,
    path: &Path,
    cap: u64,
    chunk: &mut dyn FnMut(&[u8], u64) -> bool,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<Answer, ClientError> {
    client.run(url, &mut |current, auth| {
        let mut headers: Vec<(String, String)> = Vec::new();
        if let Some(header) = auth {
            headers.push(("Authorization".into(), header));
        }
        let borrowed: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        match client.client.save_chunked(current, &borrowed, path, cap, chunk, progress) {
            Ok(answer) => Ok(answer),
            Err(SaveError::Cancelled) => Err(ClientError::Save(SaveError::Cancelled)),
            Err(e) => Err(ClientError::Save(e)),
        }
    })
}

/// Refuses an answer whose body `fetch` cut past `limit`.
fn within(answer: Answer, limit: u64) -> Result<Answer, ClientError> {
    if answer.body.len() as u64 > limit { Err(FetchError::TooLarge(limit).into()) } else { Ok(answer) }
}

/// The host a log line may name for `url` (never its path or query).
pub fn log_host(url: &str) -> String {
    Origin::parse(url).map_or_else(|| "unknown host".into(), |o| o.host_only().to_owned())
}

#[cfg(test)]
mod tests;
