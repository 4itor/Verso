//! Bounded, in-memory EPUB package inspection. Never invokes crengine or extracts files.
//!
//! A book's length (`Metadata::length`, for progress bars that follow it) is
//! counted here too, by streaming every HTML spine item through
//! `TextCounter`: text characters, because file sizes mostly measure images,
//! fonts and markup, and page counts need the book opened. It is most of a
//! metadata read's time, on the library worker only.
//!
//! DRM detection is here too: `META-INF/encryption.xml` when it names an
//! algorithm, and the opening bytes of every non-empty HTML spine item
//! (Kobo's DRM scrambles entries while leaving the OPF readable).
use super::{Metadata, squash};
use anyhow::{Context, Result, ensure};
use quick_xml::{Reader, events::Event};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;
use zip::ZipArchive;

pub mod offsets;

pub const XML_LIMIT: u64 = 2 * 1024 * 1024;
/// The most elements one package or cover XML may have.
const XML_NODES: usize = 20_000;
pub const IMAGE_LIMIT: u64 = 12 * 1024 * 1024;
/// The most cover pages parsed for the image they show; real books have one.
const COVER_PAGES: usize = 4;
/// The read buffer under [`open`]'s archive.
const BUFFER: usize = 64 * 1024;

pub fn entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>> {
    let file = zip.by_name(name).with_context(|| format!("missing EPUB entry {name}"))?;
    ensure!(file.size() <= limit, "EPUB entry exceeds {limit} bytes");
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "EPUB entry exceeds {limit} bytes");
    Ok(bytes)
}

#[derive(Default, Debug)]
pub(super) struct Node {
    pub(super) name: String,
    attrs: BTreeMap<String, String>,
    text: String,
    children: Vec<Node>,
}
impl Node {
    pub(super) fn attr(&self, name: &str) -> &str {
        self.attrs.get(name).map(String::as_str).unwrap_or_default()
    }
    pub(super) fn find(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|n| n.name == name)
    }
    pub(super) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |n| n.name == name)
    }
    /// A manifest's items by id (the first of a repeated id), so a spine of
    /// thousands of items isn't matched against it item by item.
    pub(super) fn items_by_id(&self) -> std::collections::HashMap<&str, &Node> {
        let mut items = std::collections::HashMap::new();
        for item in self.all("item") {
            items.entry(item.attr("id")).or_insert(item);
        }
        items
    }
}
fn local(name: &[u8]) -> String {
    String::from_utf8_lossy(name.rsplit(|&b| b == b':').next().unwrap_or_default()).into_owned()
}
fn xml(bytes: &[u8]) -> Result<Node> {
    let mut reader = Reader::from_reader(bytes);
    let mut stack = vec![Node::default()];
    let mut count = 0;
    loop {
        let event = reader.read_event()?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                count += 1;
                ensure!(count <= XML_NODES && stack.len() <= 64, "EPUB XML is too complex");
                let mut node = Node { name: local(e.name().as_ref()), ..Node::default() };
                for attr in e.attributes() {
                    let attr = attr?;
                    node.attrs.insert(
                        local(attr.key.as_ref()),
                        attr.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())?
                            .into_owned(),
                    );
                }
                if empty {
                    if node.name == "br" && stack[1..].iter().any(|n| n.name == "description") {
                        stack.last_mut().unwrap().text.push('\n');
                    }
                    stack.last_mut().unwrap().children.push(node);
                } else {
                    stack.push(node);
                }
            }
            Event::End(_) => {
                ensure!(stack.len() > 1, "unexpected XML end");
                let mut node = stack.pop().unwrap();
                // Text fields keep the text of elements inside them; a
                // description written as XHTML keeps its paragraph breaks.
                // Moved, not copied: deep nesting would otherwise hold the
                // same text once per ancestor.
                if stack[1..].iter().any(|n| matches!(n.name.as_str(), "title" | "creator" | "language" | "identifier"))
                {
                    stack.last_mut().unwrap().text.push_str(&std::mem::take(&mut node.text));
                } else if stack[1..].iter().any(|n| n.name == "description") {
                    let parent = stack.last_mut().unwrap();
                    parent.text.push_str(&std::mem::take(&mut node.text));
                    match node.name.as_str() {
                        "p" | "div" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => {
                            parent.text.push_str("\n\n")
                        }
                        "br" => parent.text.push('\n'),
                        _ => {}
                    }
                }
                stack.last_mut().unwrap().children.push(node);
            }
            Event::Text(e) => {
                stack.last_mut().unwrap().text.push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0)?)
            }
            Event::CData(e) => {
                stack.last_mut().unwrap().text.push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0)?)
            }
            Event::GeneralRef(e) => {
                let value = e.decode()?;
                let replacement = quick_xml::escape::unescape(&format!("&{value};"))?.into_owned();
                stack.last_mut().unwrap().text.push_str(&replacement);
            }
            Event::DocType(e) => ensure!(!e.contains(&b'['), "EPUB XML entity declarations are unsupported"),
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(stack.len() == 1 && stack[0].children.len() == 1, "incomplete EPUB XML");
    Ok(stack.pop().unwrap().children.remove(0))
}

/// Resolve an archive-local URI, including percent-encoded UTF-8 and dot segments.
pub fn resolve(base: &str, reference: &str) -> Result<String> {
    let reference = reference.split(['#', '?']).next().unwrap_or_default();
    ensure!(!reference.contains(':'), "external cover resource");
    // Some packagers write archive paths from the root ("/OEBPS/content.opf").
    let (base, reference) = reference.strip_prefix('/').map_or((base, reference), |rooted| ("", rooted));
    let mut decoded = Vec::new();
    let mut chars = reference.as_bytes().iter().copied();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let a = chars.next().context("invalid URI escape")?;
            let b = chars.next().context("invalid URI escape")?;
            decoded.push(
                (a as char).to_digit(16).context("invalid URI escape")? as u8 * 16
                    + (b as char).to_digit(16).context("invalid URI escape")? as u8,
            );
        } else {
            decoded.push(b);
        }
    }
    let decoded = String::from_utf8(decoded)?;
    ensure!(!decoded.contains([':', '\\', '\0']) && !decoded.starts_with('/'), "invalid archive path");
    let mut parts: Vec<_> = base.rsplit_once('/').map_or(Vec::new(), |(p, _)| p.split('/').collect());
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                ensure!(parts.pop().is_some(), "archive path escapes root");
            }
            _ => parts.push(part),
        }
    }
    ensure!(!parts.is_empty(), "empty archive path");
    Ok(parts.join("/"))
}

fn text(node: Option<&Node>) -> String {
    node.map(|n| squash(&n.text)).unwrap_or_default()
}
/// Collapses runs of whitespace into single spaces and trims the ends.
fn cover_page<R: Read + Seek>(zip: &mut ZipArchive<R>, path: &str) -> Option<String> {
    let page = xml(&entry(zip, path, XML_LIMIT).ok()?).ok()?;
    fn image(node: &Node) -> Option<&str> {
        match node.name.as_str() {
            "img" => Some(node.attr("src")),
            "image" => Some(node.attr("href")),
            _ => node.children.iter().find_map(image),
        }
    }
    resolve(path, image(&page)?).ok()
}

