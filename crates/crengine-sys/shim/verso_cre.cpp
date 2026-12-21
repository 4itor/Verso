// C interface over crengine for Verso. See verso_cre.h.
// Reference for how crengine is driven: KOReader's cre.cpp (koreader-base).

#include "verso_cre.h"

#include <cstdarg>
#include <cstdio>
#include <cstdint>
#include <cstdlib>
#include <string.h>
#include <vector>
#include <algorithm>
#include <climits>
#include <chrono>
#include <cmath>

#include "lvdocview.h"
#include "lvdrawbuf.h"
#include "lvmemman.h"
#include "hyphman.h"
#include "textlang.h"
#include "fb2def.h"
#include "lvrend.h"
#include "utf8proc.h"

// How a query treats combining marks. Alphabets go one way: a query typed
// without marks ignores the book's ("cafe" finds "café", unpointed Arabic and
// Hebrew find vocalized words), while a query that types a mark wants that
// spelling ("año" doesn't find "ano"). In abugidas (Indic scripts, Thai, Lao,
// Tibetan, Myanmar, Khmer) the marks are vowels, tone marks and viramas, so
// they always count, but a word may go on past one ("किताब" finds "किताबें").
// Kana voicing marks make another syllable (か, が), so kana match exactly.
enum class SearchMarks { Ignore, Exact, Prefix };

struct VersoCreDoc {
    LVDocView *view;
    lString8 css;
    std::vector<LVTocItem *> toc;
    // Contents entries whose pages verso_cre_toc_resolve still works out,
    // the root last (its page count marks the pages valid), and the next one.
    std::vector<LVTocItem *> toc_pending;
    size_t toc_next = 0;
    // Text offsets: (text node data index, characters before it), sorted by
    // index for binary search (see collect_offsets).
    std::vector<std::pair<int, uint32_t>> offsets;
    std::vector<VersoCreRange> hidden_ranges;
    bool offsets_collected = false;
    uint64_t text_length = 0;
    lString32 selection_start, selection_end, selection_text;
    std::vector<VersoCreRect> selection_rects;
    // A geometry select keeps its clipped range and the document rectangles
    // it returned, so selection_lines can work out their text lines on
    // demand: only underlines and strikethroughs pay for it.
    ldomXRange selection_range;
    std::vector<lvRect> selection_segments;
    std::vector<VersoCreLine> selection_lines;
    bool selection_lines_ready = false;
    int selection_visible = 0, selection_page = 0;
    long long selection_offset = -1;
    // A word select's lookup context (see verso_cre_selection_context).
    struct ContextUnit { lString32 text, start, end; };
    std::vector<ContextUnit> context_units;
    int context_anchor = 0;
    bool context_spaced = false;
    // Bookmarks are kept for reading order only: `painted` is false.
    struct Annotation { int id; ldomXPointerEx start, end; bool painted; };
    std::vector<Annotation> annotations, pending_annotations;
    std::vector<ldomXPointerEx> annotation_max_end;
    // The range the last annotation_check accepted, and its text.
    ldomXPointerEx checked_start, checked_end;
    lString8 checked_text;
    // Book search: a cursor that advances block by block, and the last batch.
    struct Hit { lString32 start, end, before, match, after; int page; long long offset = -1; };
    lString32 search_pattern;
    ldomXPointerEx search_cursor, search_end;
    int search_page = 0, search_found = 0, search_status = 1;
    bool search_word_start = true;
    SearchMarks search_marks = SearchMarks::Ignore;
    bool search_pattern_ends_with_mark = false;
    std::vector<Hit> search_hits;
    // Internal links on the last page listed, and the last link resolved.
    std::vector<VersoCreRect> link_rects;
    std::vector<int> link_ids;
    // Images on the page shown and their window rectangles (image_rects[i]
    // is where image_nodes[i] is drawn), kept like page_bm (see
    // current_images): the viewer asks for an image's size, then decodes it.
    std::vector<ldomNode *> image_nodes;
    std::vector<VersoCreRect> image_rects;
    int images_page = -1;
    lUInt32 images_hash = 0, images_partial = 0;
    lString32 link_target, link_label;
    lString8 link_note, link_rule;
    // Cached UTF-8 XPointer from the last verso_cre_page_info call.
    lString8 page_position;
    // The last verso_cre_page_opening result.
    lString32 opening_start, opening_end, opening_text;
    long long opening_offset = -1;
    // Where reading resumes while partial re-layout is on (verso_cre_partial_begin).
    ldomXPointer partial_anchor;
    // The bookmark of the page shown, taken by go_to_page and reused by
    // page_info while the page and its layout stay (see page_bookmark).
    ldomXPointer page_bm;
    int page_bm_page = -1;
    lUInt32 page_bm_hash = 0, page_bm_partial = 0;
    // The document range of the last page asked for, kept like page_bm (see
    // page_range): drawing a page asks for it once per highlight.
    LVRef<ldomXRange> range;
    int range_page = -1;
    lUInt32 range_hash = 0, range_partial = 0;
};

// Literal matching that ignores case, Unicode encoding/compatibility forms,
// inline markup, soft hyphens, invisible format characters and the various
// space, apostrophe and dash characters books use.
static const lUInt32 SEARCH_FLAGS = LDOM_FIND_TEXT_MATCH_ACROSS_TEXT_NODES
    | LDOM_FIND_TEXT_COLLAPSE_CONSECUTIVE_SPACES | LDOM_FIND_TEXT_NORMALIZE_COMPATIBILITY
    | LDOM_FIND_TEXT_IGNORE_FORMAT_CONTROL_CHARS | LDOM_FIND_TEXT_FOLD_SPACES
    | LDOM_FIND_TEXT_FOLD_APOSTROPHES | LDOM_FIND_TEXT_FOLD_HYPHENS;

static bool combining_mark(lChar32 c) {
    utf8proc_category_t cat = utf8proc_category((utf8proc_int32_t)c);
    return cat == UTF8PROC_CATEGORY_MN || cat == UTF8PROC_CATEGORY_MC || cat == UTF8PROC_CATEGORY_ME;
}

// The decomposition crengine matches against (SEARCH_FLAGS normalizes
// compatibility forms); returns its length, or 0 when `c` stays itself.
static int decompose(lChar32 c, utf8proc_int32_t (&out)[18]) {
    int boundclass = 0;
    utf8proc_ssize_t n = utf8proc_decompose_char((utf8proc_int32_t)c, out, 18,
        (utf8proc_option_t)(UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT), &boundclass);
    return n > 0 && n <= 18 ? (int)n : 0;
}

static bool decomposes_to_trailing_mark(lChar32 c) {
    utf8proc_int32_t out[18];
    int n = decompose(c, out);
    return n ? combining_mark(out[n - 1]) : combining_mark(c);
}

static bool has_mark(lChar32 c) {
    utf8proc_int32_t out[18];
    int n = decompose(c, out);
    if (!n) return combining_mark(c);
    for (int i = 0; i < n; ++i)
        if (combining_mark(out[i])) return true;
    return false;
}

static bool abugida(lChar32 c) {
    return (c >= 0x0900 && c <= 0x0DFF) // Devanagari to Sinhala
        || (c >= 0x0E00 && c <= 0x0FFF) // Thai, Lao, Tibetan
        || (c >= 0x1000 && c <= 0x109F) // Myanmar
        || (c >= 0x1780 && c <= 0x17FF) // Khmer
        || (c >= 0xA8E0 && c <= 0xA8FF) // Devanagari Extended
        || (c >= 0xA9E0 && c <= 0xA9FF) || (c >= 0xAA60 && c <= 0xAA7F); // Myanmar Extended
}

static bool kana(lChar32 c) {
    return (c >= 0x3040 && c <= 0x30FF) || (c >= 0xFF65 && c <= 0xFF9F);
}

static SearchMarks query_marks(const lString32 &pattern) {
    bool exact = false;
    for (int i = 0; i < pattern.length(); ++i) {
        lChar32 c = pattern[i];
        if (abugida(c)) return SearchMarks::Prefix;
        exact = exact || kana(c) || has_mark(c);
    }
    return exact ? SearchMarks::Exact : SearchMarks::Ignore;
}

// crengine matches decomposed text, so an exact "résume" still matches the
// letters of "résumé" and stops before the accent. Such a hit splits a letter
// from its marks and isn't the word typed.
static bool hit_splits_marks(const ldomXPointerEx &end, bool pattern_ends_with_mark) {
    lString32 text = end.getNode()->getText();
    int offset = end.getOffset();
    if (offset < text.length() && combining_mark(text[offset])) return true;
    return !pattern_ends_with_mark && offset > 0 && decomposes_to_trailing_mark(text[offset - 1]);
}
static const int SEARCH_PAGES_PER_CHUNK = 4;
static const int SEARCH_CHUNK_RANGES = 1 << 20; // per chunk, before word-start filtering
static const int SEARCH_MAX_HITS = 500;
static const int SNIPPET_BEFORE = 80, SNIPPET_AFTER = 160;

// Runs `body`, turning any C++ exception into `fallback`.
#define GUARD(fallback, body) \
    try { body } catch (...) { return fallback; }

static void set_int(LVDocView *v, const char *name, int value) {
    CRPropRef props = LVCreatePropsContainer();
    props->setInt(name, value);
    v->propsApply(props);
}

static void set_str(LVDocView *v, const char *name, const char *value) {
    CRPropRef props = LVCreatePropsContainer();
    props->setString(name, value);
    v->propsApply(props);
}

static int copy_lstring8(const lString8 &text, char *buf, int len) {
    if (buf && len > 0) {
        int n = std::min(text.length(), len - 1);
        memcpy(buf, text.c_str(), n);
        buf[n] = 0;
    }
    return text.length();
}

static int copy_utf8(const lString32 &value, char *buf, int len) {
    return copy_lstring8(UnicodeToUtf8(value), buf, len);
}

static void forget_images(VersoCreDoc *doc) {
    doc->image_nodes.clear();
    doc->image_rects.clear();
    doc->images_page = -1;
}

// Forgets the page bookmark go_to_page kept, the page range page_range kept
// and the page's images: the layout changed or is about to. Called wherever
// the shim lays out; their layout keys catch layouts crengine does on its own.
static void forget_page(VersoCreDoc *doc) {
    doc->page_bm = ldomXPointer();
    doc->page_bm_page = -1;
    doc->range = LVRef<ldomXRange>();
    doc->range_page = -1;
    forget_images(doc);
}

// The layout a page bookmark belongs to: crengine's rendering hash (settings,
// size, height and page count) and the partial re-layouts drawing has done.
static void layout_key(LVDocView *v, lUInt32 &hash, lUInt32 &partial) {
    hash = v->getDocumentRenderingHash(true);
    partial = v->getDocument() ? v->getDocument()->getPartialRerenderingsCount() : 0;
}

static void keep_page_bookmark(VersoCreDoc *doc, int page, const ldomXPointer &bm) {
    doc->page_bm = bm;
    doc->page_bm_page = page;
    layout_key(doc->view, doc->page_bm_hash, doc->page_bm_partial);
}

// getBookmark() for the page shown, computed once per page and layout: it
// maps the page top back to the DOM, which costs a hit test per page turn.
static ldomXPointer page_bookmark(VersoCreDoc *doc) {
    LVDocView *v = doc->view;
    if (!v->IsRendered()) forget_page(doc); // getCurPage lays out first
    // Internal page, on purpose: unique per screen, so the cache key below
    // ("kept for the page shown") needs no screen conversion.
    int page = v->getCurPage(true);
    lUInt32 hash, partial;
    layout_key(v, hash, partial);
    if (page == doc->page_bm_page && hash == doc->page_bm_hash && partial == doc->page_bm_partial
        && !doc->page_bm.isNull())
        return doc->page_bm;
    ldomXPointer bm = v->getBookmark();
    keep_page_bookmark(doc, page, bm);
    return bm;
}

// Page numbers crossing this interface are screens. A screen is one
// visible page: in two-page typography it is two crengine pages (internal
// 2s and 2s+1, the left first), elsewhere an internal page. crengine's
// getPageCount/getCurPage/goToPage/getBookmarkPage already map screens
// when setTwoVisiblePagesAsOnePageNumber is on (apply_typography); every
// other page number below is internal and converted here.
static bool two_pages_visible(LVDocView *v) {
    return v->getTwoVisiblePagesAsOnePageNumber() && v->getVisiblePageCount() == 2;
}

// The document range of screen 'screen': from its left internal page's
// start to its right one's end. An out-of-range screen (and a screen whose
// pages have no range) gives a null range, never the current screen's:
// search chunks count on that. The last screen of an odd internal count
// has only its left page; a cover left page (internal 0) has a null range,
// so that screen starts at its right page.
static LVRef<ldomXRange> screen_range(LVDocView *v, int screen) {
    if (screen < 0 || screen >= v->getPageCount()) return LVRef<ldomXRange>();
    int left = v->getInternalPageNumber(screen);
    LVRef<ldomXRange> first = v->getPageDocumentRange(left);
    if (!two_pages_visible(v)) return first;
    int right = left + 1;
    if (right >= v->getPageCount(true)) return first; // odd last screen
    LVRef<ldomXRange> second = v->getPageDocumentRange(right);
    if (first.isNull()) return second; // cover (or empty) left page
    if (second.isNull()) return first;
    return LVRef<ldomXRange>(new ldomXRange(first->getStart(), second->getEnd()));
}

// screen_range(page) (-1 or past the end: the screen shown), kept for the
// last screen asked while its layout stays. The range is shared: callers
// only read it. Cached on the screen's internal left page, which is unique
// per screen (and the layout key changes when the layout does).
static LVRef<ldomXRange> page_range(VersoCreDoc *doc, int page) {
    LVDocView *v = doc->view;
    if (!v->IsRendered()) {
        forget_page(doc);
        v->checkRender(); // as getPageDocumentRange would, before the key is read
    }
    if (page < 0 || page >= v->getPageCount()) page = v->getCurPage();
    int left = v->getInternalPageNumber(page);
    lUInt32 hash, partial;
    layout_key(v, hash, partial);
    if (left == doc->range_page && hash == doc->range_hash && partial == doc->range_partial)
        return doc->range;
    doc->range = screen_range(v, page);
    doc->range_page = left;
    doc->range_hash = hash;
    doc->range_partial = partial;
    return doc->range;
}

// Lays out only when something asked for it (a new size, new settings).
// Render() would lay out on every call: LVDocView::Render never checks
// m_is_rendered.
static void check_render(VersoCreDoc *doc) {
    if (!doc->view->IsRendered()) forget_page(doc);
    doc->view->checkRender();
}

// Render() for a shim call that changed settings: lays out now.
static void render(VersoCreDoc *doc) {
    forget_page(doc);
    doc->view->Render();
}

static void collect_toc(LVTocItem *item, std::vector<LVTocItem *> &out) {
    if (!item) return;
    for (int i = 0; i < item->getChildCount(); ++i) {
        LVTocItem *child = item->getChild(i);
        out.push_back(child);
        collect_toc(child, out);
    }
}

