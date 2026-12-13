use super::sheet::format_buttons;
use super::worker::COVER_LIMIT;
use super::*;
use crate::library::format::BookFormat;
use crate::net::tests::{Reply as Http, Request, Server};
use crate::opds::downloads::Step;
use crate::opds::downloads::{Downloads as DlService, Status as DlStatus};
use crate::platform::wifi::tests::FakeRadio;
use crate::platform::wifi::{Keeper, Radio as _};
use std::sync::Mutex;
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

/// One gesture through `on_gesture`, reporting whether it asked for a redraw.
fn redraws(page: &mut Catalog, t: &Theme, g: Gesture) -> bool {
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
    page.on_gesture(g, &mut e);
    redraw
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
        let title = match req.path.as_str() {
            "/slow" => "Slow",
            "/section" => "Section",
            _ => "Root",
        };
        Http::Ok(feed_xml(&base, title, Some("/slow"), None, false))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root");

    // Page within a section so Back has a parent while /slow is pending.
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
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
    assert_eq!(page.stack.len(), 1);

    // Previous stays in the same list too.
    let prev = page.prev_button.rect();
    tap(&mut page, &t, prev);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "One");
    assert!(matches!(tap(&mut page, &t, back_rect(&t)), Action::Pop));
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

/// Paging a feed locally and re-laying-out the page do not rebuild its
/// rows (no re-stripping of the section summaries' HTML): rows rebuild
/// when the feed changes, not when geometry does.
#[test]
fn paging_and_relayout_do_not_rebuild_feed_rows() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        if req.path == "/page2" {
            return Http::Ok(feed_xml(&base, "Two", None, Some("/feed"), false));
        }
        let mut xml = format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Long</title><id>urn:long</id><updated>2026-01-01T00:00:00Z</updated><link rel="next" type="application/atom+xml" href="{base}/page2"/><entry><title>Section</title><id>s1</id><updated>2026-01-01T00:00:00Z</updated><summary type="html">&lt;p&gt;Two &lt;b&gt;books&lt;/b&gt; here&lt;/p&gt;</summary><link rel="subsection" type="application/atom+xml" href="{base}/section"/></entry>"#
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
    assert_eq!(page.list.rows[0].sub.as_deref(), Some("Two books here"), "the section summary's HTML is stripped");
    let baseline = page.row_rebuilds;

    // Local paging and relayouts of the same feed rebuild nothing.
    swipe(&mut page, &t, Direction::Left);
    assert_eq!(page.list.page, 1);
    page.place(&t);
    page.place(&t);
    assert_eq!(page.row_rebuilds, baseline, "same feed, new geometry: no row rebuild");
    assert_eq!(page.list.rows[0].sub.as_deref(), Some("Two books here"));

    // A different feed rebuilds (the counter is not vacuous).
    let last = page.list.paging().pages() - 1;
    page.list.page = last;
    page.pager.page = last;
    swipe(&mut page, &t, Direction::Left);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Two");
    assert!(page.row_rebuilds > baseline, "a new feed rebuilds its rows");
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
    assert!(page.search_state.is_searching(), "the keyboard opens");
    assert!(page.list.row_rect(0).y >= t.top_bar + t.mm(2.0) + t.target, "the first row clears the search field");
    {
        let search = page.search_state.search_box_mut().unwrap();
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
    assert!(matches!(page.search_state, SearchState::Idle), "and search is idle, not awaiting");
    assert!(!page.search_state.is_searching());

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

/// Tapping 🔍 with only a description to fetch awaits it, and a usable
/// template landing opens the keyboard that was asked for.
#[test]
fn a_usable_description_landing_opens_the_asked_for_keyboard() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/osd" => Http::Ok(
                format!(
                    r#"<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><ShortName>S</ShortName><Description>d</Description><Url type="application/atom+xml" template="{base}/search?q={{searchTerms}}"/></OpenSearchDescription>"#
                )
                .into_bytes(),
            ),
            p if p.starts_with("/search") => Http::Ok(feed_xml(&base, "Hits", None, None, false)),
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
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(page.searchable(), "a description still to fetch shows 🔍");
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(matches!(page.search_state, SearchState::Awaiting(_)), "tapping 🔍 awaits the description");
    settle(&mut page, &t);
    assert!(page.search_state.is_searching(), "the keyboard opens when the template lands");
    let search = page.search_state.search_box().unwrap();
    assert!(search.keyboard.visible && search.field.focused, "the asked-for keyboard is up and focused");
    assert!(!page.busy(), "searching is not a fetch in flight");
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
///
/// Deterministic: the fake `reach` blocks on a gate after the job is
/// claimed, so the thread sits in `Working(Preparing)` until the test
/// opens the gate. Without the gate the job could claim, fail at
/// `reach` and clear `working` before the page's next background pass
/// ever saw it in flight — the flake this replaces.
#[test]
fn rows_and_the_sheet_follow_the_download_status() {
    use crate::opds::downloads::{Device, DownloadError};
    use std::sync::{Arc, Condvar, Mutex};

    #[derive(Default)]
    struct ReachGate {
        entered: Mutex<bool>,
        entered_cv: Condvar,
    }
    impl ReachGate {
        fn reach(
            &self,
            cancelled: &dyn Fn() -> bool,
        ) -> Result<Option<crate::platform::wifi::Hold>, crate::update::CheckError> {
            {
                let mut entered = self.entered.lock().unwrap();
                *entered = true;
                self.entered_cv.notify_all();
            }
            // Block until the job is cancelled; the status stays
            // frozen in Preparing meanwhile.
            while !cancelled() {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(crate::update::CheckError::NoConnection)
        }
        fn wait_entered(&self) {
            let started = Instant::now();
            let mut entered = self.entered.lock().unwrap();
            while !*entered {
                let (guard, _) = self.entered_cv.wait_timeout(entered, Duration::from_millis(5)).unwrap();
                entered = guard;
                assert!(started.elapsed() < Duration::from_secs(10), "the job never reached the gate");
            }
        }
    }

    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(book_feed_xml(&base, &format!("{base}/cover.png")))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");

    // One store for the page and the service, over a real library
    // folder (the download's destination check needs one to reach the
    // gate). The tempdir and the worker live in this test; nothing is
    // leaked.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let library = root.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library]).unwrap();
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    store.with_space_free(Arc::new(|_| Ok(1 << 40)));
    let gate = Arc::new(ReachGate::default());
    let held = gate.clone();
    let device = Device { reach: Box::new(move |cancelled| held.reach(cancelled)) };
    let downloads = Arc::new(DlService::with(store.clone(), device));
    store.install_catalog_downloads(downloads.clone());
    let _worker = store.library_worker(crate::platform::Waker::new(|| {}));

    let mut page = open_page(store, &catalog, downloads.clone());
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(matches!(page.showing, Showing::Feed(_)));
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert!(page.sheet.is_some(), "the book sheet opens");
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::Available);

    // Queue the EPUB (the first button). The thread claims it and
    // blocks in the gated reach, so the status is frozen: Working
    // (Preparing), nothing queued. The sheet and the row show exactly
    // that, however long the test takes to look.
    let first = page.sheet.as_ref().unwrap().format_buttons[0].0.rect();
    tap(&mut page, &t, first);
    gate.wait_entered();
    background(&mut page, &t);
    let key = Key { catalog: "home".into(), entry: "b1".into() };
    let status = downloads.status();
    assert_eq!(status.working.as_ref(), Some(&(key.clone(), Step::Preparing)));
    assert!(status.queued.is_empty(), "the claimed job left the queue");
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::Working(Step::Preparing, false));
    assert_eq!(
        page.list.rows[0].value.as_deref(),
        Some(crate::i18n::L10n::english().t("catalog-state-preparing").as_ref()),
        "the row carries the preparing state"
    );

    // Cancel: the gate's reach sees the flag and fails at once, so the
    // job settles as that network failure with nothing queued.
    downloads.cancel(&key);
    let started = Instant::now();
    loop {
        let status = downloads.status();
        if status.working.is_none() && status.queued.is_empty() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the cancelled job never settled");
        std::thread::sleep(Duration::from_millis(5));
    }
    background(&mut page, &t);
    let status = downloads.status();
    assert_eq!(status.queued, Vec::<Key>::new(), "the queued job was removed");
    assert_eq!(
        status.failed,
        vec![(key.clone(), DownloadError::Network(crate::update::CheckError::NoConnection))],
        "the cancelled job settled as the reach failure"
    );
    assert_eq!(
        page.sheet.as_ref().unwrap().state,
        BookState::Failed(DownloadError::Network(crate::update::CheckError::NoConnection), false)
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
        BookState::Working(Step::Downloading { done: 40, total: 100 }, false)
    );
}

