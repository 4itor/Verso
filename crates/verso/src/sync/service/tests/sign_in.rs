use super::*;
use crate::net::tests::{Gate, Reply as NetReply, Server};
use crate::platform::wifi::{Keeper, Radio, tests::FakeRadio};
use crate::sync::ReadestLogin;
use crate::sync::readest::{self, Error as ReadestError, Poll as ReadestPoll};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const KEY_ID: &str = "12345678-1234-5678-9abc-def012345678";
const OTHER_KEY_ID: &str = "87654321-4321-8765-cba9-876543210fed";

fn json(status: u16, body: &str) -> NetReply {
    NetReply::Answer(status, "Content-Type: application/json\r\n".into(), body.as_bytes().to_vec())
}

fn start_body(device_code: &str, user_code: &str, expires_in: u64, interval: u64) -> String {
    serde_json::json!({
        "device_code": device_code,
        "user_code": user_code,
        "verification_uri": "https://evil.example/wrong",
        "verification_uri_complete": "https://evil.example/not-this",
        "expires_in": expires_in,
        "interval": interval,
    })
    .to_string()
}

fn token_body(token: &str, username: &str, key_id: &str) -> String {
    serde_json::json!({
        "access_token": token,
        "token_type": "Bearer",
        "id": key_id,
        "username": username,
    })
    .to_string()
}

fn start_sign_in(t: &Setup) {
    t.service.sign_in();
    t.service.wait_idle();
}

fn advance(t: &Setup, delta: Duration) {
    let mut clock = lock(&t.clock);
    let now = clock.unwrap_or_else(Instant::now);
    *clock = Some(now + delta);
}

fn tick(t: &Setup, delta: Duration) {
    advance(t, delta);
    t.service.tick_sign_in();
}

fn setup_at(server: &Server) -> (Setup, Instant) {
    let t = setup(None);
    *lock(&t.readest_base) = server.base.clone();
    let base = Instant::now();
    *lock(&t.clock) = Some(base);
    (t, base)
}

fn wifi_reach() -> (Arc<Keeper>, Box<Reach>) {
    let (radio, keeper) = FakeRadio::auto_keeper();
    let (wifi, link) = (keeper.clone(), radio.clone());
    let reach = Box::new(move |trigger, battery, rule| {
        crate::sync::service::reach(&wifi, &|| link.link(), Duration::from_secs(5), trigger, battery, rule)
    });
    (keeper, reach)
}

/// A reach hook that blocks the worker on its first call until the gate
/// opens, then lets every later call through.
fn gated_reach() -> (Arc<Gate>, Arc<Mutex<bool>>, Box<Reach>) {
    let gate = Gate::new();
    let entered = Arc::new(Mutex::new(false));
    let (g, e) = (gate.clone(), entered.clone());
    let reach = Box::new(move |_, _, _| {
        let first = {
            let mut entered = lock(&e);
            if *entered {
                false
            } else {
                *entered = true;
                true
            }
        };
        if first {
            g.wait();
        }
        Ok(None)
    });
    (gate, entered, reach)
}

fn wait_entered(entered: &Arc<Mutex<bool>>) {
    let started = Instant::now();
    while !*lock(entered) {
        assert!(started.elapsed() < Duration::from_secs(5), "the worker never reached the gate");
        std::thread::yield_now();
    }
}

#[test]
fn sign_in_and_out_jobs_run_with_sync_off_and_no_login() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("DELETE", p) if p.starts_with("/keys/") => NetReply::Answer(204, String::new(), Vec::new()),
        _ => NetReply::Status(404),
    });
    let (t, base) = setup_at(&server);
    {
        let mut config = lock(&t.config);
        config.on = false;
        config.address.clear();
        config.username.clear();
        config.key.clear();
    }
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    start_sign_in(&t);
    match t.service.sign_in_step() {
        SignInStep::Code { code, link, expires } => {
            assert_eq!(code, "ABCD-EFGH");
            assert_eq!(link, "https://web.readest.com/link?code=ABCD-EFGH");
            assert_eq!(expires, base + Duration::from_secs(600));
        }
        other => panic!("expected a code, got {other:?}"),
    }
    assert_eq!(server.paths(), ["/device/code"]);
    let start = server.request(0);
    assert_eq!(start.header("content-type"), Some("application/json"));
    assert_eq!(start.body, "{}");

    t.service.cancel_sign_in();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    tick(&t, Duration::from_secs(5));
    assert_eq!(server.paths(), ["/device/code"], "a cancelled sign-in does not poll");

    t.service.sign_out(KEY_ID.into());
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert_eq!(server.paths(), ["/device/code".to_string(), format!("/keys/{KEY_ID}")]);
    assert_eq!(server.request(1).method, "DELETE");
    assert_eq!(lock(&t.config).readest, ReadestLogin::default());
}

