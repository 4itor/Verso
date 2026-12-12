use super::*;
use crate::net::tests::{Reply as Http, Request, Server};
use crate::opds::downloads::{Downloads as DlService, Status as DlStatus};
use crate::platform::wifi::tests::FakeRadio;
use crate::platform::wifi::{Keeper, Radio as _};
use std::time::Duration;

const SCREEN: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

fn sample(id: &str) -> SavedCatalog {
    SavedCatalog {
        id: id.into(),
        name: "Home".into(),
        url: "http://192.168.1.50:8080/opds".into(),
        username: "reader".into(),
        password: "test-only-password".into(),
        preset: "calibre".into(),
    }
}

/// The test server's own origin, from a request's Host (its base is only
/// known once it runs).
fn base_of(req: &Request) -> String {
    format!("http://{}", req.header("host").unwrap_or("127.0.0.1"))
}

/// A feed of one section and one book, with the server neighbours and
/// search the test asks for, written against `base`.
fn feed_xml(base: &str, title: &str, next: Option<&str>, prev: Option<&str>, search: bool) -> Vec<u8> {
    let mut xml = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>{title}</title><id>urn:{title}</id><updated>2026-01-01T00:00:00Z</updated>"#
    );
    if search {
        xml.push_str(&format!(
            r#"<link rel="search" type="application/atom+xml" href="{base}/search/{{searchTerms}}"/>"#
        ));
    }
    if let Some(next) = next {
        xml.push_str(&format!(r#"<link rel="next" type="application/atom+xml" href="{base}{next}"/>"#));
    }
    if let Some(prev) = prev {
        xml.push_str(&format!(r#"<link rel="previous" type="application/atom+xml" href="{base}{prev}"/>"#));
    }
    xml.push_str(&format!(
        r#"<entry><title>Section for {title}</title><id>s-{title}</id><updated>2026-01-01T00:00:00Z</updated><content type="text">2 books</content><link rel="subsection" type="application/atom+xml" href="{base}/section"/></entry>"#
    ));
    xml.push_str(&format!(
        r#"<entry><title>Book {title}</title><id>b-{title}</id><author><name>An Author</name></author><updated>2026-01-01T00:00:00Z</updated><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="{base}/book.epub"/></entry>"#
    ));
    xml.push_str("</feed>");
    xml.into_bytes()
}

/// A catalogue screen over a keeper whose Wi-Fi is on and joined (or off,
/// in manual mode). The tempdir leaks (as in `settings::catalogs::tests`)
/// so the store outlives the screen.
fn open(_server: &Server, catalog: &SavedCatalog, connects: bool, offline: bool) -> (Catalog, Arc<FakeRadio>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    let radio = FakeRadio::new(connects);
    *radio.wifi.lock().unwrap() = !offline;
    let keeper = Arc::new(Keeper::new(radio.clone(), !offline));
    let service = Service::for_test(
        keeper,
        Box::new({
            let radio = radio.clone();
            move || radio.link()
        }),
        Duration::from_millis(50),
        catalog,
        store.catalog_auth(catalog),
    );
    let t = Theme::for_dpi(300);
    let waker = crate::platform::Waker::new(|| {});
    let page = Catalog::with_service(&t, SCREEN, store, waker, service, catalog.clone());
    std::mem::forget(dir);
    (page, radio)
}

fn draw(page: &mut Catalog, t: &Theme) {
    use crate::gfx::{Canvas, IconRenderer, TextRenderer};
    let (mut canvas, mut text, mut icons) =
        (Canvas::new(SCREEN.w as u32, SCREEN.h as u32), TextRenderer::new(), IconRenderer::default());
    page.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, t, &mut vec![]));
}

/// Hands the screen the workers' news until it is no longer busy, as the
/// main loop would.
fn settle(page: &mut Catalog, t: &Theme) {
    for _ in 0..1000 {
        let mut toast = None;
        let mut forced = Vec::new();
        let mut redraw = false;
        let mut swipe = None;
        let mut e = EventCx {
            theme: t,
            screen: SCREEN,
            l10n: crate::i18n::L10n::default(),
            now: Instant::now(),
            toast: &mut toast,
            forced: &mut forced,
            needs_redraw: &mut redraw,
            swipe: &mut swipe,
            battery: None,
            dark: false,
        };
        page.on_background(&mut e);
        if !page.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One background pass, not a settle (for a reply still gated).
fn background(page: &mut Catalog, t: &Theme) {
    let mut toast = None;
    let mut forced = Vec::new();
    let mut redraw = false;
    let mut swipe = None;
    let mut e = EventCx {
        theme: t,
        screen: SCREEN,
        l10n: crate::i18n::L10n::default(),
        now: Instant::now(),
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut redraw,
        swipe: &mut swipe,
        battery: None,
        dark: false,
    };
    page.on_background(&mut e);
}

fn tap(page: &mut Catalog, t: &Theme, rect: Rect) -> Action {
    let mut toast = None;
    let mut forced = Vec::new();
    let mut redraw = false;
    let mut swipe = None;
    let mut e = EventCx {
        theme: t,
        screen: SCREEN,
        l10n: crate::i18n::L10n::default(),
        now: Instant::now(),
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut redraw,
        swipe: &mut swipe,
        battery: None,
        dark: false,
    };
    page.on_gesture(Gesture::Down(rect.center()), &mut e);
    page.on_gesture(Gesture::Tap(rect.center()), &mut e)
}

fn swipe(page: &mut Catalog, t: &Theme, dir: Direction) -> Action {
    let mut toast = None;
    let mut forced = Vec::new();
    let mut redraw = false;
    let mut swipe = None;
    let mut e = EventCx {
        theme: t,
        screen: SCREEN,
        l10n: crate::i18n::L10n::default(),
        now: Instant::now(),
        toast: &mut toast,
        forced: &mut forced,
        needs_redraw: &mut redraw,
        swipe: &mut swipe,
        battery: None,
        dark: false,
    };
    let from = page.list.rect().center();
    page.on_gesture(Gesture::Swipe { dir, from, to: from }, &mut e)
}

fn back_rect(t: &Theme) -> Rect {
    Rect::new(t.margin + t.target / 2 - t.mm(2.0), t.top_bar / 2, 1, 1)
}

/// A section pushes its feed, and Back pops it without a refetch inside the
/// cap (the section's rows show as they were) — and with one beyond it
/// (the popped-to URL is fetched again).
#[test]
fn a_section_pushes_its_feed_and_back_pops_it_with_and_without_a_refetch() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        if req.path == "/section" {
            Http::Ok(feed_xml(&base, "Section", None, None, false))
        } else {
            Http::Ok(feed_xml(&base, "Root", Some("/page2"), None, true))
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    draw(&mut page, &t);
    assert!(matches!(page.showing, Showing::Feed(_)));
    assert_eq!(page.top.title, "Root");

    // Tapping the section row pushes its feed.
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Section");
    assert_eq!(page.stack.len(), 2);
    let asked_before_back = server.paths().len();

    // Back pops to Root without refetching it (inside the cap).
    tap(&mut page, &t, back_rect(&t));
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root");
    assert_eq!(page.stack.len(), 1);
    assert_eq!(server.paths().len(), asked_before_back, "no refetch inside the cap");

    // Beyond the cap: shed the root's parsed feed, then go in and back —
    // the root's URL is fetched again.
    page.stack[0].feed = None;
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Section");
    let before = server.paths().len();
    tap(&mut page, &t, back_rect(&t));
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root");
    assert!(server.paths().len() > before, "past the cap Back refetches: {:?}", server.paths());
}

/// A stale reply after Back is dropped: the feed it belonged to never
/// shows, and Back at the bottom leaves the catalogue.
#[test]
fn a_stale_reply_after_back_is_dropped() {
    // /slow answers only when the gate opens.
    let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let gate2 = gate.clone();
    let server = Server::answering(move |req| {
        if req.path == "/slow" {
            let (lock, cvar) = &*gate2;
            let mut open = lock.lock().unwrap();
            while !*open {
                open = cvar.wait(open).unwrap();
            }
        }
        let base = base_of(req);
        let title = if req.path == "/slow" { "Slow" } else { "Root" };
        Http::Ok(feed_xml(&base, title, Some("/slow"), None, false))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root");

    // Next heads to the gated feed; the page is busy on it.
    let next = page.next_button.rect();
    tap(&mut page, &t, next);
    assert!(page.busy(), "the /slow fetch is on its way");

    // Back pops before it answers, then the gate opens: the stale reply
    // must not show.
    tap(&mut page, &t, back_rect(&t));
    {
        let (lock, cvar) = &*gate;
        *lock.lock().unwrap() = true;
        cvar.notify_all();
    }
    // Give the thread its moment, then take replies in.
    std::thread::sleep(Duration::from_millis(100));
    background(&mut page, &t);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root", "the stale /slow reply never showed");
    assert_eq!(page.stack.len(), 1);
    // Back at the bottom leaves the catalogue.
    let action = tap(&mut page, &t, back_rect(&t));
    assert!(matches!(action, Action::Pop));
}

/// *Next* and *Previous* follow the links, and the server counter reads
/// *n of m* from the feed's total, per-page and start index.
#[test]
fn next_and_previous_follow_the_links_and_the_counter_counts_pages() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        let (title, next, prev) = match req.path.as_str() {
            "/page2" => ("Two", None, Some("/feed")),
            _ => ("One", Some("/page2"), None),
        };
        let mut xml = feed_xml(&base, title, next, prev, false);
        if title == "One" {
            let text = String::from_utf8(std::mem::take(&mut xml)).unwrap().replace(
                "</feed>",
                "<opensearch:totalResults xmlns:opensearch=\"http://a9.com/-/spec/opensearch/1.1/\">60</opensearch:totalResults><opensearch:itemsPerPage xmlns:opensearch=\"http://a9.com/-/spec/opensearch/1.1/\">25</opensearch:itemsPerPage><opensearch:startIndex xmlns:opensearch=\"http://a9.com/-/spec/opensearch/1.1/\">26</opensearch:startIndex></feed>",
            );
            xml = text.into_bytes();
        }
        Http::Ok(xml)
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "One");
    assert_eq!(page.server_counter().as_deref(), Some("2 of 3"), "start 26 of 25 a page, 60 total");

    // Next follows the link.
    let next = page.next_button.rect();
    tap(&mut page, &t, next);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Two");
    assert_eq!(page.stack.len(), 2);

    // Previous follows its link back — a push, as any link does.
    let prev = page.prev_button.rect();
    tap(&mut page, &t, prev);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "One");
    assert_eq!(page.stack.len(), 3);
}

/// The local pager (the footer *n of m* over the feed's own entries) pages
/// without any fetch, and the end of its pages falls through to the
/// server's *Next*.
#[test]
fn the_local_pager_pages_entries_without_a_fetch_and_falls_through_to_next() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        if req.path == "/page2" {
            return Http::Ok(feed_xml(&base, "Two", None, Some("/feed"), false));
        }
        // Forty entries: several local pages at this screen.
        let mut xml = format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Long</title><id>urn:long</id><updated>2026-01-01T00:00:00Z</updated><link rel="next" type="application/atom+xml" href="{base}/page2"/>"#
        );
        for i in 0..40 {
            xml.push_str(&format!(
                r#"<entry><title>Book {i}</title><id>b{i}</id><author><name>A</name></author><updated>2026-01-01T00:00:00Z</updated><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="{base}/b{i}.epub"/></entry>"#
            ));
        }
        xml.push_str("</feed>");
        Http::Ok(xml.into_bytes())
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(page.list.paging().pages() > 1, "forty entries page locally");
    assert!(page.pager.visible(), "the local pager footer shows");
    let asked = server.paths().len();

    // A swipe pages locally; no fetch happens.
    swipe(&mut page, &t, Direction::Left);
    assert_eq!(page.list.page, 1);
    assert_eq!(server.paths().len(), asked, "local paging asks for nothing");

    // Past the last local page, a swipe follows the server's Next.
    let last = page.list.paging().pages() - 1;
    page.list.page = last;
    page.pager.page = last;
    swipe(&mut page, &t, Direction::Left);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Two");
}