static void walk_offsets(ldomNode *node, VersoCreDoc *doc, bool record_hidden, bool in_hidden, bool in_subflow) {
    if (!node) return;
    if (node->isText()) {
        // 32 bits hold 4 billion characters, far past any book.
        doc->offsets.emplace_back(node->getDataIndex(), (uint32_t)std::min<uint64_t>(doc->text_length, UINT32_MAX));
        doc->text_length += node->getText().length();
        return;
    }
    if (node->getNodeId() == el_binary) {
        // FB2 keeps its pictures in the book as base64 text, often many times
        // longer than the story. It counts as no characters, but its nodes
        // stay in the table: a pointer past the last text lands on one.
        for (int i = 0; i < node->getChildCount(); ++i) {
            ldomNode *child = node->getChildNode(i);
            if (child && child->isText())
                doc->offsets.emplace_back(child->getDataIndex(), (uint32_t)std::min<uint64_t>(doc->text_length, UINT32_MAX));
        }
        return;
    }
    bool starts_hidden = false;
    bool child_in_subflow = in_subflow;
    if (record_hidden && !in_hidden && !in_subflow) {
        int m = node->getRendMethod();
        if (m == erm_block || m == erm_final) {
            if (node->isEffectiveFloatingBox()) {
                child_in_subflow = true;
            } else {
                css_style_ref_t style = node->getStyle();
                if (!style.isNull()) {
                    if (style->float_ != css_f_none) {
                        child_in_subflow = true;
                    } else if (STYLE_HAS_CR_HINT(style, NON_LINEAR)) {
                        starts_hidden = true;
                    }
                }
            }
        } else if (m == erm_table || m == erm_table_row_group || m == erm_table_header_group
                   || m == erm_table_footer_group || m == erm_table_row
                   || m == erm_table_column_group || m == erm_table_column) {
            child_in_subflow = true;
        }
    }
    uint64_t start = doc->text_length;
    bool child_in_hidden = in_hidden || starts_hidden;
    for (int i = 0; i < node->getChildCount(); ++i)
        walk_offsets(node->getChildNode(i), doc, record_hidden, child_in_hidden, child_in_subflow);
    if (starts_hidden && doc->text_length > start) {
        if (!doc->hidden_ranges.empty() && doc->hidden_ranges.back().end >= start) {
            doc->hidden_ranges.back().end = doc->text_length;
        } else {
            doc->hidden_ranges.push_back({start, doc->text_length});
        }
    }
}

// Counts the characters before every text node, in document order, and records
// outermost [start, end) ranges of elements crengine treats as non-linear.
// Data indexes aren't in document order or dense (element nodes share them),
// so the offset table is sorted by index rather than indexed by it.
static void collect_offsets(VersoCreDoc *doc) {
    ldomDocument *dom = doc->view->getDocument();
    // Partial re-layout only has styles for drawn sections; never record ranges there.
    bool record_hidden = dom && !dom->isPartialRerenderingEnabled();
    doc->hidden_ranges.clear();
    walk_offsets(dom ? dom->getRootNode() : NULL, doc, record_hidden, false, false);
    std::sort(doc->offsets.begin(), doc->offsets.end());
    doc->offsets.shrink_to_fit();
    doc->offsets_collected = true;
}

// The offset of an already-located pointer, or -1 when the offsets aren't
// collected yet: unlike text_offset this never starts the walk, so search
// callers can't pay for one. A pointer at an element counts from the first
// text inside or after it (its offset then doesn't apply); none left means
// the book's end. Callers pass a pointer by value: it may move on.
static long long offset_at(VersoCreDoc *doc, ldomXPointerEx p) {
    if (!doc->offsets_collected || p.isNull() || !doc->text_length) return -1;
    int offset = std::max(0, p.getOffset());
    if (!p.isText()) {
        if (!p.nextText()) return (long long)doc->text_length;
        offset = 0;
    }
    int index = p.getNode()->getDataIndex();
    auto it = std::lower_bound(doc->offsets.begin(), doc->offsets.end(), index,
                               [](const std::pair<int, uint32_t> &e, int i) { return e.first < i; });
    if (it == doc->offsets.end() || it->first != index) return -1;
    return (long long)std::min<uint64_t>((uint64_t)it->second + offset, doc->text_length);
}

static bool selection_skipped(ldomNode *n);

// Use crengine's Unicode properties and visible DOM traversal, including words
// split by inline markup. Apostrophes join letters, punctuation does not.
static bool word_char(ldomXPointerEx p) {
    if (p.isNull() || !p.isText() || !p.isVisible() || selection_skipped(p.getNode())) return false;
    lChar32 c = p.getChar();
    if (c == 0x200C || (lGetCharProps(c) & (CH_PROP_ALPHA | CH_PROP_MODIFIER | CH_PROP_DIGIT | CH_PROP_HYPHEN)))
        return true;
    if (c != '\'' && c != 0x2019) return false;
    ldomXPointerEx before = p, after = p;
    if (!before.prevVisibleChar(true) || !after.nextVisibleChar(true)) return false;
    if (!after.getChar() && !after.nextVisibleChar(true)) return false;
    return (lGetCharProps(before.getChar()) & CH_PROP_ALPHA)
        && (lGetCharProps(after.getChar()) & CH_PROP_ALPHA);
}

static bool space_char(lChar32 c) {
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == 0xA0 || c == 0x2009 || c == 0x200B;
}

static bool expand_word(ldomXPointerEx p, ldomXRange &range) {
    if (!word_char(p)) return false;
    ldomXPointerEx start = p, last = p, scan = p;
    while (scan.prevVisibleChar(true) && word_char(scan)) start = scan;
    scan = p;
    while (scan.nextVisibleChar(true)) {
        if (!scan.getChar() && !scan.nextVisibleChar(true)) break;
        if (!word_char(scan)) break;
        last = scan;
    }
    ldomXPointerEx end(last.getNode(), last.getOffset() + 1);
    range = ldomXRange(start, end);
    return true;
}

// ---- Tap context: the units around a long-pressed word ----

// Scripts written without spaces between words (Han, kana, Thai, Lao,
// Myanmar, Khmer; the dictionary's Script::Cjk and its neighbours): a
// long-press selects one grapheme cluster, and dictionary lookup finds the
// word around it in the context.
static bool no_space_letter(lChar32 c) {
    bool script = c == 0x3005 || (c >= 0x3040 && c <= 0x30FF) || (c >= 0xFF66 && c <= 0xFF9F)
        || (c >= 0x3400 && c <= 0x9FFF) || (c >= 0xF900 && c <= 0xFAFF) || (c >= 0x20000 && c <= 0x3134F) // Han and kana
        || (c >= 0x0E00 && c <= 0x0EFF) // Thai, Lao
        || (c >= 0x1000 && c <= 0x109F) || (c >= 0xA9E0 && c <= 0xA9FF) || (c >= 0xAA60 && c <= 0xAA7F) // Myanmar
        || (c >= 0x1780 && c <= 0x17FF) || (c >= 0x19E0 && c <= 0x19FF); // Khmer
    if (!script) return false;
    utf8proc_category_t cat = utf8proc_category((utf8proc_int32_t)c);
    return cat >= UTF8PROC_CATEGORY_LU && cat <= UTF8PROC_CATEGORY_LO;
}

// Text that selection leaves out: furigana (`<rt>`, `-cr-hint: text-selection-skip`).
static bool selection_skipped(ldomNode *n) {
    for (ldomNode *p = n->isText() ? n->getParentNode() : n; p; p = p->getParentNode()) {
        if (!p->isElement()) continue;
        css_style_ref_t style = p->getStyle();
        if (!style.isNull() && STYLE_HAS_CR_HINT(style, TEXT_SELECTION_SKIP)) return true;
    }
    return false;
}

// The paragraph a text node is in. crengine lays out a <ruby> as an inline
// table whose cells are blocks of their own, so getThisBlockNode() of a ruby
// base is its cell: look past every ruby for the block around it.
static ldomNode *paragraph_of(ldomNode *n) {
    ldomNode *block = NULL;
    for (ldomNode *p = n->isText() ? n->getParentNode() : n; p; p = p->getParentNode()) {
        lUInt16 id = p->getNodeId();
        if (id == el_ruby || id == el_rubyBox || id == el_rb || id == el_rt || id == el_rbc || id == el_rtc)
            block = NULL;
        else if (!block && p->getRendMethod() == erm_final)
            block = p;
    }
    return block;
}

// Moves `p` to the character after (or before) it in paragraph `para`,
// across inline markup and ruby boxes, leaving out skipped text.
static bool step_char(ldomXPointerEx &p, ldomNode *para, bool forward) {
    ldomXPointerEx q = p;
    int len = q.getNode()->getText().length();
    if (forward ? q.getOffset() + 1 < len : q.getOffset() > 0) {
        q.setOffset(q.getOffset() + (forward ? 1 : -1));
        p = q;
        return true;
    }
    while (forward ? q.nextVisibleText(false) : q.prevVisibleText(false)) {
        ldomNode *n = q.getNode();
        if (paragraph_of(n) != para) return false;
        int n_len = n->getText().length();
        if (!n_len || selection_skipped(n)) continue;
        q.setOffset(forward ? 0 : n_len - 1);
        p = q;
        return true;
    }
    return false;
}

// A unit of the tap context: from the first character to past the last.
struct TapUnit { ldomXPointerEx first, last; };

static ldomXRange unit_range(const TapUnit &u) {
    return ldomXRange(u.first, ldomXPointerEx(u.last.getNode(), u.last.getOffset() + 1));
}

// Whether a grapheme cluster boundary lies between `a` and `b`. A fresh
// state, not NULL: with NULL utf8proc skips GB9c and splits a Khmer coeng or
// Myanmar virama from the subscript consonant after it.
static bool grapheme_break(lChar32 a, lChar32 b) {
    utf8proc_int32_t state = 0;
    return utf8proc_grapheme_break_stateful((utf8proc_int32_t)a, (utf8proc_int32_t)b, &state);
}

// The extended grapheme cluster holding the character at `p`: a base and its
// combining marks (Thai vowels and tones, Khmer and Myanmar signs and
// subscript consonants) stay one.
static TapUnit cluster_at(ldomXPointerEx p, ldomNode *para) {
    TapUnit u = {p, p};
    for (ldomXPointerEx scan = u.first; step_char(scan, para, false); u.first = scan)
        if (grapheme_break(scan.getChar(), u.first.getChar())) break;
    for (ldomXPointerEx scan = u.last; step_char(scan, para, true); u.last = scan)
        if (grapheme_break(u.last.getChar(), scan.getChar())) break;
    return u;
}

// The unit a drag's focus or a tap lands on: a cluster in a script written
// without spaces, a word otherwise.
static bool unit_at(ldomXPointerEx p, ldomXRange &range) {
    if (!word_char(p)) return false;
    ldomNode *para = paragraph_of(p.getNode());
    TapUnit c = cluster_at(p, para);
    if (no_space_letter(c.first.getChar())) {
        range = unit_range(c);
        return true;
    }
    return expand_word(p, range);
}

// How far the context reaches around the tapped unit: 7 clusters each way,
// so a word of at most 8 clusters (`MAX_CLUSTERS`) can start 7 before the tap
// (the lookup's split) and the current match can span 7 after it.
static const int CONTEXT_CLUSTERS_BEFORE = 7, CONTEXT_CLUSTERS_AFTER = 7;
static const int CONTEXT_WORDS_BEFORE = 2, CONTEXT_WORDS_AFTER = 3, CONTEXT_WORD_BYTES = 96;

// The cluster next to `u` (after it when `forward`) if it is a letter of a
// script written without spaces: whitespace, punctuation or another script
// ends the context.
static bool next_cluster(const TapUnit &u, ldomNode *para, bool forward, TapUnit &out) {
    ldomXPointerEx scan = forward ? u.last : u.first;
    if (!step_char(scan, para, forward)) return false;
    out = cluster_at(scan, para);
    return no_space_letter(out.first.getChar());
}

// The word next to `u` in the same clause: only spaces may come between,
// and a run of a script written without spaces ends it.
static bool next_word(const TapUnit &u, ldomNode *para, bool forward, TapUnit &out) {
    ldomXPointerEx scan = forward ? u.last : u.first;
    bool spaced = false;
    while (step_char(scan, para, forward)) {
        if (space_char(scan.getChar())) { spaced = true; continue; }
        ldomXRange word;
        if (!spaced || !word_char(scan) || no_space_letter(scan.getChar()) || !expand_word(scan, word)) return false;
        ldomXPointerEx last(word.getEnd().getNode(), word.getEnd().getOffset() - 1);
        out = {word.getStart(), last};
        return true;
    }
    return false;
}

static lString32 unit_text(const TapUnit &u) {
    return removeSoftHyphens(unit_range(u).getRangeText());
}

// Collects the tap context around `anchor` into `doc`.
static void collect_context(VersoCreDoc *doc, const TapUnit &anchor, ldomNode *para, bool spaced) {
    std::vector<TapUnit> before, after;
    int bytes = UnicodeToUtf8(unit_text(anchor)).length();
    for (int dir = 0; dir < 2; ++dir) {
        bool forward = dir == 1;
        std::vector<TapUnit> &out = forward ? after : before;
        int limit = spaced ? (forward ? CONTEXT_WORDS_AFTER : CONTEXT_WORDS_BEFORE)
                           : (forward ? CONTEXT_CLUSTERS_AFTER : CONTEXT_CLUSTERS_BEFORE);
        TapUnit at = anchor, next;
        while ((int)out.size() < limit
                && (spaced ? next_word(at, para, forward, next) : next_cluster(at, para, forward, next))) {
            if (spaced) {
                int more = UnicodeToUtf8(unit_text(next)).length() + 1;
                if (bytes + more > CONTEXT_WORD_BYTES) break;
                bytes += more;
            }
            out.push_back(next);
            at = next;
        }
    }
    std::reverse(before.begin(), before.end());
    doc->context_anchor = (int)before.size();
    doc->context_spaced = spaced;
    before.push_back(anchor);
    before.insert(before.end(), after.begin(), after.end());
    for (const TapUnit &u : before) {
        ldomXRange r = unit_range(u);
        doc->context_units.push_back({unit_text(u), r.getStart().toString(), r.getEnd().toString()});
    }
}

// Whether a long-press at `point` hit the rectangles of `range`: exact
// rectangles reject margins, interline whitespace and images.
static bool hits(LVDocView *v, ldomXRange &range, lvPoint point) {
    LVArray<lvRect> rects;
    range.getSegmentRects(rects);
    for (int i = 0; i < rects.length(); ++i) {
        lvPoint a = rects[i].topLeft(), b = rects[i].bottomRight();
        if (v->docToWindowPoint(a) && v->docToWindowPoint(b, true)
                && point.x >= a.x && point.x < b.x && point.y >= a.y && point.y < b.y)
            return true;
    }
    return false;
}

// A long-press: selects the word at `point`, or the grapheme cluster in a
// script written without spaces, and keeps its lookup context.
static bool word_at(VersoCreDoc *doc, lvPoint point, ldomXRange &range) {
    LVDocView *v = doc->view;
    ldomXPointerEx p = v->getNodeByPoint(point, true, false);
    if (p.isNull() || !p.isText()) return false;
    if (!word_char(p)) {
        // Hit testing can return the boundary just after the touched character.
        if (!p.prevVisibleChar(true) || !word_char(p)) return false;
    }
    ldomNode *para = paragraph_of(p.getNode());
    TapUnit anchor = cluster_at(p, para);
    bool spaced = !no_space_letter(anchor.first.getChar());
    if (spaced) {
        if (!expand_word(p, range)) return false;
        anchor = {range.getStart(), ldomXPointerEx(range.getEnd().getNode(), range.getEnd().getOffset() - 1)};
    } else {
        range = unit_range(anchor);
    }
    if (!hits(v, range, point)) return false;
    collect_context(doc, anchor, para, spaced);
    return true;
}

// Forgiving hit-test for dragging an active selection: crengine snaps points
// in margins, interline gaps and the empty space past a short line to the
// nearest visible text position on the page.
static bool extend_at(LVDocView *v, lvPoint point, ldomXRange &range) {
    // The blank right half of an odd last screen has no page to map to
    // (windowToDocPoint would clamp into the missing page): pull the point
    // to the left page's edge, where getNodeByPoint pulls it further in.
    if (two_pages_visible(v) && v->getCurPage(true) + 1 >= v->getPageCount(true))
        point.x = std::min(point.x, v->GetWidth() / 2);
    ldomXPointerEx p = v->getNodeByPoint(point, false, true);
    if (p.isNull() || !p.isText()) return false;
    if (unit_at(p, range)) return true;
    lChar32 c = p.getChar();
    if (!c || space_char(c)) {
        ldomXPointerEx scan = p;
        while (scan.prevVisibleChar(true)) {
            lChar32 sc = scan.getChar();
            if (!sc || space_char(sc)) continue;
            if (unit_at(scan, range)) return true;
            range = ldomXRange(scan, ldomXPointerEx(scan.getNode(), scan.getOffset() + 1));
            return true;
        }
        scan = p;
        while (scan.nextVisibleChar(true)) {
            lChar32 sc = scan.getChar();
            if (!sc || space_char(sc)) continue;
            if (unit_at(scan, range)) return true;
            range = ldomXRange(scan, ldomXPointerEx(scan.getNode(), scan.getOffset() + 1));
            return true;
        }
        return false;
    }
    range = ldomXRange(p, ldomXPointerEx(p.getNode(), p.getOffset() + 1));
    return true;
}


