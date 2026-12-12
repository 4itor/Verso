//! The release manifest (`latest.json`), the record of what is installed
//! (`installed.json`) and component hashing.
use crate::{Error, Version};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};

/// The manifest and `installed.json` format this code reads and writes.
pub const FORMAT: u32 = 1;
/// The longest short release note (`notes`), in bytes. Builds up to
/// 0.1.0-beta.10 refuse a manifest whose `notes` are longer.
pub const MAX_NOTES: usize = 2000;
/// The longest full release note (`details`), in bytes.
pub const MAX_DETAILS: usize = 16_000;
/// Upper bounds for the downloads of a check, so a broken server can't fill
/// memory. Manifests are a few kilobytes.
pub const MAX_MANIFEST_BYTES: usize = 1 << 20;
pub const MAX_SIGNATURE_BYTES: usize = 4096;
/// Where `installed.json` lives, relative to the storage root (`/mnt/us`).
pub const INSTALLED_PATH: &str = "verso/installed.json";
/// File modes a component may give its files: plain or executable.
pub const MODE_FILE: u32 = 0o644;
pub const MODE_EXEC: u32 = 0o755;

/// One release: what `latest.json` holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub version: Version,
    /// Release date, `YYYY-MM-DD`.
    pub released: String,
    /// Short plain text for builds that don't read `details`, derived from
    /// it by `verso-release pack`.
    #[serde(default)]
    pub notes: String,
    /// The full release notes: plain text, `## ` starts a heading and `- ` a
    /// bullet. Builds after 0.1.0-beta.10 show these when present, else `notes`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub details: String,
    pub components: Vec<Component>,
}

/// A part of Verso that is installed or replaced as a unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    /// [`component_hash`] of `install` and `files`: the component's version.
    pub hash: String,
    /// Required components are always installed and kept current; optional
    /// ones are updated only when installed.
    pub required: bool,
    /// The oldest app that can use this component.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app: Option<Version>,
    /// The folder the files go in, relative to the storage root (`/mnt/us`).
    pub install: String,
    /// A short name for an optional download, for titles and lists.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What an optional download holds, a line under its name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub archive: Archive,
    /// Every file the component owns, sorted by path.
    pub files: Vec<FileEntry>,
}

/// The `.tar.gz` that carries a component.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archive {
    /// Relative to the URL the manifest was requested from (before redirects).
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Relative to the component's `install` folder, `/`-separated.
    pub path: String,
    pub size: u64,
    pub sha256: String,
    /// [`MODE_FILE`] or [`MODE_EXEC`].
    pub mode: u32,
}

/// What is on the device: `/mnt/us/verso/installed.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub format: u32,
    pub version: Version,
    /// Installed by `scripts/deploy.sh` from a development build; automatic
    /// update checks are off.
    #[serde(default)]
    pub dev: bool,
    pub components: Vec<InstalledComponent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledComponent {
    pub id: String,
    pub hash: String,
    pub install: String,
    /// The component's files, so files a new version drops can be removed.
    pub files: Vec<String>,
}