/// Search builds its URL from the template and pushes it; 🔍 is hidden
/// without a template (and when a description yields none).
#[test]
fn search_builds_its_url_and_the_glass_is_hidden_without_a_template() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/feed" => Http::Ok(feed_xml(&base, "Root", None, None, true)),
            p if p.starts_with("/search") => Http::Ok(feed_xml(&base, "Hits", None, None, false)),
            _ => Http::Status(404),
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(page.searchable(), "a direct template shows 🔍");

    // 🔍 opens the keyboard; typing and Done submit the built URL.
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(page.searching.is_some(), "the keyboard opens");
    {
        let search = page.searching.as_mut().unwrap();
        search.field.edit(&TextInput::Insert("dune & more".into()));
    }
    page.submit_search(&t);
    settle(&mut page, &t);
    assert!(
        server.paths().iter().any(|p| p == "/search/dune%20%26%20more"),
        "the query is encoded into the template: {:?}",
        server.paths()
    );
    assert_eq!(page.top.title, "Hits");

    // A description with no usable template hides 🔍 once resolved.
    let server2 = Server::answering(|req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/osd" => Http::Ok(
                format!(
                    r#"<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><ShortName>S</ShortName><Description>d</Description><Url type="application/atom+xml" template="{base}/feed?q={{unknown}}"/></OpenSearchDescription>"#
                )
                .into_bytes(),
            ),
            _ => {
                let mut xml = String::from_utf8(feed_xml(&base, "Desc", None, None, false)).unwrap();
                xml = xml.replace(
                    "</feed>",
                    &format!("<link rel=\"search\" type=\"application/opensearchdescription+xml\" href=\"{base}/osd\"/></feed>"),
                );
                Http::Ok(xml.into_bytes())
            }
        }
    });
    let mut catalog = sample("home");
    catalog.url = server2.url("/feed");
    let (mut page, _) = open(&server2, &catalog, true, false);
    settle(&mut page, &t);
    assert!(page.searchable(), "a description still to fetch shows 🔍");
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    settle(&mut page, &t);
    assert!(!page.searchable(), "an unusable description hides 🔍");
    assert!(page.searching.is_none());

    // No template at all: 🔍 hidden.
    let server3 = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(feed_xml(&base, "Plain", None, None, false))
    });
    let mut catalog = sample("home");
    catalog.url = server3.url("/feed");
    let (mut page, _) = open(&server3, &catalog, true, false);
    settle(&mut page, &t);
    assert!(!page.searchable());
    assert!(!page.search_button.enabled);
}

