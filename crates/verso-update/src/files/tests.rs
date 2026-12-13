use super::*;
use crate::{Archive, Component, FORMAT, FileEntry, MODE_FILE, component_hash, sha256_hex, trusted_comment};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;

fn v(s: &str) -> Version {
    s.parse().unwrap()
}

/// A signing key made for the run, as the app's tests do.
struct Keys {
    pk: minisign::PublicKey,
    sk: minisign::SecretKey,
    text: String,
}

impl Keys {
    fn new() -> Keys {
        let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        let text = pair.pk.to_box().unwrap().into_string();
        Keys { pk: pair.pk, sk: pair.sk, text }
    }

    fn sign(&self, bytes: &[u8], comment: &str) -> String {
        minisign::sign(Some(&self.pk), &self.sk, bytes, Some(comment), None).unwrap().into_string()
    }
}

fn component(id: &str, required: bool, tag: &str, url: &str, size: u64) -> Component {
    let files = vec![FileEntry {
        path: format!("{id}.bin"),
        size: 10,
        sha256: sha256_hex(format!("{id}{tag}").as_bytes()),
        mode: MODE_FILE,
    }];
    Component {
        id: id.into(),
        hash: component_hash("verso", &files),
        required,
        min_app: None,
        install: "verso".into(),
        name: id.into(),
        description: String::new(),
        archive: Archive { url: url.into(), size, sha256: sha256_hex(id.as_bytes()) },
        files,
    }
}

/// Release `version`: a required app and an optional `fonts` module (700
/// bytes, content tagged `fonts_tag`).
fn release(version: &str, fonts_tag: &str) -> Manifest {
    let m = Manifest {
        format: FORMAT,
        version: v(version),
        released: "2026-12-01".into(),
        notes: String::new(),
        details: String::new(),
        components: vec![
            component("app", true, version, &format!("app-{version}.tar.gz"), 100),
            component("fonts", false, fonts_tag, &format!("https://x.example/dl/fonts-{version}.tar.gz?a=1"), 700),
        ],
    };
    m.validate().unwrap();
    m
}

fn installed(m: &Manifest, ids: &[&str]) -> Installed {
    Installed::from_manifest(m, ids, false)
}

/// What goes into a test zip.
struct Embed {
    /// The version in the entry's path.
    path_version: String,
    manifest: Vec<u8>,
    /// None: unsigned.
    signature: Option<String>,
    platform: Platform,
}

impl Embed {
    /// `m`, signed by `keys` for `platform`.
    fn of(m: &Manifest, keys: &Keys, platform: Platform) -> Embed {
        let manifest = serde_json::to_vec(m).unwrap();
        let signature = Some(keys.sign(&manifest, &trusted_comment(&m.version, platform)));
        Embed { path_version: m.version.to_string(), manifest, signature, platform }
    }
}

type Entries = Vec<(String, Vec<u8>)>;

