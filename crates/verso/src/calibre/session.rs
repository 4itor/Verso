//! One connection's conversation with calibre. Calibre leads: it sends a
//! request and Verso answers, except for the messages calibre sends without
//! waiting (`SEND_BOOKLISTS`, `SEND_BOOK_METADATA`, the `NOOP`s that carry
//! `count` or `priKey`), which must get no reply or the stream falls out of
//! step. [`run`] answers requests until calibre ejects the device or closes
//! the connection. Everything about storage is behind [`Device`], so the
//! whole conversation is tested over a byte script.
//!
//! The book list follows calibre's cache: with `canUseCachedMetadata`
//! calibre first gets one short record per book (`priKey`, `uuid`, `lpath`,
//! `last_modified`), then asks for the full metadata of the books it hasn't
//! cached by their `priKey`, the book's index in the list sent.

use super::wire::{Conn, Frame, Op, Stream};
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use std::io::{self, Read, Write};

/// The only protocol version calibre has spoken.
const PROTOCOL_VERSION: u64 = 1;
/// The most book bytes calibre writes at once.
const PACKET_LEN: u64 = 4096;
/// Calibre's thumbnail height. Verso shows the book's own cover and drops
/// the thumbnail from stored metadata ([`strip`]).
const COVER_HEIGHT: u64 = 240;
const MESSAGE_PASSWORD_ERROR: u64 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Space {
    pub free: u64,
    pub total: u64,
}

/// A book calibre is about to send.
#[derive(Debug)]
pub struct Incoming<'a> {
    pub lpath: &'a str,
    pub length: u64,
    pub metadata: &'a Value,
    /// Whether calibre accepts another `lpath` for it in the reply.
    pub may_rename: bool,
}

/// What the session tells the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Connected { library: String },
    Receiving { title: String, this: u64, total: u64 },
    Received { title: String },
    Failed { title: String, message: String },
    Deleted { count: usize },
    Message(String),
}

/// How a session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// The user disconnected in calibre.
    Ejected,
    /// Calibre closed the connection.
    Closed,
    /// Calibre refused the password.
    WrongPassword,
    /// Calibre is connected to another device, named here.
    Busy(String),
}

/// Where books from calibre are kept, and what is known about them.
pub trait Device {
    /// Where a book being received is written.
    type Part: Write;
    type File: Read;

    /// How calibre names the device.
    fn name(&self) -> String;
    /// The password calibre asks for, or empty.
    fn password(&self) -> String;
    /// Book extensions accepted, lowercase without the dot.
    fn extensions(&self) -> Vec<String>;
    fn space(&mut self) -> Space;
    /// What calibre last stored about this device (`{}` the first time).
    fn device_info(&self) -> Value;
    fn set_device_info(&mut self, info: Value);
    /// The full metadata of every book from calibre, each with its `lpath`.
    fn books(&mut self) -> Vec<Value>;
    /// Starts receiving a book: where to write it and its final `lpath`, or
    /// why it can't be received.
    fn begin(&mut self, book: &Incoming) -> Result<(Self::Part, String), String>;
    /// Adds a fully written book to the library and records `metadata`.
    fn finish(&mut self, part: Self::Part, lpath: &str, metadata: Value) -> Result<(), String>;
    /// Calibre's newer metadata for a book on the device; `last` when it's
    /// the last of the batch calibre streams, so the device can save once.
    fn update(&mut self, metadata: Value, last: bool);
    /// Deletes a book: its uuid (empty if it wasn't known), or why the book
    /// is still there.
    fn delete(&mut self, lpath: &str) -> Result<String, String>;
    /// A book's file and length, for calibre to copy it back.
    fn open(&mut self, lpath: &str) -> Option<(Self::File, u64)>;
    fn event(&mut self, event: Event);
}

