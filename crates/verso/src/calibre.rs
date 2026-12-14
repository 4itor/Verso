//! Calibre's wireless device connection ("Connect/share → Start wireless
//! device connection" in calibre), as KOReader's calibre plugin speaks it.
//! Verso connects to calibre over TCP, and calibre then leads: it sends
//! books, asks what is on the device and deletes books. `wire` is the
//! framing, `session` the conversation over any byte stream, with storage
//! behind its `Device` trait.

pub mod session;
#[cfg(test)]
mod tests;
pub mod wire;