#[test]
fn a_second_sign_in_replaces_the_first() {
    let starts = Arc::new(AtomicUsize::new(0));
    let token_bodies = Arc::new(Mutex::new(Vec::new()));
    let (counter, bodies) = (starts.clone(), token_bodies.clone());
    let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => {
            let n = counter.fetch_add(1, Ordering::SeqCst);
            let (device, user) = if n == 0 { ("first-secret", "AAAA-BBBB") } else { ("second-secret", "CCCC-DDDD") };
            json(200, &start_body(device, user, 600, 5))
        }
        ("POST", "/device/token") => {
            lock(&bodies).push(r.body.clone());
            json(200, &token_body("new-token", "me@example.com", KEY_ID))
        }
        _ => NetReply::Status(404),
    });
    let (t, _) = setup_at(&server);
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);

    start_sign_in(&t);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { ref code, .. } if code == "AAAA-BBBB"));
    start_sign_in(&t);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { ref code, .. } if code == "CCCC-DDDD"));
    assert!(lock(&token_bodies).is_empty(), "no poll before the interval");
    assert_eq!(starts.load(Ordering::SeqCst), 2);

    tick(&t, Duration::from_secs(5));
    let bodies = lock(&token_bodies);
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].contains("second-secret") && !bodies[0].contains("first-secret"));
    drop(bodies);
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);
    let login = lock(&t.config).readest.clone();
    assert_eq!(login.username, "me@example.com");
    assert_eq!(login.key, crate::sync::password_key("new-token"));
    assert_eq!(login.key_id, KEY_ID);
    assert_eq!(server.paths(), ["/device/code", "/device/code", "/device/token"]);
}

#[test]
fn polling_keeps_its_interval_and_other_jobs_run_between_polls() {
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let recorded = bodies.clone();
    let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => {
            lock(&recorded).push(r.body.clone());
            json(400, r#"{"error":"authorization_pending"}"#)
        }
        _ => NetReply::Status(404),
    });
    let (t, _) = setup_at(&server);
    start_sign_in(&t);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { ref code, .. } if code == "ABCD-EFGH"));

    tick(&t, Duration::from_secs(4));
    assert!(lock(&bodies).is_empty(), "before the 5 s interval");

    let id = t.service.ask(Asker::Settings, Ask::SyncNow);
    t.service.wait_idle();
    assert_eq!(t.service.answer(id), Some(Err(SyncError::Off)));
    assert!(lock(&bodies).is_empty());
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));

    tick(&t, Duration::from_secs(1));
    assert_eq!(lock(&bodies).len(), 1, "the first poll at 5 s");
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    tick(&t, Duration::from_secs(4));
    assert_eq!(lock(&bodies).len(), 1, "still before the next 5 s interval");
    tick(&t, Duration::from_secs(1));
    assert_eq!(lock(&bodies).len(), 2, "the second poll");
    assert!(lock(&bodies).iter().all(|body| body.contains("device-secret")));
}

#[test]
fn pending_timeouts_network_errors_and_5xx_keep_polling_until_expired_token_ends_it() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => match counter.fetch_add(1, Ordering::SeqCst) {
            0 => json(400, r#"{"error":"authorization_pending"}"#),
            1 => NetReply::Status(408),
            2 => NetReply::Status(500),
            _ => json(400, r#"{"error":"expired_token"}"#),
        },
        _ => NetReply::Status(404),
    });
    let (t, _) = setup_at(&server);
    start_sign_in(&t);

    tick(&t, Duration::from_secs(5));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "pending keeps the code");

    tick(&t, Duration::from_secs(5));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "408 keeps polling at the same interval");

    tick(&t, Duration::from_secs(5));
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "500 keeps the code");

    *lock(&t.readest_base) = "http://127.0.0.1:1".into();
    tick(&t, Duration::from_secs(5));
    assert_eq!(calls.load(Ordering::SeqCst), 3, "network failure never reached the server");
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "network errors keep polling");

    *lock(&t.readest_base) = server.base.clone();
    tick(&t, Duration::from_secs(5));
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    assert_eq!(t.service.sign_in_step(), SignInStep::Failed(ReadestError::Expired));
    tick(&t, Duration::from_secs(5));
    assert_eq!(calls.load(Ordering::SeqCst), 4, "an ended sign-in doesn't poll");
}

#[test]
fn rate_limits_and_slow_down_wait_five_seconds_longer_each_time_up_to_a_minute() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 1800, 5)),
        ("POST", "/device/token") => {
            let n = counter.fetch_add(1, Ordering::SeqCst);
            if n == 0 { NetReply::Status(429) } else { json(400, r#"{"error":"slow_down"}"#) }
        }
        _ => NetReply::Status(404),
    });
    let (t, _) = setup_at(&server);
    start_sign_in(&t);
    let mut interval = Duration::from_secs(5);
    for n in 0..13 {
        tick(&t, interval - Duration::from_secs(1));
        assert_eq!(calls.load(Ordering::SeqCst), n, "no poll {n} before {interval:?}");
        tick(&t, Duration::from_secs(1));
        assert_eq!(calls.load(Ordering::SeqCst), n + 1, "poll {n} at {interval:?}");
        assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }), "keeps the code after poll {n}");
        interval = (interval + Duration::from_secs(5)).min(Duration::from_secs(60));
    }
    assert_eq!(interval, Duration::from_secs(60));
}