// The first text position of the block after the one holding `p` (or `p`
// itself at a block start). crengine matches within one rendered block, so
// search chunks end there and never split a possible match.
static ldomXPointerEx block_boundary(ldomXPointerEx p) {
    if (!p.isText() && !p.nextVisibleText()) return ldomXPointerEx();
    ldomXPointerEx before = p;
    if (p.getOffset() == 0 && !before.prevVisibleText(true)) return p;
    ldomNode *block = p.getThisBlockNode();
    while (p.nextVisibleText())
        if (p.getThisBlockNode() != block) return p;
    return ldomXPointerEx();
}

static bool letter_or_digit(lChar32 c) {
    return lGetCharProps(c) & (CH_PROP_ALPHA | CH_PROP_MODIFIER | CH_PROP_DIGIT);
}

// A match must start a word when the query does: "Vin" finds "Vin's" but not
// "moving". Inline markup and soft hyphens inside a word don't break it.
static bool starts_word(ldomXPointerEx p) {
    while (p.prevVisibleChar(true)) {
        lChar32 c = p.getChar();
        if (c != UNICODE_SOFT_HYPHEN_CODE) return !letter_or_digit(c);
    }
    return true;
}

// Up to `want` characters of the same block before/after a text position.
static lString32 block_text_before(ldomXPointerEx p, int want) {
    lString32 out = p.getNode()->getText().substr(0, p.getOffset());
    while (out.length() < want && p.prevVisibleText(true)) {
        lString32 text = p.getNode()->getText();
        text.append(out);
        out = text;
    }
    return out.length() > want ? out.substr(out.length() - want, want) : out;
}
static lString32 block_text_after(ldomXPointerEx p, int want) {
    lString32 text = p.getNode()->getText();
    lString32 out = text.substr(p.getOffset(), text.length() - p.getOffset());
    while (out.length() < want && p.nextVisibleText(true)) out.append(p.getNode()->getText());
    return out.length() > want ? out.substr(0, want) : out;
}

// ---- Links and footnotes ----

// The longest note shown in a sheet; a longer target is a place to jump to.
static const int NOTE_MAX_CHARS = 6000;

// The element an internal link points at. crengine rewrites EPUB links to
// "#id" (ids prefixed per file) in its single DOM; other links have no target.
static ldomNode *link_target(ldomNode *a) {
    lString32 href = a->getAttributeValue(attr_href);
    if (href.length() < 2 || href[0] != '#') return NULL;
    ldomDocument *d = a->getDocument();
    lString32 id = href.substr(1);
    ldomNode *target = d->getNodeById(d->getAttrValueIndex(id.c_str()));
    if (target) return target;
    // The id itself is never %-encoded, but a link to it can be (as in
    // LVDocView::goLink).
    lString32 decoded = DecodeHTMLUrlString(id);
    return decoded == id ? NULL : d->getNodeById(d->getAttrValueIndex(decoded.c_str()));
}

static bool same(ldomNode *a, ldomNode *b) {
    return a && b && a->getDataIndex() == b->getDataIndex();
}

static bool inline_node(ldomNode *n) {
    if (!n->isElement()) return true;
    lvdom_element_render_method m = n->getRendMethod();
    return m == erm_inline || m == erm_invisible;
}

// The nearest block (paragraph, list item, section) holding n.
static ldomNode *block_of(ldomNode *n) {
    while (n && inline_node(n)) n = n->getParentNode();
    return n;
}

static bool has_token(lString32 value, const char *const *words) {
    value.lowercase();
    int start = 0;
    for (int i = 0; i <= value.length(); ++i) {
        if (i < value.length() && value[i] != ' ' && value[i] != '\t' && value[i] != '\n') continue;
        if (i > start) {
            lString32 token = value.substr(start, i - start);
            for (const char *const *w = words; *w; ++w)
                if (token == Utf8ToUnicode(*w)) return true;
        }
        start = i + 1;
    }
    return false;
}

static const char *const NOTEREF_TYPES[] = {"noteref", "note", "doc-noteref", NULL};
static const char *const NOTE_TYPES[] = {"footnote", "endnote", "rearnote", "note", "footnotes", "endnotes",
    "rearnotes", "doc-footnote", "doc-endnote", "doc-endnotes", NULL};

// EPUB3 epub:type / ARIA role on the link, FB2's <a type="note">.
static bool marked_source(ldomNode *a) {
    return has_token(a->getAttributeValue(attr_type), NOTEREF_TYPES)
        || has_token(a->getAttributeValue(attr_role), NOTEREF_TYPES);
}

// The same markup on the target or a container of it, or FB2's notes body.
static bool marked_target(ldomNode *t) {
    for (ldomNode *n = t; n && !n->isRoot(); n = n->getParentNode()) {
        if (!n->isElement()) continue;
        if (has_token(n->getAttributeValue(attr_type), NOTE_TYPES)
                || has_token(n->getAttributeValue(attr_role), NOTE_TYPES))
            return true;
        lUInt16 id = n->getNodeId();
        if (id == el_body) {
            lString32 name = n->getAttributeValue(attr_name);
            name.lowercase();
            return name == cs32("notes") || name == cs32("comments");
        }
        if (id == el_DocFragment) break;
    }
    return false;
}

static bool label_trim(lChar32 c) {
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == 0xA0 || c == '[' || c == ']' || c == '('
        || c == ')' || c == '{' || c == '}';
}

// Text without soft hyphens, surrounding spaces and brackets: "[12]" is "12".
static lString32 bare(lString32 s) {
    s = removeSoftHyphens(s);
    int a = 0, b = s.length();
    while (a < b && label_trim(s[a])) a++;
    while (b > a && label_trim(s[b - 1])) b--;
    return s.substr(a, b - a);
}

static ldomNode *first_text(ldomNode *n) {
    if (!n->isElement()) return n;
    for (int i = 0; i < n->getChildCount(); ++i)
        if (ldomNode *t = first_text(n->getChildNode(i))) return t;
    return NULL;
}

static int vertical(ldomNode *n) {
    css_style_ref_t st = n->getStyle();
    if (st.isNull() || st->vertical_align.type != css_val_unspecified) return 0;
    if (st->vertical_align.value == css_va_super) return 1;
    if (st->vertical_align.value == css_va_sub) return 2;
    return 0;
}

// Set as a superscript: <sup>, or vertical-align: super from the book's CSS.
static bool raised(ldomNode *n) {
    for (; n && inline_node(n); n = n->getParentNode()) {
        if (!n->isElement()) continue;
        if (n->getNodeId() == el_sup || vertical(n) == 1) return true;
    }
    return false;
}

// What a footnote marker looks like: "12", "*", "†", or anything short raised.
static bool note_label(const lString32 &label, bool superscript) {
    if (label.empty() || label.length() > 6) return false;
    if (superscript) return true;
    bool digits = true, symbols = true;
    for (int i = 0; i < label.length(); ++i) {
        lChar32 c = label[i];
        digits = digits && c >= '0' && c <= '9';
        symbols = symbols && (c == '*' || c == '#' || c == 0x2020 || c == 0x2021 || c == 0xA7 || c == 0xB6
            || c == 0x2016);
    }
    return digits || symbols;
}

// Whether link points at the marker a, or an inline container of it up to
// its paragraph: a footnote's way back.
static bool points_at(ldomNode *link, ldomNode *a) {
    ldomNode *t = link_target(link);
    if (!t) return false;
    ldomNode *stop = block_of(a);
    for (ldomNode *n = a; n; n = n->getParentNode()) {
        if (same(n, t)) return true;
        if (same(n, stop)) break;
    }
    return false;
}

static bool links_back(ldomNode *n, ldomNode *a) {
    if (!n->isElement()) return false;
    if (n->getNodeId() == el_a && points_at(n, a)) return true;
    for (int i = 0; i < n->getChildCount(); ++i)
        if (links_back(n->getChildNode(i), a)) return true;
    return false;
}

static bool heading(ldomNode *n) {
    lUInt16 id = n->getNodeId();
    return (id >= el_h1 && id <= el_h6) || id == el_title;
}

// A heading other than the note's own number ("12" over note 12).
static bool other_heading(ldomNode *n, const lString32 &label) {
    if (!n->isElement()) return false;
    if (heading(n)) return bare(n->getText()) != label;
    for (int i = 0; i < n->getChildCount(); ++i)
        if (other_heading(n->getChildNode(i), label)) return true;
    return false;
}

static lString32 block_text(ldomNode *n) {
    lString32 text = removeSoftHyphens(n->getText(' ', NOTE_MAX_CHARS + 1));
    text.trim();
    return text;
}

// The block a link target stands for: the paragraph, list item or section
// holding it, the next block after an empty anchor block, or a whole file's
// body for a link to a file.
static ldomNode *note_block(ldomNode *t) {
    if (t->isElement() && t->getNodeId() == el_DocFragment) {
        for (int i = 0; i < t->getChildCount(); ++i) {
            ldomNode *c = t->getChildNode(i);
            if (c->isElement() && c->getNodeId() == el_body) return c;
        }
        return t;
    }
    ldomNode *b = block_of(t);
    for (int tries = 0; b && tries < 2 && block_text(b).empty(); ++tries) {
        ldomNode *parent = b->getParentNode();
        if (!parent) break;
        ldomNode *next = NULL;
        for (int i = b->getNodeIndex() + 1; i < parent->getChildCount() && !next; ++i) {
            ldomNode *c = parent->getChildNode(i);
            if (c->isElement()) next = c;
        }
        if (!next) break;
        b = next;
    }
    return b;
}

static void escape(const lString32 &text, lString8 &out) {
    lString8 s = UnicodeToUtf8(removeSoftHyphens(text));
    for (int i = 0; i < s.length(); ++i) {
        char c = s[i];
        if (c == '&') out << "&amp;";
        else if (c == '<') out << "&lt;";
        else if (c == '>') out << "&gt;";
        else out.append(1, c);
    }
}

// The note as simple HTML for Verso's text renderer: blocks, line breaks,
// bold, italic, super/subscript (from the book's computed styles). Images,
// hidden elements, the link back to the marker and a heading that only
// repeats the marker are left out.
static void write_note(ldomNode *n, ldomNode *a, const lString32 &label, lString8 &out, bool italic, bool bold) {
    if (!n->isElement()) {
        escape(n->getText(), out);
        return;
    }
    lvdom_element_render_method m = n->getRendMethod();
    if (m == erm_invisible) return;
    lUInt16 id = n->getNodeId();
    if (id == el_img || id == el_image) return;
    if (id == el_br) {
        out << "<br>";
        return;
    }
    if (id == el_a && points_at(n, a)) return;
    if (heading(n) && bare(n->getText()) == label) return;
    css_style_ref_t st = n->getStyle();
    bool it = !st.isNull() && st->font_style == css_fs_italic;
    bool bo = !st.isNull() && st->font_weight >= 600 && st->font_weight < 1000;
    int script = vertical(n);
    if (id == el_sup) script = 1;
    if (id == el_sub) script = 2;
    const char *block = m == erm_inline ? NULL : heading(n) ? "h4" : id == el_blockquote ? "blockquote" : "div";
    if (block) out << "<" << block << ">";
    if (it && !italic) out << "<i>";
    if (bo && !bold) out << "<b>";
    if (script) out << (script == 1 ? "<sup>" : "<sub>");
    for (int i = 0; i < n->getChildCount(); ++i) write_note(n->getChildNode(i), a, label, out, it, bo);
    if (script) out << (script == 1 ? "</sup>" : "</sub>");
    if (bo && !bold) out << "</b>";
    if (it && !italic) out << "</i>";
    if (block) out << "</" << block << ">";
}

// 1: show the target as a footnote; 2: jump to it. why names the rule.
static int classify(ldomNode *a, ldomNode *t, ldomNode *note, const lString32 &label, const char *&why) {
    if (!note) { why = "no block"; return 2; }
    lString32 text = block_text(note);
    if (text.empty()) { why = "empty"; return 2; }
    if (text.length() > NOTE_MAX_CHARS) { why = "long"; return 2; }
    if (marked_source(a) || marked_target(t)) { why = "marked"; return 1; }
    if (heading(note) || other_heading(note, label)) { why = "heading"; return 2; }
    // A link that is a whole paragraph is navigation: a contents entry.
    ldomNode *source = block_of(a);
    if (source && bare(source->getText()) == label) { why = "navigation"; return 2; }
    // Notes follow their markers; a link back up is the way back.
    if (ldomXPointerEx(t, 0).compare(ldomXPointerEx(a, 0)) < 0) { why = "backward"; return 2; }
    ldomNode *first = first_text(a);
    if (note_label(label, first && raised(first))) { why = "label"; return 1; }
    if (links_back(note, a)) { why = "backlink"; return 1; }
    why = "plain";
    return 2;
}

// Walks a page's DOM range once to collect images and/or internal links in
// document order (links matching LVDocView::getCurrentPageLinks, including an
// <a> wrapping the page's first text node). isImage() covers <img>, <image>,
// <embed>, image <object>s and inline <svg>; the walk doesn't enter them, so
// an <image> inside an <svg> isn't listed apart from it.
static void scan_page_range(const LVRef<ldomXRange> &range, std::vector<ldomNode *> *images,
                            std::vector<ldomNode *> *anchors) {
    if (images) images->clear();
    if (anchors) anchors->clear();
    if (range.isNull()) return;
    class PageScanner : public ldomNodeCallback {
        std::vector<ldomNode *> *images;
        std::vector<ldomNode *> *anchors;
        std::vector<ldomNode *> seen;
        bool checked_first_text = false;
        void add_anchor(ldomNode *elem) {
            if (!elem || !elem->hasChildren()) return;
            for (ldomNode *prev : seen)
                if (prev == elem) return;
            seen.push_back(elem);
            anchors->push_back(link_target(elem) ? elem : NULL);
        }
    public:
        PageScanner(std::vector<ldomNode *> *img, std::vector<ldomNode *> *a) : images(img), anchors(a) {}
        virtual void onText(ldomXRange *r) {
            if (!anchors || checked_first_text) return;
            ldomNode *node = r->getStart().getNode();
            while (node && !node->isElement()) node = node->getParentNode();
            while (node && node->getNodeId() != el_a) node = node->getParentNode();
            if (node) add_anchor(node);
            checked_first_text = true;
        }
        virtual bool onElement(ldomXPointerEx *ptr) {
            ldomNode *elem = ptr->getNode();
            if (elem->isImage()) {
                if (images) images->push_back(elem);
                return false;
            }
            if (anchors && elem->getNodeId() == el_a)
                add_anchor(elem);
            return true;
        }
    };
    PageScanner scanner(images, anchors);
    range->forEach(&scanner);
}

// The range stops before its end node, so an image there is missed by the walk:
// the last thing on a page, or the whole of a picture-only page (start == end).
// The end can also be the next page's first node, hence the page check.
// Both page numbers are screens, so with two pages this is the end of the
// right page and an image starting the next screen is still left out.
static ldomNode *end_image(LVDocView *v, const LVRef<ldomXRange> &range) {
    if (range.isNull()) return NULL;
    ldomXPointer end = range->getEnd();
    ldomNode *node = end.getNode();
    if (!node || !node->isElement() || !node->isImage()) return NULL;
    return v->getBookmarkPage(end) == v->getCurPage() ? node : NULL;
}

