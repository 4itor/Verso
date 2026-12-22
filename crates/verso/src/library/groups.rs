//! Virtual folders built from book metadata: Authors, Series and Genres.
//! (All books, the other view of [`Browse`], has no groups: it lists every
//! book of [`members`].)
//! The library worker builds them beside [`Collections`] once per index
//! revision and ships them in `worker::Snapshot`, so the screen never folds or
//! parses names while drawing. Status groups need reading states, which live
//! in the screen: it builds them with [`Groups::status`] once every state is
//! loaded, and again when one changes.
//!
//! Each view is a list of [`Group`]s in name order. Only books in
//! [`Collections`] (available, beneath a library folder) are grouped.
//!
//! - **Authors** meet on the folded name in "First Last" order, so
//!   `Le Guin, Ursula K.` and `Ursula K. Le Guin` are one author. A group shows
//!   its most common sort name (`file-as`, or a name written "Last, First"),
//!   else its most common name, ordered by the surname. Records read before
//!   `creators` existed count their `authors` string as one creator. Books
//!   without one (calibre's `Unknown` included) are in **Unknown author**,
//!   last. A `file-as` that may be another author's (calibre's joint or copied
//!   sort names) is used only for the name it spells.
//! - **Series** meet on the folded series name and show its most common
//!   spelling; their books are in series order. Books without a series name
//!   go in **Standalones**, last, in the reader’s chosen sort order.
//! - **Genres** come from `genres::subject`, folded once per distinct
//!   subject; a genre with one book is left out.
//!
//! Inside an author or a genre, a series with two or more of the group's books
//! becomes a sub-folder in [`Group::series`]; the other books stay loose.

use std::collections::HashMap;

use super::collections::Collections;
use super::genres;
use super::search::fold;
use super::sort::{Natural, Position, parse_number};
use super::{Book, LibraryIndex, squash};

/// calibre's placeholder for a missing author or sort name.
const CALIBRE_UNKNOWN: &str = "unknown";

/// What Library browses: its folders, or the groups of one view. Saved in
/// `library-navigation.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Browse {
    #[default]
    Folders,
    /// Every library book in one list, without folders or groups.
    Books,
    Authors,
    Series,
    Genres,
    Status,
}
impl Browse {
    pub const ALL: [Browse; 6] =
        [Browse::Folders, Browse::Books, Browse::Authors, Browse::Series, Browse::Genres, Browse::Status];
    /// Its part of a place (`collections::group_place`), which
    /// `library-navigation.json` saves: never change one. Screens show
    /// `format::browse_label`.
    pub fn place_key(self) -> &'static str {
        match self {
            Browse::Folders => "Folders",
            Browse::Books => "All books",
            Browse::Authors => "Authors",
            Browse::Series => "Series",
            Browse::Genres => "Genres",
            Browse::Status => "Status",
        }
    }
}

/// One virtual folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    /// What books meet on; empty for Unknown author and Standalones.
    pub key: String,
    /// The name shown, from the books; empty where the screen words it
    /// (`format::group_display_name`): Unknown author, Standalones and Status.
    pub name: String,
    /// The text the group sorts by, for the Go to page slider's letters:
    /// an author's surname first, a series or genre's name, empty for
    /// Unknown author, Standalones and Status.
    pub sort: String,
    /// Where the group goes among its view's groups.
    pub order: Natural,
    /// Positions in the index of the books not in a sub-folder: in index
    /// order for authors, genres and Standalones, in series order for series.
    pub books: Vec<usize>,
    /// Series sub-folders, by name; only in authors and genres.
    pub series: Vec<Group>,
}
impl Group {
    /// Every book in the group: the loose ones, then each sub-folder's.
    pub fn all_books(&self) -> impl Iterator<Item = usize> + '_ {
        self.books.iter().chain(self.series.iter().flat_map(|s| &s.books)).copied()
    }
}

/// Every metadata view of one index.
#[derive(Debug, Default)]
pub struct Groups {
    pub authors: Vec<Group>,
    pub series: Vec<Group>,
    pub genres: Vec<Group>,
    /// Filled only by the screen, from reading states.
    pub status: Vec<Group>,
}