/// Encryption algorithms that only obfuscate embedded fonts, which crengine
/// reads; any other algorithm in `META-INF/encryption.xml` is DRM.
const FONT_OBFUSCATION: [&str; 2] = ["http://www.idpf.org/2008/embedding", "http://ns.adobe.com/pdf/enc#RC"];

pub const DRM_MESSAGE: &str = "This book is DRM-protected, so Verso can't open it. Verso opens DRM-free books only.";

/// The opening bytes of each spine item inspected for Kobo's DRM, which
/// scrambles entries while leaving the OPF readable.
const DRM_SAMPLE: usize = 512;

/// The spine items [`refuse_drm`] samples when a book is opened.
const REFUSE_ITEMS: usize = 8;

/// Whether the book's content is DRM-encrypted: an `EncryptionMethod` in
/// `META-INF/encryption.xml` other than font obfuscation. Streams the file,
/// so a book with thousands of encrypted entries isn't "too complex".
fn encrypted<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<bool> {
    const NAME: &str = "META-INF/encryption.xml";
    if zip.index_for_name(NAME).is_none() {
        return Ok(false);
    }
    let bytes = entry(zip, NAME, XML_LIMIT)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    loop {
        match reader.read_event()? {
            Event::Start(e) | Event::Empty(e) if local(e.name().as_ref()) == "EncryptionMethod" => {
                let algorithm = e
                    .attributes()
                    .flatten()
                    .find(|a| local(a.key.as_ref()) == "Algorithm")
                    .map(|a| String::from_utf8_lossy(&a.value).trim().to_owned())
                    .unwrap_or_default();
                if !FONT_OBFUSCATION.contains(&algorithm.as_str()) {
                    return Ok(true);
                }
            }
            Event::Eof => return Ok(false),
            _ => {}
        }
    }
}

/// Refuses a DRM-protected EPUB with [`DRM_MESSAGE`], before crengine shows
/// its encrypted text as garbage: `META-INF/encryption.xml`, or Kobo's DRM,
/// whose scrambled entries don't start with readable markup
/// ([`spine_encrypted`]). A file this can't read is left for the engine to
/// judge.
pub fn refuse_drm(path: &Path) -> Result<()> {
    let drm = open(path)
        .and_then(|mut zip| {
            if encrypted(&mut zip)? {
                return Ok(true);
            }
            let (package_path, package) = package(&mut zip)?;
            Ok(spine_encrypted(&mut zip, &package_path, &package))
        })
        .unwrap_or(false);
    ensure!(!drm, DRM_MESSAGE);
    Ok(())
}

/// Opens an EPUB archive, refusing ones with an unreasonable number of entries.
/// Buffered: the central directory is many tiny reads, each a syscall (and a
/// FUSE round trip on the Kindle) unbuffered. A seek drops the buffer, so
/// each entry read refills it.
pub(super) fn open(path: &Path) -> Result<ZipArchive<BufReader<File>>> {
    let zip = ZipArchive::new(BufReader::with_capacity(BUFFER, File::open(path)?))?;
    ensure!(zip.len() <= 50_000, "too many EPUB entries");
    Ok(zip)
}

/// The package document (OPF): its path in the archive and its parsed XML.
pub(super) fn package<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<(String, Node)> {
    let container = xml(&entry(zip, "META-INF/container.xml", XML_LIMIT)?)?;
    let rootfiles = container.find("rootfiles").context("EPUB has no rootfiles")?;
    let rootfile = rootfiles
        .all("rootfile")
        .find(|n| n.attr("media-type") == "application/oebps-package+xml")
        .or_else(|| rootfiles.find("rootfile"))
        .context("EPUB has no package")?;
    let package_path = resolve("", rootfile.attr("full-path"))?;
    let package = xml(&entry(zip, &package_path, XML_LIMIT)?)?;
    Ok((package_path, package))
}

/// Reads package metadata from an EPUB archive without filling an empty title
/// from the filename. Callers reading a temporary `.part` file fill the title
/// from the final filename after renaming.
pub fn read_metadata(path: &Path) -> Result<Metadata> {
    let mut zip = open(path)?;
    let (package_path, package) = package(&mut zip)?;
    let mut result = Metadata { synopsis: Some(false), version: Metadata::VERSION, ..Metadata::default() };
    let mut cover_id = "";
    if let Some(meta) = package.find("metadata") {
        let identifier = package.attr("unique-identifier");
        if !identifier.is_empty() {
            result.identifier = text(meta.all("identifier").find(|n| n.attr("id") == identifier));
        }
        result.title = text(meta.find("title"));
        result.title_sort = title_sort(meta);
        result.authors =
            meta.all("creator").map(|n| text(Some(n))).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        result.language = text(meta.find("language"));
        result.synopsis = Some(meta.all("description").any(|n| has_text(&n.text)));
        (result.series, result.series_index) = series(meta);
        result.author_sort = author_sort(meta);
        result.creators = creators(meta);
        for subject in meta.all("subject") {
            super::push_subject(&mut result.subjects, &subject.text);
        }
        cover_id = meta.all("meta").find(|n| n.attr("name") == "cover").map_or("", |n| n.attr("content"));
    }
    let mut candidates = Vec::new();
    if let Some(manifest) = package.find("manifest") {
        for item in manifest.all("item").filter(|n| n.attr("properties").split_whitespace().any(|s| s == "cover-image"))
        {
            candidates.push((item.attr("href"), false));
        }
        if !cover_id.is_empty()
            && let Some(item) = manifest.all("item").find(|n| n.attr("id") == cover_id)
        {
            candidates.push((item.attr("href"), !item.attr("media-type").starts_with("image/")));
        }
    }
    if let Some(guide) = package.find("guide") {
        for item in guide.all("reference").filter(|n| n.attr("type").split_whitespace().any(|s| s == "cover")) {
            candidates.push((item.attr("href"), true));
        }
    }
    // Kobo's DRM scrambles entries while leaving the OPF readable, and
    // `META-INF/encryption.xml` doesn't reliably name it. Both checks run
    // before the cover and length work, which an encrypted book would waste.
    let mut drm_protected = encrypted(&mut zip).unwrap_or(false);
    if !drm_protected {
        let (mut tried, mut pages) = (HashSet::new(), 0);
        for (href, page) in candidates {
            let Ok(mut cover) = resolve(&package_path, href) else { continue };
            if !tried.insert(cover.clone()) {
                continue;
            }
            if page {
                // Some EPUB 2 guides link directly to the image.
                let is_image = cover.rsplit('.').next().is_some_and(|ext| {
                    ["jpg", "jpeg", "png", "webp", "gif", "svg"].iter().any(|x| ext.eq_ignore_ascii_case(x))
                });
                if !is_image {
                    if pages == COVER_PAGES {
                        break;
                    }
                    pages += 1;
                    let Some(image) = cover_page(&mut zip, &cover) else { continue };
                    cover = image;
                }
            }
            if zip.by_name(&cover).is_ok() {
                result.cover = Some(cover);
                break;
            }
        }
        let (length, spine_drm) = spine_length(&mut zip, &package_path, &package, LENGTH_LIMIT);
        result.length = length;
        drm_protected = spine_drm;
    }
    result.drm_protected = drm_protected;
    if let Some(spine) = package.find("spine") {
        let dir = spine.attr("page-progression-direction").trim();
        result.page_progression = if dir.eq_ignore_ascii_case("rtl") {
            Some(super::PageProgression::Rtl)
        } else if dir.eq_ignore_ascii_case("ltr") {
            Some(super::PageProgression::Ltr)
        } else {
            None
        };
    }
    Ok(result)
}