fn write_zip(path: &Path, entries: &[(String, Vec<u8>)]) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        zip.start_file(name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn embed_entries(e: &Embed) -> Entries {
    let name = format!("{}{RELEASE_DIR}/{}/latest.json", prefix(e.platform), e.path_version);
    let mut entries = vec![("verso/app.bin".to_owned(), b"app".to_vec()), (name.clone(), e.manifest.clone())];
    if let Some(sig) = &e.signature {
        entries.push((format!("{name}.minisig"), sig.clone().into_bytes()));
    }
    entries
}

struct Drive {
    dir: tempfile::TempDir,
    keys: Keys,
}

impl Drive {
    fn new() -> Drive {
        Drive { dir: tempfile::tempdir().unwrap(), keys: Keys::new() }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// A release zip of `m` named `name`.
    fn zip(&self, name: &str, m: &Manifest, platform: Platform) {
        write_zip(&self.path(name), &embed_entries(&Embed::of(m, &self.keys, platform)));
    }

    fn scan(&self, platform: Platform, installed: Option<&Installed>, app: &str) -> Found {
        scan(&[("top", self.dir.path())], platform, &[&self.keys.text], installed, &v(app), None)
    }

    fn kindle(&self, installed: Option<&Installed>) -> Found {
        self.scan(Platform::Kindle, installed, "0.5.0")
    }
}

fn names(files: &[FileInfo]) -> Vec<String> {
    files.iter().map(|f| f.path.file_name().unwrap().to_str().unwrap().to_owned()).collect()
}

fn refusals(found: &Found) -> Vec<(String, Reason)> {
    found.refused.iter().map(|r| (r.file.path.file_name().unwrap().to_str().unwrap().to_owned(), r.reason)).collect()
}

#[test]
fn the_version_comes_from_the_manifest_not_the_name() {
    let d = Drive::new();
    let m = release("0.6.0", "a");
    d.zip("verso-9.9.9.zip", &m, Platform::Kindle);
    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    let update = found.update.unwrap();
    assert_eq!(update.offer.version, v("0.6.0"));
    assert_eq!(update.manifest, m);
    assert_eq!(update.manifest_bytes, serde_json::to_vec(&m).unwrap());
    assert!(update.signature.contains("trusted comment: verso 0.6.0"));
    assert_eq!(update.file.folder, "top");
    assert_eq!(update.file.size, fs::metadata(d.path("verso-9.9.9.zip")).unwrap().len());
    assert!(update.file.mtime > 0);
}

#[test]
fn each_refusal_has_its_reason() {
    let d = Drive::new();
    let m = release("0.6.0", "a");
    let embed = |m: &Manifest| Embed::of(m, &d.keys, Platform::Kindle);
    let mut cases: Vec<(&str, Entries, Reason)> = Vec::new();

    // Signed by a key the build doesn't trust.
    cases.push(("other key", embed_entries(&Embed::of(&m, &Keys::new(), Platform::Kindle)), Reason::NotSigned));
    // The signed comment names the other platform.
    let mut e = embed(&m);
    e.signature = Some(d.keys.sign(&e.manifest, &trusted_comment(&m.version, Platform::Kobo)));
    cases.push(("other platform's comment", embed_entries(&e), Reason::NotSigned));
    // The manifest changed after signing.
    let mut e = embed(&m);
    e.manifest.push(b' ');
    cases.push(("tampered", embed_entries(&e), Reason::NotSigned));
    // No signature entry.
    let mut e = embed(&m);
    e.signature = None;
    cases.push(("unsigned", embed_entries(&e), Reason::NotSigned));
    // No embedded manifest.
    cases.push(("no manifest", vec![("verso/app.bin".into(), b"app".to_vec())], Reason::NotReleaseZip));
    // Two.
    let mut entries = embed_entries(&embed(&m));
    entries.extend(embed_entries(&embed(&release("0.6.1", "a"))).into_iter().skip(1));
    cases.push(("two manifests", entries, Reason::NotReleaseZip));
    // The other platform's prefix.
    cases.push(("kobo prefix", embed_entries(&Embed::of(&m, &d.keys, Platform::Kobo)), Reason::NotReleaseZip));
    // The path's version differs from the signed one.
    let mut e = embed(&m);
    e.path_version = "0.7.0".into();
    cases.push(("other slot", embed_entries(&e), Reason::Damaged));
    // A changed component needs a newer app.
    let mut needs = release("0.6.0", "a");
    needs.components[0].min_app = Some(v("0.9.0"));
    cases.push(("min_app", embed_entries(&embed(&needs)), Reason::NeedsNewer));
    // A newer manifest format, signed.
    let mut newer = release("0.6.0", "a");
    newer.format = FORMAT + 1;
    cases.push(("format", embed_entries(&embed(&newer)), Reason::NeedsNewer));
    // A newer format that doesn't fit today's fields.
    let mut e = embed(&m);
    e.manifest = br#"{"format":2,"version":"0.6.0"}"#.to_vec();
    e.signature = Some(d.keys.sign(&e.manifest, &trusted_comment(&v("0.6.0"), Platform::Kindle)));
    cases.push(("format, other fields", embed_entries(&e), Reason::NeedsNewer));
    // Signed junk.
    let mut e = embed(&m);
    e.manifest = b"{}".to_vec();
    e.signature = Some(d.keys.sign(b"{}", &trusted_comment(&v("0.6.0"), Platform::Kindle)));
    cases.push(("junk", embed_entries(&e), Reason::Damaged));

    let old = installed(&release("0.5.0", "a"), &["app"]);
    for (what, entries, reason) in cases {
        write_zip(&d.path("verso-1.zip"), &entries);
        let found = d.kindle(Some(&old));
        assert!(found.update.is_none(), "{what}");
        assert_eq!(refusals(&found), [("verso-1.zip".to_owned(), reason)], "{what}");
    }
    // Not a zip.
    fs::write(d.path("verso-1.zip"), b"PK nothing").unwrap();
    assert_eq!(refusals(&d.kindle(Some(&old))), [("verso-1.zip".to_owned(), Reason::Damaged)]);
}

#[test]
fn a_same_version_zip_is_quiet_and_older_ones_are_refused() {
    let d = Drive::new();
    d.zip("verso-0.5.0.zip", &release("0.5.0", "a"), Platform::Kindle);
    d.zip("verso-0.4.0.zip", &release("0.4.0", "a"), Platform::Kindle);
    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    assert!(found.update.is_none());
    assert_eq!(names(&found.quiet), ["verso-0.5.0.zip"]);
    assert_eq!(refusals(&found), [("verso-0.4.0.zip".to_owned(), Reason::OlderVersion)]);
}

#[test]
fn the_newest_of_several_zips_wins() {
    let d = Drive::new();
    d.zip("verso-0.6.0.zip", &release("0.6.0", "a"), Platform::Kindle);
    d.zip("verso-0.7.0.zip", &release("0.7.0", "a"), Platform::Kindle);
    d.zip("verso-0.7.0 (1).zip", &release("0.7.0", "a"), Platform::Kindle);
    d.zip("verso-0.6.5.zip", &release("0.6.5", "a"), Platform::Kindle);
    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    assert_eq!(found.update.as_ref().unwrap().offer.version, v("0.7.0"));
    assert_eq!(found.quiet.len(), 1, "the copy of the same release");
    let mut older = refusals(&found);
    older.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        older,
        [("verso-0.6.0.zip".to_owned(), Reason::OlderVersion), ("verso-0.6.5.zip".to_owned(), Reason::OlderVersion)]
    );
}

#[test]
fn without_installed_json_the_running_app_is_the_baseline() {
    let d = Drive::new();
    d.zip("verso-0.6.0.zip", &release("0.6.0", "a"), Platform::Kindle);
    assert!(d.scan(Platform::Kindle, None, "0.5.0").update.is_some());
    // The running app is as new as the zip: nothing to install.
    let found = d.scan(Platform::Kindle, None, "0.6.0");
    assert!(found.update.is_none() && names(&found.quiet) == ["verso-0.6.0.zip"]);
    // An installed record at 0.6.0 with the same hashes: nothing to do.
    let found = d.kindle(Some(&installed(&release("0.6.0", "a"), &["app"])));
    assert!(found.update.is_none() && names(&found.quiet) == ["verso-0.6.0.zip"]);
}

#[test]
fn opening_a_zip_is_bounded() {
    let d = Drive::new();
    let m = release("0.6.0", "a");
    d.zip("verso-0.6.0.zip", &m, Platform::Kindle);
    let path = d.path("verso-0.6.0.zip");
    assert!(embedded(&path, Platform::Kindle, OPEN_BUDGET).is_ok());
    // Opening reads the end of the file and the central directory.
    assert_eq!(embedded(&path, Platform::Kindle, 20).err(), Some(Reason::Damaged));

    // Over the size cap: refused without being opened (a sparse file).
    let big = d.path("verso-0.7.0.zip");
    fs::File::create(&big).unwrap().set_len(MAX_ZIP_BYTES + 1).unwrap();
    let found = d.kindle(None);
    assert!(refusals(&found).contains(&("verso-0.7.0.zip".to_owned(), Reason::Damaged)));

    // Manifest and signature entries over their limits.
    let mut e = Embed::of(&m, &d.keys, Platform::Kindle);
    e.manifest = vec![b' '; MAX_MANIFEST_BYTES + 1];
    write_zip(&path, &embed_entries(&e));
    assert_eq!(embedded(&path, Platform::Kindle, OPEN_BUDGET).err(), Some(Reason::Damaged));
    let mut e = Embed::of(&m, &d.keys, Platform::Kindle);
    e.signature = Some("x".repeat(MAX_SIGNATURE_BYTES + 1));
    write_zip(&path, &embed_entries(&e));
    assert_eq!(embedded(&path, Platform::Kindle, OPEN_BUDGET).err(), Some(Reason::Damaged));
    // At the limit is fine.
    let mut e = Embed::of(&m, &d.keys, Platform::Kindle);
    e.manifest = vec![b' '; MAX_MANIFEST_BYTES];
    write_zip(&path, &embed_entries(&e));
    assert_eq!(embedded(&path, Platform::Kindle, OPEN_BUDGET).unwrap().1.len(), MAX_MANIFEST_BYTES);

    // `scan` opens with that budget: a valid release whose central directory
    // is far larger is refused rather than read to the end.
    fs::remove_file(&big).unwrap();
    let mut entries = embed_entries(&Embed::of(&m, &d.keys, Platform::Kindle));
    // Under 65,536 entries (no zip64), with long names.
    entries.extend((0..60_000).map(|i| (format!("pad/{}/{i}", "x".repeat(120)), Vec::new())));
    write_zip(&path, &entries);
    assert!(embedded(&path, Platform::Kindle, 64 << 20).is_ok());
    assert_eq!(refusals(&d.kindle(None)), [("verso-0.6.0.zip".to_owned(), Reason::Damaged)]);
}

/// A one-entry zip (`name`, deflated `data`, which inflates to nothing) by hand.
fn raw_zip(name: &str, data: &[u8]) -> Vec<u8> {
    let (n, len) = (name.len() as u16, data.len() as u32);
    let mut z = Vec::new();
    z.extend([0x50, 0x4b, 3, 4, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    z.extend(len.to_le_bytes());
    z.extend(0u32.to_le_bytes());
    z.extend(n.to_le_bytes());
    z.extend(0u16.to_le_bytes());
    z.extend(name.as_bytes());
    z.extend(data);
    let at = z.len() as u32;
    z.extend([0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    z.extend(len.to_le_bytes());
    z.extend(0u32.to_le_bytes());
    z.extend(n.to_le_bytes());
    z.extend([0u8; 16]);
    z.extend(name.as_bytes());
    let size = z.len() as u32 - at;
    z.extend([0x50, 0x4b, 5, 6, 0, 0, 0, 0, 1, 0, 1, 0]);
    z.extend(size.to_le_bytes());
    z.extend(at.to_le_bytes());
    z.extend(0u16.to_le_bytes());
    z
}

#[test]
fn a_zip_cannot_make_the_scan_read_far_more_than_its_entries() {
    let d = Drive::new();
    let path = d.path("verso-0.6.0.zip");
    let name = format!("{RELEASE_DIR}/0.6.0/latest.json");
    // A deflate stream of empty blocks: no output, however much it consumes.
    let blocks = |n: usize| {
        let mut data: Vec<u8> = [0, 0, 0, 0xff, 0xff].repeat(n);
        data.extend([1, 0, 0, 0xff, 0xff]);
        data
    };
    fs::write(&path, raw_zip(&name, &blocks(10))).unwrap();
    // The control reads the whole entry (and then misses the signature).
    assert_eq!(embedded(&path, Platform::Kindle, OPEN_BUDGET).err(), Some(Reason::NotSigned));
    fs::write(&path, raw_zip(&name, &blocks(ENTRY_BUDGET as usize / 5 + 1000))).unwrap();
    assert_eq!(embedded(&path, Platform::Kindle, OPEN_BUDGET).err(), Some(Reason::Damaged));
}

#[test]
fn a_zip_declaring_zip64_is_refused_before_it_is_opened() {
    let d = Drive::new();
    let path = d.path("verso-0.6.0.zip");
    d.zip("verso-0.6.0.zip", &release("0.6.0", "a"), Platform::Kindle);
    assert!(embedded(&path, Platform::Kindle, OPEN_BUDGET).is_ok());
    // A zip64 end-of-directory locator in the tail, which the crate would
    // size its entry table from.
    let valid = fs::read(&path).unwrap();
    let at = valid.len() - 22;
    let mut bytes = valid.clone();
    bytes.splice(at..at, [0x50, 0x4b, 6, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
    fs::write(&path, bytes).unwrap();
    assert_eq!(embedded(&path, Platform::Kindle, OPEN_BUDGET).err(), Some(Reason::Damaged));
    // The locator's bytes away from an end record (here in the zip's
    // comment) are only data, as they can be in compressed data.
    let mut bytes = valid;
    let comment = b"PK\x06\x07 is only data here";
    let n = bytes.len();
    bytes[n - 2..].copy_from_slice(&(comment.len() as u16).to_le_bytes());
    bytes.extend_from_slice(comment);
    fs::write(&path, bytes).unwrap();
    assert!(embedded(&path, Platform::Kindle, OPEN_BUDGET).is_ok());
}

#[test]
fn only_regular_utf8_zips_of_the_platform_are_looked_at() {
    let d = Drive::new();
    let m = release("0.6.0", "a");
    d.zip("verso-0.6.0.zip", &m, Platform::Kindle);
    // Skipped: other platform's zip, resource-fork copy, a folder, a symlink,
    // names that aren't release names, a non-UTF-8 name.
    d.zip("verso-0.7.0-kobo.zip", &release("0.7.0", "a"), Platform::Kobo);
    d.zip("._verso-0.8.0.zip", &release("0.8.0", "a"), Platform::Kindle);
    fs::create_dir(d.path("verso-0.9.0.zip")).unwrap();
    std::os::unix::fs::symlink(d.path("verso-0.6.0.zip"), d.path("verso-0.6.1.zip")).unwrap();
    d.zip("notes-0.9.zip", &release("0.9.0", "a"), Platform::Kindle);
    d.zip("verso-beta.zip", &release("0.9.1", "a"), Platform::Kindle);
    d.zip("verso-0.9.4zip", &release("0.9.4", "a"), Platform::Kindle);
    let odd = std::ffi::OsStr::from_bytes(b"verso-0.9.2-\xff.zip");
    write_zip(&d.dir.path().join(odd), &embed_entries(&Embed::of(&release("0.9.2", "a"), &d.keys, Platform::Kindle)));
    // Not recursive.
    fs::create_dir(d.path("sub")).unwrap();
    write_zip(
        &d.path("sub/verso-0.9.3.zip"),
        &embed_entries(&Embed::of(&release("0.9.3", "a"), &d.keys, Platform::Kindle)),
    );

    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    assert_eq!(found.update.unwrap().offer.version, v("0.6.0"));
    assert!(found.quiet.is_empty() && found.refused.is_empty());
}

#[test]
fn names_match_in_any_case_and_every_folder_is_read() {
    let a = Drive::new();
    let b = Drive::new();
    a.zip("VERSO-0.6.0.ZIP", &release("0.6.0", "a"), Platform::Kindle);
    let found = scan(
        &[("top", a.dir.path()), ("documents", b.dir.path())],
        Platform::Kindle,
        &[&a.keys.text],
        None,
        &v("0.5.0"),
        None,
    );
    assert_eq!(found.update.unwrap().file.folder, "top");
    b.zip("verso-0.7.0.zip", &release("0.7.0", "a"), Platform::Kindle);
    // The second folder has another key's zip: refused there, the first still wins.
    let found = scan(
        &[("top", a.dir.path()), ("documents", b.dir.path())],
        Platform::Kindle,
        &[&a.keys.text],
        None,
        &v("0.5.0"),
        None,
    );
    assert_eq!(found.update.unwrap().offer.version, v("0.6.0"));
    assert_eq!(found.refused[0].file.folder, "documents");
}

#[test]
fn at_most_eight_zips_are_opened_newest_first() {
    let d = Drive::new();
    for i in 0..10 {
        d.zip(&format!("verso-0.6.{i}.zip"), &release(&format!("0.6.{i}"), "a"), Platform::Kindle);
        let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + i);
        fs::File::options().write(true).open(d.path(&format!("verso-0.6.{i}.zip"))).unwrap().set_modified(t).unwrap();
    }
    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    assert_eq!(found.update.unwrap().offer.version, v("0.6.9"));
    // 0.6.2 to 0.6.8 refused as older; 0.6.0 and 0.6.1 were never opened.
    assert_eq!(found.refused.len(), 7);
}

/// A part file with `size` bytes.
fn part(d: &Drive, name: &str, size: usize) {
    fs::write(d.path(name), vec![0u8; size]).unwrap();
}

#[test]
fn parts_match_by_archive_name_start_and_size() {
    let d = Drive::new();
    d.zip("verso-0.6.0.zip", &release("0.6.0", "b"), Platform::Kindle);
    let old = installed(&release("0.5.0", "a"), &["app", "fonts"]);

    // Not there: the installed, changed module blocks the offer.
    let found = d.kindle(Some(&old));
    assert!(found.parts.is_empty());
    assert_eq!(found.missing, [MissingPart { id: "fonts".into(), name: "fonts-0.6.0.tar.gz".into() }]);

    // Wrong size, wrong version in the name, a Kobo name: no match.
    part(&d, "fonts-0.6.0.tar.gz", 699);
    part(&d, "fonts-0.5.0.tar.gz", 700);
    part(&d, "kobo-fonts-0.6.0.tar.gz", 700);
    // A longer version or a resource-fork copy isn't it either.
    part(&d, "fonts-0.6.00.tar.gz", 700);
    part(&d, "._fonts-0.6.0.tar.gz", 700);
    assert_eq!(d.kindle(Some(&old)).missing.len(), 1);

    // A browser's renamed copy matches, in any case.
    part(&d, "Fonts-0.6.0 (1).TAR.GZ", 700);
    let found = d.kindle(Some(&old));
    assert!(found.missing.is_empty());
    assert_eq!(found.parts.len(), 1);
    assert_eq!(found.parts[0].id, "fonts");
    assert_eq!(found.parts[0].file.size, 700);
    assert_eq!(names(&[found.parts[0].file.clone()]), ["Fonts-0.6.0 (1).TAR.GZ"]);

    // Only the 32 newest part files are considered: older than that, it is missing.
    let at = |name: &str, secs: u64| {
        let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        fs::File::options().write(true).open(d.path(name)).unwrap().set_modified(t).unwrap();
    };
    at("Fonts-0.6.0 (1).TAR.GZ", 1_700_000_000);
    for i in 0..MAX_PART_FILES {
        part(&d, &format!("other-{i}.tar.gz"), 1);
        at(&format!("other-{i}.tar.gz"), 1_700_000_100 + i as u64);
    }
    for stale in ["fonts-0.6.0.tar.gz", "fonts-0.5.0.tar.gz", "kobo-fonts-0.6.0.tar.gz", "fonts-0.6.00.tar.gz"] {
        fs::remove_file(d.path(stale)).unwrap();
    }
    assert_eq!(d.kindle(Some(&old)).missing.len(), 1);
    fs::remove_file(d.path("other-0.tar.gz")).unwrap();
    assert_eq!(d.kindle(Some(&old)).parts.len(), 1);
}

#[test]
fn parts_not_installed_are_added_and_unchanged_ones_left_alone() {
    let d = Drive::new();
    d.zip("verso-0.6.0.zip", &release("0.6.0", "b"), Platform::Kindle);
    part(&d, "fonts-0.6.0.tar.gz", 700);
    // Not installed: the file is the request.
    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    assert_eq!(found.parts.len(), 1);
    assert!(found.missing.is_empty());
    // Installed at the same hash: nothing to copy, and no missing file.
    let found = d.kindle(Some(&installed(&release("0.5.0", "b"), &["app", "fonts"])));
    assert!(found.parts.is_empty() && found.missing.is_empty());
    // Not installed and no file: nothing missing.
    fs::remove_file(d.path("fonts-0.6.0.tar.gz")).unwrap();
    let found = d.kindle(Some(&installed(&release("0.5.0", "a"), &["app"])));
    assert!(found.parts.is_empty() && found.missing.is_empty());
}

#[test]
fn module_parts_are_the_kept_manifests_parts_not_installed_with_a_file() {
    let d = Drive::new();
    let kept = release("0.5.0", "a");
    let scan = |installed: &Installed, kept: &Manifest| {
        scan(&[("top", d.dir.path())], Platform::Kindle, &[&d.keys.text], Some(installed), &v("0.5.0"), Some(kept))
            .module_parts
    };
    let (none, with_fonts) = (installed(&kept, &["app"]), installed(&kept, &["app", "fonts"]));
    // No zip needed. Another version's file (name or size) isn't this release's part.
    part(&d, "fonts-0.6.0.tar.gz", 700);
    part(&d, "fonts-0.5.0.tar.gz", 699);
    assert!(scan(&none, &kept).is_empty());
    part(&d, "Fonts-0.5.0 (1).tar.gz", 700);
    let parts = scan(&none, &kept);
    assert_eq!(parts.len(), 1);
    assert_eq!(names(&[parts[0].file.clone()]), ["Fonts-0.5.0 (1).tar.gz"]);
    // An installed part never gets a file.
    assert!(scan(&with_fonts, &kept).is_empty());
}

#[test]
fn kobo_uses_its_prefix_names_and_part_names() {
    let d = Drive::new();
    let mut m = release("0.6.0", "b");
    m.components[0].archive.url = "kobo-app-0.6.0.tar.gz".into();
    m.components[1].archive.url = "kobo-fonts-0.6.0.tar.gz".into();
    d.zip("verso-0.6.0-kobo.zip", &m, Platform::Kobo);
    // A browser's renamed copy of the same release is another file, not a stranger.
    d.zip("verso-0.6.0-kobo (1).zip", &m, Platform::Kobo);
    // The Kindle's zip next to it, which a Kobo skips, and the Kobo zip is
    // skipped by a Kindle.
    d.zip("verso-0.7.0.zip", &release("0.7.0", "a"), Platform::Kindle);
    part(&d, "kobo-fonts-0.6.0.tar.gz", 700);
    part(&d, "fonts-0.6.0.tar.gz", 700);
    let old = installed(&release("0.5.0", "a"), &["app", "fonts"]);

    let found = d.scan(Platform::Kobo, Some(&old), "0.5.0");
    let update = found.update.unwrap();
    assert_eq!(update.offer.version, v("0.6.0"));
    let mut both = names(std::slice::from_ref(&update.file));
    both.extend(names(&found.quiet));
    both.sort();
    assert_eq!(both, ["verso-0.6.0-kobo (1).zip", "verso-0.6.0-kobo.zip"]);
    assert_eq!(names(&[found.parts[0].file.clone()]), ["kobo-fonts-0.6.0.tar.gz"]);
    assert!(update.signature.contains("verso 0.6.0 kobo"));

    let found = d.scan(Platform::Kindle, Some(&old), "0.5.0");
    assert_eq!(found.update.unwrap().offer.version, v("0.7.0"));
    assert!(found.refused.is_empty() && found.quiet.is_empty());

    // A Kindle zip renamed as a Kobo one: the signed manifest decides, and
    // the entry prefix isn't there.
    fs::copy(d.path("verso-0.7.0.zip"), d.path("verso-0.8.0-kobo.zip")).unwrap();
    fs::remove_file(d.path("verso-0.6.0-kobo.zip")).unwrap();
    fs::remove_file(d.path("verso-0.6.0-kobo (1).zip")).unwrap();
    let found = d.scan(Platform::Kobo, Some(&old), "0.5.0");
    assert_eq!(refusals(&found), [("verso-0.8.0-kobo.zip".to_owned(), Reason::NotReleaseZip)]);
}