/// Answers calibre until the session ends.
pub fn run<S: Stream, D: Device>(conn: &mut Conn<S>, device: &mut D) -> io::Result<End> {
    let mut session = Session { conn, device, listed: Vec::new(), library: None };
    loop {
        let Some(frame) = session.conn.read_frame()? else {
            return Ok(End::Closed);
        };
        // Calibre's bare NOOP comes every few seconds while it stays
        // connected, and it doesn't keep the device awake: one left connected
        // sleeps (and disconnects) like an idle device.
        if frame.op != Some(Op::Noop) || frame.payload.as_object().is_some_and(|map| !map.is_empty()) {
            session.conn.active();
        }
        if let Some(end) = session.handle(frame)? {
            return Ok(end);
        }
    }
}

/// Removes what Verso never needs from calibre's metadata: the cover
/// thumbnail (tens of kilobytes per book) and calibre's own sort helper.
pub fn strip(mut metadata: Value) -> Value {
    if let Some(map) = metadata.as_object_mut() {
        map.remove("thumbnail");
        map.remove("_series_sort_");
    }
    metadata
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

struct Session<'a, S, D> {
    conn: &'a mut Conn<S>,
    device: &'a mut D,
    /// The books as last listed to calibre, indexed by `priKey`.
    listed: Vec<Value>,
    /// Calibre's library name, from the handshake, until it is reported
    /// as connected.
    library: Option<String>,
}

