//! OPDS catalogues: browse, search and download books without a cable.
//! `url` resolves the relative hrefs catalogues serve, `opensearch`
//! holds search templates, `feed` is the model both parsers fill,
//! `atom` parses OPDS 1 feeds into it, `json` parses OPDS 2 feeds and
//! chooses between the two, and `client` fetches feeds and books with
//! the catalogue's login; `presets` holds the catalogue presets both
//! editors offer. `downloads` owns the queue and the records linking catalogue
//! entries to library books.
pub mod atom;
pub mod client;
pub mod downloads;
pub mod feed;
pub mod json;
pub mod opensearch;
pub mod presets;
pub mod url;