/// Wi-Fi off in manual mode requests nothing: the page shows lookup's
/// Wi-Fi-off note and asks for no feed; *Try again* asks again (still
/// nothing) rather than fetching.
#[test]
fn wifi_off_in_manual_mode_requests_nothing() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(feed_xml(&base, "Root", None, None, false))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, false, true);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(server.paths().is_empty(), "nothing was asked with Wi-Fi off: {:?}", server.paths());
    match &page.showing {
        Showing::Failed(FetchFail::WifiOff) => {}
        other => panic!("the Wi-Fi-off note shows, got {other:?}"),
    }
    let retry = page.retry_button.rect();
    tap(&mut page, &t, retry);
    settle(&mut page, &t);
    assert!(server.paths().is_empty(), "Try again asks for nothing either");
    assert!(matches!(page.showing, Showing::Failed(FetchFail::WifiOff)));
}

/// The hold is dropped on sleep and taken again on wake (in Automatic
/// mode); in manual mode there is none to drop.
#[test]
fn the_hold_is_dropped_on_sleep_and_taken_again_on_wake() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(feed_xml(&base, "Root", None, None, false))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(page.hold.is_some(), "an open catalogue holds Wi-Fi in Automatic mode");
    assert!(page.service.keeper.held(), "the keeper sees the hold");

    page.on_sleep();
    assert!(page.hold.is_none(), "dropped on sleep");
    assert!(!page.service.keeper.held(), "and released at the keeper");

    page.on_wake(Instant::now());
    assert!(page.hold.is_some(), "taken again on wake");
    assert!(page.service.keeper.held());

    // Manual mode: no hold either way.
    let (mut manual, _) = open(&server, &catalog, true, true);
    settle(&mut manual, &t);
    assert!(manual.hold.is_none());
    manual.on_sleep();
    manual.on_wake(Instant::now());
    assert!(manual.hold.is_none(), "manual mode holds nothing");
}

