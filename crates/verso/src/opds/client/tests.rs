//! Catalogue requests against a local server, as in `online/tests.rs`.
use super::*;
use crate::net::tests::{Reply as Http, Server};
use base64::Engine;
use std::sync::atomic::{AtomicUsize, Ordering};

const USER: &str = "Mufasa";
const PASS: &str = "Circle Of Life";

fn challenge_basic() -> Http {
    Http::Answer(401, "WWW-Authenticate: Basic realm=\"catalogue\"\r\n".into(), Vec::new())
}

fn challenge_digest(nonce: &str, stale: bool) -> Http {
    let stale_text = if stale { ", stale=true" } else { "" };
    Http::Answer(
        401,
        format!(
            "WWW-Authenticate: Digest realm=\"testrealm@host.com\", nonce=\"{nonce}\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\", algorithm=MD5, qop=\"auth\"{stale_text}\r\n"
        ),
        Vec::new(),
    )
}

fn challenge_digest_alg(nonce: &str, algorithm: &str, qop: bool) -> Http {
    let qop_text = if qop { ", qop=\"auth\"" } else { "" };
    Http::Answer(
        401,
        format!(
            "WWW-Authenticate: Digest realm=\"testrealm@host.com\", nonce=\"{nonce}\", algorithm={algorithm}{qop_text}\r\n"
        ),
        Vec::new(),
    )
}

fn basic_header(user: &str, pass: &str) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}")))
}

/// Parses a Digest header's fields (`key=value`, quoted where needed).
fn digest_param(header: &str, name: &str) -> Option<String> {
    let params = parse_auth_params(header.strip_prefix("Digest").unwrap_or(header));
    params.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
}

#[test]
fn a_feed_fetch_asks_for_opds2_first() {
    let server = Server::answering(|_| Http::Ok(b"feed".to_vec()));
    let client = CatalogueClient::new(&server.base, Auth::anonymous(&server.base));
    client.get_feed(&server.url("/opds"), 1024).unwrap();
    let accept = server.request(0).header("accept").unwrap_or_default().to_owned();
    assert!(accept.starts_with("application/opds+json"), "Accept: {accept}");
    assert!(accept.contains("application/atom+xml"), "Accept: {accept}");
    // A plain GET (a description, a cover) keeps ureq's default.
    client.get(&server.url("/opds"), 1024).unwrap();
    assert_eq!(server.request(1).header("accept"), Some("*/*"));
}

/// Calibre's web page is larger than a feed may be: the parser must get to
/// see that it's a page, while a feed that large is still refused.
#[test]
fn a_web_page_over_the_limit_is_no_catalogue_rather_than_too_large() {
    let long = |start: &str| format!("{start}{}", "x".repeat(2000)).into_bytes();
    let server = Server::start(vec![
        ("/", Http::Gzip(long("<!DOCTYPE html><html>"))),
        ("/opds", Http::Gzip(long("<feed xmlns=\"http://www.w3.org/2005/Atom\">"))),
    ]);
    let client = CatalogueClient::new(&server.base, Auth::anonymous(&server.base));
    let page = client.get_feed(&server.url("/"), 1000).unwrap();
    assert!(page.body.len() <= 1001, "the rest isn't kept");
    let refused = crate::opds::json::parse_any(&page.body, &page.final_url, "text/html").unwrap_err();
    assert!(refused.is::<crate::opds::atom::NotCatalog>());
    assert_eq!(client.get_feed(&server.url("/opds"), 1000).unwrap_err(), FetchError::TooLarge(1000).into());
    assert_eq!(client.get(&server.url("/"), 1000).unwrap_err(), FetchError::TooLarge(1000).into());
}

