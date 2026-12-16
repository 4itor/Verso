use super::session::{self, Device, End, Event, Incoming, Space};
use super::wire::{Conn, Op, Stream};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, Cursor, Read, Write};

/// Calibre's side as bytes, read back `step` bytes at a time (to split
/// messages and books anywhere), with Verso's replies collected.
struct Script {
    input: Cursor<Vec<u8>>,
    step: usize,
    output: Vec<u8>,
    /// How often the device was told it's in use.
    active: usize,
}

impl Stream for Script {
    fn active(&mut self) {
        self.active += 1;
    }
}

impl Read for Script {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = buf.len().min(self.step);
        self.input.read(&mut buf[..len])
    }
}

impl Write for Script {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn frame(op: Op, payload: Value) -> Vec<u8> {
    let json = serde_json::to_vec(&json!([op as u8, payload])).unwrap();
    let mut bytes = json.len().to_string().into_bytes();
    bytes.extend(json);
    bytes
}

#[derive(Default)]
pub(super) struct Fake {
    password: String,
    info: Value,
    books: BTreeMap<String, Value>,
    received: BTreeMap<String, Vec<u8>>,
    refuse: Option<String>,
    events: Vec<Event>,
    /// Where events go too, as the connection's device sends them.
    pub(super) forward: Option<Box<dyn FnMut(Event) + Send>>,
    /// Runs when the device is dropped.
    #[allow(dead_code)]
    pub(super) on_drop: Option<OnDrop>,
}

pub(super) struct OnDrop(pub(super) Box<dyn FnMut() + Send>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        (self.0)();
    }
}

impl Device for Fake {
    type Part = Vec<u8>;
    type File = Cursor<Vec<u8>>;

    fn name(&self) -> String {
        "Kindle".into()
    }
    fn password(&self) -> String {
        self.password.clone()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["epub".into(), "pdf".into()]
    }
    fn space(&mut self) -> Space {
        Space { free: 1000, total: 4000 }
    }
    fn device_info(&self) -> Value {
        if self.info.is_null() { json!({}) } else { self.info.clone() }
    }
    fn set_device_info(&mut self, info: Value) {
        self.info = info;
    }
    fn books(&mut self) -> Vec<Value> {
        self.books.values().cloned().collect()
    }
    fn begin(&mut self, book: &Incoming) -> Result<(Vec<u8>, String), String> {
        if let Some(message) = &self.refuse {
            return Err(message.clone());
        }
        let name = book.lpath.rsplit('/').next().unwrap().to_owned();
        Ok((Vec::new(), if book.may_rename { name } else { book.lpath.to_owned() }))
    }
    fn finish(&mut self, part: Vec<u8>, lpath: &str, metadata: Value) -> Result<(), String> {
        self.received.insert(lpath.into(), part);
        self.books.insert(lpath.into(), metadata);
        Ok(())
    }
    fn update(&mut self, metadata: Value, _last: bool) {
        let lpath = metadata["lpath"].as_str().unwrap().to_owned();
        self.books.insert(lpath, metadata);
    }
    fn delete(&mut self, lpath: &str) -> Result<String, String> {
        Ok(self.books.remove(lpath).map(|book| book["uuid"].as_str().unwrap().to_owned()).unwrap_or_default())
    }
    fn open(&mut self, lpath: &str) -> Option<(Cursor<Vec<u8>>, u64)> {
        self.received.get(lpath).map(|bytes| (Cursor::new(bytes.clone()), bytes.len() as u64))
    }
    fn event(&mut self, event: Event) {
        if let Some(forward) = &mut self.forward {
            forward(event.clone());
        }
        self.events.push(event);
    }
}

