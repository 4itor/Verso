//! What `verso-book` hands the reader: `Page`, the highlight bands
//! `Paint` (`prepare`, `draw`), the requests that name a displayed page
//! (`SelectionRequest`, `LinkRequest`, `ImageRequest`, `OpeningRequest`,
//! `LocateRequest`, `SearchRequest`), `Resolved` and `SharedFonts`.
use super::pool::PixelBuf;
use super::*;

#[derive(Clone, Debug)]
pub struct Page {
    pub generation: u64,
    pub number: usize,
    /// The part of a PDF page shown, of `parts` in its view; books have
    /// one part per page.
    pub part: usize,
    pub parts: usize,
    /// `Gray8` (1 byte/px) or `Color32` (4 bytes/px, opaque RGBA).
    pub color: ColorMode,
    pub pixels: PixelBuf,
    pub position: Position,
    pub progress: u32,
    /// Characters of text before the page, when known (see `Document::text_offset`).
    pub offset: Option<u64>,
    pub images: bool,
    /// A PDF page shown as a panel (Panels view on a comic).
    pub panels: bool,
    /// A PDF page shown as a Grid quarter (Grid view, Panels off).
    pub grid: bool,
    /// Where the part drawn is placed on the screen and which source
    /// pixels (at `scale` per point) it holds; a long-press maps back
    /// through it. None for books.
    pub part_at: Option<(Point, Rect, f32)>,
    pub annotation_revision: u64,
    /// The `Typography::contrast` it was drawn with.
    pub contrast: i32,
    /// The hinting it was drawn in (Automatic for a PDF).
    pub hinting: FontHinting,
    /// Whether this page was rendered pre-flipped for dark mode.
    pub dark: bool,
    /// Highlights on the page as (highlight number, rectangles). The number
    /// counts highlights only, in saved order (`annotations::State::highlight`),
    /// so adding or removing a page bookmark leaves cached pages valid.
    pub annotations: Vec<(usize, Vec<Rect>)>,
    pub painted: Vec<Paint>,
    /// Internal links on the page: (link number, rectangle) for each piece
    /// of link text, for `Command::Link`.
    pub links: Vec<(usize, Rect)>,
    /// Where each image is drawn; the index is the image's number for
    /// `Command::Image`.
    pub image_rects: Vec<Rect>,
}