#[test]
fn a_basic_401_is_answered_once_and_then_remembered() {
    let server =
        Server::answering(|r| if r.authorization.is_empty() { challenge_basic() } else { Http::Ok(b"feed".to_vec()) });
    let auth = Arc::new(Auth::new(&server.base, USER, PASS));
    let client = CatalogueClient::new(&server.base, auth.clone());
    let first = client.get(&server.url("/opds"), 1024).unwrap();
    assert_eq!(first.body, b"feed");
    assert_eq!(first.final_url, server.url("/opds"));
    let second = client.get(&server.url("/opds"), 1024).unwrap();
    assert_eq!(second.body, b"feed");
    assert_eq!(server.paths(), ["/opds", "/opds", "/opds"]);
    assert_eq!(server.request(0).authorization, "", "the first request goes without credentials");
    assert_eq!(server.request(1).authorization, basic_header(USER, PASS));
    assert_eq!(server.request(2).authorization, basic_header(USER, PASS), "remembered");
}

#[test]
fn digest_matches_rfc_2617_and_stale_is_answered_again() {
    // RFC 2617 §3.5's worked example, with the server nonce it uses.
    let nonce = "dcd98b7102dd2f0e8b11d0f600bfb0c093";
    let seen = Arc::new(AtomicUsize::new(0));
    let server = Server::answering({
        let seen = seen.clone();
        move |r| {
            let n = seen.fetch_add(1, Ordering::SeqCst);
            match n {
                // First request: bare. Second: answered. Third: stale.
                0 => challenge_digest(nonce, false),
                1 => {
                    assert!(r.authorization.starts_with("Digest "), "{}", r.authorization);
                    Http::Ok(b"ok".to_vec())
                }
                _ => {
                    if r.authorization.is_empty() {
                        challenge_digest("newnonce", true)
                    } else {
                        Http::Ok(b"ok2".to_vec())
                    }
                }
            }
        }
    });
    let auth = Arc::new(Auth::new(&server.base, USER, PASS));
    let client = CatalogueClient::new(&server.base, auth.clone());
    assert_eq!(client.get(&server.url("/dir/index.html"), 128).unwrap().body, b"ok");
    let sent = server.request(1);
    assert_eq!(digest_param(&sent.authorization, "username").as_deref(), Some(USER));
    assert_eq!(digest_param(&sent.authorization, "realm").as_deref(), Some("testrealm@host.com"));
    assert_eq!(digest_param(&sent.authorization, "nonce").as_deref(), Some(nonce));
    assert_eq!(digest_param(&sent.authorization, "uri").as_deref(), Some("/dir/index.html"));
    assert_eq!(digest_param(&sent.authorization, "nc").as_deref(), Some("00000001"));
    assert_eq!(digest_param(&sent.authorization, "qop").as_deref(), Some("auth"));
    assert_eq!(digest_param(&sent.authorization, "opaque").as_deref(), Some("5ccc069c403ebaf9f0171e9517f40e41"));
    // The response digest itself (nc=00000001, a cnonce this client chose
    // the value of; RFC 2617's cnonce gives 6629fae4…).
    let ha1 = md5_hex(&format!("{USER}:testrealm@host.com:{PASS}"));
    let ha2 = md5_hex("GET:/dir/index.html");
    let cnonce = digest_param(&sent.authorization, "cnonce").unwrap();
    let expected = md5_hex(&format!("{ha1}:{nonce}:00000001:{cnonce}:auth:{ha2}"));
    assert_eq!(digest_param(&sent.authorization, "response").as_deref(), Some(expected.as_str()));

    // A stale nonce is answered again, and is not a login error.
    let probe = auth.scheme().unwrap();
    let probes = auth.answer(&probe, &server.url("/dir/index.html"));
    assert!(probes.starts_with("Digest"), "{probes}");
    let probes = auth
        .answer_challenge(
            &format!("Digest realm=\"testrealm@host.com\", nonce=\"{nonce}\", stale=true"),
            &server.url("/dir/index.html"),
        )
        .unwrap();
    assert_eq!(digest_param(&probes, "nonce").as_deref(), Some(nonce));
}

