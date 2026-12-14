use super::*;
use flate2::{Compress, Compression, FlushCompress, read::GzDecoder, write::GzEncoder};
use std::{
    io::{Read, Seek, SeekFrom, Write},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "verso-dictionary-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
    fn path(&self) -> PathBuf {
        self.0.join("dictionaries/test.ifo")
    }
    fn install(&self, wide: bool, compressed: bool) -> Result<()> {
        self.install_words(
            wide,
            compressed,
            &[
                ("Apple", "A fruit."),
                ("Apple", "A tree."),
                ("apple", "a lowercase entry"),
                ("café", "<p>Coffee &amp; cake</p><p>Another paragraph.</p>"),
                ("Слово", "Русское определение."),
            ],
        )
    }
    fn install_words(&self, wide: bool, compressed: bool, words: &[(&str, &str)]) -> Result<()> {
        fs::create_dir_all(self.0.join("dictionaries"))?;
        let mut idx = Vec::new();
        let mut data = Vec::new();
        for (word, meaning) in words {
            idx.extend_from_slice(word.as_bytes());
            idx.push(0);
            if wide {
                idx.extend_from_slice(&(data.len() as u64).to_be_bytes());
            } else {
                idx.extend_from_slice(&(data.len() as u32).to_be_bytes());
            }
            idx.extend_from_slice(&(meaning.len() as u32).to_be_bytes());
            data.extend_from_slice(meaning.as_bytes());
        }
        fs::write(
            self.path(),
            format!(
                "StarDict's dict ifo file\nversion=3.0.0\nbookname=Test dictionary\nwordcount={}\nsynwordcount=1\nidxfilesize={}\nidxoffsetbits={}\nsametypesequence=h\n",
                words.len(),
                idx.len(),
                if wide { 64 } else { 32 }
            ),
        )?;
        fs::write(self.path().with_extension("syn"), b"fruit\0\0\0\0\0")?;
        if compressed {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&idx)?;
            fs::write(self.path().with_extension("idx.gz"), encoder.finish()?)?;
            fs::write(self.path().with_extension("dict.dz"), dictzip(&data, 32)?)?;
        } else {
            fs::write(self.path().with_extension("idx"), idx)?;
            fs::write(self.path().with_extension("dict"), data)?;
        }
        Ok(())
    }
    fn backend(&self) -> Result<Backend> {
        Backend::open(&self.path(), &self.0.join("cache"), &|| true)
    }
}
impl Fixture {
    /// Writes `test.ifo.gz` from `test.ifo`, removing the plain file unless kept.
    fn gzip_ifo(&self, keep_plain: bool) -> Result<PathBuf> {
        let gz = self.path().with_extension("ifo.gz");
        fs::write(&gz, gzip(&fs::read(self.path())?)?)?;
        if !keep_plain {
            fs::remove_file(self.path())?;
        }
        Ok(gz)
    }
    fn cache_files(&self) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        let mut files = Vec::new();
        for entry in fs::read_dir(self.0.join("cache"))? {
            let path = entry?.path();
            let mut signature = vec![0; 64];
            fs::File::open(&path)?.read_exact(&mut signature)?;
            files.push((path, signature));
        }
        Ok(files)
    }
}
fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn dictzip(data: &[u8], chunk: usize) -> Result<Vec<u8>> {
    let mut compressor = Compress::new(Compression::default(), false);
    let mut blocks = Vec::new();
    for part in data.chunks(chunk) {
        let mut buffer = vec![0; chunk * 2 + 100];
        let before = compressor.total_out();
        let input = compressor.total_in();
        compressor.compress(part, &mut buffer, FlushCompress::Full)?;
        assert_eq!(compressor.total_in() - input, part.len() as u64);
        buffer.truncate((compressor.total_out() - before) as usize);
        blocks.push(buffer);
    }
    let mut final_block = [0; 100];
    let before = compressor.total_out();
    compressor.compress(&[], &mut final_block, FlushCompress::Finish)?;
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(data)?;
    let gzip = gzip.finish()?;
    let mut out = vec![31, 139, 8, 4, 0, 0, 0, 0, 0, 3];
    let size = 6 + blocks.len() * 2;
    out.extend_from_slice(&((size + 4) as u16).to_le_bytes());
    out.extend_from_slice(b"RA");
    out.extend_from_slice(&(size as u16).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(chunk as u16).to_le_bytes());
    out.extend_from_slice(&(blocks.len() as u16).to_le_bytes());
    for b in &blocks {
        out.extend_from_slice(&(b.len() as u16).to_le_bytes());
    }
    for b in blocks {
        out.extend_from_slice(&b);
    }
    out.extend_from_slice(&final_block[..(compressor.total_out() - before) as usize]);
    out.extend_from_slice(&gzip[gzip.len() - 8..]);
    let mut check = Vec::new();
    GzDecoder::new(&out[..]).read_to_end(&mut check)?;
    assert_eq!(check, data);
    Ok(out)
}
// Compare readable content in the existing storage/cache tests; parser tests
// below inspect block kinds, depth and style ranges separately.
fn contents(entries: &[Entry]) -> String {
    entries
        .iter()
        .flat_map(|e| std::iter::once(e.headword.as_str()).chain(e.blocks.iter().map(|b| b.text.as_str())))
        .collect::<Vec<_>>()
        .join("\n\n")
}
#[test]
fn offsets_compression_homographs_unicode_synonyms_and_cache_reopen() -> Result<()> {
    for wide in [false, true] {
        for compressed in [false, true] {
            let f = Fixture::new();
            f.install(wide, compressed)?;
            let mut backend = f.backend()?;
            let exact = contents(&backend.lookup("apple")?);
            assert!(exact.starts_with("apple\n\na lowercase entry"));
            assert!(exact.contains("A fruit.") && exact.contains("A tree."));
            assert!(contents(&backend.lookup("FRUIT")?).contains("Apple\n\nA fruit."));
            assert!(contents(&backend.lookup("СЛОВО")?).contains("Русское определение."));
            assert!(contents(&backend.lookup("CAFE\u{301}")?).contains("Coffee & cake\n\nAnother paragraph."));
            assert!(contents(&backend.lookup("missing")?).is_empty());
            let stamps: Vec<_> =
                fs::read_dir(f.0.join("cache"))?.map(|e| e.unwrap().metadata().unwrap().modified().unwrap()).collect();
            drop(backend);
            assert!(contents(&f.backend()?.lookup("Apple")?).contains("A tree."));
            let restored: Vec<_> =
                fs::read_dir(f.0.join("cache"))?.map(|e| e.unwrap().metadata().unwrap().modified().unwrap()).collect();
            assert_eq!(stamps, restored, "valid disk index is reused");
        }
    }
    Ok(())
}
#[test]
fn long_utf8_headwords_and_aliases_survive_build_lookup_and_cache_reopen() -> Result<()> {
    for wide in [false, true] {
        for compressed in [false, true] {
            let f = Fixture::new();
            let long = "я".repeat(2048); // Exactly 4096 bytes, excluding the NUL.
            let alias = "ю".repeat(2048);
            f.install_words(wide, compressed, &[(&long, "Long definition"), ("short", "Short definition")])?;
            let mut syn = alias.as_bytes().to_vec();
            syn.extend_from_slice(&[0, 0, 0, 0, 0]);
            fs::write(f.path().with_extension("syn"), syn)?;
            let mut backend = f.backend()?;
            for query in [&long, &alias] {
                let entries = backend.lookup(query)?;
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].headword, long);
            }
            drop(backend);
            let cache = f.cache_files()?.pop().unwrap().0;
            // Holding the inode open proves reopen did not replace it with a
            // newly built, byte-identical cache.
            use std::os::unix::fs::MetadataExt;
            let held = fs::File::open(&cache)?;
            assert_eq!(f.backend()?.lookup(&alias)?[0].headword, long);
            assert_eq!(held.metadata()?.ino(), fs::metadata(cache)?.ino());
        }
    }
    Ok(())
}