/// Where a book stands, for the Status view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingStatus {
    Reading,
    Unread,
    Finished,
    DidNotFinish,
}
impl ReadingStatus {
    /// In the view's order.
    pub const ALL: [ReadingStatus; 4] =
        [ReadingStatus::Reading, ReadingStatus::Unread, ReadingStatus::Finished, ReadingStatus::DidNotFinish];
    /// Reading: opened and not finished or did-not-finish, or re-read; Unread: never opened.
    pub fn of(state: &crate::store::BookState) -> Self {
        if state.done() {
            ReadingStatus::Finished
        } else if state.did_not_finish {
            ReadingStatus::DidNotFinish
        } else if state.finished || !state.position.0.is_empty() || state.last_opened > 0 {
            ReadingStatus::Reading
        } else {
            ReadingStatus::Unread
        }
    }
    /// Its Status group's key, which `library-navigation.json` saves
    /// (`Navigation::group`): never change one.
    pub fn key(self) -> &'static str {
        match self {
            ReadingStatus::Reading => "reading",
            ReadingStatus::Unread => "unread",
            ReadingStatus::Finished => "finished",
            ReadingStatus::DidNotFinish => "did-not-finish",
        }
    }
    /// The status whose group has `key`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The books [`Groups`] covers, as index positions in index order: those in
/// [`Collections`].
pub fn members(collections: &Collections) -> Vec<usize> {
    let mut members: Vec<usize> = collections.folders.values().flat_map(|f| &f.indices).copied().collect();
    members.sort_unstable();
    members.dedup();
    members
}

/// Counts spellings, to show the most common one.
#[derive(Default)]
struct Spellings(Vec<(String, usize)>);
impl Spellings {
    fn add(&mut self, spelling: &str) {
        match self.0.iter_mut().find(|(s, _)| s == spelling) {
            Some((_, n)) => *n += 1,
            None => self.0.push((spelling.to_owned(), 1)),
        }
    }
    /// The most common; ties go to the first in text order, so the result
    /// doesn't depend on the order of the index.
    fn best(&self) -> Option<&str> {
        self.0.iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|(s, _)| s.as_str())
    }
}

/// A group being built: its books and the spellings they give it.
#[derive(Default)]
struct Bucket {
    names: Spellings,
    sorts: Spellings,
    books: Vec<usize>,
}

/// Buckets in first-seen order, found by key.
#[derive(Default)]
struct Buckets {
    keys: HashMap<String, usize>,
    list: Vec<(String, Bucket)>,
}
impl Buckets {
    fn get(&mut self, key: &str) -> &mut Bucket {
        let i = *self.keys.entry(key.to_owned()).or_insert_with(|| {
            self.list.push((key.to_owned(), Bucket::default()));
            self.list.len() - 1
        });
        &mut self.list[i].1
    }
}

/// A book's series: its key, and its place for series order.
struct Series {
    key: String,
    place: (bool, Position, Natural),
}