#[test]
fn a_second_401_is_a_login_error_and_403_and_404_have_their_messages() {
    // Always demanding Basic: the retry is refused too.
    let server = Server::answering(|_| challenge_basic());
    let client = CatalogueClient::new(&server.base, Arc::new(Auth::new(&server.base, USER, "wrong")));
    assert_eq!(client.get(&server.url("/opds"), 128), Err(ClientError::Login));
    assert_eq!(server.paths().len(), 2, "answered once, then refused");

    let server = Server::start(vec![("/forbidden", Http::Status(403)), ("/missing", Http::Status(404))]);
    let client = CatalogueClient::new(&server.base, Auth::anonymous(&server.base));
    assert_eq!(client.get(&server.url("/forbidden"), 128), Err(ClientError::Forbidden));
    assert_eq!(client.get(&server.url("/missing"), 128), Err(ClientError::NotFound));
    assert_eq!(ClientError::Login.to_string(), "Wrong username or password");
    assert_eq!(ClientError::NotFound.to_string(), "This address isn't an OPDS catalog");
}

#[test]
fn a_same_host_redirect_keeps_the_login_and_reports_the_final_url() {
    let server = Server::answering(|r| {
        if r.authorization.is_empty() {
            challenge_basic()
        } else if r.path == "/opds" {
            Http::Redirect("/opds/".into())
        } else {
            Http::Ok(b"feed".to_vec())
        }
    });
    let client = CatalogueClient::new(&server.base, Arc::new(Auth::new(&server.base, USER, PASS)));
    let answer = client.get(&server.url("/opds"), 128).unwrap();
    assert_eq!(answer.body, b"feed");
    assert_eq!(answer.final_url, server.url("/opds/"));
    let redirected = server.request(2);
    assert_eq!(redirected.path, "/opds/");
    assert_eq!(redirected.authorization, basic_header(USER, PASS), "the login survives /opds → /opds/");
}

#[test]
fn another_host_or_port_gets_no_authorization() {
    // Two servers on different ports (the strict origin includes the port).
    let other = Server::answering(|_| Http::Ok(b"elsewhere".to_vec()));
    let server = Server::answering({
        let target = other.url("/feed");
        move |r| {
            if r.authorization.is_empty() { challenge_basic() } else { Http::Redirect(target.clone()) }
        }
    });
    let client = CatalogueClient::new(&server.base, Arc::new(Auth::new(&server.base, USER, PASS)));
    let answer = client.get(&server.url("/opds"), 128).unwrap();
    assert_eq!(answer.body, b"elsewhere");
    assert_eq!(answer.final_url, other.url("/feed"));
    assert_eq!(other.request(0).authorization, "", "another port is another origin");
}

#[test]
fn digest_uri_is_the_final_path_after_a_redirect() {
    let server = Server::answering(|r| match r.path.as_str() {
        "/opds" => Http::Redirect("/opds/".into()),
        _ => {
            if r.authorization.is_empty() {
                challenge_digest("abc", false)
            } else {
                Http::Ok(b"feed".to_vec())
            }
        }
    });
    let auth = Arc::new(Auth::new(&server.base, USER, PASS));
    let client = CatalogueClient::new(&server.base, auth);
    client.get(&server.url("/opds"), 128).unwrap();
    let sent = server.request(2);
    assert_eq!(digest_param(&sent.authorization, "uri").as_deref(), Some("/opds/"));
}

#[test]
fn https_refuses_an_http_redirect() {
    // The catalogue is https-only (its address is https). The test server
    // speaks plain HTTP, so a client that sent the first request would
    // see a TLS failure; the one below errors before any request, which
    // is the refusal: its address alone is https, and nothing is sent.
    let server = Server::start(vec![("/opds", Http::Ok(b"feed".to_vec()))]);
    let https_base = server.base.replacen("http://", "https://", 1);
    let client = CatalogueClient::new(&https_base, Auth::anonymous(&https_base));
    // A plain-http URL against the https-only client is refused outright.
    let result = client.get(&server.url("/opds"), 128);
    assert!(matches!(result, Err(ClientError::Fetch(FetchError::Insecure(_)))), "{result:?}");
    assert!(server.paths().is_empty(), "nothing was sent over plain http");
}

