//! Catalogue requests and login.
//!
//! One [`Auth`] per catalogue is shared by the fetch threads and the
//! download thread: it remembers the scheme the server challenged with
//! (Basic or Digest, with its nonce) so later requests log in at once,
//! and the first request goes without credentials, as the plan says.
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
//! logging ([`ClientError::kind`]).
use super::url::resolve;
use crate::lock::MutexExt;
use crate::net::{Answer, Client, FetchError, SaveError};
use base64::Engine;
use md5::{Digest, Md5};
use percent_encoding::percent_decode_str;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How many redirects one request follows.
const MAX_REDIRECTS: usize = 5;
/// The most bytes of one answer's headers, as text (a challenge longer
/// than this is not parsed).
const MAX_CHALLENGE: usize = 8 * 1024;
/// A nonce whose count has run out is answered again from its challenge.
const NC_MAX: u64 = 1 << 24;

/// Why a catalogue request failed, in words the UI can show as-is (the
/// strings go through `en.ftl` in later phases; here they are the plan's).
#[derive(Debug)]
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
            ClientError::Save(SaveError::Io(e)) => {
                ClientError::Save(SaveError::Io(std::io::Error::new(e.kind(), e.to_string())))
            }
        }
    }
}

impl PartialEq for ClientError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ClientError::Login, ClientError::Login)
            | (ClientError::Forbidden, ClientError::Forbidden)
            | (ClientError::NotFound, ClientError::NotFound) => true,
            (ClientError::Status(a), ClientError::Status(b)) => a == b,
            (ClientError::Fetch(a), ClientError::Fetch(b)) => a == b,
            (ClientError::Save(a), ClientError::Save(b)) => format!("{a:?}") == format!("{b:?}"),
            _ => false,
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
            ClientError::Fetch(e) => write!(f, "{e}"),
            ClientError::Save(e) => match e {
                SaveError::Fetch(fe) => write!(f, "{fe}"),
                SaveError::Io(e) => write!(f, "writing the file: {e}"),
                SaveError::Cancelled => write!(f, "cancelled"),
            },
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
            ClientError::Fetch(FetchError::Unreachable(_)) => "unreachable".into(),
            ClientError::Fetch(FetchError::Tls(_)) => "TLS failed".into(),
            ClientError::Fetch(FetchError::Other(_)) => "bad response".into(),
            ClientError::Save(SaveError::Fetch(e)) => ClientError::Fetch(e.clone()).kind(),
            ClientError::Save(SaveError::Io(_)) => "disk error".into(),
            ClientError::Save(SaveError::Cancelled) => "cancelled".into(),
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
    /// Digest nonce counts are per nonce: each request takes the next
    /// number for the nonce it answers.
    counts: Mutex<std::collections::HashMap<String, u64>>,
}

impl Auth {
    /// An empty login (nothing saved): requests go out bare, as they
    /// would for a catalogue without users.
    pub fn anonymous(origin: &str) -> Arc<Self> {
        Arc::new(Self::new(origin, String::new(), String::new()))
    }