/// Decompressed spine bytes read when counting a book's length.
pub const LENGTH_LIMIT: u64 = 64 * 1024 * 1024;

/// Fills `sample` with up to its length of the opening bytes of `file` and
/// returns how many were read, or None when the entry is empty or the read
/// fails (counted like an unreadable item). The caller keeps reading from
/// where this stopped.
fn read_sample(file: &mut impl Read, sample: &mut [u8]) -> Option<usize> {
    let mut filled = 0;
    while filled < sample.len() {
        match file.read(&mut sample[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return None,
        }
    }
    (filled > 0).then_some(filled)
}

/// Whether `bytes` are the start of readable text: UTF-16 with a BOM that
/// decodes, or else 8-bit text (UTF-8, or the Latin-1 and other legacy
/// encodings old EPUBs still use) without the control characters XML
/// forbids. Ciphertext (Kobo's DRM) is random bytes, so a sample of it all
/// but always holds one: 29 of the 256 byte values are such controls.
/// Decoding the 8-bit sample as UTF-8 instead would refuse Latin-1 books,
/// which crengine reads.
fn looks_like_xhtml(bytes: &[u8]) -> bool {
    let control = |c: u32| c < 0x20 && !matches!(c, 0x09 | 0x0A | 0x0C | 0x0D);
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16_text(rest, true).is_some_and(|t| !t.chars().any(|c| control(c as u32))),
        [0xFE, 0xFF, rest @ ..] => utf16_text(rest, false).is_some_and(|t| !t.chars().any(|c| control(c as u32))),
        _ => !bytes.iter().any(|&b| control(b.into())),
    }
}

/// The text of a UTF-16 sample, or None when it isn't valid UTF-16. A high
/// surrogate as the last unit may be a character cut by the sample's end.
fn utf16_text(bytes: &[u8], little_endian: bool) -> Option<String> {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| if little_endian { u16::from_le_bytes(*b) } else { u16::from_be_bytes(*b) })
        .collect();
    if let Ok(text) = String::from_utf16(&units) {
        return Some(text);
    }
    match units.last() {
        Some(&last) if (0xD800..=0xDBFF).contains(&last) => String::from_utf16(&units[..units.len() - 1]).ok(),
        _ => None,
    }
}

/// The book's length in text characters: every HTML spine item streamed
/// through [`TextCounter`], reading at most `limit` decompressed bytes in
/// all. Best effort: a missing, corrupt or non-HTML item counts 0. The
/// second value says an item's opening bytes aren't readable text: Kobo's
/// DRM, whose ciphertext follows, so the count stops there.
fn spine_length<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    package_path: &str,
    package: &Node,
    limit: u64,
) -> (u32, bool) {
    let (Some(manifest), Some(spine)) = (package.find("manifest"), package.find("spine")) else { return (0, false) };
    let mut remaining = limit;
    let mut total = 0u64;
    let mut buffer = vec![0; 32 * 1024];
    let items = manifest.items_by_id();
    for itemref in spine.all("itemref") {
        let Some(item) = items.get(itemref.attr("idref")) else { continue };
        if !item.attr("media-type").contains("html") {
            continue;
        }
        let Ok(name) = resolve(package_path, item.attr("href")) else { continue };
        let Ok(mut file) = zip.by_name(&name) else { continue };
        if file.size() == 0 {
            continue;
        }
        let mut sample = [0u8; DRM_SAMPLE];
        let cap = sample.len().min(remaining as usize);
        let Some(filled) = read_sample(&mut file, &mut sample[..cap]) else { continue };
        if !looks_like_xhtml(&sample[..filled]) {
            return (total.min(u32::MAX as u64) as u32, true);
        }
        remaining -= filled as u64;
        let mut counter = TextCounter::default();
        sample[..filled].iter().for_each(|&b| counter.feed(b));
        let mut file = file.take(remaining);
        let ok = loop {
            match file.read(&mut buffer) {
                Ok(0) => break true,
                Ok(n) => {
                    remaining -= n as u64;
                    buffer[..n].iter().for_each(|&b| counter.feed(b));
                }
                Err(_) => break false,
            }
        };
        if ok {
            total += counter.finish();
        }
        if remaining == 0 {
            break;
        }
    }
    (total.min(u32::MAX as u64) as u32, false)
}

/// Whether one of the first [`REFUSE_ITEMS`] non-empty HTML spine items
/// doesn't start with readable text: Kobo's DRM scrambles the entries while
/// leaving the OPF readable, and `META-INF/encryption.xml` doesn't reliably
/// name them. For [`refuse_drm`], on every book open, so it samples a few
/// items rather than all: Kobo encrypts every chapter, and the metadata read
/// already checks them all.
fn spine_encrypted<R: Read + Seek>(zip: &mut ZipArchive<R>, package_path: &str, package: &Node) -> bool {
    let (Some(manifest), Some(spine)) = (package.find("manifest"), package.find("spine")) else { return false };
    let items = manifest.items_by_id();
    let mut checked = 0;
    for itemref in spine.all("itemref") {
        if checked == REFUSE_ITEMS {
            break;
        }
        let Some(item) = items.get(itemref.attr("idref")) else { continue };
        if !item.attr("media-type").contains("html") {
            continue;
        }
        let Ok(name) = resolve(package_path, item.attr("href")) else { continue };
        let Ok(mut file) = zip.by_name(&name) else { continue };
        if file.size() == 0 {
            continue;
        }
        checked += 1;
        let mut sample = [0u8; DRM_SAMPLE];
        if read_sample(&mut file, &mut sample).is_some_and(|filled| !looks_like_xhtml(&sample[..filled])) {
            return true;
        }
    }
    false
}