impl Groups {
    /// The groups `browse` lists; none for Folders and All books.
    pub fn view(&self, browse: Browse) -> &[Group] {
        match browse {
            Browse::Folders | Browse::Books => &[],
            Browse::Authors => &self.authors,
            Browse::Series => &self.series,
            Browse::Genres => &self.genres,
            Browse::Status => &self.status,
        }
    }
    /// The group `key` of `browse`, or its series sub-folder `series`.
    pub fn find(&self, browse: Browse, key: &str, series: Option<&str>) -> Option<&Group> {
        let group = self.view(browse).iter().find(|g| g.key == key)?;
        match series {
            Some(series) => group.series.iter().find(|s| s.key == series),
            None => Some(group),
        }
    }
    /// The Status groups of `members` (see [`members`]), in the view's order,
    /// leaving out empty ones; books in index order.
    pub fn status(members: &[usize], mut status_of: impl FnMut(usize) -> ReadingStatus) -> Vec<Group> {
        let mut books: [Vec<usize>; 4] = Default::default();
        for &i in members {
            books[status_of(i) as usize].push(i);
        }
        ReadingStatus::ALL
            .into_iter()
            .zip(books)
            .filter(|(_, books)| !books.is_empty())
            .map(|(status, books)| Group {
                key: status.key().to_owned(),
                name: String::new(),
                sort: String::new(),
                order: Natural::default(),
                books,
                series: Vec::new(),
            })
            .collect()
    }
    pub fn build(index: &LibraryIndex, collections: &Collections) -> Self {
        let members = members(collections);
        let books = &index.books;

        // Series first: authors and genres reuse their names and order.
        let mut series: HashMap<usize, Series> = HashMap::new();
        let mut by_series = Buckets::default();
        let mut standalones = Vec::new();
        // Folding is most of the work, and names repeat: fold each once.
        let mut folded: HashMap<&str, String> = HashMap::new();
        for &i in &members {
            let m = &books[i].metadata;
            let name = m.series.trim();
            let key = folded.entry(name).or_insert_with(|| squash(&fold(name))).clone();
            if key.is_empty() {
                standalones.push(i);
                continue;
            }
            let number = parse_number(&m.series_index);
            let place = (number.is_none(), number.unwrap_or_default(), Natural::new(&m.title));
            let bucket = by_series.get(&key);
            bucket.names.add(name);
            bucket.books.push(i);
            series.insert(i, Series { key, place });
        }
        let in_order = |list: &mut Vec<usize>| {
            list.sort_by(|a, b| series[a].place.cmp(&series[b].place).then_with(|| books[*a].path.cmp(&books[*b].path)))
        };
        let series_names: HashMap<String, String> = by_series
            .list
            .iter()
            .map(|(key, b)| (key.clone(), b.names.best().unwrap_or_default().to_owned()))
            .collect();
        let sub_folders = |list: Vec<usize>| -> (Vec<usize>, Vec<Group>) {
            let mut buckets: HashMap<&str, Vec<usize>> = HashMap::new();
            for &i in &list {
                if let Some(s) = series.get(&i) {
                    buckets.entry(&s.key).or_default().push(i);
                }
            }
            let mut folders: Vec<Group> = buckets
                .into_iter()
                .filter(|(_, books)| books.len() >= 2)
                .map(|(key, mut books)| {
                    in_order(&mut books);
                    let name = series_names[key].clone();
                    Group {
                        key: key.to_owned(),
                        order: Natural::new(&name),
                        sort: name.clone(),
                        name,
                        books,
                        series: Vec::new(),
                    }
                })
                .collect();
            sort_groups(&mut folders);
            let foldered: std::collections::HashSet<&str> = folders.iter().map(|f| f.key.as_str()).collect();
            let loose =
                list.into_iter().filter(|i| series.get(i).is_none_or(|s| !foldered.contains(s.key.as_str()))).collect();
            (loose, folders)
        };

        let mut series_groups: Vec<Group> = by_series
            .list
            .into_iter()
            .map(|(key, mut bucket)| {
                in_order(&mut bucket.books);
                let name = series_names[key.as_str()].clone();
                Group {
                    order: Natural::new(&name),
                    sort: name.clone(),
                    name,
                    key,
                    books: bucket.books,
                    series: Vec::new(),
                }
            })
            .collect();
        sort_groups(&mut series_groups);
        if !standalones.is_empty() {
            series_groups.push(Group { books: standalones, ..Group::default() });
        }

        let mut by_author = Buckets::default();
        let mut author_keys: HashMap<&str, String> = HashMap::new();
        for &i in &members {
            let mut seen: Vec<String> = Vec::new();
            let creators = creators(&books[i]);
            let alone = creators.len() == 1;
            for (name, sort) in creators {
                let sort = own_sort(name, sort, alone);
                let key = author_keys.entry(name).or_insert_with(|| author_key(name)).clone();
                if key.is_empty() || seen.contains(&key) {
                    continue;
                }
                let bucket = by_author.get(&key);
                bucket.names.add(name);
                if !sort.is_empty() {
                    bucket.sorts.add(sort);
                } else if name.contains(',') {
                    bucket.sorts.add(name);
                }
                bucket.books.push(i);
                seen.push(key);
            }
            if seen.is_empty() {
                by_author.get("").books.push(i);
            }
        }
        let mut authors: Vec<Group> = by_author
            .list
            .into_iter()
            .map(|(key, bucket)| {
                let (name, sort, order) = if key.is_empty() {
                    (String::new(), String::new(), Natural::default())
                } else if let Some(sort) = bucket.sorts.best() {
                    (sort.to_owned(), sort.to_owned(), Natural::new(sort))
                } else {
                    let name = bucket.names.best().unwrap_or_default().to_owned();
                    let sort = surname_first(&name);
                    let order = Natural::new(&sort);
                    (name, sort, order)
                };
                let (books, series) = sub_folders(bucket.books);
                Group { key, name, sort, order, books, series }
            })
            .collect();
        sort_groups(&mut authors);
        // Unknown author goes last.
        if let Some(unknown) = authors.iter().position(|g| g.key.is_empty()) {
            let unknown = authors.remove(unknown);
            authors.push(unknown);
        }

        let mut by_genre = Buckets::default();
        let mut subjects: HashMap<&str, Vec<genres::Genre>> = HashMap::new();
        for &i in &members {
            for subject in &books[i].metadata.subjects {
                subjects.entry(subject).or_insert_with(|| genres::subject(subject));
            }
            let each = books[i].metadata.subjects.iter().map(|s| subjects[s.as_str()].as_slice());
            for genre in genres::merge(each) {
                let bucket = by_genre.get(&genre.key);
                bucket.names.add(&genre.name);
                bucket.books.push(i);
            }
        }
        let mut genre_groups: Vec<Group> = by_genre
            .list
            .into_iter()
            // A genre with one book is mostly a leftover of messy tags.
            .filter(|(_, bucket)| bucket.books.len() >= 2)
            .map(|(key, bucket)| {
                let name = bucket.names.best().unwrap_or_default().to_owned();
                let (books, series) = sub_folders(bucket.books);
                Group { key, order: Natural::new(&name), sort: name.clone(), name, books, series }
            })
            .collect();
        sort_groups(&mut genre_groups);

        Self { authors, series: series_groups, genres: genre_groups, status: Vec::new() }
    }
}