#[test]
fn an_invalid_request_and_the_code_deadline_end_the_sign_in() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => json(400, r#"{"error":"invalid_request"}"#),
        _ => NetReply::Status(404),
    });
    let (t, _) = setup_at(&server);
    start_sign_in(&t);
    tick(&t, Duration::from_secs(5));
    assert_eq!(t.service.sign_in_step(), SignInStep::Failed(ReadestError::Refused));

    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 15, 60)),
        ("POST", "/device/token") => {
            counter.fetch_add(1, Ordering::SeqCst);
            json(400, r#"{"error":"authorization_pending"}"#)
        }
        _ => NetReply::Status(404),
    });
    let (t, base) = setup_at(&server);
    start_sign_in(&t);
    assert!(
        matches!(t.service.sign_in_step(), SignInStep::Code { expires, .. } if expires == base + Duration::from_secs(15))
    );
    tick(&t, Duration::from_secs(14));
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    assert_eq!(calls.load(Ordering::SeqCst), 0, "the 60 s interval hasn't arrived");
    tick(&t, Duration::from_secs(1));
    assert_eq!(t.service.sign_in_step(), SignInStep::Failed(ReadestError::Expired));
    assert_eq!(calls.load(Ordering::SeqCst), 0, "the deadline ended it before a poll");
}

#[test]
fn cancel_and_sleep_end_the_sign_in_and_release_the_hold() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => json(400, r#"{"error":"authorization_pending"}"#),
        _ => NetReply::Status(404),
    });
    let (keeper, reach) = wifi_reach();
    let t = setup_with(None, reach);
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());

    start_sign_in(&t);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    assert!(keeper.held(), "signing in holds Wi-Fi");
    start_sign_in(&t);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    assert!(keeper.held(), "the replacement holds Wi-Fi too");
    t.service.cancel_sign_in();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert!(!keeper.held(), "cancel releases the replacement's hold");
    tick(&t, Duration::from_secs(5));
    assert!(!server.paths().iter().any(|p| p == "/device/token"), "no poll after cancel");

    start_sign_in(&t);
    assert!(keeper.held());
    t.service.sleeping();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert!(!keeper.held(), "sleep releases the hold");
    tick(&t, Duration::from_secs(5));
    assert!(!server.paths().iter().any(|p| p == "/device/token"), "no poll after sleep");

    // A sleep queued behind the sign-in job still cancels it, even when the
    // job started after the sleep count rose.
    t.service.sign_in();
    t.service.sleeping();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert!(!keeper.held(), "sleep cancels a start that just ran");
    tick(&t, Duration::from_secs(5));
    assert!(!server.paths().iter().any(|p| p == "/device/token"), "no poll after the queued sleep");
}

/// Readest gives the key once: an approval that arrives is saved whatever
/// happened meanwhile, so it can be revoked.
#[test]
fn an_approval_that_races_cancel_sleep_or_expiry_is_kept() {
    for race in ["cancel", "sleep", "expiry"] {
        let gate = Gate::new();
        let reached = Arc::new(Mutex::new(false));
        let (gate_handler, reached_handler) = (gate.clone(), reached.clone());
        let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
            ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
            ("POST", "/device/token") => {
                *lock(&reached_handler) = true;
                gate_handler.wait();
                json(200, &token_body("new-token", "me@example.com", KEY_ID))
            }
            _ => NetReply::Status(404),
        });
        let (t, _) = setup_at(&server);
        start_sign_in(&t);
        advance(&t, Duration::from_secs(5));
        t.service.nudge_sign_in();
        let started = Instant::now();
        while !*lock(&reached) {
            assert!(started.elapsed() < Duration::from_secs(5), "the poll never started");
            std::thread::yield_now();
        }
        match race {
            "cancel" => {
                t.service.cancel_sign_in();
            }
            "sleep" => t.service.sleeping(),
            _ => advance(&t, Duration::from_secs(600)),
        }
        gate.open();
        t.service.wait_idle();
        let login = lock(&t.config).readest.clone();
        assert_eq!(login.username, "me@example.com", "{race}");
        assert_eq!(login.key, crate::sync::password_key("new-token"));
        assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);
    }
}

#[test]
fn a_key_saves_only_its_md5() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-code-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => json(200, &token_body("access-token-secret", " me@example.com ", KEY_ID)),
        _ => NetReply::Status(404),
    });
    let (t, _) = setup_at(&server);
    start_sign_in(&t);
    tick(&t, Duration::from_secs(5));
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);
    let login = lock(&t.config).readest.clone();
    assert_eq!(login.username, " me@example.com ");
    assert_eq!(login.key, crate::sync::password_key("access-token-secret"));
    assert_ne!(login.key, "access-token-secret");
    assert_eq!(login.key_id, KEY_ID);
    let saved = serde_json::to_string(&login).unwrap();
    assert!(!saved.contains("access-token-secret"));
    let state = std::fs::read_to_string(State::path(&t.data)).unwrap();
    assert!(!state.contains("device-code-secret") && !state.contains("access-token-secret"));
}

