//! What the upload handlers (Books, Files, Dictionaries) share: the
//! Kindle screen's Receiving row, streaming a body to storage, small JSON
//! bodies, and the JSON errors every `/api/` call answers with
//! (`{"error": …}`).
//!
//! Free space and part files live in `library::intake` now, shared with
//! catalogue downloads; this module only maps its errors to responses.

use std::io::{self, Read, Write};

use serde_json::json;

use super::Activity;
use super::http::{Body, Response};
use crate::library::intake::{self, Reservation};

/// Reports uploads and deletes to the Kindle screen's activity list.
pub trait ActivitySink: Send + Sync {
    fn begin_receiving(&self, name: String) -> u64;
    fn finish_receiving(&self, id: u64, received: Option<Activity>);
    fn push(&self, activity: Activity);
}

/// Keeps a `Receiving` row on the Kindle screen until the upload finishes,
/// fails or is cancelled.
pub(super) struct UploadGuard<'a> {
    sink: &'a dyn ActivitySink,
    id: Option<u64>,
}

impl<'a> UploadGuard<'a> {
    pub(super) fn start(sink: &'a dyn ActivitySink, name: String) -> Self {
        Self { sink, id: Some(sink.begin_receiving(name)) }
    }

    pub(super) fn finish(mut self, received: Activity) {
        if let Some(id) = self.id.take() {
            self.sink.finish_receiving(id, Some(received));
        }
    }
}

impl Drop for UploadGuard<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id.take() {
            self.sink.finish_receiving(id, None);
        }
    }
}

/// A JSON error: `{"error": message}`.
pub(super) fn err(status: u16, message: &str) -> Response {
    Response::json(status, &json!({ "error": message }))
}

/// What a change refused until Verso restarts says, after Files edited its
/// data.
pub(super) fn restart_first(store: &crate::store::Store) -> String {
    let device = crate::platform::device_name();
    store.l10n().fmt("web-restart-first", &[("device", device.into())])
}

/// A body that broke off: stopping, a stall, or the client gone.
pub(super) fn read_error(e: io::Error) -> Response {
    match e.kind() {
        io::ErrorKind::Interrupted => err(503, "Wi-Fi transfer is stopping."),
        io::ErrorKind::TimedOut => err(408, "The upload timed out."),
        _ => err(400, "The upload didn't finish."),
    }
}

/// Storage refused a write: full (`507`) or another error (`500`).
pub(super) fn write_error(context: &str, e: io::Error) -> Response {
    if e.raw_os_error() == Some(libc::ENOSPC) {
        return err(507, &format!("Not enough free space on the {}.", crate::platform::device_name()));
    }
    log::warn!("web app: {context}: {e}");
    err(500, &format!("{context}: {e}"))
}

/// An intake failure as the response its old inline check gave: intake is
/// plain, so the status and the page's wording live here.
pub(super) fn intake_error(e: intake::Error) -> Response {
    match e {
        intake::Error::DestinationMissing => err(400, "Choose a destination folder."),
        intake::Error::DestinationOutside => err(403, "Choose a folder inside your library."),
        intake::Error::DestinationHidden => err(403, "That folder isn't part of the library."),
        intake::Error::DestinationNotFolder => err(400, "Choose a folder."),
        intake::Error::DestinationNotFound => err(404, "That folder doesn't exist."),
        intake::Error::DestinationUnreadable => err(400, "Couldn't open that folder."),
        intake::Error::DestinationAlias => err(400, "Use the folder's name as the library lists it."),
        intake::Error::Name(msg) => err(400, msg),
        intake::Error::SpaceFull => err(
            507,
            &format!("Not enough free space on the {} (50 MB is kept in reserve).", crate::platform::device_name()),
        ),
        intake::Error::SpaceUnreadable(_) => {
            err(500, &format!("Couldn't check free space on the {}.", crate::platform::device_name()))
        }
        intake::Error::Invalid(msg) => err(400, msg),
        intake::Error::Metadata(e) => err(400, &format!("{e:#}")),
        intake::Error::Io { context, error } => write_error(context, error),
        intake::Error::WorkerStopped => err(503, "Wi-Fi transfer is stopping."),
    }
}

/// Writes the rest of `body` to `out` through `buf`, showing each chunk to
/// `seen` (to hash it) and releasing it from `reserved`. `what` names it
/// in errors ("the book").
pub(super) fn receive(
    body: &mut Body<'_>,
    out: &mut impl Write,
    buf: &mut [u8],
    what: &str,
    reserved: &mut Reservation,
    mut seen: impl FnMut(&[u8]),
) -> Result<(), Response> {
    loop {
        match body.read(buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                seen(&buf[..n]);
                out.write_all(&buf[..n]).map_err(|e| write_error(&format!("Couldn't write {what}"), e))?;
                reserved.wrote(n as u64);
            }
            Err(e) => return Err(read_error(e)),
        }
    }
}

/// A small JSON body (at most `limit` bytes); `expected` says what it should be.
pub(super) fn read_json<T: serde::de::DeserializeOwned>(
    body: &mut Body<'_>,
    limit: usize,
    expected: &str,
) -> Result<T, Response> {
    let Ok(Some(bytes)) = body.read_small(limit) else {
        return Err(err(413, "Request too large."));
    };
    serde_json::from_slice(&bytes).map_err(|_| err(400, expected))
}
