//! OPDS catalogues: browse, search and download books without a cable.
//! `url` resolves the relative hrefs catalogues serve, `opensearch`
//! holds search templates, `feed` is the model both parsers fill,
//! `atom` parses OPDS 1 feeds into it and `client` fetches feeds and
//! books with the catalogue's login; storage, screens and downloads
//! land in the phases that follow.
pub mod atom;
pub mod client;
pub mod downloads;
pub mod feed;
pub mod opensearch;
pub mod url;