#[test]
fn malformed_answers_are_checked_before_use() {
    let start = || {
        serde_json::json!({
            "device_code": "device-secret",
            "user_code": "ABCD-EFGH",
            "verification_uri": "https://evil.example/x",
            "verification_uri_complete": "https://evil.example/y",
            "expires_in": 600,
            "interval": 5,
        })
    };
    let malformed_start = [
        ("missing device_code", {
            let mut v = start();
            v.as_object_mut().unwrap().remove("device_code");
            v
        }),
        ("empty device_code", {
            let mut v = start();
            v["device_code"] = "".into();
            v
        }),
        ("lowercase code", {
            let mut v = start();
            v["user_code"] = "abcd-efgh".into();
            v
        }),
        ("wrong code group", {
            let mut v = start();
            v["user_code"] = "ABCD-EFG1".into();
            v
        }),
        ("missing code hyphen", {
            let mut v = start();
            v["user_code"] = "ABCDEFGH".into();
            v
        }),
        ("string interval", {
            let mut v = start();
            v["interval"] = "5".into();
            v
        }),
        ("null interval", {
            let mut v = start();
            v["interval"] = serde_json::Value::Null;
            v
        }),
        ("missing expiry", {
            let mut v = start();
            v.as_object_mut().unwrap().remove("expires_in");
            v
        }),
        ("string expiry", {
            let mut v = start();
            v["expires_in"] = "600".into();
            v
        }),
        ("negative expiry", {
            let mut v = start();
            v["expires_in"] = (-1).into();
            v
        }),
    ];
    for (why, value) in malformed_start {
        assert_eq!(
            readest::parse_start(value.to_string().as_bytes()).map(|_| ()),
            Err(ReadestError::Unreadable),
            "{why}"
        );
    }
    let started = readest::parse_start(start().to_string().as_bytes()).unwrap();
    assert_eq!(started.user_code, "ABCD-EFGH");
    assert_eq!(started.link, "https://web.readest.com/link?code=ABCD-EFGH");
    assert_eq!(started.interval, Duration::from_secs(5));
    assert_eq!(started.expires, Duration::from_secs(600));
    for (interval, want) in [(0, 5), (1, 5), (5, 5), (45, 45), (60, 60), (999, 60)] {
        let mut v = start();
        v["interval"] = interval.into();
        assert_eq!(
            readest::parse_start(v.to_string().as_bytes()).unwrap().interval,
            Duration::from_secs(want),
            "interval {interval}"
        );
    }
    let mut without_interval = start();
    without_interval.as_object_mut().unwrap().remove("interval");
    assert_eq!(readest::parse_start(without_interval.to_string().as_bytes()).unwrap().interval, Duration::from_secs(5));
    for (expires_in, want) in [(0, 0), (15, 15), (600, 600), (1800, 1800), (99999, 1800)] {
        let mut v = start();
        v["expires_in"] = expires_in.into();
        assert_eq!(
            readest::parse_start(v.to_string().as_bytes()).unwrap().expires,
            Duration::from_secs(want),
            "expires_in {expires_in}"
        );
    }
    assert_eq!(readest::parse_start(b"not json").map(|_| ()), Err(ReadestError::Unreadable));

    let token = || {
        serde_json::json!({
            "access_token": "secret-access-token",
            "token_type": "Bearer",
            "id": KEY_ID,
            "username": "reader@example.com",
        })
    };
    let malformed_token = [
        ("missing access_token", {
            let mut v = token();
            v.as_object_mut().unwrap().remove("access_token");
            v
        }),
        ("empty access_token", {
            let mut v = token();
            v["access_token"] = "".into();
            v
        }),
        ("non-string access_token", {
            let mut v = token();
            v["access_token"] = 7.into();
            v
        }),
        ("missing id", {
            let mut v = token();
            v.as_object_mut().unwrap().remove("id");
            v
        }),
        ("non-uuid id", {
            let mut v = token();
            v["id"] = "not-a-uuid".into();
            v
        }),
        ("id with slash", {
            let mut v = token();
            v["id"] = "12345678-1234-5678-9abc-def01234567/".into();
            v
        }),
        ("non-string username", {
            let mut v = token();
            v["username"] = 7.into();
            v
        }),
    ];
    for (why, value) in malformed_token {
        assert_eq!(
            readest::parse_token(value.to_string().as_bytes()).map(|_| ()),
            Err(ReadestError::Unreadable),
            "{why}"
        );
    }
    let parsed = readest::parse_token(token().to_string().as_bytes()).unwrap();
    assert_eq!(parsed.username, "reader@example.com");
    assert_eq!(parsed.key, crate::sync::password_key("secret-access-token"));
    assert_eq!(parsed.key_id, KEY_ID);
    for (username, want) in [("", "Readest"), ("\u{7}\n\t", "Readest"), ("ab\u{7}\ncd", "abcd")] {
        let mut v = token();
        v["username"] = username.into();
        assert_eq!(readest::parse_token(v.to_string().as_bytes()).unwrap().username, want, "{username:?}");
    }
    let mut missing_username = token();
    missing_username.as_object_mut().unwrap().remove("username");
    assert_eq!(readest::parse_token(missing_username.to_string().as_bytes()).unwrap().username, "Readest");
    let mut long_username = token();
    long_username["username"] = "a".repeat(300).into();
    assert_eq!(readest::parse_token(long_username.to_string().as_bytes()).unwrap().username.len(), 256);
    let mut wide_username = token();
    wide_username["username"] = "é".repeat(200).into();
    let clipped = readest::parse_token(wide_username.to_string().as_bytes()).unwrap().username;
    assert_eq!(clipped, "é".repeat(128));

    for (body, want) in [
        (r#"{"error":"authorization_pending"}"#, Ok(ReadestPoll::Pending)),
        (r#"{"error":"slow_down"}"#, Ok(ReadestPoll::SlowDown)),
        (r#"{"error":"expired_token"}"#, Err(ReadestError::Expired)),
        (r#"{"error":"invalid_request"}"#, Err(ReadestError::Refused)),
        (r#"{"error":"access_denied"}"#, Err(ReadestError::Refused)),
        (r#"{}"#, Err(ReadestError::Unreadable)),
        ("not json", Err(ReadestError::Unreadable)),
    ] {
        assert_eq!(readest::poll_error(body.as_bytes()), want, "{body}");
    }
}

#[test]
fn sign_out_clears_the_login_only_after_delete_succeeds() {
    for (status, clears) in [(500u16, false), (204, true), (404, true)] {
        let server = Server::answering(move |r| match r.method.as_str() {
            "DELETE" => NetReply::Answer(status, String::new(), Vec::new()),
            _ => NetReply::Status(404),
        });
        let (t, _) = setup_at(&server);
        {
            let mut config = lock(&t.config);
            config.preset = Preset::Readest;
            config.readest =
                ReadestLogin { username: "reader@example.com".into(), key: "old-key".into(), key_id: KEY_ID.into() };
        }
        t.service.sign_out(KEY_ID.into());
        t.service.wait_idle();
        let login = lock(&t.config).readest.clone();
        if clears {
            assert_eq!(login, ReadestLogin::default(), "{status}");
            assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "{status}");
        } else {
            assert_eq!(login.key, "old-key", "{status}");
            assert_eq!(t.service.sign_in_step(), SignInStep::SignOutFailed(ReadestError::Status(status)), "{status}");
        }
        let request = server.request(0);
        assert_eq!(request.method, "DELETE");
        assert_eq!(request.path, format!("/keys/{KEY_ID}"));
        assert_eq!(server.paths().len(), 1);
    }
}

#[test]
fn sign_out_holds_wifi_while_the_delete_runs() {
    let gate = Gate::new();
    let reached = Arc::new(Mutex::new(false));
    let (gate_handler, reached_handler) = (gate.clone(), reached.clone());
    let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
        ("DELETE", _) => {
            *lock(&reached_handler) = true;
            gate_handler.wait();
            NetReply::Answer(204, String::new(), Vec::new())
        }
        _ => NetReply::Status(404),
    });
    let (keeper, reach) = wifi_reach();
    let t = setup_with(None, reach);
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());
    {
        let mut config = lock(&t.config);
        config.preset = Preset::Readest;
        config.readest =
            ReadestLogin { username: "reader@example.com".into(), key: "old-key".into(), key_id: KEY_ID.into() };
    }
    t.service.sign_out(KEY_ID.into());
    assert_eq!(t.service.sign_in_step(), SignInStep::SigningOut, "sign-out shows SigningOut as it is sent");
    let started = Instant::now();
    while !*lock(&reached) {
        assert!(started.elapsed() < Duration::from_secs(5), "the DELETE never started");
        std::thread::yield_now();
    }
    assert!(keeper.held(), "sign-out holds Wi-Fi while the DELETE runs");
    gate.open();
    t.service.wait_idle();
    assert!(!keeper.held(), "sign-out releases the hold");
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert_eq!(lock(&t.config).readest, ReadestLogin::default());
    assert_eq!(server.request(0).method, "DELETE");
}

#[test]
fn sign_in_and_out_jobs_leave_status_last_and_the_backoff_alone() {
    let t = setup(Some(Direction::Automatic));
    *lock(&t.fake.error) = Some(SyncError::Network("no route".into()));
    t.push("/body/p[1]");
    let last = t.service.status().last.clone();
    assert!(last.is_some());
    let failed_requests = t.fake.requests().len();
    assert_eq!(failed_requests, 1);

    let server = Server::answering(|r| match r.method.as_str() {
        "POST" | "DELETE" => NetReply::Answer(500, String::new(), Vec::new()),
        _ => NetReply::Status(404),
    });
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());

    t.service.sign_in();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Failed(ReadestError::Status(500)));
    assert_eq!(t.service.status().last, last);

    t.service.sign_out(KEY_ID.into());
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::SignOutFailed(ReadestError::Status(500)));
    assert_eq!(t.service.status().last, last);

    *lock(&t.fake.error) = None;
    t.push("/body/p[2]");
    assert_eq!(t.fake.requests().len(), failed_requests, "the old backoff still blocks");
    assert_eq!(t.service.status().last, last);
    assert_eq!(
        t.state().pending.get("a").map(|local| local.position.0.as_str()),
        Some("/body/p[2]"),
        "the new position is kept pending"
    );
}

