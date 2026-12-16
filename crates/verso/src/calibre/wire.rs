//! Calibre's framing. A message is its JSON's byte length in ASCII digits,
//! then the JSON `[opcode, payload]`, with nothing between them. A book's
//! bytes follow its `SEND_BOOK` message raw, and calibre may have sent the
//! next message right behind them, so [`Conn`] keeps one read buffer that
//! both [`Conn::read_frame`] and [`Conn::read_raw`] take from first.

use serde_json::Value;
use std::io::{self, Read, Write};

/// The opcodes, numbered as calibre numbers them (there is no 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Ok = 0,
    SetCalibreDeviceInfo = 1,
    SetCalibreDeviceName = 2,
    GetDeviceInformation = 3,
    TotalSpace = 4,
    FreeSpace = 5,
    GetBookCount = 6,
    SendBooklists = 7,
    SendBook = 8,
    GetInitializationInfo = 9,
    BookDone = 11,
    Noop = 12,
    DeleteBook = 13,
    GetBookFileSegment = 14,
    GetBookMetadata = 15,
    SendBookMetadata = 16,
    DisplayMessage = 17,
    CalibreBusy = 18,
    SetLibraryInfo = 19,
    Error = 20,
    GetCollections = 21,
    UpdateCollections = 22,
}

impl Op {
    const ALL: [Op; 22] = [
        Op::Ok,
        Op::SetCalibreDeviceInfo,
        Op::SetCalibreDeviceName,
        Op::GetDeviceInformation,
        Op::TotalSpace,
        Op::FreeSpace,
        Op::GetBookCount,
        Op::SendBooklists,
        Op::SendBook,
        Op::GetInitializationInfo,
        Op::BookDone,
        Op::Noop,
        Op::DeleteBook,
        Op::GetBookFileSegment,
        Op::GetBookMetadata,
        Op::SendBookMetadata,
        Op::DisplayMessage,
        Op::CalibreBusy,
        Op::SetLibraryInfo,
        Op::Error,
        Op::GetCollections,
        Op::UpdateCollections,
    ];

    pub fn from_code(code: u64) -> Option<Op> {
        Self::ALL.into_iter().find(|&op| op as u64 == code)
    }
}

/// One message from calibre. `op` is `None` for a code this build doesn't
/// know, kept in `code` so the session can name it.
#[derive(Debug)]
pub struct Frame {
    pub op: Option<Op>,
    pub code: u64,
    pub payload: Value,
}

/// The largest message accepted. Calibre's biggest are a book's metadata
/// with its thumbnail and the collections list, well under a few MB; more
/// would only exhaust memory.
pub const MAX_FRAME: usize = 16 << 20;
/// Digits of a length up to [`MAX_FRAME`].
const MAX_DIGITS: usize = 9;
const CHUNK: usize = 64 * 1024;

/// The socket under a [`Conn`], told when calibre is doing more than keeping
/// the connection open.
pub trait Stream: Read + Write {
    /// Calibre asked for something, or a book is moving: the device is in use.
    fn active(&mut self) {}
}

pub struct Conn<S> {
    stream: S,
    buf: Vec<u8>,
    /// Where the unread bytes in `buf` start.
    at: usize,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

impl<S: Stream> Conn<S> {
    pub fn new(stream: S) -> Self {
        Self { stream, buf: Vec::new(), at: 0 }
    }

    #[cfg(test)]
    pub fn get_ref(&self) -> &S {
        &self.stream
    }

    fn pending(&self) -> &[u8] {
        &self.buf[self.at..]
    }

    /// Reads more into the buffer; `false` at the end of the stream.
    fn fill(&mut self) -> io::Result<bool> {
        if self.at == self.buf.len() {
            self.buf.clear();
            self.at = 0;
        } else if self.at >= CHUNK {
            self.buf.drain(..self.at);
            self.at = 0;
        }
        let len = self.buf.len();
        self.buf.resize(len + CHUNK, 0);
        let read = loop {
            match self.stream.read(&mut self.buf[len..]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => break other,
            }
        };
        self.buf.truncate(len + read.as_ref().copied().unwrap_or(0));
        Ok(read? > 0)
    }

    /// The next message, or `None` when calibre closed the connection
    /// between messages.
    pub fn read_frame(&mut self) -> io::Result<Option<Frame>> {
        let (digits, len) = loop {
            let pending = self.pending();
            if let Some(digits) = pending.iter().position(|b| !b.is_ascii_digit()) {
                if digits == 0 || pending[digits] != b'[' {
                    return Err(invalid("a calibre message doesn't start with its length"));
                }
                let len =
                    std::str::from_utf8(&pending[..digits]).ok().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
                if len > MAX_FRAME {
                    return Err(invalid("a calibre message is too long"));
                }
                break (digits, len);
            }
            if pending.len() > MAX_DIGITS {
                return Err(invalid("a calibre message is too long"));
            }
            let started = !pending.is_empty();
            if !self.fill()? {
                return if started { Err(io::ErrorKind::UnexpectedEof.into()) } else { Ok(None) };
            }
        };
        while self.pending().len() < digits + len {
            if !self.fill()? {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        let json = &self.pending()[digits..digits + len];
        let value: Value = serde_json::from_slice(json).map_err(|e| invalid(format!("calibre sent bad JSON: {e}")))?;
        self.at += digits + len;
        let Value::Array(mut parts) = value else {
            return Err(invalid("a calibre message isn't [opcode, payload]"));
        };
        let code = parts.first().and_then(Value::as_u64).ok_or_else(|| invalid("a calibre message has no opcode"))?;
        let payload = if parts.len() > 1 { parts.swap_remove(1) } else { Value::Null };
        Ok(Some(Frame { op: Op::from_code(code), code, payload }))
    }

    /// Copies exactly `len` raw bytes (a book) into `out`.
    pub fn read_raw(&mut self, mut len: u64, out: &mut impl Write) -> io::Result<()> {
        while len > 0 {
            if self.pending().is_empty() && !self.fill()? {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.stream.active();
            let take = self.pending().len().min(usize::try_from(len).unwrap_or(usize::MAX));
            out.write_all(&self.pending()[..take])?;
            self.at += take;
            len -= take as u64;
        }
        Ok(())
    }

    pub fn active(&mut self) {
        self.stream.active();
    }

    pub fn send(&mut self, op: Op, payload: &Value) -> io::Result<()> {
        let json = serde_json::to_vec(&(op as u8, payload)).map_err(io::Error::other)?;
        let mut message = json.len().to_string().into_bytes();
        message.extend_from_slice(&json);
        self.stream.write_all(&message)?;
        self.stream.flush()
    }

    /// Sends exactly `len` raw bytes from `from` (a book calibre asked for).
    pub fn send_raw(&mut self, from: &mut impl Read, len: u64) -> io::Result<()> {
        let mut chunk = vec![0; CHUNK];
        let mut left = len;
        while left > 0 {
            let want = CHUNK.min(usize::try_from(left).unwrap_or(usize::MAX));
            let read = match from.read(&mut chunk[..want]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => other?,
            };
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.stream.active();
            self.stream.write_all(&chunk[..read])?;
            left -= read as u64;
        }
        self.stream.flush()
    }
}
