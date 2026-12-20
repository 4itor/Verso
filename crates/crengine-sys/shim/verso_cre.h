/* A small C interface over crengine's C++ API, so Rust can call it without
 * C++ bindings. Every function catches C++ exceptions; none ever throws.
 * Not thread-safe: use crengine from one thread at a time. */
#ifndef VERSO_CRE_H
#define VERSO_CRE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VersoCreDoc VersoCreDoc;
typedef struct VersoCreRect { int left, top, right, bottom; } VersoCreRect;
/* Text settings for verso_cre_typography. Booleans are 0 or 1. */
typedef struct VersoCreTypography {
    const char *face;
    int px;
    /* Line height, percent of the font's. */
    int line_spacing;
    int margin, top, bottom;
    /* 0 the book's, 1 left (keeps center/right), 2 justify (keeps center/right). */
    int alignment;
    /* The book's own fonts instead of `face`. */
    int publisher;
    /* CSS weight of regular text (400); bold text moves with it. */
    int weight;
    /* 1: two crengine pages side by side, counted as one page (screen); 0: one. */
    int two_pages;
    /* crengine's glyph gamma table (15 = none, higher is darker). Only
     * redraws: the layout doesn't change. */
    int gamma_index;
    /* Width of spaces, percent of the font's. */
    int word_spacing;
    /* 0 the book's, 1 indented without gaps, 2 gaps without indent. */
    int paragraphs;
    /* With paragraphs 2 and 3, the gap after a paragraph in percent of an em. */
    int paragraph_spacing;
    int hyphenate;
    /* The book's own CSS. */
    int book_styles;
    /* The margins and padding the book's CSS puts on body. */
    int book_margins;
    int book_line_spacing;
    /* A page's last text line may hang the blank bottom of its line spacing
     * into the bottom margin, when that fits one more line, and the book's
     * CSS orphans and widows don't hold lines back. */
    int text_to_footer;
} VersoCreTypography;

typedef struct VersoCrePageInfo {
    int page;
    int progress;
    long long text_offset;
    int has_images;
    int position_len;
    int link_rects;
    int image_rects;
} VersoCrePageInfo;

/* Resolve a word (0; a grapheme cluster in scripts written without spaces),
 * extend geometry (1; to the word or cluster at the point), extract a full
 * range and clipped geometry (2), or geometry only (3).
 * Explicitly visits page, even after speculative rendering. Stores a snapshot
 * until the next call. Returns 1 for a selection, 0 for no text, -1 on error. */
int verso_cre_select(VersoCreDoc *doc, int page, int mode, int x, int y,
                     const char *start, const char *end);
enum {
    VERSO_CRE_SELECTION_START = 0,
    VERSO_CRE_SELECTION_END = 1,
    VERSO_CRE_SELECTION_TEXT = 2,
    VERSO_CRE_SELECTION_ENDPOINTS = 3,
    VERSO_CRE_SELECTION_PAGE = 4,
};
/* Snapshot fields: 0=start, 1=exclusive end, 2=plain text,
 * 3=endpoint bits (start visible=1, end visible=2, start character laid out
 * right to left=4, end's last character right to left=8), 4=start page. */
int verso_cre_selection_text(VersoCreDoc *doc, int field, char *buf, int len);
/* The last selection's start text offset, or -1 until the text offsets are
 * collected (a select never collects them itself). */
long long verso_cre_selection_offset(VersoCreDoc *doc);
/* A word select's (0) lookup context: the selected unit and those beside it
 * in its paragraph, in reading order. Units are grapheme clusters in scripts
 * written without spaces (Han, kana, Thai, Lao, Khmer, Myanmar), where the
 * select takes one cluster, up to 7 before and 7 after, stopping at
 * anything but such letters; otherwise words, up to 2 before and 3 after in
 * the same clause (only spaces between them), at most 96 bytes with one
 * space between words. Crosses inline ruby and leaves out furigana. Returns
 * the unit count (0 after other selects), and sets anchor to the selected
 * unit's index and spaced to 1 for words. */
int verso_cre_selection_context(VersoCreDoc *doc, int *anchor, int *spaced);
/* A context unit's field: 0=start, 1=exclusive end, 2=text (soft hyphens
 * removed), like verso_cre_selection_text. */
