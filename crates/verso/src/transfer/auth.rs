//! Who may use the web app: a 4-digit code shown on the Kindle (or, when
//! the user turned it off, anyone on the same Wi-Fi), a session cookie for
//! a browser that entered it, and the Host check against DNS rebinding.

use std::collections::HashMap;
use std::io::Read;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// The session cookie's name.
pub const COOKIE: &str = "verso_session";
/// Wrong codes in a row from one address before the Kindle shows a new one.
pub const ATTEMPTS: u32 = 5;
/// At most one login attempt per this long from each address. Counted per
/// address, so another device on the network can't lock the owner out.
pub const THROTTLE: Duration = Duration::from_secs(1);
/// Each new code an address brings doubles its wait between attempts, up
/// to this: guessing the code takes days, not hours.
pub const MAX_THROTTLE: Duration = Duration::from_secs(60);
/// Wrong codes from all addresses together before sign-in locks until
/// Wi-Fi transfer starts again.
///
/// Decision: a cap across addresses on top of the per-address throttle.
/// Why: the throttle stays per address so another device can't lock the
/// owner out by guessing, but on its own a peer that takes many addresses
/// gets a fresh budget from each (and `CLIENTS` forgets the quiet ones).
/// 50 guesses find a 4-digit code under 0.5% of the time; past that a
/// guesser could only lock sign-in, which a restart undoes, and browsers
/// already signed in keep working.
pub const MAX_WRONG: u32 = 50;
/// Addresses whose attempts are remembered; the longest quiet is forgotten
/// beyond this.
const CLIENTS: usize = 64;
/// Browsers signed in at once; the oldest is forgotten beyond this.
const SESSIONS: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub enum Login {
    /// Signed in: the session token for the cookie.
    Ok(String),
    Wrong,
    /// Too many wrong codes: the Kindle shows a new one now.
    NewCode,
    /// Another attempt from this address came too soon after its last:
    /// how long until the next is taken.
    Throttled(Duration),
    /// `MAX_WRONG` wrong codes: no code signs in until Wi-Fi transfer
    /// starts again.
    Locked,
}

/// One address's login attempts.
struct Attempts {
    last: Instant,
    /// Wrong codes since its last new code.
    failures: u32,
    /// The least time between its attempts.
    wait: Duration,
}

pub struct Auth {
    code: String,
    attempts: HashMap<IpAddr, Attempts>,
    sessions: Vec<String>,
    /// Wrong codes from every address, across new codes; `MAX_WRONG` locks.
    wrong: u32,
    /// Counts code changes, so the screen knows to redraw it.
    revision: u64,
    /// No code required: anyone on the same Wi-Fi is signed in. The Host
    /// check and the `X-Verso-Request` header still apply (in `api.rs`).
    open: bool,
}

impl Auth {
    pub fn with_code(code: String) -> Self {
        Self { code, attempts: HashMap::new(), sessions: Vec::new(), wrong: 0, revision: 0, open: false }
    }