#[test]
fn signing_in_with_a_new_key_lifts_the_401_stop_and_pending_sync_goes_on() {
    let t = setup(Some(Direction::Automatic));
    t.use_readest();
    let old_config = lock(&t.config).clone();
    *lock(&t.fake.error) = Some(SyncError::Unauthorized);
    t.push("/body/p[1]");
    assert!(t.service.status().stopped_for(&old_config));
    assert!(t.state().pending.contains_key("a"));
    let last = t.service.status().last.clone();

    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("new-device", "WXYZ-ABCD", 600, 5)),
        ("POST", "/device/token") => json(200, &token_body("new-token", "reader@example.com", OTHER_KEY_ID)),
        _ => NetReply::Status(404),
    });
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());
    start_sign_in(&t);
    tick(&t, Duration::from_secs(5));
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);
    let new_config = lock(&t.config).clone();
    assert_eq!(new_config.readest.key, crate::sync::password_key("new-token"));
    assert_eq!(new_config.readest.key_id, OTHER_KEY_ID);
    assert!(!t.service.status().stopped_for(&new_config), "a new key lifts the 401 stop");
    assert_eq!(t.service.status().last, last, "signing in doesn't touch Status.last");

    *lock(&t.fake.error) = None;
    let before = t.fake.requests().len();
    t.service.send(Job::Flush { trigger: Trigger::Joined, battery: None });
    t.service.wait_idle();
    assert_eq!(
        t.fake.requests()[before..],
        ["GET a.epub", "PUT a.epub /body/p[1]", "GET a.epub"],
        "pending positions go out with the new key"
    );
    let state = t.state();
    assert!(state.pending.is_empty() && state.pushed.contains_key("a"));
    let before_pull = t.fake.requests().len();
    t.pull(Trigger::Open);
    assert_eq!(t.fake.requests()[before_pull..], ["GET a.epub"], "a due check goes on too");
}