int verso_cre_selection_unit(VersoCreDoc *doc, int index, int field, char *buf, int len);
/* Returns total count, copies at most capacity screen rectangles. */
int verso_cre_selection_rects(VersoCreDoc *doc, VersoCreRect *rects, int capacity);
/* The text line each selection rectangle covers, for underlines and
 * strikethroughs: its baseline (window y; -1 when unknown, such as an
 * initial letter or legacy rendering), and the font's x-height and underline
 * offset below the baseline, in pixels. Only a geometry select (3) has
 * them; otherwise the count is 0. Worked out on the first call after the
 * select, which must come before anything else moves the view. Same order
 * and count as the rectangles; copies at most capacity. */
typedef struct VersoCreLine { int baseline, x_height, underline; } VersoCreLine;
int verso_cre_selection_lines(VersoCreDoc *doc, VersoCreLine *lines, int capacity);

/* Links. List the internal links on page (0-based) for hit-testing taps:
 * the rectangles of each link's text in window coordinates, and each
 * rectangle's link number in links. Call with rects NULL first: it lists
 * the page and returns the rectangle count; then call with buffers to copy
 * at most capacity. Links out of the book are left out. -1 on error. */
int verso_cre_page_links(VersoCreDoc *doc, int page, VersoCreRect *rects, int *links, int capacity);
/* Resolves link number link of page: 1 a footnote (show it in place),
 * 2 another place in the book (jump there), 0 no target, -1 on error.
 * Stores a snapshot until the next call. */
int verso_cre_link(VersoCreDoc *doc, int page, int link);
enum {
    VERSO_CRE_LINK_TARGET = 0,
    VERSO_CRE_LINK_NOTE = 1,
    VERSO_CRE_LINK_LABEL = 2,
    VERSO_CRE_LINK_RULE = 3,
};
/* Snapshot fields: 0=target position, 1=the note as simple HTML (footnotes
 * only), 2=link text without brackets, 3=the rule that decided (for logs). */
int verso_cre_link_text(VersoCreDoc *doc, int field, char *buf, int len);

/* Images: <img>, <image>, <embed>, image <object>s and inline <svg>. List
 * the images drawn on page (0-based), in document order, as window
 * rectangles; rectangle i is image i below. Call with rects NULL first: it
 * lists the page and returns the count; then with a buffer to copy at most
 * capacity. Images without a rectangle on the page are left out. -1 on error. */
int verso_cre_page_images(VersoCreDoc *doc, int page, VersoCreRect *rects, int capacity);
/* Decodes image `image` of page (as verso_cre_page_images lists it) onto
 * opaque white paper, as packed rows of 8-bit gray (channels 1) or RGB
 * (channels 3). Raster images keep their own size, box-averaged down to at
 * most max_pixels; scalable ones (SVG) render at about scalable_pixels (at
 * most max_pixels). Sets *width and *height; with buf NULL that's all, else
 * buf (len bytes) gets the pixels. Returns 0, or -1 when there's no such
 * image, it doesn't decode or len is too short. */
int verso_cre_image_decode(VersoCreDoc *doc, int page, int image, int channels, int max_pixels,
                           int scalable_pixels, int *width, int *height, uint8_t *buf, int len);

/* Book search. Start a literal, case-insensitive search from the beginning,
 * keeping matches that start a word when the query starts with a letter or
 * digit; each step searches whole blocks for about max_ms and keeps only that step's
 * hits. Returns the number of new hits, or -1 on error. */
int verso_cre_search_start(VersoCreDoc *doc, const char *query);
int verso_cre_search_step(VersoCreDoc *doc, int max_ms);
/* 0 = searching, 1 = finished, 2 = stopped at the hit limit.
 * `*searched_pages` counts screens searched. */
int verso_cre_search_state(VersoCreDoc *doc, int *searched_pages);
enum {
    VERSO_CRE_HIT_START = 0,
    VERSO_CRE_HIT_END = 1,
    VERSO_CRE_HIT_BEFORE = 2,
    VERSO_CRE_HIT_MATCH = 3,
    VERSO_CRE_HIT_AFTER = 4,
    VERSO_CRE_HIT_PAGE = 5,
    VERSO_CRE_HIT_OFFSET = 6,
};
/* Hit fields: 0=start, 1=exclusive end, 2=text before, 3=match, 4=text after
 * (UTF-8, returns full length), 5=page number and 6=text offset, both
 * returned directly; the offset is -1 until the text offsets are collected
 * (search never collects them itself). */