    /// No code required (the user turned it off for this session).
    pub fn open() -> Self {
        Self { code: String::new(), attempts: HashMap::new(), sessions: Vec::new(), wrong: 0, revision: 0, open: true }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Too many wrong codes: sign-in is refused until Wi-Fi transfer starts
    /// again.
    pub fn locked(&self) -> bool {
        self.wrong >= MAX_WRONG
    }

    pub fn login(&mut self, client: IpAddr, attempt: &str, now: Instant) -> Login {
        // Open mode: anything is accepted, with no token to hand out — a
        // stale `#code=` fragment from an old QR still lands in the app.
        if self.open {
            let _ = (client, attempt, now);
            return Login::Ok(String::new());
        }
        if self.locked() {
            return Login::Locked;
        }
        if let Some(seen) = self.attempts.get(&client)
            && let left = seen.wait.saturating_sub(now.saturating_duration_since(seen.last))
            && !left.is_zero()
        {
            return Login::Throttled(left);
        }
        if !self.attempts.contains_key(&client)
            && self.attempts.len() >= CLIENTS
            && let Some(quiet) = self.attempts.iter().min_by_key(|(_, a)| a.last).map(|(ip, _)| *ip)
        {
            self.attempts.remove(&quiet);
        }
        if same(attempt.trim().as_bytes(), self.code.as_bytes()) {
            self.attempts.remove(&client);
            let token = random_hex(32);
            if self.sessions.len() == SESSIONS {
                self.sessions.remove(0);
            }
            self.sessions.push(token.clone());
            return Login::Ok(token);
        }
        self.wrong += 1;
        if self.locked() {
            self.revision += 1;
            log::info!("web app: {MAX_WRONG} wrong codes; sign-in is locked until Wi-Fi transfer starts again");
            return Login::Locked;
        }
        let seen = self.attempts.entry(client).or_insert(Attempts { last: now, failures: 0, wait: THROTTLE });
        seen.last = now;
        seen.failures += 1;
        if seen.failures < ATTEMPTS {
            return Login::Wrong;
        }
        seen.failures = 0;
        seen.wait = (seen.wait * 2).min(MAX_THROTTLE);
        // Browsers already signed in stay signed in.
        let old = std::mem::take(&mut self.code);
        self.code = loop {
            let code = random_code();
            if code != old {
                break code;
            }
        };
        self.revision += 1;
        log::info!("web app: {ATTEMPTS} wrong codes; showing a new one");
        Login::NewCode
    }

    pub fn signed_in(&self, token: Option<&str>) -> bool {
        self.open || token.is_some_and(|token| self.sessions.iter().any(|s| same(s.as_bytes(), token.as_bytes())))
    }
}

/// Compares without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn random_bytes(out: &mut [u8]) {
    let read = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(out));
    // /dev/urandom is always there on Linux; never hand out a guessable code.
    read.expect("reading /dev/urandom");
}

/// Four digits, each equally likely.
pub fn random_code() -> String {
    loop {
        let mut bytes = [0u8; 2];
        random_bytes(&mut bytes);
        let n = u16::from_le_bytes(bytes);
        if n < 60_000 {
            return format!("{:04}", n % 10_000);
        }
    }
}