/// Runs the script against `device` at every read size that matters (whole
/// and byte by byte); returns the end and Verso's replies as (op, payload).
fn converse(device: &mut Fake, script: &[Vec<u8>]) -> (End, Vec<(Op, Value)>) {
    let input: Vec<u8> = script.concat();
    let mut results = Vec::new();
    for step in [usize::MAX, 1] {
        let mut fake = Fake {
            password: device.password.clone(),
            info: device.info.clone(),
            books: device.books.clone(),
            refuse: device.refuse.clone(),
            ..Fake::default()
        };
        let mut conn = Conn::new(Script { input: Cursor::new(input.clone()), step, output: Vec::new(), active: 0 });
        let end = session::run(&mut conn, &mut fake).unwrap();
        let mut replies = Conn::new(Script {
            input: Cursor::new(conn.get_ref().output.clone()),
            step: usize::MAX,
            output: Vec::new(),
            active: 0,
        });
        let mut decoded = Vec::new();
        while let Some(frame) = replies.read_frame().unwrap() {
            decoded.push((frame.op.unwrap(), frame.payload));
        }
        results.push((end, decoded, fake));
    }
    let (end, replies, fake) = results.swap_remove(0);
    assert_eq!((&end, &replies), (&results[0].0, &results[0].1), "reading byte by byte changed the conversation");
    *device = fake;
    (end, replies)
}

#[test]
fn handshake_answers_the_password_challenge() {
    let init = |challenge: &str| {
        frame(
            Op::GetInitializationInfo,
            json!({ "serverProtocolVersion": 1, "passwordChallenge": challenge, "currentLibraryName": "Books" }),
        )
    };
    let mut device = Fake { password: "secret".into(), ..Fake::default() };
    let (end, replies) =
        converse(&mut device, &[init("2026-12-15T10:00:00+00:00"), frame(Op::GetDeviceInformation, json!({}))]);
    assert_eq!(end, End::Closed);
    let info = &replies[0].1;
    // sha1("secret" + challenge), lowercase hex.
    assert_eq!(info["passwordHash"], "01453e3ec8dcfed96fc2843b830ecb8dd1c99f5a");
    assert_eq!(info["versionOK"], true);
    assert_eq!(info["acceptedExtensions"], json!(["epub", "pdf"]));
    assert_eq!(device.events, [Event::Connected { library: "Books".into() }]);

    // No challenge: calibre has no password, and the hash is empty.
    let (_, replies) = converse(&mut device, &[init("")]);
    assert_eq!(replies[0].1["passwordHash"], "");

    // A refused password ends the session once the message is acknowledged.
    // It never shows as connected.
    let refused = frame(Op::DisplayMessage, json!({ "messageKind": 1 }));
    device.events.clear();
    let (end, replies) = converse(&mut device, &[init("x"), refused, frame(Op::Noop, json!({}))]);
    assert_eq!(end, End::WrongPassword);
    assert_eq!(replies.len(), 2);
    assert_eq!(device.events, []);
}

#[test]
fn a_book_and_the_message_right_behind_it_are_both_read() {
    let book = b"PK\x03\x04 not really an epub".to_vec();
    let send = frame(
        Op::SendBook,
        json!({
            "lpath": "Author/Title - Author.epub", "length": book.len(), "thisBook": 0, "totalBooks": 1,
            "wantsSendOkToSendbook": true, "canSupportLpathChanges": true,
            "metadata": { "title": "Title", "uuid": "u1", "thumbnail": [60, 80, "data"] },
        }),
    );
    let mut device = Fake::default();
    let (end, replies) = converse(&mut device, &[send, book.clone(), frame(Op::Noop, json!({ "ejecting": true }))]);
    assert_eq!(end, End::Ejected);
    assert_eq!(replies, [(Op::Ok, json!({ "lpath": "Title - Author.epub" })), (Op::Ok, json!({}))]);
    assert_eq!(device.received["Title - Author.epub"], book);
    let stored = &device.books["Title - Author.epub"];
    assert_eq!((&stored["lpath"], &stored["size"]), (&json!("Title - Author.epub"), &json!(book.len())));
    assert!(stored.get("thumbnail").is_none());
    assert_eq!(device.events.last(), Some(&Event::Received { title: "Title".into() }));
}

#[test]
fn a_refused_book_is_refused_before_its_bytes_or_skipped_after_them() {
    let send = |wants_ok: bool| {
        frame(
            Op::SendBook,
            json!({ "lpath": "a.epub", "length": 4, "wantsSendOkToSendbook": wants_ok, "metadata": {} }),
        )
    };
    let mut device = Fake { refuse: Some("No space".into()), ..Fake::default() };
    let (_, replies) = converse(&mut device, &[send(true), frame(Op::FreeSpace, json!({}))]);
    assert_eq!(replies[0], (Op::Error, json!({ "message": "No space" })));
    assert_eq!(replies[1], (Op::Ok, json!({ "free_space_on_device": 1000 })));

    // Without the go-ahead calibre sends the bytes regardless.
    let (_, replies) = converse(&mut device, &[send(false), b"EPUB".to_vec(), frame(Op::FreeSpace, json!({}))]);
    assert_eq!(replies, [(Op::Ok, json!({ "free_space_on_device": 1000 }))]);
    assert!(device.received.is_empty());
}