/// A feed with one book carrying several acquisitions and a cover, for
/// the sheet tests.
fn book_feed_xml(base: &str, cover_href: &str) -> Vec<u8> {
    format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Books</title><id>urn:books</id><updated>2026-01-01T00:00:00Z</updated><entry><title>The Book</title><id>b1</id><author><name>An Author</name></author><summary type="text">A summary.</summary><link rel="http://opds-spec.org/acquisition" type="application/pdf" href="{base}/book.pdf"/><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="{base}/book.epub"/><link rel="http://opds-spec.org/acquisition/sample" type="application/epub+zip" href="{base}/sample.epub"/><link rel="http://opds-spec.org/acquisition/buy" type="application/epub+zip" href="{base}/buy.epub"/><link rel="http://opds-spec.org/acquisition" type="application/x-mobipocket-ebook" href="{base}/book.mobi"/><link rel="http://opds-spec.org/image/thumbnail" type="image/png" href="{cover_href}"/><link rel="http://opds-spec.org/image" type="image/png" href="{cover_href}"/></entry></feed>"#
    )
    .into_bytes()
}

/// A catalogue page whose downloads service is the one `downloads`
/// handed in (a fake the test drives through its status), over
/// `server`'s feed at `/feed`. The tempdir leaks, as in `open`.
fn open_with_downloads(catalog: &SavedCatalog, downloads: Arc<DlService>) -> Catalog {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    let radio = FakeRadio::new(true);
    let keeper = Arc::new(Keeper::new(radio.clone(), true));
    let service = Service::for_test(
        keeper,
        Box::new({
            let radio = radio.clone();
            move || radio.link()
        }),
        Duration::from_millis(50),
        catalog,
        store.catalog_auth(catalog),
    );
    let t = Theme::for_dpi(300);
    let waker = crate::platform::Waker::new(|| {});
    let page = Catalog::with_downloads(&t, SCREEN, store, waker, service, catalog.clone(), Some(downloads));
    std::mem::forget(dir);
    page
}

