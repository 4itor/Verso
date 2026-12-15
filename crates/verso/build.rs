use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let git_dir = Path::new("../../.git");
    let head = git_dir.join("HEAD");
    if head.exists() {
        println!("cargo:rerun-if-changed={}", head.display());
        if let Ok(contents) = std::fs::read_to_string(&head)
            && let Some(reference) = contents.trim().strip_prefix("ref: ")
        {
            let ref_path = git_dir.join(reference);
            if ref_path.exists() {
                println!("cargo:rerun-if-changed={}", ref_path.display());
            }
            let packed = git_dir.join("packed-refs");
            if packed.exists() {
                println!("cargo:rerun-if-changed={}", packed.display());
            }
        }
    }

    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());

    println!("cargo:rustc-env=VERSO_GIT_COMMIT={commit}");

    embed_release_notes();
    embed_locales();
}

/// `locales/<code>.ftl` as `(code, name, source)` triples in `$OUT_DIR/locales.rs`,
/// English first and remaining locales in code order. Adding a new `.ftl` file
/// registers that locale automatically with no Rust changes. Each file is
/// checked here (`check_locale`), because `i18n::registry` panics on what
/// would otherwise only show up on the device at startup.
fn embed_locales() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let locales: Vec<(String, PathBuf)> = std::fs::read_dir(&dir)
        .expect("reading crates/verso/locales")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter_map(|p| Some((p.file_name()?.to_str()?.strip_suffix(".ftl")?.to_owned(), p.clone())))
        // macOS copies leave `._en.ftl` resource forks beside the real files.
        .filter(|(code, _)| !code.starts_with("._"))
        .collect();
    assert!(locales.iter().any(|(code, _)| code == "en"), "crates/verso/locales/en.ftl is missing");
    let mut locales: Vec<(String, PathBuf, String)> = locales
        .into_iter()
        .map(|(code, path)| {
            let name = check_locale(&code, &path);
            (code, path, name)
        })
        .collect();
    locales.sort_by(|(a, ..), (b, ..)| (a != "en", a.as_str()).cmp(&(b != "en", b.as_str())));
    let mut out = String::from("&[\n");
    for (code, path, name) in locales {
        let path = path.canonicalize().expect("a locale file");
        println!("cargo:rerun-if-changed={}", path.display());
        out.push_str(&format!("    ({code:?}, {name:?}, include_str!({:?})),\n", path.display().to_string()));
    }
    out.push_str("]\n");
    let target = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("locales.rs");
    std::fs::write(target, out).expect("writing locales.rs");
}

/// Fails the build on what `i18n::registry` would panic on: a file name that
/// isn't a language tag (`pt-BR.ftl`, not `pt_BR.ftl`), Fluent syntax errors,
/// and a message or term defined twice. Returns the `locale-name` text, which
/// must be plain text (no placeables) so `i18n` can list languages without
/// parsing them.
fn check_locale(code: &str, path: &Path) -> String {
    use fluent_syntax::ast::Entry;
    let file = path.display();
    // The tag must already be in canonical form: settings and `i18n::locale`
    // match on the file name, and `unic_langid` also accepts `pt_BR`.
    match code.parse::<unic_langid::LanguageIdentifier>() {
        Ok(tag) if tag == code => {}
        Ok(tag) => panic!("{file}: write the language tag as {tag}.ftl"),
        Err(e) => panic!("{file}: {code:?} isn't a language tag ({e}); name the file like pt-BR.ftl"),
    }
    let src = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{file}: {e}"));
    let line = |offset: usize| src[..offset].matches('\n').count() + 1;
    let resource = match fluent_syntax::parser::parse(src.as_str()) {
        Ok(resource) => resource,
        Err((_, errors)) => {
            let errors: Vec<String> =
                errors.iter().map(|e| format!("line {}: {}", line(e.pos.start), e.kind)).collect();
            panic!("{file} has Fluent syntax errors:\n  {}", errors.join("\n  "));
        }
    };
    let mut name = None;
    let mut seen = std::collections::HashSet::new();
    for entry in &resource.body {
        if let Entry::Message(m) = entry
            && m.id.name == "locale-name"
        {
            let Some(pattern) = &m.value else { panic!("{file}: locale-name has no value") };
            let mut text = String::new();
            for el in &pattern.elements {
                match el {
                    fluent_syntax::ast::PatternElement::TextElement { value } => text.push_str(value),
                    _ => panic!("{file}: locale-name must be plain text, without {{ placeables }}"),
                }
            }
            name = Some(text);
        }
        let id = match entry {
            Entry::Message(m) => m.id.name.to_owned(),
            Entry::Term(t) => format!("-{}", t.id.name),
            _ => continue,
        };
        assert!(seen.insert(id.clone()), "{file}: {id} is defined twice");
    }
    name.unwrap_or_else(|| panic!("{file}: locale-name is missing"))
}

/// `dist/release-notes/<version>.txt` as `(version, text)` pairs in
/// `$OUT_DIR/release_notes.rs`, for "What's new" (`update/whats_new.rs`).
fn embed_release_notes() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../dist/release-notes");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut notes: Vec<(String, PathBuf)> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter_map(|p| Some((p.file_name()?.to_str()?.strip_suffix(".txt")?.to_owned(), p.clone())))
                .collect()
        })
        .unwrap_or_default();
    notes.sort();
    let mut out = String::from("&[\n");
    for (version, path) in notes {
        let path = path.canonicalize().expect("a release notes file");
        out.push_str(&format!("    ({version:?}, include_str!({:?})),\n", path.display().to_string()));
    }
    out.push_str("]\n");
    let target = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("release_notes.rs");
    std::fs::write(target, out).expect("writing release_notes.rs");
}