#[test]
fn a_due_wake_check_goes_on_after_signing_in_with_a_new_key() {
    let t = setup(Some(Direction::Automatic));
    t.use_readest();
    *lock(&t.fake.error) = Some(SyncError::Network("no route".into()));
    t.service.set_open(t.book.clone(), 1);
    t.pull(Trigger::Wake);
    assert_eq!(t.fake.requests(), ["GET a.epub"]);
    assert_eq!(
        t.service.status().last.as_ref().map(|(_, result)| result),
        Some(&Err(SyncError::Network("no route".into())))
    );

    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("new-device", "WXYZ-ABCD", 600, 5)),
        ("POST", "/device/token") => json(200, &token_body("new-token", "reader@example.com", OTHER_KEY_ID)),
        _ => NetReply::Status(404),
    });
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());
    *lock(&t.fake.error) = None;
    start_sign_in(&t);
    tick(&t, Duration::from_secs(5));
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn);

    assert_eq!(t.fake.requests()[1..], ["GET a.epub"], "the due check ran after the new login");
    assert!(matches!(&t.service.take_replies()[..], [Reply::Pulled { generation: 1, remote: None, .. }]));
}

#[test]
fn forget_readest_clears_the_login_locally() {
    for (saved, want_step) in [(true, SignInStep::Idle), (false, SignInStep::SignOutFailed(ReadestError::Storage))] {
        let server = Server::answering(|_| NetReply::Status(404));
        let t = setup(None);
        *lock(&t.readest_base) = server.base.clone();
        let login =
            ReadestLogin { username: "reader@example.com".into(), key: "saved-key".into(), key_id: KEY_ID.into() };
        {
            let mut config = lock(&t.config);
            config.on = false;
            config.preset = Preset::Readest;
            config.address.clear();
            config.username.clear();
            config.key.clear();
            config.readest = login.clone();
        }
        let reached = Arc::new(AtomicUsize::new(0));
        let count = reached.clone();
        let reach = Box::new(move |_, _, _| {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(None)
        });
        let saved_config = t.config.clone();
        let mut hooks = super::hooks(&t.fake, &t.config, &t.stored, &t.opened, reach, &t.readest_base, &t.clock);
        hooks.save_readest = Box::new(move |login| {
            if saved {
                lock(&saved_config).readest = login;
            }
            saved
        });
        let service = Service::with(State::path(&t.data), hooks);
        service.wait_idle();
        assert_eq!(service.sign_in_step(), SignInStep::SignedIn);
        assert!(service.forget_readest());
        service.wait_idle();
        assert_eq!(service.sign_in_step(), want_step, "saved {saved}");
        if saved {
            assert_eq!(lock(&t.config).readest, ReadestLogin::default());
        } else {
            assert_eq!(lock(&t.config).readest, login, "a failed save keeps the login");
        }
        assert!(server.paths().is_empty(), "forget_readest makes no request");
        assert_eq!(reached.load(Ordering::SeqCst), 0, "forget_readest asks for no Wi-Fi");
    }
}