/// Counts the characters a reader sees in (X)HTML, one byte at a time so
/// chunk boundaries don't matter: UTF-8 characters outside tags, a run of
/// ASCII whitespace as one, an entity as one. Nothing inside `<head>`,
/// `<script>`, `<style>` or comments counts. Not a parser: unclosed or odd
/// markup only makes the count a little off.
#[derive(Default)]
struct TextCounter {
    count: u64,
    space: bool,
    state: Lex,
    /// The element whose content is skipped until its end tag.
    skip: Option<&'static [u8]>,
}

#[derive(Default)]
enum Lex {
    #[default]
    Text,
    /// After `&`: the name or number read so far, counted as text if no `;` ends it.
    Entity(u8),
    Tag(Tag),
    /// Inside `<!-- -->`, with the run of `-` just seen.
    Comment(u8),
}

#[derive(Default)]
struct Tag {
    name: [u8; 8],
    len: usize,
    /// The name is complete (or too long to be one we skip).
    named: bool,
    closing: bool,
    /// The last byte outside quotes that wasn't whitespace was `/`.
    slash: bool,
    quote: Option<u8>,
}

const SKIPPED: [&[u8]; 3] = [b"head", b"script", b"style"];
/// Longer than any entity name in practice; a bare `&` stops being one here.
const ENTITY_MAX: u8 = 16;

impl TextCounter {
    fn feed(&mut self, b: u8) {
        match &mut self.state {
            Lex::Text => self.text(b),
            Lex::Entity(len) => {
                if b == b';' {
                    self.state = Lex::Text;
                } else if (b.is_ascii_alphanumeric() || b == b'#') && *len < ENTITY_MAX {
                    *len += 1;
                } else {
                    // A bare `&` (AT&T): what followed it was text.
                    self.count += *len as u64;
                    self.state = Lex::Text;
                    self.text(b);
                }
            }
            Lex::Comment(dashes) => {
                if b == b'>' && *dashes >= 2 {
                    self.state = Lex::Text;
                } else {
                    *dashes = if b == b'-' { *dashes + 1 } else { 0 };
                }
            }
            Lex::Tag(tag) => {
                // Script and style hold code, not attributes: a quote there
                // isn't one, and a `<` starts over (`if (a<b)` … `</script>`).
                let raw = matches!(self.skip, Some(name) if name != b"head");
                if let Some(quote) = tag.quote {
                    if b == quote {
                        tag.quote = None;
                    }
                } else if b == b'>' {
                    let tag = std::mem::take(tag);
                    self.state = Lex::Text;
                    self.end_tag(tag);
                } else if b == b'<' && raw {
                    *tag = Tag::default();
                } else if !tag.named && tag.len == 0 && b == b'/' && !tag.closing {
                    tag.closing = true;
                } else if !tag.named && (b.is_ascii_alphanumeric() || b == b'!' || b == b'-') {
                    if tag.len == tag.name.len() {
                        tag.named = true;
                        tag.len = 0;
                    } else {
                        tag.name[tag.len] = b.to_ascii_lowercase();
                        tag.len += 1;
                        if &tag.name[..tag.len] == b"!--" {
                            self.state = Lex::Comment(0);
                        }
                    }
                } else {
                    tag.named = true;
                    if !b.is_ascii_whitespace() {
                        tag.slash = b == b'/';
                    }
                    if (b == b'"' || b == b'\'') && !raw {
                        tag.quote = Some(b);
                    }
                }
            }
        }
    }

    fn text(&mut self, b: u8) {
        if b == b'<' {
            self.state = Lex::Tag(Tag::default());
        } else if self.skip.is_some() {
        } else if b.is_ascii_whitespace() {
            if !self.space {
                self.count += 1;
                self.space = true;
            }
        } else {
            self.space = false;
            // UTF-8 continuation bytes belong to a character already counted.
            if b & 0xC0 != 0x80 {
                self.count += 1;
            }
            if b == b'&' {
                self.state = Lex::Entity(0);
            }
        }
    }

    fn end_tag(&mut self, tag: Tag) {
        let name = &tag.name[..tag.len];
        match self.skip {
            Some(skip) if tag.closing && name == skip => self.skip = None,
            None if !tag.closing && !tag.slash => self.skip = SKIPPED.into_iter().find(|s| *s == name),
            _ => {}
        }
    }

    fn finish(self) -> u64 {
        self.count + if let Lex::Entity(len) = self.state { len as u64 } else { 0 }
    }
}

/// EPUB 3 `<meta refines="#id" property="…">` text for an element's id.
fn refinement(meta: &Node, id: &str, property: &str) -> String {
    let id = id.trim();
    if id.is_empty() {
        return String::new();
    }
    text(
        meta.all("meta")
            .find(|n| n.attr("refines").trim().strip_prefix('#') == Some(id) && n.attr("property").trim() == property),
    )
}

/// Series name and number: calibre's metas, else the first EPUB 3 collection
/// whose `collection-type` is `series` (case-insensitive) or absent with a
/// `group-position` (a `set` is no reading order).
fn series(meta: &Node) -> (String, String) {
    let calibre = |name| {
        meta.all("meta").find(|n| n.attr("name") == name).map_or_else(String::new, |n| squash(n.attr("content")))
    };
    let name = calibre("calibre:series");
    if !name.is_empty() {
        return (name, calibre("calibre:series_index"));
    }
    meta.all("meta")
        .filter(|n| n.attr("property").trim() == "belongs-to-collection")
        .filter_map(|n| {
            let name = text(Some(n));
            if name.is_empty() {
                return None;
            }
            let id = n.attr("id");
            let kind = refinement(meta, id, "collection-type");
            let position = refinement(meta, id, "group-position");
            (kind.eq_ignore_ascii_case("series") || (kind.is_empty() && !position.is_empty()))
                .then_some((name, position))
        })
        .next()
        .unwrap_or_default()
}

/// The first title's `file-as` name, else calibre's `calibre:title_sort`.
fn title_sort(meta: &Node) -> String {
    let file_as = meta.find("title").map(|title| file_as(meta, title)).unwrap_or_default();
    if !file_as.is_empty() {
        return file_as;
    }
    meta.all("meta")
        .find(|n| n.attr("name") == "calibre:title_sort")
        .map_or_else(String::new, |n| squash(n.attr("content")))
}

/// The first creator's sort name, whatever its role.
fn author_sort(meta: &Node) -> String {
    let Some(creator) = meta.all("creator").find(|n| !text(Some(n)).is_empty()) else { return String::new() };
    file_as(meta, creator)
}

/// A title's or creator's EPUB 2 `opf:file-as` attribute or EPUB 3 `file-as` refinement.
fn file_as(meta: &Node, element: &Node) -> String {
    let attribute = squash(element.attr("file-as"));
    if attribute.is_empty() { refinement(meta, element.attr("id"), "file-as") } else { attribute }
}