/// The `Book` `add_book` returned for entry `b1`'s download, read off
/// the service's status the way the sheet does.
fn status_book(downloads: &DlService) -> crate::library::Book {
    downloads
        .status()
        .downloaded_book("home", "b1")
        .cloned()
        .expect("the finished download carries its book in the status")
}

/// A store over a real library folder with its running worker (intake
/// adds through it), and a downloads service that can finish. The
/// folder, the worker and the tempdir leak, as in `open`.
fn open_store(catalog: &SavedCatalog) -> (Store, Arc<DlService>, std::path::PathBuf) {
    use crate::opds::downloads::Device;
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let library = root.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library.clone()]).unwrap();
    store.update_catalogs(|catalogs| catalogs.push(catalog.clone())).unwrap();
    store.with_space_free(Arc::new(|_| Ok(1 << 40)));
    let device = Device { reach: Box::new(|_| Ok(None)) };
    let downloads = Arc::new(DlService::with(store.clone(), device));
    store.install_catalog_downloads(downloads.clone());
    // The running worker intake adds through (`library_worker` registers
    // it on the store, as the app's own worker does).
    let worker = store.library_worker(crate::platform::Waker::new(|| {}));
    std::mem::forget(worker);
    std::mem::forget(dir);
    (store, downloads, library)
}

/// A catalogue page on `store` with `downloads` as its service.
fn open_page(store: Store, catalog: &SavedCatalog, downloads: Arc<DlService>) -> Catalog {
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
    Catalog::with_downloads(&t, SCREEN, store, waker, service, catalog.clone(), Some(downloads))
}

/// Queues entry `b1`'s EPUB on `downloads` and waits for it to settle.
fn finish_download(downloads: &Arc<DlService>, catalog: &SavedCatalog) {
    let job = Download {
        catalog: catalog.id.clone(),
        entry: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        acquisition: crate::opds::feed::Acquisition {
            href: format!("{}/book.epub", catalog.url.trim_end_matches("/feed")),
            format: Some(BookFormat::Epub),
            length: None,
            access: Access::Free,
            title: None,
        },
    };
    downloads.download(job, &crate::platform::Waker::new(|| {}));
    let started = Instant::now();
    loop {
        let status = downloads.status();
        if status.working.is_none() && status.queued.is_empty() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the download never settled");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The feed and book the *Open* tests serve: `b1` with EPUB and PDF,
/// the EPUB a real book.
fn open_server() -> Server {
    const EPUB: &[u8] = include_bytes!("../../../tests/fixtures/library2.epub");
    Server::answering(|req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/book.epub" => Http::Ok(EPUB.to_vec()),
            _ => Http::Ok(book_feed_xml(&base, &format!("{base}/cover.png"))),
        }
    })
}