#[test]
fn service_methods_show_steps_and_older_queued_jobs_leave_the_last_call_alone() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "WXYZ-ABCD", 600, 5)),
        ("POST", "/device/token") => json(400, r#"{"error":"authorization_pending"}"#),
        _ => NetReply::Status(404),
    });
    let (gate, entered, reach) = gated_reach();
    let t = setup_with(Some(Direction::Automatic), reach);
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorder = seen.clone();
    let service_for_waker = t.service.clone();
    t.service.set_waker(crate::platform::Waker::new(move || {
        lock(&recorder).push(service_for_waker.sign_in_step());
    }));
    let _ = t.service.ask(Asker::Settings, Ask::Check);
    wait_entered(&entered);
    assert!(t.service.sign_in());
    assert_eq!(t.service.sign_in_step(), SignInStep::Waiting, "sign-in shows Waiting as it is sent");
    assert!(t.service.cancel_sign_in());
    assert!(t.service.sign_in());
    assert_eq!(t.service.sign_in_step(), SignInStep::Waiting, "the last call is still Waiting");
    gate.open();
    t.service.wait_idle();
    match t.service.sign_in_step() {
        SignInStep::Code { code, .. } => assert_eq!(code, "WXYZ-ABCD"),
        other => panic!("expected the last call's code, got {other:?}"),
    }
    assert_eq!(server.paths(), ["/device/code"], "only the last call starts");
    let seen = lock(&seen);
    assert!(!seen.contains(&SignInStep::Idle), "older queued jobs never flash back to Idle: {seen:?}");
    assert!(matches!(seen.last(), Some(SignInStep::Code { code, .. }) if code == "WXYZ-ABCD"));
}

#[test]
fn a_closed_sync_handle_does_not_leave_a_waiting_step() {
    let t = setup(None);
    t.service.wait_idle();
    lock(&t.service.jobs).take();
    assert!(!t.service.sign_in());
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert!(!t.service.cancel_sign_in());
    assert!(!t.service.sign_out(KEY_ID.into()));
    assert!(!t.service.forget_readest());
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
}

#[test]
fn a_login_that_cannot_be_saved_revokes_the_new_key_and_keeps_the_hold_until_then() {
    for status in [204u16, 500] {
        let gate = Gate::new();
        let reached = Arc::new(Mutex::new(false));
        let (gate_handler, reached_handler) = (gate.clone(), reached.clone());
        let server = Server::answering(move |r| match (r.method.as_str(), r.path.as_str()) {
            ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
            ("POST", "/device/token") => json(200, &token_body("new-token", "me@example.com", KEY_ID)),
            ("DELETE", p) if p.starts_with("/keys/") => {
                *lock(&reached_handler) = true;
                gate_handler.wait();
                NetReply::Answer(status, String::new(), Vec::new())
            }
            _ => NetReply::Status(404),
        });
        let t = setup(None);
        *lock(&t.readest_base) = server.base.clone();
        *lock(&t.clock) = Some(Instant::now());
        let (keeper, reach) = wifi_reach();
        let mut hooks = super::hooks(&t.fake, &t.config, &t.stored, &t.opened, reach, &t.readest_base, &t.clock);
        hooks.save_readest = Box::new(|_| false);
        let service = Service::with(State::path(&t.data), hooks);
        service.wait_idle();
        assert!(service.sign_in());
        service.wait_idle();
        assert!(matches!(service.sign_in_step(), SignInStep::Code { .. }));
        advance(&t, Duration::from_secs(5));
        service.nudge_sign_in();
        let started = Instant::now();
        while !*lock(&reached) {
            assert!(started.elapsed() < Duration::from_secs(5), "the DELETE never started ({status})");
            std::thread::yield_now();
        }
        assert!(keeper.held(), "the hold stays until the revoke returns ({status})");
        gate.open();
        service.wait_idle();
        assert!(!keeper.held(), "the hold ends after the revoke ({status})");
        assert_eq!(service.sign_in_step(), SignInStep::Failed(ReadestError::Storage), "{status}");
        assert_eq!(lock(&t.config).readest, ReadestLogin::default(), "{status}");
        assert_eq!(
            server.paths(),
            ["/device/code".to_string(), "/device/token".to_string(), format!("/keys/{KEY_ID}")],
            "{status}"
        );
    }
}