int verso_cre_search_hit(VersoCreDoc *doc, int index, int field, char *buf, int len);

/* Where crengine's error messages go, instead of stderr. Call before
 * verso_cre_init. */
void verso_cre_set_logger(void (*logger)(const char *message));

/* Global setup, once per process. `hyph_dir` holds crengine's *.pattern
 * files (may be NULL: no hyphenation). `cache_dir` enables crengine's
 * on-disk document cache (may be NULL). Returns 0 on success. */
int verso_cre_init(const char *hyph_dir, const char *cache_dir, int cache_max_bytes);

/* `word` with a '-' at each break layout may use for `lang` (e.g. "en"),
 * into `buf`. Returns the full length, or -1. */
int verso_cre_hyphenate(const char *lang, const char *word, char *buf, int len);

/* Reads the document cache index again from disk, after another process
 * (Verso's background pre-layout) changed it. Call with no document open
 * that was opened before the other process ran. Returns 0 on success. */
int verso_cre_cache_reload(void);
/* Switches the active document cache directory and size limit. Returns 0 on
 * success. */
int verso_cre_cache_init(const char *cache_dir, int cache_max_bytes);
/* When non-zero, keeps MRU index 0 pinned in the cache index: reserve() never
 * evicts it and other books enter at index 1 instead. Used by pre-layout. */
void verso_cre_cache_keep_top(int keep);
/* Writes the open document's layout and anything else unsaved to its cache
 * file now, as closing it would; closing still saves what changes after.
 * Returns 0 on success (or when crengine doesn't cache the file). */
int verso_cre_save_cache(VersoCreDoc *doc);

/* Makes a font file available to all documents. Returns 0 on success. */
int verso_cre_register_font(const char *path);
/* The faces registered from font file `path`, as text for
   verso_cre_register_font_faces (copied into buf like the other getters).
   Returns the text's length, or -1. */
int verso_cre_describe_font(const char *path, char *buf, int len);
/* Registers faces described by verso_cre_describe_font without opening the
   file. Returns how many, or -1 for a malformed description. */
int verso_cre_register_font_faces(const char *path, const char *description);
/* Hash of every registered font; part of each cached layout's key. */
unsigned int verso_cre_font_list_hash(void);
/* Pipe-separated fallback face names for missing glyphs. Returns 0 if at
   least one face was registered and applied, -1 otherwise. */
int verso_cre_set_fallback_font_faces(const char *faces);
/* Current pipe-separated fallback face string (copied into buf). */
int verso_cre_get_fallback_font_faces(char *buf, int len);

/* A document view of `width` x `height` pixels. NULL on failure. */
VersoCreDoc *verso_cre_new(int width, int height, int dpi);
/* Text shaping (crengine's kerning mode): 1 FreeType kerning, 2 HarfBuzz
   light (default), 3 full HarfBuzz with ligatures. Set before loading. */
void verso_cre_set_shaping(VersoCreDoc *doc, int mode);
/* Glyph hinting: 2 FreeType's autohinter (default), 1 the font's own
   instructions, 0 none. The mode is global, like the gamma: it outlives the
   doc and every later one starts in it. crengine's glyphs are hinted
   vertically only and its widths come from the outlines, so a change redraws
   and does not lay out again. */
void verso_cre_set_hinting(VersoCreDoc *doc, int mode);
void verso_cre_free(VersoCreDoc *doc);

/* Settings. Apply before verso_cre_load where possible: changing them after
 * loading re-lays out the book on the next render/draw. */
int verso_cre_set_stylesheet_file(VersoCreDoc *doc, const char *path);
/* Appends CSS to the base stylesheet so format defaults sit beneath
 * verso_cre_typography overrides. Returns 0 on success. */
