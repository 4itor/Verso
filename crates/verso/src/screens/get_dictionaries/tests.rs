//! The page's rules for search, order, row state and the
//! large-download warning.
use std::sync::Arc;

use verso_update::{CATALOG_FORMAT, Catalog, Languages, Pack};

use super::*;
use crate::dictionary::downloads::{Installed, Job, Status, Step};

pub(crate) fn pack(id: &str, from: &str, to: &str, download: u64) -> Pack {
    Pack {
        id: id.into(),
        version: "v1".into(),
        name: format!("{id} pack"),
        description: "Words with senses and examples.".into(),
        kind: if id.contains("thesaurus") { "thesaurus" } else { "dictionary" }.into(),
        languages: Languages { from: from.into(), to: to.into() },
        variant: "full".into(),
        download,
        unpacked: download * 3,
        sha256: "0".repeat(64),
        archive: format!("{id}-0000000000000000.tar.gz"),
        index_format: 2,
        licence: "CC BY-SA 4.0".into(),
        attribution: "From the English Wiktionary, by its contributors, extracted with Wiktextract (kaikki.org)."
            .into(),
        source_url: "https://en.wiktionary.org/".into(),
        min_app: "0.1.0".parse().unwrap(),
    }
}

fn ids(packs: &[Pack], items: &[Item]) -> Vec<String> {
    let l10n = L10n::default();
    items
        .iter()
        .map(|item| match item {
            Item::Heading(h) => format!("# {}", l10n.t(h)),
            Item::Pack(i) => packs[*i].id.clone(),
        })
        .collect()
}

fn catalog() -> Vec<Pack> {
    vec![
        pack("en-thesaurus", "en", "en", 10_000_000),
        pack("en-wiktionary", "en", "en", 150_000_000),
        pack("de-en", "de", "en", 20_000_000),
        pack("de", "de", "de", 30_000_000),
        pack("fr-en", "fr", "en", 15_000_000),
        pack("ru-en", "ru", "en", 12_000_000),
    ]
}

/// English and native language names find a language's packs, with or
/// without accents and in any case; a pair code only that pair; every
/// word typed must match.
#[test]
fn search_matches_english_and_native_names_and_pair_codes() {
    let packs = catalog();
    let found = |query| ids(&packs, &arrange(&packs, &[], query, L10n::english()));
    assert_eq!(found("German"), ["de", "de-en"]);
    assert_eq!(found("deutsch"), ["de", "de-en"]);
    assert_eq!(found("FRANCAIS"), ["fr-en"]);
    assert_eq!(found("français"), ["fr-en"]);
    assert_eq!(found("русский"), ["ru-en"]);
    assert_eq!(found("de-en"), ["de-en"]);
    assert_eq!(found("german english"), ["de-en"]);
    assert_eq!(found("thesaurus"), ["en-thesaurus"]);
    assert!(found("klingon").is_empty());
    assert_eq!(found("  ").len(), packs.len());
}

#[test]
fn language_counts_prefer_saved_detection_then_tags_and_break_ties_by_code() -> anyhow::Result<()> {
    use crate::library::language::{DETECTOR_VERSION, DetectedLanguage};
    use crate::library::{LibraryIndex, selection_tests::book};
    use crate::store::BookState;

    let dir = tempfile::tempdir()?;
    let store = Store::at(dir.path().to_owned());
    let mut books: Vec<_> = (0..5).map(book).collect();
    for (b, tag) in books.iter_mut().zip(["en", "ru", "fr", "de", "it"]) {
        b.metadata.language = tag.into();
    }
    books[4].available = false;
    store.save_library(&LibraryIndex { books, ..Default::default() })?;
    let detected = DetectedLanguage { code: "ru".into(), reliable: true, version: DETECTOR_VERSION };
    store.save_book("0", &BookState { language: Some(detected), ..Default::default() })?;
    assert_eq!(book_languages(&store), ["ru", "de", "fr"]);
    Ok(())
}

/// Packs for the books' languages come first, most books first, under a
/// heading; the others follow A–Z by language, a language's own
/// dictionaries before its translations. No books, no headings.
#[test]
fn book_languages_come_first() {
    let packs = catalog();
    let order = |books: &[&str], query| {
        let books: Vec<String> = books.iter().map(|s| s.to_string()).collect();
        ids(&packs, &arrange(&packs, &books, query, L10n::english()))
    };
    assert_eq!(order(&[], ""), ["en-thesaurus", "en-wiktionary", "fr-en", "de", "de-en", "ru-en"]);
    assert_eq!(
        order(&["ru", "de", "ja"], ""),
        [
            "# In your books’ languages",
            "ru-en",
            "de",
            "de-en",
            "# Other languages",
            "en-thesaurus",
            "en-wiktionary",
            "fr-en"
        ]
    );
    assert_eq!(
        order(&["ru", "de"], "english"),
        ["# In your books’ languages", "ru-en", "de-en", "# Other languages", "en-thesaurus", "en-wiktionary", "fr-en"]
    );
    assert_eq!(order(&["ja"], "german"), ["de", "de-en"]);
}

/// The sheet warns from 100 MB on, with both sizes.
#[test]
fn the_large_warning_starts_at_100_mb() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let message = |download| {
        PackSheet::new(&t, screen, pack("en", "en", "en", download), RowState::Available, None, false, L10n::default())
            .message
    };
    assert!(!is_large(&pack("en", "en", "en", LARGE - 1)) && is_large(&pack("en", "en", "en", LARGE)));
    assert!(!message(LARGE - 1).contains("large download"));
    assert!(message(LARGE).contains("A large download: 100.0 MB, and 300.0 MB once installed"));
}

/// A row's state comes from the catalog, `installed.json` and the
/// queue: a different catalog version is an update, an installed pack the
/// catalog dropped stays listed (to remove it), and a running job shows
/// its step.
#[test]
fn row_state_follows_the_catalog_and_installed_packs() {
    let mut catalog = catalog();
    catalog[2].version = "v2".into();
    let installed = vec![pack("de-en", "de", "en", 1), pack("fr-en", "fr", "en", 1), pack("la-en", "la", "en", 1)];
    let status = Status {
        catalog: Some(Arc::new(Catalog { format: CATALOG_FORMAT, generated: "2026-12-02".into(), packs: catalog })),
        installed: Installed { packs: installed, ..Installed::default() },
        working: Some(("ru-en".into(), Step::Downloading { done: 40, total: 100 })),
        queued: vec![Job::Install("de".into())],
        ..Status::default()
    };
    let packs = packs(&status);
    let state = |id: &str| {
        let offered = status.catalog.as_ref().unwrap().pack(id);
        let state = row_state(id, offered, &status);
        (state.clone(), state_label(&state, L10n::default()))
    };
    assert_eq!(state("en-wiktionary"), (RowState::Available, None));
    assert_eq!(state("de-en"), (RowState::Update, Some("Update".into())));
    assert_eq!(state("fr-en"), (RowState::Installed, Some("Installed".into())));
    assert_eq!(state("de"), (RowState::Waiting, Some("Waiting".into())));
    let downloading = RowState::Working(Step::Downloading { done: 40, total: 100 });
    assert_eq!(state("ru-en"), (downloading, Some("Downloading 40%".into())));
    assert!(packs.iter().any(|p| p.id == "la-en"), "installed, no longer offered");
    assert_eq!(state("la-en").0, RowState::Installed);
}
