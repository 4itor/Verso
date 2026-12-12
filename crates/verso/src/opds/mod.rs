//! OPDS catalogues: browse, search and download books without a cable.
//! `url` resolves the relative hrefs catalogues serve, `opensearch`
//! holds search templates, `feed` is the model both parsers fill and
//! `atom` parses OPDS 1 feeds into it; the client, storage, screens
//! and downloads land in the phases that follow.
pub mod atom;
pub mod feed;
pub mod opensearch;
pub mod url;
