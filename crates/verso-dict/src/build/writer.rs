//! Writes a [`Dictionary`] as StarDict: `.ifo`, `.idx`, dictzip
//! `.dict.dz` and `.syn`, sorted the way StarDict readers binary-search
//! (ASCII case-insensitive, then bytewise), plus the prebuilt index.
use super::Dictionary;
use crate::{Info, build_prebuilt, sibling};
use anyhow::{Context, Result, ensure};
use flate2::{Compress, Compression, Crc, FlushCompress, Status};
use std::{cmp::Ordering, collections::HashMap, fs, path::Path};

/// dictzip's own chunk length: a lookup inflates at most a few of these.
pub const CHUNK: usize = 58315;

pub struct Metadata<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub website: &'a str,
}
/// What [`write`] produced, by file extension.
pub struct Written {
    /// `ifo`, `idx`, `dict.dz`, then `syn` when there are forms, then the
    /// prebuilt index (`vindex`).
    pub extensions: Vec<&'static str>,
    pub words: usize,
    pub synonyms: usize,
}

/// StarDict's order: `g_ascii_strcasecmp`, then `strcmp` for ties.
fn stardict_order(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|byte| byte.to_ascii_lowercase())
        .cmp(b.bytes().map(|byte| byte.to_ascii_lowercase()))
        .then_with(|| a.cmp(b))
}

/// Writes `<base>.ifo` and its companions; `base` is a path without
/// extension. `chunk` is the dictzip chunk length ([`CHUNK`] outside tests).
pub fn write(dict: Dictionary, base: &Path, meta: &Metadata, chunk: usize) -> Result<Written> {
    let Dictionary { mut articles, mut synonyms } = dict;
    articles.sort_by(|a, b| stardict_order(&a.0, &b.0));
    for pair in articles.windows(2) {
        ensure!(pair[0].0 != pair[1].0, "headword {:?} has two articles", pair[0].0);
    }
    ensure!(!articles.is_empty(), "no articles: check the source and the pack's language");
    let mut data = Vec::new();
    let mut idx = Vec::new();
    let mut spans = Vec::with_capacity(articles.len());
    for (_, article) in &articles {
        spans.push((data.len() as u64, article.len()));
        data.extend_from_slice(article.as_bytes());
    }
    // dictzip stops well short of 4 GiB, so 32-bit offsets always do.
    ensure!(data.len() < u32::MAX as usize, "definitions over 4 GiB");
    for ((word, _), (offset, size)) in articles.iter().zip(spans) {
        idx.extend_from_slice(word.as_bytes());
        idx.push(0);
        idx.extend_from_slice(&(offset as u32).to_be_bytes());
        idx.extend_from_slice(&(size as u32).to_be_bytes());
    }
    let ordinal: HashMap<&str, u32> = articles.iter().enumerate().map(|(i, (w, _))| (w.as_str(), i as u32)).collect();
    // Checked before sorting: the comparator indexes `ordinal`.
    for (form, lemma) in &synonyms {
        ensure!(ordinal.contains_key(lemma.as_str()), "form {form:?} points at no article");
    }
    synonyms.sort_by(|a, b| stardict_order(&a.0, &b.0).then_with(|| ordinal[a.1.as_str()].cmp(&ordinal[b.1.as_str()])));
    synonyms.dedup();
    let mut syn = Vec::new();
    for (form, lemma) in &synonyms {
        let target = ordinal[lemma.as_str()];
        syn.extend_from_slice(form.as_bytes());
        syn.push(0);
        syn.extend_from_slice(&target.to_be_bytes());
    }

    let one_line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut ifo = String::from("StarDict's dict ifo file\n");
    ifo += "version=2.4.2\n";
    ifo += &format!("bookname={}\nwordcount={}\n", one_line(meta.name), articles.len());
    if !synonyms.is_empty() {
        ifo += &format!("synwordcount={}\n", synonyms.len());
    }
    ifo += &format!(
        "idxfilesize={}\nsametypesequence=h\ndescription={}\nwebsite={}\n",
        idx.len(),
        one_line(meta.description),
        one_line(meta.website)
    );

    let mut extensions = vec!["ifo", "idx", "dict.dz"];
    fs::write(sibling(base, "ifo"), ifo)?;
    fs::write(sibling(base, "idx"), &idx)?;
    fs::write(sibling(base, "dict.dz"), dictzip(&data, chunk)?)?;
    let syn_path = sibling(base, "syn");
    if synonyms.is_empty() {
        let _ = fs::remove_file(&syn_path);
    } else {
        fs::write(&syn_path, &syn)?;
        extensions.push("syn");
    }
    let ifo_path = sibling(base, "ifo");
    build_prebuilt(&ifo_path, &Info::read(&ifo_path)?, data.len() as u64, &sibling(base, "vindex"))
        .context("building the prebuilt index")?;
    extensions.push("vindex");
    Ok(Written { extensions, words: articles.len(), synonyms: synonyms.len() })
}