impl<S: Stream, D: Device> Session<'_, S, D> {
    fn ok(&mut self, payload: Value) -> io::Result<()> {
        self.conn.send(Op::Ok, &payload)
    }

    fn handle(&mut self, frame: Frame) -> io::Result<Option<End>> {
        let payload = frame.payload;
        let Some(op) = frame.op else {
            log::warn!("calibre: unknown opcode {}", frame.code);
            self.conn.send(Op::Error, &json!({ "message": format!("Unknown opcode {}", frame.code) }))?;
            return Ok(None);
        };
        match op {
            Op::GetInitializationInfo => self.initialize(&payload)?,
            Op::GetDeviceInformation => {
                // Calibre asks this only once it has accepted the password.
                if let Some(library) = self.library.take() {
                    self.device.event(Event::Connected { library });
                }
                let info = json!({
                    "device_info": self.device.device_info(),
                    "version": env!("CARGO_PKG_VERSION"),
                    "device_version": self.device.name(),
                });
                self.ok(info)?;
            }
            Op::SetCalibreDeviceInfo => {
                self.device.set_device_info(payload);
                self.ok(json!({}))?;
            }
            Op::SetCalibreDeviceName => {
                let mut info = self.device.device_info();
                if let (Some(map), Some(name)) = (info.as_object_mut(), payload.get("name")) {
                    map.insert("device_name".into(), name.clone());
                    self.device.set_device_info(info);
                }
                self.ok(json!({}))?;
            }
            Op::TotalSpace => {
                let total = self.device.space().total;
                self.ok(json!({ "total_space_on_device": total }))?;
            }
            Op::FreeSpace => {
                let free = self.device.space().free;
                self.ok(json!({ "free_space_on_device": free }))?;
            }
            Op::GetBookCount => self.list(&payload)?,
            Op::Noop => return self.noop(&payload),
            Op::SendBooklists => {}
            Op::SendBookMetadata => {
                let index = payload.get("index").and_then(Value::as_u64);
                let count = payload.get("count").and_then(Value::as_u64);
                let last = index.zip(count).is_none_or(|(index, count)| index.saturating_add(1) >= count);
                if let Some(data) = payload.get("data").filter(|data| data.is_object()) {
                    self.device.update(strip(data.clone()), last);
                }
            }
            Op::SendBook => self.receive(payload)?,
            Op::DeleteBook => self.delete(&payload)?,
            Op::GetBookFileSegment => self.send_file(&payload)?,
            Op::DisplayMessage => {
                self.ok(json!({}))?;
                if payload.get("messageKind").and_then(Value::as_u64) == Some(MESSAGE_PASSWORD_ERROR) {
                    return Ok(Some(End::WrongPassword));
                }
                let message = text(&payload, "message");
                if !message.is_empty() {
                    self.device.event(Event::Message(message));
                }
            }
            Op::CalibreBusy => return Ok(Some(End::Busy(text(&payload, "otherDevice")))),
            Op::SetLibraryInfo => self.ok(json!({}))?,
            Op::Ok | Op::Error | Op::BookDone | Op::GetBookMetadata | Op::GetCollections | Op::UpdateCollections => {
                log::warn!("calibre: unsupported {op:?}");
                self.conn.send(Op::Error, &json!({ "message": format!("Verso doesn't support {op:?}") }))?;
            }
        }
        Ok(None)
    }

    fn initialize(&mut self, payload: &Value) -> io::Result<()> {
        let version_ok = payload.get("serverProtocolVersion").and_then(Value::as_u64) == Some(PROTOCOL_VERSION);
        let challenge = text(payload, "passwordChallenge");
        let password_hash = if challenge.is_empty() {
            String::new()
        } else {
            let digest = Sha1::new().chain_update(self.device.password()).chain_update(&challenge).finalize();
            digest.iter().map(|b| format!("{b:02x}")).collect()
        };
        let extensions = self.device.extensions();
        // Calibre keeps each file name this many characters shorter.
        let path_lengths: Map<String, Value> = extensions.iter().map(|ext| (ext.clone(), ext.len().into())).collect();
        let name = self.device.name();
        self.ok(json!({
            "versionOK": version_ok,
            "maxBookContentPacketLen": PACKET_LEN,
            "acceptedExtensions": extensions,
            "extensionPathLengths": path_lengths,
            "passwordHash": password_hash,
            "canStreamBooks": true,
            "canStreamMetadata": true,
            "canReceiveBookBinary": true,
            "canDeleteMultipleBooks": true,
            "canSendOkToSendbook": true,
            "canUseCachedMetadata": true,
            "cacheUsesLpaths": true,
            "canAcceptLibraryInfo": true,
            "useUuidFileNames": false,
            "coverHeight": COVER_HEIGHT,
            "deviceKind": name,
            "deviceName": name,
            "appName": "Verso",
            "ccVersionNumber": env!("CARGO_PKG_VERSION"),
        }))?;
        // Connected only once calibre asks for the device information:
        // it checks the password after this reply.
        if version_ok {
            self.library = Some(text(payload, "currentLibraryName"));
        }
        Ok(())
    }

    fn list(&mut self, payload: &Value) -> io::Result<()> {
        let cached = payload.get("willUseCachedMetadata").and_then(Value::as_bool).unwrap_or(false);
        self.listed = self.device.books();
        self.ok(json!({ "count": self.listed.len(), "willStream": true, "willScan": true }))?;
        for index in 0..self.listed.len() {
            let book = &self.listed[index];
            let record = if cached {
                let lpath = text(book, "lpath");
                let extension = lpath.rsplit_once('.').map(|(_, ext)| ext.to_owned()).unwrap_or_default();
                json!({
                    "priKey": index,
                    "uuid": book.get("uuid").cloned().unwrap_or(Value::Null),
                    "lpath": lpath,
                    "last_modified": book.get("last_modified").cloned().unwrap_or(Value::Null),
                    "extension": extension,
                })
            } else {
                book.clone()
            };
            self.ok(record)?;
        }
        Ok(())
    }

    fn noop(&mut self, payload: &Value) -> io::Result<Option<End>> {
        if let Some(count) = payload.get("count").and_then(Value::as_u64) {
            // Calibre sends every `priKey` before it reads a reply: read them
            // all first so neither side blocks on a full socket buffer.
            let mut keys = Vec::new();
            for _ in 0..count {
                let frame = self.conn.read_frame()?.ok_or(io::ErrorKind::UnexpectedEof)?;
                match frame.payload.get("priKey").and_then(Value::as_u64) {
                    Some(key) if frame.op == Some(Op::Noop) => keys.push(key),
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "calibre didn't ask for a book by priKey",
                        ));
                    }
                }
            }
            for key in keys {
                self.send_listed(key)?;
            }
            return Ok(None);
        }
        if let Some(key) = payload.get("priKey").and_then(Value::as_u64) {
            self.send_listed(key)?;
            return Ok(None);
        }
        self.ok(json!({}))?;
        let ejecting = payload.get("ejecting").and_then(Value::as_bool).unwrap_or(false);
        Ok(ejecting.then_some(End::Ejected))
    }

    fn send_listed(&mut self, key: u64) -> io::Result<()> {
        let book = usize::try_from(key).ok().and_then(|index| self.listed.get(index)).cloned();
        // Calibre reads exactly one OK per key; an empty one it skips.
        self.ok(book.unwrap_or_else(|| json!({})))
    }

    fn receive(&mut self, payload: Value) -> io::Result<()> {
        let lpath = text(&payload, "lpath");
        let length = payload.get("length").and_then(Value::as_u64).unwrap_or(0);
        let wants_ok = payload.get("wantsSendOkToSendbook").and_then(Value::as_bool).unwrap_or(false);
        // Calibre takes a new lpath only from the OK it waits for.
        let may_rename = wants_ok && payload.get("canSupportLpathChanges").and_then(Value::as_bool).unwrap_or(false);
        let metadata = payload.get("metadata").cloned().unwrap_or_else(|| json!({}));
        let title = Some(text(&metadata, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| lpath.clone());
        let this = payload.get("thisBook").and_then(Value::as_u64).unwrap_or(0);
        let total = payload.get("totalBooks").and_then(Value::as_u64).unwrap_or(1);
        self.device.event(Event::Receiving { title: title.clone(), this: this.saturating_add(1), total });

        let incoming = Incoming { lpath: &lpath, length, metadata: &metadata, may_rename };
        let (mut part, final_lpath) = match self.device.begin(&incoming) {
            Ok(begun) => begun,
            Err(message) => {
                self.device.event(Event::Failed { title, message: message.clone() });
                if wants_ok {
                    return self.conn.send(Op::Error, &json!({ "message": message }));
                }
                // Calibre sends the bytes anyway: read past them.
                return self.conn.read_raw(length, &mut io::sink());
            }
        };
        if wants_ok {
            let reply = if may_rename { json!({ "lpath": final_lpath }) } else { json!({}) };
            self.ok(reply)?;
        }
        self.conn.read_raw(length, &mut part)?;
        let mut metadata = strip(metadata);
        if let Some(map) = metadata.as_object_mut() {
            map.insert("lpath".into(), final_lpath.clone().into());
            map.insert("size".into(), length.into());
        }
        match self.device.finish(part, &final_lpath, metadata) {
            Ok(()) => self.device.event(Event::Received { title }),
            Err(message) => self.device.event(Event::Failed { title, message }),
        }
        Ok(())
    }

    fn delete(&mut self, payload: &Value) -> io::Result<()> {
        let lpaths: Vec<String> = payload
            .get("lpaths")
            .and_then(Value::as_array)
            .map(|lpaths| lpaths.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        self.ok(json!({}))?;
        let mut deleted = 0;
        for lpath in &lpaths {
            // Calibre drops the book from its list whatever the reply says;
            // one that stays is listed again at the next connection.
            let uuid = match self.device.delete(lpath) {
                Ok(uuid) => {
                    deleted += 1;
                    uuid
                }
                Err(message) => {
                    self.device.event(Event::Message(message));
                    String::new()
                }
            };
            self.ok(json!({ "uuid": uuid }))?;
        }
        self.device.event(Event::Deleted { count: deleted });
        Ok(())
    }

    fn send_file(&mut self, payload: &Value) -> io::Result<()> {
        let lpath = text(payload, "lpath");
        let Some((mut file, length)) = self.device.open(&lpath) else {
            return self.conn.send(Op::Error, &json!({ "message": format!("{lpath} isn't on the device") }));
        };
        self.ok(json!({ "fileLength": length }))?;
        self.conn.send_raw(&mut file, length)
    }
}