/// One band of saved highlights of one style and colour, as drawn on a page.
#[derive(Clone, Debug)]
pub struct Paint {
    pub rect: Rect,
    /// A gray page's pixels under a fill, already highlighted; empty for
    /// lines, on colour pages and past the patch budget, where the canvas
    /// draws the mark itself.
    pub pixels: Vec<u8>,
    pub style: Style,
    pub color: MarkColor,
    /// The text line a line style sits on, from a source rectangle holding
    /// this band; None for fills and where crengine gave none.
    pub text: Option<TextLine>,
    /// Whether the band spans the whole source rectangle `text` came from,
    /// so its line stays inside it (`Style::line`).
    pub whole: bool,
}
impl Paint {
    /// The bands to paint for highlights' rectangles, each with its style and
    /// colour. Each (style, colour) group is merged on its own, so an
    /// underline next to a fill never joins it into one block. A line band
    /// takes the text line of a source rectangle holding it. Gray pages get
    /// prepared patches for fills, at most 512 KiB per cached page: dense
    /// full-page stress ranges fall back to idempotent composition on the
    /// drawing canvas.
    pub(super) fn prepare(
        rects: impl Iterator<Item = ((Style, MarkColor), Rect, Option<TextLine>)>,
        pixels: &[u8],
        (width, height): (u32, u32),
        color: ColorMode,
        dark: bool,
    ) -> Vec<Self> {
        let mut groups = std::collections::BTreeMap::<(Style, MarkColor), Vec<(Rect, Option<TextLine>)>>::new();
        for (key, rect, text) in rects {
            groups.entry(key).or_default().push((rect, text));
        }
        let bounds = Rect::new(0, 0, width as i32, height as i32);
        let mut bands: Vec<Self> = groups
            .into_iter()
            .flat_map(|((style, color), sources)| {
                crate::annotations::paint_union(sources.iter().map(|(r, _)| *r))
                    .into_iter()
                    .filter_map(|r| r.intersect(&bounds))
                    .map(|rect| {
                        let holds = |r: &Rect| {
                            r.y <= rect.y && rect.bottom() <= r.bottom() && r.x < rect.right() && rect.x < r.right()
                        };
                        let (text, whole) = (style != Style::Highlight)
                            .then(|| {
                                sources.iter().find_map(|(r, t)| {
                                    t.filter(|_| holds(r)).map(|t| (t, r.y == rect.y && r.bottom() == rect.bottom()))
                                })
                            })
                            .flatten()
                            .unzip();
                        Self { rect, pixels: Vec::new(), style, color, text, whole: whole.unwrap_or(false) }
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let fills = || bands.iter().filter(|b| b.style == Style::Highlight);
        let cached = color == ColorMode::Gray8
            && fills().map(|b| b.rect.w as usize * b.rect.h as usize).sum::<usize>() <= 512 * 1024;
        if cached {
            let gray = highlight_gray(dark);
            for band in bands.iter_mut().filter(|b| b.style == Style::Highlight) {
                let rect = band.rect;
                band.pixels.reserve(rect.w as usize * rect.h as usize);
                for y in rect.y..rect.bottom() {
                    let row = y as usize * width as usize + rect.x as usize;
                    band.pixels.extend(pixels[row..row + rect.w as usize].iter().map(|v| (*v).min(gray)));
                }
            }
        }
        bands
    }
    /// Draws a page's `marks` on the canvas over the page: fills first, so a
    /// prepared patch never covers a line, then lines `thickness` pixels thick.
    pub fn draw(marks: &[Self], canvas: &mut crate::gfx::Canvas, thickness: i32) {
        // Prepared patches are the gray highlight; a color canvas tints the
        // page itself.
        let color = canvas.mode() == ColorMode::Color32;
        for mark in marks.iter().filter(|m| m.style == Style::Highlight) {
            if mark.pixels.is_empty() || color {
                canvas.highlight_rect(mark.rect, mark.color.tint());
            } else {
                canvas.blit_gray(mark.rect, &mark.pixels, mark.rect.w as usize);
            }
        }
        for mark in marks {
            if let Some(line) = mark.style.line(mark.rect, thickness, mark.text, mark.whole) {
                canvas.mark_line(line, mark.color.tint());
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionRequest {
    pub generation: u64,
    pub page: usize,
    pub id: u64,
}
/// A tap on link `link` of a displayed page; IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkRequest {
    pub generation: u64,
    pub page: usize,
    pub link: usize,
    pub id: u64,
}
/// A press on image `image` of a displayed page (an index into
/// `Page::image_rects`); IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageRequest {
    pub generation: u64,
    pub page: usize,
    pub image: usize,
    pub id: u64,
}
/// A long-press on a comic page: which panel is under the screen point
/// `at`, on the part `part` shown; IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelRequest {
    pub generation: u64,
    pub page: usize,
    pub part: usize,
    pub at: Point,
    pub id: u64,
}
/// A page whose opening words a new page bookmark needs; IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpeningRequest {
    pub generation: u64,
    pub page: usize,
    pub id: u64,
}
/// Where a position falls in a book layout, asked without moving the
/// reader (the KOReader check on open); IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocateRequest {
    pub generation: u64,
    pub id: u64,
}
/// A search session on one book layout; IDs are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchRequest {
    pub generation: u64,
    pub id: u64,
}
#[derive(Clone, Debug)]
pub struct Resolved {
    pub index: usize,
    pub page: Option<usize>,
    /// The page a highlight ends on (`page` for a bookmark; 0 when unresolved).
    pub last: usize,
    /// Characters of text before the entry's start, for generated page
    /// labels in the Notes list. None until the book's text offsets have
    /// been collected, for PDFs, and for unresolved entries.
    pub offset: Option<u64>,
}
/// Book fonts registered by `verso-book`, shared with Settings without
/// draining replies meant for an open reader. `None` while `verso-book` is
/// still registering fonts; `Some` once done (even empty on engine error).
pub type SharedFonts = Arc<Mutex<Option<Vec<FontFace>>>>;