/// dictzip: one gzip member whose deflate stream is fully flushed every
/// `chunk` bytes, with the compressed chunk sizes in an `RA` extra field so
/// a reader inflates only the chunks a definition spans.
pub fn dictzip(data: &[u8], chunk: usize) -> Result<Vec<u8>> {
    ensure!((1..=u16::MAX as usize).contains(&chunk), "invalid dictzip chunk length");
    let mut compressor = Compress::new(Compression::best(), false);
    let mut chunks = Vec::new();
    for part in data.chunks(chunk) {
        // Room for incompressible input: stored blocks add 5 bytes per
        // 16 KiB, and the flush marker a few more.
        let mut out = Vec::with_capacity(part.len() + part.len() / 1000 + 64);
        let (before_in, before_out) = (compressor.total_in(), compressor.total_out());
        compressor.compress_vec(part, &mut out, FlushCompress::Full)?;
        ensure!(
            compressor.total_in() - before_in == part.len() as u64
                && (compressor.total_out() - before_out) < out.capacity() as u64,
            "dictzip chunk did not compress in one pass"
        );
        ensure!(out.len() <= u16::MAX as usize, "a compressed dictzip chunk is over 64 KiB");
        chunks.push(out);
    }
    let mut tail = Vec::with_capacity(64);
    loop {
        tail.reserve(64);
        if compressor.compress_vec(&[], &mut tail, FlushCompress::Finish)? == Status::StreamEnd {
            break;
        }
    }
    // The extra field is at most 64 KiB, which bounds the chunk count.
    let field = 6 + chunks.len() * 2;
    ensure!(
        !chunks.is_empty() && field + 4 <= u16::MAX as usize,
        "{} bytes of definitions don't fit one dictzip file",
        data.len()
    );
    // Magic, deflate, FEXTRA, no mtime, maximum compression, Unix.
    let mut out = vec![31, 139, 8, 4, 0, 0, 0, 0, 2, 3];
    out.extend_from_slice(&((field + 4) as u16).to_le_bytes());
    out.extend_from_slice(b"RA");
    out.extend_from_slice(&(field as u16).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(chunk as u16).to_le_bytes());
    out.extend_from_slice(&(chunks.len() as u16).to_le_bytes());
    for c in &chunks {
        out.extend_from_slice(&(c.len() as u16).to_le_bytes());
    }
    for c in &chunks {
        out.extend_from_slice(c);
    }
    out.extend_from_slice(&tail);
    let mut crc = Crc::new();
    crc.update(data);
    out.extend_from_slice(&crc.sum().to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Dictionary;
    use std::collections::{HashMap, HashSet};

    /// Headwords for the writer properties: homographs (same fold, different
    /// spellings), case variants, Ё/Е variants, a stressed form and accented
    /// Latin, so fold collisions and `stardict_order` ties are constant.
    const POOL: &[&str] = &[
        "run",
        "Run",
        "RUN",
        "apple",
        "Apple",
        "APPLE",
        "кот",
        "Кот",
        "КОТ",
        "ёлка",
        "Елка",
        "елка",
        "ЁЛКА",
        "ещё",
        "еще",
        "молоко",
        "моло\u{301}ко",
        "молоко\u{301}",
        "café",
        "cafe\u{301}",
        "cafÉ",
    ];
    const DEFS: &[&str] = &["one", "two defs", "третье", "four", "x"];

    fn pool_word() -> tear_pbt::r#gen::Gen<String> {
        tear_pbt::r#gen::constant_from(POOL.iter().copied()).map(str::to_owned)
    }

    /// Fisher–Yates driven by generated numbers (empty keys leave the order).
    fn shuffled<T: Clone>(values: &[T], rnd: &[usize]) -> Vec<T> {
        let mut values = values.to_vec();
        if values.len() > 1 {
            for i in (1..values.len()).rev() {
                let r = if rnd.is_empty() { i } else { rnd[i % rnd.len()] };
                values.swap(i, r % (i + 1));
            }
        }
        values
    }

    /// `word` uppercased (folds back to itself) and with е/ё swapped: queries
    /// that must find the same entries as `word`, modulo exact-spelling-first.
    fn upper(word: &str) -> String {
        word.chars().flat_map(char::to_uppercase).collect()
    }
    fn swap_e(word: &str) -> String {
        word.chars()
            .map(|c| match c {
                'е' => 'ё',
                'ё' => 'е',
                'Е' => 'Ё',
                'Ё' => 'Е',
                c => c,
            })
            .collect()
    }

    /// `stardict_order`: antisymmetric, transitive, and Equal exactly for
    /// identical strings (the ASCII-case-insensitive pass must not collapse
    /// "Apple" and "apple"; the bytewise pass decides).
    #[tear_pbt::test]
    fn stardict_order_is_total_and_antisymmetric() {
        use tear_pbt::prelude::*;

        let ch = r#gen::constant_from([
            'a', 'A', 'b', 'B', 'k', 'K', 'z', 'Z', '0', '9', ' ', '-', '_', 'а', 'А', 'б', 'Б', 'е', 'Е', 'ё', 'Ё',
            'é', 'É', 'ß', '\u{1}', '\u{7f}', '~',
        ]);
        let word = r#gen::vec(ch, 0..=6usize).map(|cs| cs.into_iter().collect::<String>());
        let case = r#gen::tuple((word.clone(), word.clone(), word, r#gen::bool()));

        property(case, |cx, (a, b, c, share)| {
            let (a, b, c) = if share { (a.clone(), a.clone(), c) } else { (a, b, c) };
            if share {
                cx.collect("a == b");
            }
            let ab = stardict_order(&a, &b);
            prop_assert_eq!(ab, stardict_order(&b, &a).reverse(), "antisymmetry a/b");
            prop_assert_eq!(ab == Ordering::Equal, a == b, "Equal iff identical: {a:?} vs {b:?}");
            let bc = stardict_order(&b, &c);
            prop_assert_eq!(bc, stardict_order(&c, &b).reverse(), "antisymmetry b/c");
            let ac = stardict_order(&a, &c);
            prop_assert_eq!(ac, stardict_order(&c, &a).reverse(), "antisymmetry a/c");
            prop_assert!(
                ab == Ordering::Greater || bc == Ordering::Greater || ac != Ordering::Greater,
                "transitivity broken: {a:?} {b:?} {c:?}"
            );
        })
        .check();
    }

    #[test]
    fn stardict_order_matches_the_allocating_comparator() {
        // The old comparator, kept here as reference: lowercased copies,
        // then bytewise.
        fn old(a: &str, b: &str) -> Ordering {
            let lower = |s: &str| s.bytes().map(|byte| byte.to_ascii_lowercase()).collect::<Vec<_>>();
            lower(a).cmp(&lower(b)).then_with(|| a.cmp(b))
        }
        let words = [
            "",
            "a",
            "A",
            "apple",
            "Apple",
            "APPLE",
            "apples",
            "Banana",
            "banana",
            "cafÉ",
            "café",
            "cafe\u{301}",
            "z",
            "Zebra",
            "ß",
            "ss",
            "кот",
            "Кот",
            "ёлка",
            "Елка",
            "_under",
            "0zero",
        ];
        for a in words {
            for b in words {
                assert_eq!(stardict_order(a, b), old(a, b), "{a:?} vs {b:?}");
            }
        }
    }

    /// The same dictionary in shuffled input order writes byte-identical
    /// files, and the `.idx` headwords are strictly sorted by
    /// `stardict_order` — the order StarDict readers binary-search.
    #[tear_pbt::test(runs = 60)]
    fn writer_output_is_byte_identical_under_shuffled_input() {
        use tear_pbt::prelude::*;

        let cand = r#gen::vec(r#gen::tuple((pool_word(), r#gen::constant_from(DEFS))), 3..=12usize);
        let syn_cand = r#gen::vec(r#gen::tuple((pool_word(), r#gen::usize_range(0..=19usize))), 0..=6usize);
        let rnd = r#gen::vec(r#gen::usize_range(0..=999usize), 0..=12usize);
        let case = r#gen::tuple((cand, syn_cand, rnd));

        fn files(base: &Path) -> Vec<(String, Vec<u8>)> {
            let mut out: Vec<_> = std::fs::read_dir(base.parent().unwrap())
                .unwrap()
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file())
                .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap()))
                .collect();
            out.sort();
            out
        }

        property(case, |_cx, (cand, syn_cand, rnd)| {
            // Distinct headwords (the writer rejects repeats), first wins.
            let mut articles: Vec<(String, String)> = Vec::new();
            for (w, d) in cand {
                if !articles.iter().any(|(x, _)| *x == w) {
                    articles.push((w, (*d).to_owned()));
                }
            }
            let mut synonyms: Vec<(String, String)> = Vec::new();
            for (form, i) in syn_cand {
                let pair = (form, articles[i % articles.len()].0.clone());
                if !synonyms.contains(&pair) {
                    synonyms.push(pair);
                }
            }

            let dir_a = tempfile::tempdir().unwrap();
            let dir_b = tempfile::tempdir().unwrap();
            let meta = || Metadata { name: "T", description: "", website: "" };
            let written_a = write(
                Dictionary { articles: articles.clone(), synonyms: synonyms.clone() },
                &dir_a.path().join("dict"),
                &meta(),
                CHUNK,
            )
            .unwrap();
            let written_b = write(
                Dictionary { articles: shuffled(&articles, &rnd), synonyms: shuffled(&synonyms, &rnd) },
                &dir_b.path().join("dict"),
                &meta(),
                CHUNK,
            )
            .unwrap();
            prop_assert_eq!(written_a.words, written_b.words);
            prop_assert_eq!(written_a.synonyms, written_b.synonyms);
            prop_assert_eq!(files(&dir_a.path().join("dict")), files(&dir_b.path().join("dict")), "all files");

            // The `.idx` headwords, in file order, strictly increase.
            let idx = std::fs::read(sibling(&dir_a.path().join("dict"), "idx")).unwrap();
            let mut words: Vec<&str> = Vec::new();
            let mut at = 0;
            while at < idx.len() {
                let end = at + idx[at..].iter().position(|&b| b == 0).unwrap();
                words.push(std::str::from_utf8(&idx[at..end]).unwrap());
                at = end + 1 + 8;
            }
            prop_assert_eq!(words.len(), written_a.words);
            prop_assert!(
                words.windows(2).all(|w| stardict_order(w[0], w[1]) == Ordering::Less),
                "idx not strictly sorted: {words:?}"
            );
        })
        .check();
    }

    // A form pointing at no article is an error, not a panic, even when the
    // sort has to compare it with another synonym of the same form.
    #[tear_pbt::test]
    fn writer_rejects_synonym_pointing_at_no_article() {
        use tear_pbt::prelude::*;

        let letters = r#gen::constant_from(['a', 'b', 'r', 'u', 'n', 'x']);
        let short = r#gen::vec(letters, 1..=3usize).map(|cs| cs.into_iter().collect::<String>());
        let case = r#gen::tuple((short.clone(), short, r#gen::bool()));

        property(case, |_cx, (form, lemma, bad_first)| {
            // The bad lemma gets a trailing `!` so it can never name the
            // one article; both synonyms share `form`, forcing the sort
            // comparator's tie-break onto the missing ordinal.
            let bad = format!("{lemma}!");
            let synonyms = if bad_first {
                vec![(form.clone(), bad), (form, "run".to_owned())]
            } else {
                vec![(form.clone(), "run".to_owned()), (form, bad)]
            };
            let dict = Dictionary { articles: vec![("run".to_owned(), "d".to_owned())], synonyms };
            let dir = tempfile::tempdir().unwrap();
            let meta = Metadata { name: "T", description: "", website: "" };
            let result = write(dict, &dir.path().join("dict"), &meta, CHUNK);
            prop_assert!(result.is_err(), "a synonym at no article must be refused, not written");
            prop_assert!(
                format!("{:#}", result.err().unwrap()).contains("points at no article"),
                "the graceful error, not a panic"
            );
        })
        .failure_dir("none")
        .example(("a".to_owned(), "a".to_owned(), true))
        .check();
    }

    /// Flagship: write a small dictionary with the real writer, open the
    /// device-built index, and check `find` against a model oracle: every
    /// `.idx` record then every resolved `.syn` record whose fold equals the
    /// query's, spans deduplicated keeping the earliest, then reversed with
    /// exact spellings first (stable) — the order `Index::find` documents.
    /// Fold variants (uppercased, ё↔е) find the same entries as multisets,
    /// and as exact sequences they match the oracle for that spelling.
    #[tear_pbt::test(runs = 120)]
    fn build_find_matches_model() {
        use std::io::Read as _;
        use tear_pbt::prelude::*;

        let cand = r#gen::vec(r#gen::tuple((pool_word(), r#gen::constant_from(DEFS))), 5..=20usize);
        let syn_cand = r#gen::vec(r#gen::tuple((pool_word(), r#gen::usize_range(0..=19usize))), 0..=6usize);
        let meta_name = r#gen::constant_from(["Test Dict", "Мой  словарь", "A B", "  Pad  "]);
        let case = r#gen::tuple((cand, syn_cand, meta_name));

        property(case, |cx, (cand, syn_cand, meta_name)| {
            // Distinct headwords (the writer rejects repeats), first wins;
            // synonyms resolved against the article set, exact pairs deduped.
            let mut articles: Vec<(String, String)> = Vec::new();
            for (w, d) in cand {
                if !articles.iter().any(|(x, _)| *x == w) {
                    articles.push((w, (*d).to_owned()));
                }
            }
            let mut synonyms: Vec<(String, String)> = Vec::new();
            for (form, i) in syn_cand {
                let pair = (form, articles[i % articles.len()].0.clone());
                if !synonyms.contains(&pair) {
                    synonyms.push(pair);
                }
            }

            let dir = tempfile::tempdir().unwrap();
            let base = dir.path().join("dict");
            let meta = Metadata { name: meta_name, description: "d", website: "w" };
            let written =
                write(Dictionary { articles: articles.clone(), synonyms: synonyms.clone() }, &base, &meta, CHUNK)
                    .unwrap_or_else(|e| panic!("write: {e:#}"));
            prop_assert_eq!(written.words, articles.len());
            prop_assert_eq!(written.synonyms, synonyms.len());

            // The writer's order: articles sorted by stardict_order, spans
            // cumulative over their bytes; synonyms sorted by form then
            // target ordinal, exact pairs deduped.
            let mut sorted = articles;
            sorted.sort_by(|a, b| stardict_order(&a.0, &b.0));
            let mut data: Vec<u8> = Vec::new();
            let mut spans: Vec<(u64, u32)> = Vec::new();
            for (_, article) in &sorted {
                spans.push((data.len() as u64, article.len() as u32));
                data.extend_from_slice(article.as_bytes());
            }
            let ordinal: HashMap<&str, u32> =
                sorted.iter().enumerate().map(|(i, (w, _))| (w.as_str(), i as u32)).collect();
            let mut syn_sorted = synonyms;
            syn_sorted.sort_by(|a, b| {
                stardict_order(&a.0, &b.0).then_with(|| ordinal[a.1.as_str()].cmp(&ordinal[b.1.as_str()]))
            });
            syn_sorted.dedup();

            // `.dict.dz` inflates to exactly the concatenated articles.
            let mut inflated = Vec::new();
            flate2::read::GzDecoder::new(std::fs::read(sibling(&base, "dict.dz")).unwrap().as_slice())
                .read_to_end(&mut inflated)
                .unwrap();
            prop_assert_eq!(inflated, data, "dict.dz payload");

            // `.ifo` describes the written dictionary; gzipped, identically.
            let ifo_path = sibling(&base, "ifo");
            let info = Info::read(&ifo_path).unwrap();
            let one_line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
            prop_assert_eq!(info.count, sorted.len() as u32, "wordcount");
            prop_assert_eq!(info.syn_count, syn_sorted.len() as u32, "synwordcount");
            prop_assert_eq!(
                info.index_size,
                sorted.iter().map(|(w, _)| w.len() as u64 + 9).sum::<u64>(),
                "idxfilesize"
            );
            prop_assert_eq!(info.name, one_line(meta_name), "bookname");
            prop_assert!(!info.wide && info.types == "h", "32-bit, h: {:?}", info.types);
            let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            use std::io::Write as _;
            encoder.write_all(&std::fs::read(&ifo_path).unwrap()).unwrap();
            std::fs::write(sibling(&base, "ifo.gz"), encoder.finish().unwrap()).unwrap();
            let gz_info = Info::read(&sibling(&base, "ifo.gz")).unwrap();
            prop_assert_eq!(gz_info.name, info.name, "gz bookname");
            prop_assert_eq!(
                (gz_info.count, gz_info.syn_count, gz_info.index_size, gz_info.wide),
                (info.count, info.syn_count, info.index_size, info.wide),
                "gz counts"
            );

            // The oracle: source order is the sorted `.idx` records then the
            // sorted `.syn` records resolved to their articles; folds must
            // match; identical spans keep the earliest only (the 128-entry
            // cap cannot trigger at this size); exact spelling first, stable.
            let oracle = |query: &str| -> Vec<(String, u64, u32)> {
                let key = crate::fold(query.trim());
                let mut found: Vec<(String, u64, u32)> = Vec::new();
                for (i, (w, _)) in sorted.iter().enumerate() {
                    if crate::fold(w) == key {
                        found.push((w.clone(), spans[i].0, spans[i].1));
                    }
                }
                for (form, lemma) in &syn_sorted {
                    if crate::fold(form) == key {
                        let i = ordinal[lemma.as_str()] as usize;
                        found.push((sorted[i].0.clone(), spans[i].0, spans[i].1));
                    }
                }
                let mut seen = HashSet::new();
                found.retain(|(_, o, s)| seen.insert((*o, *s)));
                if found.len() > 128 {
                    found.drain(..found.len() - 128);
                }
                // find's chain walk reverses source order, then find
                // reverses it back: net source order, exact spelling first.
                found.sort_by_key(|(w, _, _)| w != query.trim());
                found
            };

            let mut index = crate::Index::open(
                &ifo_path,
                &dir.path().join("cache"),
                &info,
                || Ok(data.len() as u64),
                &|| true,
                &|| {},
            )
            .unwrap();
            for query in POOL.iter().copied().chain(["zzzunknown", "неизвестно"]) {
                let expected = oracle(query);
                let found = index.find(query, &|| true).unwrap();
                prop_assert_eq!(found, expected, "find({query:?})");
                for (word, offset, size) in &found {
                    let i = spans
                        .iter()
                        .position(|&s| s == (*offset, *size))
                        .unwrap_or_else(|| panic!("span of {word:?} is no article's"));
                    prop_assert_eq!(word, &sorted[i].0, "display word of {query:?}");
                    prop_assert_eq!(
                        &data[*offset as usize..(*offset + *size as u64) as usize],
                        sorted[i].1.as_bytes(),
                        "definition of {word:?}"
                    );
                }
                if !expected.is_empty() {
                    cx.collect("matched query");
                }
            }
            cx.collect(if syn_sorted.is_empty() { "no synonyms" } else { "with synonyms" });
            let mut folds: Vec<String> = sorted.iter().map(|(w, _)| crate::fold(w)).collect();
            folds.sort();
            if folds.windows(2).any(|w| w[0] == w[1]) {
                cx.collect("homographs");
            }

            // Fold variants of every headword: same entries as the plain
            // query (as multisets — exact-spelling-first may reorder when
            // the variant is itself a headword spelling), and exactly the
            // oracle's answer for the variant spelling.
            for (word, _) in &sorted {
                let plain = index.find(word, &|| true).unwrap();
                prop_assert_eq!(plain, oracle(word), "find({word:?})");
                for variant in [upper(word), swap_e(word), format!(" {word} ")] {
                    if variant == *word {
                        continue;
                    }
                    let found = index.find(&variant, &|| true).unwrap();
                    prop_assert_eq!(found, oracle(&variant), "find({variant:?})");
                    let mut a = found.clone();
                    let mut b = plain.clone();
                    a.sort();
                    b.sort();
                    prop_assert_eq!(a, b, "entries of {variant:?} vs {word:?}");
                }
            }
        })
        .check();
    }
}