impl Manifest {
    /// Parses and validates a manifest.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        // A newer format may not fit this schema: read its number first.
        #[derive(Deserialize)]
        struct Probe {
            format: u32,
        }
        let probe: Probe = serde_json::from_slice(bytes).map_err(|e| Error::Manifest(e.to_string()))?;
        if probe.format != FORMAT {
            return Err(Error::UnsupportedFormat(probe.format));
        }
        let manifest: Manifest = serde_json::from_slice(bytes).map_err(|e| Error::Manifest(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    /// The notes a build that reads `details` shows: those, else `notes`.
    pub fn shown_notes(&self) -> &str {
        if self.details.trim().is_empty() { &self.notes } else { &self.details }
    }

    /// Checks everything that doesn't need the archives: the format, safe
    /// paths, that no two components claim the same file, and every
    /// component's hash.
    pub fn validate(&self) -> Result<(), Error> {
        let bad = |msg: String| Err(Error::Manifest(msg));
        if self.format != FORMAT {
            return Err(Error::UnsupportedFormat(self.format));
        }
        if !is_date(&self.released) {
            return bad(format!("release date {:?} isn't YYYY-MM-DD", self.released));
        }
        if self.notes.len() > MAX_NOTES {
            return bad(format!("release notes are {} bytes, more than {MAX_NOTES}", self.notes.len()));
        }
        if self.details.len() > MAX_DETAILS {
            return bad(format!("release details are {} bytes, more than {MAX_DETAILS}", self.details.len()));
        }
        if self.components.is_empty() {
            return bad("no components".into());
        }
        let mut ids = HashSet::new();
        // Every installed path, lowercased: FAT ignores letter case, so paths
        // that differ only by case are the same file on the Kindle, whichever
        // components they come from.
        let mut owned = BTreeSet::new();
        for c in &self.components {
            if !is_id(&c.id) {
                return bad(format!("component id {:?} isn't lowercase letters, digits and dashes", c.id));
            }
            if !ids.insert(c.id.as_str()) {
                return bad(format!("component {:?} is listed twice", c.id));
            }
            if !is_safe_path(&c.install) {
                return bad(format!("component {:?} has an unsafe install folder {:?}", c.id, c.install));
            }
            if c.archive.url.is_empty() || c.archive.url.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
                return bad(format!("component {:?} has a bad archive URL", c.id));
            }
            if !is_sha256(&c.archive.sha256) {
                return bad(format!("component {:?} has a bad archive hash", c.id));
            }
            if c.files.is_empty() {
                return bad(format!("component {:?} has no files", c.id));
            }
            for (i, f) in c.files.iter().enumerate() {
                if !is_safe_path(&f.path) {
                    return bad(format!("component {:?} has an unsafe path {:?}", c.id, f.path));
                }
                if i > 0 && c.files[i - 1].path >= f.path {
                    return bad(format!("component {:?}: files aren't sorted or repeat {:?}", c.id, f.path));
                }
                if !is_sha256(&f.sha256) {
                    return bad(format!("component {:?}: bad hash for {:?}", c.id, f.path));
                }
                if f.mode != MODE_FILE && f.mode != MODE_EXEC {
                    return bad(format!("component {:?}: mode {:o} for {:?}", c.id, f.mode, f.path));
                }
                if !owned.insert(format!("{}/{}", c.install, f.path).to_lowercase()) {
                    return bad(format!(
                        "component {:?}: {:?} is installed twice (letter case is ignored)",
                        c.id, f.path
                    ));
                }
            }
            if c.hash != component_hash(&c.install, &c.files) {
                return bad(format!("component {:?}: its hash doesn't match its files", c.id));
            }
        }
        // A file can't be another file's folder (ignoring case, as above).
        for path in &owned {
            let mut folder = path.as_str();
            while let Some((parent, _)) = folder.rsplit_once('/') {
                if owned.contains(parent) {
                    return bad(format!("{parent:?} is both a file and a folder"));
                }
                folder = parent;
            }
        }
        Ok(())
    }
}

impl Installed {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let installed: Installed = serde_json::from_slice(bytes).map_err(|e| Error::Manifest(e.to_string()))?;
        if installed.format != FORMAT {
            return Err(Error::UnsupportedFormat(installed.format));
        }
        Ok(installed)
    }

    /// The record for a manifest's components with the given ids, as they
    /// are once installed.
    pub fn from_manifest(manifest: &Manifest, ids: &[&str], dev: bool) -> Self {
        let components = manifest
            .components
            .iter()
            .filter(|c| ids.contains(&c.id.as_str()))
            .map(|c| InstalledComponent {
                id: c.id.clone(),
                hash: c.hash.clone(),
                install: c.install.clone(),
                files: c.files.iter().map(|f| f.path.clone()).collect(),
            })
            .collect();
        Installed { format: FORMAT, version: manifest.version.clone(), dev, components }
    }

    pub fn component(&self, id: &str) -> Option<&InstalledComponent> {
        self.components.iter().find(|c| c.id == id)
    }
}

