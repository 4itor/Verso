use super::*;
use crate::net::tests::{Reply, Server};
use crate::sync::Server as _;
use serde_json::json;

fn config(preset: Preset, address: &str) -> Config {
    Config { preset, address: address.into(), username: "reader".into(), key: "5f4dcc3b".into(), ..Config::default() }
}
fn kosync(server: &Server) -> Kosync {
    Kosync::new(&config(Preset::Other, &server.base), "KINDLE")
}
fn json(status: u16, body: &str) -> Reply {
    Reply::Answer(status, String::new(), body.as_bytes().to_vec())
}
fn local(position: &str, progress: u32) -> Local {
    Local { position: Position(position.into()), progress, at: 5 }
}

#[test]
fn a_push_sends_the_login_and_the_record() {
    let server = Server::answering(|r| match r.method.as_str() {
        "PUT" => json(200, r#"{"document":"abc","timestamp":1700}"#),
        _ => Reply::Status(404),
    });
    assert_eq!(
        kosync(&server).push(&Key("abc".into()), &local("/body/DocFragment[3]/p[2]/text().0", 6234), None),
        Ok(Some(1700))
    );
    let put = server.request(0);
    assert_eq!((put.method.as_str(), put.path.as_str()), ("PUT", "/syncs/progress"));
    let headers = ["x-auth-user", "x-auth-key", "accept", "content-type"].map(|h| put.header(h).unwrap_or_default());
    assert_eq!(headers, ["reader", "5f4dcc3b", "application/vnd.koreader.v1+json", "application/json"]);
    let body: Value = serde_json::from_str(&put.body).unwrap();
    let want = serde_json::json!({
        "document": "abc",
        "progress": "/body/DocFragment[3]/p[2]/text().0",
        "percentage": 0.6234,
        "device": "Verso",
        "device_id": "KINDLE",
    });
    assert_eq!(body, want);
}

/// Book details go in a KOReader-style `metadata` object, leaving out blank fields.
#[test]
fn a_push_with_details_sends_their_non_empty_fields() {
    let server = Server::answering(|_| json(200, r#"{"timestamp":1}"#));
    let details =
        Details { filename: "Dune.epub".into(), title: "Dune".into(), authors: " ".into(), language: "en".into() };
    kosync(&server).push(&Key("abc".into()), &local("/a", 100), Some(&details)).unwrap();
    let body: Value = serde_json::from_str(&server.request(0).body).unwrap();
    assert_eq!(body["metadata"], serde_json::json!({"filename": "Dune.epub", "title": "Dune", "language": "en"}));
}

#[test]
fn a_push_without_a_timestamp_reads_it_back() {
    let server = Server::answering(|r| match r.method.as_str() {
        "PUT" => json(202, ""),
        _ => json(200, r#"{"progress":"/a","percentage":0.1,"device":"Verso","device_id":"KINDLE","timestamp":42}"#),
    });
    assert_eq!(kosync(&server).push(&Key("abc".into()), &local("/a", 1000), None), Ok(Some(42)));
    assert_eq!(server.paths(), ["/syncs/progress", "/syncs/progress/abc"]);

    // Komga: an empty answer, and no timestamp in the record either.
    let komga = Server::answering(|r| match r.method.as_str() {
        "PUT" => json(200, ""),
        _ => json(200, r#"{"progress":"/a","percentage":0.1,"device":"Verso","device_id":"KINDLE"}"#),
    });
    assert_eq!(kosync(&komga).push(&Key("abc".into()), &local("/a", 1000), None), Ok(None));
}

#[test]
fn a_pull_reads_the_record_or_nothing() {
    let server = Server::answering(|r| match r.path.as_str() {
        "/syncs/progress/full" => json(
            200,
            r#"{"document":"full","progress":"/body/p[9]","percentage":0.62,"device":"KOReader","device_name":"Phone","device_id":"PHONE","timestamp":1700}"#,
        ),
        "/syncs/progress/kind" => json(200, r#"{"percentage":"0.5","device":"web","device_id":"W","timestamp":9}"#),
        "/syncs/progress/empty" => json(200, "{}"),
        // Kavita's record for a book nobody has read.
        "/syncs/progress/unread" => json(200, r#"{"percentage":0,"device_id":"K","timestamp":-62135596800}"#),
        // Komga's record, and a time that isn't one.
        "/syncs/progress/komga" => json(
            200,
            r#"{"document":"komga","percentage":0.56457144,"progress":"/body/DocFragment[36].0","device":"m3quew","device_id":"W"}"#,
        ),
        "/syncs/progress/odd" => json(200, r#"{"percentage":0.5,"device_id":"W","timestamp":"now"}"#),
        _ => Reply::Status(404),
    });
    let k = kosync(&server);
    let pull = |key: &str| k.pull(&Key(key.into()));
    let full = Remote {
        position: Some(Position("/body/p[9]".into())),
        percent: Some(0.62),
        device: "Phone".into(),
        device_id: "PHONE".into(),
        timestamp: 1700,
        ..Default::default()
    };
    assert_eq!(pull("full"), Ok(Some(full)));
    // A percentage alone, and the device's kind when it has no name.
    let kind = Remote {
        position: None,
        percent: Some(0.5),
        device: "web".into(),
        device_id: "W".into(),
        timestamp: 9,
        ..Default::default()
    };
    assert_eq!(pull("kind"), Ok(Some(kind)));
    assert_eq!(pull("empty"), Ok(None));
    let unread = pull("unread").unwrap().unwrap();
    assert_eq!((unread.percent, unread.timestamp), (Some(0.0), 0), "a negative time is 0");
    let komga = pull("komga").unwrap().unwrap();
    assert_eq!((komga.position, komga.undated), (Some(Position("/body/DocFragment[36].0".into())), true));
    assert_eq!(pull("odd"), Err(SyncError::Unreadable));
    assert_eq!(pull("missing"), Ok(None));
    let headers = server.request(0);
    assert_eq!((headers.header("x-auth-user"), headers.header("x-auth-key")), (Some("reader"), Some("5f4dcc3b")));
}

#[test]
fn paged_positions_are_koreader_pages() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("PUT", _) => json(200, r#"{"timestamp":1}"#),
        (_, "/syncs/progress/text") => json(200, r#"{"progress":"5","device_id":"P","timestamp":2}"#),
        (_, "/syncs/progress/number") => json(200, r#"{"progress":12,"device_id":"P","timestamp":2}"#),
        _ => json(200, r#"{"progress":"0","percentage":0.25,"device_id":"P","timestamp":2}"#),
    });
    let k = kosync(&server);
    // Verso's page 4 (0-based, any part of it) is KOReader's page 5.
    k.push(&Key("a".into()), &local("pdf:4.2", 500), None).unwrap();
    let body: Value = serde_json::from_str(&server.request(0).body).unwrap();
    assert_eq!(body["progress"], "5");
    let position = |key: &str| k.pull(&Key(key.into())).unwrap().unwrap().position.map(|p| p.0);
    assert_eq!(position("text").as_deref(), Some("pdf:4"));
    assert_eq!(position("number").as_deref(), Some("pdf:11"));
    // No page 0: only the percentage is left.
    assert_eq!(position("zero"), None);
}

#[test]
fn statuses_map_to_errors() {
    let server = Server::answering(|r| match r.header("x-auth-user").unwrap_or_default() {
        "busy" => Reply::Answer(429, "Retry-After: 30\r\n".into(), Vec::new()),
        "busy-date" => Reply::Answer(429, "Retry-After: Wed, 21 Oct 2026 07:28:00 GMT\r\n".into(), Vec::new()),
        "wrong" => json(401, r#"{"code":2001,"message":"Unauthorized"}"#),
        "banned" => Reply::Status(403),
        "broken" => Reply::Status(500),
        "garbled" => json(200, "<html>"),
        _ => json(200, r#"{"authorized":"OK"}"#),
    });
    for (user, want) in [
        ("reader", Ok(())),
        ("wrong", Err(SyncError::Unauthorized)),
        ("banned", Err(SyncError::Forbidden)),
        ("busy", Err(SyncError::TooManyRequests { retry_after: Some(30) })),
        ("busy-date", Err(SyncError::TooManyRequests { retry_after: None })),
        ("broken", Err(SyncError::Status(500))),
        // A website's page for every path, as BookOrbit's address under Other.
        ("garbled", Err(SyncError::NotSyncServer)),
    ] {
        let mut settings = config(Preset::Other, &server.base);
        settings.username = user.into();
        assert_eq!(Kosync::new(&settings, "KINDLE").check(), want, "{user}");
    }
    assert!(server.paths().iter().all(|p| p == "/users/auth"), "{:?}", server.paths());
    let mut settings = config(Preset::Other, &server.base);
    settings.username = "garbled".into();
    assert_eq!(Kosync::new(&settings, "KINDLE").pull(&Key("a".into())), Err(SyncError::Unreadable));
    // Nothing listening.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let nobody = Kosync::new(&config(Preset::Other, &format!("http://{closed}")), "KINDLE");
    assert!(matches!(nobody.check(), Err(SyncError::Network(_))), "{:?}", nobody.check());
}

/// The login headers never follow a redirect: ureq would strip only
/// `Authorization`, so a 3xx is an error status instead.
#[test]
fn a_redirect_is_a_status_and_not_followed() {
    let elsewhere = Server::answering(|_| json(200, r#"{"authorized":"OK"}"#));
    let to = elsewhere.url("/users/auth");
    let server = Server::answering(move |_| Reply::Redirect(to.clone()));
    let k = kosync(&server);
    assert_eq!(k.check(), Err(SyncError::Status(302)));
    assert_eq!(k.push(&Key("abc".into()), &local("/a", 100), None), Err(SyncError::Status(302)));
    assert_eq!(server.paths().len(), 2);
    assert!(elsewhere.paths().is_empty(), "{:?}", elsewhere.paths());
}

#[test]
fn presets_choose_the_root() {
    let server = Server::answering(|_| json(200, r#"{"authorized":"OK"}"#));
    // BookOrbit serves kosync under its address, with or without a slash.
    let bookorbit = Kosync::new(&config(Preset::BookOrbit, &format!(" {}/ ", server.base)), "KINDLE");
    assert_eq!(bookorbit.check(), Ok(()));
    assert_eq!(server.paths(), ["/api/v1/koreader/users/auth"]);
    assert_eq!(base(&config(Preset::Koreader, "https://ignored.example")), "https://sync.koreader.rocks");
    assert_eq!(base(&config(Preset::Readest, "https://ignored.example")), "https://web.readest.com/api/crosspoint");
    assert_eq!(base(&config(Preset::Other, "https://sync.example/kosync/")), "https://sync.example/kosync");
}

/// The shared login and Readest's separate login stay apart: switching
/// presets never sends Readest's key elsewhere nor the shared login to
/// Readest.
#[test]
fn the_readest_login_is_used_only_under_readest() {
    let config = Config {
        preset: Preset::BookOrbit,
        address: "https://sync.example".into(),
        username: "shared-user".into(),
        key: "shared-key".into(),
        readest: crate::sync::ReadestLogin {
            username: "reader@example.com".into(),
            key: "readest-key".into(),
            key_id: "key-id".into(),
        },
        ..Config::default()
    };
    for preset in [Preset::BookOrbit, Preset::Koreader, Preset::CrossPoint, Preset::Other] {
        let switched = Config { preset, ..config.clone() };
        let k = Kosync::new(&switched, "KINDLE");
        let headers = k.headers();
        assert_eq!(
            (headers[1], headers[2]),
            (("x-auth-user", "shared-user"), ("x-auth-key", "shared-key")),
            "{preset:?}"
        );
    }
    let readest = Config { preset: Preset::Readest, ..config.clone() };
    let k = Kosync::new(&readest, "KINDLE");
    let headers = k.headers();
    assert_eq!((headers[1], headers[2]), (("x-auth-user", "reader@example.com"), ("x-auth-key", "readest-key")));
    // Neither login signs the other's preset in.
    let shared_only = Config { preset: Preset::Readest, readest: Default::default(), ..config.clone() };
    assert!(!shared_only.has_login());
    let readest_only = Config { username: String::new(), key: String::new(), ..config };
    assert!(!Config { preset: Preset::BookOrbit, ..readest_only.clone() }.has_login());
    assert!(Config { preset: Preset::Readest, ..readest_only }.has_login());
}

#[test]
fn only_an_http_address_allows_plain_http() {
    let server = Server::answering(|_| Reply::Redirect("http://127.0.0.1:9/users/auth".into()));
    // An https address whose server sends us to plain HTTP: the client is
    // the same strict one, so it never makes a plain request.
    let mut strict = Kosync::new(&config(Preset::Other, "HTTPS://sync.example"), "KINDLE");
    strict.base = server.base.clone();
    assert!(matches!(strict.check(), Err(SyncError::Network(e)) if e.contains("not HTTPS")));
    assert!(server.paths().is_empty());
    assert!(is_plain_http("HTTP://sync.example") && !is_plain_http("https://sync.example"));
}

fn clipping() -> Item {
    Item::Upsert {
        id: "verso-0123456789abcdef".into(),
        spine: 2,
        start: String::new(),
        text: "A quote".into(),
        note: None,
        color: "yellow".into(),
        chapter: "Chapter".into(),
        created_at: 1_700_000_000,
        start_offset: None,
        end_offset: None,
    }
}

#[test]
fn clippings_put_the_batch_under_the_book_and_return_accepted() {
    let server = Server::answering(|r| match r.method.as_str() {
        "PUT" => json(200, r#"{"until":1700,"accepted":2}"#),
        _ => Reply::Status(404),
    });
    let items = vec![clipping(), Item::removal("verso-old")];
    assert_eq!(kosync(&server).send_clippings(&Key("abc123".into()), &items), Ok(2));
    let put = server.request(0);
    assert_eq!((put.method.as_str(), put.path.as_str()), ("PUT", "/api/v1/clippings/abc123"));
    assert_eq!(
        (put.header("x-auth-user").unwrap_or_default(), put.header("x-auth-key").unwrap_or_default()),
        ("reader", "5f4dcc3b")
    );
    let body: Value = serde_json::from_str(&put.body).unwrap();
    assert_eq!(
        body,
        json!({"items": [
            {"id":"verso-0123456789abcdef","spine":2,"text":"A quote","note":null,"color":"yellow","chapter":"Chapter","created_at":1700000000},
            {"id":"verso-old","deleted":1},
        ]})
    );
}

#[test]
fn clippings_statuses_map_and_a_2xx_without_accepted_is_unreadable() {
    let server = Server::answering(|r| match r.header("x-auth-user").unwrap_or_default() {
        "wrong" => Reply::Status(401),
        "banned" => json(403, r#"{"code":2003,"message":"Invalid request"}"#),
        "busy" => Reply::Answer(429, "Retry-After: 30\r\n".into(), Vec::new()),
        "missing" => Reply::Status(404),
        "garbled" => json(200, "<html>"),
        "short" => json(200, r#"{"until":1700}"#),
        _ => json(202, r#"{"until":1700,"accepted":1}"#),
    });
    let items = vec![clipping()];
    for (user, want) in [
        ("reader", Ok(1)),
        ("wrong", Err(SyncError::Unauthorized)),
        ("banned", Err(SyncError::Forbidden)),
        ("busy", Err(SyncError::TooManyRequests { retry_after: Some(30) })),
        ("missing", Err(SyncError::Status(404))),
        ("garbled", Err(SyncError::Unreadable)),
        ("short", Err(SyncError::Unreadable)),
    ] {
        let mut settings = config(Preset::Other, &server.base);
        settings.username = user.into();
        assert_eq!(Kosync::new(&settings, "KINDLE").send_clippings(&Key("abc".into()), &items), want, "{user}");
    }
    assert!(server.paths().iter().all(|p| p == "/api/v1/clippings/abc"), "{:?}", server.paths());
    assert_eq!(refusal_code(br#"{"code":2003,"message":"Invalid request"}"#), Some(2003));
    assert_eq!(refusal_code(br#"{"code":"reader"}"#), None, "only a number is logged");
}

/// A server with no clippings override answers 404 from the trait default.
#[test]
fn the_default_send_clippings_answers_404() {
    struct NoClippings;
    impl crate::sync::Server for NoClippings {
        fn book_key(&self, _path: &Path) -> std::io::Result<Key> {
            Err(std::io::Error::other("unused"))
        }
        fn pull(&self, _key: &Key) -> Result<Option<Remote>, SyncError> {
            Ok(None)
        }
        fn push(&self, _key: &Key, _local: &Local, _details: Option<&Details>) -> Result<Option<u64>, SyncError> {
            Err(SyncError::Off)
        }
        fn check(&self) -> Result<(), SyncError> {
            Ok(())
        }
    }
    assert_eq!(NoClippings.send_clippings(&Key("abc".into()), &[clipping()]), Err(SyncError::Status(404)));
}