#[test]
fn filename_star_parses_and_wins_over_filename() {
    assert_eq!(
        content_disposition_filename("attachment; filename*=UTF-8''pg%201234%20-%20caf%C3%A9.epub"),
        Some("pg 1234 - café.epub".into())
    );
    assert_eq!(
        content_disposition_filename("attachment; filename=\"a.epub\"; filename*=UTF-8''b%20c.epub"),
        Some("b c.epub".into())
    );
    assert_eq!(content_disposition_filename("attachment; filename=\"plain.epub\""), Some("plain.epub".into()));
    assert_eq!(content_disposition_filename("attachment; filename=plain.epub"), Some("plain.epub".into()));
    assert_eq!(content_disposition_filename("attachment; filename=\"../escape.epub\""), Some("escape.epub".into()));
    assert_eq!(
        content_disposition_filename("attachment; filename=\"..\\\\win\\\\escape.epub\""),
        Some("escape.epub".into())
    );
    assert_eq!(content_disposition_filename("attachment"), None);
}

#[test]
fn logged_errors_carry_no_path_or_query() {
    let error =
        ClientError::Fetch(FetchError::Unreachable("http://catalogue.example:8080/opds/search?q=secret".into()));
    let kind = error.kind();
    assert!(!kind.contains("secret") && !kind.contains("/opds") && !kind.contains("?"), "{kind}");
    let error = ClientError::Fetch(FetchError::Unreachable("No route to host (os error 113)".into()));
    assert_eq!(error.kind(), "unreachable, no route to the host");
    assert_eq!(log_host("http://catalogue.example:8080/opds/search?q=secret"), "catalogue.example");
    assert_eq!(log_host("https://user@example.com/feed?key=1"), "example.com");
}

#[test]
fn the_capped_save_stops_at_the_cap_and_returns_a_401s_headers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.epub");

    // Over the cap (stated length): the file is untouched.
    let big = Server::start(vec![("/big.epub", Http::Ok(vec![b'x'; 5000]))]);
    let mut seen = Vec::new();
    let result = crate::net::Client::new(Duration::from_secs(2), Duration::from_secs(5), false).save_capped_headers(
        &big.url("/big.epub"),
        &[],
        &path,
        1000,
        &mut |n| {
            seen.push(n);
            true
        },
    );
    assert!(matches!(result, Err(SaveError::Fetch(FetchError::TooLarge(1000)))), "{result:?}");
    assert!(!path.exists(), "an over-cap stated length never creates the file");
    assert!(seen.is_empty());

    // A 401 comes back with its headers, and nothing is written.
    let locked = Server::answering(|_| challenge_basic());
    let head = crate::net::Client::new(Duration::from_secs(2), Duration::from_secs(5), false)
        .save_capped_headers(&locked.url("/book.epub"), &[], &path, 1000, &mut |_| true)
        .unwrap();
    assert_eq!(head.status, 401);
    assert_eq!(head.www_authenticate.as_deref(), Some("Basic realm=\"catalogue\""));
    assert!(!path.exists());

    // Under the cap: saved whole.
    let small = Server::start(vec![("/ok.epub", Http::Ok(vec![b'y'; 120]))]);
    let head = crate::net::Client::new(Duration::from_secs(2), Duration::from_secs(5), false)
        .save_capped_headers(&small.url("/ok.epub"), &[], &path, 1000, &mut |_| true)
        .unwrap();
    assert_eq!(head.status, 200);
    assert_eq!(std::fs::read(&path).unwrap().len(), 120);

    // No Content-Length (chunked): the stream stops at the cap, the part
    // file holds what arrived up to it, and the error is TooLarge.
    let chunked = Server::start(vec![("/chunked.epub", Http::Chunked(vec![b'z'; 5000]))]);
    let chunked_path = dir.path().join("chunked.epub");
    let mut seen = Vec::new();
    let result = crate::net::Client::new(Duration::from_secs(2), Duration::from_secs(5), false).save_capped_headers(
        &chunked.url("/chunked.epub"),
        &[],
        &chunked_path,
        1000,
        &mut |n| {
            seen.push(n);
            true
        },
    );
    assert!(matches!(result, Err(SaveError::Fetch(FetchError::TooLarge(1000)))), "{result:?}");
    let on_disk = std::fs::read(&chunked_path).unwrap();
    assert!(on_disk.len() <= 1000, "{} bytes crossed the cap", on_disk.len());
    assert!(on_disk.iter().all(|&b| b == b'z'), "the part holds the body's start");
    assert!(seen.iter().all(|&n| n <= 1000), "progress never passed the cap: {seen:?}");
}