#[test]
fn the_book_list_follows_calibres_cache() {
    let book = |lpath: &str, uuid: &str| json!({ "lpath": lpath, "uuid": uuid, "last_modified": "2026-01-01T00:00:00+00:00", "title": uuid });
    let books =
        BTreeMap::from([("a.epub".to_owned(), book("a.epub", "ua")), ("b.pdf".to_owned(), book("b.pdf", "ub"))]);
    let mut device = Fake { books: books.clone(), ..Fake::default() };

    // Cached: short records, then the full metadata of the misses calibre
    // asks for by priKey (sent all at once, with no reply to the NOOPs).
    let (_, replies) = converse(
        &mut device,
        &[
            frame(Op::GetBookCount, json!({ "willUseCachedMetadata": true })),
            frame(Op::Noop, json!({ "count": 1 })),
            frame(Op::Noop, json!({ "priKey": 1 })),
            frame(Op::Noop, json!({})),
        ],
    );
    assert_eq!(replies[0].1["count"], 2);
    assert_eq!(
        replies[2].1,
        json!({ "priKey": 1, "uuid": "ub", "lpath": "b.pdf", "last_modified": "2026-01-01T00:00:00+00:00", "extension": "pdf" })
    );
    assert_eq!(replies[3], (Op::Ok, books["b.pdf"].clone()));
    assert_eq!(replies[4], (Op::Ok, json!({})));
    assert_eq!(replies.len(), 5);

    // Uncached: full metadata straight away.
    let (_, replies) = converse(&mut device, &[frame(Op::GetBookCount, json!({ "willUseCachedMetadata": false }))]);
    assert_eq!(replies[1..], [(Op::Ok, books["a.epub"].clone()), (Op::Ok, books["b.pdf"].clone())]);

    // Metadata updates get no reply.
    let newer = json!({ "lpath": "a.epub", "uuid": "ua", "title": "New" });
    let (_, replies) = converse(
        &mut device,
        &[
            frame(Op::SendBooklists, json!({ "count": 1 })),
            frame(Op::SendBookMetadata, json!({ "index": 0, "count": 1, "data": newer })),
        ],
    );
    assert!(replies.is_empty());
    assert_eq!(device.books["a.epub"]["title"], "New");
}

#[test]
fn deleting_answers_once_and_then_once_per_book() {
    let books = BTreeMap::from([("a.epub".to_owned(), json!({ "lpath": "a.epub", "uuid": "ua" }))]);
    let mut device = Fake { books, ..Fake::default() };
    let (_, replies) = converse(&mut device, &[frame(Op::DeleteBook, json!({ "lpaths": ["a.epub", "gone.epub"] }))]);
    assert_eq!(replies, [(Op::Ok, json!({})), (Op::Ok, json!({ "uuid": "ua" })), (Op::Ok, json!({ "uuid": "" }))]);
    assert!(device.books.is_empty());
}

#[test]
fn malformed_messages_are_errors() {
    for bad in [&b"[0,{}]"[..], b"12x[0,{}]", b"9999999999[", b"5[0,{"] {
        let mut conn =
            Conn::new(Script { input: Cursor::new(bad.to_vec()), step: usize::MAX, output: Vec::new(), active: 0 });
        assert!(conn.read_frame().is_err(), "{}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn calibres_keep_alive_alone_doesnt_keep_the_device_awake() {
    let active = |script: Vec<Vec<u8>>| {
        let input = Cursor::new(script.concat());
        let mut conn = Conn::new(Script { input, step: usize::MAX, output: Vec::new(), active: 0 });
        session::run(&mut conn, &mut Fake::default()).unwrap();
        conn.get_ref().active
    };
    assert_eq!(active(vec![frame(Op::Noop, json!({})); 3]), 0);
    assert_eq!(active(vec![frame(Op::Noop, json!({})), frame(Op::FreeSpace, json!({}))]), 1);
}