fn sort_groups(groups: &mut [Group]) {
    groups.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.key.cmp(&b.key)));
}

/// A book's authors as (name, sort name). A record from before `creators`
/// counts its `authors` string as one creator. calibre writes `Unknown` for
/// an author it doesn't have, and some tools end a name with `;`.
fn creators(book: &Book) -> Vec<(&str, &str)> {
    let m = &book.metadata;
    let mut creators = if m.creators.is_empty() {
        vec![(m.authors.as_str(), m.author_sort.as_str())]
    } else {
        m.creators.iter().map(|c| (c.name.as_str(), c.sort.as_str())).collect()
    };
    for (name, sort) in &mut creators {
        *name = name.trim().trim_end_matches(';').trim_end();
        *sort = sort.trim();
    }
    creators.retain(|(name, _)| !name.is_empty() && !name.eq_ignore_ascii_case(CALIBRE_UNKNOWN));
    creators
}

/// The part of the `file-as` `sort` that belongs to `name`, else nothing.
/// calibre gives co-authors the book's joint sort name (`A, B & C, D`) or the
/// first author's, which must not rename them. A book's only author keeps any
/// single sort name, as it may be spelled another way (a transliteration);
/// otherwise a part must have the name's words.
fn own_sort<'a>(name: &str, sort: &'a str, alone: bool) -> &'a str {
    if sort.eq_ignore_ascii_case(CALIBRE_UNKNOWN) {
        return "";
    }
    if alone && !sort.contains(" & ") {
        return sort;
    }
    let words = |text: &str| {
        let text = fold(text).replace(['.', ','], " ");
        let mut words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        words.sort_unstable();
        words
    };
    let name = words(name);
    sort.split(" & ").map(str::trim).find(|part| words(part) == name).unwrap_or_default()
}

/// The folded name in "First Last" order, without full stops, so
/// `Le Guin, Ursula K.` and `Ursula K Le Guin` meet.
fn author_key(name: &str) -> String {
    let name = match name.split_once(',') {
        Some((last, first)) if !first.trim().is_empty() => format!("{first} {last}"),
        _ => name.to_owned(),
    };
    squash(&fold(&name).replace('.', " "))
}

/// `Ursula K. Le Guin` → `Guin Ursula K. Le`: the last word first, to order
/// an author without a sort name by surname.
fn surname_first(name: &str) -> String {
    match name.trim().rsplit_once(' ') {
        Some((first, last)) => format!("{last} {first}"),
        None => name.to_owned(),
    }
}

