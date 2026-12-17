//! The web app's server: one accept
//! thread and one thread per connection, at most MAX_CONNECTIONS at once;
//! more wait in the listen backlog. One address beyond MAX_PER_CLIENT is
//! closed at once. Stopping closes every connection, which
//! wakes any read or write in progress, and joins every thread before it
//! returns, so whatever a handler was writing is cleaned up by then. Long
//! work away from the socket (unpacking, copying, deleting folders) checks
//! the body's `Stop` so it doesn't hold Done up.
//!
//! It logs the first connection from each address, how every large upload
//! or download ended, and on stop how many requests it served: whether a
//! browser reached the Kindle at all is the first question a report about
//! Wi-Fi transfer asks.

use crate::lock::MutexExt;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::http::{Body, Conn, HeadError, MIN_RATE, Request, Response, SOCKET_TIMEOUT, STALL};

/// Browsers open up to 6 connections to a host.
pub const MAX_PER_CLIENT: usize = 6;
/// Room for two browsers at once, so one address holding all its
/// connections can't keep another device out.
pub const MAX_CONNECTIONS: usize = 2 * MAX_PER_CLIENT;
/// An open connection with no request in progress is closed after this.
const KEEP_ALIVE: Duration = Duration::from_secs(5);
/// Connection threads need little stack: bodies go through the
/// connection's heap buffer.
const STACK: usize = 256 * 1024;
/// What's left of a body nobody read is read and dropped up to this size,
/// so the connection can serve the next request; beyond it, it's closed.
const DRAIN: u64 = 64 * 1024;
/// Uploads and downloads larger than this are logged with how they ended.
const LOGGED_TRANSFER: u64 = 1024 * 1024;

/// Answers requests. Runs on connection threads.
pub trait Handler: Send + Sync + 'static {
    fn handle(&self, request: &Request, body: &mut Body<'_>) -> Response;
}

/// How long the server waits for a client: tests shorten these.
#[derive(Clone, Copy)]
pub struct Timeouts {
    pub keep_alive: Duration,
    pub stall: Duration,
    /// Bytes a second, see `MIN_RATE`.
    pub min_rate: f64,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self { keep_alive: KEEP_ALIVE, stall: STALL, min_rate: MIN_RATE }
    }
}

pub struct Server {
    shared: Arc<Shared>,
    listener: Arc<TcpListener>,
    accept: Option<JoinHandle<()>>,
}

struct Shared {
    cancel: Arc<AtomicBool>,
    conns: Mutex<Conns>,
    /// A connection closed, or the server is stopping.
    changed: Condvar,
    in_flight: AtomicUsize,
    last_activity: Mutex<Instant>,
    /// Called when `in_flight` drops to 0 so the UI loop can re-arm its idle timer.
    on_idle: Option<Box<dyn Fn() + Send + Sync>>,
    timeouts: Timeouts,
    stats: Mutex<Stats>,
    /// When the server started listening, for the first connection's log line.
    started: Instant,
}

/// What the server saw, for the log line on stop.
#[derive(Default)]
struct Stats {
    connections: usize,
    requests: usize,
    /// Each client address, in the order first seen.
    clients: Vec<IpAddr>,
}

#[derive(Default)]
struct Conns {
    next: u64,
    /// A second handle on each open socket, to shut it down on stop, and
    /// its client's address.
    open: HashMap<u64, (TcpStream, IpAddr)>,
    threads: Vec<JoinHandle<()>>,
}

impl Shared {
    fn conns(&self) -> MutexGuard<'_, Conns> {
        self.conns.lock_unpoisoned()
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn stats(&self) -> MutexGuard<'_, Stats> {
        self.stats.lock_unpoisoned()
    }
}

/// Counts a request as in progress until dropped.
struct Active<'a>(&'a Shared);

impl<'a> Active<'a> {
    fn begin(shared: &'a Shared) -> Self {
        shared.in_flight.fetch_add(1, Ordering::SeqCst);
        Self(shared)
    }
}

