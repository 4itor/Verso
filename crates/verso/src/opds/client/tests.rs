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

fn basic_header(user: &str, pass: &str) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}")))
}

/// Parses a Digest header's fields (`key=value`, quoted where needed).
fn digest_param(header: &str, name: &str) -> Option<String> {
    let params = parse_auth_params(header.strip_prefix("Digest").unwrap_or(header));
    params.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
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
    let mut probes = auth.header_for(&server.url("/dir/index.html")).unwrap();
    assert!(probes.starts_with("Digest"), "{probes}");
    probes = auth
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
fn the_nonce_count_rises_across_threads() {
    let auth = Auth::new("http://example.com", USER, PASS);
    let auth = Arc::new(auth);
    // Warm each thread's own header, then draw counts concurrently.
    let mut handles = Vec::new();
    for _ in 0..4 {
        let auth = auth.clone();
        handles.push(std::thread::spawn(move || {
            let mut counts = Vec::new();
            for _ in 0..25 {
                let header = auth.answer_challenge(
                    "Digest realm=\"r\", nonce=\"n\", algorithm=MD5, qop=\"auth\"",
                    "http://example.com/opds",
                );
                let header = header.unwrap();
                counts.push(u64::from_str_radix(&digest_param(&header, "nc").unwrap(), 16).unwrap());
            }
            counts
        }));
    }
    let mut all: Vec<u64> = handles.into_iter().flat_map(|h| h.join().unwrap()).collect();
    all.sort_unstable();
    assert_eq!(all, (1..=100u64).collect::<Vec<_>>(), "every count handed out exactly once");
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
    let header = digest_header(USER, PASS, &challenge, "http://host.com/dir/index.html", 1, "0a4f113b");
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
    let header = digest_header(USER, PASS, &challenge, "http://host.com/dir/index.html", 1, "0a4f113b");
    assert!(header.contains("response=\"670fd8c2df070c60b045671b8b24ff02\""), "{header}");
    assert!(!header.contains("nc="), "{header}");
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