/// Explicit opt-in diagnostic (`VERSO_GROUPS_BENCH=1`): builds the groups of a
/// generated library of `books` books, as `search::benchmark` times search.
/// Emits aggregate timings only.
pub fn benchmark(books: usize) -> serde_json::Value {
    use std::time::Instant;
    let index = generated(books);
    let roots = [std::path::PathBuf::from("/books")];
    let collections = Collections::from_index(&index, &roots);
    let mut times = Vec::new();
    let mut groups = Groups::default();
    for _ in 0..16 {
        let started = Instant::now();
        groups = Groups::build(&index, &collections);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    serde_json::json!({
        "books": index.books.len(),
        "authors": groups.authors.len(), "series": groups.series.len(), "genres": groups.genres.len(),
        "build_p50_ms": times[times.len() / 2], "build_max_ms": times[times.len() - 1],
    })
}

/// A library like a real one: authors with several books, name forms that
/// differ, series, several authors on some books, and messy subjects.
fn generated(books: usize) -> LibraryIndex {
    const FIRST: [&str; 12] =
        ["Ursula", "Brandon", "Terry", "Robin", "Iain", "Ann", "Octavia", "Николай", "Mary", "Gene", "Jo", "Ken"];
    const LAST: [&str; 20] = [
        "Le Guin",
        "Sanderson",
        "Pratchett",
        "Hobb",
        "Banks",
        "Leckie",
        "Butler",
        "Кун",
        "Shelley",
        "Wolfe",
        "Walton",
        "Liu",
        "Jemisin",
        "Wells",
        "Herbert",
        "Tolkien",
        "Christie",
        "Sayers",
        "Doyle",
        "Bradbury",
    ];
    const SUBJECTS: [&str; 12] = [
        "Fiction / Fantasy / Epic",
        "Science fiction",
        "FIC009030",
        "Horror tales",
        "sf_space",
        "England--Fiction",
        "Retail",
        "Thrillers",
        "Fiction - Mystery & Detective",
        "fantasy",
        "History / Europe",
        "Epub3",
    ];
    let mut index = LibraryIndex::default();
    for i in 0..books {
        let mut book = Book {
            path: format!("/books/{}/{i}.epub", i % 97).into(),
            id: i.to_string(),
            annotation_id: i.to_string(),
            legacy_id: i.to_string(),
            fingerprint: i.to_string(),
            fingerprint_attempted: true,
            stamp: Default::default(),
            metadata: super::Metadata { title: format!("Title {i}"), ..Default::default() },
            error: None,
            cover: super::Cover::Pending,
            available: true,
            metadata_pending: false,
            drm_protected: false,
        };
        let author = i % 240;
        let (first, last) = (FIRST[author % FIRST.len()], LAST[author / FIRST.len()]);
        let m = &mut book.metadata;
        m.creators = vec![super::Creator {
            name: if i % 3 == 0 { format!("{last}, {first}") } else { format!("{first} {last}") },
            sort: if i % 2 == 0 { format!("{last}, {first}") } else { String::new() },
        }];
        if i % 10 == 0 {
            m.creators.push(super::Creator { name: format!("{} {}", FIRST[i % 7], LAST[i % 11]), sort: String::new() });
        }
        m.authors = m.creators.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ");
        if i % 4 != 0 {
            m.series = format!("Saga {}", i % 600);
            m.series_index = (i / 600).to_string();
        }
        m.subjects = (0..i % 4).map(|k| SUBJECTS[(i + k * 5) % SUBJECTS.len()].to_owned()).collect();
        index.books.push(book);
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Creator;
    use crate::library::selection_tests::book;

    /// A book's creators (name, sort), series, series number and subjects.
    type Spec<'a> = (&'a [(&'a str, &'a str)], &'a str, &'a str, &'a [&'a str]);

    fn library(specs: &[Spec]) -> (LibraryIndex, Groups) {
        let books = specs
            .iter()
            .enumerate()
            .map(|(i, (creators, series, number, subjects))| {
                let mut b = book(i);
                b.metadata.creators = creators
                    .iter()
                    .map(|(name, sort)| Creator { name: name.to_string(), sort: sort.to_string() })
                    .collect();
                (b.metadata.series, b.metadata.series_index) = (series.to_string(), number.to_string());
                b.metadata.subjects = subjects.iter().map(|s| s.to_string()).collect();
                b
            })
            .collect();
        let index = LibraryIndex { books, ..Default::default() };
        let groups = Groups::build(&index, &Collections::from_index(&index, &["/books".into()]));
        (index, groups)
    }
    fn names(groups: &[Group]) -> Vec<&str> {
        groups.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn author_name_forms_meet_and_each_author_gets_a_shared_book() {
        let (_, groups) = library(&[
            (&[("Ursula K. Le Guin", "")], "", "", &[]),
            (&[("Le Guin, Ursula K.", "")], "", "", &[]),
            (&[("Ursula K Le Guin", "Le Guin, Ursula K.")], "", "", &[]),
            (&[("Neil Gaiman", "Gaiman, Neil"), ("Terry Pratchett", "")], "", "", &[]),
            (&[], "", "", &[]),
            (&[("Terry Pratchett", "")], "", "", &[]),
        ]);
        assert_eq!(names(&groups.authors), ["Gaiman, Neil", "Le Guin, Ursula K.", "Terry Pratchett", ""]);
        let books: Vec<Vec<usize>> = groups.authors.iter().map(|g| g.books.clone()).collect();
        assert_eq!(books, [vec![3], vec![0, 1, 2], vec![3, 5], vec![4]]);
    }

    #[test]
    fn calibres_joint_copied_and_unknown_sort_names_rename_nobody() {
        let joint = "King, Stephen & King, Owen";
        let (_, groups) = library(&[
            (&[("Stephen King", joint), ("Owen King", joint)], "", "", &[]),
            (&[("Yochai Benkler", "Benkler, Yochai"), ("Robert Faris", "Benkler, Yochai")], "", "", &[]),
            (&[("Gwynne, John;", "Unknown")], "", "", &[]),
            (&[("Фёдор Достоевский", "Dostoevsky, Fyodor")], "", "", &[]),
            (&[("Unknown", "")], "", "", &[]),
        ]);
        let expected = [
            "Benkler, Yochai",
            "Dostoevsky, Fyodor",
            "Robert Faris",
            "Gwynne, John",
            "King, Owen",
            "King, Stephen",
            "",
        ];
        assert_eq!(names(&groups.authors), expected);
    }

    #[test]
    fn an_old_record_counts_its_authors_as_one_creator() {
        let mut old = book(0);
        (old.metadata.authors, old.metadata.author_sort) = ("Brandon Sanderson".into(), "Sanderson, Brandon".into());
        let index = LibraryIndex { books: vec![old], ..Default::default() };
        let groups = Groups::build(&index, &Collections::from_index(&index, &["/books".into()]));
        assert_eq!(names(&groups.authors), ["Sanderson, Brandon"]);
    }

    #[test]
    fn series_become_sub_folders_from_two_books_in_series_order() {
        let (_, groups) = library(&[
            (&[("Robin Hobb", "")], "Farseer", "2", &["Fantasy"]),
            (&[("Robin Hobb", "")], "Liveship", "1", &["Fantasy"]),
            (&[("Robin Hobb", "")], "farseer", "1", &["Fantasy"]),
            (&[("Robin Hobb", "")], "", "", &[]),
            (&[("Robin Hobb", "")], "Farseer", "", &[]),
        ]);
        let hobb = &groups.authors[0];
        assert_eq!(names(&hobb.series), ["Farseer"]);
        assert_eq!(hobb.series[0].books, [2, 0, 4], "numbered first, in series order");
        assert_eq!(hobb.books, [1, 3], "a lone series book stays loose");
        assert_eq!(hobb.all_books().count(), 5);
        assert_eq!(names(&groups.series), ["Farseer", "Liveship", ""]);
        assert_eq!(groups.series[2].books, [3]);
        let fantasy = &groups.genres[0];
        assert_eq!((names(&fantasy.series), fantasy.books.as_slice()), (vec!["Farseer"], &[1][..]));
    }

    #[test]
    fn one_book_genres_are_hidden() {
        let (_, groups) = library(&[
            (&[], "", "", &["Horror", "Poetry"]),
            (&[], "", "", &["horror tales"]),
            (&[], "", "", &["Retail"]),
        ]);
        assert_eq!(names(&groups.genres), ["Horror"]);
        assert_eq!(groups.genres[0].books, [0, 1]);
    }

    #[test]
    fn each_reading_state_lands_in_its_status_group() {
        use crate::store::BookState;
        let opened =
            BookState { position: crate::document::Position("p".into()), last_opened: 5, ..Default::default() };
        let finished = BookState { finished: true, ..opened.clone() };
        let dnf = BookState { did_not_finish: true, ..opened.clone() };
        let states = [
            BookState::default(),
            opened.clone(),
            finished.clone(),
            BookState { rereading: true, ..finished.clone() },
            BookState { finished: true, ..Default::default() },
            BookState { last_opened: 3, ..Default::default() },
            dnf,
        ];
        let groups = Groups::status(&[0, 1, 2, 3, 4, 5, 6], |i| ReadingStatus::of(&states[i]));
        let shown: Vec<(&str, &[usize])> = groups.iter().map(|g| (g.key.as_str(), g.books.as_slice())).collect();
        let expected: [(&str, &[usize]); 4] =
            [("reading", &[1, 3, 5]), ("unread", &[0]), ("finished", &[2, 4]), ("did-not-finish", &[6])];
        assert_eq!(
            shown, expected,
            "re-reading is Reading; marked finished unopened is Finished; DNF has its own group"
        );
        let keys: Vec<String> = Groups::status(&[0], |_| ReadingStatus::Unread).into_iter().map(|g| g.key).collect();
        assert_eq!(keys, ["unread"], "empty groups left out");
    }
}