impl Drop for Active<'_> {
    fn drop(&mut self) {
        *self.0.last_activity.lock_unpoisoned() = Instant::now();
        if self.0.in_flight.fetch_sub(1, Ordering::SeqCst) == 1
            && let Some(on_idle) = &self.0.on_idle
        {
            on_idle();
        }
    }
}

impl Server {
    /// Listens on `addr` and serves until stopped (or dropped).
    #[cfg(test)]
    pub fn start(addr: SocketAddr, handler: Arc<dyn Handler>, timeouts: Timeouts) -> io::Result<Server> {
        Self::start_with_idle_hook(addr, handler, timeouts, None)
    }

    /// Like `start`, calling `on_idle` whenever the last in-flight request finishes.
    pub fn start_with_idle_hook(
        addr: SocketAddr,
        handler: Arc<dyn Handler>,
        timeouts: Timeouts,
        on_idle: Option<Box<dyn Fn() + Send + Sync>>,
    ) -> io::Result<Server> {
        let listener = Arc::new(TcpListener::bind(addr)?);
        let addr = listener.local_addr()?;
        let shared = Arc::new(Shared {
            cancel: Arc::default(),
            conns: Mutex::default(),
            changed: Condvar::new(),
            in_flight: AtomicUsize::new(0),
            last_activity: Mutex::new(Instant::now()),
            on_idle,
            timeouts,
            stats: Mutex::default(),
            started: Instant::now(),
        });
        let accept = {
            let (shared, listener) = (shared.clone(), listener.clone());
            std::thread::Builder::new()
                .name("web-accept".into())
                .stack_size(STACK)
                .spawn(move || accept_loop(&listener, &shared, &handler))?
        };
        log::info!("web app: serving on {addr}");
        Ok(Server { shared, listener, accept: Some(accept) })
    }

    #[cfg(test)]
    pub fn addr(&self) -> SocketAddr {
        self.listener.local_addr().unwrap()
    }

    /// When the last request ended, while none is in progress.
    pub fn idle_since(&self) -> Option<Instant> {
        if self.shared.in_flight.load(Ordering::SeqCst) > 0 {
            return None;
        }
        Some(*self.shared.last_activity.lock_unpoisoned())
    }