#[test]
fn malformed_records_report_source_record_offset_and_cause_without_a_cache() -> Result<()> {
    for ext in ["idx", "syn"] {
        for wide in [false, true] {
            for compressed in [false, true] {
                for (word, tail, cause) in [
                    ("a".repeat(4097), vec![0; 12], "Headword too long"),
                    ("я".repeat(2049), vec![0; 12], "Headword too long"),
                    ("missing terminator".into(), vec![], "Unterminated headword"),
                    (
                        "x\0".into(),
                        vec![
                            0;
                            if ext == "syn" {
                                3
                            } else if wide {
                                11
                            } else {
                                7
                            }
                        ],
                        if ext == "syn" { "Truncated synonym target record" } else { "Truncated offset/size record" },
                    ),
                    // U+0130 folds from 2 bytes to 3: the source fits, its key doesn't.
                    ("İ".repeat(1366), vec![0; 13], "Folded headword too long"),
                ] {
                    let f = Fixture::new();
                    f.install_words(wide, compressed, &[("ok", "definition"), ("second", "definition")])?;
                    if ext == "syn" {
                        let info = fs::read_to_string(f.path())?.replace("synwordcount=1", "synwordcount=2");
                        fs::write(f.path(), info)?;
                    }
                    let mut data = b"ok\0".to_vec();
                    data.extend_from_slice(&vec![
                        0;
                        if ext == "syn" {
                            4
                        } else if wide {
                            12
                        } else {
                            8
                        }
                    ]);
                    let offset = data.len();
                    data.extend_from_slice(word.as_bytes());
                    data.extend_from_slice(&tail);
                    // Long terminated words need a NUL before a valid zero tail;
                    // all-zero tails above already include that NUL.
                    let path = f.path().with_extension(if ext == "idx" && compressed { "idx.gz" } else { ext });
                    fs::write(&path, if ext == "idx" && compressed { gzip(&data)? } else { data })?;
                    let error = match f.backend() {
                        Ok(_) => panic!("accepted {ext} {cause}"),
                        Err(e) => format!("{e:#}"),
                    };
                    assert!(error.contains(&path.display().to_string()), "{error}");
                    assert!(error.contains(&format!(".{ext} record 1 at byte offset {offset}")), "{error}");
                    assert!(error.contains(cause), "{error}");
                    assert!(fs::read_dir(f.0.join("cache"))?.next().is_none(), "failed build published files");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn dictionary_keys_ignore_yo_and_stress_marks_but_keep_other_letters() {
    use verso_dict::fold;
    for (a, b) in [
        ("ещё", "еще"),
        ("Ёж", "еж"),
        ("ёж", "ЕЖ"),
        ("е\u{308}ж", "еж"),
        ("молоко\u{301}", "молоко"),
        ("моло\u{301}ко", "молоко"),
        ("МОЛОКО\u{301}", "молоко"),
        ("ё\u{301}лка", "елка"),
        ("е\u{301}\u{308}лка", "елка"),
        ("ѐ", "е"),
        ("е\u{300}", "е"),
        ("ѝ", "и"),
        ("Ѝ", "и"),
    ] {
        assert_eq!(fold(a), fold(b), "{a} and {b}");
    }
    for (a, b) in [("ї", "і"), ("Їжак", "іжак"), ("й", "и"), ("йод", "иод"), ("café", "cafe"), ("ä", "a"), ("è", "e")]
    {
        assert_ne!(fold(a), fold(b), "{a} and {b}");
    }
    assert_eq!(fold("ї"), "ї", "Ukrainian ї recomposes");
    assert_eq!(fold("Й"), "й", "й keeps its breve");
    assert_eq!(fold("CAFE\u{301}"), "café", "a mark on a Latin letter stays");
    assert_eq!(fold("ёлка"), "елка");
}

#[test]
fn lookups_match_across_yo_and_stress_marks_and_exact_spelling_comes_first() -> Result<()> {
    let f = Fixture::new();
    f.install_words(
        false,
        false,
        &[
            ("еще", "Still."),
            ("Ёж", "Hedgehog."),
            ("молоко", "Milk."),
            ("ель", "Spruce, plain."),
            ("ёль", "Spruce, with ё."),
            ("їжак", "Ukrainian hedgehog."),
            ("йод", "Iodine."),
        ],
    )?;
    let mut backend = f.backend()?;
    for (query, meaning) in [
        ("ещё", "Still."),
        ("ЕЩЁ", "Still."),
        ("ёж", "Hedgehog."),
        ("еж", "Hedgehog."),
        ("молоко\u{301}", "Milk."),
        ("моло\u{300}ко", "Milk."),
        ("їжак", "Ukrainian hedgehog."),
        ("йод", "Iodine."),
    ] {
        assert!(contents(&backend.lookup(query)?).contains(meaning), "{query}");
    }
    for query in ["іжак", "иод"] {
        assert!(backend.lookup(query)?.is_empty(), "{query}");
    }
    // Both spellings match; the one typed comes first.
    for (query, first) in [("ель", "ель"), ("ёль", "ёль")] {
        let entries = backend.lookup(query)?;
        assert_eq!(entries.len(), 2, "{query}");
        assert_eq!(entries[0].headword, first);
    }
    Ok(())
}

#[test]
fn a_long_collision_chain_can_be_cancelled() -> Result<()> {
    // The same FNV-1a bucket (4096 of them for a small dictionary) for every word.
    let bucket =
        |word: &str| word.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) % 4096;
    let words: Vec<String> = (0..).map(|i| format!("w{i}")).filter(|w| bucket(w) == bucket("w0")).take(400).collect();
    let pairs: Vec<_> = words.iter().map(|w| (w.as_str(), "x")).collect();
    let f = Fixture::new();
    f.install_words(false, false, &pairs)?;
    let mut backend = f.backend()?;
    let last = words.last().unwrap();
    assert_eq!(backend.probe.index.find(last, &|| true)?.len(), 1);
    let error = backend.probe.index.find(last, &|| false).unwrap_err();
    assert!(error.to_string().contains("cancelled"), "{error}");
    Ok(())
}

#[test]
fn large_dictionaries_get_more_buckets_and_still_find_every_word() -> Result<()> {
    let f = Fixture::new();
    let words: Vec<_> = (0..40_000).map(|i| (format!("word{i}"), format!("Meaning {i}."))).collect();
    let pairs: Vec<_> = words.iter().map(|(w, m)| (w.as_str(), m.as_str())).collect();
    f.install_words(false, false, &pairs)?;
    let mut backend = f.backend()?;
    let (cache, _) = f.cache_files()?.pop().unwrap();
    // 40,001 entries: 32,768 buckets of 8 bytes after the 64-byte signature.
    let header = 64 + 32_768 * 8;
    assert!(fs::metadata(&cache)?.len() > header);
    for i in [0, 1, 777, 20_000, 39_999] {
        assert!(contents(&backend.lookup(&format!("word{i}"))?).contains(&format!("Meaning {i}.")), "{i}");
    }
    assert!(backend.lookup("word40000")?.is_empty());
    // A cache cut off inside its bucket table is rebuilt, not trusted.
    drop(backend);
    fs::OpenOptions::new().write(true).open(&cache)?.set_len(header - 8)?;
    assert!(contents(&f.backend()?.lookup("word5")?).contains("Meaning 5."));
    Ok(())
}

#[test]
fn caches_from_before_the_key_fold_rebuild_once() -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let f = Fixture::new();
    f.install_words(false, false, &[("еще", "Still."), ("apple", "A fruit.")])?;
    drop(f.backend()?);
    let cache = f.cache_files()?.pop().unwrap().0;
    // Stamp the cache with the fingerprint written before keys ignored ё,
    // as if an older Verso had built it with the old `ещё`-blind keys.
    use sha2::{Digest, Sha256};
    let mut signature = Sha256::new();
    signature.update(b"verso-stardict-index-v1");
    for ext in ["ifo", "idx", "dict", "syn"] {
        let source = f.path().with_extension(ext);
        let meta = fs::metadata(&source)?;
        signature.update(source.as_os_str().as_encoded_bytes());
        signature.update(meta.len().to_le_bytes());
        signature.update(meta.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_nanos().to_le_bytes());
    }
    let old = format!("{:x}", signature.finalize());
    let mut file = fs::File::options().write(true).open(&cache)?;
    file.write_all(old.as_bytes())?;
    drop(file);
    let held = fs::File::open(&cache)?;
    assert!(contents(&f.backend()?.lookup("ещё")?).contains("Still."));
    assert_ne!(held.metadata()?.ino(), fs::metadata(&cache)?.ino(), "the old cache was replaced");
    let rebuilt = f.cache_files()?;
    assert_eq!(rebuilt.len(), 1);
    assert_ne!(rebuilt[0].1, old.as_bytes(), "the new cache carries the new fingerprint");
    // The rebuilt cache is then reused.
    let held = fs::File::open(&cache)?;
    assert!(contents(&f.backend()?.lookup("apple")?).contains("A fruit."));
    assert_eq!(held.metadata()?.ino(), fs::metadata(&cache)?.ino());
    Ok(())
}

/// Run the backend directly on installed, read-only dictionary files. The
/// caller supplies an isolated writable cache and a UTF-8 query file; this
/// does not initialize the display/input backend or touch reader settings.
#[test]
#[ignore = "requires VERSO_TEST_IFO, VERSO_TEST_CACHE and VERSO_TEST_QUERY_FILE"]
fn installed_dictionary_lookup() -> Result<()> {
    let path = PathBuf::from(std::env::var("VERSO_TEST_IFO")?);
    let cache = PathBuf::from(std::env::var("VERSO_TEST_CACHE")?);
    let query = fs::read_to_string(std::env::var("VERSO_TEST_QUERY_FILE")?)?;
    for _ in 0..2 {
        let entries = Backend::open(&path, &cache, &|| true)?.lookup(&query)?;
        ensure!(!entries.is_empty(), "Installed dictionary lookup missed");
        ensure!(entries.iter().any(|e| e.blocks.iter().any(|b| !b.text.is_empty())), "No readable definition");
        println!("{}-byte query: {} readable entries", query.len(), entries.len());
    }
    Ok(())
}

/// A Wiktionary pack straight from the builder, as the app reads it: its
/// prebuilt index adopted, definitions in 64-byte dictzip chunks so each
/// lookup inflates chunks from the middle of the file.
#[test]
fn a_built_wiktionary_pack_renders_its_layout_and_finds_lemmas_by_form() -> Result<()> {
    use verso_dict::build::{catalog::Catalog, kaikki, pack};
    let dict = env!("CARGO_MANIFEST_DIR");
    let catalog = Catalog::read(&Path::new(dict).join("../../dist/dictionaries/packs.toml"))?;
    let f = Fixture::new();
    let mut entries = Vec::new();
    for id in ["en-wiktionary", "en-wiktionary-compact"] {
        let spec = catalog.pack(id)?;
        let source = fs::File::open(Path::new(dict).join("../verso-dict/testdata/kaikki.jsonl"))?;
        let filter = kaikki::Filter { lang: spec.lang.clone(), compact: spec.variant == "compact" };
        let built = kaikki::read(std::io::BufReader::new(source), &[filter])?.pop().unwrap();
        pack::build(&catalog, spec, built, &f.0, 64)?;
        let ifo = f.0.join(format!("{id}/{id}.ifo"));
        let cache = f.0.join("cache");
        ensure!(verso_dict::adopt(&f.0.join(format!("{id}/{id}.vindex")), &ifo, &cache)?, "prebuilt index refused");
        let mut backend = Backend::open(&ifo, &cache, &|| true)?;
        entries.push((
            backend.lookup("run")?,
            backend.lookup("ran")?,
            backend.lookup("Running")?,
            backend.lookup("set")?,
        ));
    }
    let shape = |e: &Entry| e.blocks.iter().map(|b| (b.depth, b.text.clone())).collect::<Vec<_>>();
    let lines = |rows: &[(u8, &str)]| rows.iter().map(|(d, t)| (*d, t.to_string())).collect::<Vec<_>>();
    let style = |e: &Entry, text: &str| {
        let b = e.blocks.iter().find(|b| b.text.contains(text)).unwrap();
        let start = b.text.find(text).unwrap() as u32;
        b.spans.iter().find(|s| s.start <= start && start < s.end).unwrap().style
    };
    let (run, ran, running, set) = &entries[0];
    assert_eq!(run.len(), 1, "both parts of speech share one article");
    let full = lines(&[
        (0, "verb /ɹʌn/"),
        (0, "1. (intransitive) To move swiftly on foot."),
        (1, "He ran home."),
        (0, "2. To flow."),
        (1, "a. Of a liquid: to flow quickly."),
        (2, "Tears ran down her face."),
        (1, "b. Of a road: to extend."),
        (0, "3. To manage <a business> & more."),
        (0, ""),
        (0, "noun /ɹʌn/"),
        (0, "1. An act of running."),
        (0, ""),
        (0, "Etymology: From Old English rinnan."),
    ]);
    assert_eq!(shape(&run[0]), full);
    assert_eq!(style(&run[0], "verb"), Style::ITALIC.union(Style::MUTED));
    assert_eq!(style(&run[0], "/ɹʌn/"), Style::PHONETIC);
    assert_eq!(style(&run[0], "1."), Style::BOLD);
    assert_eq!(style(&run[0], "(intransitive)"), Style::MUTED);
    assert_eq!(style(&run[0], "He ran"), Style::ITALIC.union(Style::MUTED));
    assert_eq!(style(&run[0], "Etymology"), Style::MUTED);
    // Forms, in any case, find the lemma's article.
    for hits in [ran, running] {
        assert_eq!(hits.iter().map(|e| e.headword.as_str()).collect::<Vec<_>>(), ["run"]);
    }
    assert_eq!(
        shape(&set[0]),
        lines(&[(0, "noun"), (0, "1. A collection of things."), (0, ""), (0, "Etymology: From Middle English sette.")])
    );
    // Compact: the same senses without examples and etymology.
    let compact: Vec<_> = full.into_iter().filter(|(d, t)| *d == 0 || t.contains(". ")).collect();
    assert_eq!(shape(&entries[1].0[0]), compact[..compact.len() - 2]);
    Ok(())
}

#[test]
fn reads_beyond_four_gib_without_mapping_definitions() -> Result<()> {
    let f = Fixture::new();
    fs::create_dir_all(f.0.join("dictionaries"))?;
    let offset = u32::MAX as u64 + 123;
    let mut data = fs::File::create(f.path().with_extension("dict"))?;
    data.seek(SeekFrom::Start(offset))?;
    data.write_all(b"large offset")?;
    let mut idx = b"word\0".to_vec();
    idx.extend_from_slice(&offset.to_be_bytes());
    idx.extend_from_slice(&12u32.to_be_bytes());
    fs::write(f.path().with_extension("idx"), &idx)?;
    fs::write(
        f.path(),
        format!(
            "StarDict's dict ifo file\nversion=3.0.0\nbookname=Wide\nwordcount=1\nidxfilesize={}\nidxoffsetbits=64\nsametypesequence=m\n",
            idx.len()
        ),
    )?;
    assert_eq!(contents(&f.backend()?.lookup("word")?), "word\n\nlarge offset");
    Ok(())
}
#[test]
fn random_access_crosses_chunks_and_cache_stays_bounded() -> Result<()> {
    let f = Fixture::new();
    let data = (0..200000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let path = f.0.join("data.dz");
    fs::write(&path, dictzip(&data, 4096)?)?;
    let mut source = Definitions::open(&path, true)?;
    for offset in [190000, 4000, 65530, 0, 199999] {
        let size = 5000.min(data.len() - offset);
        assert_eq!(source.read(offset as u64, size as u32)?, data[offset..offset + size]);
    }
    assert!(source.read(199999, 2).is_err());
    assert!(source.read(0, 1024 * 1024 + 1).is_err());
    // A corrupt distant chunk cannot prevent reading the first block.
    let mut zip = fs::read(&path)?;
    let distant = zip.len() - 200;
    zip[distant] ^= 0xff;
    fs::write(&path, zip)?;
    let mut source = Definitions::open(&path, true)?;
    assert_eq!(source.read(0, 10)?, data[..10]);
    // A file name over several read chunks and a comment, each NUL
    // terminated after the extra field, are skipped; an unterminated one
    // is refused at 64 KiB.
    let plain = dictzip(&data[..5000], 4096)?;
    let fields = 12 + u16::from_le_bytes([plain[10], plain[11]]) as usize;
    let named = |name: &[u8], comment: &[u8]| {
        let mut zip = plain[..fields].to_vec();
        zip[3] |= 8 | 16;
        zip.extend_from_slice(name);
        zip.extend_from_slice(comment);
        zip.extend_from_slice(&plain[fields..]);
        zip
    };
    let mut name = vec![b'n'; 1500];
    name.push(0);
    fs::write(&path, named(&name, b"comment\0"))?;
    let mut source = Definitions::open(&path, true)?;
    assert_eq!((source.len, source.read(0, 5000)?), (5000, data[..5000].to_vec()));
    fs::write(&path, named(&[b'n'; 65536], b"\0"))?;
    assert!(Definitions::open(&path, true).is_err());
    Ok(())
}
#[test]
fn discovery_preferences_missing_broken_and_rescan() -> Result<()> {
    let f = Fixture::new();
    let root = f.0.join("dictionaries");
    assert!(discover(&root, &[])?.is_empty());
    f.install(false, false)?;
    fs::create_dir_all(root.join("nested"))?;
    fs::write(root.join("nested/bad.ifo"), b"bad")?;
    let prefs = [Preference { id: "test.ifo".into(), disabled: true }];
    let found = discover(&root, &prefs)?;
    assert_eq!(found.len(), 2);
    assert!(found[0].disabled);
    assert!(found[1].error.is_some());
    let _ = f.backend()?;
    fs::write(f.path().with_extension("syn"), b"fruit\0\0\0\0\xff")?;
    assert!(f.backend().is_err(), "changed files invalidate disk cache");
    Ok(())
}
#[test]
fn malformed_truncated_and_cancelled_sources_fail_without_publishing_cache() -> Result<()> {
    for broken in ["idx", "dict", "syn", "ifo"] {
        let f = Fixture::new();
        f.install(false, false)?;
        fs::write(f.path().with_extension(broken), b"broken")?;
        assert!(f.backend().is_err(), "{broken}");
    }
    let f = Fixture::new();
    f.install(false, true)?;
    fs::write(f.path().with_extension("idx.gz"), b"bad gzip")?;
    assert!(f.backend().is_err());
    let f = Fixture::new();
    f.install(false, false)?;
    assert!(Backend::open(&f.path(), &f.0.join("cache"), &|| false).is_err());
    assert!(fs::read_dir(f.0.join("cache"))?.next().is_none());
    assert!(contents(&f.backend()?.lookup("Apple")?).contains("A fruit."));
    Ok(())
}
#[test]
fn worker_latest_reply_preferences_and_errors() -> Result<()> {
    use crate::{
        dictionary::worker::{State, Worker},
        platform::Waker,
        store::Store,
    };
    use std::{sync::mpsc, time::Duration};
    let f = Fixture::new();
    f.install(false, true)?;
    let store = Store::at(f.0.clone());
    let (tx, rx) = mpsc::channel();
    let worker = Worker::new(
        store.clone(),
        Waker::new(move || {
            let _ = tx.send(());
        }),
    );
    worker.lookup("old".into(), true);
    let latest = worker.lookup("FRUIT".into(), false);
    let receive = || -> Result<worker::Reply> {
        loop {
            if let Some(reply) = worker.receive() {
                return Ok(reply);
            }
            rx.recv_timeout(Duration::from_secs(5))?;
        }
    };
    loop {
        let r = receive()?;
        if r.id == latest {
            assert!(matches!(r.state, Some(State::Definition { .. })));
            break;
        }
    }
    worker.edit(sets::Edit::Disabled { set: sets::DEFAULT.into(), dictionary: "test.ifo".into(), disabled: true });
    let latest = worker.lookup("fruit".into(), false);
    let reply = receive()?;
    assert_eq!(reply.id, latest);
    assert_eq!(reply.state, Some(State::Disabled));
    let prefs: sets::Preferences = serde_json::from_str(&fs::read_to_string(store.dictionary_preferences())?)?;
    assert!(prefs.set(sets::DEFAULT).dictionaries[0].disabled);
    drop(worker);
    let worker = Worker::new(store.clone(), Waker::new(|| {}));
    let id = worker.lookup("fruit".into(), true);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(reply) = worker.receive() {
            assert_eq!(reply.id, id);
            assert_eq!(reply.state, Some(State::Disabled));
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
#[test]
fn basename_strips_both_metadata_suffixes() {
    assert_eq!(basename(Path::new("a/en.v2.ifo")), Some(PathBuf::from("a/en.v2")));
    assert_eq!(basename(Path::new("a/en.v2.ifo.gz")), Some(PathBuf::from("a/en.v2")));
    assert_eq!(sibling(Path::new("a/en.v2"), "idx.gz"), PathBuf::from("a/en.v2.idx.gz"));
    for other in ["a/en.idx.gz", "a/.ifo", "a/.ifo.gz", "a/en.gz", "a/en"] {
        assert_eq!(basename(Path::new(other)), None, "{other}");
    }
}
#[test]
fn compressed_metadata_alone_with_plain_and_compressed_companions() -> Result<()> {
    for compressed in [false, true] {
        let f = Fixture::new();
        f.install(false, compressed)?;
        let gz = f.gzip_ifo(false)?;
        let found = discover(&f.0.join("dictionaries"), &[])?;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].error, None);
        assert_eq!(found[0].name, "Test dictionary");
        assert_eq!(found[0].path, gz);
        assert_eq!(found[0].id, "test.ifo", "same ID as a plain .ifo install");
        let mut backend = Backend::open(&gz, &f.0.join("cache"), &|| true)?;
        assert!(contents(&backend.lookup("FRUIT")?).contains("Apple\n\nA fruit."));
        assert!(contents(&backend.lookup("apple")?).starts_with("apple\n\na lowercase entry"));
    }
    Ok(())
}
#[test]
fn both_metadata_variants_list_once_and_prefer_plain() -> Result<()> {
    let f = Fixture::new();
    f.install(false, true)?;
    let gz = f.path().with_extension("ifo.gz");
    let text = fs::read_to_string(f.path())?.replace("Test dictionary", "Compressed copy");
    fs::write(&gz, gzip(text.as_bytes())?)?;
    let prefs = [Preference { id: "test.ifo".into(), disabled: true }];
    let found = discover(&f.0.join("dictionaries"), &prefs)?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, f.path());
    assert_eq!(found[0].name, "Test dictionary");
    assert!(found[0].disabled);
    Ok(())
}
#[test]
fn corrupt_truncated_and_oversized_compressed_metadata_fail_per_dictionary() -> Result<()> {
    let header = |f: &Fixture| fs::read(f.path());
    type Make = fn(Vec<u8>) -> Result<Vec<u8>>;
    let cases: [(&str, Make); 4] = [
        ("corrupt", |_| Ok(b"not gzip at all".to_vec())),
        ("truncated", |ifo| {
            let z = gzip(&ifo)?;
            Ok(z[..z.len() - 12].to_vec())
        }),
        ("bad checksum", |ifo| {
            let mut z = gzip(&ifo)?;
            let at = z.len() - 6;
            z[at] ^= 0xff;
            Ok(z)
        }),
        ("oversized", |mut ifo| {
            ifo.extend(std::iter::repeat_n(b'#', 70000));
            gzip(&ifo)
        }),
    ];
    for (label, make) in cases {
        let f = Fixture::new();
        f.install(false, true)?;
        let gz = f.path().with_extension("ifo.gz");
        let data = make(header(&f)?)?;
        if label == "oversized" {
            assert!(data.len() < 65536, "compressed size is small, decompressed is not");
        }
        fs::write(&gz, data)?;
        fs::remove_file(f.path())?;
        let root = f.0.join("dictionaries");
        fs::create_dir_all(root.join("other"))?;
        let other = Fixture::new();
        other.install(false, false)?;
        for ext in ["ifo", "idx", "dict", "syn"] {
            fs::copy(other.path().with_extension(ext), root.join("other/good").with_extension(ext))?;
        }
        let found = discover(&root, &[])?;
        assert_eq!(found.len(), 2, "{label}");
        let broken = found.iter().find(|d| d.path == gz).unwrap();
        let error = broken.error.as_deref().unwrap_or_else(|| panic!("{label} has no error"));
        assert!(error.contains(".ifo.gz"), "{label}: {error}");
        assert_eq!(broken.name, "test");
        assert!(found.iter().any(|d| d.path.ends_with("good.ifo") && d.error.is_none()), "{label}");
        assert!(Backend::open(&gz, &f.0.join("cache"), &|| true).is_err(), "{label}");
    }
    Ok(())
}
#[test]
fn replacing_either_metadata_variant_invalidates_cache() -> Result<()> {
    let f = Fixture::new();
    f.install(false, true)?;
    assert!(contents(&f.backend()?.lookup("Apple")?).contains("A tree."));
    let plain = f.cache_files()?;
    assert_eq!(plain.len(), 1);
    // Plain -> compressed: the cache file is reused by name but rebuilt.
    let gz = f.gzip_ifo(false)?;
    let open = || Backend::open(&gz, &f.0.join("cache"), &|| true);
    assert!(contents(&open()?.lookup("Apple")?).contains("A tree."));
    let compressed = f.cache_files()?;
    assert_eq!(compressed.len(), 1);
    assert_eq!(compressed[0].0, plain[0].0);
    assert_ne!(compressed[0].1, plain[0].1);
    // A valid cache is reused as long as the .ifo.gz is unchanged.
    assert_eq!(f.cache_files()?, compressed);
    let _ = open()?;
    assert_eq!(f.cache_files()?, compressed);
    // Replacing the .ifo.gz itself is detected.
    let mut text = String::new();
    GzDecoder::new(&fs::read(&gz)?[..]).read_to_string(&mut text)?;
    fs::write(&gz, gzip(text.replace("wordcount=5", "wordcount=4").as_bytes())?)?;
    assert!(open().is_err(), "stale cache is not reused after replacement");
    // Back to plain metadata rebuilds again.
    fs::write(f.path(), text)?;
    assert!(contents(&f.backend()?.lookup("FRUIT")?).contains("A fruit."));
    assert_ne!(f.cache_files()?[0].1, compressed[0].1);
    Ok(())
}

#[test]
fn base_forms_choose_exceptions_and_first_rule_with_bounded_headwords() -> Result<()> {
    for compressed in [false, true] {
        let f = Fixture::new();
        f.install_words(
            false,
            compressed,
            &[
                ("axe", "A tool."),
                ("axis", "A line."),
                ("child", "A young person."),
                ("go", "Move."),
                ("hop", "Jump."),
                ("hope", "Expect."),
                ("kiss", "Touch with lips."),
                ("run", "Move fast."),
                ("study", "Learn."),
                ("thunder", "A loud sound."),
                ("tree", "A plant."),
                ("us", "A pronoun."),
                ("use", "Employ."),
            ],
        )?;
        let mut backend = f.backend()?;
        for (query, expected) in [
            ("uses", vec!["use"]),
            ("hoping", vec!["hope"]),
            ("axes", vec!["axe", "axis"]),
            ("thunders", vec!["thunder"]),
            ("studies", vec!["study"]),
            ("running", vec!["run"]),
            ("went", vec!["go"]),
            ("kissed", vec!["kiss"]),
            ("trees", vec!["tree"]),
            ("children’s", vec!["child"]),
            ("tree's", vec!["tree"]),
        ] {
            assert_eq!(contents(&backend.lookup(query)?), "", "exact lookup of {query}");
            let (text, count) = backend.lookup_forms(&forms::candidates(query).unwrap(), &|| true)?;
            let headwords: Vec<_> = text.iter().map(|e| e.headword.as_str()).collect();
            assert_eq!(headwords, expected, "{query}");
            assert_eq!(count, expected.len(), "{query}");
        }
        // The intact possessive wins even if more exceptions/rules exist.
        let candidates = forms::Candidates {
            possessive: Some("tree".into()),
            exceptions: strings(&["child"]),
            rules: vec!["thunder".into()],
        };
        let (text, count) = backend.lookup_forms(&candidates, &|| true)?;
        assert_eq!((contents(&text).as_str(), count), ("tree\n\nA plant.", 1));
        // Repeated lemmas and a synonym sharing a definition span do not count
        // twice; collect all exceptions before the first rule, capped at three.
        let candidates = forms::Candidates {
            possessive: None,
            exceptions: strings(&["axe", "axe", "fruit", "axis", "child"]),
            rules: vec!["thunder".into()],
        };
        let (text, count) = backend.lookup_forms(&candidates, &|| true)?;
        assert_eq!(count, 3);
        assert_eq!(contents(&text), "axe\n\nA tool.\n\naxis\n\nA line.\n\nchild\n\nA young person.");
        // `candidates` no longer combines exceptions and rules, but the backend
        // still treats a rule matching an exception's span as the first rule hit.
        let candidates = forms::Candidates {
            possessive: None,
            exceptions: strings(&["use"]),
            rules: vec!["use".into(), "us".into()],
        };
        let (entries, count) = backend.lookup_forms(&candidates, &|| true)?;
        assert_eq!((contents(&entries), count), ("use\n\nEmploy.".into(), 1));
    }
    Ok(())
}

#[test]
fn base_form_count_ignores_case_variants_of_one_headword() -> Result<()> {
    let f = Fixture::new();
    f.install(false, false)?;
    let mut backend = f.backend()?;
    // `apple` and `Apple` are one base form, shown with all three entries.
    let (text, count) = backend.lookup_forms(&forms::candidates("apples").unwrap(), &|| true)?;
    assert_eq!(count, 1);
    assert_eq!(contents(&text), "apple\n\na lowercase entry\n\nApple\n\nA fruit.\n\nApple\n\nA tree.");
    // Case variants don't use up the cap either.
    let candidates =
        forms::Candidates {
            possessive: None, exceptions: strings(&["apple", "café", "слово"]), rules: Vec::new()
        };
    let (text, count) = backend.lookup_forms(&candidates, &|| true)?;
    assert_eq!(count, 3);
    assert!(contents(&text).ends_with("Слово\n\nРусское определение."), "{text:?}");
    Ok(())
}

#[test]
fn base_forms_cancel_between_candidates_before_reading_definitions() -> Result<()> {
    use std::cell::Cell;
    let f = Fixture::new();
    f.install(false, false)?;
    let mut backend = f.backend()?;
    let checks = Cell::new(0);
    let current = || {
        let n = checks.get();
        checks.set(n + 1);
        n < 1
    };
    let candidates =
        forms::Candidates { possessive: None, exceptions: strings(&["Apple", "missing"]), rules: Vec::new() };
    assert!(backend.lookup_forms(&candidates, &current).is_err());
    assert_eq!(checks.get(), 2);
    Ok(())
}

#[test]
fn combined_output_is_capped_on_utf8_boundaries_with_an_omission_notice() -> Result<()> {
    let f = Fixture::new();
    let meaning = "<b>Ж</b>".repeat(100_000);
    // A record stays under 1 MiB; six homographs exceed the combined limit.
    f.install_words(false, false, &[("word", meaning.as_str()); 6])?;
    let entries = f.backend()?.lookup("word")?;
    assert_eq!(entries.len(), 6);
    let blocks: Vec<_> = entries.iter().flat_map(|e| &e.blocks).collect();
    assert!(blocks.iter().map(|b| b.text.len()).sum::<usize>() <= 1024 * 1024 - 64, "room for the notice");
    assert_eq!(**blocks.last().unwrap(), Block::notice(Notice::Omitted));
    // When a multibyte character cannot fit, later ASCII blocks must not
    // sneak into the retained prefix.
    let f = Fixture::new();
    let prefix = "x".repeat(1024 * 1024 - 64 - 1);
    f.install_words(false, false, &[("word", &prefix), ("word", "<p>Ж</p><p>tail</p>")])?;
    let clipped = f.backend()?.lookup("word")?;
    assert_eq!(clipped[1].blocks, vec![Block::notice(Notice::Omitted)]);
    // No gap is left between the retained text and the notice.
    let f = Fixture::new();
    f.install_words(false, false, &[("word", &prefix[1..]), ("word", "<p>a</p><p></p><p>Ж</p>")])?;
    let clipped = f.backend()?.lookup("word")?;
    let texts: Vec<_> = clipped[1].blocks.iter().map(|b| (b.kind, b.text.as_str())).collect();
    assert_eq!(texts, [(BlockKind::Text, "a"), (BlockKind::Notice(Notice::Omitted), "")]);
    // Many tiny blocks hit the block cap long before the text cap.
    let f = Fixture::new();
    let tiny = "<p>a</p>".repeat(super::text::MAX_BLOCKS);
    f.install_words(false, false, &[("word", tiny.as_str()); 2])?;
    let capped = f.backend()?.lookup("word")?;
    let count: usize = capped.iter().map(|e| e.blocks.len()).sum();
    assert!(count <= super::text::MAX_BLOCKS + 1, "{count} blocks");
    assert_eq!(capped.last().unwrap().blocks.last(), Some(&Block::notice(Notice::Omitted)));
    for b in blocks {
        for s in &b.spans {
            assert!(s.start < s.end && s.end as usize <= b.text.len());
            assert!(b.text.is_char_boundary(s.start as usize) && b.text.is_char_boundary(s.end as usize));
        }
    }
    Ok(())
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

/// A Han window of `units` (one character each) with `anchor` selected.
fn han_window(units: &[&str], anchor: usize) -> ContextWindow {
    let mut window = ContextWindow { anchor, ..Default::default() };
    for unit in units {
        let start = window.text.len();
        window.text.push_str(unit);
        window.units.push(start..window.text.len());
    }
    window
}

/// Runs the split with `words` as the dictionary, counting probes and
/// asserting each probed text is asked for at most once (the memo's job).
fn split_of(window: &ContextWindow, words: &[&str]) -> (Option<std::ops::Range<usize>>, Vec<String>) {
    use std::cell::RefCell;
    let probed: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let mut memo = std::collections::HashMap::new();
    let mut is_word = |text: &str| -> anyhow::Result<bool> {
        probed.borrow_mut().push(text.to_owned());
        Ok(words.contains(&text))
    };
    let span = window.split_span(&mut memo, &mut is_word).unwrap();
    let probed = probed.into_inner();
    let mut seen = std::collections::HashSet::new();
    for text in &probed {
        assert!(seen.insert(text.as_str()), "probed twice: {text}");
    }
    (span, probed)
}

#[test]
fn split_fewer_singles_decides() {
    // 研究生命: forward 研究生|命, backward 研究|生命. The stretch is the
    // whole window; both have 2 pieces, and backward has no single, so it
    // wins. Anchors at the first and last unit.
    let window = han_window(&["研", "究", "生", "命"], 0);
    assert_eq!(split_of(&window, &["研究", "研究生", "生命"]).0, Some(0..2));
    assert_eq!(split_of(&han_window(&["研", "究", "生", "命"], 3), &["研究", "研究生", "生命"]).0, Some(2..4));
}

#[test]
fn split_full_tie_takes_backward_in_the_plans_combining_example() {
    // 结合成分子: forward 结合|成分|子, backward 结|合成|分子; tied on
    // pieces and singles, so backward wins: 成 gives 合成, 子 gives 分子.
    let words = ["结合", "合成", "成分", "分子"];
    let text = ["结", "合", "成", "分", "子"];
    assert_eq!(split_of(&han_window(&text, 2), &words).0, Some(1..3), "成");
    assert_eq!(split_of(&han_window(&text, 4), &words).0, Some(3..5), "子");
    assert_eq!(split_of(&han_window(&text, 0), &words).0, None, "结 is single backward");
}

#[test]
fn split_fewer_pieces_decides_and_backward_takes_the_longest_word() {
    // Forward 甲乙丙丁|戊己庚 (2 pieces) beats backward 甲|乙丙|丁戊己庚
    // (3 pieces): 丁 gives 甲乙丙丁.
    let words = ["甲乙丙丁", "乙丙", "戊己庚", "丁戊己庚"];
    let text = ["甲", "乙", "丙", "丁", "戊", "己", "庚"];
    assert_eq!(split_of(&han_window(&text, 3), &words).0, Some(0..4));
    // Backward takes 生物化学, not the shorter 化学 ending at the same
    // unit: 研究|生物化学 (2 pieces) beats forward 研究生|物化|学 (3).
    let words = ["研究", "研究生", "生物", "生物化学", "化学", "物化"];
    let text = ["研", "究", "生", "物", "化", "学"];
    assert_eq!(split_of(&han_window(&text, 3), &words).0, Some(2..6));
}

#[test]
fn split_local_comparison_ignores_distant_text() {
    // 研究生命 followed by 起源: forward overall 在|研究生|命|起源 (4
    // pieces) is shorter than backward 在|研究|生命|起源 (4 pieces, tied
    // overall on pieces and singles: forward 2 singles 在/命, backward 1
    // single 在). Globally backward would win anyway; the local stretch
    // 1..5 around 生 is 研究生|命 (1 single) against 研究|生命 (0 singles),
    // so 生 gives 生命, while 研究生 (forward's choice) never wins there.
    let words = ["研究", "研究生", "生命", "起源"];
    let text = ["在", "研", "究", "生", "命", "起", "源"];
    assert_eq!(split_of(&han_window(&text, 3), &words).0, Some(3..5), "生 gives 生命");
    assert_eq!(split_of(&han_window(&text, 1), &words).0, Some(1..3), "研 gives 研究");
    assert_eq!(split_of(&han_window(&text, 4), &words).0, Some(3..5), "命 gives 生命");
}

#[test]
fn split_gate_stops_after_the_covering_spans_when_none_is_a_word() {
    // A dictionary without any covering word: only the gate's covering
    // spans (starting at most 7 before the anchor) are probed.
    let text = ["他", "在", "研", "究", "生", "命", "的", "起", "源"];
    let window = han_window(&text, 4);
    let (span, probed) = split_of(&window, &["无关"]);
    assert_eq!(span, None);
    // Covering spans: starts 0..=4 (anchor 4, SPLIT_BEFORE 7 reaches 0),
    // ending after the anchor, 2 to 8 units long, inside the window.
    let mut expected = Vec::new();
    for start in 0..=4 {
        for end in 5.max(start + 2)..=9.min(start + 8) {
            expected.push(text[start..end].concat());
        }
    }
    assert_eq!(probed.len(), expected.len(), "{probed:?}");
    assert!(probed.iter().all(|p| expected.contains(p)), "{probed:?}");
}

#[test]
fn split_gate_breaks_on_the_first_covering_word() {
    // The whole 8-unit window is a word, and it is the gate's first probe
    // (starting at 0, covering the anchor at 7): both splits reuse it from
    // the memo, so nothing else is probed.
    let text = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛"];
    let whole: String = text.concat();
    let (span, probed) = split_of(&han_window(&text, 7), &[&whole]);
    assert_eq!(span, Some(0..8));
    assert_eq!(probed, vec![whole]);
}

#[test]
fn split_press_left_on_a_single_unit_returns_none() {
    // 研究生 covers 究, so the gate passes, but both directions split
    // 在研|究|生命 and leave 究 on a single unit, so none.
    let window = han_window(&["在", "研", "究", "生", "命"], 2);
    assert_eq!(split_of(&window, &["在研", "研究生", "生命"]).0, None);
}

#[test]
fn split_window_with_kana_returns_none_without_probing() {
    let window = han_window(&["研", "究", "は", "し"], 0);
    let (span, probed) = split_of(&window, &["研究", "はし"]);
    assert_eq!(span, None);
    assert!(probed.is_empty(), "{probed:?}");
}