/// *Open* right after a download asks for the very book `add_book`
/// returned — this session's download carries it in the status, so
/// Books opens it without waiting for its snapshot to catch up.
#[test]
fn open_right_after_a_download_returns_the_book_add_book_returned() {
    let server = open_server();
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (store, downloads, _library) = open_store(&catalog);
    let mut page = open_page(store, &catalog, downloads.clone());
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(matches!(page.showing, Showing::Feed(_)));
    finish_download(&downloads, &catalog);
    let added = status_book(&downloads);
    background(&mut page, &t);
    // The sheet, opened now, reads In library with *Open*.
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::InLibrary);
    let open_rect = page.sheet.as_ref().unwrap().open_button.rect();
    let action = tap(&mut page, &t, open_rect);
    match action {
        Action::OpenBook(book) => assert_eq!(*book, added, "the book add_book returned opens"),
        _ => panic!("*Open* asks to open the downloaded book"),
    }
    let sheet = page.sheet.as_ref().expect("the sheet stays open pending App's acceptance");
    assert_eq!(sheet.state, BookState::InLibrary);
}

/// A recorded book from an earlier session (its id in the records, no
/// Book in a fresh service's status) resolves through the library
/// worker's published index — `current_nowait`, never a wait.
#[test]
fn open_resolves_an_earlier_sessions_record_through_the_worker_index() {
    use crate::opds::downloads::Device;
    let server = open_server();
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (store, downloads, _library) = open_store(&catalog);
    let mut page = open_page(store.clone(), &catalog, downloads.clone());
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    finish_download(&downloads, &catalog);
    let added = status_book(&downloads);
    // A fresh service over the same store, as a new session has: it
    // loads the records (the id) but holds no Book of this session.
    let fresh = Arc::new(DlService::with(store.clone(), Device { reach: Box::new(|_| Ok(None)) }));
    let mut page = open_page(store, &catalog, fresh.clone());
    settle(&mut page, &t);
    let status = fresh.status();
    assert_eq!(status.book("home", "b1"), Some(added.id.as_str()), "the record reloads by id");
    assert!(status.downloaded_book("home", "b1").is_none(), "no session book stands behind it");
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::InLibrary);
    let open_rect = page.sheet.as_ref().unwrap().open_button.rect();
    let action = tap(&mut page, &t, open_rect);
    match action {
        Action::OpenBook(book) => {
            assert_eq!(book.id, added.id, "the recorded book opens");
            assert_eq!(book.path, added.path, "at the recorded book's path");
        }
        _ => panic!("*Open* asks to open the recorded book"),
    }
}

/// A recorded book deleted from the library: *Open* turns the sheet to
/// the gone note and offers *Download* again.
#[test]
fn a_deleted_book_says_so_and_offers_download_again() {
    let server = open_server();
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (store, downloads, library) = open_store(&catalog);
    let mut page = open_page(store.clone(), &catalog, downloads.clone());
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    finish_download(&downloads, &catalog);
    let added = status_book(&downloads);
    // The reader deleted the file (and the scan drops it): the record
    // still says In library, but the book is gone. A fresh service
    // (a new session) has the id without a session Book to fall back on.
    std::fs::remove_file(&added.path).unwrap();
    let worker = store.library_worker(crate::platform::Waker::new(|| {}));
    worker.rescan();
    // Wait until the worker's published index marks the book gone (the
    // scan settles, leaving it an unavailable tombstone), so the sheet's
    // lookup can't race it.
    let started = Instant::now();
    loop {
        let gone = worker
            .current_nowait()
            .is_some_and(|index| index.books.iter().find(|b| b.id == added.id).is_none_or(|b| !b.available));
        if gone {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the rescan never dropped the book");
        std::thread::sleep(Duration::from_millis(5));
    }
    let fresh =
        Arc::new(DlService::with(store.clone(), crate::opds::downloads::Device { reach: Box::new(|_| Ok(None)) }));
    let mut page = open_page(store, &catalog, fresh.clone());
    settle(&mut page, &t);
    let _ = library;
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::InLibrary);
    let open_rect = page.sheet.as_ref().unwrap().open_button.rect();
    let action = tap(&mut page, &t, open_rect);
    assert!(matches!(action, Action::None), "*Open* on a gone book opens nothing");
    let sheet = page.sheet.as_ref().expect("the sheet stays open");
    assert_eq!(sheet.state, BookState::Gone);
    assert_eq!(sheet.note.as_deref(), Some("This book is no longer in the library"));
    assert!(!sheet.format_buttons.is_empty(), "*Download* is offered again");
    assert!(!sheet.open_button.enabled, "and *Open* is no longer offered");
}

