//! HTTPS with `ureq` and `rustls`, trusting the certificate list built into
//! Verso (`webpki-roots`) rather than the firmware's. Updates, online
//! lookup, progress sync and catalogues share it. Calls block and cannot
//! be aborted, so they run on worker threads with timeouts.
use std::collections::HashMap;
use std::fmt;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{ConnectionDetails, Connector, DefaultConnector, Transport};

use crate::lock::MutexExt;

/// What requests say unless a client is told otherwise: the app and its
/// version, and nothing else.
pub fn user_agent() -> String {
    format!("Verso/{}", env!("CARGO_PKG_VERSION"))
}

/// GitHub sends release downloads through one or two redirects.
const MAX_REDIRECTS: u32 = 5;

/// One connector shared by every pooled agent, so `RustlsConnector`'s cached
/// `rustls::ClientConfig` (root certificates and TLS session cache) is built
/// once and reused across updates, downloads, sync and online lookups.
static CONNECTOR: LazyLock<Arc<DefaultConnector>> = LazyLock::new(|| Arc::new(DefaultConnector::default()));

/// One pooled `ureq::Agent` per `(https_only, user_agent)` variant. Per-request
/// timeouts are applied on each request without bypassing the agent's pool.
static AGENTS: LazyLock<Mutex<HashMap<(bool, String), ureq::Agent>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug)]
struct SharedConnector(Arc<DefaultConnector>);

impl Connector<()> for SharedConnector {
    type Out = Box<dyn Transport>;

    fn connect(&self, details: &ConnectionDetails, chained: Option<()>) -> Result<Option<Self::Out>, ureq::Error> {
        // Every `Client` uses the default `TlsConfig`, even when a request
        // overrides timeouts or `http_status_as_error`. Clearing `request_level`
        // lets `RustlsConnector` initialize and reuse its cached `ClientConfig`
        // instead of rebuilding it on every request-configured HTTPS call.
        let details = ConnectionDetails {
            uri: details.uri,
            addrs: details.addrs.clone(),
            config: details.config,
            request_level: false,
            resolver: details.resolver,
            now: details.now,
            timeout: details.timeout,
            current_time: details.current_time.clone(),
            run_connector: details.run_connector.clone(),
            register_shutdown: details.register_shutdown.clone(),
        };
        self.0.connect(&details, chained)
    }
}

/// Test-only hook run between a chunked save's chunk check and its
/// write (see [`Client::save_chunked`]).
#[cfg(test)]
pub(crate) type BeforeWrite = std::sync::Arc<dyn Fn() + Send + Sync>;