/// The creators whose role (EPUB 2 `opf:role` or an EPUB 3 `role`
/// refinement) is absent or `aut`, each with its own sort name.
fn creators(meta: &Node) -> Vec<super::Creator> {
    meta.all("creator")
        .filter_map(|n| {
            let name = text(Some(n));
            let mut role = squash(n.attr("role"));
            if role.is_empty() {
                role = refinement(meta, n.attr("id"), "role");
            }
            (!name.is_empty() && (role.is_empty() || role.eq_ignore_ascii_case("aut")))
                .then(|| super::Creator { name, sort: file_as(meta, n) })
        })
        .collect()
}

/// Whether a description shows any text once its markup is left out.
fn has_text(description: &str) -> bool {
    let mut tag = false;
    description.chars().any(|c| {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ => return !tag && c.is_alphanumeric(),
        }
        false
    })
}

/// The book's description (synopsis) as written in the package: usually
/// HTML, sometimes plain text with blank lines between paragraphs. `None`
/// when it has no text.
pub fn synopsis(path: &Path) -> Result<Option<String>> {
    let mut zip = open(path)?;
    let (_, package) = package(&mut zip)?;
    Ok(package
        .find("metadata")
        .and_then(|meta| meta.all("description").find(|n| has_text(&n.text)))
        .map(|n| n.text.trim().to_owned()))
}

pub fn read(path: &Path) -> Result<Metadata> {
    let mut result = read_metadata(path)?;
    if result.title.is_empty() {
        result.title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    }
    Ok(result)
}

/// How much markup an SVG cover may stand for once usvg copies in what each
/// `<use>` points to (64 per element plus its text and attributes): no more
/// than the parse limits allow without one. Nested uses multiply, so a 1 KB
/// file could otherwise build a tree of hundreds of megabytes.
const SVG_EXPANDED_LIMIT: u64 = XML_LIMIT + 64 * XML_NODES as u64;
/// Longer `<use>` chains than any real cover has; this also ends cycles.
const SVG_USE_DEPTH: usize = 8;