/// A downloads service over `store` whose thread never runs a job (its
/// device always fails to reach the network, so a queued job settles as
/// a network failure at once if it ever runs; the tests drive `Status`
/// through the public `download`/`cancel` only in `rows_and_the_sheet_…`).
fn fake_downloads(store: &Store) -> Arc<DlService> {
    use crate::opds::downloads::Device;
    let device = Device { reach: Box::new(|_| Err(crate::update::CheckError::NoConnection)) };
    let service = Arc::new(DlService::with(store.clone(), device));
    store.install_catalog_downloads(service.clone());
    service
}

/// The sheet's buttons follow the acquisitions: EPUB first, then the
/// other formats, a sample after its free twin, and nothing for a buy
/// link or a format Verso doesn't read. With no downloadable file the
/// sheet says so instead.
#[test]
fn the_sheet_buttons_follow_the_acquisitions_epub_first() {
    let l10n = crate::i18n::L10n::english();
    let entry = Entry {
        id: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        summary: Some("A summary.".into()),
        series: None,
        language: Some("en".into()),
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication {
            acquisitions: vec![
                Acquisition {
                    href: "http://x/book.pdf".into(),
                    format: Some(BookFormat::Pdf),
                    length: None,
                    access: Access::Free,
                    title: None,
                },
                Acquisition {
                    href: "http://x/book.epub".into(),
                    format: Some(BookFormat::Epub),
                    length: None,
                    access: Access::Free,
                    title: None,
                },
                Acquisition {
                    href: "http://x/sample.epub".into(),
                    format: Some(BookFormat::Epub),
                    length: None,
                    access: Access::Sample,
                    title: None,
                },
                Acquisition {
                    href: "http://x/buy.epub".into(),
                    format: Some(BookFormat::Epub),
                    length: None,
                    access: Access::Other,
                    title: None,
                },
                Acquisition {
                    href: "http://x/book.mobi".into(),
                    format: None,
                    length: None,
                    access: Access::Free,
                    title: None,
                },
            ],
        },
    };
    let buttons = format_buttons(&entry, l10n);
    let hrefs: Vec<&str> = buttons.iter().map(|b| entry.acquisitions()[b.acquisition].href.as_str()).collect();
    assert_eq!(
        hrefs,
        ["http://x/book.epub", "http://x/sample.epub", "http://x/book.pdf"],
        "EPUB first, sample after its twin, buy and MOBI get nothing"
    );
    assert!(buttons[1].sample, "the second button is the sample");

    // One downloadable file: a plain Download button. None: no buttons,
    // and the sheet's note is Not available in Verso.
    let mut one = entry.clone();
    if let EntryKind::Publication { acquisitions } = &mut one.kind {
        acquisitions.retain(|a| a.href.ends_with("book.epub"));
    }
    let buttons = format_buttons(&one, l10n);
    assert_eq!(buttons.len(), 1);
    assert_eq!(buttons[0].label, "Download");
    let mut none = entry.clone();
    if let EntryKind::Publication { acquisitions } = &mut none.kind {
        acquisitions.retain(|a| a.access == Access::Other || a.format.is_none());
    }
    assert!(format_buttons(&none, l10n).is_empty());
    let t = Theme::for_dpi(300);
    let status = DlStatus::default();
    let sheet = BookSheet::new(&t, SCREEN, &none, "home", &status, None, false, l10n);
    assert_eq!(sheet.state, BookState::Available);
    assert_eq!(sheet.note.as_deref(), Some(l10n.t("catalog-not-available").as_ref()));
}