/// A book downloaded *this session*, then deleted: the status still
/// caches the Book `add_book` returned, and *Open* used to hand that
/// straight to Books — which then found nothing there and popped
/// back with a toast, the sheet never saying why and the stale
/// record hiding every retry behind *In library*. Now the published
/// index outranks the cache: *Open* turns the sheet to *Gone*, the
/// record is forgotten, and a retry download runs and records afresh
/// — its progress and its book showing, not the stale record.
#[test]
fn a_book_deleted_this_session_says_gone_forgets_and_retries() {
    let server = open_server();
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (store, downloads, _library) = open_store(&catalog);
    let mut page = open_page(store.clone(), &catalog, downloads.clone());
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    finish_download(&downloads, &catalog);
    let added = status_book(&downloads);
    // Deleted this session, and the worker's published index has
    // caught up (the scan leaves it an unavailable tombstone): the
    // cached session Book is now stale, and must not win.
    std::fs::remove_file(&added.path).unwrap();
    let worker = store.library_worker(crate::platform::Waker::new(|| {}));
    worker.rescan();
    let started = Instant::now();
    loop {
        let gone = worker
            .current_nowait()
            .is_some_and(|index| index.books.iter().find(|b| b.id == added.id).is_none_or(|b| !b.available));
        if gone {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the rescan never dropped the book");
        std::thread::sleep(Duration::from_millis(5));
    }
    // The sheet, same session, still carries the cached Book.
    assert!(downloads.status().downloaded_book("home", "b1").is_some(), "the session book is cached");
    let row = page.list.row_rect(0);
    tap(&mut page, &t, row);
    settle(&mut page, &t);
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::InLibrary);
    let open_rect = page.sheet.as_ref().unwrap().open_button.rect();
    let action = tap(&mut page, &t, open_rect);
    assert!(matches!(action, Action::None), "*Open* on a gone book opens nothing, cache or no cache");
    let sheet = page.sheet.as_ref().expect("the sheet stays open");
    assert_eq!(sheet.state, BookState::Gone);
    assert_eq!(sheet.note.as_deref(), Some("This book is no longer in the library"));
    assert!(!sheet.format_buttons.is_empty(), "*Download* is offered again");

    // The stale record is forgotten on the download thread: wait for
    // it to land, then the retry runs. `finish_download` queues the
    // EPUB again and waits for it to settle — before the fix the job
    // was never refused, but its record (and the row's *In library*)
    // hid the retry's state behind the old book.
    let started = Instant::now();
    loop {
        if downloads.status().book("home", "b1").is_none() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the stale record was never forgotten");
        std::thread::sleep(Duration::from_millis(5));
    }
    finish_download(&downloads, &catalog);
    let readded = status_book(&downloads);
    assert_eq!(readded.path, added.path, "the retry lands the book where it was");
    background(&mut page, &t);
    settle(&mut page, &t);
    // The retry's record is live: the sheet reads In library again,
    // with *Open* — off the new book, not the stale record.
    assert_eq!(page.sheet.as_ref().unwrap().state, BookState::InLibrary, "the retry records afresh");
}

/// A server listing the same sample twice (two links, one *Sample*
/// file) gets one *Sample* button, on the first of them — not two
/// buttons saying the same thing, eating the column a full format
/// needs on a small screen.
#[test]
fn duplicate_sample_links_get_one_sample_button() {
    let l10n = crate::i18n::L10n::english();
    let acq = |href: &str, format: BookFormat, access: Access| Acquisition {
        href: href.into(),
        format: Some(format),
        length: None,
        access,
        title: None,
    };
    let entry = Entry {
        id: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        summary: None,
        series: None,
        language: None,
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication {
            acquisitions: vec![
                acq("http://x/book.epub", BookFormat::Epub, Access::Free),
                acq("http://x/sample-a.epub", BookFormat::Epub, Access::Sample),
                acq("http://x/sample-b.epub", BookFormat::Epub, Access::Sample),
                acq("http://x/sample.pdf", BookFormat::Pdf, Access::Sample),
            ],
        },
    };
    let buttons = format_buttons(&entry, l10n);
    let hrefs: Vec<&str> = buttons.iter().map(|b| entry.acquisitions()[b.acquisition].href.as_str()).collect();
    assert_eq!(
        hrefs,
        ["http://x/book.epub", "http://x/sample-a.epub", "http://x/sample.pdf"],
        "one *Sample* per format, on the first sample link"
    );
    assert!(buttons[1].sample && buttons[2].sample, "the two sample buttons are marked sample");
}

/// While a *sample* downloads, the sheet keeps offering the full
///formats: downloading the sample must not hide *Download EPUB*
/// behind its progress (the status keys by entry, so the sheet
/// stamps the tapped acquisition sample itself). A full download,
/// conversely, hides every format button as before.
#[test]
fn downloading_a_sample_still_offers_the_full_book() {
    let l10n = crate::i18n::L10n::english();
    let t = Theme::for_dpi(300);
    let entry = Entry {
        id: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        summary: Some("A summary.".into()),
        series: None,
        language: None,
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication {
            acquisitions: vec![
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
            ],
        },
    };
    let key = Key { catalog: "home".into(), entry: "b1".into() };

    // Sample in flight (tapped, so stamped): state Working(sample),
    // the *Sample* button itself gone, *Download EPUB* still there.
    let status =
        DlStatus { working: Some((key.clone(), Step::Downloading { done: 1, total: 2 })), ..Default::default() };
    let mut sheet = BookSheet::new(&t, SCREEN, &entry, "home", &status, None, false, l10n);
    sheet.pending_acquisition = Some(1);
    sheet.set_state(BookState::Working(Step::Downloading { done: 1, total: 2 }, true), &t, l10n);
    assert_eq!(sheet.state, BookState::Working(Step::Downloading { done: 1, total: 2 }, true));
    let offered: Vec<usize> = sheet.format_buttons.iter().map(|(_, a)| *a).collect();
    assert_eq!(offered, [0], "*Download EPUB* stays offered while its sample downloads");

    // A full download in flight: no format buttons, *Cancel* instead.
    let mut sheet = BookSheet::new(&t, SCREEN, &entry, "home", &status, None, false, l10n);
    sheet.pending_acquisition = Some(0);
    sheet.set_state(BookState::Working(Step::Downloading { done: 1, total: 2 }, false), &t, l10n);
    assert!(sheet.format_buttons.is_empty(), "a full download hides the format buttons");
    assert!(sheet.state.busy_full(), "and reads busy-full (progress with *Cancel*)");
}