int verso_cre_append_stylesheet(VersoCreDoc *doc, const char *css);
void verso_cre_set_font_face(VersoCreDoc *doc, const char *face);
/* After loading, this re-lays out the book and keeps the reading position. */
void verso_cre_set_font_size(VersoCreDoc *doc, int px);
int verso_cre_get_font_size(VersoCreDoc *doc);
void verso_cre_set_margins(VersoCreDoc *doc, int left, int top, int right, int bottom);
void verso_cre_set_line_spacing(VersoCreDoc *doc, int percent);
void verso_cre_set_size(VersoCreDoc *doc, int width, int height);
/* Punctuation hangs into the margin. Doesn't move page breaks. */
void verso_cre_set_hanging_punctuation(VersoCreDoc *doc, int on);

/* Opens a book and picks the hyphenation language from its metadata, else
 * `fallback_lang` (may be NULL or empty), else "en". Returns 0 on success. */
int verso_cre_load(VersoCreDoc *doc, const char *path, const char *fallback_lang);
/* Opens an in-memory UTF-8 HTML document (such as converted Markdown),
 * using `base_dir` to resolve relative resources, `file_name` for document
 * cache identity, and `lang` (falling back to "en") for hyphenation.
 * Returns 0 on success. */
int verso_cre_load_html(VersoCreDoc *doc, const char *html, int html_len,
                        const char *base_dir, const char *file_name, const char *lang);

/* Lays out the book (if anything changed since the last call). */
void verso_cre_render(VersoCreDoc *doc);
/* 1 when the last layout laid the book out, 0 when it reused the cached
 * layout or the one it had. */
int verso_cre_laid_out(VersoCreDoc *doc);
/* Scales crengine's in-memory storage limits for documents opened after the
 * call (1 by default). For tests. */
void verso_cre_set_storage_factor(float factor);

int verso_cre_page_count(VersoCreDoc *doc);
/* 0-based. */
int verso_cre_current_page(VersoCreDoc *doc);
int verso_cre_go_to_page(VersoCreDoc *doc, int page);

/* Draws the current page as 8-bit gray (0 = black), `stride` bytes per row,
 * into a buffer of at least stride * height bytes. When `dark` is non-zero,
 * pre-inverts images so a panel flip leaves them unchanged. Returns 0 on success. */
int verso_cre_draw(VersoCreDoc *doc, uint8_t *buf, int width, int height, int stride, int dark);
/* Draws the current page as 32-bit opaque RGBA (`[R, G, B, 255]`), `stride`
 * bytes per row, into a buffer of at least stride * height bytes. When `dark`
 * is non-zero, pre-inverts images and colored text/borders/backgrounds. */
int verso_cre_draw_rgba(VersoCreDoc *doc, uint8_t *buf, int width, int height, int stride, int dark);

/* Book metadata as UTF-8, written into `buf` (always NUL-terminated).
 * `key`: "title", "authors" or "language". Returns the full length. */
int verso_cre_get_prop(VersoCreDoc *doc, const char *key, char *buf, int buf_len);

/* Reader API. String getters return full UTF-8 byte length, excluding NUL. */
int verso_cre_position(VersoCreDoc *doc, char *buf, int len);
/* Snapshot of the current page's metadata in a single getBookmark() + single
 * page-range scan: page number, position XPointer, progress, text offset,
 * image presence, internal link rectangles and image rectangles (cached for
 * verso_cre_page_links and verso_cre_page_images with non-NULL rects). When `skip_pos` is non-NULL and matches the current
 * position while text offsets are not yet built, skips counting offsets
 * (setting progress = -1, text_offset = -1). Returns 0 on success, -1 on error. */
int verso_cre_page_info(VersoCreDoc *doc, const char *skip_pos, char *pos_buf, int pos_len,
                        VersoCrePageInfo *out);
/* Copies the cached XPointer from the last verso_cre_page_info call. */
int verso_cre_page_position(VersoCreDoc *doc, char *buf, int len);
int verso_cre_restore(VersoCreDoc *doc, const char *position);
int verso_cre_progress(VersoCreDoc *doc);
/* Characters of book text before `position` (an XPointer, e.g. a TOC entry's),
 * or before the current page when NULL. Independent of layout. -1 if unknown. */