// Where an image is drawn, in document coordinates. getRect gives its line's
// height, so the box comes from its formatted word in the final block, as
// LFormattedText::Draw places it; the line box is the fallback (floats).
static bool image_rect(ldomNode *node, lvRect &out) {
    ldomNode *final_node = node->getParentNode();
    while (final_node && final_node->getRendMethod() != erm_final)
        final_node = final_node->getParentNode();
    if (final_node) {
        RenderRectAccessor fmt(final_node);
        if (RENDER_RECT_HAS_FLAG(fmt, INNER_FIELDS_SET)) {
            lvRect rc;
            final_node->getAbsRect(rc, true);
            LFormattedTextRef txt;
            final_node->renderFinalBlock(txt, &fmt, fmt.getInnerWidth());
            for (int i = 0; !txt.isNull() && i < txt->GetLineCount(); ++i) {
                const formatted_line_t *line = txt->GetLineInfo(i);
                for (int j = 0; j < (int)line->word_count; ++j) {
                    const formatted_word_t *word = &line->words[j];
                    if (!(word->flags & LTEXT_WORD_IS_IMAGE)
                        || txt->GetSrcInfo(word->src_text_index)->object != node)
                        continue;
                    const int inset = getObjectFitInset(node, word->width, word->o.height);
                    out.left = rc.left + line->x + word->x + inset;
                    out.top = rc.top + line->y + line->baseline - word->o.height + word->y;
                    out.right = out.left + word->width - 2 * inset;
                    out.bottom = out.top + word->o.height;
                    return true;
                }
            }
        }
    }
    // Extended: the image's width, not a caret at its start.
    return ldomXPointer(node, 0).getRect(out, true);
}

// Keeps the images that have a rectangle in the window and lists those
// rectangles: rects[i] is where nodes[i] is drawn.
static void visible_images(LVDocView *v, std::vector<ldomNode *> &nodes, std::vector<VersoCreRect> &rects) {
    rects.clear();
    std::vector<ldomNode *> found;
    found.swap(nodes);
    for (ldomNode *node : found) {
        lvRect rc;
        if (!image_rect(node, rc)) continue;
        lvPoint a = rc.topLeft();
        lvPoint b = rc.bottomRight();
        if (v->docToWindowPoint(a) && v->docToWindowPoint(b, true) && b.x > a.x && b.y > a.y) {
            VersoCreRect r;
            r.left = a.x; r.top = a.y; r.right = b.x; r.bottom = b.y;
            rects.push_back(r);
            nodes.push_back(node);
        }
    }
}

// Keeps `found`, the images of the page shown, with their window rectangles.
static void keep_images(VersoCreDoc *doc, std::vector<ldomNode *> &found) {
    LVDocView *v = doc->view;
    visible_images(v, found, doc->image_rects);
    doc->image_nodes.swap(found);
    // Internal left page, on purpose: unique per screen (see page_bookmark),
    // so the cached images are not reused on the next screen.
    doc->images_page = v->getCurPage(true);
    layout_key(v, doc->images_hash, doc->images_partial);
}

// The page shown's images with their window rectangles, in doc->image_nodes
// and doc->image_rects, found once per page and layout.
static void current_images(VersoCreDoc *doc) {
    LVDocView *v = doc->view;
    LVRef<ldomXRange> range = page_range(doc, -1);
    lUInt32 hash, partial;
    layout_key(v, hash, partial);
    if (doc->images_page == v->getCurPage(true) && hash == doc->images_hash && partial == doc->images_partial)
        return;
    std::vector<ldomNode *> nodes;
    scan_page_range(range, &nodes, nullptr);
    if (ldomNode *end = end_image(v, range)) nodes.push_back(end);
    keep_images(doc, nodes);
}

// The size an image decodes at: its own, scaled to about `cap` pixels
// (never past them; only scalable images `grow`), keeping its aspect.
static void fit_pixels(int w, int h, long long cap, bool grow, int &ow, int &oh) {
    double s = std::sqrt((double)cap / ((double)w * h));
    if (!grow && s > 1) s = 1;
    ow = std::max(1, (int)(w * s));
    oh = std::max(1, (int)(h * s));
    while ((long long)ow * oh > cap) {
        if (ow >= oh) ow--; else oh--;
    }
}

// Receives decoded rows, composites them onto white (crengine's alpha is
// inverted: 0 opaque, 255 transparent) and box-averages them down to the
// output size one row at a time, so a large image is never held whole.
class WhiteDecoder : public LVImageDecoderCallback {
    int sw, sh, dw, dh, channels;
    bool target;
    uint8_t *out;
    std::vector<uint64_t> sums;
    std::vector<uint32_t> counts;
    int row = -1;
    void flush() {
        if (row < 0) return;
        uint8_t *dst = out + (size_t)row * dw * channels;
        for (int x = 0; x < dw; ++x) {
            if (!counts[x]) continue;
            for (int c = 0; c < channels; ++c)
                dst[x * channels + c] = (uint8_t)((sums[x * channels + c] + counts[x] / 2) / counts[x]);
        }
        std::fill(sums.begin(), sums.end(), 0);
        std::fill(counts.begin(), counts.end(), 0);
    }
public:
    // `target`: the source renders itself at dw x dh (scalable images).
    WhiteDecoder(int sw, int sh, int dw, int dh, int channels, bool target, uint8_t *out)
        : sw(target ? dw : sw), sh(target ? dh : sh), dw(dw), dh(dh), channels(channels), target(target), out(out),
          sums((size_t)dw * channels), counts(dw) {}
    virtual bool GetTargetSize(int &width, int &height) const {
        if (!target) return false;
        width = dw;
        height = dh;
        return true;
    }
    virtual void OnStartDecode(LVImageSource *) {}
    virtual bool OnLineDecoded(LVImageSource *, int y, lUInt32 *__restrict data) {
        if (y < 0 || y >= sh) return true;
        int dy = (int)((long long)y * dh / sh);
        if (dy != row) {
            flush();
            row = dy;
        }
        for (int x = 0; x < sw; ++x) {
            lUInt32 cl = data[x];
            unsigned a = 255 - ((cl >> 24) & 0xFF);
            unsigned r = (((cl >> 16) & 0xFF) * a + 255 * (255 - a) + 127) / 255;
            unsigned g = (((cl >> 8) & 0xFF) * a + 255 * (255 - a) + 127) / 255;
            unsigned b = ((cl & 0xFF) * a + 255 * (255 - a) + 127) / 255;
            int dx = (int)((long long)x * dw / sw);
            uint64_t *s = &sums[(size_t)dx * channels];
            if (channels == 1) {
                s[0] += (r * 299 + g * 587 + b * 114 + 500) / 1000;
            } else {
                s[0] += r; s[1] += g; s[2] += b;
            }
            counts[dx]++;
        }
        return true;
    }
    virtual void OnEndDecode(LVImageSource *, bool) { flush(); row = -1; }
};

static void collect_link_rects(LVDocView *v, const std::vector<ldomNode *> &anchors,
                               std::vector<VersoCreRect> &rects, std::vector<int> &ids) {
    rects.clear();
    ids.clear();
    for (size_t i = 0; i < anchors.size(); ++i) {
        if (!anchors[i]) continue;
        LVArray<lvRect> segments;
        ldomXRange(anchors[i], true).getSegmentRects(segments);
        for (int s = 0; s < segments.length(); ++s) {
            lvPoint a = segments[s].topLeft();
            lvPoint b = segments[s].bottomRight();
            if (v->docToWindowPoint(a) && v->docToWindowPoint(b, true) && b.x > a.x && b.y > a.y) {
                VersoCreRect r;
                r.left = a.x; r.top = a.y; r.right = b.x; r.bottom = b.y;
                rects.push_back(r);
                ids.push_back((int)i);
            }
        }
    }
}

// The links on the current screen that point inside the book.
static void current_links(VersoCreDoc *doc, std::vector<ldomNode *> &out) {
    scan_page_range(page_range(doc, -1), nullptr, &out);
}

// The text line under each of range's segment rectangles (document
// coordinates), from the formatted lines of the final blocks the range
// crosses: a segment spans its line box, so the line whose box it matches
// gives the baseline, and the first text word it covers gives the font
// (preferring one on the baseline over a superscript). Baseline -1 where no
// line matches (initial letters, legacy rendering).
static void segment_lines(ldomXRange &range, const std::vector<lvRect> &segs, std::vector<VersoCreLine> &out) {
    out.assign(segs.size(), VersoCreLine{-1, 0, 0});
    std::vector<ldomNode *> finals;
    ldomXPointerEx p(range.getStart());
    for (bool ok = p.isText() || p.nextText(); ok && p.compare(range.getEnd()) < 0; ok = p.nextText()) {
        ldomNode *f = p.getFinalNode();
        if (f && std::find(finals.begin(), finals.end(), f) == finals.end()) finals.push_back(f);
    }
    for (ldomNode *f : finals) {
        RenderRectAccessor fmt(f);
        if (!RENDER_RECT_HAS_FLAG(fmt, INNER_FIELDS_SET)) continue;
        lvRect rc;
        f->getAbsRect(rc, true);
        LFormattedTextRef txt;
        f->renderFinalBlock(txt, &fmt, fmt.getInnerWidth());
        for (int l = 0; !txt.isNull() && l < txt->GetLineCount(); ++l) {
            const formatted_line_t *line = txt->GetLineInfo(l);
            int top = rc.top + (int)line->y;
            for (int s = 0; s < (int)segs.size(); ++s) {
                const lvRect &seg = segs[s];
                if (out[s].baseline >= 0 || seg.top != top || seg.bottom != top + line->height) continue;
                const formatted_word_t *best = NULL;
                for (int w = 0; w < (int)line->word_count; ++w) {
                    const formatted_word_t *word = &line->words[w];
                    if (word->flags & (LTEXT_WORD_IS_IMAGE | LTEXT_WORD_IS_INLINE_BOX | LTEXT_WORD_IS_PAD)) continue;
                    int left = rc.left + line->x + word->x;
                    if (left >= seg.right || left + word->width <= seg.left) continue;
                    if (!best || best->y != 0) best = word;
                    if (best->y == 0) break;
                }
                LVFont *font = best ? (LVFont *)txt->GetSrcInfo(best->src_text_index)->t.font : NULL;
                if (!font) continue;
                out[s] = {top + line->baseline + best->y, font->getExtraMetric(font_metric_x_height),
                          font->getUnderlineOffset()};
            }
        }
    }
}