#[test]
fn a_sleep_before_a_queued_sign_in_or_sign_out_stops_it() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("DELETE", _) => NetReply::Answer(204, String::new(), Vec::new()),
        _ => NetReply::Status(404),
    });
    let (gate, entered, reach) = gated_reach();
    let t = setup_with(Some(Direction::Automatic), reach);
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());
    let _ = t.service.ask(Asker::Settings, Ask::Check);
    wait_entered(&entered);
    assert!(t.service.sign_in());
    assert_eq!(t.service.sign_in_step(), SignInStep::Waiting);
    t.service.sleeping();
    gate.open();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle, "a slept sign-in ends matching no saved login");
    assert!(server.paths().is_empty(), "the slept sign-in never starts");

    let (gate, entered, reach) = gated_reach();
    let t = setup_with(Some(Direction::Automatic), reach);
    *lock(&t.readest_base) = server.base.clone();
    {
        let mut config = lock(&t.config);
        config.preset = Preset::Readest;
        config.readest =
            ReadestLogin { username: "reader@example.com".into(), key: "saved-key".into(), key_id: KEY_ID.into() };
    }
    let _ = t.service.ask(Asker::Settings, Ask::Check);
    wait_entered(&entered);
    assert!(t.service.sign_out(KEY_ID.into()));
    assert_eq!(t.service.sign_in_step(), SignInStep::SigningOut);
    t.service.sleeping();
    gate.open();
    t.service.wait_idle();
    assert_eq!(t.service.sign_in_step(), SignInStep::SignedIn, "a slept sign-out ends matching the saved login");
    assert_eq!(lock(&t.config).readest.key, "saved-key", "the login stays");
    assert!(server.paths().is_empty(), "the slept sign-out never revokes the key");
}

#[test]
fn quitting_stops_a_sign_in_before_its_next_poll() {
    let server = Server::answering(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/device/code") => json(200, &start_body("device-secret", "ABCD-EFGH", 600, 5)),
        ("POST", "/device/token") => json(400, r#"{"error":"authorization_pending"}"#),
        _ => NetReply::Status(404),
    });
    let (keeper, reach) = wifi_reach();
    let t = setup_with(None, reach);
    *lock(&t.readest_base) = server.base.clone();
    *lock(&t.clock) = Some(Instant::now());
    start_sign_in(&t);
    assert!(matches!(t.service.sign_in_step(), SignInStep::Code { .. }));
    assert!(keeper.held());
    assert!(t.service.quit(Duration::from_secs(1)));
    assert!(!keeper.held(), "quitting releases the hold");
    tick(&t, Duration::from_secs(5));
    assert_eq!(t.service.sign_in_step(), SignInStep::Idle);
    assert_eq!(server.paths(), ["/device/code"], "no poll starts once quitting");
}

#[test]
fn a_saved_readest_login_starts_signed_in() {
    let t = setup(None);
    {
        let mut config = lock(&t.config);
        config.preset = Preset::Readest;
        config.readest =
            ReadestLogin { username: "reader@example.com".into(), key: "saved-key-hash".into(), key_id: KEY_ID.into() };
    }
    let hooks =
        super::hooks(&t.fake, &t.config, &t.stored, &t.opened, Box::new(|_, _, _| Ok(None)), &t.readest_base, &t.clock);
    let service = Service::with(State::path(&t.data), hooks);
    service.wait_idle();
    assert_eq!(service.sign_in_step(), SignInStep::SignedIn);
}

#[test]
fn saving_the_login_uses_the_settings_writer_and_updates_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let store = crate::store::Store::at(dir.path().to_path_buf());
    store.update_settings(|s| s.page_flash = 2).unwrap();
    let saves = store.settings_saves();
    let login = ReadestLogin { username: "me@example.com".into(), key: "abc123".into(), key_id: KEY_ID.into() };
    assert!(super::super::save_readest_login(&store, login.clone()));
    assert_eq!(store.settings_saves(), saves + 1);
    let settings = store.settings();
    assert_eq!(settings.progress_sync.readest, login);
    assert_eq!(settings.page_flash, 2, "a concurrent edit is kept");
    let disk: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("settings.json")).unwrap()).unwrap();
    assert_eq!(disk["progress_sync"]["readest"]["username"], "me@example.com");
    assert_eq!(disk["progress_sync"]["readest"]["key"], "abc123");
    assert_eq!(disk["progress_sync"]["readest"]["key_id"], KEY_ID);

    assert!(super::super::save_readest_login(&store, ReadestLogin::default()));
    let settings = store.settings();
    assert_eq!(settings.progress_sync.readest, ReadestLogin::default());
    assert_eq!(settings.page_flash, 2, "clearing keeps other edits");
}