/// A configured HTTP client backed by a pooled `ureq::Agent` per
/// `(https_only, user_agent)` variant. Responses may arrive compressed (gzip),
/// except saved files.
pub struct Client {
    agent: ureq::Agent,
    connect: Duration,
    total: Option<Duration>,
    idle: Option<Duration>,
    /// Test-only: run just before each chunked save writes its chunk,
    /// between the caller's chunk check and the write, so a test can act
    /// (a competing reservation) exactly there.
    #[cfg(test)]
    before_write: std::sync::Arc<std::sync::Mutex<Option<BeforeWrite>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// The connection or the whole request took longer than allowed.
    Timeout,
    /// The name didn't resolve, or nothing answered: usually no internet.
    Unreachable(String),
    /// The secure connection failed: a bad certificate, or the device's
    /// clock is far off.
    Tls(String),
    /// The server answered with an error status.
    Status(u16),
    /// The response was larger than the caller allows.
    TooLarge(u64),
    /// A plain `http://` address where HTTPS is required (also in redirects).
    Insecure(String),
    /// Anything else: protocol errors, too many redirects, a bad address.
    Other(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::Timeout => write!(f, "timed out"),
            FetchError::Unreachable(e) => write!(f, "unreachable: {e}"),
            FetchError::Tls(e) => write!(f, "TLS: {e}"),
            FetchError::Status(code) => write!(f, "HTTP {code}"),
            FetchError::TooLarge(limit) => write!(f, "larger than {limit} bytes"),
            FetchError::Insecure(url) => write!(f, "not HTTPS: {url}"),
            FetchError::Other(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for FetchError {}

impl FetchError {
    /// What went wrong, without the host, address or certificate names
    /// that `Display` can carry: for logs that end up in shared reports.
    pub fn reason(&self) -> String {
        match self {
            FetchError::Timeout => "timed out".into(),
            FetchError::Unreachable(e) => {
                let e = e.to_lowercase();
                let reason = [
                    ("host not found", "name not found (DNS)"),
                    ("refused", "connection refused"),
                    ("reset", "connection reset"),
                    ("aborted", "connection aborted"),
                    ("network is unreachable", "no network route"),
                    ("network unreachable", "no network route"),
                    ("no route", "no route to the host"),
                    ("host unreachable", "no route to the host"),
                    ("network is down", "network down"),
                    ("connection failed", "connection failed"),
                ]
                .into_iter()
                .find(|(text, _)| e.contains(text));
                reason.map_or("unreachable", |(_, reason)| reason).into()
            }
            // rustls' certificate errors: the variant name, or for the ones
            // with context (which name the host) their message's start.
            FetchError::Tls(e) => {
                let reason = [
                    ("UnknownIssuer", "certificate from an unknown issuer (self-signed?)"),
                    ("NotValidForName", "certificate made for another name"),
                    ("not valid for name", "certificate made for another name"),
                    ("certificate expired", "certificate expired"),
                    ("Expired", "certificate expired"),
                    ("not valid yet", "certificate not valid yet (is the clock right?)"),
                    ("NotValidYet", "certificate not valid yet (is the clock right?)"),
                    ("certificate", "certificate refused"),
                ]
                .into_iter()
                .find(|(text, _)| e.contains(text));
                reason.map_or("secure connection failed", |(_, reason)| reason).into()
            }
            FetchError::Status(code) => format!("HTTP {code}"),
            FetchError::TooLarge(limit) => format!("larger than {limit} bytes"),
            FetchError::Insecure(_) => "not HTTPS: sent to a plain http:// address".into(),
            // ureq's own messages put their detail (a URL, say) after a colon.
            FetchError::Other(e) => e.split(':').next().unwrap_or_default().trim().to_owned(),
        }
    }
}

/// An answer whatever its status, for APIs whose error statuses mean
/// something to the caller (`Client::get_answer`, `Client::put_json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// `Retry-After` in seconds; an HTTP date reads as None.
    pub retry_after: Option<u64>,
    /// The `Content-Type` header, when the server sent one.
    pub content_type: Option<String>,
    /// The `Content-Disposition` header, raw (a `filename*` in it is not
    /// decoded here; see `opds::client::content_disposition_filename`).
    pub content_disposition: Option<String>,
    /// The `WWW-Authenticate` header, when the server challenged.
    pub www_authenticate: Option<String>,
    /// The `Location` header. Set only on answers that did not follow
    /// redirects (see `Client::get_no_redirect`).
    pub location: Option<String>,
    /// The final URL after redirects, as the server saw it last.
    pub final_url: String,
    pub body: Vec<u8>,
}

/// Why saving a download to a file stopped.
#[derive(Debug)]
pub enum SaveError {
    Fetch(FetchError),
    /// Writing the file failed.
    Io(std::io::Error),
    Cancelled,
    /// The caller's chunk check refused a chunk before it was written
    /// (no room beside the reserve, in `opds::downloads`).
    Stalled,
}

impl Client {
    /// `connect` limits each connection attempt (including DNS); `total` the
    /// whole request, body included. With `https_only`, plain `http://`
    /// addresses and redirects to them are refused.
    pub fn new(connect: Duration, total: Duration, https_only: bool) -> Self {
        Self::build(connect, Some(total), None, https_only, &user_agent())
    }

    /// Like `new`, for a server that wants to know more than [`user_agent`].
    pub fn named(user_agent: &str, connect: Duration, total: Duration, https_only: bool) -> Self {
        Self::build(connect, Some(total), None, https_only, user_agent)
    }

    /// A client for archives: no limit on a whole transfer, which depends on
    /// the network, but every read must arrive within `idle`.
    pub fn for_downloads(connect: Duration, idle: Duration, https_only: bool) -> Self {
        Self::build(connect, None, Some(idle), https_only, &user_agent())
    }

    fn build(
        connect: Duration,
        total: Option<Duration>,
        idle: Option<Duration>,
        https_only: bool,
        user_agent: &str,
    ) -> Self {
        let mut agents = AGENTS.lock_unpoisoned();
        let agent = agents
            .entry((https_only, user_agent.to_owned()))
            .or_insert_with(|| {
                let config = ureq::Agent::config_builder()
                    .max_redirects(MAX_REDIRECTS)
                    .https_only(https_only)
                    .user_agent(user_agent)
                    .build();
                ureq::Agent::with_parts(config, SharedConnector(CONNECTOR.clone()), DefaultResolver::default())
            })
            .clone();
        Self {
            agent,
            connect,
            total,
            idle,
            #[cfg(test)]
            before_write: std::sync::Arc::new(std::sync::Mutex::new(None)),
        }
    }

    /// Test-only: installs the hook [`Client::save_chunked`] runs before
    /// writing each chunk, between the caller's chunk check and the
    /// write. Calling it again replaces the hook.
    #[cfg(test)]
    pub(crate) fn set_before_write(&self, hook: std::sync::Arc<dyn Fn() + Send + Sync>) {
        *self.before_write.lock_unpoisoned() = Some(hook);
    }

    #[cfg(test)]
    fn run_before_write(&self) {
        let hook = self.before_write.lock_unpoisoned().clone();
        if let Some(hook) = hook {
            hook();
        }
    }

    fn configure<B>(&self, request: ureq::RequestBuilder<B>, status_as_error: bool) -> ureq::RequestBuilder<B> {
        request
            .config()
            .timeout_connect(Some(self.connect))
            .timeout_global(self.total)
            .timeout_per_read(self.idle)
            .http_status_as_error(status_as_error)
            .build()
    }

    /// Downloads `url` into the file at `path`, which should end up `size`
    /// bytes long. What the file already holds is kept and only the rest is
    /// asked for (an HTTP range); a server that ignores ranges sends it all
    /// again. `progress` hears the file's length after every chunk and
    /// returns false to stop. The file is synced when complete; after a
    /// failure it keeps what arrived, for the next try.
    pub fn save(
        &self,
        url: &str,
        path: &Path,
        size: u64,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), SaveError> {
        let mut have = std::fs::metadata(path).map_or(0, |m| m.len());
        if have > size {
            have = 0;
        }
        if have == size && size > 0 {
            return Ok(());
        }
        // Sizes and ranges are the file's own, never a compressed copy's.
        let response = call_get_with_retry(|| {
            let mut request = self.configure(self.agent.get(url), true).header("Accept-Encoding", "identity");
            if have > 0 {
                request = request.header("Range", format!("bytes={have}-"));
            }
            request.call()
        });
        let mut response = match response {
            // The part we have is no longer valid (the file changed): start over.
            Err(ureq::Error::StatusCode(416)) if have > 0 => {
                std::fs::remove_file(path).map_err(SaveError::Io)?;
                return self.save(url, path, size, progress);
            }
            other => other.map_err(|e| SaveError::Fetch(classify(e, size)))?,
        };
        let start = match response.status().as_u16() {
            206 => {
                let range = response.headers().get("content-range").and_then(|v| v.to_str().ok()).unwrap_or("");
                if !range.starts_with(&format!("bytes {have}-")) {
                    // Not the part asked for: forget the old part.
                    let _ = std::fs::remove_file(path);
                    return Err(SaveError::Fetch(FetchError::Other(format!("unexpected range {range:?}"))));
                }
                have
            }
            _ => 0,
        };
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(start > 0)
            .truncate(start == 0)
            .open(path)
            .map_err(SaveError::Io)?;
        let remaining = size - start;
        let mut body = response.body_mut().with_config().limit(remaining).reader();
        let mut buf = vec![0; 64 * 1024];
        let mut length = start;
        loop {
            let n = match body.read(&mut buf) {
                Ok(n) => n,
                Err(e) => return Err(SaveError::Fetch(classify(ureq::Error::from(e), remaining))),
            };
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(SaveError::Io)?;
            length += n as u64;
            if !progress(length) {
                return Err(SaveError::Cancelled);
            }
        }
        if length != size {
            return Err(SaveError::Fetch(FetchError::Other(format!(
                "the download ended after {length} of {size} bytes"
            ))));
        }
        file.sync_all().map_err(SaveError::Io)
    }

    /// Downloads `url` into memory, following redirects, refusing bodies
    /// longer than `limit` bytes (once decompressed).
    pub fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, FetchError> {
        self.get_query(url, &[], limit)
    }

    /// `get` with query parameters, which it percent-encodes.
    pub fn get_query(&self, url: &str, query: &[(&str, &str)], limit: u64) -> Result<Vec<u8>, FetchError> {
        let response =
            call_get_with_retry(|| self.configure(self.agent.get(url), true).query_pairs(query.iter().copied()).call());
        read(response, limit)
    }

    /// Posts `form` (URL-encoded) and downloads the answer like `get`. For
    /// text too long for an address.
    pub fn post_form(&self, url: &str, form: &[(&str, &str)], limit: u64) -> Result<Vec<u8>, FetchError> {
        self.post_form_headers(url, &[], form, limit)
    }

    /// Like `post_form`, with extra request headers (such as `Authorization`).
    /// With headers, redirects are not followed and a 3xx is an error, so
    /// a credential is never resent to a redirect target.
    pub fn post_form_headers(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        form: &[(&str, &str)],
        limit: u64,
    ) -> Result<Vec<u8>, FetchError> {
        let mut request = self.configure(self.agent.post(url), true);
        if !headers.is_empty() {
            request = request.config().max_redirects(0).build();
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = request.send_form(form.iter().copied());
        // ureq errors only on 4xx/5xx, so the unfollowed 3xx above would
        // otherwise come back as an empty Ok body.
        if !headers.is_empty()
            && let Ok(response) = &response
            && response.status().is_redirection()
        {
            return Err(FetchError::Status(response.status().as_u16()));
        }
        read(response, limit)
    }

    /// GETs `url` with extra request headers and returns the answer
    /// whatever its status. Redirects are not followed: a 3xx comes back as
    /// an answer, because ureq strips only `Authorization` on a redirect
    /// to another host and would send any other credential header along.
    /// Bodies longer than `limit` are refused.
    pub fn get_answer(&self, url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Answer, FetchError> {
        answer(self.call_no_redirect(url, headers), limit)
    }

    /// PUTs `json` to `url`, otherwise like `get_answer` (no redirects).
    pub fn put_json(&self, url: &str, headers: &[(&str, &str)], json: &[u8], limit: u64) -> Result<Answer, FetchError> {
        let mut request = self.configure(self.agent.put(url), false);
        request = request.config().max_redirects(0).build();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        answer(request.header("Content-Type", "application/json").send(json), limit)
    }

    /// POSTs `json` to `url`, otherwise like `get_answer` (no redirects).
    pub fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        json: &[u8],
        limit: u64,
    ) -> Result<Answer, FetchError> {
        let mut request = self.configure(self.agent.post(url), false);
        request = request.config().max_redirects(0).build();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        answer(request.header("Content-Type", "application/json").send(json), limit)
    }

    /// DELETEs `url`, otherwise like `get_answer` (no redirects).
    pub fn delete(&self, url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Answer, FetchError> {
        let mut request = self.configure(self.agent.delete(url), false);
        request = request.config().max_redirects(0).build();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        answer(request.call(), limit)
    }

    /// Like [`Client::get_answer`] (no redirects, whatever its status:
    /// callers that must hold a credential to one origin follow redirects
    /// themselves), but a body over `limit` comes back cut just past it
    /// instead of failing, so the caller can tell what was too large.
    pub fn get_no_redirect(&self, url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Answer, FetchError> {
        let mut response = self.call_no_redirect(url, headers).map_err(|e| classify(e, limit))?;
        let mut head = answer_head(&response, response.status().as_u16());
        let body = response.body_mut().with_config().limit(u64::MAX).reader();
        body.take(limit.saturating_add(1))
            .read_to_end(&mut head.body)
            .map_err(|e| classify(ureq::Error::from(e), limit))?;
        Ok(head)
    }

    fn call_no_redirect(
        &self,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        call_get_with_retry(|| {
            let mut request = self.configure(self.agent.get(url), false);
            request = request.config().max_redirects(0).build();
            for (name, value) in headers {
                request = request.header(*name, *value);
            }
            request.call()
        })
    }

    /// Saves `url` like [`Client::save`] but for a file of unknown size:
    /// the body is streamed to `path` (truncated first) up to `cap` bytes,
    /// and a non-200 answer (such as a `401`) comes back with its headers
    /// instead of the file. `progress` hears the byte count after every
    /// chunk. A body longer than `cap` stops with `TooLarge`.
    // ponytail: no Range resume — the size is unknown, and a download that
    // fails starts over, as the plan says.
    #[allow(dead_code)] // exercised by tests; production saves go through `save_chunked`
    pub fn save_capped_headers(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        path: &Path,
        cap: u64,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<Answer, SaveError> {
        // The general chunked save, with a chunk check that always agrees.
        self.save_chunked(url, headers, path, cap, &mut |_, _| true, progress)
    }

    /// Saves `url` for an unknown size (see [`Client::save_capped_headers`]), but
    /// asks about each chunk before writing it: `chunk` sees the chunk's bytes and
    /// the running total including it, and returns false to stop with
    /// [`SaveError::Stalled`] (the chunk is never written). It may hash
    /// the bytes and reserve their room there; whatever it holds for the
    /// chunk is released by dropping it, and `progress` runs after the
    /// write (so a holding caller sees the room become real storage —
    /// free space then shows the written bytes). `progress` stops with
    /// [`SaveError::Cancelled`] when it returns false.
    pub fn save_chunked(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        path: &Path,
        cap: u64,
        chunk: &mut dyn FnMut(&[u8], u64) -> bool,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<Answer, SaveError> {
        let call = || {
            let mut request = self.configure(self.agent.get(url), false).header("Accept-Encoding", "identity");
            request = request.config().max_redirects(0).build();
            for (name, value) in headers {
                request = request.header(*name, *value);
            }
            request.call()
        };
        let result = call_get_with_retry(call);
        let mut response = match result {
            Ok(r) => r,
            Err(e) => return Err(SaveError::Fetch(classify(e, cap))),
        };
        let status = response.status().as_u16();
        if status != 200 {
            // A 401 (or any other status) answers with its headers; the file
            // is left alone. The body is not read.
            return Ok(answer_head(&response, status));
        }
        // A stated length over the cap stops before the file is touched;
        // without one, the body's limit stops it mid-stream.
        if let Some(len) = header(response.headers(), "content-length").and_then(|v| v.parse::<u64>().ok())
            && len > cap
        {
            return Err(SaveError::Fetch(FetchError::TooLarge(cap)));
        }
        let mut file = OpenOptions::new().create(true).write(true).truncate(true).open(path).map_err(SaveError::Io)?;
        // The body's own limit stops an unstated (chunked) length at the cap
        // mid-stream; the bytes past it are never read, and the part file the
        // caller owns is left for its failure path to delete.
        let mut body = response.body_mut().with_config().limit(cap).reader();
        let mut buf = vec![0; 64 * 1024];
        let mut length: u64 = 0;
        loop {
            let n = match body.read(&mut buf) {
                Ok(n) => n,
                Err(e) => return Err(SaveError::Fetch(classify(ureq::Error::from(e), cap))),
            };
            if n == 0 {
                break;
            }
            let next = length + n as u64;
            if next > cap {
                return Err(SaveError::Fetch(FetchError::TooLarge(cap)));
            }
            if !chunk(&buf[..n], next) {
                return Err(SaveError::Stalled);
            }
            #[cfg(test)]
            self.run_before_write();
            file.write_all(&buf[..n]).map_err(SaveError::Io)?;
            length = next;
            if !progress(length) {
                return Err(SaveError::Cancelled);
            }
        }
        file.sync_all().map_err(SaveError::Io)?;
        let mut saved = answer_head(&response, status);
        saved.body = Vec::new();
        Ok(saved)
    }
}

/// Retries a GET once when the connection fails before any response arrives
/// (e.g. a pooled socket left stale by Wi-Fi off or a sleep).
fn call_get_with_retry(
    mut call: impl FnMut() -> Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    match call() {
        Err(e) if is_retryable_connection_error(&e) => call(),
        other => other,
    }
}

fn is_retryable_connection_error(error: &ureq::Error) -> bool {
    use ureq::Error as E;
    match error {
        E::ConnectionFailed => true,
        E::Io(e) if !wraps(e, E::Rustls) => matches!(
            e.kind(),
            ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::BrokenPipe
                | ErrorKind::UnexpectedEof
                | ErrorKind::NotConnected
        ),
        _ => false,
    }
}

fn header(headers: &ureq::http::HeaderMap, name: &str) -> Option<String> {
    headers.get(name).and_then(|v| v.to_str().ok()).map(|v| v.trim().to_owned())
}

/// The head of an `Answer` (everything but the body).
fn answer_head(response: &ureq::http::Response<ureq::Body>, status: u16) -> Answer {
    use ureq::ResponseExt;
    let headers = response.headers();
    Answer {
        status,
        retry_after: header(headers, "retry-after").and_then(|v| v.parse().ok()),
        content_type: header(headers, "content-type"),
        content_disposition: header(headers, "content-disposition"),
        www_authenticate: {
            // Several challenges may arrive as separate headers; RFC 9110
            // lets them be read as one comma-joined value.
            let values: Vec<&str> =
                headers.get_all("www-authenticate").iter().filter_map(|v| v.to_str().ok()).collect();
            (!values.is_empty()).then(|| values.join(", "))
        },
        location: header(headers, "location"),
        final_url: response.get_uri().to_string(),
        body: Vec::new(),
    }
}

fn answer(response: Result<ureq::http::Response<ureq::Body>, ureq::Error>, limit: u64) -> Result<Answer, FetchError> {
    let mut response = response.map_err(|e| classify(e, limit))?;
    let status = response.status().as_u16();
    let mut head = answer_head(&response, status);
    head.body = response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| classify(e, limit))?;
    Ok(head)
}

fn read(response: Result<ureq::http::Response<ureq::Body>, ureq::Error>, limit: u64) -> Result<Vec<u8>, FetchError> {
    let mut response = response.map_err(|e| classify(e, limit))?;
    response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| classify(e, limit))
}

/// Whether `e` carries the error `variant` holds: rustls reports a failed
/// handshake through `io::Error`. Why this shape: it names rustls' error type
/// without a dependency on rustls, whose version must stay ureq's.
fn wraps<T: std::error::Error + 'static>(e: &std::io::Error, _variant: fn(T) -> ureq::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<T>())
}

fn classify(error: ureq::Error, limit: u64) -> FetchError {
    use ureq::Error as E;
    match error {
        E::Io(e) if wraps(&e, E::Rustls) => FetchError::Tls(e.to_string()),
        E::Timeout(_) => FetchError::Timeout,
        E::StatusCode(code) => FetchError::Status(code),
        E::BodyExceedsLimit(_) => FetchError::TooLarge(limit),
        E::HostNotFound | E::ConnectionFailed => FetchError::Unreachable(error.to_string()),
        E::Io(e) => match e.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => FetchError::Timeout,
            ErrorKind::ConnectionRefused
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::NotConnected
            | ErrorKind::HostUnreachable
            | ErrorKind::NetworkUnreachable
            | ErrorKind::NetworkDown
            | ErrorKind::AddrNotAvailable => FetchError::Unreachable(e.to_string()),
            _ => FetchError::Other(e.to_string()),
        },
        E::Rustls(e) => FetchError::Tls(e.to_string()),
        E::Tls(e) => FetchError::Tls(e.to_string()),
        E::RequireHttpsOnly(url) => FetchError::Insecure(url),
        other => FetchError::Other(other.to_string()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    /// What the test server does with a request for a path.
    #[derive(Clone)]
    pub(crate) enum Reply {
        Ok(Vec<u8>),
        /// Like `Ok`, compressed.
        Gzip(Vec<u8>),
        Status(u16),
        Redirect(String),
        /// Sends headers promising `len` bytes, then stalls.
        Stall(usize),
        /// Never answers.
        Silent,
        /// Like `Ok`, and answers `Range: bytes=N-` with 206.
        Ranged(Vec<u8>),
        /// Promises the whole body, sends the first `n` bytes (of the part
        /// asked for, honouring ranges) and closes the connection.
        Cut(Vec<u8>, usize),
        /// A status with extra header lines (each ending in `\r\n`) and a body.
        Answer(u16, String, Vec<u8>),
        /// Like `Ok`, but chunked: no `Content-Length` to stop on early.
        Chunked(Vec<u8>),
        /// Sends headers and the first `to` bytes (as one chunk), then
        /// waits on the gate before sending the rest: a test can act
        /// while the body is mid-stream.
        Gated(Vec<u8>, usize, Arc<Gate>),
    }

    /// A one-shot gate for a [`Reply::Gated`]: `wait` blocks until
    /// `open` is called.
    pub(crate) struct Gate {
        open: std::sync::Mutex<bool>,
        cond: std::sync::Condvar,
    }

    impl Gate {
        pub(crate) fn new() -> Arc<Self> {
            Arc::new(Self { open: Mutex::new(false), cond: std::sync::Condvar::new() })
        }

        pub(crate) fn wait(&self) {
            let mut open = self.open.lock().unwrap();
            while !*open {
                open = self.cond.wait(open).unwrap();
            }
        }

        pub(crate) fn open(&self) {
            let mut open = self.open.lock().unwrap();
            *open = true;
            self.cond.notify_all();
        }
    }

    /// A request as the test server got it.
    #[derive(Clone, Debug, Default)]
    pub(crate) struct Request {
        pub method: String,
        /// With the query, as sent.
        pub path: String,
        pub user_agent: String,
        pub authorization: String,
        pub accept_encoding: String,
        pub content_type: String,
        /// Every header, its name in lowercase.
        pub headers: Vec<(String, String)>,
        pub body: String,
    }

    impl Request {
        /// A decoded parameter of the query or the posted form.
        pub(crate) fn param(&self, name: &str) -> Option<String> {
            let query = self.path.split_once('?').map_or("", |(_, q)| q);
            let mut pairs = query.split('&').chain(self.body.split('&')).filter_map(|p| p.split_once('='));
            pairs.find(|(n, _)| *n == name).map(|(_, value)| crate::transfer::http::decode_component(value).unwrap())
        }

        /// A header's value, by its lowercase name.
        pub(crate) fn header(&self, name: &str) -> Option<&str> {
            self.headers.iter().find(|(n, _)| n == name).map(|(_, value)| value.as_str())
        }
    }

    type Handler = dyn Fn(&Request) -> Reply + Send + Sync;

    /// A tiny HTTP/1.1 server on 127.0.0.1 for tests. It records every
    /// request.
    pub(crate) struct Server {
        pub base: String,
        pub requests: Arc<Mutex<Vec<Request>>>,
        /// Each request's path and Range header, if it had one.
        pub ranges: Arc<RangeLog>,
    }

    type RangeLog = Mutex<Vec<(String, Option<String>)>>;

    impl Server {
        pub(crate) fn start(routes: Vec<(&str, Reply)>) -> Self {
            let routes: Vec<(String, Reply)> = routes.into_iter().map(|(p, r)| (p.to_string(), r)).collect();
            Self::answering(move |request| {
                routes.iter().find(|(p, _)| *p == request.path).map_or(Reply::Status(404), |(_, r)| r.clone())
            })
        }

        /// A server that works out each reply from the request.
        pub(crate) fn answering(handler: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
            let handler: Arc<Handler> = Arc::new(handler);
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let requests = Arc::new(Mutex::new(Vec::new()));
            let ranges = Arc::new(Mutex::new(Vec::new()));
            let (log, range_log) = (requests.clone(), ranges.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { break };
                    let handler = handler.clone();
                    let (log, range_log) = (log.clone(), range_log.clone());
                    std::thread::spawn(move || serve(stream, &*handler, &log, &range_log));
                }
            });
            Self { base, requests, ranges }
        }

        pub(crate) fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }

        pub(crate) fn paths(&self) -> Vec<String> {
            self.requests.lock().unwrap().iter().map(|r| r.path.clone()).collect()
        }

        pub(crate) fn request(&self, index: usize) -> Request {
            self.requests.lock().unwrap()[index].clone()
        }
    }

    fn serve(mut stream: TcpStream, handler: &Handler, log: &Mutex<Vec<Request>>, ranges: &RangeLog) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let mut words = line.split_whitespace().map(str::to_string);
        let mut request = Request { method: words.next().unwrap_or_default(), ..Request::default() };
        request.path = words.next().unwrap_or_default();
        let mut range = None;
        let mut length = 0;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                let value = value.trim().to_string();
                request.headers.push((name.to_ascii_lowercase(), value.clone()));
                match name.to_ascii_lowercase().as_str() {
                    "user-agent" => request.user_agent = value,
                    "authorization" => request.authorization = value,
                    "accept-encoding" => request.accept_encoding = value,
                    "content-type" => request.content_type = value,
                    "content-length" => length = value.parse().unwrap(),
                    "range" => range = Some(value),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        request.body = String::from_utf8(body).unwrap();
        ranges.lock().unwrap().push((request.path.clone(), range.clone()));
        log.lock().unwrap().push(request.clone());
        // The offset a `bytes=N-` range asks for.
        let from = range.as_deref().and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok());
        let reply = handler(&request);
        let head = |status: &str, extra: &str, len: usize| {
            format!("HTTP/1.1 {status}\r\nContent-Length: {len}\r\nConnection: close\r\n{extra}\r\n")
        };
        let _ = match reply {
            Reply::Ok(body) => {
                stream.write_all(head("200 OK", "", body.len()).as_bytes()).and_then(|()| stream.write_all(&body))
            }
            Reply::Chunked(body) => stream
                .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")
                .and_then(|()| {
                    body.chunks(16 * 1024)
                        .map(|chunk| {
                            stream
                                .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                                .and_then(|()| stream.write_all(chunk))
                                .and_then(|()| stream.write_all(b"\r\n"))
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .and_then(|_| stream.write_all(b"0\r\n\r\n"))
                }),
            Reply::Gated(body, to, gate) => {
                let first = &body[..to.min(body.len())];
                let rest = &body[first.len()..];
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")
                    .and_then(|()| stream.write_all(format!("{:x}\r\n", first.len()).as_bytes()))
                    .and_then(|()| stream.write_all(first))
                    .and_then(|()| stream.write_all(b"\r\n"))
                    .map(|()| gate.wait())
                    .and_then(|()| stream.write_all(format!("{:x}\r\n", rest.len()).as_bytes()))
                    .and_then(|()| stream.write_all(rest))
                    .and_then(|()| stream.write_all(b"\r\n0\r\n\r\n"))
            }
            Reply::Gzip(body) => {
                let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(&body).unwrap();
                let body = encoder.finish().unwrap();
                let header = head("200 OK", "Content-Encoding: gzip\r\n", body.len());
                stream.write_all(header.as_bytes()).and_then(|()| stream.write_all(&body))
            }
            Reply::Status(code) => stream.write_all(head(&format!("{code} Error"), "", 0).as_bytes()),
            Reply::Answer(code, extra, body) => stream
                .write_all(head(&format!("{code} Answer"), &extra, body.len()).as_bytes())
                .and_then(|()| stream.write_all(&body)),
            Reply::Redirect(to) => stream.write_all(head("302 Found", &format!("Location: {to}\r\n"), 0).as_bytes()),
            Reply::Stall(len) => {
                let _ = stream.write_all(head("200 OK", "", len).as_bytes()).and_then(|()| stream.write_all(b"x"));
                std::thread::sleep(Duration::from_secs(5));
                Ok(())
            }
            Reply::Silent => {
                std::thread::sleep(Duration::from_secs(5));
                Ok(())
            }
            Reply::Ranged(body) | Reply::Cut(body, _) if from.is_some_and(|n| n >= body.len()) => {
                let extra = format!("Content-Range: bytes */{}\r\n", body.len());
                stream.write_all(head("416 Range Not Satisfiable", &extra, 0).as_bytes())
            }
            Reply::Ranged(ref body) | Reply::Cut(ref body, _) => {
                let start = from.unwrap_or(0);
                let part = &body[start..];
                let send = match reply {
                    Reply::Cut(_, n) => &part[..n.min(part.len())],
                    _ => part,
                };
                let header = match from {
                    Some(n) => {
                        let extra = format!("Content-Range: bytes {n}-{}/{}\r\n", body.len() - 1, body.len());
                        head("206 Partial Content", &extra, part.len())
                    }
                    None => head("200 OK", "", part.len()),
                };
                stream.write_all(header.as_bytes()).and_then(|()| stream.write_all(send))
            }
        };
    }

    fn client(total_ms: u64) -> Client {
        Client::new(Duration::from_millis(500), Duration::from_millis(total_ms), false)
    }

    #[test]
    fn downloads_with_the_user_agent_and_follows_redirects() {
        let server = Server::start(vec![
            ("/latest.json", Reply::Redirect("/download/latest.json".into())),
            ("/download/latest.json", Reply::Ok(b"{}".to_vec())),
        ]);
        assert_eq!(client(2000).get(&server.url("/latest.json"), 100).unwrap(), b"{}");
        assert_eq!(server.paths(), ["/latest.json", "/download/latest.json"]);
        let agents: Vec<String> = server.requests.lock().unwrap().iter().map(|r| r.user_agent.clone()).collect();
        assert!(agents.iter().all(|a| *a == format!("Verso/{}", env!("CARGO_PKG_VERSION"))), "{agents:?}");
    }

    #[test]
    fn sends_queries_and_forms_under_a_chosen_name() {
        let server = Server::answering(|_| Reply::Ok(b"ok".to_vec()));
        let client = Client::named("Verso/1 (contact)", Duration::from_secs(1), Duration::from_secs(2), false);
        let text = "naïve & “Köln” 100%+1=2";
        client.get_query(&server.url("/api?a=1"), &[("q", text)], 100).unwrap();
        client.post_form(&server.url("/form"), &[("x", "1"), ("q", text)], 100).unwrap();
        let (get, post) = (server.request(0), server.request(1));
        assert_eq!((get.method.as_str(), get.param("a"), get.param("q")), ("GET", Some("1".into()), Some(text.into())));
        assert_eq!((post.method.as_str(), post.path.as_str()), ("POST", "/form"), "nothing in the address");
        assert_eq!(post.content_type, "application/x-www-form-urlencoded");
        assert_eq!((post.param("x"), post.param("q")), (Some("1".into()), Some(text.into())));
        assert_eq!([get.user_agent, post.user_agent], ["Verso/1 (contact)", "Verso/1 (contact)"]);
    }

    #[test]
    fn decompresses_within_the_limit() {
        let server = Server::start(vec![("/a", Reply::Gzip(vec![b'x'; 10_000]))]);
        assert_eq!(client(2000).get(&server.url("/a"), 10_000).unwrap(), vec![b'x'; 10_000]);
        assert!(server.request(0).accept_encoding.contains("gzip"));
        // The limit counts what comes out, however small the transfer.
        assert_eq!(client(2000).get(&server.url("/a"), 9_999), Err(FetchError::TooLarge(9_999)));
    }

    #[test]
    fn refuses_large_bodies_and_error_statuses() {
        let server = Server::start(vec![("/big", Reply::Ok(vec![b'x'; 101])), ("/gone", Reply::Status(503))]);
        assert_eq!(client(2000).get(&server.url("/big"), 100), Err(FetchError::TooLarge(100)));
        assert_eq!(client(2000).get(&server.url("/big"), 101).unwrap().len(), 101);
        assert_eq!(client(2000).get(&server.url("/gone"), 100), Err(FetchError::Status(503)));
        assert_eq!(client(2000).get(&server.url("/missing"), 100), Err(FetchError::Status(404)));
    }

    #[test]
    fn redirect_loops_end() {
        let server = Server::start(vec![("/a", Reply::Redirect("/b".into())), ("/b", Reply::Redirect("/a".into()))]);
        assert!(matches!(client(2000).get(&server.url("/a"), 100), Err(FetchError::Other(_))));
        assert_eq!(server.paths().len(), MAX_REDIRECTS as usize + 1);
    }

    #[test]
    fn json_posts_and_deletes_answer_without_following_redirects_or_exceeding_the_limit() {
        let server = Server::answering(|r| match r.method.as_str() {
            "POST" => Reply::Answer(400, "Content-Type: application/json\r\n".into(), b"{\"error\":\"x\"}".to_vec()),
            "DELETE" => Reply::Answer(204, String::new(), Vec::new()),
            _ => Reply::Status(404),
        });
        let post = client(2000)
            .post_json(&server.url("/device/token"), &[("Accept", "application/json")], br#"{"device_code":"d"}"#, 100)
            .unwrap();
        assert_eq!(
            (post.status, post.content_type.as_deref(), post.body.as_slice()),
            (400, Some("application/json"), br#"{"error":"x"}"#.as_slice())
        );
        let sent = server.request(0);
        assert_eq!((sent.method.as_str(), sent.path.as_str()), ("POST", "/device/token"));
        assert_eq!(sent.header("content-type"), Some("application/json"));
        assert_eq!(sent.header("accept"), Some("application/json"));
        assert_eq!(sent.body, r#"{"device_code":"d"}"#);
        let deleted = client(2000).delete(&server.url("/keys/k"), &[], 100).unwrap();
        assert_eq!((deleted.status, deleted.body.len()), (204, 0));
        let sent = server.request(1);
        assert_eq!((sent.method.as_str(), sent.path.as_str()), ("DELETE", "/keys/k"));

        let redirects = Server::start(vec![
            ("/post", Reply::Answer(307, "Location: /elsewhere\r\n".into(), Vec::new())),
            ("/delete", Reply::Answer(302, "Location: /elsewhere\r\n".into(), Vec::new())),
            ("/elsewhere", Reply::Ok(b"ok".to_vec())),
        ]);
        assert_eq!(client(2000).post_json(&redirects.url("/post"), &[], b"{}", 100).unwrap().status, 307);
        assert_eq!(client(2000).delete(&redirects.url("/delete"), &[], 100).unwrap().status, 302);
        assert_eq!(redirects.paths(), ["/post", "/delete"], "redirects aren't followed");

        let big = Server::start(vec![("/big", Reply::Ok(vec![b'x'; 101]))]);
        assert_eq!(client(2000).post_json(&big.url("/big"), &[], b"{}", 100), Err(FetchError::TooLarge(100)));
        assert_eq!(client(2000).delete(&big.url("/big"), &[], 100), Err(FetchError::TooLarge(100)));
    }

    #[test]
    fn a_credentialed_post_is_not_redirected_and_a_3xx_is_an_error() {
        let server = Server::start(vec![
            ("/form", Reply::Answer(307, "Location: /elsewhere\r\n".into(), Vec::new())),
            ("/plain", Reply::Redirect("/elsewhere".into())),
            ("/elsewhere", Reply::Ok(b"ok".to_vec())),
        ]);
        let result = client(2000).post_form_headers(
            &server.url("/form"),
            &[("Authorization", "DeepL-Auth-Key secret")],
            &[("text", "hi")],
            100,
        );
        assert_eq!(result, Err(FetchError::Status(307)));
        assert_eq!(server.paths(), ["/form"]);
        assert_eq!(server.request(0).authorization, "DeepL-Auth-Key secret");
        // Without headers a redirect is still followed, as before.
        assert_eq!(client(2000).post_form(&server.url("/plain"), &[("text", "hi")], 100).unwrap(), b"ok");
        assert_eq!(server.paths(), ["/form", "/plain", "/elsewhere"]);
    }

    #[test]
    fn times_out_on_silent_or_stalled_servers() {
        let server = Server::start(vec![("/silent", Reply::Silent), ("/stall", Reply::Stall(1000))]);
        for path in ["/silent", "/stall"] {
            let started = Instant::now();
            assert_eq!(client(300).get(&server.url(path), 10_000), Err(FetchError::Timeout), "{path}");
            assert!(started.elapsed() < Duration::from_secs(2), "{path}: {:?}", started.elapsed());
        }
    }

    /// A port that refuses connections: a socket is bound to it but never
    /// listens. A released port could go to another test's server meanwhile.
    fn refusing_port() -> (std::os::fd::OwnedFd, u16) {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        let error = std::io::Error::last_os_error;
        // SAFETY: socket calls on a descriptor this function opens and owns.
        unsafe {
            let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0);
            assert!(fd >= 0, "socket: {}", error());
            let fd = OwnedFd::from_raw_fd(fd);
            let mut addr: libc::sockaddr_in = std::mem::zeroed();
            addr.sin_family = libc::AF_INET as libc::sa_family_t;
            addr.sin_addr.s_addr = u32::from(std::net::Ipv4Addr::LOCALHOST).to_be();
            let mut len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
            let ptr = &mut addr as *mut libc::sockaddr_in as *mut libc::sockaddr;
            assert_eq!(libc::bind(fd.as_raw_fd(), ptr, len), 0, "bind: {}", error());
            assert_eq!(libc::getsockname(fd.as_raw_fd(), ptr, &mut len), 0, "getsockname: {}", error());
            (fd, u16::from_be(addr.sin_port))
        }
    }

    #[test]
    fn nothing_listening_is_unreachable() {
        let (_reserved, port) = refusing_port();
        let result = client(1000).get(&format!("http://127.0.0.1:{port}/latest.json"), 100);
        assert!(matches!(result, Err(FetchError::Unreachable(_))), "{result:?}");
    }

    #[test]
    fn a_failed_handshake_is_a_tls_error() {
        // Answers the handshake with something that isn't TLS.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/latest.json", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        let result = client(2000).get(&url, 100);
        assert!(matches!(result, Err(FetchError::Tls(_))), "{result:?}");
    }

    /// `reason` says why without the host: the sync log keeps it.
    #[test]
    fn reasons_leave_out_the_host() {
        for (error, want) in [
            (FetchError::Unreachable("host not found".into()), "name not found (DNS)"),
            (FetchError::Unreachable("Connection refused (os error 111)".into()), "connection refused"),
            (FetchError::Unreachable("Network is unreachable (os error 101)".into()), "no network route"),
            (FetchError::Tls("io: invalid peer certificate: UnknownIssuer".into()), "certificate from an unknown issuer (self-signed?)"),
            (
                FetchError::Tls(r#"invalid peer certificate: certificate not valid for name "nas.example"; certificate is only valid for other.example"#.into()),
                "certificate made for another name",
            ),
            (FetchError::Tls("invalid peer certificate: certificate expired: verification time 2".into()), "certificate expired"),
            (FetchError::Tls("received corrupt message of type InvalidContentType".into()), "secure connection failed"),
            (FetchError::Insecure("http://nas.example/users/auth".into()), "not HTTPS: sent to a plain http:// address"),
            (FetchError::Other("bad uri: https//nas.example".into()), "bad uri"),
            (FetchError::Timeout, "timed out"),
        ] {
            assert_eq!(error.reason(), want, "{error:?}");
        }
    }

    fn downloader() -> Client {
        Client::for_downloads(Duration::from_millis(500), Duration::from_millis(500), false)
    }

    fn body() -> Vec<u8> {
        (0..200_000u32).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn saves_and_resumes_with_a_range() {
        let data = body();
        let server = Server::start(vec![
            ("/cut", Reply::Cut(data.clone(), 70_000)),
            ("/a.tar.gz", Reply::Redirect("/download/a.tar.gz".into())),
            ("/download/a.tar.gz", Reply::Ranged(data.clone())),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.part");
        let size = data.len() as u64;
        // The connection drops: what arrived is kept.
        let result = downloader().save(&server.url("/cut"), &path, size, &mut |_| true);
        assert!(matches!(result, Err(SaveError::Fetch(_))), "{result:?}");
        assert_eq!(std::fs::read(&path).unwrap(), data[..70_000]);
        // The next try asks only for the rest, through a redirect.
        let mut seen = Vec::new();
        downloader()
            .save(&server.url("/a.tar.gz"), &path, size, &mut |n| {
                seen.push(n);
                true
            })
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        assert!(seen.first().is_some_and(|n| *n > 70_000) && seen.last() == Some(&size), "{seen:?}");
        let ranges = server.ranges.lock().unwrap().clone();
        assert_eq!(
            ranges[1..],
            [
                ("/a.tar.gz".to_string(), Some("bytes=70000-".to_string())),
                ("/download/a.tar.gz".to_string(), Some("bytes=70000-".to_string())),
            ]
        );
        assert_eq!(server.request(0).accept_encoding, "identity", "ranges count the file's own bytes");
        // Already complete: no request at all.
        downloader().save(&server.url("/a.tar.gz"), &path, size, &mut |_| true).unwrap();
        assert_eq!(server.paths().len(), 3);
    }

    #[test]
    fn servers_without_ranges_send_it_all_again() {
        let data = body();
        let server = Server::start(vec![("/a", Reply::Ok(data.clone()))]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.part");
        std::fs::write(&path, &data[..1000]).unwrap();
        downloader().save(&server.url("/a"), &path, data.len() as u64, &mut |_| true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
    }

    #[test]
    fn an_oversized_part_starts_over() {
        let data = body();
        let server = Server::start(vec![("/a", Reply::Ranged(data.clone()))]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.part");
        std::fs::write(&path, vec![0; data.len() + 5]).unwrap();
        downloader().save(&server.url("/a"), &path, data.len() as u64, &mut |_| true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        assert_eq!(server.ranges.lock().unwrap()[0].1, None, "no range asked for");
    }

    #[test]
    fn range_not_satisfiable_restarts() {
        let data = body();
        // The server's file is shorter than our part claims to continue.
        let server = Server::start(vec![("/a", Reply::Ranged(data[..1000].to_vec()))]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.part");
        std::fs::write(&path, vec![9; 1000]).unwrap();
        // 1000 bytes kept of a 2000-byte file: asks for 1000-, gets 416, starts over.
        let result = downloader().save(&server.url("/a"), &path, 2000, &mut |_| true);
        assert!(matches!(result, Err(SaveError::Fetch(FetchError::Other(_)))), "{result:?}");
        let ranges: Vec<_> = server.ranges.lock().unwrap().iter().map(|(_, r)| r.clone()).collect();
        assert_eq!(ranges, [Some("bytes=1000-".to_string()), None]);
        assert_eq!(std::fs::read(&path).unwrap(), data[..1000], "the new start is kept");
    }

    #[test]
    fn cancels_between_chunks_and_keeps_the_part() {
        let data = body();
        let server = Server::start(vec![("/a", Reply::Ranged(data.clone()))]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.part");
        let result = downloader().save(&server.url("/a"), &path, data.len() as u64, &mut |_| false);
        assert!(matches!(result, Err(SaveError::Cancelled)), "{result:?}");
        let kept = std::fs::metadata(&path).unwrap().len();
        assert!(kept > 0 && kept < data.len() as u64, "{kept}");
    }

    #[test]
    fn a_larger_body_than_expected_is_refused() {
        let data = body();
        let server = Server::start(vec![("/a", Reply::Ok(data.clone()))]);
        let dir = tempfile::tempdir().unwrap();
        let result = downloader().save(&server.url("/a"), &dir.path().join("a"), 1000, &mut |_| true);
        assert!(matches!(result, Err(SaveError::Fetch(FetchError::TooLarge(_)))), "{result:?}");
    }

    #[test]
    fn https_only_refuses_plain_http() {
        let server = Server::start(vec![("/latest.json", Reply::Ok(b"{}".to_vec()))]);
        let strict = Client::new(Duration::from_millis(500), Duration::from_secs(1), true);
        assert!(matches!(strict.get(&server.url("/latest.json"), 100), Err(FetchError::Insecure(_))));
        assert!(server.paths().is_empty());
    }

    #[test]
    fn retries_get_once_on_connection_error_before_response_and_never_retries_post() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // Drops the first `drop_count` connections without sending any response,
        // then answers 200 OK.
        let spawn = |drop_count: usize| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let seen = Arc::new(AtomicUsize::new(0));
            let seen_bg = seen.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { break };
                    let n = seen_bg.fetch_add(1, Ordering::SeqCst);
                    // Read the request headers so the client finishes sending before EOF.
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    let mut content_len = 0usize;
                    while reader.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
                        if let Some((k, v)) = line.split_once(':')
                            && k.eq_ignore_ascii_case("content-length")
                        {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                        line.clear();
                    }
                    let mut body = vec![0; content_len];
                    let _ = reader.read_exact(&mut body);
                    if n < drop_count {
                        // Drop without sending any response (EOF before response).
                        continue;
                    }
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
                }
            });
            (base, seen)
        };

        // GET: 1 dropped connection -> retried once and succeeds.
        let (base, seen) = spawn(1);
        assert_eq!(client(2000).get(&format!("{base}/ok"), 100).unwrap(), b"ok");
        assert_eq!(seen.load(Ordering::SeqCst), 2, "GET retried once");

        // GET: 2 dropped connections -> retried only once, then returns an error.
        let (base, seen) = spawn(2);
        assert!(client(2000).get(&format!("{base}/fail"), 100).is_err());
        assert_eq!(seen.load(Ordering::SeqCst), 2, "GET retries at most once");

        // POST: 1 dropped connection -> never retried.
        let (base, seen) = spawn(1);
        assert!(client(2000).post_form(&format!("{base}/post"), &[("a", "1")], 100).is_err());
        assert_eq!(seen.load(Ordering::SeqCst), 1, "POST is not retried");
    }
}
