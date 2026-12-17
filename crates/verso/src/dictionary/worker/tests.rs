//! Dictionary worker tests: the shared fixture, test dictionaries and
//! client helpers; the groups are in `tests/`.

use super::*;
use crate::dictionary::{WordFormsSource, basename, sibling};
use crate::store::atomic;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::AtomicU64,
    time::{Duration, Instant},
};

mod catalog;
mod client;
mod compound;
mod hunspell;
mod longest;
mod publication;
mod russian;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    store: Store,
    worker: Worker,
    wake: mpsc::Receiver<()>,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "verso-dictionary-worker-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        // Real path, so expected external IDs match where temp is a link.
        let root = fs::canonicalize(root).unwrap();
        let store = Store::at(root.clone());
        // Native-only unless a test configures folders (Kindle defaults off).
        store.save_dictionary_folders(&[]).unwrap();
        let (worker, wake) = Self::worker(&store);
        Self { root, store, worker, wake }
    }
    fn worker(store: &Store) -> (Worker, mpsc::Receiver<()>) {
        let (tx, wake) = mpsc::channel();
        let worker = Worker::new(
            store.clone(),
            Waker::new(move || {
                let _ = tx.send(());
            }),
        );
        (worker, wake)
    }
    fn join(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }
    /// Waits for the reply to `id`, returning it and the IDs of any replies
    /// received before it.
    fn reply(&self, id: u64) -> (Reply, Vec<u64>) {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut earlier = Vec::new();
        loop {
            if let Some(reply) = self.worker.receive() {
                if reply.id == id {
                    return (reply, earlier);
                }
                earlier.push(reply.id);
            }
            assert!(Instant::now() < deadline, "no reply to {id}");
            let _ = self.wake.recv_timeout(Duration::from_millis(20));
        }
    }
    fn lookup(&self, query: &str) -> Reply {
        self.complete(self.worker.lookup(query.into(), false))
    }
    /// The finished reply to lookup `id`. A slow search (CI) publishes
    /// progress replies first, with nothing selected yet.
    fn complete(&self, id: u64) -> Reply {
        loop {
            let reply = self.reply(id).0;
            if reply.complete {
                return reply;
            }
        }
    }
    fn catalog(&self) -> Reply {
        self.reply(self.worker.catalog(false)).0
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
/// A valid dictionary at `ifo` defining `word` as `name`'s text.
fn install(ifo: &Path, name: &str, word: &str) {
    fs::create_dir_all(ifo.parent().unwrap()).unwrap();
    install_entries(ifo, name, &[(word, &format!("{name} text"))], &[]);
}
fn install_entries(ifo: &Path, name: &str, entries: &[(&str, &str)], aliases: &[(&str, u32)]) {
    fs::create_dir_all(ifo.parent().unwrap()).unwrap();
    let mut idx = Vec::new();
    let mut data = Vec::new();
    for (word, text) in entries {
        idx.extend_from_slice(word.as_bytes());
        idx.push(0);
        idx.extend_from_slice(&(data.len() as u32).to_be_bytes());
        idx.extend_from_slice(&(text.len() as u32).to_be_bytes());
        data.extend_from_slice(text.as_bytes());
    }
    let base = basename(ifo).unwrap();
    fs::write(sibling(&base, "idx"), &idx).unwrap();
    fs::write(sibling(&base, "dict"), data).unwrap();
    if !aliases.is_empty() {
        let mut syn = Vec::new();
        for (word, ordinal) in aliases {
            syn.extend_from_slice(word.as_bytes());
            syn.push(0);
            syn.extend_from_slice(&ordinal.to_be_bytes());
        }
        fs::write(sibling(&base, "syn"), syn).unwrap();
    }
    fs::write(ifo, format!(
        "StarDict's dict ifo file\nversion=3.0.0\nbookname={name}\nwordcount={}\nsynwordcount={}\nidxfilesize={}\nsametypesequence=m\n",
        entries.len(), aliases.len(), idx.len())).unwrap();
}

fn names(reply: &Reply) -> Vec<&str> {
    reply.dictionaries.iter().map(|d| d.name.as_str()).collect()
}

fn inner(f: &Fixture) -> Inner {
    let mut inner = Inner {
        store: f.store.clone(),
        prefs_path: f.store.dictionary_preferences(),
        preferences: Preferences::default(),
        folders_seen: 0,
        active_set: DEFAULT.into(),
        catalog: Catalog::default(),
        warnings: Vec::new(),
        fresh: false,
        probes: Default::default(),
        definitions: None,
        save_error: None,
        failed_queries: Default::default(),
        word_forms: WordForms::new(f.store.wordforms_dir(), f.store.hunspell_dir()),
        prefs_error: None,
        logged_problems: Vec::new(),
    };
    assert!(inner.discover(&|| true));
    inner
}

fn wait_client(worker: &Worker, id: u64) -> Reply {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(reply) = worker.receive() {
            assert_eq!(reply.id, id);
            return reply;
        }
        assert!(Instant::now() < deadline, "no client reply to {id}");
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn edit(worker: &Worker, edit: Edit) -> Reply {
    let reply = wait_client(worker, worker.edit(edit));
    assert!(reply.change_error.is_none(), "{:?}", reply.change_error);
    assert!(reply.save_error.is_none(), "{:?}", reply.save_error);
    reply
}
fn set(worker: &Worker, id: &str, language: &str, dictionary: &str) {
    edit(worker, Edit::Create { id: id.into(), name: id.into() });
    edit(worker, Edit::Languages { set: id.into(), languages: vec![language.into()] });
    edit(worker, Edit::Disabled { set: id.into(), dictionary: dictionary.into(), disabled: false });
}

const RUSSIAN: &[(&str, &[&str])] = &[
    ("кошки", &["кошка"]),
    ("кошка", &["кошка"]),
    ("прочитана", &["прочитанный", "прочитать"]),
    ("стали", &["сталь", "стать", "стальной", "стая"]),
    ("книги", &["книга"]),
];
fn russian_pack(f: &Fixture) {
    forms::write_pack(&f.store.wordforms_dir().join("ru.vwf"), "ru", RUSSIAN);
}
/// The headwords and the base-form count of a definition.
fn definition(reply: &Reply) -> (Vec<&str>, Option<usize>) {
    let Some(State::Definition { entries, base_forms }) = &reply.state else {
        panic!("no definition: {:?}", reply.state)
    };
    (entries.iter().map(|e| e.headword.as_str()).collect(), base_forms.as_ref().map(|b| b.count))
}
fn lookup_book(f: &Fixture, query: &str, book_set: Option<&str>, language: &str) -> Reply {
    let selection = Selection { book_set: book_set.map(str::to_owned), language: language.into() };
    let id = f.worker.lookup_in(query.into(), false, selection);
    loop {
        let reply = f.reply(id).0;
        if reply.complete {
            return reply;
        }
    }
}