extern "C" {

int verso_cre_search_start(VersoCreDoc *doc, const char *query) {
    GUARD(-1, {
        doc->search_hits.clear();
        doc->search_status = 1;
        doc->search_page = 0;
        doc->search_found = 0;
        ldomDocument *d = doc->view->getDocument();
        lString32 pattern = Utf8ToUnicode(query);
        pattern.trim();
        if (!d || pattern.empty()) return -1;
        ldomXRange all(d->getRootNode(), true);
        doc->search_cursor = all.getStart();
        doc->search_end = all.getEnd();
        if (!doc->search_cursor.isText() && !doc->search_cursor.nextVisibleText()) return 0;
        doc->search_pattern = pattern;
        doc->search_word_start = letter_or_digit(pattern[0]);
        doc->search_marks = query_marks(pattern);
        doc->search_pattern_ends_with_mark = decomposes_to_trailing_mark(pattern.lastChar());
        doc->search_status = 0;
        return 0;
    })
}

int verso_cre_search_step(VersoCreDoc *doc, int max_ms) {
    GUARD(-1, {
        doc->search_hits.clear();
        LVDocView *v = doc->view;
        int pages = v->getPageCount(); // screens: search_page counts screens
        auto started = std::chrono::steady_clock::now();
        while (doc->search_status == 0) {
            // Search a few pages at a time, ending each chunk on a block boundary.
            ldomXPointerEx end;
            while (end.isNull() && doc->search_page < pages) {
                doc->search_page = std::min(pages, doc->search_page + SEARCH_PAGES_PER_CHUNK);
                if (doc->search_page >= pages) break;
                LVRef<ldomXRange> page = screen_range(v, doc->search_page);
                if (page.isNull()) continue;
                ldomXPointerEx boundary = block_boundary(page->getStart());
                if (boundary.isNull()) doc->search_page = pages;
                else if (boundary.compare(doc->search_cursor) > 0) end = boundary;
            }
            bool last = end.isNull();
            if (last) end = doc->search_end;
            ldomXRange range(doc->search_cursor, end);
            ldomXRangeList found;
            range.findText(doc->search_pattern, true, false, found, SEARCH_CHUNK_RANGES, 0, -1, false, false,
                           SEARCH_FLAGS | (doc->search_marks == SearchMarks::Ignore ? LDOM_FIND_TEXT_IGNORE_DIACRITICS : 0));
            for (int i = 0; i < found.length(); ++i) {
                if (doc->search_found == SEARCH_MAX_HITS) {
                    doc->search_status = 2;
                    break;
                }
                ldomXRange *r = found[i];
                ldomXPointerEx a = r->getStart();
                ldomXPointerEx b = r->getEnd();
                if (!a.isText() || !b.isText()) continue;
                if (doc->search_word_start && !starts_word(a)) continue;
                if (doc->search_marks == SearchMarks::Exact && hit_splits_marks(b, doc->search_pattern_ends_with_mark))
                    continue;
                VersoCreDoc::Hit hit;
                hit.start = a.toString();
                hit.end = b.toString();
                hit.match = removeSoftHyphens(r->getRangeText(' '));
                hit.before = removeSoftHyphens(block_text_before(a, SNIPPET_BEFORE));
                hit.after = removeSoftHyphens(block_text_after(b, SNIPPET_AFTER));
                hit.page = v->getBookmarkPage(a);
                hit.offset = offset_at(doc, a);
                doc->search_hits.push_back(hit);
                doc->search_found++;
            }
            if (doc->search_status == 0 && last) {
                doc->search_status = 1;
                doc->search_page = pages;
            }
            if (doc->search_status == 0) doc->search_cursor = end;
            auto elapsed = std::chrono::steady_clock::now() - started;
            if (std::chrono::duration_cast<std::chrono::milliseconds>(elapsed).count() >= max_ms) break;
        }
        return (int)doc->search_hits.size();
    })
}

int verso_cre_search_state(VersoCreDoc *doc, int *searched_pages) {
    GUARD(-1, {
        if (searched_pages) *searched_pages = doc->search_page;
        return doc->search_status;
    })
}

int verso_cre_search_hit(VersoCreDoc *doc, int index, int field, char *buf, int len) {
    GUARD(-1, {
        if (index < 0 || index >= (int)doc->search_hits.size()) return -1;
        const VersoCreDoc::Hit &hit = doc->search_hits[index];
        switch (field) {
            case VERSO_CRE_HIT_START: return copy_utf8(hit.start, buf, len);
            case VERSO_CRE_HIT_END: return copy_utf8(hit.end, buf, len);
            case VERSO_CRE_HIT_BEFORE: return copy_utf8(hit.before, buf, len);
            case VERSO_CRE_HIT_MATCH: return copy_utf8(hit.match, buf, len);
            case VERSO_CRE_HIT_AFTER: return copy_utf8(hit.after, buf, len);
            case VERSO_CRE_HIT_PAGE: return hit.page;
            case VERSO_CRE_HIT_OFFSET: return (int)hit.offset;
        }
        return -1;
    })
}

static void clear_geometry(VersoCreDoc *doc) {
    doc->selection_rects.clear();
    doc->selection_segments.clear();
    doc->selection_lines.clear();
    doc->selection_lines_ready = false;
}
// The window rectangles of `range` clipped to the page's `visible` range,
// into selection_rects; with `segments`, also what selection_lines needs.
static void page_geometry(VersoCreDoc *doc, ldomXRange range, ldomXRange &visible, bool segments) {
    LVDocView *v = doc->view;
    if (range.getStart().compare(visible.getStart()) < 0) range.setStart(visible.getStart());
    if (range.getEnd().compare(visible.getEnd()) > 0) range.setEnd(visible.getEnd());
    if (range.getStart().compare(range.getEnd()) >= 0) return;
    LVArray<lvRect> rects;
    range.getSegmentRects(rects);
    // A last line hanging into the bottom margin (text_to_footer) is marked
    // only down to the margin, not over the footer.
    int floor = v->getDocument()->getDocFlag(DOC_FLAG_VERSO_TEXT_TO_FOOTER)
        ? v->GetHeight() - v->getPageMargins().bottom : INT_MAX;
    for (int i = 0; i < rects.length(); ++i) {
        lvPoint a = rects[i].topLeft();
        lvPoint b = rects[i].bottomRight();
        if (!v->docToWindowPoint(a) || !v->docToWindowPoint(b, true)) continue;
        b.y = std::min(b.y, floor);
        if (b.x > a.x && b.y > a.y) {
            doc->selection_rects.push_back({a.x, a.y, b.x, b.y});
            if (segments) doc->selection_segments.push_back(rects[i]);
        }
    }
    if (segments) doc->selection_range = range;
}
// Whether the character at `p` sits in a run laid out right to left.
static bool laid_out_rtl(const ldomXPointer &p) {
    lvRect rect;
    int flags = RECT_CTX_NONE;
    return p.getRect(rect, false, false, &flags) && (flags & RECT_CTX_IS_RTL);
}
int verso_cre_select(VersoCreDoc *doc, int page, int mode, int x, int y,
                     const char *start, const char *end) {
    GUARD(-1, {
        clear_geometry(doc);
        doc->selection_start.clear(); doc->selection_end.clear(); doc->selection_text.clear();
        doc->context_units.clear();
        LVDocView *v = doc->view;
        if (page < 0 || page >= v->getPageCount() || mode < 0 || mode > 3) return -1;
        if (v->getCurPage() != page)
            v->goToPage(page, false, true, false);
        // 'page' is a screen; the visible range spans both its pages, so a
        // selection crossing the gutter keeps both geometry and handles.
        LVRef<ldomXRange> visible = screen_range(v, page);
        if (visible.isNull()) return 0;
        ldomXRange range;
        if (mode == 0 && !word_at(doc, lvPoint(x, y), range)) return 0;
        if (mode == 1 && !extend_at(v, lvPoint(x, y), range)) return 0;
        if (mode != 0) {
            if (!start || !end) return -1;
            ldomXPointerEx a = v->getDocument()->createXPointer(Utf8ToUnicode(start));
            ldomXPointerEx b = v->getDocument()->createXPointer(Utf8ToUnicode(end));
            if (a.isNull() || b.isNull() || !a.isText() || !b.isText()) return -1;
            if (a.getOffset() < 0 || b.getOffset() < 0 || a.getOffset() > a.getNode()->getText().length() || b.getOffset() > b.getNode()->getText().length()) return -1;
            ldomXRange anchor(a, b); anchor.sort();
            if (mode >= 2) range = anchor;
            else {
                if (anchor.getStart().compare(range.getStart()) < 0) range.setStart(anchor.getStart());
                if (anchor.getEnd().compare(range.getEnd()) > 0) range.setEnd(anchor.getEnd());
            }
        }
        if (range.isNull() || range.getStart().compare(range.getEnd()) >= 0) return 0;
        doc->selection_page = v->getBookmarkPage(range.getStart());
        doc->selection_offset = offset_at(doc, range.getStart());
        doc->selection_start = range.getStart().toString();
        doc->selection_end = range.getEnd().toString();
        if (mode == 0 || mode == 2) doc->selection_text = removeSoftHyphens(range.getRangeText());
        doc->selection_visible = 0;
        if (range.getStart().compare(visible->getStart()) >= 0 && range.getStart().compare(visible->getEnd()) < 0) doc->selection_visible |= 1;
        if (range.getEnd().compare(visible->getStart()) > 0 && range.getEnd().compare(visible->getEnd()) <= 0) doc->selection_visible |= 2;
        // Each handle sits on its endpoint's logical edge, which depends on the
        // direction its character was laid out in, not on the selection's text.
        if (laid_out_rtl(range.getStart())) doc->selection_visible |= 4;
        ldomXPointerEx last(range.getEnd());
        if (last.getOffset() > 0) last.setOffset(last.getOffset() - 1);
        else if (last.prevVisibleText()) last.setOffset(std::max(0, last.getNode()->getText().length() - 1));
        if (laid_out_rtl(last)) doc->selection_visible |= 8;
        // Only paint geometry is clipped. Full endpoints/text always survive.
        page_geometry(doc, range, *visible, mode == 3);
        return 1;
    })
}
long long verso_cre_selection_offset(VersoCreDoc *doc) {
    GUARD(-1, { return doc->selection_offset; })
}
int verso_cre_selection_text(VersoCreDoc *doc, int field, char *buf, int len) {
    GUARD(-1, {
        if (field == VERSO_CRE_SELECTION_START) return copy_utf8(doc->selection_start, buf, len);
        if (field == VERSO_CRE_SELECTION_END) return copy_utf8(doc->selection_end, buf, len);
        if (field == VERSO_CRE_SELECTION_TEXT) return copy_utf8(doc->selection_text, buf, len);
        if (field == VERSO_CRE_SELECTION_ENDPOINTS) return doc->selection_visible;
        if (field == VERSO_CRE_SELECTION_PAGE) return doc->selection_page;
        return -1;
    })
}
int verso_cre_selection_context(VersoCreDoc *doc, int *anchor, int *spaced) {
    GUARD(-1, {
        if (anchor) *anchor = doc->context_anchor;
        if (spaced) *spaced = doc->context_spaced ? 1 : 0;
        return (int)doc->context_units.size();
    })
}
int verso_cre_selection_unit(VersoCreDoc *doc, int index, int field, char *buf, int len) {
    GUARD(-1, {
        if (index < 0 || index >= (int)doc->context_units.size()) return -1;
        const VersoCreDoc::ContextUnit &u = doc->context_units[index];
        if (field == VERSO_CRE_SELECTION_START) return copy_utf8(u.start, buf, len);
        if (field == VERSO_CRE_SELECTION_END) return copy_utf8(u.end, buf, len);
        if (field == VERSO_CRE_SELECTION_TEXT) return copy_utf8(u.text, buf, len);
        return -1;
    })
}
int verso_cre_selection_lines(VersoCreDoc *doc, VersoCreLine *lines, int capacity) {
    GUARD(-1, {
        if (!doc->selection_lines_ready && !doc->selection_segments.empty()) {
            // The select left its page current, so window mapping matches.
            segment_lines(doc->selection_range, doc->selection_segments, doc->selection_lines);
            for (size_t i = 0; i < doc->selection_lines.size(); ++i) {
                VersoCreLine &line = doc->selection_lines[i];
                lvPoint base(doc->selection_segments[i].left, line.baseline);
                line.baseline = line.baseline >= 0 && doc->view->docToWindowPoint(base) ? base.y : -1;
            }
        }
        doc->selection_lines_ready = true;
        int n = (int)doc->selection_lines.size();
        if (lines && capacity > 0)
            std::copy_n(doc->selection_lines.begin(), std::min(n, capacity), lines);
        return n;
    })
}
int verso_cre_selection_rects(VersoCreDoc *doc, VersoCreRect *rects, int capacity) {
    GUARD(-1, {
        int n = (int)doc->selection_rects.size();
        if (rects && capacity > 0)
            std::copy_n(doc->selection_rects.begin(), std::min(n, capacity), rects);
        return n;
    })
}


int verso_cre_annotation_clear(VersoCreDoc *doc) {
    GUARD(-1, { doc->pending_annotations.clear(); return 0; })
}
int verso_cre_annotation_check(VersoCreDoc *doc, const char *start, const char *end) {
    GUARD(-1, {
        doc->checked_start = doc->checked_end = ldomXPointerEx();
        doc->checked_text.clear();
        if (!start || !end) return -1;
        auto *d = doc->view->getDocument();
        ldomXPointerEx a = d->createXPointer(Utf8ToUnicode(start));
        ldomXPointerEx b = d->createXPointer(Utf8ToUnicode(end));
        if (a.isNull() || b.isNull() || !a.isText() || !b.isText()) return -1;
        if (a.getOffset() < 0 || b.getOffset() < 0 || a.getOffset() > a.getNode()->getText().length() || b.getOffset() > b.getNode()->getText().length()) return -1;
        if (a.compare(b) >= 0) return -1;
        doc->checked_text = UnicodeToUtf8(removeSoftHyphens(ldomXRange(a, b).getRangeText()));
        doc->checked_start = a;
        doc->checked_end = b;
        return doc->checked_text.length();
    })
}
int verso_cre_annotation_checked_text(VersoCreDoc *doc, char *buf, int len) {
    GUARD(-1, {
        const lString8 &text = doc->checked_text;
        return copy_lstring8(text, buf, len);
    })
}
// The page an annotation starts on; `last` gets the page a highlight ends on
// (the start page for a bookmark). An end with no place on screen counts as
// running to the last page, so callers never miss a page it may paint.
static int annotation_pages(LVDocView *v, const VersoCreDoc::Annotation &a, int *last) {
    int page = v->getBookmarkPage(a.start);
    if (last) {
        int end = a.painted ? v->getBookmarkPage(a.end) : page;
        if (end == 0 && a.painted && ldomXPointer(a.end).toPoint().y < 0) end = v->getPageCount() - 1;
        *last = std::max(page, end);
    }
    return page;
}
int verso_cre_annotation_keep(VersoCreDoc *doc, int id, int painted, int *last, long long *offset) {
    GUARD(-1, {
        if (doc->checked_start.isNull()) return -1;
        if (offset) *offset = offset_at(doc, doc->checked_start);
        doc->pending_annotations.push_back({id, doc->checked_start, doc->checked_end, painted != 0});
        return annotation_pages(doc->view, doc->pending_annotations.back(), last);
    })
}
int verso_cre_annotation_kept(VersoCreDoc *doc, int index, int *page, int *last, long long *offset) {
    GUARD(-1, {
        if (index < 0 || index >= (int)doc->annotations.size()) return -1;
        const auto &a = doc->annotations[index];
        int first = annotation_pages(doc->view, a, last);
        if (page) *page = first;
        if (offset) *offset = offset_at(doc, a.start);
        return a.id;
    })
}
int verso_cre_annotation_finish(VersoCreDoc *doc) {
    GUARD(-1, {
        doc->annotations.swap(doc->pending_annotations);
        doc->pending_annotations.clear();
        std::stable_sort(doc->annotations.begin(), doc->annotations.end(), [](const VersoCreDoc::Annotation &a, const VersoCreDoc::Annotation &b) {
            return a.start.compare(b.start) < 0;
        });
        // Prefix maximum of painted ends. An unpainted entry carries the
        // previous maximum (or its own start, which keeps the sequence sorted).
        doc->annotation_max_end.clear();
        for (const auto &a : doc->annotations) {
            auto end = a.painted ? a.end : a.start;
            if (!doc->annotation_max_end.empty() && (!a.painted || doc->annotation_max_end.back().compare(end) > 0)) end = doc->annotation_max_end.back();
            doc->annotation_max_end.push_back(end);
        }
        return 0;
    })
}
int verso_cre_annotation_order(VersoCreDoc *doc, int index) {
    GUARD(-1, { return index >= 0 && index < (int)doc->annotations.size() ? doc->annotations[index].id : -1; })
}
int verso_cre_annotation_page(VersoCreDoc *doc, int page, int *ids, int *kept, int capacity) {
    GUARD(-1, {
        auto visible = page_range(doc, page);
        if (visible.isNull()) return 0;
        const auto &a = doc->annotations;
        // Prefix maximum ends skip every interval wholly before this page,
        // including nested/overlapping ranges. Starts bound the other edge.
        auto first = std::upper_bound(doc->annotation_max_end.begin(), doc->annotation_max_end.end(), visible->getStart(),
            [](const ldomXPointerEx &p, const ldomXPointerEx &q) { return p.compare(q) < 0; });
        int count = 0;
        for (size_t i = first - doc->annotation_max_end.begin(); i < a.size(); ++i) {
            if (a[i].start.compare(visible->getEnd()) >= 0) break;
            if (!a[i].painted || a[i].end.compare(visible->getStart()) <= 0) continue;
            if (ids && count < capacity) ids[count] = a[i].id;
            if (kept && count < capacity) kept[count] = (int)i;
            count++;
        }
        return count;
    })
}
int verso_cre_annotation_geometry(VersoCreDoc *doc, int page, int kept) {
    GUARD(-1, {
        clear_geometry(doc);
        LVDocView *v = doc->view;
        if (kept < 0 || kept >= (int)doc->annotations.size() || page != v->getCurPage()) return -1;
        auto visible = page_range(doc, page);
        if (visible.isNull()) return -1;
        const auto &a = doc->annotations[kept];
        ldomXRange range(a.start, a.end);
        if (range.isNull() || range.getStart().compare(range.getEnd()) >= 0) return -1;
        page_geometry(doc, range, *visible, true);
        return (int)doc->selection_rects.size();
    })
}
// The first text position at or after `p`: a page start can point at an
// element, and its text begins in the first text node inside or after it.
static ldomXPointerEx first_text(ldomXPointerEx p) {
    if (p.isNull() || p.isText()) return p;
    if (!p.nextText()) return ldomXPointerEx();
    return p;
}
static bool is_space(lChar32 c) {
    return c <= 0x20 || c == 0xA0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200A) || c == 0x2028 || c == 0x2029
        || c == 0x202F || c == 0x205F || c == 0x3000;
}
static lString8 range_text(const ldomXPointerEx &a, const ldomXPointerEx &b) {
    return UnicodeToUtf8(removeSoftHyphens(ldomXRange(a, b).getRangeText()));
}
int verso_cre_page_opening(VersoCreDoc *doc, const char *start, int max_chars) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        doc->opening_start.clear();
        doc->opening_end.clear();
        doc->opening_text.clear();
        doc->opening_offset = -1;
        ldomXPointer bm;
        int page;
        if (start && *start) {
            // A saved position (an imported bookmark): it must still be a
            // laid-out position in this book, checked as bookmark_check does.
            ldomXPointerEx a = v->getDocument()->createXPointer(Utf8ToUnicode(start));
            if (a.isNull() || a.toPoint().y < 0) return -1;
            if (a.isText() && (a.getOffset() < 0 || a.getOffset() > a.getNode()->getText().length())) return -1;
            bm = a;
            page = v->getBookmarkPage(bm);
            if (page < 0 || page >= v->getPageCount()) return -1;
        } else {
            bm = v->getBookmark();
            page = v->getCurPage();
        }
        doc->opening_start = bm.toString();
        doc->opening_offset = offset_at(doc, ldomXPointerEx(bm));
        // Screens: the opening words run to the end of this screen's right
        // page (a bookmark on the right page included), bounded below.
        auto visible = screen_range(v, page);
        if (bm.isNull() || visible.isNull()) return 0;
        // The range's end can be the first line of the next page (crengine
        // counts a line starting at the page's bottom edge), so the next
        // page's start bounds the page when it comes first.
        ldomXPointerEx page_end = visible->getEnd();
        if (page + 1 < v->getPageCount()) {
            auto next = screen_range(v, page + 1);
            if (!next.isNull() && !next->getStart().isNull() && ldomXPointerEx(next->getStart()).compare(page_end) < 0)
                page_end = next->getStart();
        }
        ldomXPointerEx first = first_text(ldomXPointerEx(bm));
        if (first.isNull() || first.compare(page_end) >= 0) return 0;
        // Walk the page's text a character at a time, remembering where the
        // last word ended. A new block counts as a space between words.
        ldomXPointerEx p = first;
        ldomXPointerEx word_end;
        ldomXPointerEx end;
        int count = 0;
        bool seen = false;
        bool in_word = false;
        ldomNode *block = p.getThisBlockNode();
        for (;;) {
            ldomNode *node = p.getNode();
            const lString32 text = node->getText();
            int limit = page_end.getNode() == node ? std::min(page_end.getOffset(), (int)text.length()) : text.length();
            int i = std::max(0, p.getOffset());
            for (; i < limit && count < max_chars; ++i) {
                lChar32 c = text[i];
                if (c == 0xAD) continue;
                ++count;
                if (is_space(c)) {
                    if (in_word) { word_end = p; word_end.setOffset(i); }
                    in_word = false;
                } else {
                    seen = in_word = true;
                }
            }
            end = p;
            end.setOffset(i);
            if (count >= max_chars || i < (int)text.length()) {
                // At the limit or the page end. Unless the next character is a
                // space, the cut may split a word (or a word hyphenated across
                // pages): end on the last word boundary when there is one.
                bool mid_word = in_word && (i >= (int)text.length() || !is_space(text[i]));
                if (mid_word && !word_end.isNull()) end = word_end;
                break;
            }
            ldomXPointerEx next = p;
            if (!next.nextText() || next.compare(page_end) >= 0) break;
            if (next.getThisBlockNode() != block) {
                if (in_word) word_end = end;
                in_word = false;
                ++count;
                block = next.getThisBlockNode();
            }
            p = next;
            if (count >= max_chars) {
                if (!word_end.isNull()) end = word_end;
                break;
            }
        }
        if (!seen || end.isNull() || first.compare(end) >= 0) return 0;
        doc->opening_end = end.toString();
        doc->opening_text = removeSoftHyphens(ldomXRange(first, end).getRangeText());
        return UnicodeToUtf8(doc->opening_text).length();
    })
}
long long verso_cre_page_opening_offset(VersoCreDoc *doc) {
    GUARD(-1, { return doc->opening_offset; })
}
int verso_cre_page_opening_text(VersoCreDoc *doc, int field, char *buf, int len) {
    GUARD(-1, {
        if (field == VERSO_CRE_OPENING_START) return copy_utf8(doc->opening_start, buf, len);
        if (field == VERSO_CRE_OPENING_END) return copy_utf8(doc->opening_end, buf, len);
        if (field == VERSO_CRE_OPENING_TEXT) return copy_utf8(doc->opening_text, buf, len);
        return -1;
    })
}
int verso_cre_bookmark_check(VersoCreDoc *doc, const char *start, const char *end) {
    GUARD(-1, {
        doc->checked_start = doc->checked_end = ldomXPointerEx();
        doc->checked_text.clear();
        if (!start || !*start || !end) return -1;
        auto *d = doc->view->getDocument();
        ldomXPointerEx a = d->createXPointer(Utf8ToUnicode(start));
        if (a.isNull() || a.toPoint().y < 0) return -1;
        if (a.isText() && (a.getOffset() < 0 || a.getOffset() > a.getNode()->getText().length())) return -1;
        ldomXPointerEx b = a;
        if (*end) {
            b = d->createXPointer(Utf8ToUnicode(end));
            if (b.isNull() || !b.isText() || b.getOffset() < 0 || b.getOffset() > b.getNode()->getText().length()) return -1;
            ldomXPointerEx text = first_text(a);
            if (text.isNull() || text.compare(b) >= 0) return -1;
            doc->checked_text = range_text(text, b);
        }
        doc->checked_start = a;
        doc->checked_end = b;
        return doc->checked_text.length();
    })
}
static lString32 cache_dir_saved;
static lvsize_t cache_max_saved = 0;