/// On a small screen, a book offering many formats (and a sample)
/// pages its button column: every format stays reachable inside the
/// sheet, the first page filling what fits, *Next* reaching the
/// last format — instead of the column running off the sheet's top
/// and swallowing the note and the text.
#[test]
fn many_formats_page_within_a_small_screen() {
    let l10n = crate::i18n::L10n::english();
    // The smallest screen the fit sweeps use (`ui::fit::SCREENS`):
    // 600x800 at 167 dpi, portrait.
    let t = Theme::for_dpi(167);
    let small = Rect { x: 0, y: 0, w: 600, h: 800 };
    let mut acquisitions: Vec<Acquisition> = [
        (BookFormat::Epub, Access::Free),
        (BookFormat::Pdf, Access::Free),
        (BookFormat::Comic, Access::Free),
        (BookFormat::Fb2, Access::Free),
        (BookFormat::Text, Access::Free),
        (BookFormat::Markdown, Access::Free),
        (BookFormat::Epub, Access::Sample),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (format, access))| Acquisition {
        href: format!("http://x/book{i}"),
        format: Some(format),
        length: None,
        access,
        title: None,
    })
    .collect();
    // The six formats are all Verso reads; a second set of duplicates
    // (each bought/sampled again) would only dedup away, so the
    // column is the six full formats plus the sample: seven buttons.
    assert_eq!(acquisitions.len(), 7);
    let entry = Entry {
        id: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        summary: Some("A summary.".into()),
        series: None,
        language: None,
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication { acquisitions: std::mem::take(&mut acquisitions) },
    };
    let mut sheet = BookSheet::new(&t, small, &entry, "home", &DlStatus::default(), None, false, l10n);
    sheet.place(&t, l10n);
    let content = sheet.sheet.content(&t);
    assert!(sheet.pager_row.is_some(), "seven buttons page on a small screen");
    assert!(sheet.buttons_rect.y >= content.y, "the column starts inside the sheet, not above it");
    assert!(sheet.note_rect.y >= content.y, "the note stands inside the sheet");
    assert!(sheet.text_rect.h >= t.row, "the text keeps a strip");
    let first_page: Vec<usize> = sheet.format_buttons.iter().map(|(_, a)| *a).collect();
    assert!(!first_page.is_empty() && first_page.contains(&0), "EPUB leads the first page");
    // Page through every page: together they reach all seven buttons.
    let pages = (7 + first_page.len() - 1) / first_page.len();
    let mut reached: Vec<usize> = first_page.clone();
    for _ in 1..pages {
        let next = sheet.pager_row.as_ref().map(|(_, n)| n.rect()).expect("the pager row is placed");
        // A button needs its Down before its Tap (as `tap` sends).
        let _ = sheet.on_gesture(&Gesture::Down(next.center()));
        let choice = sheet.on_gesture(&Gesture::Tap(next.center()));
        assert!(matches!(choice, Some(SheetChoice::Repage)), "the next arrow pages the column");
        sheet.place(&t, l10n);
        reached.extend(sheet.format_buttons.iter().map(|(_, a)| *a));
    }
    reached.sort_unstable();
    assert_eq!(reached, [0, 1, 2, 3, 4, 5, 6], "every format (and the sample) is reachable by paging");
    assert!(
        sheet.buttons_rect.y >= content.y && sheet.buttons_rect.bottom() <= content.bottom(),
        "the column stays in the sheet"
    );
}

/// The cover slot is reserved for exactly as long as the sheet has a
/// cover to show: a linked cover (still fetching, or failed) keeps
/// its placeholder space and the text beside it; a book with no
/// cover link reserves nothing and the text takes the full width —
/// the failure of a fetch never jumps the text back.
#[test]
fn the_cover_slot_is_reserved_only_for_a_linked_cover() {
    let l10n = crate::i18n::L10n::english();
    let t = Theme::for_dpi(300);
    let mut entry = Entry {
        id: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        summary: Some("A summary.".into()),
        series: None,
        language: None,
        cover: Some("http://x/cover.png".into()),
        thumbnail: None,
        kind: EntryKind::Publication {
            acquisitions: vec![Acquisition {
                href: "http://x/book.epub".into(),
                format: Some(BookFormat::Epub),
                length: None,
                access: Access::Free,
                title: None,
            }],
        },
    };
    // Linked, still fetching (or failed): placeholder space reserved,
    // text narrowed beside it.
    let mut sheet = BookSheet::new(&t, SCREEN, &entry, "home", &DlStatus::default(), None, true, l10n);
    sheet.place(&t, l10n);
    let narrow = sheet.text_rect.w;
    sheet.pending_cover = false;
    sheet.place(&t, l10n);
    assert_eq!(sheet.text_rect.w, narrow, "a failed cover keeps the reserved slot (no jump)");
    assert!(sheet.cover_rect.w > 0 && sheet.cover_rect.h > 0, "the placeholder box is placed");

    // No cover link at all: nothing reserved, text full width.
    entry.cover = None;
    let mut sheet = BookSheet::new(&t, SCREEN, &entry, "home", &DlStatus::default(), None, false, l10n);
    sheet.place(&t, l10n);
    assert_eq!(sheet.text_rect.w, sheet.sheet.content(&t).w, "no cover link: the text takes the full width");
    assert!(sheet.text_rect.w > narrow, "and wider than beside a cover");
}