    /// A login for the catalogue at `origin` (its address or any URL on
    /// it; only the origin is kept).
    pub fn new(origin: &str, username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            origin: Origin::parse(origin).unwrap_or_default(),
            state: Mutex::new(None),
            counts: Mutex::new(Default::default()),
        }
    }

    fn has_credentials(&self) -> bool {
        !self.username.is_empty() || !self.password.is_empty()
    }

    /// Whether `url` is on this catalogue's origin.
    pub fn allows(&self, url: &str) -> bool {
        Origin::parse(url).is_some_and(|o| o == self.origin)
    }

    /// The `Authorization` header for `url`, if login is remembered and
    /// the URL is on the origin; `None` on the very first request.
    fn header_for(&self, url: &str) -> Option<String> {
        if !self.allows(url) {
            return None;
        }
        let scheme = self.state.lock_unpoisoned().clone()?;
        Some(self.answer(&scheme, url))
    }

    /// The header a `401` asks for, remembering its scheme, so later
    /// requests log in at once.
    fn answer_challenge(&self, challenge: &str, url: &str) -> Option<String> {
        let parsed = Challenge::parse(challenge)?;
        let scheme = match parsed.scheme {
            ChallengeScheme::Basic => Scheme::Basic,
            ChallengeScheme::Digest(d) => Scheme::Digest(d),
        };
        *self.state.lock_unpoisoned() = Some(scheme.clone());
        Some(self.answer(&scheme, url))
    }

    /// Whether the `401` challenged with the nonce already answered on
    /// this request (so the password itself was refused).
    fn is_retry(&self, challenge: &str, used_nonce: Option<&str>) -> bool {
        let Some(parsed) = Challenge::parse(challenge) else { return false };
        if parsed.stale {
            return false;
        }
        match (&parsed.scheme, used_nonce) {
            (ChallengeScheme::Digest(d), Some(nonce)) => d.nonce == nonce,
            (ChallengeScheme::Basic, _) => true,
            _ => false,
        }
    }

    /// The next nonce count for `nonce`, starting at 1. A count that has
    /// run out is answered again from its challenge (the caller gets a
    /// second `401` with `stale=true` and re-answers).
    fn next_nc(&self, nonce: &str) -> u64 {
        let mut counts = self.counts.lock_unpoisoned();
        let entry = counts.entry(nonce.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
        let nc = *entry;
        if nc >= NC_MAX {
            counts.remove(nonce);
        }
        nc.min(NC_MAX)
    }

    fn answer(&self, scheme: &Scheme, url: &str) -> String {
        match scheme {
            Scheme::Basic => {
                let token =
                    base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.username, self.password));
                format!("Basic {token}")
            }
            Scheme::Digest(d) => {
                let nc = self.next_nc(&d.nonce);
                let cnonce = md5_hex(&format!("{}:{nc}", d.nonce))[..16].to_owned();
                digest_header(&self.username, &self.password, d, url, nc, &cnonce)
            }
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
#[derive(Clone, Debug, PartialEq, Eq)]
enum Scheme {
    Basic,
    Digest(DigestChallenge),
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
    fn parse(value: &str) -> Option<Self> {
        if value.len() > MAX_CHALLENGE {
            return None;
        }
        // Several challenges may be comma-joined; find the first scheme
        // this client answers (Basic or Digest).
        for (at, _) in value.match_indices(|c: char| c.is_ascii_alphabetic()) {
            let rest = &value[at..];
            let scheme = rest.split([' ', '\t', ',']).next()?;
            let params = rest[scheme.len()..].trim_start();
            match scheme.to_ascii_lowercase().as_str() {
                "basic" => return Some(Self { scheme: ChallengeScheme::Basic, stale: parse_stale(params) }),
                "digest" => {
                    let digest = DigestChallenge::parse_params(params)?;
                    return Some(Self { scheme: ChallengeScheme::Digest(digest), stale: parse_stale(params) });
                }
                _ => continue,
            }
        }
        None
    }
}

fn parse_stale(params: &str) -> bool {
    // `stale=true` (quoted or bare). A nonce this old is new, not wrong.
    let lower = params.to_ascii_lowercase();
    for (at, _) in lower.match_indices("stale") {
        let after = lower[at + 5..].trim_start_matches([' ', '\t']);
        if let Some(after) = after.strip_prefix('=') {
            let after = after.trim_start_matches([' ', '\t']).trim_start_matches('"');
            if after.starts_with("true") {
                return true;
            }
        }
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

/// Builds the `Authorization: Digest …` header for `url`. Only `qop=auth`
/// (or no `qop`) is answered. `nc` is the count for this nonce and
/// `cnonce` the client nonce chosen for it.
fn digest_header(
    username: &str,
    password: &str,
    challenge: &DigestChallenge,
    url: &str,
    nc: u64,
    cnonce: &str,
) -> String {
    let uri = request_target(url);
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
        escape_quoted(&uri),
        response
    );
    header.push_str(&format!(", nonce=\"{}\"", escape_quoted(&challenge.nonce)));
    if use_qop {
        header.push_str(&format!(", nc={nc_text}, cnonce=\"{cnonce}\", qop=auth"));
    }
    if let Some(opaque) = &challenge.opaque {
        header.push_str(&format!(", opaque=\"{}\"", escape_quoted(opaque)));
    }
    header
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

    /// GETs `url` (a feed, a description or a cover), following redirects
    /// one hop at a time and answering challenges. Bodies longer than
    /// `limit` are refused. The answer's `final_url` is the last URL.
    pub fn get(&self, url: &str, limit: u64) -> Result<Answer, ClientError> {
        self.fetch(url, &[], limit)
    }

    fn fetch(&self, url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Answer, ClientError> {
        let extra: Vec<(String, String)> = headers.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect();
        self.run(url, &mut |current, auth| {
            let mut request_headers = extra.clone();
            if self.auth.allows(current)
                && let Some(header) = auth.or_else(|| self.auth.header_for(current))
            {
                request_headers.retain(|(n, _)| !n.eq_ignore_ascii_case("authorization"));
                request_headers.push(("Authorization".into(), header));
            }
            let borrowed: Vec<(&str, &str)> = request_headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
            self.client.get_no_redirect(current, &borrowed, limit).map_err(ClientError::from)
        })
    }

    /// One request, following redirects one hop at a time and answering
    /// challenges. `send` performs a single hop; a `401`'s challenge is
    /// answered once (twice only for `stale=true`, a new nonce). A second
    /// `401` without `stale` is a login error.
    fn run(&self, url: &str, send: &mut SendHop) -> Result<Answer, ClientError> {
        let mut current = url.to_owned();
        let mut auth_header: Option<String> = None;
        let mut redirects = 0usize;
        let mut answers = 0usize;
        loop {
            let answer = send(&current, auth_header.clone())?;
            if answer.status == 401 {
                let challenge = answer.www_authenticate.clone().unwrap_or_default();
                let used_nonce = auth_header.as_deref().and_then(nonce_of_header);
                let stale = Challenge::parse(&challenge).is_some_and(|c| c.stale);
                // A second refusal for the scheme/nonce already answered is
                // a wrong password. `stale=true` is a new nonce, not one.
                if auth_header.is_some() && !stale && self.auth.is_retry(&challenge, used_nonce.as_deref()) {
                    return Err(ClientError::Login);
                }
                if answers >= 3 || !self.auth.has_credentials() {
                    return Err(ClientError::Login);
                }
                let Some(reply) = self.auth.answer_challenge(&challenge, &current) else {
                    return Err(ClientError::Login);
                };
                auth_header = Some(reply);
                answers += 1;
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
                current = resolve(&current, location)
                    .ok_or_else(|| ClientError::Fetch(FetchError::Other("bad redirect".into())))?;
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

/// The nonce a Digest header answers, for `stale` handling.
fn nonce_of_header(header: &str) -> Option<String> {
    let params = parse_auth_params(header.strip_prefix("Digest").unwrap_or(header));
    params.iter().find(|(k, _)| k.eq_ignore_ascii_case("nonce")).map(|(_, v)| v.clone())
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
    client.run(url, &mut |current, auth| {
        let mut headers: Vec<(String, String)> = Vec::new();
        if client.auth.allows(current)
            && let Some(header) = auth.or_else(|| client.auth.header_for(current))
        {
            headers.push(("Authorization".into(), header));
        }
        let borrowed: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        match client.client.save_capped_headers(current, &borrowed, path, cap, progress) {
            Ok(answer) => Ok(answer),
            Err(SaveError::Cancelled) => Err(ClientError::Save(SaveError::Cancelled)),
            Err(e) => Err(ClientError::Save(e)),
        }
    })
}

/// The host a log line may name for `url` (never its path or query).
pub fn log_host(url: &str) -> String {
    Origin::parse(url).map_or_else(|| "unknown host".into(), |o| o.host_only().to_owned())
}

#[cfg(test)]
mod tests;