    /// Closes every connection and waits for all threads to finish.
    pub fn stop(&mut self) {
        let Some(accept) = self.accept.take() else { return };
        let started = Instant::now();
        self.shared.cancel.store(true, Ordering::SeqCst);
        // Wakes the blocked accept (Linux returns EINVAL from it).
        // SAFETY: shutdown(2) on the listener's open descriptor.
        unsafe { libc::shutdown(self.listener.as_raw_fd(), libc::SHUT_RDWR) };
        self.shared.changed.notify_all();
        let _ = accept.join();
        let (open, threads) = {
            let mut conns = self.shared.conns();
            (std::mem::take(&mut conns.open), std::mem::take(&mut conns.threads))
        };
        for (stream, _) in open.values() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        let count = threads.len();
        for thread in threads {
            let _ = thread.join();
        }
        let stats = self.shared.stats();
        let clients = stats.clients.iter().map(IpAddr::to_string).collect::<Vec<_>>();
        log::info!(
            "web app: stopped in {:?}: {} request(s) on {} connection(s) from {} ({count} thread(s) joined)",
            started.elapsed(),
            stats.requests,
            stats.connections,
            if clients.is_empty() { "no device".to_owned() } else { clients.join(", ") },
        );
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(listener: &TcpListener, shared: &Arc<Shared>, handler: &Arc<dyn Handler>) {
    loop {
        {
            let mut conns = shared.conns();
            while conns.open.len() >= MAX_CONNECTIONS && !shared.cancelled() {
                conns = shared.changed.wait(conns).unwrap_or_else(|e| e.into_inner());
            }
        }
        if shared.cancelled() {
            return;
        }
        let (stream, peer) = match listener.accept() {
            Ok(accepted) => accepted,
            Err(_) if shared.cancelled() => return,
            Err(e) => {
                // Out of descriptors or memory: wait instead of spinning.
                log::warn!("web app: accept: {e}");
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
        };
        if shared.cancelled() {
            return;
        }
        let client = peer.ip();
        {
            let mut stats = shared.stats();
            stats.connections += 1;
            if !stats.clients.contains(&client) {
                stats.clients.push(client);
                log::info!("web app: first connection from {client}, {:.1?} after serving", shared.started.elapsed());
            }
        }
        let ready = stream
            .set_read_timeout(Some(SOCKET_TIMEOUT))
            .and_then(|()| stream.set_write_timeout(Some(SOCKET_TIMEOUT)))
            .and_then(|()| stream.set_nodelay(true))
            .and_then(|()| stream.try_clone());
        let handle = match ready {
            Ok(handle) => handle,
            Err(e) => {
                log::warn!("web app: preparing a connection: {e}");
                continue;
            }
        };
        let mut conns = shared.conns();
        if conns.open.values().filter(|(_, ip)| *ip == client).count() >= MAX_PER_CLIENT {
            // Closed unanswered: a browser keeps within the limit.
            log::debug!("web app: refused a connection beyond {MAX_PER_CLIENT} from {client}");
            continue;
        }
        conns.threads.retain(|t| !t.is_finished());
        let id = conns.next;
        conns.next += 1;
        conns.open.insert(id, (handle, client));
        let spawned = {
            let (shared, handler) = (shared.clone(), handler.clone());
            std::thread::Builder::new().name("web-conn".into()).stack_size(STACK).spawn(move || {
                serve(stream, client, &shared, &*handler);
                shared.conns().open.remove(&id);
                shared.changed.notify_all();
            })
        };
        match spawned {
            Ok(thread) => conns.threads.push(thread),
            Err(e) => {
                log::warn!("web app: starting a connection thread: {e}");
                conns.open.remove(&id);
            }
        }
    }
}

/// Serves requests on one connection until it closes, goes quiet or the
/// server stops.
fn serve(stream: TcpStream, client: IpAddr, shared: &Shared, handler: &dyn Handler) {
    let mut conn = Conn::new(stream, shared.cancel.clone(), shared.timeouts.stall, shared.timeouts.min_rate);
    loop {
        let mut request = match conn.read_head(shared.timeouts.keep_alive) {
            Ok(request) => request,
            Err(HeadError::Closed) => return,
            Err(HeadError::Status(status, why)) => {
                shared.stats().requests += 1;
                log::debug!("web app: refused a request: {status} {why}");
                let _active = Active::begin(shared);
                let mut response = Response::text(status, why);
                if conn.respond(&mut response, false).is_ok() {
                    conn.linger();
                }
                return;
            }
        };
        request.client = client;
        shared.stats().requests += 1;
        let active = Active::begin(shared);
        let started = Instant::now();
        let mut body = conn.body(request.content_length, request.expect_continue);
        let mut response = handler.handle(&request, &mut body);
        log::debug!("web app: {:?} {} → {}", request.method, request.path, response.status);
        let received = request.content_length - body.remaining();
        let failure = body.failure().map(str::to_owned);
        // An unread body is dropped if it's small; a broken one ends the
        // connection. So does one refused unread (signed out, forbidden, too
        // large): a client that isn't signed in can't keep it by sending slowly.
        let drain = !matches!(response.status, 401 | 403 | 413);
        let finished = !body.failed() && (body.remaining() == 0 || drain && body.skip(DRAIN).unwrap_or(false));
        let broken = body.failed();
        let keep_alive = request.keep_alive && finished && !shared.cancelled();
        let sending = response.body.len();
        let sent = conn.respond(&mut response, keep_alive);
        drop(active);
        if request.content_length > LOGGED_TRANSFER {
            log::info!(
                "web app: {} {} from {client}: {}, received {}{}",
                request.method.name(),
                request.path,
                response.status,
                progress(received, request.content_length, started.elapsed()),
                // Stopping shuts the socket down, which reads as the client closing.
                failure.map_or_else(String::new, |why| if shared.cancelled() {
                    format!(" (Wi-Fi transfer stopped on the {})", crate::platform::device_name())
                } else {
                    format!(" ({why})")
                }),
            );
        }
        if sending > LOGGED_TRANSFER {
            log::info!(
                "web app: {} {} from {client}: {}, {}",
                request.method.name(),
                request.path,
                response.status,
                match &sent {
                    Ok(()) => format!("sent {}", progress(sending, sending, started.elapsed())),
                    Err(e) => format!(
                        "sending {:.1} MB stopped after {:.1} s ({e})",
                        sending as f64 / 1e6,
                        started.elapsed().as_secs_f64()
                    ),
                },
            );
        }
        if sent.is_err() || !keep_alive {
            if sent.is_ok() && !finished && !broken {
                conn.linger();
            }
            return;
        }
    }
}

/// "12.3 MB in 4.1 s (3.0 MB/s)", or "9.0 of 12.3 MB in …" when it stopped short.
fn progress(done: u64, total: u64, took: Duration) -> String {
    let mb = |bytes: u64| bytes as f64 / 1e6;
    let of = if done == total { String::new() } else { format!("{:.1} of ", mb(done)) };
    let secs = took.as_secs_f64();
    let rate = if secs > 0.0 { format!(" ({:.1} MB/s)", mb(done) / secs) } else { String::new() };
    format!("{of}{:.1} MB in {secs:.1} s{rate}", mb(total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::intake::PartFile;
    use std::io::{Read, Write};
    use std::path::PathBuf;

    /// Answers "ok" to GET, 16 MB of zeros to GET /big; PUT /upload streams the body into a part file
    /// in the folder and keeps it as "upload" when complete.
    struct Test {
        dir: PathBuf,
        started: AtomicUsize,
    }

    impl Handler for Test {
        fn handle(&self, request: &Request, body: &mut Body<'_>) -> Response {
            self.started.fetch_add(1, Ordering::SeqCst);
            if request.path == "/upload" {
                let mut part = PartFile::create(self.dir.join("upload.part")).unwrap();
                return match io::copy(body, &mut part) {
                    Ok(_) => {
                        part.finish(&self.dir.join("upload")).unwrap();
                        Response::text(201, "kept")
                    }
                    Err(e) => Response::text(400, &e.to_string()),
                };
            }
            if request.path == "/big" {
                return Response::new(200).body("application/octet-stream", vec![0; 16 << 20]);
            }
            Response::text(200, &format!("ok {}", request.path))
        }
    }

    fn server(timeouts: Timeouts) -> (Server, Arc<Test>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let handler = Arc::new(Test { dir: dir.path().to_owned(), started: AtomicUsize::new(0) });
        let server = Server::start("127.0.0.1:0".parse().unwrap(), handler.clone(), timeouts).unwrap();
        (server, handler, dir)
    }

    fn connect(server: &Server) -> TcpStream {
        let stream = TcpStream::connect(server.addr()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream
    }

    /// Reads one response; its status and body.
    fn response(stream: &mut TcpStream) -> (u16, String) {
        let mut head = Vec::new();
        let mut byte = [0];
        while !head.ends_with(b"\r\n\r\n") {
            assert_eq!(stream.read(&mut byte).unwrap(), 1, "connection closed: {:?}", String::from_utf8_lossy(&head));
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).unwrap();
        let status = head[9..12].parse().unwrap();
        let length: usize =
            head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).map_or(0, |v| v.trim().parse().unwrap());
        let mut body = vec![0; length];
        stream.read_exact(&mut body).unwrap();
        (status, String::from_utf8(body).unwrap())
    }

    fn closed(stream: &mut TcpStream) -> bool {
        let mut byte = [0];
        matches!(stream.read(&mut byte), Ok(0) | Err(_))
    }

    #[test]
    fn serves_requests_on_a_kept_alive_connection() {
        let (server, handler, _dir) = server(Timeouts::default());
        let mut c = connect(&server);
        c.write_all(b"GET /a HTTP/1.1\r\nHost: x\r\n\r\nGET /b HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(response(&mut c), (200, "ok /a".into()));
        assert_eq!(response(&mut c), (200, "ok /b".into()));
        // A small body nobody reads is dropped; the connection goes on.
        c.write_all(b"POST /c HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\n\r\nabcGET /d HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        assert_eq!(response(&mut c), (200, "ok /c".into()));
        assert_eq!(response(&mut c), (200, "ok /d".into()));
        c.write_all(b"GET /e HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        assert_eq!(response(&mut c), (200, "ok /e".into()));
        assert!(closed(&mut c));
        assert_eq!(handler.started.load(Ordering::SeqCst), 5);
    }

    #[test]
    fn refuses_malformed_truncated_and_oversized_requests() {
        let (server, handler, _dir) =
            server(Timeouts { keep_alive: Duration::from_millis(300), ..Timeouts::default() });
        let mut c = connect(&server);
        c.write_all(b"GET / HTTP/1.1\r\nBroken header\r\n\r\n").unwrap();
        assert_eq!(response(&mut c).0, 400);
        assert!(closed(&mut c));

        let mut c = connect(&server);
        c.write_all(&[b'a'; 9000]).unwrap();
        assert_eq!(response(&mut c).0, 431);
        assert!(closed(&mut c));

        let mut c = connect(&server);
        let mut head = b"GET / HTTP/1.1\r\nHost: x\r\nX-Long: ".to_vec();
        head.extend([b'a'; 8200]);
        head.extend(b"\r\n\r\n");
        c.write_all(&head).unwrap();
        assert_eq!(response(&mut c).0, 431);

        // Cut off in the head: closed without an answer to read.
        let mut c = connect(&server);
        c.write_all(b"GET / HTTP/1.1\r\nHo").unwrap();
        c.shutdown(Shutdown::Write).unwrap();
        let mut rest = String::new();
        let _ = c.read_to_string(&mut rest);
        assert!(rest.is_empty() || rest.starts_with("HTTP/1.1 400"), "{rest}");

        // Cut off in the body: the upload is dropped with its part file.
        let mut c = connect(&server);
        c.write_all(b"PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\nshort").unwrap();
        c.shutdown(Shutdown::Write).unwrap();
        assert_eq!(response(&mut c).0, 400);
        assert!(!handler.dir.join("upload.part").exists() && !handler.dir.join("upload").exists());

        // An idle keep-alive connection is closed.
        let mut c = connect(&server);
        let started = Instant::now();
        assert!(closed(&mut c));
        assert!(started.elapsed() < Duration::from_secs(3));
        assert_eq!(handler.started.load(Ordering::SeqCst), 1, "only the upload reached the handler");
    }

    #[test]
    fn answers_expect_continue_when_the_body_is_first_read() {
        let (server, handler, _dir) = server(Timeouts::default());
        let mut c = connect(&server);
        c.write_all(b"PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nExpect: 100-continue\r\n\r\n").unwrap();
        // The client waits for the interim response before sending anything.
        assert_eq!(response(&mut c).0, 100);
        c.write_all(b"data").unwrap();
        assert_eq!(response(&mut c), (201, "kept".into()));
        assert_eq!(std::fs::read(handler.dir.join("upload")).unwrap(), b"data");

        // A request answered without reading the body isn't invited to send it.
        c.write_all(b"POST /x HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nExpect: 100-continue\r\n\r\n").unwrap();
        assert_eq!(response(&mut c), (200, "ok /x".into()));
        assert!(closed(&mut c));

        let mut c = connect(&server);
        c.write_all(b"PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nExpect: 200-ok\r\n\r\n").unwrap();
        assert_eq!(response(&mut c).0, 417);
        assert!(closed(&mut c));
    }

    #[test]
    fn keeps_a_complete_upload() {
        let (server, handler, _dir) = server(Timeouts::default());
        let mut c = connect(&server);
        let data = vec![7u8; 300_000];
        c.write_all(format!("PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n", data.len()).as_bytes())
            .unwrap();
        c.write_all(&data).unwrap();
        assert_eq!(response(&mut c), (201, "kept".into()));
        assert_eq!(std::fs::read(handler.dir.join("upload")).unwrap(), data);
        assert!(!handler.dir.join("upload.part").exists());
    }

    #[test]
    fn stopping_during_a_stalled_upload_deletes_the_part_file_and_joins() {
        let (mut server, handler, _dir) = server(Timeouts::default());
        let mut c = connect(&server);
        c.write_all(b"PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: 1000000\r\n\r\n").unwrap();
        c.write_all(&[1u8; 100_000]).unwrap();
        let part = handler.dir.join("upload.part");
        let started = Instant::now();
        while std::fs::metadata(&part).map_or(0, |m| m.len()) < 100_000 {
            assert!(started.elapsed() < Duration::from_secs(5), "the upload didn't start");
            std::thread::sleep(Duration::from_millis(10));
        }
        // Idle connections and the accept thread are stopped too.
        let _idle = connect(&server);
        let started = Instant::now();
        server.stop();
        assert!(started.elapsed() < Duration::from_secs(2), "stop took {:?}", started.elapsed());
        assert!(!part.exists(), "the part file is gone once stop returns");
        assert!(!handler.dir.join("upload").exists());
        assert!(TcpStream::connect(server.addr()).is_err(), "nothing listens after stop");
    }

    #[test]
    fn a_client_that_stops_sending_is_given_up() {
        let stall = Duration::from_millis(500);
        let (server, handler, _dir) = server(Timeouts { stall, ..Timeouts::default() });
        let mut c = connect(&server);
        c.write_all(b"PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: 1000\r\n\r\nabc").unwrap();
        let (status, _) = response(&mut c);
        assert_eq!(status, 400);
        assert!(closed(&mut c));
        assert!(!handler.dir.join("upload.part").exists());
    }

    #[test]
    fn a_client_that_sends_a_byte_now_and_then_is_given_up() {
        let stall = Duration::from_millis(500);
        let (server, handler, _dir) = server(Timeouts { stall, ..Timeouts::default() });
        let mut c = connect(&server);
        c.write_all(b"PUT /upload HTTP/1.1\r\nHost: x\r\nContent-Length: 1000\r\n\r\n").unwrap();
        let started = Instant::now();
        // Never quiet for a whole STALL, but far below the minimum rate.
        while c.write_all(b"a").is_ok() && started.elapsed() < Duration::from_secs(5) {
            c.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
            let mut byte = [0];
            if c.read(&mut byte).is_ok_and(|n| n > 0) {
                break;
            }
        }
        assert!(started.elapsed() < Duration::from_secs(3), "held for {:?}", started.elapsed());
        assert!(!handler.dir.join("upload.part").exists());
    }

    #[test]
    fn a_client_that_sends_only_blank_lines_is_given_up() {
        let (server, _handler, _dir) =
            server(Timeouts { keep_alive: Duration::from_millis(300), ..Timeouts::default() });
        let mut c = connect(&server);
        let started = Instant::now();
        // Blank lines may lead a request, but never stop the idle time.
        while c.write_all(&b"\r\n".repeat(512)).is_ok() && started.elapsed() < Duration::from_secs(5) {}
        assert!(started.elapsed() < Duration::from_secs(3), "held for {:?}", started.elapsed());
    }

    #[test]
    fn a_client_that_reads_too_slowly_is_given_up() {
        // A high rate, so what the loopback socket buffers hold earns little time.
        let timeouts = Timeouts { stall: Duration::from_millis(500), min_rate: 10e6, ..Timeouts::default() };
        let (server, _handler, _dir) = server(timeouts);
        let mut c = connect(&server);
        c.write_all(b"GET /big HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(c.read(&mut [0]).unwrap(), 1, "the response started");
        assert!(server.idle_since().is_none(), "the response is in flight");
        let started = Instant::now();
        // Never quiet for a whole STALL (each read opens the window enough for
        // the server to write again), but far below the minimum rate.
        let mut chunk = vec![0; 64 * 1024];
        while server.idle_since().is_none() {
            assert!(started.elapsed() < Duration::from_secs(5), "held for {:?}", started.elapsed());
            let _ = c.read(&mut chunk);
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    /// Connects from `from`, one of the loopback addresses.
    fn connect_from(server: &Server, from: std::net::Ipv4Addr) -> TcpStream {
        use std::os::fd::FromRawFd;
        let SocketAddr::V4(to) = server.addr() else { unreachable!() };
        let sockaddr = |ip: std::net::Ipv4Addr, port: u16| libc::sockaddr_in {
            sin_family: libc::AF_INET as libc::sa_family_t,
            sin_port: port.to_be(),
            sin_addr: libc::in_addr { s_addr: u32::from(ip).to_be() },
            sin_zero: [0; 8],
        };
        let (local, remote) = (sockaddr(from, 0), sockaddr(*to.ip(), to.port()));
        let len = size_of::<libc::sockaddr_in>() as libc::socklen_t;
        // SAFETY: a new socket owned by the stream; both addresses outlive the calls.
        let stream = unsafe {
            let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
            assert!(fd >= 0, "socket: {}", io::Error::last_os_error());
            let stream = TcpStream::from_raw_fd(fd);
            assert_eq!(libc::bind(fd, (&raw const local).cast(), len), 0, "bind: {}", io::Error::last_os_error());
            assert_eq!(libc::connect(fd, (&raw const remote).cast(), len), 0, "{}", io::Error::last_os_error());
            stream
        };
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream
    }

    #[test]
    fn limits_connections_and_tracks_activity() {
        let (server, _handler, _dir) = server(Timeouts::default());
        let [a, b, c] = [1, 2, 3].map(|n| std::net::Ipv4Addr::new(127, 0, 0, n));
        let mut idle = (0..MAX_PER_CLIENT).map(|_| connect_from(&server, a)).collect::<Vec<_>>();
        std::thread::sleep(Duration::from_millis(100));
        // One address beyond its share is closed at once.
        let mut extra = connect_from(&server, a);
        let started = Instant::now();
        assert!(closed(&mut extra) && started.elapsed() < Duration::from_secs(2), "kept beyond the per-address limit");
        idle.extend((0..MAX_CONNECTIONS - MAX_PER_CLIENT).map(|_| connect_from(&server, b)));
        std::thread::sleep(Duration::from_millis(100));
        let mut waiting = connect_from(&server, c);
        waiting.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
        waiting.write_all(b"GET /late HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut byte = [0];
        assert!(waiting.read(&mut byte).is_err(), "served beyond the limit");
        let before = server.idle_since().unwrap();
        drop(idle);
        waiting.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert_eq!(response(&mut waiting), (200, "ok /late".into()));
        // The response reaches the client before the serving thread finishes
        // the request's bookkeeping, so the idle stamp can still be pending;
        // wait for it instead of racing it.
        let deadline = Instant::now() + Duration::from_secs(5);
        while server.idle_since().is_none_or(|at| at <= before) {
            assert!(Instant::now() < deadline, "a finished request restarts the idle time");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn notifies_when_last_in_flight_request_finishes() {
        let dir = tempfile::tempdir().unwrap();
        let handler = Arc::new(Test { dir: dir.path().to_owned(), started: AtomicUsize::new(0) });
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        let server = Server::start_with_idle_hook(
            "127.0.0.1:0".parse().unwrap(),
            handler,
            Timeouts::default(),
            Some(Box::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            })),
        )
        .unwrap();
        let mut c = connect(&server);
        c.write_all(b"GET /ping HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        assert_eq!(response(&mut c), (200, "ok /ping".into()));
        let deadline = Instant::now() + Duration::from_secs(5);
        while wakes.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < deadline, "on_idle was not called when request finished");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(server.idle_since().is_some());
    }
}