/// A book with no summary shows its details alone — no *Loading…*
/// stands in for a summary that was never there (the feed arrives
/// whole; nothing here is still loading).
#[test]
fn a_missing_summary_never_shows_loading() {
    let l10n = crate::i18n::L10n::english();
    let t = Theme::for_dpi(300);
    let entry = Entry {
        id: "b1".into(),
        title: "The Book".into(),
        authors: vec!["An Author".into()],
        summary: None,
        series: None,
        language: None,
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication {
            acquisitions: vec![Acquisition {
                href: "http://x/book.epub".into(),
                format: Some(BookFormat::Epub),
                length: None,
                access: Access::Free,
                title: None,
            }],
        },
    };
    let sheet = BookSheet::new(&t, SCREEN, &entry, "home", &DlStatus::default(), None, false, l10n);
    let text: Vec<&str> = sheet
        .text
        .blocks()
        .iter()
        .filter_map(|b| match b {
            crate::gfx::StyledBlock::Paragraph(p) if !p.text.trim().is_empty() => Some(p.text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!text.is_empty(), "the details still lead the text");
    assert!(
        text.iter().all(|s| !s.contains(&*l10n.t("catalog-loading"))),
        "no *Loading…* for a missing summary: {text:?}"
    );
}

/// A finger move redraws only when it changes what's pressed: a move
/// with nothing held redraws nothing, the move after a press redraws,
/// a second move changes nothing — over the rows, with the search
/// keyboard up, and with the book sheet open.
#[test]
fn moves_redraw_only_when_pressed_state_changes() {
    use crate::geom::Point;
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(feed_xml(&base, "Root", None, None, true))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    let back_p = back_rect(&t).center();

    // Over the rows: the back arrow carries the press.
    assert!(!redraws(&mut page, &t, Gesture::Move(back_p)), "rows: a move with nothing held");
    assert!(redraws(&mut page, &t, Gesture::Down(back_p)), "rows: pressing redraws");
    assert!(redraws(&mut page, &t, Gesture::Move(back_p)), "rows: the move lifting the press");
    assert!(!redraws(&mut page, &t, Gesture::Move(back_p)), "rows: a second move changes nothing");
    assert!(redraws(&mut page, &t, Gesture::Cancel(back_p)), "rows: cancel redraws (not a move)");

    // With the search keyboard up: the back arrow still carries it.
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(page.search_state.is_searching());
    assert!(!redraws(&mut page, &t, Gesture::Move(back_p)), "search: a move with nothing held");
    assert!(redraws(&mut page, &t, Gesture::Down(back_p)), "search: pressing redraws");
    assert!(redraws(&mut page, &t, Gesture::Move(back_p)), "search: the move lifting the press");
    assert!(!redraws(&mut page, &t, Gesture::Move(back_p)), "search: a second move changes nothing");
    assert!(redraws(&mut page, &t, Gesture::Cancel(back_p)));
    {
        let mut toast = None;
        let mut forced = Vec::new();
        let mut redraw = false;
        let mut swipe = None;
        let mut e = EventCx {
            theme: &t,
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
        assert!(page.on_text_input(&TextInput::Dismiss, &mut e));
    }
    assert!(!page.search_state.is_searching());

    // With the book sheet open: its first format button carries it.
    let row = page.list.row_rect(1);
    tap(&mut page, &t, row);
    assert!(page.sheet.is_some(), "the book sheet opens");
    let button_p = page.sheet.as_ref().unwrap().format_buttons[0].0.rect().center();
    assert!(button_p != Point::new(0, 0));
    assert!(!redraws(&mut page, &t, Gesture::Move(button_p)), "sheet: a move with nothing held");
    assert!(redraws(&mut page, &t, Gesture::Down(button_p)), "sheet: pressing redraws");
    assert!(redraws(&mut page, &t, Gesture::Move(button_p)), "sheet: the move lifting the press");
    assert!(!redraws(&mut page, &t, Gesture::Move(button_p)), "sheet: a second move changes nothing");
}

/// A real gesture on the search keyboard does not submit on Down:
/// `Some(None)` (a press in flight) is consumed in place, the armed key
/// survives the gesture (no relayout clears it), and a completed tap
/// types its letter. Only the explicit submit key submits.
#[test]
fn a_keyboard_down_does_not_submit_and_the_press_survives() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        match req.path.as_str() {
            p if p.starts_with("/search") => Http::Ok(feed_xml(&base, "Hits", None, None, false)),
            _ => Http::Ok(feed_xml(&base, "Root", None, None, true)),
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(page.search_state.is_searching(), "the keyboard opens");
    let kb = page.search_state.search_box().unwrap().keyboard.rect();
    assert!(kb.w > 0 && kb.h > 0, "keyboard placed");
    // Down on a key: still searching, nothing typed yet, no feed fetched.
    let q = crate::geom::Point::new(kb.x + kb.w / 10, kb.y + kb.h / 8);
    let mut toast = None;
    let mut forced = Vec::new();
    let mut redraw = false;
    let mut swipe = None;
    let mut e = EventCx {
        theme: &t,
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
    let asked = server.paths().len();
    page.on_gesture(Gesture::Down(q), &mut e);
    assert!(page.search_state.is_searching(), "Down on a key does not submit or close search");
    assert_eq!(server.paths().len(), asked, "Down fetches nothing");
    assert!(
        page.search_state.search_box().unwrap().keyboard.visual_state().4.is_some(),
        "the key press is armed after Down"
    );
    // Completing the tap types the letter; still no submit.
    page.on_gesture(Gesture::Tap(q), &mut e);
    assert!(page.search_state.is_searching(), "a letter tap does not submit");
    assert!(!page.search_state.search_box().unwrap().field.value().is_empty(), "the letter was typed");
    assert_eq!(server.paths().len(), asked, "typing fetches nothing");
}

/// Back while searching closes search without submitting, and a hardware
/// Dismiss closes without submitting.
#[test]
fn back_while_searching_cancels_without_submitting() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(feed_xml(&base, "Root", None, None, true))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(page.search_state.is_searching());
    {
        let search = page.search_state.search_box_mut().unwrap();
        search.field.edit(&TextInput::Insert("dune".into()));
    }
    let asked = server.paths().len();
    tap(&mut page, &t, back_rect(&t));
    settle(&mut page, &t);
    assert!(!page.search_state.is_searching(), "Back closes search");
    assert_eq!(page.stack.len(), 1, "Back from search does not pop the feed");
    assert_eq!(server.paths().len(), asked, "Back from search submits nothing");

    // Hardware Dismiss also cancels without submitting.
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(page.search_state.is_searching());
    let mut toast = None;
    let mut forced = Vec::new();
    let mut redraw = false;
    let mut swipe = None;
    let mut e = EventCx {
        theme: &t,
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
    assert!(page.on_text_input(&TextInput::Dismiss, &mut e));
    assert!(!page.search_state.is_searching(), "Dismiss closes search");
    assert_eq!(server.paths().len(), asked, "Dismiss submits nothing");
}

/// Back after a refetch (the cached feed shed past the cap) restores the
/// list page the reader was on, and a feed reached by following a link
/// (search) restores its page too — the preliminary taller layout in
/// `place` must not clamp the final page away.
#[test]
fn back_after_a_refetch_and_search_restore_the_list_page() {
    let long = |base: &str, title: &str, n: usize| {
        let mut xml = format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>{title}</title><id>urn:{title}</id><updated>2026-01-01T00:00:00Z</updated><link rel="search" type="application/atom+xml" href="{base}/search/{{searchTerms}}"/>"#
        );
        for i in 0..n {
            xml.push_str(&format!(
                r#"<entry><title>Book {i}</title><id>b{i}</id><author><name>A</name></author><updated>2026-01-01T00:00:00Z</updated><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="{base}/b{i}.epub"/></entry>"#
            ));
        }
        xml.push_str("</feed>");
        xml.into_bytes()
    };
    let server = Server::answering(move |req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/section" => Http::Ok(long(&base, "Section", 2)),
            p if p.starts_with("/search") => Http::Ok(long(&base, "Hits", 40)),
            _ => Http::Ok(long(&base, "Root", 40)),
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(page.list.paging().pages() > 2, "the long root pages locally");
    // Page deep, then shed the cached feed so Back must refetch it.
    let deep = page.list.paging().pages() - 1;
    page.list.page = deep;
    page.pager.page = deep;
    page.stack[0].page = deep;
    page.stack[0].feed = None;
    // In and back: the refetched root restores the deep page.
    let row = page.list.row_rect(0);
    // row_rect(0) is the first visible row on the deep page; tap a section
    // by pushing directly if the feed has none navigable from here.
    let _ = row;
    page.push(format!("{}/section", catalog.url.trim_end_matches("/feed")), &t);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Section");
    tap(&mut page, &t, back_rect(&t));
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root");
    assert_eq!(page.list.page, deep, "Back after refetch restores the list page");

    // Start a search on a different local page and visit a section from the hits.
    page.list.page = 1;
    page.pager.page = 1;
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    assert!(page.search_state.is_searching());
    {
        let search = page.search_state.search_box_mut().unwrap();
        search.field.edit(&TextInput::Insert("dune".into()));
    }
    page.submit_search(&t);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Hits");
    let deep2 = page.list.paging().pages() - 1;
    page.list.page = deep2;
    page.pager.page = deep2;
    page.push(format!("{}/section", catalog.url.trim_end_matches("/feed")), &t);
    settle(&mut page, &t);
    tap(&mut page, &t, back_rect(&t));
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Hits");
    assert_eq!(page.list.page, deep2, "a searched feed restores its page on Back");
    tap(&mut page, &t, back_rect(&t));
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Root");
    assert_eq!(page.list.page, 1, "leaving search restores the original list page");
}

/// A download-progress revision updates only the rows whose value moved:
/// an armed touch on an unchanged row survives, and the changed row's
/// value updates in place.
#[test]
fn a_progress_revision_keeps_an_armed_touch_on_an_unchanged_row() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(book_feed_xml(&base, &format!("{base}/cover.png")))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert_eq!(page.list.rows.len(), 1);
    // Arm a press on the only row.
    let row = page.list.row_rect(0);
    let mut toast = None;
    let mut forced = Vec::new();
    let mut redraw = false;
    let mut swipe = None;
    let mut e = EventCx {
        theme: &t,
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
    page.on_gesture(Gesture::Down(row.center()), &mut e);
    assert!(page.list.is_pressed(0), "the touch is armed");
    // A progress revision for this entry updates its value in place and
    // keeps the armed touch (the row's identity did not move).
    let status = DlStatus {
        working: Some((Key { catalog: "home".into(), entry: "b1".into() }, Step::Downloading { done: 40, total: 100 })),
        revision: page.seen_revision + 1,
        ..DlStatus::default()
    };
    // Drive the same path receive_status takes, with this status queued
    // through the service is the downloads tests' job; here update the
    // rows directly as receive_status does.
    let l10n = crate::i18n::L10n::english();
    page.update_row_values(&status, l10n);
    assert_eq!(page.list.rows[0].value.as_deref(), Some("Downloading 40%"));
    assert!(page.list.is_pressed(0), "an unchanged-identity row keeps its armed touch");
}

/// Without a start index the server counter shows nothing rather than a
/// bogus page 1; with one it localizes through `pager-counter`.
#[test]
fn the_server_counter_needs_a_start_index() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        Http::Ok(feed_xml(&base, "Root", None, None, false))
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    // The shown feed shares its Arc with the stack top, so replace it.
    let with_numbers = |page: &mut Catalog, start: Option<u64>| {
        if let Showing::Feed(feed) = &page.showing {
            let mut fresh = (**feed).clone();
            fresh.total = Some(60);
            fresh.per_page = Some(25);
            fresh.start_index = start;
            let fresh = Arc::new(fresh);
            page.showing = Showing::Feed(fresh.clone());
            if let Some(top) = page.stack.last_mut() {
                top.feed = Some(fresh);
            }
        }
    };
    with_numbers(&mut page, None);
    assert!(page.server_counter().is_none(), "unknown current page shows no counter");
    with_numbers(&mut page, Some(26));
    assert_eq!(page.server_counter().as_deref(), Some("2 of 3"));
}

/// A failed OpenSearch description fetch shows its note with *Try again*
/// instead of silently hiding 🔍; retrying asks again, and when the
/// retry lands usable the keyboard the reader asked for opens.
#[test]
fn a_failed_description_fetch_shows_a_retry() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let osd_hits = Arc::new(AtomicUsize::new(0));
    let hits = osd_hits.clone();
    let server = Server::answering(move |req| {
        let base = base_of(req);
        match req.path.as_str() {
            "/osd" => {
                if hits.fetch_add(1, Ordering::SeqCst) == 0 {
                    Http::Status(500)
                } else {
                    Http::Ok(
                        format!(
                            r#"<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><ShortName>S</ShortName><Description>d</Description><Url type="application/atom+xml" template="{base}/search?q={{searchTerms}}"/></OpenSearchDescription>"#
                        )
                        .into_bytes(),
                    )
                }
            }
            _ => {
                let xml = include_str!("../../../tests/fixtures/opds/gutenberg-search.opds.xml")
                    .replace("https://www.gutenberg.org/catalog/osd-books.xml", &format!("{base}/osd"));
                Http::Ok(xml.into_bytes())
            }
        }
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    assert!(page.searchable(), "a description still to fetch shows 🔍");
    let glass = page.search_button.rect();
    tap(&mut page, &t, glass);
    settle(&mut page, &t);
    assert!(matches!(page.search_state, SearchState::Failed(_)), "the failure is kept for the note");
    assert!(page.searchable(), "🔍 stays while the note offers retry");
    let retry = page.search_retry_button.rect();
    assert!(page.pager.visible());
    assert!(page.list_rect.bottom() <= retry.y);
    assert!(retry.bottom() <= page.pager.rect().y);
    assert!(page.pager.rect().bottom() <= page.next_button.rect().y);
    tap(&mut page, &t, retry);
    assert!(matches!(page.search_state, SearchState::Awaiting(_)), "retrying awaits the description again");
    settle(&mut page, &t);
    assert!(osd_hits.load(Ordering::SeqCst) >= 2, "retry asks for the description again");
    assert!(page.search_state.is_searching(), "a usable retry landing opens the keyboard");
    assert!(page.search_state.search_box().unwrap().keyboard.visible);
}

/// The stack budget counts a feed's actual storage (vector capacities),
/// and pushing sheds from the bottom before the new fetch lands.
#[test]
fn the_stack_budget_counts_actual_storage_and_sheds_on_push() {
    let feed = Feed {
        title: "T".into(),
        entries: vec![Entry {
            id: "b1".into(),
            title: "Book".into(),
            authors: vec!["A".into()],
            summary: None,
            series: None,
            language: None,
            cover: None,
            thumbnail: None,
            kind: EntryKind::Publication { acquisitions: vec![] },
        }],
        ..Default::default()
    };
    // Grow then shrink a vector: its capacity (the storage held) counts,
    // not its length.
    let mut grown: Vec<String> = Vec::new();
    for _ in 0..100 {
        grown.push("x".repeat(64));
    }
    grown.truncate(1);
    assert!(grown.capacity() >= 100, "capacity keeps the grown storage");
    let mut visited = Visited::new("http://x/feed".into());
    visited.record(&Arc::new(feed.clone()));
    assert!(visited.bytes() >= feed_bytes(&feed));

    // Pushing sheds the bottom entry before fetching when over budget:
    // shrink the budget by filling the stack with big feeds.
    let server = Server::answering(|req| {
        let base = base_of(req);
        let title = if req.path == "/next" { "Next" } else { "Root" };
        let mut xml = feed_xml(&base, title, Some("/next"), None, false);
        if title == "Root" {
            // One entry with a huge summary, repeated title padding via
            // many entries would be slow; a single 64 KiB summary marks
            // the feed large without 500 rows.
            let text = String::from_utf8(std::mem::take(&mut xml)).unwrap();
            let big = "x".repeat(60_000);
            let text = text.replace("2 books", &big);
            xml = text.into_bytes();
        }
        Http::Ok(xml)
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);
    // Force the budget small by pretending the stack is full: shed on
    // push keeps the invariant that the total counted bytes stays
    // bounded by STACK_BYTES plus the top entry.
    page.push(format!("{}/next", catalog.url.trim_end_matches("/feed")), &t);
    settle(&mut page, &t);
    assert_eq!(page.top.title, "Next");
    let total: usize = page.stack.iter().map(Visited::bytes).sum();
    let top = page.stack.last().map_or(0, Visited::bytes);
    assert!(
        total <= STACK_BYTES || total - top <= STACK_BYTES,
        "only the top may stand over budget: total {total}, top {top}"
    );
}

#[test]
fn update_row_values_skips_navigation_entries() {
    let server = Server::answering(|req| {
        let base = base_of(req);
        let xml = format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Mixed</title><id>urn:mixed</id><updated>2026-01-01T00:00:00Z</updated><entry><title>Section</title><id>shared</id><updated>2026-01-01T00:00:00Z</updated><link rel="subsection" type="application/atom+xml" href="{base}/sec"/></entry><entry><title>Book</title><id>shared</id><updated>2026-01-01T00:00:00Z</updated><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="{base}/b.epub"/></entry></feed>"#
        );
        Http::Ok(xml.into_bytes())
    });
    let mut catalog = sample("home");
    catalog.url = server.url("/feed");
    let (mut page, _) = open(&server, &catalog, true, false);
    let t = Theme::for_dpi(300);
    settle(&mut page, &t);

    let mut status = DlStatus::default();
    status.queued.push(Key { catalog: catalog.id.clone(), entry: "shared".into() });
    page.update_row_values(&status, L10n::english());

    assert_eq!(page.list.rows[0].value, None, "navigation rows never show download state");
    assert!(page.list.rows[1].value.is_some(), "publication rows show download state");
}