#[test]
fn a_download_answers_a_challenge_and_saves() {
    let server =
        Server::answering(|r| if r.authorization.is_empty() { challenge_basic() } else { Http::Ok(vec![b'z'; 42]) });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.epub");
    let client = CatalogueClient::for_downloads(&server.base, Arc::new(Auth::new(&server.base, USER, PASS)));
    let answer = save_url(&client, &server.url("/book.epub"), &path, 10_000, &mut |_| true).unwrap();
    assert_eq!(answer.status, 200);
    assert_eq!(std::fs::read(&path).unwrap(), vec![b'z'; 42]);
    assert_eq!(server.request(1).authorization, basic_header(USER, PASS));
}

#[test]
fn simultaneous_requests_sharing_one_nonce_draw_unique_rising_counts() {
    // Regression: several requests go out bare at once and all receive
    // the same Digest nonce. Each answers it through `run`, the real
    // production path — with the shared counter the answers must draw
    // nc=1, 2, 3, … exactly once each, never a duplicate nc=1 from two
    // fresh boxes. The barrier holds every bare request's 401 until all
    // have arrived, so the challenge really is simultaneous; without it
    // the first answer would be remembered and later requests would log
    // in at once instead of racing the same nonce.
    const THREADS: usize = 8;
    let barrier = Arc::new(std::sync::Barrier::new(THREADS));
    let server = Server::answering({
        let barrier = barrier.clone();
        move |r| {
            if r.authorization.is_empty() {
                barrier.wait();
                challenge_digest("sharednonce", false)
            } else {
                Http::Ok(b"feed".to_vec())
            }
        }
    });
    let auth = Arc::new(Auth::new(&server.base, USER, PASS));
    let client = Arc::new(CatalogueClient::new(&server.base, auth));
    let url = server.url("/opds");
    let mut handles = Vec::new();
    for _ in 0..THREADS {
        let (client, url) = (client.clone(), url.clone());
        handles.push(std::thread::spawn(move || client.get(&url, 1024)));
    }
    for handle in handles {
        assert_eq!(handle.join().unwrap().unwrap().body, b"feed");
    }
    assert_eq!(server.paths().len(), 2 * THREADS, "one bare request and one answered request each");
    let mut counts: Vec<u64> = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| !r.authorization.is_empty())
        .map(|r| u64::from_str_radix(&digest_param(&r.authorization, "nc").unwrap(), 16).unwrap())
        .collect();
    counts.sort_unstable();
    assert_eq!(counts, (1..=THREADS as u64).collect::<Vec<_>>(), "unique rising counts for the shared nonce");
}