fn random_hex(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    random_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether a Host header names this server: one of `names` (lowercase:
/// the IP and the advertised name), any case, with an optional trailing
/// dot, and the server's port, which may be left out when it's 80.
pub fn host_allowed(host: &str, names: &[String], port: u16) -> bool {
    if host.starts_with('[') {
        return false; // IPv6 literals: the server only listens on IPv4.
    }
    let (name, given) = match host.rsplit_once(':') {
        Some((name, p)) => {
            // Plain digits only: no sign, no leading zero.
            if p.is_empty() || p.starts_with('0') || !p.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            match p.parse::<u16>() {
                Ok(p) => (name, Some(p)),
                Err(_) => return false,
            }
        }
        None => (host, None),
    };
    if given.unwrap_or(80) != port {
        return false;
    }
    let name = name.strip_suffix('.').unwrap_or(name);
    !name.is_empty() && names.iter().any(|n| n.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 20));
    const OTHER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 66));

    #[test]
    fn signs_in_with_the_code_and_throttles_attempts() {
        let start = Instant::now();
        let mut auth = Auth::with_code("4827".into());
        assert!(!auth.signed_in(None));
        assert_eq!(auth.login(OWNER, "1111", start), Login::Wrong);
        assert_eq!(
            auth.login(OWNER, "4827", start + Duration::from_millis(500)),
            Login::Throttled(Duration::from_millis(500))
        );
        let Login::Ok(token) = auth.login(OWNER, " 4827 ", start + Duration::from_secs(1)) else { panic!() };
        assert_eq!(token.len(), 64);
        assert!(auth.signed_in(Some(&token)));
        assert!(!auth.signed_in(Some("0".repeat(64).as_str())));
        assert!(!auth.signed_in(Some(&token[..63])));
        let Login::Ok(second) = auth.login(OWNER, "4827", start + Duration::from_secs(2)) else { panic!() };
        assert_ne!(token, second);
        assert!(auth.signed_in(Some(&token)) && auth.signed_in(Some(&second)));
    }

    #[test]
    fn five_wrong_codes_bring_a_new_one_and_keep_sessions() {
        let start = Instant::now();
        let mut auth = Auth::with_code("4827".into());
        let Login::Ok(token) = auth.login(OWNER, "4827", start) else { panic!() };
        let at = |s| start + Duration::from_secs(s);
        for s in 1..ATTEMPTS as u64 {
            assert_eq!(auth.login(OTHER, "0000", at(s)), Login::Wrong);
        }
        // A throttled try doesn't count, and doesn't hold back another address.
        assert_eq!(
            auth.login(OTHER, "0000", at(4) + Duration::from_millis(10)),
            Login::Throttled(Duration::from_millis(990))
        );
        assert_eq!(auth.login(OWNER, "1111", at(4) + Duration::from_millis(20)), Login::Wrong);
        assert_eq!(auth.login(OTHER, "0000", at(5)), Login::NewCode);
        assert_ne!(auth.code(), "4827");
        assert_eq!(auth.revision(), 1);
        assert!(auth.signed_in(Some(&token)));
        // The guesser now waits twice as long between attempts.
        assert_eq!(auth.login(OTHER, "4827", at(6)), Login::Throttled(Duration::from_secs(1)));
        assert_eq!(auth.login(OTHER, "4827", at(7)), Login::Wrong, "the old code no longer works");
        let code = auth.code().to_owned();
        assert!(matches!(auth.login(OWNER, &code, at(6)), Login::Ok(_)));
    }

    #[test]
    fn wrong_codes_from_many_addresses_lock_sign_in() {
        let start = Instant::now();
        let mut auth = Auth::with_code("4827".into());
        let Login::Ok(token) = auth.login(OWNER, "4827", start) else { panic!() };
        // Each address guesses fewer than ATTEMPTS times, so none brings a new
        // code, but together they reach the cap.
        let mut results = Vec::new();
        for n in 0..70u8 {
            let peer = IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 1, n));
            results.push(auth.login(peer, &format!("{:04}", 9000 + u16::from(n)), start));
        }
        let wrong = results.iter().filter(|r| **r == Login::Wrong).count();
        assert_eq!(wrong, MAX_WRONG as usize - 1);
        assert!(results[wrong..].iter().all(|r| *r == Login::Locked), "{results:?}");
        assert!(auth.locked());
        assert_eq!(auth.revision(), 1, "the Kindle redraws to say so");
        // Even the right code, from an address that never guessed, is refused.
        assert_eq!(auth.login(OWNER, "4827", start + Duration::from_secs(60)), Login::Locked);
        assert!(auth.signed_in(Some(&token)), "browsers already signed in keep working");
    }

    #[test]
    fn open_mode_signs_everyone_in_without_a_code() {
        let start = Instant::now();
        let mut auth = Auth::open();
        assert!(auth.is_open());
        assert!(auth.signed_in(None));
        assert!(auth.signed_in(Some("anything")));
        // No throttling or rotation, and no token to hand out.
        for attempt in ["", "0000", "4827", "longer than a code"] {
            assert_eq!(auth.login(OWNER, attempt, start), Login::Ok(String::new()), "{attempt:?}");
            assert_eq!(auth.login(OTHER, attempt, start), Login::Ok(String::new()), "{attempt:?}");
        }
        assert_eq!(auth.revision(), 0);
    }

    #[test]
    fn codes_are_four_digits() {
        for _ in 0..200 {
            let code = random_code();
            assert!(code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");
        }
    }

    #[test]
    fn checks_the_host() {
        let names = vec!["192.168.1.42".to_owned(), "verso-2.local".to_owned()];
        for ok in
            ["192.168.1.42", "192.168.1.42:80", "verso-2.local", "VERSO-2.Local", "verso-2.local.", "verso-2.local:80"]
        {
            assert!(host_allowed(ok, &names, 80), "{ok}");
        }
        for bad in [
            "",
            ":80",
            "verso.local",
            "evil.example",
            "192.168.1.42:8080",
            "192.168.1.42:",
            "192.168.1.42:080",
            "192.168.1.42:+80",
            "verso-2.local:80:80",
            "[::1]",
            "192.168.1.43",
            "192.168.1.42.evil.example",
        ] {
            assert!(!host_allowed(bad, &names, 80), "{bad}");
        }
        let local = vec!["127.0.0.1".to_owned(), "localhost".to_owned()];
        assert!(host_allowed("localhost:8080", &local, 8080));
        assert!(!host_allowed("localhost", &local, 8080), "the simulator's port must be given");
    }
}