// Abort instead of crengine's default exit(code), so fatal errors produce a
// SIGABRT crash report/backtrace instead of racing C++ static destructors
// against the UI thread.
static void verso_cre_fatal_error(int errorCode, const char *errorText) {
    fprintf(stderr, "FATAL ERROR #%d: %s\n", errorCode, errorText ? errorText : "");
    std::abort();
}

// Passes errors on to the app. Starts at its level: CRLog::setLogLevel logs
// a warning about the change.
class VersoCreLog : public CRLog {
    void (*logger)(const char *);

public:
    explicit VersoCreLog(void (*logger)(const char *)) : logger(logger) { curr_level = LL_ERROR; }

protected:
    void log(const char *, const char *msg, va_list args) override {
        char text[1024];
        vsnprintf(text, sizeof(text), msg, args);
        logger(text);
    }
};
static void (*app_logger)(const char *) = nullptr;

void verso_cre_set_logger(void (*logger)(const char *)) {
    app_logger = logger;
}

// The first monospace face (first_monospace_face), found again only after
// fonts are registered: every layout's settings name it. getFaceList leaves
// out the fonts a book embeds, so opening a book doesn't change it.
static lString8 mono_face;
static bool mono_face_known = false;

int verso_cre_init(const char *hyph_dir, const char *cache_dir, int cache_max_bytes) {
    GUARD(-1, {
        crSetFatalErrorHandler(verso_cre_fatal_error);
        if (app_logger) {
            CRLog::setLogger(new VersoCreLog(app_logger));
        } else {
            CRLog::setStderrLogger();
            CRLog::setLogLevel(CRLog::LL_ERROR);
        }
        mono_face_known = false;
        if (!InitFontManager(lString8()))
            return -1;
        if (hyph_dir) {
            // crengine lists the folder only when its path ends in '/'. Without
            // one it finds no patterns and falls back to guessing breaks
            // ("kee-per") in every language.
            lString32 dir = Utf8ToUnicode(hyph_dir);
            LVAppendPathDelimiter(dir);
            HyphMan::initDictionaries(dir);
        }
        // Hyphenate with the patterns of each book's (and each element's) language.
        TextLangMan::setEmbeddedLangsEnabled(true);
        TextLangMan::setHyphenationEnabled(true);
        ldomDocCache::setKeepTop(false);
        if (cache_dir && cache_max_bytes > 0) {
            cache_dir_saved = Utf8ToUnicode(cache_dir);
            cache_max_saved = (lvsize_t)cache_max_bytes;
            ldomDocCache::init(cache_dir_saved, cache_max_saved);
        }
        return 0;
    })
}

int verso_cre_hyphenate(const char *lang, const char *word, char *buf, int len) {
    GUARD(-1, {
        lString32 w = Utf8ToUnicode(word);
        int n = w.length();
        std::vector<lUInt16> widths(n);
        for (int i = 0; i < n; i++)
            widths[i] = (lUInt16)(i + 1);
        std::vector<lUInt8> flags(n, 0);
        // Use the language's pattern method directly; getHyphMethod() respects
        // the global TextLangMan hyphenation toggle that verso_cre_typography
        // flips per document.
        HyphMethod *method = TextLangMan::getTextLangCfg(Utf8ToUnicode(lang), true)->getDefaultHyphMethod();
        method->hyphenate(w.c_str(), n, widths.data(), flags.data(), 0, 0xFFFF, 1);
        lString32 out;
        for (int i = 0; i < n; i++) {
            out << w[i];
            if (flags[i] & LCHAR_ALLOW_HYPH_WRAP_AFTER)
                out << U"-";
        }
        return copy_utf8(out, buf, len);
    })
}

int verso_cre_cache_reload(void) {
    GUARD(-1, {
        if (cache_dir_saved.empty())
            return -1;
        // init() replaces the in-memory index with the one on disk, drops
        // entries whose files are gone and deletes cache files it doesn't list.
        return ldomDocCache::init(cache_dir_saved, cache_max_saved) ? 0 : -1;
    })
}
int verso_cre_cache_init(const char *cache_dir, int cache_max_bytes) {
    GUARD(-1, {
        if (!cache_dir || cache_max_bytes <= 0)
            return -1;
        cache_dir_saved = Utf8ToUnicode(cache_dir);
        cache_max_saved = (lvsize_t)cache_max_bytes;
        return ldomDocCache::init(cache_dir_saved, cache_max_saved) ? 0 : -1;
    })
}
void verso_cre_cache_keep_top(int keep) {
    ldomDocCache::setKeepTop(keep != 0);
}
int verso_cre_save_cache(VersoCreDoc *doc) {
    // Creates the cache file if layout didn't, then writes everything
    // unsaved; a file crengine doesn't cache (too small) is left alone.
    GUARD(-1, { return doc->view->updateCache() == CR_ERROR ? -1 : 0; })
}

int verso_cre_register_font(const char *path) {
    mono_face_known = false;
    GUARD(-1, { return fontMan->RegisterFont(lString8(path)) ? 0 : -1; })
}

int verso_cre_describe_font(const char *path, char *buf, int len) {
    GUARD(-1, {
        lString8 text = fontMan->DescribeFontFile(lString8(path));
        return copy_lstring8(text, buf, len);
    })
}

int verso_cre_register_font_faces(const char *path, const char *description) {
    mono_face_known = false;
    GUARD(-1, { return fontMan->RegisterFontFaces(lString8(path), lString8(description)); })
}

unsigned int verso_cre_font_list_hash(void) {
    GUARD(0, { return fontMan->GetFontListHash(-1); })
}

int verso_cre_set_fallback_font_faces(const char *faces) {
    GUARD(-1, { return fontMan->SetFallbackFontFaces(lString8(faces ? faces : "")) ? 0 : -1; })
}

int verso_cre_get_fallback_font_faces(char *buf, int len) {
    GUARD(-1, {
        lString8 text = fontMan->GetFallbackFontFaces();
        return copy_lstring8(text, buf, len);
    })
}

static lString8 find_monospace_face() {
    lString32Collection faces;
    fontMan->getFaceList(faces);
    for (int i = 0; i < faces.length(); ++i) {
        lString8 file;
        int face_index = 0, family = 0;
        bool math = false, emojis = false;
        if (fontMan->getFontFileNameAndFaceIndex(
                faces[i], false, false, file, face_index, family, math, emojis)
            && family == css_ff_monospace) {
            lString8 name = UnicodeToUtf8(faces[i]);
            LVFontRef font = fontMan->GetFont(16, 400, false, css_ff_monospace, name);
            LVFont::glyph_info_t glyph;
            // Skip symbol-only monospace fonts (e.g. Kindle MonospaceSymbol) that lack ASCII letters.
            if (!font.isNull() && font->getGlyphInfo('a', &glyph) && font->getGlyphInfo('0', &glyph)) {
                return name;
            }
        }
    }
    return lString8();
}

static lString8 first_monospace_face() {
    if (!mono_face_known) {
        mono_face = find_monospace_face();
        mono_face_known = true;
    }
    return mono_face;
}

VersoCreDoc *verso_cre_new(int width, int height, int dpi) {
    GUARD(nullptr, {
        LVDocView *v = new LVDocView(-1, true);
        v->setViewMode(DVM_PAGES, 1);
        v->setPageHeaderInfo(0); // no crengine status bar; Verso draws its own
        // crengine clamps font sizes to 72 px by default: 17 pt at 300 dpi.
        // Typography::SIZE bounds the size; this only keeps crengine out of it.
        v->setMaxFontSize(512);
        CRPropRef props = LVCreatePropsContainer();
        props->setInt(PROP_RENDER_DPI, dpi);      // CSS units scale with the screen
        // PROP_RENDER_DPI already scales CSS and native image sizes to screen DPI.
        // Disable crengine's legacy zoom-in/out multipliers, which otherwise double
        // small block images and double/triple inline images at >=32/>=50 px fonts.
        props->setInt(PROP_IMG_SCALING_ZOOMIN_BLOCK_MODE, 0);
        props->setInt(PROP_IMG_SCALING_ZOOMIN_BLOCK_SCALE, 1);
        props->setInt(PROP_IMG_SCALING_ZOOMIN_INLINE_MODE, 0);
        props->setInt(PROP_IMG_SCALING_ZOOMIN_INLINE_SCALE, 1);
        props->setInt(PROP_IMG_SCALING_ZOOMOUT_BLOCK_MODE, 0);
        props->setInt(PROP_IMG_SCALING_ZOOMOUT_BLOCK_SCALE, 1);
        props->setInt(PROP_IMG_SCALING_ZOOMOUT_INLINE_MODE, 0);
        props->setInt(PROP_IMG_SCALING_ZOOMOUT_INLINE_SCALE, 1);
        props->setInt(PROP_FONT_KERNING, 2);      // HarfBuzz light (see verso_cre_set_shaping)
        // No PROP_FONT_HINTING: the mode is the font manager's, shared by every
        // view, so setting it here would reset the reader's choice on each book
        // (see verso_cre_set_hinting). The manager starts on the autohinter.
        props->setInt(PROP_EMBEDDED_STYLES, 1);
        props->setInt(PROP_EMBEDDED_FONTS, 1);
        lString8 mono = first_monospace_face();
        if (!mono.empty())
            props->setString(PROP_FONT_FAMILY_FACES, (lString8("|||||") + mono).c_str());
        // Justified spaces shrink to 75% at most (as KOReader); at crengine's
        // default of 50% the words of a tight line run together.
        props->setInt(PROP_FORMAT_MIN_SPACE_CONDENSING_PERCENT, 75);
        props->setInt(PROP_MIN_FILE_SIZE_TO_CACHE, 0); // cache every book (see crsetup.h)
        v->propsApply(props);
        v->Resize(width, height);
        verso_max_image_pixels = width * height; // caps SVGs without a target size
        VersoCreDoc *doc = new VersoCreDoc();
        doc->view = v;
        return doc;
    })
}

void verso_cre_free(VersoCreDoc *doc) {
    if (!doc)
        return;
    try {
        doc->view->close();
        delete doc->view;
    } catch (...) {
    }
    delete doc;
}

int verso_cre_set_stylesheet_file(VersoCreDoc *doc, const char *path) {
    GUARD(-1, {
        lString8 css;
        if (!LVLoadStylesheetFile(Utf8ToUnicode(path), css))
            return -1;
        doc->css = css;
        doc->view->setStyleSheet(css, false);
        return 0;
    })
}

int verso_cre_append_stylesheet(VersoCreDoc *doc, const char *css) {
    GUARD(-1, {
        if (!doc || !css)
            return -1;
        if (*css) {
            if (!doc->css.empty())
                doc->css << "\n";
            doc->css << css;
        }
        doc->view->setStyleSheet(doc->css, false);
        return 0;
    })
}

void verso_cre_set_shaping(VersoCreDoc *doc, int mode) {
    try {
        set_int(doc->view, PROP_FONT_KERNING, mode);
    } catch (...) {
    }
}

void verso_cre_set_hinting(VersoCreDoc *doc, int mode) {
    try {
        set_int(doc->view, PROP_FONT_HINTING, mode);
    } catch (...) {
    }
}

void verso_cre_set_font_face(VersoCreDoc *doc, const char *face) {
    try {
        set_str(doc->view, PROP_FONT_FACE, face);
    } catch (...) {
    }
}

void verso_cre_set_font_size(VersoCreDoc *doc, int px) {
    try {
        LVDocView *v = doc->view;
        if (!v->getDocument()) {
            v->setFontSize(px);
            return;
        }
        // Re-layout keeps the page *number*; keep the reading position instead.
        ldomXPointer pos = v->getBookmark();
        v->setFontSize(px);
        render(doc);
        if (!pos.isNull()) {
            v->goToBookmark(pos);
            v->SetPos(pos.toPoint().y); // goToBookmark is lazy (as in KOReader's cre.cpp)
        }
    } catch (...) {
    }
}

int verso_cre_get_font_size(VersoCreDoc *doc) {
    GUARD(0, { return doc->view->getFontSize(); })
}

void verso_cre_set_margins(VersoCreDoc *doc, int left, int top, int right, int bottom) {
    try {
        lvRect rc(left, top, right, bottom);
        doc->view->setPageMargins(rc);
    } catch (...) {
    }
}

void verso_cre_set_line_spacing(VersoCreDoc *doc, int percent) {
    try {
        doc->view->setDefaultInterlineSpace(percent);
    } catch (...) {
    }
}

void verso_cre_set_hanging_punctuation(VersoCreDoc *doc, int on) {
    try {
        set_int(doc->view, PROP_FLOATING_PUNCTUATION, on ? 1 : 0);
    } catch (...) {
    }
}