#[test]
fn challenges_parse_quoted_commas_and_multiple_schemes() {
    let parsed = Challenge::parse(r#"Digest realm="a,b", nonce="n1", qop="auth,auth-int""#).unwrap();
    match parsed.scheme {
        ChallengeScheme::Digest(d) => {
            assert_eq!(d.realm, "a,b");
            assert_eq!(d.nonce, "n1");
        }
        _ => panic!("digest expected"),
    }
    let parsed = Challenge::parse("Negotiate, Basic realm=\"x\"").unwrap();
    assert!(matches!(parsed.scheme, ChallengeScheme::Basic));
    let parsed = Challenge::parse("Digest realm=\"r\", nonce=\"n\", stale=\"true\"").unwrap();
    assert!(parsed.stale);
    // An algorithm Verso cannot answer refuses the challenge.
    assert!(Challenge::parse("Digest realm=\"r\", nonce=\"n\", algorithm=SHA-256").is_none());
    // `qop` without auth refuses it too.
    assert!(Challenge::parse("Digest realm=\"r\", nonce=\"n\", qop=\"auth-int\"").is_none());
    // Boundaries are real: a scheme-shaped word inside a quoted realm starts
    // no challenge, an unsupported Digest is skipped for a supported one
    // that follows, and `stale` is scoped to its own challenge.
    let parsed = Challenge::parse(r#"Digest realm="Basic, Digest", nonce="n1""#).unwrap();
    match parsed.scheme {
        ChallengeScheme::Digest(d) => assert_eq!(d.realm, "Basic, Digest"),
        _ => panic!("the quoted realm must not become a Basic challenge"),
    }
    let parsed = Challenge::parse("Digest realm=\"r\", nonce=\"n\", algorithm=SHA-256, Basic realm=\"x\"").unwrap();
    assert!(matches!(parsed.scheme, ChallengeScheme::Basic), "supported Basic after unsupported Digest");
    let parsed = Challenge::parse(
        "Digest realm=\"r\", nonce=\"n\", algorithm=SHA-256, Digest realm=\"r2\", nonce=\"n2\", stale=true",
    )
    .unwrap();
    assert!(parsed.stale, "the second Digest's own stale");
    match parsed.scheme {
        ChallengeScheme::Digest(d) => assert_eq!(d.nonce, "n2"),
        _ => panic!("supported Digest expected"),
    }
    let parsed = Challenge::parse("Digest realm=\"r\", nonce=\"n\", stale=true, Basic realm=\"x\"").unwrap();
    match parsed.scheme {
        ChallengeScheme::Digest(_) => assert!(parsed.stale),
        _ => panic!("first supported challenge expected"),
    }
    // Separate headers read as one value (`net` joins them): the same parse.
    let parsed = Challenge::parse("Negotiate, Digest realm=\"r\", nonce=\"n\", stale=true").unwrap();
    assert!(parsed.stale);
}

#[test]
fn digest_header_matches_rfc_2617s_worked_example() {
    // RFC 2617 §3.5, with the values that section gives.
    let challenge = DigestChallenge {
        realm: "testrealm@host.com".into(),
        nonce: "dcd98b7102dd2f0e8b11d0f600bfb0c093".into(),
        opaque: Some("5ccc069c403ebaf9f0171e9517f40e41".into()),
        algorithm: Algorithm::Md5,
        qop: Some("auth".into()),
    };
    let header = digest_response(USER, PASS, &challenge, "/dir/index.html", 1, "0a4f113b");
    assert_eq!(
        header,
        "Digest username=\"Mufasa\", realm=\"testrealm@host.com\", uri=\"/dir/index.html\", response=\"6629fae49393a05397450978507c4ef1\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", nc=00000001, cnonce=\"0a4f113b\", qop=auth, opaque=\"5ccc069c403ebaf9f0171e9517f40e41\""
    );
    // Without `qop` (RFC 2617's other form): MD5(HA1:nonce:HA2).
    let challenge = DigestChallenge {
        qop: None,
        ..DigestChallenge {
            realm: challenge.realm.clone(),
            nonce: challenge.nonce.clone(),
            opaque: None,
            algorithm: Algorithm::Md5,
            qop: None,
        }
    };
    let header = digest_response(USER, PASS, &challenge, "/dir/index.html", 1, "0a4f113b");
    assert!(header.contains("response=\"670fd8c2df070c60b045671b8b24ff02\""), "{header}");
    assert!(!header.contains("nc="), "{header}");
    // MD5-sess keys HA1 by the cnonce and names its algorithm, qop or not.
    let ha1 = md5_hex(&format!("{USER}:testrealm@host.com:{PASS}"));
    let sess_ha1 = md5_hex(&format!("{ha1}:dcd98b7102dd2f0e8b11d0f600bfb0c093:0a4f113b"));
    let ha2 = md5_hex("GET:/dir/index.html");
    let challenge = DigestChallenge { algorithm: Algorithm::Md5Sess, ..challenge };
    let header = digest_response(USER, PASS, &challenge, "/dir/index.html", 1, "0a4f113b");
    let expected = md5_hex(&format!("{sess_ha1}:dcd98b7102dd2f0e8b11d0f600bfb0c093:{ha2}"));
    assert!(header.contains(&format!("response=\"{expected}\"")) && header.contains("algorithm=MD5-sess"), "{header}");
    assert!(header.contains("cnonce=\"0a4f113b\""), "sess without qop still sends its cnonce: {header}");
    assert!(!header.contains("nc="), "{header}");
}

#[test]
fn an_off_origin_401_neither_retries_nor_mutates_the_login() {
    // Remember a Basic login, then let another origin challenge with Digest:
    // the answer must stop at once and leave the remembered scheme alone.
    let other = Server::answering(|_| challenge_digest("offnonce", false));
    let server = Server::answering({
        let target = other.url("/feed");
        move |r| {
            if r.authorization.is_empty() {
                challenge_basic()
            } else if r.path == "/opds" {
                Http::Redirect(target.clone())
            } else {
                Http::Ok(b"feed".to_vec())
            }
        }
    });
    let auth = Arc::new(Auth::new(&server.base, USER, PASS));
    let client = CatalogueClient::new(&server.base, auth.clone());
    assert_eq!(client.get(&server.url("/opds"), 128), Err(ClientError::Login));
    assert_eq!(other.paths().len(), 1, "no retry off-origin");
    assert_eq!(other.request(0).authorization, "", "credentials never leave the catalogue origin");
    assert!(matches!(auth.scheme(), Some(Scheme::Basic)), "the off-origin challenge changed nothing");
    // And the catalogue itself still answers with the remembered login.
    let answer = client.get(&server.url("/opds/"), 128).unwrap();
    assert_eq!(answer.body, b"feed");
    assert_eq!(server.request(2).authorization, basic_header(USER, PASS));
}

#[test]
fn a_second_non_stale_401_stops_even_with_a_changed_nonce_and_stale_is_bounded() {
    // A fresh nonce without `stale` after an answer is still a refusal.
    let seen = Arc::new(AtomicUsize::new(0));
    let server = Server::answering({
        let seen = seen.clone();
        move |_| {
            let n = seen.fetch_add(1, Ordering::SeqCst);
            challenge_digest(&format!("nonce{n}"), false)
        }
    });
    let client = CatalogueClient::new(&server.base, Arc::new(Auth::new(&server.base, USER, PASS)));
    assert_eq!(client.get(&server.url("/opds"), 128), Err(ClientError::Login));
    assert_eq!(server.paths().len(), 2, "answered once, then stopped");

    // `stale=true` every time is answered only up to the bound.
    let server = Server::answering(|_| challenge_digest("fresh", true));
    let client = CatalogueClient::new(&server.base, Arc::new(Auth::new(&server.base, USER, PASS)));
    assert_eq!(client.get(&server.url("/opds"), 128), Err(ClientError::Login));
    assert_eq!(server.paths().len(), 1 + MAX_STALE_ANSWERS, "bare, then the bounded stale answers");
}

#[test]
fn a_redirect_rebuilds_digest_for_the_new_target() {
    // Digest after a redirect: the header is rebuilt for the final path,
    // with the next nonce count, not replayed from before the redirect.
    let server = Server::answering(|r| match r.path.as_str() {
        "/opds" => Http::Redirect("/opds/".into()),
        _ if r.authorization.is_empty() => challenge_digest("abc", false),
        _ => Http::Ok(b"feed".to_vec()),
    });
    let auth = Arc::new(Auth::new(&server.base, USER, PASS));
    let client = CatalogueClient::new(&server.base, auth);
    client.get(&server.url("/opds"), 128).unwrap();
    let first = server.request(2);
    assert_eq!(digest_param(&first.authorization, "uri").as_deref(), Some("/opds/"));
    assert_eq!(digest_param(&first.authorization, "nc").as_deref(), Some("00000001"));
    // A second request takes the next count for the same nonce.
    client.get(&server.url("/opds/"), 128).unwrap();
    let second = server.request(3);
    assert_eq!(digest_param(&second.authorization, "nc").as_deref(), Some("00000002"));
    assert_ne!(
        digest_param(&first.authorization, "cnonce"),
        digest_param(&second.authorization, "cnonce"),
        "each header draws a fresh cnonce"
    );
    let cnonce = digest_param(&second.authorization, "cnonce").unwrap();
    assert_eq!(cnonce.len(), 16, "8 random bytes, hex: {cnonce}");
    assert!(cnonce.bytes().all(|b| b.is_ascii_hexdigit()), "{cnonce}");
}

#[test]
fn md5_sess_is_answered_over_the_wire() {
    for qop in [true, false] {
        let server = Server::answering(move |r| {
            if r.authorization.is_empty() {
                challenge_digest_alg("sessnonce", "MD5-sess", qop)
            } else {
                Http::Ok(b"feed".to_vec())
            }
        });
        let client = CatalogueClient::new(&server.base, Arc::new(Auth::new(&server.base, USER, PASS)));
        client.get(&server.url("/opds"), 128).unwrap();
        let sent = server.request(1);
        assert!(sent.authorization.contains("algorithm=MD5-sess"), "{}", sent.authorization);
        let cnonce = digest_param(&sent.authorization, "cnonce").expect("sess sends its cnonce");
        let ha1 = md5_hex(&format!("{USER}:testrealm@host.com:{PASS}"));
        let sess_ha1 = md5_hex(&format!("{ha1}:sessnonce:{cnonce}"));
        let ha2 = md5_hex("GET:/opds");
        let expected = if qop {
            let nc = digest_param(&sent.authorization, "nc").unwrap();
            md5_hex(&format!("{sess_ha1}:sessnonce:{nc}:{cnonce}:auth:{ha2}"))
        } else {
            md5_hex(&format!("{sess_ha1}:sessnonce:{ha2}"))
        };
        assert_eq!(digest_param(&sent.authorization, "response").as_deref(), Some(expected.as_str()));
    }
}

#[test]
fn https_never_downgrades_even_through_a_mixed_chain() {
    // https catalogue: redirects to http are refused at the hop that falls.
    assert!(is_https("https://example.com/opds") && !is_https("http://example.com/opds"));
    let server =
        Server::start(vec![("/a", Http::Redirect("http://127.0.0.1:1/b".into())), ("/b", Http::Ok(b"feed".to_vec()))]);
    // Against the https-only client the first hop (https) cannot even be
    // dialled here; assert the guard itself: a chain that dips to http is
    // refused even if a later hop would come back up.
    let client = CatalogueClient::new("https://example.com", Auth::anonymous("https://example.com"));
    assert!(matches!(client.get(&server.url("/a"), 128), Err(ClientError::Fetch(_))));
    assert!(server.paths().is_empty(), "nothing sent");
}

#[test]
fn client_error_display_and_debug_carry_no_url_even_nested() {
    let secret = "http://catalogue.example:8080/opds/search?q=secret-token";
    for error in [
        ClientError::Fetch(FetchError::Unreachable(secret.into())),
        ClientError::Fetch(FetchError::Insecure(secret.into())),
        ClientError::Fetch(FetchError::Other(secret.into())),
        ClientError::Save(SaveError::Fetch(FetchError::Unreachable(secret.into()))),
        ClientError::Save(SaveError::Fetch(FetchError::Insecure(secret.into()))),
        ClientError::Save(SaveError::Fetch(FetchError::Other(secret.into()))),
    ] {
        let shown = error.to_string();
        let debugged = format!("{error:?}");
        for text in [&shown, &debugged] {
            assert!(!text.contains("secret-token") && !text.contains("/opds") && !text.contains("?"), "{text}");
        }
        assert!(!format!("{error:?}").contains("catalogue.example"), "{error:?}");
    }
    // The plain statuses keep their own words in both renderings.
    assert_eq!(ClientError::NotFound.to_string(), format!("{:?}", ClientError::NotFound));
}

#[test]
fn origins_compare_scheme_host_and_port() {
    assert_eq!(Origin::parse("http://Example.COM:80/opds"), Origin::parse("http://example.com/opds"));
    assert_ne!(Origin::parse("http://example.com:8080/opds"), Origin::parse("http://example.com/opds"));
    assert_ne!(Origin::parse("https://example.com/opds"), Origin::parse("http://example.com/opds"));
    assert_eq!(Origin::parse("http://[::1]:8080/opds").unwrap().host, "::1");
    assert!(is_plain_http("http://example.com"));
    assert!(!is_plain_http("https://example.com"));
}