long long verso_cre_text_offset(VersoCreDoc *doc, const char *position);
/* Characters of text in the whole book. */
long long verso_cre_text_length(VersoCreDoc *doc);
typedef struct VersoCreRange { uint64_t start, end; } VersoCreRange;
/* Merged, sorted [start, end) character-offset ranges of block elements
 * crengine treats as non-linear (collected in the open-time offset walk).
 * Returns the full count; copies at most `capacity` entries when `out` is
 * non-NULL. */
int verso_cre_hidden_ranges(VersoCreDoc *doc, VersoCreRange *out, int capacity);
/* One pass over the screens of the current layout, one entry per screen. Into
 * `starts` (when non-NULL): where each screen starts, in ten-thousandths of
 * the book's height (the units of VERSO_CRE_TOC_Y). Into `flows` (when
 * non-NULL): each screen's flow, 0 when either of its pages is main text, else
 * its left page's, above 0 for a non-linear one (crengine takes a page's flow
 * from its first non-footnote line). Returns the screen count;
 * copies at most `capacity` of each. -1 on error. */
int verso_cre_pages(VersoCreDoc *doc, uint16_t *starts, uint16_t *flows, int capacity);
/* 1 if crengine recorded any non-linear flows for this book, 0 otherwise. */
int verso_cre_has_non_linear_flows(VersoCreDoc *doc);
/* Applies text settings; after loading, lays the book out again (when they
 * change it) and keeps the reading position. Returns 0 on success. */
int verso_cre_typography(VersoCreDoc *doc, const VersoCreTypography *t);
/* Partial re-layout, for trying text settings: each draw lays out only the
 * sections it shows, and pages keep returning to the anchor `position` (an
 * XPointer). While it is on, don't call verso_cre_go_to_page before drawing or
 * verso_cre_toc_count; the page count is approximate. Returns 1 when on (a
 * second call only moves the anchor), 0 when the book can't (no cache file,
 * under two sections, or the anchor's section holds over 80% of the book),
 * -1 on error. */
int verso_cre_partial_begin(VersoCreDoc *doc, const char *position);
/* 1 while partial re-layout is on. */
int verso_cre_partial_active(VersoCreDoc *doc);
/* Applies text settings in partial mode, laying nothing out until the next
 * draw, and returns to the anchor. Returns 0 on success, -1 when not on. */
int verso_cre_typography_partial(VersoCreDoc *doc, const VersoCreTypography *t);
/* Ends partial mode: applies `t` (NULL keeps the settings) and lays the whole
 * book out once when anything changed since partial mode began, then returns
 * to the anchor. Returns 0 on success, -1 when partial mode wasn't on. */
int verso_cre_partial_finish(VersoCreDoc *doc, const VersoCreTypography *t);
/* Sets only the glyph gamma (see VersoCreTypography::gamma_index): the next
 * draw shows it, with no new layout. Global, like the gamma in typography. */
int verso_cre_gamma(int gamma_index);
/* Lists the contents (their pages for the current layout); then
 * verso_cre_toc_entry reads entry index's fields. An entry whose target the
 * book lacks has an empty position and page 0. */
int verso_cre_toc_count(VersoCreDoc *doc);
/* Works out the contents' pages for the current layout, up to `count`
 * entries per call (`restart` after a layout starts over). Returns 1 when
 * every entry has its page, so verso_cre_toc_count doesn't work them out
 * again, 0 when entries are left, -1 on error. */
int verso_cre_toc_resolve(VersoCreDoc *doc, int restart, int count);
enum {
    VERSO_CRE_TOC_NAME = 0,
    VERSO_CRE_TOC_POSITION = 1,
    VERSO_CRE_TOC_PAGE = 2,
    VERSO_CRE_TOC_LEVEL = 3,
    /* Where the entry starts, in ten-thousandths of the book's height
     * (LVTocItem::_percent); negative when unknown. */
    VERSO_CRE_TOC_Y = 4,
};
int verso_cre_toc_entry(VersoCreDoc *doc, int index, int field, char *buf, int len);
/* Entries in the publisher's page map (EPUB page-list, NCX pageList); 0
 * when the book has none. Never builds a synthetic map. */
