//! OPDS catalogues: browse, search and download books without a cable.
//! `url` resolves the relative hrefs catalogues serve, `opensearch`
//! holds search templates; the feed model, parsers, client, storage,
//! screens and downloads land in the phases that follow.
pub mod opensearch;
pub mod url;
