//! Calibre's wireless device connection ("Connect/share → Start wireless
//! device connection" in calibre), as KOReader's calibre plugin speaks it.
//! Verso connects to calibre over TCP, and calibre then leads: it sends
//! books, asks what is on the device and deletes books. `wire` is the
//! framing, `session` the conversation over any byte stream, with storage
//! behind its `Device` trait; `library` is that storage for the real
//! library, keeping what calibre knows in `records`. `connection` is the
//! `verso-calibre` thread that finds calibre and runs the session.

pub mod connection;
pub mod library;
pub mod records;
pub mod session;
#[cfg(test)]
mod tests;
pub mod wire;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The folder books go to when none is chosen, in the first library folder.
pub const DEFAULT_FOLDER: &str = "Calibre";

/// `settings.json` `calibre`. Problem reports redact all of it
/// (`report.sh`): the address and password are secrets, the folder a path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `host[:port]` typed by the user; empty finds calibre on the network.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// Calibre's wireless connection password, or empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub password: String,
    /// Where books go; `None` is [`DEFAULT_FOLDER`] in the first library folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
}