int verso_cre_pagemap_count(VersoCreDoc *doc);
enum {
    VERSO_CRE_PAGEMAP_LABEL = 0,
    VERSO_CRE_PAGEMAP_PAGE = 1,
};
int verso_cre_pagemap_entry(VersoCreDoc *doc, int index, int field, char *buf, int len);
int verso_cre_images(VersoCreDoc *doc);
int verso_cre_embedded_fonts(VersoCreDoc *doc);
int verso_cre_font_count(void);
int verso_cre_font_name(int index, char *buf, int len);
int verso_cre_font_file(int index, char *buf, int len);
void verso_cre_fonts_clear(void);


int verso_cre_annotation_clear(VersoCreDoc *doc);
// Checks a saved range: both ends must be valid text positions, start before
// end. Returns the length of its UTF-8 text (soft hyphens removed), or -1.
// Remembers the range and text for the two calls below.
int verso_cre_annotation_check(VersoCreDoc *doc, const char *start, const char *end);
// Copies the last checked text; returns its full length.
int verso_cre_annotation_checked_text(VersoCreDoc *doc, char *buf, int len);
// Adds the last checked range as annotation `id`; returns its page, or -1.
// `last` (may be NULL) gets the page a painted range ends on, else the same page.
// Optional offset gets the checked start, or -1 before the text map walk.
// Unpainted entries (page bookmarks) count for reading order only:
// verso_cre_annotation_page never lists them.
int verso_cre_annotation_keep(VersoCreDoc *doc, int id, int painted, int *last, long long *offset);
int verso_cre_annotation_finish(VersoCreDoc *doc);
int verso_cre_annotation_order(VersoCreDoc *doc, int index);
// The `index`-th finished annotation in reading order: returns its id (-1
// past the end) and its pages in the current layout, as
// verso_cre_annotation_keep reports them. `offset` (may be NULL) gets its
// start text offset, -1 until the text offsets are collected. Kept ranges
// are DOM positions, so they stay valid across relayouts of the same open
// book.
int verso_cre_annotation_kept(VersoCreDoc *doc, int index, int *page, int *last, long long *offset);
// The painted annotations on `page`: their ids, and in `kept` (may be
// NULL) their indexes for verso_cre_annotation_geometry. Returns the count;
// copies at most capacity.
int verso_cre_annotation_page(VersoCreDoc *doc, int page, int *ids, int *kept, int capacity);
// The geometry of kept annotation `kept` on `page`, which must be the page
// shown: like a geometry select (3) of its range, read the same way
// (verso_cre_selection_rects, verso_cre_selection_lines), without the
// select's text and endpoints. Returns the rectangle count, or -1.
int verso_cre_annotation_geometry(VersoCreDoc *doc, int page, int kept);

/* Page bookmarks. The current page's opening words: from where the page
 * starts (the reading position's XPointer) to the end of the last whole word
 * within `max_chars` characters and the page. With a non-empty `start` (a
 * saved XPointer, such as an imported bookmark's), the words from there to the
 * end of the page holding it instead, or -1 when it isn't in this book.
 * Returns the text's UTF-8 length, 0 for a page without text (empty end and
 * text), or -1. */
int verso_cre_page_opening(VersoCreDoc *doc, const char *start, int max_chars);
enum {
    VERSO_CRE_OPENING_START = 0,
    VERSO_CRE_OPENING_END = 1,
    VERSO_CRE_OPENING_TEXT = 2,
};
/* The last opening's field 0 = start, 1 = end, 2 = text; full UTF-8 length. */
int verso_cre_page_opening_text(VersoCreDoc *doc, int field, char *buf, int len);
/* The last opening's start text offset, or -1 until the text offsets are
 * collected. */
long long verso_cre_page_opening_offset(VersoCreDoc *doc);
/* Checks a saved bookmark like verso_cre_annotation_check: the start must still
 * exist; a non-empty end must be a text position after it. An empty end checks
 * only the start, and the checked text is empty. Returns the checked text's
 * length, or -1. The range can then be kept with verso_cre_annotation_keep. */
int verso_cre_bookmark_check(VersoCreDoc *doc, const char *start, const char *end);

#ifdef __cplusplus
}
#endif

#endif /* VERSO_CRE_H */
