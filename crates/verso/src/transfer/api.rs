//! The web app's requests: the page, sign-in and
//! status. Every request must name the Kindle in its Host header; every API
//! call needs the session cookie, and every write X-Verso-Request too.

use crate::i18n::L10n;
use crate::lock::MutexExt;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::auth::{self, Auth, Login};
use super::books::Books;
use super::catalogs::Catalogs;
use super::dictionaries::Dictionaries;
use super::files::Files;
use super::http::{Body, Method, Request, Response};
use super::progress_sync::ProgressSync;
use super::screenshots::Screenshots;
use super::server::Handler;
use super::translate::Translate;
use super::upload::{err, read_json};

/// The page as written: `{{LANG}}`, `{{DEVICE}}`, and `{{WEB_I18N}}` are
/// substituted when served.
const PAGE_SOURCE: &str = include_str!("page.html");

/// Escapes characters that could break out of an inline `<script>` block or
/// JS literal while staying valid JSON/JS.
fn escape_script_json(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// The page as served.
fn page_html(l10n: L10n) -> String {
    let device = crate::platform::device_name();
    let web_i18n = escape_script_json(&l10n.web_json(device));
    PAGE_SOURCE.replace("{{LANG}}", l10n.code()).replace("{{DEVICE}}", device).replace("{{WEB_I18N}}", &web_i18n)
}

/// What the API needs from the rest of Verso; set up by the session.
pub struct Context {
    /// The server's port (80 on the Kindle).
    pub port: u16,
    /// The names a Host header may use (lowercase), read again when one
    /// doesn't match: the IP and name can change while the server runs.
    pub names: Box<dyn Fn() -> Vec<String> + Send + Sync>,
    /// The `/api/status` answer.
    pub status: Box<dyn Fn() -> serde_json::Value + Send + Sync>,
    /// Something the Kindle screen shows changed (a new code).
    pub changed: Box<dyn Fn() + Send + Sync>,
    /// Books & Highlights tab handlers; None only in minimal auth/routing unit tests.
    pub books: Option<Books>,
    /// Dictionaries tab handlers; None only in minimal unit tests.
    pub dictionaries: Option<Dictionaries>,
    /// Files tab handlers; None only in minimal unit tests.
    pub files: Option<Files>,
    /// Screenshots tab handlers; None only in minimal unit tests.
    pub screenshots: Option<Screenshots>,
    /// Settings tab's Translation handlers; None only in minimal unit tests.
    pub translate: Option<Translate>,
    /// Settings tab's Sync handlers; None only in minimal unit tests.
    pub progress_sync: Option<ProgressSync>,
    /// Settings tab's Catalogs handlers; None only in minimal unit tests.
    pub catalogs: Option<Catalogs>,
}

pub struct Api {
    auth: Mutex<Auth>,
    names: Mutex<Vec<String>>,
    cx: Context,
    /// The language the page is served in, read per request so a language
    /// change on the device shows on the next page load.
    l10n: Box<dyn Fn() -> L10n + Send + Sync>,
}

impl Api {
    pub fn new(auth: Auth, cx: Context) -> Self {
        let names = (cx.names)();
        Self { auth: Mutex::new(auth), names: Mutex::new(names), cx, l10n: Box::new(L10n::default) }
    }

    pub fn with_l10n(mut self, l10n: impl Fn() -> L10n + Send + Sync + 'static) -> Self {
        self.l10n = Box::new(l10n);
        self
    }

    fn auth(&self) -> MutexGuard<'_, Auth> {
        self.auth.lock_unpoisoned()
    }

    /// The code the Kindle shows (`None` when none is required), and how
    /// often it has changed.
    pub fn code(&self) -> (Option<String>, u64) {
        let auth = self.auth();
        ((!auth.is_open()).then(|| auth.code().to_owned()), auth.revision())
    }

    /// Sign-in is locked after too many wrong codes.
    pub fn locked(&self) -> bool {
        self.auth().locked()
    }

    /// Removes any uncommitted loose-file dictionary staging batches.
    pub fn cleanup_batches(&self) {
        if let Some(dicts) = &self.cx.dictionaries {
            dicts.cleanup_batches();
        }
    }

    fn host_ok(&self, request: &Request) -> bool {
        let Some(host) = request.header("host") else { return false };
        let mut names = self.names.lock_unpoisoned();
        if auth::host_allowed(host, &names, self.cx.port) {
            return true;
        }
        *names = (self.cx.names)();
        auth::host_allowed(host, &names, self.cx.port)
    }

    fn route(&self, request: &Request, body: &mut Body<'_>) -> Response {
        let method = request.method;
        let path = request.path.as_str();
        if !self.host_ok(request) {
            let why = format!("This address doesn't name this {}.", crate::platform::device_name());
            return if path.starts_with("/api/") { err(403, &why) } else { Response::text(403, &why) };
        }
        if !path.starts_with("/api/") {
            return match (method, path) {
                (Method::Get, "/") => page((self.l10n)()),
                _ => Response::text(404, "Not found."),
            };
        }
        // Another site's page can't add this header without a CORS
        // preflight, which this server never grants.
        if method.writes() && request.header("x-verso-request") != Some("1") {
            return err(403, "Missing X-Verso-Request.");
        }
        if (method, path) == (Method::Post, "/api/login") {
            return self.login(request, body);
        }
        if !self.auth().signed_in(request.cookie(auth::COOKIE)) {
            return Response::json(401, &json!({ "error": "signin" }));
        }
        match (method, path) {
            (Method::Get, "/api/status") => Response::json(200, &(self.cx.status)()),
            (Method::Get, "/api/books") => self.books().map_or_else(not_found, |b| b.list(request)),
            (Method::Get, "/api/books/check") => self.books().map_or_else(not_found, |b| b.check_upload(request)),
            (Method::Put, "/api/books") => self.books().map_or_else(not_found, |b| b.upload(request, body)),
            (Method::Post, "/api/books/mkdir") => self.books().map_or_else(not_found, |b| b.mkdir(body)),
            (Method::Get, p) if book_id_segment(p).is_some() => {
                let id = book_id_segment(p).unwrap();
                self.books().map_or_else(not_found, |b| b.download(id))
            }
            (Method::Delete, p) if book_id_segment(p).is_some() => {
                let id = book_id_segment(p).unwrap();
                self.books().map_or_else(not_found, |b| b.delete(id))
            }
            (Method::Get, "/api/highlights") => self.books().map_or_else(not_found, |b| b.highlights_all(&body.stop())),
            (Method::Get, "/api/highlights.zip") => {
                self.books().map_or_else(not_found, |b| b.highlights_zip(&body.stop()))
            }
            (Method::Get, p) if highlight_id_segment(p).is_some() => {
                let id = highlight_id_segment(p).unwrap();
                self.books().map_or_else(not_found, |b| b.highlights(id))
            }
            (Method::Get, p) if highlight_preview_segment(p).is_some() => {
                let id = highlight_preview_segment(p).unwrap();
                self.books().map_or_else(not_found, |b| b.highlights_preview(id))
            }
            (Method::Get, "/api/dictionaries") => self.dictionaries().map_or_else(not_found, |d| d.list()),
            (Method::Get, "/api/dictionaries/check") => {
                self.dictionaries().map_or_else(not_found, |d| d.check_upload(request))
            }
            (Method::Put, "/api/dictionaries") => {
                self.dictionaries().map_or_else(not_found, |d| d.upload_archive(request, body))
            }
            (Method::Delete, "/api/dictionaries") => self.dictionaries().map_or_else(not_found, |d| d.delete(request)),
            (Method::Post, "/api/dictionaries/batch") => {
                self.dictionaries().map_or_else(not_found, |d| d.create_batch())
            }
            (Method::Put, p) if batch_id_segment(p).is_some() => {
                let id = batch_id_segment(p).unwrap();
                self.dictionaries().map_or_else(not_found, |d| d.upload_batch_file(id, request, body))
            }
            (Method::Delete, p) if batch_id_segment(p).is_some() => {
                let id = batch_id_segment(p).unwrap();
                self.dictionaries().map_or_else(not_found, |d| d.cancel_batch(id))
            }
            (Method::Post, p) if batch_commit_segment(p).is_some() => {
                let id = batch_commit_segment(p).unwrap();
                self.dictionaries().map_or_else(not_found, |d| d.commit_batch(id, &body.stop()))
            }
            (Method::Get, "/api/files") => self.files().map_or_else(not_found, |f| f.list(request)),
            (Method::Get, "/api/files/download") => self.files().map_or_else(not_found, |f| f.download(request)),
            (Method::Get, "/api/files/info") => self.files().map_or_else(not_found, |f| f.info(request, &body.stop())),
            (Method::Get, "/api/files/check") => self.files().map_or_else(not_found, |f| f.check_upload(request)),
            (Method::Put, "/api/files") => self.files().map_or_else(not_found, |f| f.upload(request, body)),
            (Method::Delete, "/api/files") => self.files().map_or_else(not_found, |f| f.delete(request, &body.stop())),
            (Method::Post, "/api/files/mkdir") => self.files().map_or_else(not_found, |f| f.mkdir(body)),
            (Method::Post, "/api/files/rename") => self.files().map_or_else(not_found, |f| f.rename(body)),
            (Method::Post, "/api/files/move") => self.files().map_or_else(not_found, |f| f.move_to(body)),
            (Method::Get, "/api/screenshots") => self.screenshots().map_or_else(not_found, |s| s.list()),
            (Method::Get, "/api/screenshots/file") => self.screenshots().map_or_else(not_found, |s| s.file(request)),
            (Method::Delete, "/api/screenshots/file") => {
                self.screenshots().map_or_else(not_found, |s| s.delete(request))
            }
            (Method::Get, "/api/screenshots.zip") => self.screenshots().map_or_else(not_found, |s| s.zip(&body.stop())),
            (Method::Get, "/api/translate") => self.translate().map_or_else(not_found, |t| t.get()),
            (Method::Put, "/api/translate") => self.translate().map_or_else(not_found, |t| t.update(body)),
            (Method::Get, "/api/sync") => self.progress_sync().map_or_else(not_found, |s| s.get()),
            (Method::Put, "/api/sync") => self.progress_sync().map_or_else(not_found, |s| s.update(body)),
            (Method::Get, "/api/catalogs") => self.catalogs().map_or_else(not_found, |c| c.get()),
            (Method::Put, "/api/catalogs") => self.catalogs().map_or_else(not_found, |c| c.update(body)),
            (Method::Delete, "/api/catalogs") => {
                self.catalogs().map_or_else(not_found, |c| match request.param("id") {
                    Some(id) => c.delete(&id),
                    None => err(400, "Which catalogue?"),
                })
            }
            _ => not_found(),
        }
    }

    fn files(&self) -> Option<&Files> {
        self.cx.files.as_ref()
    }

    fn books(&self) -> Option<&Books> {
        self.cx.books.as_ref()
    }

    fn dictionaries(&self) -> Option<&Dictionaries> {
        self.cx.dictionaries.as_ref()
    }

    fn screenshots(&self) -> Option<&Screenshots> {
        self.cx.screenshots.as_ref()
    }

    fn translate(&self) -> Option<&Translate> {
        self.cx.translate.as_ref()
    }

    fn progress_sync(&self) -> Option<&ProgressSync> {
        self.cx.progress_sync.as_ref()
    }

    fn catalogs(&self) -> Option<&Catalogs> {
        self.cx.catalogs.as_ref()
    }

    fn login(&self, request: &Request, body: &mut Body<'_>) -> Response {
        #[derive(serde::Deserialize)]
        struct Attempt {
            code: String,
        }
        let attempt: Attempt = match read_json(body, 256, "Expected {\"code\": \"…\"}.") {
            Ok(attempt) => attempt,
            Err(response) => return response,
        };
        let result = self.auth().login(request.client, &attempt.code, Instant::now());
        match result {
            // An empty token is open mode: no cookie to set.
            Login::Ok(token) if token.is_empty() => Response::json(200, &json!({ "ok": true })),
            Login::Ok(token) => Response::json(200, &json!({ "ok": true }))
                .header("Set-Cookie", format!("{}={token}; Path=/; HttpOnly; SameSite=Strict", auth::COOKIE)),
            Login::Wrong => Response::json(401, &json!({ "error": "wrong" })),
            Login::NewCode => {
                (self.cx.changed)();
                Response::json(401, &json!({ "error": "new-code" }))
            }
            // No Retry-After: waiting doesn't help, only a new start does.
            Login::Locked => {
                (self.cx.changed)();
                Response::json(429, &json!({ "error": "locked" }))
            }
            Login::Throttled(left) => Response::json(429, &json!({ "error": "busy" }))
                .header("Retry-After", (left.as_secs() + u64::from(left.subsec_nanos() > 0)).to_string()),
        }
    }
}