void verso_cre_set_size(VersoCreDoc *doc, int width, int height) {
    try {
        doc->view->Resize(width, height);
        if (!doc->view->IsRendered()) forget_page(doc);
        verso_max_image_pixels = width * height;
    } catch (...) {
    }
}

int verso_cre_load(VersoCreDoc *doc, const char *path, const char *fallback_lang) {
    GUARD(-1, {
        forget_page(doc);
        if (!doc->view->LoadDocument(path) || !doc->view->getDocument())
            return -1;
        // Default hyphenation language: the book's own (e.g. "ru", "en-GB"),
        // else the caller's (a TXT declares none), else English.
        lString32 lang = doc->view->getLanguage();
        if (lang.empty() && fallback_lang && *fallback_lang)
            lang = Utf8ToUnicode(fallback_lang);
        if (lang.empty())
            lang = U"en";
        TextLangMan::setMainLang(lang);
        set_str(doc->view, PROP_TEXTLANG_MAIN_LANG, UnicodeToUtf8(lang).c_str());
        return 0;
    })
}

int verso_cre_load_html(VersoCreDoc *doc, const char *html, int html_len,
                        const char *base_dir, const char *file_name, const char *lang) {
    GUARD(-1, {
        if (!doc || !html || html_len <= 0 || !base_dir || !file_name || !*file_name)
            return -1;
        LVStreamRef stream = LVCreateMemoryStream((void *)html, html_len, true, LVOM_READ);
        if (stream.isNull())
            return -1;
        forget_page(doc);
        doc->view->Clear();
        lString32 dir = Utf8ToUnicode(base_dir);
        lString32 fn = Utf8ToUnicode(file_name);
        CRPropRef props = doc->view->getDocProps();
        props->setString(DOC_PROP_FILE_PATH, dir);
        props->setString(DOC_PROP_FILE_NAME, fn);
        props->setString(DOC_PROP_FILE_SIZE, lString32::itoa((int)stream->GetSize()));
        props->setHex(DOC_PROP_FILE_CRC32, stream->getcrc32());
        if (!doc->view->LoadDocument(stream, false) || !doc->view->getDocument())
            return -1;
        // LVDocView::m_container is private, so attach the folder container on
        // the parsed ldomDocument (checked first by image and file lookups).
        LVContainerRef container = LVOpenDirectory(dir.c_str());
        if (!container.isNull())
            doc->view->getDocument()->setContainer(container);
        lString32 doc_lang = (lang && *lang) ? Utf8ToUnicode(lang) : doc->view->getLanguage();
        if (doc_lang.empty())
            doc_lang = U"en";
        doc->view->getDocProps()->setString(DOC_PROP_LANGUAGE, doc_lang);
        TextLangMan::setMainLang(doc_lang);
        set_str(doc->view, PROP_TEXTLANG_MAIN_LANG, UnicodeToUtf8(doc_lang).c_str());
        return 0;
    })
}

void verso_cre_render(VersoCreDoc *doc) {
    try {
        render(doc);
    } catch (...) {
    }
}

int verso_cre_laid_out(VersoCreDoc *doc) {
    GUARD(0, { return doc->view->versoLaidOut() ? 1 : 0; })
}

void verso_cre_set_storage_factor(float factor) {
    setStorageMaxUncompressedSizeFactor(factor);
}

int verso_cre_page_count(VersoCreDoc *doc) {
    GUARD(0, { return doc->view->getPageCount(); })
}

int verso_cre_current_page(VersoCreDoc *doc) {
    GUARD(0, { return doc->view->getCurPage(); })
}

int verso_cre_go_to_page(VersoCreDoc *doc, int page) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        if (!v->IsRendered()) forget_page(doc); // goToPage lays out first
        // regulateTwoPages: a page past the end clamps to the last crengine
        // page, which can be a screen's right one.
        bool moved = v->goToPage(page, false, false, true);
        if (v->getPageCount() <= 0) return -1; // goToPage kept the bookmark
        // What goToPage(.., true) does, keeping the bookmark for page_info.
        // The view's bookmark is what a relayout (a new size or settings)
        // returns to, so it must stay current (checkPos, lvdocview.cpp).
        ldomXPointer bm = v->getBookmark();
        v->setBookmark(bm);
        keep_page_bookmark(doc, v->getCurPage(true), bm);
        return moved ? 0 : -1;
    })
}

// Images on the gray page are dithered to the panel's 16 grays
// (setDitherImages, crengine's dither_o8x8): rounded instead, the faint noise
// of scanned pages turns into blotches. Verso's own pictures use the same map
// (gfx/dither.rs).
int verso_cre_draw(VersoCreDoc *doc, uint8_t *buf, int width, int height, int stride, int dark) {
    GUARD(-1, {
        doc->view->Resize(width, height);
        check_render(doc);
        if (stride == width) {
            LVGrayDrawBuf draw(width, height, 8, buf);
            draw.setSmoothScalingImages(true);
            draw.setDitherImages(true);
            if (dark)
                draw.setInvertImages(true);
            doc->view->Draw(draw, false);
        } else {
            std::vector<uint8_t> tmp((size_t)width * height);
            LVGrayDrawBuf draw(width, height, 8, tmp.data());
            draw.setSmoothScalingImages(true);
            draw.setDitherImages(true);
            if (dark)
                draw.setInvertImages(true);
            doc->view->Draw(draw, false);
            for (int y = 0; y < height; y++)
                memcpy(buf + (size_t)y * stride, tmp.data() + (size_t)y * width, width);
        }
        return 0;
    })
}

static void cre32_to_rgba_row(const lUInt32 *src, uint8_t *dst, int width) {
    for (int x = 0; x < width; x++) {
        lUInt32 px = src[x];
        uint8_t *p = dst + (size_t)x * 4;
        p[0] = (uint8_t)((px >> 16) & 0xFF);
        p[1] = (uint8_t)((px >> 8) & 0xFF);
        p[2] = (uint8_t)(px & 0xFF);
        p[3] = 0xFF;
    }
}

int verso_cre_draw_rgba(VersoCreDoc *doc, uint8_t *buf, int width, int height, int stride, int dark) {
    GUARD(-1, {
        if (!buf || width <= 0 || height <= 0 || stride < width * 4)
            return -1;
        doc->view->Resize(width, height);
        check_render(doc);
        if (stride == width * 4 && (((uintptr_t)buf) & 3) == 0) {
            LVColorDrawBuf draw(width, height, buf, 32);
            draw.setSmoothScalingImages(true);
            if (dark) {
                draw.setInvertImages(true);
                draw.setInvertColors(true);
            }
            doc->view->Draw(draw, false);
            for (int y = 0; y < height; y++) {
                uint8_t *row = buf + (size_t)y * stride;
                cre32_to_rgba_row((const lUInt32 *)row, row, width);
            }
        } else {
            LVColorDrawBuf draw(width, height, 32);
            draw.setSmoothScalingImages(true);
            if (dark) {
                draw.setInvertImages(true);
                draw.setInvertColors(true);
            }
            doc->view->Draw(draw, false);
            for (int y = 0; y < height; y++) {
                const lUInt32 *src = (const lUInt32 *)draw.GetScanLine(y);
                cre32_to_rgba_row(src, buf + (size_t)y * stride, width);
            }
        }
        return 0;
    })
}

int verso_cre_get_prop(VersoCreDoc *doc, const char *key, char *buf, int buf_len) {
    GUARD(0, {
        lString32 value;
        if (!strcmp(key, "title"))
            value = doc->view->getTitle();
        else if (!strcmp(key, "authors"))
            value = doc->view->getAuthors();
        else if (!strcmp(key, "language"))
            value = doc->view->getLanguage();
        return copy_utf8(value, buf, buf_len);
    })
}