/// A cover over the byte cap shows the placeholder: the fetch is refused
/// by the capped GET and the sheet's cover stays `None`.
#[test]
fn a_cover_over_the_byte_cap_shows_the_placeholder() {
    let big: Vec<u8> = (0..(COVER_LIMIT as usize + 1024)).map(|i| (i % 251) as u8).collect();
    let server = Server::answering(move |req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/cover.png" => Http::Ok(big.clone()),
            _ => Http::Ok(book_feed_xml(&base, "/cover.png")),
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    // The book row opens its sheet; the cover fetch runs and is refused
    // by the cap, leaving the placeholder.
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    let sheet = page.sheet.as_ref().expect("the book sheet opens");
    assert!(sheet.cover.is_none(), "an over-cap cover leaves the placeholder");
    assert!(!sheet.pending_cover);
}

/// Rows and the sheet follow the download service's `Status::revision`:
/// queued and working show on the row and in the sheet, a finished
/// download reads *In library* on both, and cancelling clears it.
#[test]
fn rows_and_the_sheet_follow_the_download_status() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(book_feed_xml(&base, &format!("{base}/cover.png")))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"));
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    let downloads = fake_downloads(&store);
    std::mem::forget(dir);
    let mut page = open_with_downloads(&catalog, downloads.clone());
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(matches!(page.showing, Showing::Feed(_)));
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert!(page.sheet.is_some(), "the book sheet opens");
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::Available);

    // Queue the EPUB (the first button): the sheet shows the job in
    // flight (Waiting, or already Preparing on its thread) and the row
    // carries its state too.
    let first = page.sheet.as_ref().unwrap().format_buttons[0].0.rect();
    tap(&mut page, &t, first);
    background(&mut page, &t);
    assert!(
        matches!(page.sheet.as_ref().unwrap().state, BookState::Waiting | BookState::Working(_)),
        "the job is in flight: {:?}",
        page.sheet.as_ref().unwrap().state
    );
    assert!(page.list.rows[0].value.is_some(), "the row carries its state");

    // Cancelling removes the queued job itself (the sheet may still
    // briefly show the just-claimed step, then settles Available or
    // Failed — never queued again).
    let key = Key { catalog: "home".into(), entry: "b1".into() };
    downloads.cancel(&key);
    settle(&mut page, &t);
    background(&mut page, &t);
    assert_eq!(downloads.status().queued, Vec::<Key>::new(), "the queued job was removed");
    assert!(
        !matches!(page.sheet.as_ref().unwrap().state, BookState::Waiting),
        "no longer queued: {:?}",
        page.sheet.as_ref().unwrap().state
    );

    // A recorded book reads In library on row and sheet: drive it
    // through the service's own record path by finishing a real
    // download is the downloads tests' job; here the revision the page
    // follows is the one `cancel`/`download` published, and the
    // InLibrary mapping itself is pinned by `row_for`/`BookState`
    // against a hand-built status below.
    let status = DlStatus {
        books: Arc::new([(Key { catalog: "home".into(), entry: "b1".into() }, "book-1".into())].into_iter().collect()),
        ..DlStatus::default()
    };
    assert_eq!(BookState::from_status(&status, "home", "b1"), BookState::InLibrary);
    let entry = page.sheet.as_ref().unwrap().entry.clone();
    let row = row_for(&entry, "home", &status, crate::i18n::L10n::english());
    assert_eq!(row.value.as_deref(), Some(crate::i18n::L10n::english().t("catalog-in-library").as_ref()));
    let working = DlStatus {
        working: Some((Key { catalog: "home".into(), entry: "b1".into() }, Step::Downloading { done: 40, total: 100 })),
        ..DlStatus::default()
    };
    assert_eq!(
        BookState::from_status(&working, "home", "b1"),
        BookState::Working(Step::Downloading { done: 40, total: 100 })
    );
}