impl Handler for Api {
    fn handle(&self, request: &Request, body: &mut Body<'_>) -> Response {
        let mut response = self.route(request, body);
        for (name, value) in
            [("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"), ("Cache-Control", "no-store")]
        {
            if !response.headers.iter().any(|(n, _)| *n == name) {
                response.headers.push((name, value.into()));
            }
        }
        response
    }
}

fn not_found() -> Response {
    Response::json(404, &json!({ "error": "not-found" }))
}

fn book_id_segment(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/api/books/")?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

fn highlight_id_segment(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/api/highlights/")?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

fn highlight_preview_segment(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/api/highlights/")?.strip_suffix("/preview")?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

fn batch_id_segment(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/api/dictionaries/batch/")?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

fn batch_commit_segment(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/api/dictionaries/batch/")?.strip_suffix("/commit")?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

fn page(l10n: L10n) -> Response {
    let body = page_html(l10n);
    let policy = page_policy(&body);
    Response::new(200)
        .body("text/html; charset=utf-8", body.as_bytes())
        .header("Content-Security-Policy", policy)
        .header("X-Frame-Options", "DENY")
}

/// The page's Content-Security-Policy: nothing from anywhere but this
/// server (its own images too: the screenshots' thumbnails), and only its own inline script and style, allowed by hash.
fn page_policy(page: &str) -> String {
    let hash = |tag: &str| {
        let open = format!("<{tag}>");
        let start = page.find(&open).expect("the page has its inline block") + open.len();
        let end = start + page[start..].find(&format!("</{tag}>")).expect("the inline block ends");
        format!("'sha256-{}'", STANDARD.encode(Sha256::digest(&page.as_bytes()[start..end])))
    };
    format!(
        "default-src 'none'; script-src {}; style-src {}; img-src 'self' data:; connect-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        hash("script"),
        hash("style")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::server::{Server, Timeouts};
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn the_page_makes_no_requests_elsewhere() {
        let source = "href=\"https://github.com/ShaderCompilation/Verso\"";
        for &l10n in crate::i18n::locales() {
            let html = page_html(l10n);
            let policy = page_policy(&html);
            assert!(policy.starts_with("default-src 'none'; script-src 'sha256-"), "{policy}");
            assert!(policy.contains("connect-src 'self'") && policy.contains("frame-ancestors 'none'"));
            // Only the screenshots' thumbnails (`/api/screenshots/file`) load from here.
            assert!(policy.contains("img-src 'self' data:;"), "{policy}");
            assert!(html.contains(&format!("<html lang=\"{}\">", l10n.code())));
            for placeholder in ["{{LANG}}", "{{DEVICE}}", "{{WEB_I18N}}"] {
                assert!(!html.contains(placeholder), "unreplaced {placeholder} for {}", l10n.code());
            }
            // The footer's links to the website and the source (AGPLv3 §13) are
            // navigation, not requests.
            assert!(html.contains(source), "the page offers its source");
            let page = html.replace("href=\"https://verso-reader.app\"", "").replace(source, "");
            for outside in ["http://", "https://", "//fonts", "src=\"/", "@import", "url("] {
                assert!(!page.contains(outside), "the page refers to {outside}");
            }
        }
        assert!(!PAGE_SOURCE.contains("innerHTML"), "lists are built with textContent");
    }

    /// Only `route()` reads the location's hash, and nothing assigns it:
    /// routes are written with pushState and replaceState, so one Back
    /// applies (and fetches) once.
    #[test]
    fn only_route_reads_the_hash() {
        let (before, after) = PAGE_SOURCE.split_once("\nfunction route() {").expect("route()");
        let (body, rest) = after.split_once("\n}\n").expect("route()'s body");
        assert!(body.contains("location.hash"), "route() reads the hash");
        assert!(!body.contains("location.hash ="), "route() only reads the hash");
        for outside in [before, rest] {
            assert!(!outside.contains("location.hash"), "only route() reads the hash");
        }
    }

    /// Phase 6 polish: icon buttons are 44 px on coarse pointers, Screenshots
    /// carries ?sort=oldest through its routes (the viewer follows the same
    /// order), and a list that hasn't arrived yet shows a loading state
    /// instead of its empty message.
    #[test]
    fn coarse_icon_buttons_screenshot_sort_and_loading_states() {
        let at = PAGE_SOURCE.find("@media (pointer: coarse)").expect("coarse pointer rule");
        let block = &PAGE_SOURCE[at..(at + 200).min(PAGE_SOURCE.len())];
        assert!(block.contains(".icon-btn"), "icon buttons grow on coarse pointers: {block}");
        assert!(block.contains("2.75rem"), "44 px at the page's 16 px root: {block}");
        assert!(PAGE_SOURCE.contains("params.get(\"sort\")"), "route() reads ?sort=");
        assert!(PAGE_SOURCE.contains("params.set(\"sort\", \"oldest\")"), "routeHash() writes ?sort=oldest");
        assert!(PAGE_SOURCE.contains("orderedShots()"), "the viewer follows the grid's order");
        for flag in ["booksLoaded", "shotsLoaded", "dictsLoaded"] {
            assert!(PAGE_SOURCE.contains(&format!("if (!{flag})")), "{flag} guards its empty state");
        }
        assert!(PAGE_SOURCE.contains("tr(\"web-loading\")"), "lists show a loading state");
    }

    /// Regression: the preset picker fills an untouched address with
    /// the new preset's pattern (as the Kindle's does) through
    /// `opds::presets` patterns the API carries, and leaves a
    /// user-entered address alone.
    #[test]
    fn catalog_preset_change_fills_only_untouched_addresses() {
        let handler = PAGE_SOURCE
            .split("function onCatalogPresetChange()")
            .nth(1)
            .expect("the preset change handler")
            .split("function renderCatalogAddressHint()")
            .next()
            .expect("the handler body");
        assert!(
            handler.contains("catalogData.presets.some((p) => p.pattern && p.pattern === typed)"),
            "untouched means empty or another preset's pattern: {handler}"
        );
        assert!(
            handler.contains("if (preset && untouched) address.value = preset.pattern"),
            "the new preset fills it: {handler}"
        );
        assert!(
            handler.contains("p.pattern === typed"),
            "only a preset's own pattern counts as untouched, so a typed address stands: {handler}"
        );
        for preset in crate::opds::presets::PRESETS {
            assert!(
                PAGE_SOURCE.contains(&format!("[\"{}\"]", preset.key))
                    || preset.key.is_empty()
                    || PAGE_SOURCE.contains("preset.key"),
                "preset {} reaches the page by key",
                preset.key
            );
        }
        assert!(PAGE_SOURCE.contains("\"change\", onCatalogPresetChange"));
    }

    /// The Sync section's hint for Readest says that signing in happens
    /// on the device, and follows whether it is signed in.
    #[test]
    fn readest_sync_hint_points_to_the_device() {
        assert!(PAGE_SOURCE.contains("syncData.preset === \"readest\""));
        assert!(PAGE_SOURCE.contains("web-sync-readest-hint"));
        assert!(PAGE_SOURCE.contains("web-sync-readest-signed-in-hint"));
        assert!(PAGE_SOURCE.contains("readest_signed_in"));
    }

    /// `tr` shows a missing key as itself, so every key the page asks for
    /// must be a web message in en.ftl. Any quoted `"web-…"` counts: the page
    /// also names keys in attributes and lookup tables, not only in `tr(`.
    #[test]
    fn every_key_the_page_asks_for_is_in_english() {
        let english = include_str!("../../locales/en.ftl");
        let mut keys = Vec::new();
        for (at, _) in PAGE_SOURCE.match_indices("\"web-") {
            let rest = &PAGE_SOURCE[at + 1..];
            let key = &rest[..rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).unwrap()];
            if rest[key.len()..].starts_with('"') {
                keys.push(key);
            }
        }
        assert!(keys.len() > 100, "found {} keys", keys.len());
        let missing: Vec<_> = keys
            .into_iter()
            .filter(|k| {
                !k.starts_with("web-")
                    || !english.lines().any(|l| l.strip_prefix(*k).is_some_and(|r| r.starts_with(" =")))
            })
            .collect();
        assert!(missing.is_empty(), "page.html asks for {missing:?}");
    }

    struct Client {
        server: Server,
        api: Arc<Api>,
        changes: Arc<AtomicUsize>,
    }

    fn client() -> Client {
        client_with_l10n(L10n::default)
    }

    fn open_client() -> Client {
        client_with_auth(Auth::open(), L10n::default)
    }

    fn client_with_l10n(l10n: impl Fn() -> L10n + Send + Sync + 'static) -> Client {
        client_with_auth(Auth::with_code("4827".into()), l10n)
    }

    fn client_with_auth(auth: Auth, l10n: impl Fn() -> L10n + Send + Sync + 'static) -> Client {
        let changes = Arc::new(AtomicUsize::new(0));
        let api = Arc::new(
            Api::new(
                auth,
                Context {
                    port: 80,
                    names: Box::new(|| vec!["192.168.1.42".into(), "verso.local".into()]),
                    status: Box::new(|| json!({ "name": "verso.local", "free": 7_800_000_000u64 })),
                    changed: Box::new({
                        let changes = changes.clone();
                        move || {
                            changes.fetch_add(1, Ordering::SeqCst);
                        }
                    }),
                    books: None,
                    dictionaries: None,
                    files: None,
                    translate: None,
                    screenshots: None,
                    progress_sync: None,
                    catalogs: None,
                },
            )
            .with_l10n(l10n),
        );
        let server = Server::start("127.0.0.1:0".parse().unwrap(), api.clone(), Timeouts::default()).unwrap();
        Client { server, api, changes }
    }

    /// Sends one request on a new connection; the status, head and body.
    fn send(c: &Client, head: &str, body: &str) -> (u16, String, String) {
        let mut stream = TcpStream::connect(c.server.addr()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let request = format!("{head}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        (head[9..12].parse().unwrap(), head.to_owned(), body.to_owned())
    }

    const LOGIN: &str = "POST /api/login HTTP/1.1\r\nHost: verso.local\r\nX-Verso-Request: 1\r\n";

    fn login(c: &Client, code: &str) -> (u16, String, String) {
        send(c, LOGIN, &format!("{{\"code\":\"{code}\"}}"))
    }

    fn cookie(head: &str) -> String {
        let line = head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap();
        assert!(line.ends_with("; Path=/; HttpOnly; SameSite=Strict"), "{line}");
        line.split(';').next().unwrap().to_owned()
    }

    #[test]
    fn serves_the_page_with_its_policy() {
        for &l10n in crate::i18n::locales() {
            let c = client_with_l10n(move || l10n);
            let expected = page_html(l10n);
            let expected_policy = page_policy(&expected);
            let (status, head, body) = send(&c, "GET / HTTP/1.1\r\nHost: verso.local\r\n", "");
            assert_eq!(status, 200);
            assert!(head.contains("Content-Type: text/html; charset=utf-8"));
            assert!(head.contains(&format!("Content-Security-Policy: {expected_policy}")));
            assert!(head.contains("X-Content-Type-Options: nosniff") && head.contains("X-Frame-Options: DENY"));
            assert!(!head.to_ascii_lowercase().contains("access-control"), "no CORS headers");
            assert_eq!(body, expected);
            assert_eq!(send(&c, "GET /missing HTTP/1.1\r\nHost: verso.local\r\n", "").0, 404);
        }
    }

    /// A language change on the device shows on the next page load, without
    /// restarting Wi-Fi transfer.
    #[test]
    fn serves_the_page_in_the_current_language() {
        let russian = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let c = client_with_l10n({
            let russian = russian.clone();
            move || crate::i18n::locale(if russian.load(Ordering::SeqCst) { "ru" } else { "en" })
        });
        let get = || send(&c, "GET / HTTP/1.1\r\nHost: verso.local\r\n", "").2;
        assert!(get().contains("<html lang=\"en\">"));
        russian.store(true, Ordering::SeqCst);
        assert!(get().contains("<html lang=\"ru\">"));
    }

    #[test]
    fn refuses_other_hosts() {
        let c = client();
        for host in ["evil.example", "verso.local:8080", "192.168.1.43"] {
            let (status, ..) = send(&c, &format!("GET / HTTP/1.1\r\nHost: {host}\r\n"), "");
            assert_eq!(status, 403, "{host}");
        }
        assert_eq!(send(&c, "GET / HTTP/1.1\r\nHost: VERSO.LOCAL:80\r\n", "").0, 200);
        assert_eq!(send(&c, "GET / HTTP/1.1\r\nHost: 192.168.1.42\r\n", "").0, 200);
        // A rebinding attack's login is refused before the code is checked.
        let rebound = LOGIN.replace("verso.local", "evil.example");
        assert_eq!(send(&c, &rebound, "{\"code\":\"4827\"}").0, 403);
    }

    #[test]
    fn signs_in_and_checks_the_session_and_header() {
        let c = client();
        let status = "GET /api/status HTTP/1.1\r\nHost: verso.local\r\n";
        assert_eq!(send(&c, status, "").0, 401);
        // Without X-Verso-Request, a login is refused whatever the code.
        let bare = LOGIN.replace("X-Verso-Request: 1\r\n", "");
        assert_eq!(send(&c, &bare, "{\"code\":\"4827\"}").0, 403);
        let (code, head, _) = login(&c, "4827");
        assert_eq!(code, 200);
        let cookie = cookie(&head);
        let (code, _, body) = send(&c, &format!("{status}Cookie: {cookie}\r\n"), "");
        assert_eq!(code, 200);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["name"], "verso.local");
        let forged = format!("{status}Cookie: {}=00\r\n", auth::COOKIE);
        assert_eq!(send(&c, &forged, "").0, 401);
        // Writes need the header even when signed in.
        let write = format!("DELETE /api/status HTTP/1.1\r\nHost: verso.local\r\nCookie: {cookie}\r\n");
        assert_eq!(send(&c, &write, "").0, 403);
        let write = format!("{write}X-Verso-Request: 1\r\n");
        assert_eq!(send(&c, &write, "").0, 404);
    }

    #[test]
    fn open_mode_needs_no_sign_in_but_keeps_the_other_gates() {
        let c = open_client();
        let status = "GET /api/status HTTP/1.1\r\nHost: verso.local\r\n";
        // No cookie: signed in at once.
        assert_eq!(send(&c, status, "").0, 200);
        // A stale cookie doesn't matter either.
        let stale = format!("{status}Cookie: {}=00\r\n", auth::COOKIE);
        assert_eq!(send(&c, &stale, "").0, 200);
        // Login accepts anything and sets no cookie.
        let (code, head, _) = login(&c, "anything");
        assert_eq!(code, 200);
        assert!(!head.contains("Set-Cookie"), "{head}");
        assert_eq!(login(&c, "4827").0, 200, "a stale #code= fragment still signs in");
        // The Host check still refuses other names and rebinding logins.
        let evil = "GET /api/status HTTP/1.1\r\nHost: evil.example\r\n";
        assert_eq!(send(&c, evil, "").0, 403);
        let rebound = LOGIN.replace("verso.local", "evil.example");
        assert_eq!(send(&c, &rebound, "{\"code\":\"4827\"}").0, 403);
        // Writes still need X-Verso-Request.
        let write = "DELETE /api/status HTTP/1.1\r\nHost: verso.local\r\n";
        assert_eq!(send(&c, write, "").0, 403);
        let write = format!("{write}X-Verso-Request: 1\r\n");
        assert_eq!(send(&c, &write, "").0, 404);
        assert_eq!(c.api.code(), (None, 0));
    }

    #[test]
    fn a_refusal_doesnt_wait_for_the_body() {
        let c = client();
        let mut stream = TcpStream::connect(c.server.addr()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // Signed out, with a body that never comes.
        let head =
            "PUT /api/books HTTP/1.1\r\nHost: verso.local\r\nX-Verso-Request: 1\r\nContent-Length: 60000\r\n\r\n";
        stream.write_all(head.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 401"), "{response}");
    }

    #[test]
    fn throttles_logins_and_changes_the_code() {
        let c = client();
        assert_eq!(login(&c, "0000").0, 401);
        let (status, head, _) = login(&c, "4827");
        assert_eq!(status, 429, "a second attempt within the second");
        assert!(head.contains("Retry-After: 1"));
        for _ in 0..3 {
            std::thread::sleep(auth::THROTTLE);
            let (status, _, body) = login(&c, "0000");
            assert_eq!((status, body.as_str()), (401, "{\"error\":\"wrong\"}"));
        }
        assert_eq!(c.changes.load(Ordering::SeqCst), 0);
        std::thread::sleep(auth::THROTTLE);
        let (status, _, body) = login(&c, "0000");
        assert_eq!((status, body.as_str()), (401, "{\"error\":\"new-code\"}"));
        assert_eq!(c.changes.load(Ordering::SeqCst), 1, "the Kindle is told to show the new code");
        let (code, revision) = c.api.code();
        assert_ne!(code.as_deref(), Some("4827"));
        assert_eq!(revision, 1);
        // This address now waits twice as long between attempts.
        let code = code.unwrap();
        let (status, head, _) = login(&c, &code);
        assert_eq!(status, 429);
        assert!(head.contains("Retry-After: 2"), "{head}");
        std::thread::sleep(2 * auth::THROTTLE);
        assert_eq!(login(&c, &code).0, 200);
        assert_eq!(send(&c, LOGIN, &"x".repeat(300)).0, 413);
    }
}