int verso_cre_position(VersoCreDoc *doc, char *buf, int len) {
    GUARD(-1, { return copy_utf8(doc->view->getBookmark().toString(), buf, len); })
}
int verso_cre_page_position(VersoCreDoc *doc, char *buf, int len) {
    GUARD(-1, { return copy_lstring8(doc->page_position, buf, len); })
}
int verso_cre_restore(VersoCreDoc *doc, const char *position) {
    GUARD(-1, {
        ldomXPointer pos = doc->view->getDocument()->createXPointer(Utf8ToUnicode(position));
        if (pos.isNull() || pos.toPoint().y < 0) return -1;
        doc->view->goToBookmark(pos);
        doc->view->SetPos(pos.toPoint().y);
        return 0;
    })
}
// Characters of text before `pos`, counting every text node in document
// order. Text offsets depend only on the book, not the layout. A pointer at
// an element counts from the first text inside or after it. -1 if unknown.
static long long text_offset(VersoCreDoc *doc, const ldomXPointer &pos) {
    if (!doc->offsets_collected) collect_offsets(doc);
    return offset_at(doc, ldomXPointerEx(pos));
}
int verso_cre_progress(VersoCreDoc *doc) {
    GUARD(0, {
        long long offset = text_offset(doc, doc->view->getBookmark());
        if (offset < 0) return 0;
        return std::min(10000, (int)(offset * 10000 / (long long)doc->text_length));
    })
}
long long verso_cre_text_offset(VersoCreDoc *doc, const char *position) {
    GUARD(-1, {
        if (!position) return text_offset(doc, doc->view->getBookmark());
        ldomXPointer pos = doc->view->getDocument()->createXPointer(Utf8ToUnicode(position));
        return text_offset(doc, pos);
    })
}
long long verso_cre_text_length(VersoCreDoc *doc) {
    GUARD(-1, {
        if (!doc->offsets_collected) collect_offsets(doc);
        return (long long)doc->text_length;
    })
}
int verso_cre_hidden_ranges(VersoCreDoc *doc, VersoCreRange *out, int capacity) {
    GUARD(-1, {
        if (!doc->offsets_collected) collect_offsets(doc);
        int n = (int)doc->hidden_ranges.size();
        if (out && capacity > 0) {
            int count = std::min(n, capacity);
            for (int i = 0; i < count; ++i) out[i] = doc->hidden_ranges[i];
        }
        return n;
    })
}
int verso_cre_pages(VersoCreDoc *doc, uint16_t *starts, uint16_t *flows, int capacity) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        LVRendPageList *pages = v->getPageList();
        // One entry per screen: getPageCount() maps screens,
        // getInternalPageNumber converts back. The page list itself stays
        // internal, below.
        int n = v->getPageCount();
        if (capacity > 0 && (starts || flows)) {
            int count = std::min(n, capacity);
            // The units of LVTocItem::_percent (updatePageNumbers).
            long long h = starts ? v->GetFullHeight() : 0;
            for (int i = 0; i < count; ++i) {
                LVRendPageInfo *page = (*pages)[v->getInternalPageNumber(i)];
                if (starts) {
                    long long y = h > 0 ? (long long)page->start * 10000 / h : 0;
                    starts[i] = (uint16_t)std::max(0LL, std::min(10000LL, y));
                }
                if (flows) {
                    // Main text on the right page makes the screen main: the
                    // app may skip a screen in another flow when turning.
                    int right = v->getInternalPageNumber(i, true);
                    bool main = two_pages_visible(v) && right < pages->length() && (*pages)[right]->flow == 0;
                    flows[i] = main ? 0 : page->flow;
                }
            }
        }
        return n;
    })
}
int verso_cre_has_non_linear_flows(VersoCreDoc *doc) {
    GUARD(0, {
        return doc->view->hasNonLinearFlows() ? 1 : 0;
    })
}
int verso_cre_page_info(VersoCreDoc *doc, const char *skip_pos, char *pos_buf, int pos_len,
                        VersoCrePageInfo *out) {
    GUARD(-1, {
        if (!doc || !out) return -1;
        LVDocView *v = doc->view;
        ldomXPointer bm = page_bookmark(doc);
        int page = v->getCurPage();
        doc->page_position = UnicodeToUtf8(bm.toString());
        out->page = page;
        out->position_len = copy_lstring8(doc->page_position, pos_buf, pos_len);
        if (page == 0) {
            out->progress = 0;
            out->text_offset = 0;
        } else if (skip_pos && !doc->offsets_collected
                   && strcmp(doc->page_position.c_str(), skip_pos) == 0) {
            out->progress = -1;
            out->text_offset = -1;
        } else {
            long long off = text_offset(doc, bm);
            out->text_offset = off;
            out->progress = (off >= 0 && doc->text_length > 0)
                ? std::min(10000, (int)(off * 10000 / (long long)doc->text_length))
                : 0;
        }
        std::vector<ldomNode *> anchors;
        std::vector<ldomNode *> images;
        LVRef<ldomXRange> range = page_range(doc, -1);
        scan_page_range(range, &images, &anchors);
        if (ldomNode *end = end_image(v, range)) images.push_back(end);
        out->has_images = images.empty() ? 0 : 1;
        collect_link_rects(v, anchors, doc->link_rects, doc->link_ids);
        out->link_rects = (int)doc->link_rects.size();
        keep_images(doc, images);
        out->image_rects = (int)doc->image_rects.size();
        return 0;
    })
}
// Hands text settings to the view; the next render lays out what they change.
static void apply_typography(VersoCreDoc *doc, const VersoCreTypography *t) {
    LVDocView *v = doc->view;
    const char *face = t->face;
    CRPropRef props = LVCreatePropsContainer();
    props->setString(PROP_FONT_FACE, face);
    props->setInt(PROP_EMBEDDED_FONTS, t->publisher);
    props->setInt(PROP_EMBEDDED_STYLES, t->book_styles);
    props->setInt(PROP_VERSO_TEXT_ALIGN, t->alignment);
    props->setInt(PROP_VERSO_TEXT_TO_FOOTER, t->text_to_footer);
    props->setInt(PROP_FONT_BASE_WEIGHT, t->weight);
    props->setInt(PROP_TEXTLANG_HYPHENATION_ENABLED, t->hyphenate);
    props->setInt(PROP_FORMAT_SPACE_WIDTH_SCALE_PERCENT, t->word_spacing);
    lString8 mono = first_monospace_face();
    if (!mono.empty())
        props->setString(PROP_FONT_FAMILY_FACES, (lString8("|||||") + mono).c_str());
    v->propsApply(props);
    // propsApply() keeps the embedded-styles flag for the next document
    // only; an open one needs the command. Sync alignment flags too in
    // case m_props already held the same value.
    if (v->getDocument()) {
        if (v->getDocument()->getDocFlag(DOC_FLAG_ENABLE_INTERNAL_STYLES) != (t->book_styles != 0))
            v->doCommand(DCMD_SET_INTERNAL_STYLES, t->book_styles);
        v->getDocument()->setDocFlag(DOC_FLAG_VERSO_ALIGN_LEFT, t->alignment == 1);
        v->getDocument()->setDocFlag(DOC_FLAG_VERSO_ALIGN_JUSTIFY, t->alignment == 2);
        v->getDocument()->setDocFlag(DOC_FLAG_VERSO_TEXT_TO_FOOTER, t->text_to_footer != 0);
    }
    // Global, like the base weight: glyphs are cached per gamma, layout isn't.
    fontMan->SetGammaIndex(t->gamma_index);
    v->setFontSize(t->px);
    v->setDefaultInterlineSpace(t->line_spacing);
    v->setPageMargins(lvRect(t->margin, t->top, t->margin, t->bottom));
    // onlyIfSane off: the caller decides and passes the result in;
    // crengine's own fallback would desync it from the Rust side.
    v->setTwoVisiblePagesAsOnePageNumber(true);
    v->setVisiblePageCount(t->two_pages ? 2 : 1, false);
    lString8 css = doc->css;
    if (!t->publisher) {
        lString8 escaped;
        for (const char *p = face; *p; ++p) {
            if (*p == '\'' || *p == '\\') escaped << "\\";
            escaped << lString8(p, 1);
        }
        css << "\n* { font-family: '" << escaped << "' !important; }\n";
        css << "code, pre, kbd, samp, tt { font-family: monospace !important; }\n";
    }
    // Indent only a paragraph that follows another, as printed books do: the
    // first one after a heading, a picture or a break stays flush.
    if (t->paragraphs == 1)
        css << "\np { text-indent: 0 !important; margin-top: 0 !important; margin-bottom: 0 !important; }"
               "\np + p { text-indent: 1.2em !important; }";
    else if (t->paragraphs == 2 || t->paragraphs == 3) {
        // lString8 has no float output: write percent/100 as "1.05em".
        int gap = t->paragraph_spacing < 0 ? 0 : t->paragraph_spacing;
        css << "\np { text-indent: 0 !important; margin-top: 0 !important; margin-bottom: "
            << lString8::itoa(gap / 100) << "." << lString8::itoa(gap % 100 / 10) << lString8::itoa(gap % 10)
            << "em !important; }";
        if (t->paragraphs == 3)
            css << "\np + p { text-indent: 1.2em !important; }";
    }
    if (!t->book_margins)
        css << "\nbody { margin: 0 !important; padding: 0 !important; }";
    // The interline scale multiplies the book's own line heights; without them
    // it scales the font's.
    if (!t->book_line_spacing)
        css << "\n* { line-height: inherit !important; }";
    v->setStyleSheet(css, false);
}
// Drops what lists pages of the old layout. Text offsets stay: they count
// DOM text, which no layout changes.
static void forget_layout(VersoCreDoc *doc) {
    doc->toc.clear();
    doc->toc_pending.clear();
    doc->search_hits.clear(); doc->search_status = 1;
}
int verso_cre_typography(VersoCreDoc *doc, const VersoCreTypography *t) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        ldomXPointer pos = v->getDocument() ? v->getBookmark() : ldomXPointer();
        apply_typography(doc, t);
        if (v->getDocument()) {
            render(doc);
            if (!pos.isNull()) {
                v->goToBookmark(pos);
                v->SetPos(pos.toPoint().y);
            }
        }
        forget_layout(doc);
        return 0;
    })
}
// Partial re-layout, after KOReader: crengine lays out only the sections it
// draws. Both a step and the final layout return to the anchor itself, kept as
// the view's bookmark (SetPos doesn't save the page top over it), so repeated
// steps don't drift back a page each. In partial mode, goToPage(.., true)
// would replace that bookmark before Draw() repositions on it, and getToc()
// marks the cache file stale, which would save the partial layout into it.
static void go_to_anchor(LVDocView *v, const ldomXPointer &pos) {
    v->goToBookmark(pos);
    v->SetPos(pos.toPoint().y, false);
}
// The <DocFragment> (EPUB section) holding `pos`, or NULL.
static ldomNode *fragment_of(ldomDocument *dom, const ldomXPointer &pos) {
    ldomNode *body = dom->getRootNode()->getChildNode(0);
    ldomNode *n = pos.getNode();
    while (n && n->getParentNode() != body) n = n->getParentNode();
    return n && n->getNodeId() == el_DocFragment ? n : NULL;
}
int verso_cre_partial_begin(VersoCreDoc *doc, const char *position) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        ldomDocument *dom = v->getDocument();
        if (!dom || !position) return -1;
        ldomXPointer anchor = dom->createXPointer(Utf8ToUnicode(position));
        if (anchor.isNull()) return -1;
        if (dom->isPartialRerenderingEnabled()) {
            doc->partial_anchor = anchor;
            return 1;
        }
        check_render(doc);
        // Needs a cache file and two or more sections.
        if (!dom->canBePartiallyRerendered()) return 0;
        // A section with most of the book (a cover, then one long body) would
        // pay for a full layout on each step and again at the end.
        ldomNode *section = fragment_of(dom, anchor);
        if (!section) return 0;
        lvRect rc;
        section->getAbsRect(rc);
        if ((long long)rc.height() * 5 > (long long)v->GetFullHeight() * 4) return 0;
        if (!dom->enablePartialRerendering(true)) return 0;
        doc->partial_anchor = anchor;
        return 1;
    })
}
int verso_cre_partial_active(VersoCreDoc *doc) {
    GUARD(0, {
        ldomDocument *dom = doc->view->getDocument();
        return dom && dom->isPartialRerenderingEnabled() ? 1 : 0;
    })
}
int verso_cre_typography_partial(VersoCreDoc *doc, const VersoCreTypography *t) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        ldomDocument *dom = v->getDocument();
        if (!dom || !dom->isPartialRerenderingEnabled()) return -1;
        apply_typography(doc, t);
        render(doc); // only notes the change: drawing lays out the section shown
        go_to_anchor(v, doc->partial_anchor);
        forget_layout(doc);
        return 0;
    })
}
int verso_cre_partial_finish(VersoCreDoc *doc, const VersoCreTypography *t) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        ldomDocument *dom = v->getDocument();
        if (!dom || !dom->isPartialRerenderingEnabled()) return -1;
        // Read before disabling clears it: settings applied but never drawn
        // leave no partial layout, so disabling reports nothing to redo.
        bool delayed = dom->isRerenderingDelayed(false);
        bool redo = dom->enablePartialRerendering(false);
        ldomXPointer anchor = doc->partial_anchor;
        doc->partial_anchor = ldomXPointer();
        if (t) apply_typography(doc, t);
        // Lays out the whole book when anything changed; else a no-op.
        if (redo || delayed) v->requestRender();
        check_render(doc);
        if (!anchor.isNull()) go_to_anchor(v, anchor);
        forget_layout(doc);
        return 0;
    })
}
int verso_cre_gamma(int gamma_index) {
    GUARD(-1, {
        fontMan->SetGammaIndex(gamma_index);
        return 0;
    })
}
int verso_cre_toc_count(VersoCreDoc *doc) {
    GUARD(-1, {
        doc->toc.clear(); collect_toc(doc->view->getToc(), doc->toc);
        return (int)doc->toc.size();
    })
}
int verso_cre_toc_resolve(VersoCreDoc *doc, int restart, int count) {
    GUARD(-1, {
        ldomDocument *dom = doc->view->getDocument();
        if (!dom) return 1;
        LVTocItem *root = dom->getToc();
        if (restart) doc->toc_pending.clear();
        // getToc()'s own test: loaded from the cache with pages for this
        // layout, or worked out since.
        if (dom->isTocFromCacheValid() && root->hasValidPageNumbers(doc->view->getVisiblePageNumberCount())) {
            doc->toc_pending.clear();
            return 1;
        }
        if (doc->toc_pending.empty()) {
            collect_toc(root, doc->toc_pending);
            doc->toc_pending.push_back(root);
            doc->toc_next = 0;
        }
        size_t end = std::min(doc->toc_pending.size(), doc->toc_next + (size_t)std::max(count, 1));
        for (; doc->toc_next < end; ++doc->toc_next) doc->view->updatePageNumber(doc->toc_pending[doc->toc_next]);
        if (doc->toc_next < doc->toc_pending.size()) return 0;
        doc->toc_pending.clear();
        // As getToc() does: the cache saves the pages, and they count as valid.
        dom->setCacheFileStale(true);
        dom->setTocFromCacheValid();
        return 1;
    })
}
int verso_cre_toc_entry(VersoCreDoc *doc, int index, int field, char *buf, int len) {
    GUARD(-1, {
        if (index < 0 || index >= (int)doc->toc.size()) return -1;
        LVTocItem *item = doc->toc[index];
        if (field == VERSO_CRE_TOC_NAME) return copy_utf8(item->getName(), buf, len);
        // The path and page getToc() worked out (and the cache keeps):
        // neither resolves the entry's node again. An entry with no node has
        // an empty path and page -1; it stays listed on the first page, as
        // getBookmarkPage of its null pointer put it.
        if (field == VERSO_CRE_TOC_POSITION) return copy_utf8(item->getPath(), buf, len);
        if (field == VERSO_CRE_TOC_PAGE) return std::max(0, item->getPage());
        // Ten-thousandths of the book's height, from the same pass (and
        // cache) as the page; negative when unknown.
        if (field == VERSO_CRE_TOC_Y) return item->getPercent();
        return item->getLevel();
    })
}
int verso_cre_pagemap_count(VersoCreDoc *doc) {
    GUARD(-1, {
        ldomDocument *dom = doc->view->getDocument();
        if (!dom) return 0;
        LVPageMap *pm = dom->getPageMap();
        // Only the publisher's map. A cache written by an older Verso may
        // hold a synthetic one, which isn't document-provided: ignored. And
        // the view's getPageMap() below would resolve it and mark the cache
        // stale for nothing.
        if (!pm->isDocumentProvided() || pm->getChildCount() == 0) return 0;
        pm = doc->view->getPageMap();
        return pm ? pm->getChildCount() : 0;
    })
}
int verso_cre_pagemap_entry(VersoCreDoc *doc, int index, int field, char *buf, int len) {
    GUARD(-1, {
        LVPageMap *pm = doc->view->getPageMap();
        if (!pm || index < 0 || index >= pm->getChildCount()) return -1;
        LVPageMapItem *item = pm->getChild(index);
        if (field == VERSO_CRE_PAGEMAP_LABEL) return copy_utf8(item->getLabel(), buf, len);
        if (field == VERSO_CRE_PAGEMAP_PAGE) return item->getPage();
        return -1;
    })
}
int verso_cre_images(VersoCreDoc *doc) {
    GUARD(0, {
        LVDocView *v = doc->view;
        if (!two_pages_visible(v)) return v->getCurrentPageImageCount();
        // crengine's count covers the left internal page only; count the
        // whole screen instead, as page_info's scan does.
        LVRef<ldomXRange> range = page_range(doc, -1);
        std::vector<ldomNode *> images;
        scan_page_range(range, &images, nullptr);
        if (ldomNode *end = end_image(v, range)) images.push_back(end);
        return (int)images.size();
    })
}
int verso_cre_embedded_fonts(VersoCreDoc *doc) {
    GUARD(0, { return doc->view->getDocument()->getEmbeddedFontList().length(); })
}
struct CachedFont {
    lString8 name;
    lString8 file;
    bool has_file;
};
static std::vector<CachedFont> cached_fonts;

int verso_cre_font_count(void) {
    GUARD(0, {
        cached_fonts.clear();
        lString32Collection faces;
        fontMan->getFaceList(faces);
        cached_fonts.reserve(faces.length());
        for (int i = 0; i < faces.length(); ++i) {
            CachedFont entry;
            entry.name = UnicodeToUtf8(faces[i]);
            lString8 file;
            int face_index;
            int family;
            bool math;
            bool emojis;
            entry.has_file = fontMan->getFontFileNameAndFaceIndex(
                faces[i], false, false, file, face_index, family, math, emojis);
            if (entry.has_file) entry.file = file;
            cached_fonts.push_back(std::move(entry));
        }
        return (int)cached_fonts.size();
    })
}
int verso_cre_font_name(int index, char *buf, int len) {
    GUARD(-1, {
        if (index < 0 || index >= (int)cached_fonts.size()) return -1;
        return copy_lstring8(cached_fonts[index].name, buf, len);
    })
}

int verso_cre_font_file(int index, char *buf, int len) {
    GUARD(-1, {
        if (index < 0 || index >= (int)cached_fonts.size() || !cached_fonts[index].has_file) return -1;
        return copy_lstring8(cached_fonts[index].file, buf, len);
    })
}

void verso_cre_fonts_clear(void) {
    try {
        cached_fonts.clear();
        cached_fonts.shrink_to_fit();
    } catch (...) {
    }
}
int verso_cre_page_links(VersoCreDoc *doc, int page, VersoCreRect *rects, int *links, int capacity) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        if (!rects) {
            doc->link_rects.clear();
            doc->link_ids.clear();
            if (page < 0 || page >= v->getPageCount()) return -1;
            if (v->getCurPage() != page)
                v->goToPage(page, false, true, false);
            std::vector<ldomNode *> anchors;
            current_links(doc, anchors);
            collect_link_rects(v, anchors, doc->link_rects, doc->link_ids);
        } else {
            int n = std::min((int)doc->link_rects.size(), capacity);
            std::copy_n(doc->link_rects.begin(), n, rects);
            if (links) std::copy_n(doc->link_ids.begin(), n, links);
        }
        return (int)doc->link_rects.size();
    })
}

int verso_cre_page_images(VersoCreDoc *doc, int page, VersoCreRect *rects, int capacity) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        if (!rects) {
            if (page < 0 || page >= v->getPageCount()) {
                forget_images(doc);
                return -1;
            }
            if (v->getCurPage() != page)
                v->goToPage(page, false, true, false);
            current_images(doc);
        } else {
            int n = std::min((int)doc->image_rects.size(), capacity);
            std::copy_n(doc->image_rects.begin(), n, rects);
        }
        return (int)doc->image_rects.size();
    })
}

int verso_cre_image_decode(VersoCreDoc *doc, int page, int image, int channels, int max_pixels,
                           int scalable_pixels, int *width, int *height, uint8_t *buf, int len) {
    GUARD(-1, {
        LVDocView *v = doc->view;
        if (page < 0 || page >= v->getPageCount() || (channels != 1 && channels != 3) || max_pixels <= 0)
            return -1;
        if (v->getCurPage() != page)
            v->goToPage(page, false, true, false);
        current_images(doc);
        if (image < 0 || image >= (int)doc->image_nodes.size()) return -1;
        LVImageSourceRef img = doc->image_nodes[image]->getObjectImageSource();
        if (img.isNull()) return -1;
        int sw = img->GetWidth();
        int sh = img->GetHeight();
        if (sw <= 0 || sh <= 0) return -1;
        bool scalable = img->IsScalable();
        int dw = 0;
        int dh = 0;
        if (scalable)
            fit_pixels(sw, sh, std::max(1, std::min(scalable_pixels, max_pixels)), true, dw, dh);
        else
            fit_pixels(sw, sh, max_pixels, false, dw, dh);
        if (width) *width = dw;
        if (height) *height = dh;
        if (!buf) return 0;
        long long need = (long long)dw * dh * channels;
        if (len < need) return -1;
        memset(buf, 255, need); // white under what WhiteDecoder leaves unwritten
        WhiteDecoder decoder(sw, sh, dw, dh, channels, scalable, buf);
        return img->Decode(&decoder) ? 0 : -1;
    })
}

int verso_cre_link(VersoCreDoc *doc, int page, int link) {
    GUARD(-1, {
        doc->link_target.clear(); doc->link_label.clear(); doc->link_note.clear(); doc->link_rule.clear();
        LVDocView *v = doc->view;
        if (page < 0 || page >= v->getPageCount()) return -1;
        if (v->getCurPage() != page)
            v->goToPage(page, false, true, false);
        std::vector<ldomNode *> anchors;
        current_links(doc, anchors);
        if (link < 0 || link >= (int)anchors.size()) return -1;
        ldomNode *a = anchors[link];
        if (!a) return 0;
        ldomNode *t = link_target(a);
        if (!t) return 0;
        doc->link_target = ldomXPointer(t, 0).toString();
        lString32 label = bare(a->getText());
        doc->link_label = label;
        ldomNode *note = note_block(t);
        const char *why = "";
        int kind = classify(a, t, note, label, why);
        doc->link_rule = why;
        if (kind == 1) write_note(note, a, label, doc->link_note, false, false);
        return kind;
    })
}

int verso_cre_link_text(VersoCreDoc *doc, int field, char *buf, int len) {
    GUARD(-1, {
        if (field == VERSO_CRE_LINK_TARGET) return copy_utf8(doc->link_target, buf, len);
        if (field == VERSO_CRE_LINK_LABEL) return copy_utf8(doc->link_label, buf, len);
        const lString8 &text = field == VERSO_CRE_LINK_NOTE ? doc->link_note : doc->link_rule;
        if (field != VERSO_CRE_LINK_NOTE && field != VERSO_CRE_LINK_RULE) return -1;
        return copy_lstring8(text, buf, len);
    })
}
} // extern "C"