/// A component's version: SHA-256 over its install folder and its sorted
/// (path, mode, file hash) list. Rebuilding unchanged files gives the same
/// hash; any change to a file, its mode, the file list or the folder gives a
/// new one.
pub fn component_hash(install: &str, files: &[FileEntry]) -> String {
    let mut sorted: Vec<&FileEntry> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut h = Sha256::new();
    h.update(b"verso-component 1\n");
    h.update(install.as_bytes());
    h.update(b"\n");
    for f in sorted {
        h.update(f.path.as_bytes());
        h.update(format!("\0{:o}\0{}\n", f.mode, f.sha256).as_bytes());
    }
    hex(&h.finalize())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn is_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        && !s.starts_with('-')
}

pub(crate) fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// A relative `/`-separated path with no `.`, `..` or empty parts, and only
/// characters the Kindle's FAT-backed storage accepts.
pub fn is_safe_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 255
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.ends_with('.')
                && !part.ends_with(' ')
                && part.chars().all(|c| !c.is_control() && !matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tear_pbt::prelude::*;

    fn file(path: &str, content: &[u8], mode: u32) -> FileEntry {
        FileEntry { path: path.into(), size: content.len() as u64, sha256: sha256_hex(content), mode }
    }

    fn component(id: &str, install: &str, files: Vec<FileEntry>) -> Component {
        Component {
            id: id.into(),
            hash: component_hash(install, &files),
            required: true,
            min_app: None,
            install: install.into(),
            name: String::new(),
            description: String::new(),
            archive: Archive { url: format!("{id}-0.3.0.tar.gz"), size: 1, sha256: sha256_hex(id.as_bytes()) },
            files,
        }
    }

    fn manifest() -> Manifest {
        Manifest {
            format: FORMAT,
            version: "0.3.0".parse().unwrap(),
            released: "2026-12-01".into(),
            notes: "Faster page turns.".into(),
            details: "## Reading\n- Faster page turns.".into(),
            components: vec![
                component("app", "verso", vec![file("verso", b"binary", MODE_EXEC)]),
                component("launcher", "verso", vec![file("verso.sh", b"#!/bin/sh", MODE_EXEC)]),
                component(
                    "fonts",
                    "verso/fonts",
                    vec![file("A.ttf", b"a", MODE_FILE), file("LICENSE.txt", b"ofl", MODE_FILE)],
                ),
            ],
        }
    }

    #[test]
    fn hash_is_stable_and_order_independent() {
        let a = vec![file("a", b"1", MODE_FILE), file("b/c", b"2", MODE_EXEC)];
        let b = vec![a[1].clone(), a[0].clone()];
        assert_eq!(component_hash("x", &a), component_hash("x", &b));
        assert_eq!(component_hash("x", &a), component_hash("x", &a.clone()));
    }

    #[test]
    fn hash_changes_with_any_change() {
        let base = vec![file("a", b"1", MODE_FILE), file("b", b"2", MODE_FILE)];
        let h = component_hash("x", &base);
        let mut content = base.clone();
        content[1] = file("b", b"3", MODE_FILE);
        let mut mode = base.clone();
        mode[0].mode = MODE_EXEC;
        let mut renamed = base.clone();
        renamed[0].path = "c".into();
        let added = [base.clone(), vec![file("d", b"", MODE_FILE)]].concat();
        let removed = base[..1].to_vec();
        for (what, files) in
            [("content", content), ("mode", mode), ("rename", renamed), ("add", added), ("remove", removed)]
        {
            assert_ne!(component_hash("x", &files), h, "{what}");
        }
        assert_ne!(component_hash("y", &base), h, "install folder");
        // Paths and hashes can't run into each other.
        let joined = vec![file("a\u{1}", b"", MODE_FILE)];
        assert_ne!(component_hash("x", &joined), component_hash("x", &[file("a", b"", MODE_FILE)]));
    }

    #[test]
    fn round_trip() {
        let m = manifest();
        let json = serde_json::to_vec_pretty(&m).unwrap();
        assert_eq!(Manifest::parse(&json).unwrap(), m);
        let installed = Installed::from_manifest(&m, &["app", "fonts"], true);
        let json = serde_json::to_vec(&installed).unwrap();
        let back = Installed::parse(&json).unwrap();
        assert_eq!(back, installed);
        assert!(back.dev);
        assert_eq!(back.component("fonts").unwrap().files, ["A.ttf", "LICENSE.txt"]);
        assert!(back.component("launcher").is_none());
    }

    #[test]
    fn ignores_unknown_fields() {
        let mut json: serde_json::Value = serde_json::to_value(manifest()).unwrap();
        json["future"] = "x".into();
        json["components"][0]["future"] = 1.into();
        Manifest::parse(&serde_json::to_vec(&json).unwrap()).unwrap();
    }

    #[test]
    fn rejects_bad_manifests() {
        type Change = Box<dyn Fn(&mut Manifest)>;
        let cases: Vec<(&str, Change)> = vec![
            ("format", Box::new(|m| m.format = 2)),
            ("date", Box::new(|m| m.released = "1 Dec 2026".into())),
            ("notes", Box::new(|m| m.notes = "x".repeat(MAX_NOTES + 1))),
            ("details", Box::new(|m| m.details = "x".repeat(MAX_DETAILS + 1))),
            ("empty", Box::new(|m| m.components.clear())),
            ("id", Box::new(|m| m.components[0].id = "App".into())),
            ("duplicate id", Box::new(|m| m.components[1].id = "app".into())),
            ("hash", Box::new(|m| m.components[0].hash = sha256_hex(b"other"))),
            ("file hash", Box::new(|m| m.components[0].files[0].sha256 = "abc".into())),
            ("mode", Box::new(|m| m.components[0].files[0].mode = 0o4755)),
            ("archive url", Box::new(|m| m.components[0].archive.url = "a b".into())),
            ("unsorted", Box::new(|m| m.components[2].files.reverse())),
            ("no files", Box::new(|m| m.components[2].files.clear())),
        ];
        for (what, change) in cases {
            let mut m = manifest();
            change(&mut m);
            assert!(m.validate().is_err(), "{what}");
        }
    }

    #[test]
    fn rejects_case_only_collisions() {
        let mut m = manifest();
        let files =
            vec![file("OFL.txt", b"a", MODE_FILE), file("a.txt", b"b", MODE_FILE), file("ofl.txt", b"c", MODE_FILE)];
        m.components[2] = component("fonts", "verso/fonts", files);
        assert!(m.validate().is_err());
    }

    #[test]
    fn rejects_unsafe_paths() {
        for path in ["/etc/passwd", "../x", "a/../b", "a//b", "./a", "a/", "", "a\\b", "c:x", "a\0b", "x.", "x "] {
            assert!(!is_safe_path(path), "{path:?}");
            let mut m = manifest();
            let c = &mut m.components[0];
            c.files[0].path = path.into();
            c.hash = component_hash(&c.install, &c.files);
            assert!(m.validate().is_err(), "file {path:?}");
            let mut m = manifest();
            let c = &mut m.components[0];
            c.install = path.into();
            c.hash = component_hash(&c.install, &c.files);
            assert!(m.validate().is_err(), "install {path:?}");
        }
        assert!(is_safe_path("verso/data/cre/hyph/Russian_EnUS.pattern"));
        assert!(is_safe_path("Ру сский.txt"));
    }

    #[test]
    fn rejects_overlapping_components() {
        // Two components owning one file.
        let mut m = manifest();
        m.components[1] = component("launcher", "verso", vec![file("verso", b"x", MODE_FILE)]);
        assert!(m.validate().is_err());
        // A file where another component needs a folder.
        let mut m = manifest();
        m.components[1] = component("launcher", "verso/verso", vec![file("x", b"x", MODE_FILE)]);
        assert!(m.validate().is_err());
        // The same, with a path sorting between them ("verso/verso.sh").
        let mut m = manifest();
        m.components[2] = component("fonts", "verso/verso", vec![file("x", b"x", MODE_FILE)]);
        assert!(m.validate().is_err());
        // Sharing a folder is fine.
        let mut m = manifest();
        m.components[1] = component("launcher", "verso", vec![file("versos", b"x", MODE_FILE)]);
        m.validate().unwrap();
    }

    // --- Tear PBT: global case-insensitive path ownership ---
    //
    // `validate` folds case only within one component (the `folded` set at
    // the top of the file loop) and the global owned-set / ancestor walk are
    // case-sensitive. On FAT storage, letter case is ignored, so ownership
    // must be decided case-insensitively across the whole manifest: two
    // components must never claim paths that differ only by case, and a file
    // must never sit where a case-variant folder of another file is needed.

    /// The full installed paths a manifest claims, as `install/path`.
    fn owned_paths(m: &Manifest) -> Vec<String> {
        m.components.iter().flat_map(|c| c.files.iter().map(move |f| format!("{}/{}", c.install, f.path))).collect()
    }

    /// True when two distinct owned paths case-fold to the same string.
    fn has_case_collision(paths: &[String]) -> bool {
        let mut seen = HashSet::new();
        for p in paths {
            if !seen.insert(p.to_lowercase()) {
                // Exact duplicates also land here; both must be rejected.
                return true;
            }
        }
        false
    }

    /// True when one owned path is a proper, case-folded ancestor of another:
    /// e.g. owned "x/A" and owned "x/a/b" collide on FAT.
    fn has_case_ancestor(paths: &[String]) -> bool {
        let folded: HashSet<String> = paths.iter().map(|p| p.to_lowercase()).collect();
        for p in paths {
            let lower = p.to_lowercase();
            let mut folder = lower.as_str();
            while let Some((parent, _)) = folder.rsplit_once('/') {
                if folded.contains(parent) {
                    return true;
                }
                folder = parent;
            }
        }
        false
    }

    fn manifest_case_gen() -> Gen<Manifest> {
        // Tiny pool so case collisions and case-variant ancestors are common.
        let path = r#gen::constant_from(["a", "A", "a/b", "A/b", "b", "B"]);
        let one_component = |id: &'static str| {
            let install = r#gen::constant_from(["verso", "Verso", "verso/fonts", "VERSO"]);
            r#gen::tuple((install, r#gen::vec(path.clone(), 1..=2))).map(move |(install, paths)| {
                let mut files: Vec<FileEntry> =
                    paths.iter().map(|p| file(p, format!("{id}:{p}").as_bytes(), MODE_FILE)).collect();
                files.sort_by(|a, b| a.path.cmp(&b.path));
                files.dedup_by(|a, b| a.path == b.path);
                component(id, install, files)
            })
        };
        r#gen::tuple((one_component("app"), one_component("fonts"))).map(|(c1, c2)| Manifest {
            format: FORMAT,
            version: "0.3.0".parse().unwrap(),
            released: "2026-12-01".into(),
            notes: "Faster page turns.".into(),
            details: String::new(),
            components: vec![c1, c2],
        })
    }

    // On FAT, owned paths that differ only by case are one file, across
    // components too, and a case-variant ancestor is both file and folder.
    #[tear_pbt::test]
    fn validate_rejects_global_case_collisions() {
        property(manifest_case_gen(), |cx, m| {
            let paths = owned_paths(&m);
            let collide = has_case_collision(&paths);
            let ancestor = has_case_ancestor(&paths);
            if collide {
                cx.collect("case-collision");
            }
            if ancestor {
                cx.collect("case-ancestor");
            }
            if collide || ancestor {
                // On FAT every owned path differing only by case is the same
                // file, and a case-fold ancestor is both file and folder.
                prop_assert!(m.validate().is_err(), "case collision/ancestor must be rejected: {paths:?}");
            }
        })
        // The minimal case the property first found: a case-variant ancestor.
        .example(Manifest {
            format: FORMAT,
            version: "0.3.0".parse().unwrap(),
            released: "2026-12-01".into(),
            notes: String::new(),
            details: String::new(),
            components: vec![
                component("app", "verso", vec![file("a", b"a", MODE_FILE)]),
                component("fonts", "verso", vec![file("A/b", b"b", MODE_FILE)]),
            ],
        })
        .check();
    }

    // --- Tear PBT: is_safe_path against its stated rule ---

    /// The rule from `is_safe_path`'s doc comment, restated in the test.
    fn safe_path_oracle(path: &str) -> bool {
        !path.is_empty()
            && path.len() <= 255
            && path.split('/').all(|part| {
                !part.is_empty()
                    && part != "."
                    && part != ".."
                    && !part.ends_with('.')
                    && !part.ends_with(' ')
                    && part
                        .chars()
                        .all(|c| !c.is_control() && !matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            })
    }

    /// A single safe path segment: letters/digits/dash/underscore/non-ASCII
    /// word characters. No `.`/` ` in the alphabet, so the filter is a guard
    /// rail, not the interesting part.
    fn safe_segment_gen() -> Gen<String> {
        r#gen::string_of(r#gen::constant_from(['a', 'b', 'A', 'B', '0', '1', '-', '_', 'é']), 1..=5)
            .filter(|s| !s.is_empty() && s != "." && s != ".." && !s.ends_with('.') && !s.ends_with(' '))
    }

    /// Joins 1-4 safe segments with `/`: always safe (short, so ≤255 bytes).
    fn safe_path_gen() -> Gen<String> {
        r#gen::vec(safe_segment_gen(), 1..=4).map(|segs| segs.join("/"))
    }

    /// A safe path plus one mutation kind (0..=9); kinds 0-8 each break the
    /// rule on purpose, kind 9 (255-byte path) stays safe.
    fn mutated_path_gen() -> Gen<(String, u8)> {
        let kind = r#gen::u8_range(0..=9u8);
        r#gen::tuple((safe_path_gen(), kind)).map(|(path, kind)| {
            let mutated = match kind {
                0 => format!("{path}."),      // segment ends '.'
                1 => format!("{path} "),      // segment ends ' '
                2 => format!("{path}//x"),    // empty segment
                3 => format!("{path}\\b"),    // backslash
                4 => format!("{path}/../b"),  // '..' segment
                5 => format!("{path}/."),     // '.' segment
                6 => format!("a\u{1}{path}"), // control char
                7 => format!("{path}:"),      // forbidden ':'
                8 => "/".to_string(),         // leading empty segment
                _ => "a".repeat(255),         // exactly 255 bytes: safe
            };
            (mutated, kind)
        })
    }

    // The validator matches its stated rule on safe paths, on paths with one
    // deliberate violation each, and is unchanged by flipping letter case.
    #[tear_pbt::test]
    fn safe_path_matches_its_rule() {
        let generator = r#gen::one_of([safe_path_gen(), mutated_path_gen().map(|(p, _)| p)]);
        property(generator, |cx, path| {
            prop_assert_eq!(is_safe_path(&path), safe_path_oracle(&path), "path {path:?}");
            if is_safe_path(&path) {
                cx.collect("safe");
            } else {
                cx.collect("unsafe");
            }
            // Letter case is irrelevant to FAT safety: flipping case of every
            // letter must not change the verdict.
            let flipped: String = path
                .chars()
                .map(|c| {
                    if c.is_ascii_lowercase() {
                        c.to_ascii_uppercase()
                    } else if c.is_ascii_uppercase() {
                        c.to_ascii_lowercase()
                    } else {
                        c
                    }
                })
                .collect();
            prop_assert_eq!(is_safe_path(&flipped), is_safe_path(&path), "case-flip of {path:?}");
        })
        .check();
    }

    // The length bound is exactly 255 bytes, and each listed mutation kind
    // alone (trailing '.', trailing space, empty segment, backslash, '..',
    // '.', control char, ':', long path) is rejected.
    #[tear_pbt::test]
    fn safe_path_length_boundary_and_mutations() {
        let long = r#gen::string_of(r#gen::constant('a'), 250..=258usize);
        let cases = r#gen::tuple((long, mutated_path_gen()));
        property(cases, |cx, (long, (mutated, kind))| {
            prop_assert_eq!(is_safe_path(&long), long.len() <= 255, "{} bytes", long.len());
            if kind <= 8 {
                cx.collect("mutation-rejected");
                prop_assert!(!is_safe_path(&mutated), "mutation kind {kind} of {mutated:?} must be unsafe");
            } else {
                cx.collect("boundary-255");
                prop_assert!(is_safe_path(&mutated), "255-byte path must be safe");
            }
            prop_assert!(!is_safe_path(".."));
            prop_assert!(!is_safe_path("."));
            prop_assert!(!is_safe_path("a/../b"));
            prop_assert!(!is_safe_path("a\\b"));
        })
        .check();
    }

    // --- Tear PBT: component_hash sensitivity and sha256_hex ---

    fn file_entry_gen() -> Gen<FileEntry> {
        let path = r#gen::constant_from(["a", "b", "c", "x/y", "verso", "verso.sh", "A.ttf"]);
        let content = r#gen::vec(r#gen::u8_range(0..=255u8), 0..=3usize);
        let mode = r#gen::constant_from([MODE_FILE, MODE_EXEC]);
        r#gen::tuple((path, content, mode)).map(|(path, content, mode)| FileEntry {
            path: path.to_string(),
            size: content.len() as u64,
            sha256: sha256_hex(&content),
            mode,
        })
    }

    /// A small file list with distinct paths, plus a permutation of it.
    fn file_list_gen() -> Gen<(String, Vec<FileEntry>, Vec<FileEntry>)> {
        let files = r#gen::unique_vec_by(file_entry_gen(), 1..=4usize, |f| f.path.clone());
        let install = r#gen::constant_from(["verso", "verso/fonts", "x"]);
        let flip = r#gen::u8_range(0..=1u8);
        r#gen::tuple((install, files, flip)).map(|(install, mut files, flip)| {
            let mut permuted = files.clone();
            if flip == 0 && permuted.len() > 1 {
                permuted.reverse();
            } else if permuted.len() > 1 {
                permuted.rotate_left(1);
            }
            // Keep the original list too (the closure owns `files`).
            (install.to_string(), std::mem::take(&mut files), permuted)
        })
    }

    // component_hash ignores file order and the entry `size` field (by
    // design: a rebuild with the same content hashes the same), and changes
    // under a path rename, a mode flip, a sha256 digit flip, or an install
    // folder change.
    #[tear_pbt::test]
    fn component_hash_is_order_independent_but_sensitive() {
        property(file_list_gen(), |cx, (install, files, permuted)| {
            cx.collect("permuted");
            let base = component_hash(&install, &files);
            prop_assert_eq!(component_hash(&install, &permuted), base, "permutation must not change the hash");
            prop_assert_eq!(component_hash(&install, &files), base, "hash is deterministic");

            // size alone never changes the hash (deliberate).
            let mut resized = files.clone();
            for f in &mut resized {
                f.size = f.size.wrapping_add(7);
            }
            prop_assert_eq!(component_hash(&install, &resized), base, "size must not change the hash");

            // Install folder.
            prop_assert_ne!(component_hash("other-folder", &files), base, "install folder");

            let i = files.len() / 2;
            // Path rename.
            let mut renamed = files.clone();
            renamed[i].path = format!("{}!", renamed[i].path);
            prop_assert_ne!(component_hash(&install, &renamed), base, "path");
            // Mode flip FILE <-> EXEC.
            let mut flipped = files.clone();
            flipped[i].mode = if flipped[i].mode == MODE_FILE { MODE_EXEC } else { MODE_FILE };
            prop_assert_ne!(component_hash(&install, &flipped), base, "mode");
            // One hex digit of the file sha256.
            let mut digit = files.clone();
            let first = digit[i].sha256.as_bytes()[0];
            let replacement = if first == b'0' { b'1' } else { b'0' };
            digit[i].sha256.replace_range(..1, &(replacement as char).to_string());
            prop_assert_ne!(component_hash(&install, &digit), base, "file sha256 digit");
        })
        .check();
    }

    // sha256_hex: 64 lowercase hex chars, deterministic, and the known
    // empty-input digest. Changing one input byte changes the digest.
    #[tear_pbt::test]
    fn sha256_hex_shape_and_sensitivity() {
        let data = r#gen::tuple((r#gen::vec(r#gen::u8_range(0..=255u8), 0..=8usize), r#gen::u8_range(0..=255u8)));
        property(data, |cx, (bytes, extra)| {
            let _ = cx;
            let hex = sha256_hex(&bytes);
            prop_assert_eq!(hex.len(), 64);
            prop_assert!(hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "lowercase hex: {hex}");
            prop_assert_eq!(sha256_hex(&bytes), hex, "deterministic");
            let mut changed = bytes.clone();
            changed.push(extra);
            prop_assert_ne!(sha256_hex(&changed), hex, "appending a byte changes the digest");
            prop_assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        })
        .runs(200)
        .check();
    }
}