/// Self-contained vector covers only. Resource references and filters fall back
/// rather than reading external files or allocating large intermediate surfaces.
pub fn validate_svg(bytes: &[u8]) -> Result<()> {
    fn index<'a>(node: &'a Node, ids: &mut HashMap<&'a str, Vec<&'a Node>>) {
        if let Some(id) = node.attrs.get("id") {
            ids.entry(id.as_str()).or_default().push(node);
        }
        for child in &node.children {
            index(child, ids);
        }
    }
    /// Adds the markup `node` stands for, `<use>` targets copied in, to
    /// `total`; `None` once it passes the limit. A repeated id counts every
    /// element that has it.
    fn expand(node: &Node, ids: &HashMap<&str, Vec<&Node>>, depth: usize, total: &mut u64) -> Option<()> {
        *total += 64 + node.text.len() as u64 + node.attrs.iter().map(|(k, v)| (k.len() + v.len()) as u64).sum::<u64>();
        if *total > SVG_EXPANDED_LIMIT {
            return None;
        }
        for child in &node.children {
            expand(child, ids, depth, total)?;
        }
        if node.name == "use"
            && let Some(targets) = node.attrs.get("href").and_then(|h| ids.get(h.trim_start_matches('#')))
        {
            if depth == SVG_USE_DEPTH {
                return None;
            }
            for target in targets {
                expand(target, ids, depth + 1, total)?;
            }
        }
        Some(())
    }
    fn validate(node: &Node) -> Result<()> {
        ensure!(
            !matches!(node.name.as_str(), "image" | "filter" | "foreignObject" | "text"),
            "unsupported SVG resource"
        );
        for (key, value) in &node.attrs {
            if key == "href" {
                ensure!(value.starts_with('#'), "external SVG resource");
            }
        }
        for child in &node.children {
            validate(child)?;
        }
        Ok(())
    }
    let root = xml(bytes)?;
    validate(&root)?;
    let mut ids = HashMap::new();
    index(&root, &mut ids);
    ensure!(expand(&root, &ids, 0, &mut 0).is_some(), "SVG cover expands too far");
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    pub fn fixture(path: &Path, opf: &str, extra: &[(&str, &[u8])]) -> Result<()> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in [
            ("META-INF/container.xml", br#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#.as_slice()),
            ("OPS/book.opf", opf.as_bytes()),
        ].into_iter().chain(extra.iter().copied()) {
            zip.start_file(name, options)?;
            zip.write_all(data)?;
        }
        zip.finish()?;
        Ok(())
    }

    #[test]
    fn length_counts_visible_text() {
        let length = |html: &str| {
            let mut counter = TextCounter::default();
            html.bytes().for_each(|b| counter.feed(b));
            counter.finish()
        };
        for (html, expected) in [
            ("<p class=\"a\">Hello</p>", 5),
            ("<html><head><title>Title</title></head><body><p>ab</p></body></html>", 2),
            ("<SCRIPT>if (a<b) x = \"</p>\";</SCRIPT>ab<style>p { color: red }</style>", 2),
            ("<!-- a > b -- c -->ab", 2),
            ("<script src=\"x.js\"/>ab<head/>cd<style/>ef", 6),
            ("<header>ab</header>", 2),
            ("<p title=\"a>b\">c</p>", 1),
            ("AT&T &amp; b&#233; &", 11),
            ("a  \n\t b</p>\n  <p> c", 5),
            ("é世😀", 3),
        ] {
            assert_eq!(length(html), expected, "{html}");
        }
    }

    #[test]
    fn length_sums_html_spine_items_within_the_byte_limit() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-length-{}.epub", std::process::id()));
        let one = b"<html><body><p>Hello</p></body></html>";
        fixture(
            &path,
            r#"<package><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/><item id="gone" href="gone.xhtml" media-type="application/xhtml+xml"/><item id="pic" href="pic.png" media-type="image/png"/><item id="two" href="text/two.html" media-type="text/html"/></manifest><spine><itemref idref="one"/><itemref idref="gone"/><itemref idref="pic"/><itemref idref="none"/><itemref idref="two"/></spine></package>"#,
            &[("OPS/one.xhtml", one), ("OPS/pic.png", b"png bytes"), ("OPS/text/two.html", b"<html>abcdef</html>")],
        )?;
        assert_eq!(read(&path)?.length, 11);
        let mut zip = open(&path)?;
        let (package_path, package) = package(&mut zip)?;
        // The limit cuts the second item's opening tag and three letters of
        // its text; the count stops there and the cut isn't taken for DRM.
        assert_eq!(
            spine_length(&mut zip, &package_path, &package, one.len() as u64 + "<html>abc".len() as u64),
            (8, false)
        );
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn epub2_and_3_metadata_and_cover_paths() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-metadata-{}.epub", std::process::id()));
        fixture(
            &path,
            r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Граф &amp; 世界</dc:title><dc:creator>One</dc:creator><dc:creator>Two</dc:creator><dc:language>ru</dc:language><meta name="cover" content="old"/></metadata><manifest><item id="old" href="old.png" media-type="image/png"/><item href="../images/a%20b.png" properties="nav cover-image"/></manifest></package>"#,
            &[("images/a b.png", b"png"), ("OPS/old.png", b"old")],
        )?;
        let m = read(&path)?;
        assert_eq!(m.title, "Граф & 世界");
        assert_eq!(m.authors, "One, Two");
        assert_eq!(m.cover.as_deref(), Some("images/a b.png"));
        fixture(
            &path,
            r#"<package><metadata><meta name="cover" content="old"/></metadata><manifest><item id="old" href="old.png" media-type="image/png"/></manifest></package>"#,
            &[("OPS/old.png", b"old")],
        )?;
        assert_eq!(read(&path)?.cover.as_deref(), Some("OPS/old.png"));
        fixture(
            &path,
            r#"<package><guide><reference type="cover" href="cover.xhtml"/></guide></package>"#,
            &[("OPS/cover.xhtml", br#"<!DOCTYPE html PUBLIC 'example' 'https://example.invalid/test.dtd'><html><body><img src="../cover.png"/></body></html>"#), ("cover.png", b"png")],
        )?;
        assert_eq!(read(&path)?.cover.as_deref(), Some("cover.png"));
        // A page is parsed once however often it's listed, and only the
        // first few pages are.
        let page =
            |img: bool| format!("<html><body>{}</body></html>", if img { r#"<img src="../cover.png"/>"# } else { "" });
        let (blank, cover) = (page(false), page(true));
        for (refs, found) in [("aaabc", true), ("abcd", false)] {
            let guide: String =
                refs.chars().map(|c| format!(r#"<reference type="cover" href="{c}.xhtml"/>"#)).collect();
            fixture(
                &path,
                &format!(r#"<package><guide>{guide}<reference type="cover" href="z.xhtml"/></guide></package>"#),
                &[
                    ("OPS/a.xhtml", blank.as_bytes()),
                    ("OPS/b.xhtml", blank.as_bytes()),
                    ("OPS/c.xhtml", blank.as_bytes()),
                    ("OPS/d.xhtml", blank.as_bytes()),
                    ("OPS/z.xhtml", cover.as_bytes()),
                    ("cover.png", b"png"),
                ],
            )?;
            assert_eq!(read(&path)?.cover.is_some(), found, "{refs}");
        }
        fixture(&path, "<package/>", &[])?;
        assert_eq!(read(&path)?.title, path.file_stem().unwrap().to_string_lossy());
        fixture(&path, "<package>", &[])?;
        assert!(read(&path).is_err());
        std::fs::write(&path, b"not an EPUB")?;
        assert!(read(&path).is_err());
        std::fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn series_and_author_sort_names() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-series-{}.epub", std::process::id()));
        let read_opf = |metadata: &str| -> Result<Metadata> {
            fixture(
                &path,
                &format!(
                    r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">{title}{metadata}</metadata></package>"#,
                    title = if metadata.contains("<dc:title") { "" } else { "<dc:title>T</dc:title>" },
                ),
                &[],
            )?;
            read(&path)
        };
        let fields = |m: Metadata| (m.series, m.series_index, m.author_sort);
        let series_label = |m: &Metadata| crate::screens::format::series_label(m, crate::i18n::L10n::default());
        // calibre, with EPUB 2's file-as attribute on the first creator.
        let m = read_opf(
            r#"<dc:creator opf:file-as="Sanderson, Brandon">Brandon Sanderson</dc:creator><dc:creator opf:file-as="Other">Other</dc:creator><meta name="calibre:series" content="Mistborn"/><meta name="calibre:series_index" content="3.0"/>"#,
        )?;
        assert_eq!(series_label(&m).as_deref(), Some("Mistborn · Book 3"));
        assert_eq!(fields(m), ("Mistborn".into(), "3.0".into(), "Sanderson, Brandon".into()));
        // EPUB 3 refinements: a set is skipped, the series is found by its id,
        // and file-as refines the creator.
        let m = read_opf(
            r##"<dc:creator id="a">Ryan Cahill</dc:creator><meta refines="#a" property="file-as">Cahill, Ryan</meta><meta property="belongs-to-collection" id="set">Modern Library 100</meta><meta refines="#set" property="collection-type">set</meta><meta property="belongs-to-collection" id="c">The Bound and the Broken</meta><meta refines="#c" property="collection-type">series</meta><meta refines="#c" property="group-position">1.5</meta>"##,
        )?;
        assert_eq!(series_label(&m).as_deref(), Some("The Bound and the Broken · Book 1.5"));
        assert_eq!(fields(m), ("The Bound and the Broken".into(), "1.5".into(), "Cahill, Ryan".into()));
        // A set (even with a group-position) and an untyped collection without
        // a group-position are ignored; no number leaves just the name.
        let m = read_opf(
            r##"<meta property="belongs-to-collection" id="set">Modern Library 100</meta><meta refines="#set" property="collection-type">set</meta><meta refines="#set" property="group-position">42</meta>"##,
        )?;
        assert_eq!((series_label(&m), fields(m)), (None, Default::default()));
        let m = read_opf(r#"<meta property="belongs-to-collection" id="u">Anthology</meta>"#)?;
        assert_eq!((series_label(&m), fields(m)), (None, Default::default()));
        // Case-insensitive `Series` collection-type, absent collection-type
        // with a non-empty group-position, and whitespace around refines/id/property.
        let m = read_opf(
            r##"<meta property="belongs-to-collection" id="s">Stormlight</meta><meta refines="#s" property="collection-type">Series</meta><meta refines="#s" property="group-position">4</meta>"##,
        )?;
        assert_eq!(fields(m), ("Stormlight".into(), "4".into(), String::new()));
        let m = read_opf(
            r##"<meta property="belongs-to-collection" id="v">First Law</meta><meta refines="#v" property="group-position">2</meta>"##,
        )?;
        assert_eq!(fields(m), ("First Law".into(), "2".into(), String::new()));
        let m = read_opf(
            r##"<dc:creator id=" a ">Ursula K. Le Guin</dc:creator><meta refines=" #a " property=" file-as ">Le Guin, Ursula K.</meta><meta property=" belongs-to-collection " id=" c ">Earthsea</meta><meta refines=" #c " property=" collection-type "> Series </meta><meta refines=" #c " property=" group-position "> 1 </meta>"##,
        )?;
        assert_eq!(fields(m), ("Earthsea".into(), "1".into(), "Le Guin, Ursula K.".into()));
        let m = read_opf(r#"<meta name="calibre:series" content="Dune"/>"#)?;
        assert_eq!(series_label(&m).as_deref(), Some("Dune"));
        // Title sort names: the EPUB 3 refinement or EPUB 2 attribute on the
        // first title, before calibre's meta; none leaves it empty.
        let calibre = r#"<meta name="calibre:title_sort" content=" Hobbit,  The "/>"#;
        for (metadata, expected) in [
            (
                format!(
                    r##"<dc:title id="t">The Hobbit</dc:title><meta refines="#t" property="file-as">Hobbit, The (refined)</meta>{calibre}"##
                ),
                "Hobbit, The (refined)",
            ),
            (
                format!(r#"<dc:title opf:file-as="Hobbit, The (attribute)">The Hobbit</dc:title>{calibre}"#),
                "Hobbit, The (attribute)",
            ),
            (calibre.to_owned(), "Hobbit, The"),
            (String::new(), ""),
        ] {
            assert_eq!(read_opf(&metadata)?.title_sort, expected, "{metadata}");
        }
        std::fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn creators_by_role_and_capped_subjects() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-creators-{}.epub", std::process::id()));
        let subjects: String = (0..20).map(|i| format!("<dc:subject> Tag  {i} </dc:subject>")).collect();
        let long = "x".repeat(100);
        fixture(
            &path,
            &format!(
                r##"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf"><dc:creator opf:role="aut" opf:file-as="Pratchett, Terry">Terry Pratchett</dc:creator><dc:creator opf:role="ill">Josh Kirby</dc:creator><dc:creator id="b">Neil Gaiman</dc:creator><meta refines="#b" property="file-as">Gaiman, Neil</meta><meta refines="#b" property="role" scheme="marc:relators">aut</meta><dc:creator id="t">Ann Translator</dc:creator><meta refines="#t" property="role" scheme="marc:relators">trl</meta><dc:creator>No Role</dc:creator><dc:subject>{long}</dc:subject><dc:subject> </dc:subject>{subjects}</metadata></package>"##
            ),
            &[],
        )?;
        let m = read(&path)?;
        let creator = |name: &str, sort: &str| crate::library::Creator { name: name.into(), sort: sort.into() };
        assert_eq!(
            m.creators,
            [
                creator("Terry Pratchett", "Pratchett, Terry"),
                creator("Neil Gaiman", "Gaiman, Neil"),
                creator("No Role", "")
            ]
        );
        // Display and sort fields keep every creator, as before.
        assert_eq!(m.authors, "Terry Pratchett, Josh Kirby, Neil Gaiman, Ann Translator, No Role");
        assert_eq!(m.author_sort, "Pratchett, Terry");
        assert_eq!(m.subjects.len(), crate::library::MAX_SUBJECTS);
        assert_eq!(m.subjects[0], "x".repeat(crate::library::MAX_SUBJECT_CHARS));
        assert_eq!(m.subjects[1..4], ["Tag 0", "Tag 1", "Tag 2"]);
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn drm_epubs_are_refused_but_font_obfuscation_is_not() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-drm-{}.epub", std::process::id()));
        let encryption = |algorithms: &[&str]| {
            let data: String = algorithms
                .iter()
                .map(|a| format!(r#"<enc:EncryptedData><enc:EncryptionMethod Algorithm="{a}"/><enc:CipherData><enc:CipherReference URI="OPS/x"/></enc:CipherData></enc:EncryptedData>"#))
                .collect();
            format!(
                r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#">{data}</encryption>"#
            )
        };
        let fonts = encryption(&FONT_OBFUSCATION);
        let adept = encryption(&[FONT_OBFUSCATION[0], "http://www.w3.org/2001/04/xmlenc#aes128-cbc"]);
        for (xml, drm) in [(None, false), (Some(&fonts), false), (Some(&adept), true)] {
            let extra: Vec<(&str, &[u8])> = xml.iter().map(|x| ("META-INF/encryption.xml", x.as_bytes())).collect();
            fixture(&path, "<package/>", &extra)?;
            let result = refuse_drm(&path);
            assert_eq!(result.is_err(), drm, "{xml:?}");
            if let Err(e) = result {
                assert_eq!(format!("{e:#}"), DRM_MESSAGE);
            }
        }
        // Kobo's DRM: no `encryption.xml`, the OPF is readable and the
        // entries are scrambled. `refuse_drm` is the safety net for those.
        let package = r#"<package><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="one"/></spine></package>"#;
        fixture(&path, package, &[("OPS/one.xhtml", &[0x9f, 0x2b, 0x00, 0xff, 0xc3, 0x28])])?;
        let result = refuse_drm(&path);
        assert_eq!(format!("{:#}", result.unwrap_err()), DRM_MESSAGE);
        fixture(&path, package, &[("OPS/one.xhtml", b"<html>ok</html>")])?;
        assert!(refuse_drm(&path).is_ok(), "readable entries are not refused");
        std::fs::remove_file(path)?;
        Ok(())
    }

    /// Kobo's DRM has no reliable `encryption.xml`: the OPF stays readable
    /// and the entries are scrambled. The opening bytes of each spine item
    /// decide, and the first scrambled item stops the length count.
    #[test]
    fn kobo_style_drm_flags_metadata_and_stops_the_length() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-kobo-drm-{}.epub", std::process::id()));
        let package = r#"<package><manifest>
            <item id="one" href="one.xhtml" media-type="application/xhtml+xml"/>
            <item id="two" href="two.xhtml" media-type="application/xhtml+xml"/>
            <item id="three" href="three.xhtml" media-type="application/xhtml+xml"/>
        </manifest><spine><itemref idref="one"/><itemref idref="two"/><itemref idref="three"/></spine></package>"#;
        let ciphertext: &[u8] = &[0x9f, 0x2b, 0x00, 0xff, 0xc3, 0x28, 0x81, 0x7f];
        // `encryption.xml` flags the book without reading any spine item.
        let enc = r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#"><enc:EncryptedData><enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/></enc:EncryptedData></encryption>"#;
        fixture(
            &path,
            package,
            &[("OPS/one.xhtml", b"<html>Hello</html>"), ("META-INF/encryption.xml", enc.as_bytes())],
        )?;
        let meta = read_metadata(&path)?;
        assert!(meta.drm_protected);
        assert_eq!(meta.length, 0, "an encrypted book's length is not counted");
        // A readable first item, then ciphertext: the count stops there.
        fixture(
            &path,
            package,
            &[
                ("OPS/one.xhtml", b"<html>Hello</html>"),
                ("OPS/two.xhtml", ciphertext),
                ("OPS/three.xhtml", b"<html>World</html>"),
            ],
        )?;
        let meta = read_metadata(&path)?;
        assert!(meta.drm_protected);
        assert_eq!(meta.length, 5, "the count stops at the ciphertext, before 'World'");
        // Readable opening bytes pass: UTF-8 with a BOM, a multi-byte
        // character cut by byte 512, UTF-16 with a BOM, and Latin-1.
        let bom = b"\xEF\xBB\xBF<html>Hello</html>".to_vec();
        let mut straddle = b"<html>".to_vec();
        straddle.extend(vec![b'a'; DRM_SAMPLE - 6 - 2]);
        straddle.extend_from_slice("€".as_bytes());
        straddle.extend_from_slice(b"</html>");
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend("<html>Hello</html>".encode_utf16().flat_map(u16::to_le_bytes));
        let mut utf16_be = vec![0xFE, 0xFF];
        utf16_be.extend("<html>Hello</html>".encode_utf16().flat_map(u16::to_be_bytes));
        let latin1: &[u8] = b"<?xml version=\"1.0\" encoding=\"iso-8859-1\"?><html>Caf\xE9</html>";
        for bytes in [bom.as_slice(), straddle.as_slice(), utf16.as_slice(), utf16_be.as_slice(), latin1] {
            fixture(&path, package, &[("OPS/one.xhtml", bytes)])?;
            let meta = read_metadata(&path)?;
            assert!(!meta.drm_protected, "{bytes:?}");
        }
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn rooted_package_and_cover_paths_resolve() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-rooted-{}.epub", std::process::id()));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path)?);
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in [
            (
                "META-INF/container.xml",
                r#"<container><rootfiles><rootfile full-path="/OEBPS/content.opf"/></rootfiles></container>"#,
            ),
            (
                "OEBPS/content.opf",
                r#"<package><metadata><meta name="cover" content="c"/></metadata><manifest><item id="c" href="/OEBPS/images/cover.png" media-type="image/png"/></manifest></package>"#,
            ),
            ("OEBPS/images/cover.png", "png"),
        ] {
            zip.start_file(name, options)?;
            zip.write_all(data.as_bytes())?;
        }
        zip.finish()?;
        assert_eq!(read(&path)?.cover.as_deref(), Some("OEBPS/images/cover.png"));
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn bounded_xml_and_local_paths() -> Result<()> {
        assert!(resolve("OPS/book.opf", "../../no.png").is_err());
        assert!(resolve("OPS/book.opf", "https://example.com/a.png").is_err());
        assert!(resolve("", "%2fetc/passwd").is_err());
        assert!(resolve("OPS/book.opf", "//example.com/a.png").is_err());
        assert_eq!(resolve("OPS/book.opf", "/images/cover.jpg")?, "images/cover.jpg");
        assert_eq!(resolve("", "/OEBPS/content.opf")?, "OEBPS/content.opf");
        assert_eq!(resolve("OPS/book.opf", "../a%20b.png#fragment")?, "a b.png");
        assert!(xml(b"<!DOCTYPE package [<!ENTITY x 'boom'>]><package/>").is_err());
        assert!(xml(b"<!DOCTYPE html PUBLIC 'example' 'https://example.invalid/test.dtd'><html/>").is_ok());
        assert!(xml("<a>".repeat(70).as_bytes()).is_err());
        // A text field holds its nested text once, not once per element.
        let title = xml(b"<title><span><b>Deep</b> title</span></title>")?;
        assert_eq!((title.text.as_str(), title.children[0].text.as_str()), ("Deep title", ""));
        // A symbol reused many times passes; nested `<use>` multiplies and is
        // refused before usvg builds the copies.
        let svg =
            |body: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{body}</svg>"#);
        let reuse = svg(&format!(
            r##"<defs><rect id="r" width="1" height="1"/></defs>{}"##,
            r##"<use href="#r"/>"##.repeat(200)
        ));
        assert!(validate_svg(reuse.as_bytes()).is_ok());
        let mut bomb = String::from(r#"<defs><rect id="l0" width="1" height="1"/>"#);
        for level in 1..6 {
            let uses = format!(r##"<use xlink:href="#l{}"/>"##, level - 1).repeat(40);
            bomb += &format!(r#"<g id="l{level}">{uses}</g>"#);
        }
        bomb += r##"</defs><use href="#l5"/>"##;
        assert!(validate_svg(svg(&bomb).as_bytes()).is_err());
        let cycle = svg(r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##);
        assert!(validate_svg(cycle.as_bytes()).is_err());
        let mut data = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut data);
            zip.start_file("huge", zip::write::SimpleFileOptions::default())?;
            zip.write_all(&[0; 1025])?;
            zip.finish()?;
        }
        assert!(entry(&mut ZipArchive::new(data)?, "huge", 1024).is_err());
        Ok(())
    }
    #[test]
    fn synopses_from_escaped_html_xhtml_and_plain_text() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-synopsis-{}.epub", std::process::id()));
        let opf = |description: &str| {
            format!(
                r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>T</dc:title>{description}</metadata></package>"#
            )
        };
        // Calibre and most stores escape the HTML.
        fixture(
            &path,
            &opf("<dc:description>&lt;p&gt;A &lt;i&gt;sweeping&lt;/i&gt; saga.&lt;/p&gt;</dc:description>"),
            &[],
        )?;
        assert_eq!(read(&path)?.synopsis, Some(true));
        assert_eq!(synopsis(&path)?.as_deref(), Some("<p>A <i>sweeping</i> saga.</p>"));
        // XHTML elements keep their text and paragraph breaks.
        fixture(
            &path,
            &opf(
                r#"<dc:description><div xmlns="http://www.w3.org/1999/xhtml"><p>One <i>two</i>.</p><p>Three<br/>four</p></div></dc:description>"#,
            ),
            &[],
        )?;
        assert_eq!(synopsis(&path)?.as_deref(), Some("One two.\n\nThree\nfour"));
        // An empty or markup-only description, or none, is no synopsis.
        for description in
            ["<dc:description>  </dc:description>", "<dc:description>&lt;p&gt; &lt;/p&gt;</dc:description>", ""]
        {
            fixture(&path, &opf(description), &[])?;
            assert_eq!(read(&path)?.synopsis, Some(false), "{description}");
            assert_eq!(synopsis(&path)?, None);
        }
        // The first description with text wins.
        fixture(&path, &opf("<dc:description/><dc:description>Plain.\n\nSecond.</dc:description>"), &[])?;
        assert_eq!(synopsis(&path)?.as_deref(), Some("Plain.\n\nSecond."));
        // A package without metadata has been read, not left unknown.
        fixture(&path, "<package/>", &[])?;
        assert_eq!(read(&path)?.synopsis, Some(false));
        std::fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn spine_page_progression_direction() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-page-prog-{}.epub", std::process::id()));
        for (spine, expected) in [
            (r#"<spine page-progression-direction="rtl"/>"#, Some(super::super::PageProgression::Rtl)),
            (r#"<spine page-progression-direction="ltr"/>"#, Some(super::super::PageProgression::Ltr)),
            (r#"<spine page-progression-direction=" RTL "/>"#, Some(super::super::PageProgression::Rtl)),
            (r#"<spine page-progression-direction=" Ltr "/>"#, Some(super::super::PageProgression::Ltr)),
            (r#"<spine page-progression-direction="default"/>"#, None),
            (r#"<spine/>"#, None),
        ] {
            let opf = format!(r#"<package><metadata/><manifest/>{spine}</package>"#);
            fixture(&path, &opf, &[])?;
            assert_eq!(read(&path)?.page_progression, expected, "{spine}");
        }
        std::fs::remove_file(path)?;
        Ok(())
    }
}
