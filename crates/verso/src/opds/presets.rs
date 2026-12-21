//! The catalogue presets both editors offer: Settings' catalogue page
//! and the Wi-Fi transfer page's Catalogs section. A preset is a stored
//! key, a shown name, the address pattern its address field starts
//! from, and a finished placeholder hinting at the shape. `<computer>`
//! and `<server>` are where the reader types theirs. Kavita's key is
//! part of its address, so it starts from nothing; Gutenberg and
//! Standard Ebooks are finished addresses.

use std::io::Read;

use crate::i18n::L10n;

/// One preset a catalogue can be added from.
#[derive(Clone, Copy)]
pub struct Preset {
    pub key: &'static str,
    pub name: &'static str,
    pub pattern: &'static str,
    pub placeholder: &'static str,
}

pub const PRESETS: [Preset; 8] = [
    Preset { key: "calibre", name: "Calibre", pattern: "http://", placeholder: "http://<computer>:8080/opds" },
    Preset { key: "calibre-web", name: "calibre-web", pattern: "http://", placeholder: "http://<server>/opds" },
    Preset { key: "cops", name: "COPS", pattern: "http://", placeholder: "http://<server>/feed.php" },
    Preset { key: "kavita", name: "Kavita", pattern: "", placeholder: "http://<server>/api/opds/<key>" },
    Preset { key: "komga", name: "Komga", pattern: "http://", placeholder: "http://<server>/opds/v2/catalog" },
    Preset {
        key: "gutenberg",
        name: "Project Gutenberg",
        pattern: "https://www.gutenberg.org/ebooks/search.opds/",
        placeholder: "https://www.gutenberg.org/ebooks/search.opds/",
    },
    Preset {
        key: "standard-ebooks",
        name: "Standard Ebooks",
        pattern: "https://standardebooks.org/feeds/opds",
        placeholder: "https://standardebooks.org/feeds/opds",
    },
    Preset { key: "", name: "Other", pattern: "", placeholder: "https://…" },
];

/// The preset a stored key names; an unknown key (a hand edit, an older
/// Verso's) reads as *Other*.
pub fn preset_index(key: &str) -> usize {
    PRESETS.iter().position(|p| p.key == key).unwrap_or(PRESETS.len() - 1)
}

/// `url` as saved under preset `key`: a Calibre address with no path,
/// as a browser shows it (`http://host:8080`, or with a `#` part), opens
/// Calibre's web page, so its catalogue's `/opds` is added. Any other
/// address is kept as typed.
pub fn complete_address(key: &str, url: &str) -> String {
    let page = url.split('#').next().unwrap_or_default();
    let base = page.strip_suffix('/').unwrap_or(page);
    match base.split_once("://") {
        Some((_, host)) if key == "calibre" && !host.is_empty() && !host.contains(['/', '?']) => format!("{base}/opds"),
        _ => url.to_owned(),
    }
}

/// A preset key's shown name: *Other* is translated, the rest are the
/// servers' own names.
pub fn preset_name(key: &str, l10n: L10n) -> String {
    if key.is_empty() {
        l10n.t("catalog-preset-other").into_owned()
    } else {
        PRESETS[preset_index(key)].name.to_owned()
    }
}

/// A fresh catalogue id: random hex, so two catalogues added together
/// never collide; a `/dev/urandom` failure falls back to the clock.
pub fn new_catalog_id() -> String {
    let mut bytes = [0u8; 8];
    if std::fs::File::open("/dev/urandom").is_ok_and(|mut f| f.read_exact(&mut bytes).is_ok()) {
        return bytes.iter().map(|b| format!("{b:02x}")).collect();
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calibre_address_without_a_path_gets_opds() {
        for (key, typed, saved) in [
            ("calibre", "http://10.0.0.5:8080", "http://10.0.0.5:8080/opds"),
            ("calibre", "http://10.0.0.5:8080/", "http://10.0.0.5:8080/opds"),
            ("calibre", "http://pc:8080/#panel=book_list", "http://pc:8080/opds"),
            ("calibre", "http://10.0.0.5:8080/opds", "http://10.0.0.5:8080/opds"),
            ("calibre", "https://h/calibre/opds", "https://h/calibre/opds"),
            ("calibre", "http://", "http://"),
            ("calibre", "", ""),
            ("", "http://10.0.0.5:8080", "http://10.0.0.5:8080"),
        ] {
            assert_eq!(complete_address(key, typed), saved, "{key} {typed}");
        }
    }
}
