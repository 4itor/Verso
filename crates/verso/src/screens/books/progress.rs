//! The reading progress bar under a book in Home, Library and Search: under its
//! cover in Tiles, under its byline in List. Solid (a gray track, the read
//! part in ink) or Dotted (small dots, the read ones larger), across its
//! whole strip or as long as the book (Settings → Library → Progress bars).
//! Both views lay their bars out here. A bar stays inside the cover cell or
//! row that is already drawn, so it needs no refresh hint of its own.
use crate::geom::Rect;
use crate::library::home::Status;
use crate::store::{BookState, ProgressStyle, Settings};
use crate::ui::theme::{INK, INK3, PAPER, Theme};
use crate::ui::widget::DrawCx;

/// The bar's height, and a read dot's side.
const BAR_MM: f32 = 0.8;
/// From one dot's left edge to the next.
const PITCH_MM: f32 = 1.2;
/// The shortest bar by length, so a short story still shows one.
const MIN_MM: f32 = 3.0;
/// A book this long (in characters) fills its strip: a long novel. A fixed
/// scale rather than the library's longest book, so bars don't change when
/// a book is added and look the same on every Kindle.
const FULL_LENGTH: u64 = 1_000_000;

/// The bars' settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    pub style: ProgressStyle,
    pub by_length: bool,
}

impl Look {
    pub(super) fn of(s: &Settings) -> Self {
        Self { style: s.library_progress_style, by_length: s.library_progress_by_length }
    }
}

/// How much of a bar is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fill {
    /// In 1/10000ths; 0 for an unopened book's track.
    Read(u32),
    /// Finished and not being re-read: the whole bar.
    Done,
}

impl Fill {
    /// None draws no bar: an unopened book shows its track only by length,
    /// where it tells how long the book is.
    pub(super) fn of(state: Option<&BookState>, look: Look) -> Option<Self> {
        match state {
            Some(s) if s.done() => Some(Self::Done),
            Some(s) if !s.position.0.is_empty() => Some(Self::Read(s.progress.min(10000))),
            _ => look.by_length.then_some(Self::Read(0)),
        }
    }
}

impl Fill {
    /// Home's recents, from the summary's status. An unopened book draws no
    /// track even by length: Start reading lists only those.
    pub(super) fn on_home(status: &Status) -> Option<Self> {
        if status.finished && !status.rereading {
            Some(Self::Done)
        } else {
            status.has_position.then_some(Self::Read(status.progress.min(10000)))
        }
    }
}

/// The bar's height in pixels: at least 2.
pub(super) fn height(t: &Theme) -> i32 {
    t.mm(BAR_MM).max(2)
}

/// The bar's width in a strip `strip` wide: the whole strip, or by length
/// between `MIN_MM` and the strip. An unknown length (0) fills the strip.
fn width(strip: i32, length: u32, by_length: bool, t: &Theme) -> i32 {
    if !by_length || length == 0 {
        return strip;
    }
    let w = (strip.max(0) as u64 * length as u64 / FULL_LENGTH).min(strip.max(0) as u64) as i32;
    w.max(t.mm(MIN_MM)).min(strip)
}

/// How many `dot`-wide dots at `pitch` fit in `w` (the last one inside),
/// and how many of them are read: at least one once reading has started.
fn dots(w: i32, dot: i32, pitch: i32, fill: Fill) -> (i32, i32) {
    let n = if w >= dot { (w - dot) / pitch + 1 } else { 0 };
    let read = match fill {
        Fill::Done => n,
        Fill::Read(0) => 0,
        Fill::Read(p) => ((n as i64 * p.min(10000) as i64 / 10000) as i32).max(1).min(n),
    };
    (n, read)
}

/// The rectangles to fill for a bar in `area` (its strip, bar-high), and
/// their colours. On a pressed row, which is inverted and refreshed `Fast`
/// (black and white only), every mark is `PAPER` and Solid leaves out its
/// gray track.
fn marks(area: Rect, length: u32, fill: Fill, look: Look, pressed: bool, t: &Theme) -> Vec<(Rect, u8)> {
    let w = width(area.w, length, look.by_length, t);
    let ink = if pressed { PAPER } else { INK };
    let mut out = Vec::new();
    match look.style {
        ProgressStyle::Solid => {
            let read = match fill {
                Fill::Done => w,
                Fill::Read(p) => (w as i64 * p.min(10000) as i64 / 10000) as i32,
            };
            if !pressed {
                out.push((Rect { w, ..area }, INK3));
            }
            if read > 0 {
                out.push((Rect { w: read, ..area }, ink));
            }
        }
        // Black squares of two sizes: small dots blur to faint gray when
        // antialiased or gray, above all at 167 dpi and in dark mode.
        ProgressStyle::Dotted => {
            let dot = area.h;
            let small = (dot / 2).max(1);
            let inset = (dot - small) / 2;
            let pitch = t.mm(PITCH_MM).max(dot + 1);
            let (n, read) = dots(w, dot, pitch, fill);
            for i in 0..n {
                let x = area.x + i * pitch;
                let mark = if i < read {
                    Rect::new(x, area.y, dot, dot)
                } else {
                    // Centred in its slot, so the spacing looks even across
                    // the read part's end.
                    Rect::new(x + inset, area.y + inset, small, small)
                };
                out.push((mark, ink));
            }
        }
    }
    out
}

/// Draws a book's bar in `area`; see `marks`.
pub(super) fn draw(cx: &mut DrawCx, area: Rect, length: u32, fill: Fill, look: Look, pressed: bool) {
    for (mark, gray) in marks(area, length, fill, look, pressed, cx.theme) {
        cx.fill(mark, gray);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOLID: Look = Look { style: ProgressStyle::Solid, by_length: false };
    const DOTTED: Look = Look { style: ProgressStyle::Dotted, by_length: false };

    #[test]
    fn widths_follow_the_book_between_the_clamps() {
        let t = Theme::for_dpi(300);
        let strip = 1000;
        assert_eq!(width(strip, 300_000, false, &t), strip, "same width ignores the length");
        assert_eq!(width(strip, 0, true, &t), strip, "an unknown length fills the strip");
        assert_eq!(width(strip, 500_000, true, &t), 500);
        assert_eq!(width(strip, 100, true, &t), t.mm(MIN_MM), "a short story keeps a short bar");
        assert_eq!(width(strip, 5_000_000, true, &t), strip, "a huge book stops at the strip");
        assert_eq!(width(20, 100, true, &t), 20, "the minimum never overflows a narrow strip");
    }

    #[test]
    fn dots_fit_and_count_what_was_read() {
        // 9 px dots at a 14 px pitch.
        assert_eq!(dots(8, 9, 14, Fill::Done), (0, 0), "no room for one dot");
        assert_eq!(dots(9, 9, 14, Fill::Done), (1, 1));
        assert_eq!(dots(100, 9, 14, Fill::Read(0)), (7, 0), "the last dot ends at 93");
        assert_eq!(dots(100, 9, 14, Fill::Read(5000)), (7, 3), "floor of 3.5");
        assert_eq!(dots(100, 9, 14, Fill::Read(1)), (7, 1), "one dot once reading has started");
        assert_eq!(dots(100, 9, 14, Fill::Read(9999)), (7, 6));
        assert_eq!(dots(100, 9, 14, Fill::Done), (7, 7));
        assert_eq!(dots(8, 9, 14, Fill::Read(5000)), (0, 0), "no dots, no read dot");
        for dpi in [167, 212, 300] {
            let t = Theme::for_dpi(dpi);
            for w in [t.mm(3.0), 157, 214, 1000] {
                let area = Rect::new(10, 0, w, height(&t));
                let marks = marks(area, 0, Fill::Done, DOTTED, false, &t);
                assert!(marks.iter().all(|(m, _)| m.right() <= area.right()), "{dpi} dpi, {w} px");
            }
        }
    }

    /// An unopened book: no bar at the same width, its track by length.
    #[test]
    fn unopened_books_show_a_track_only_by_length() {
        let reading =
            BookState { position: crate::document::Position("p".into()), progress: 12345, ..Default::default() };
        assert_eq!(Fill::of(None, SOLID), None);
        assert_eq!(Fill::of(Some(&BookState::default()), SOLID), None);
        let by_length = Look { by_length: true, ..SOLID };
        assert_eq!(Fill::of(None, by_length), Some(Fill::Read(0)));
        assert_eq!(Fill::of(Some(&reading), SOLID), Some(Fill::Read(10000)));
        let done = BookState { finished: true, ..reading };
        assert_eq!(Fill::of(Some(&done), SOLID), Some(Fill::Done));
        let rereading = BookState { rereading: true, progress: 2000, ..done };
        assert_eq!(Fill::of(Some(&rereading), SOLID), Some(Fill::Read(2000)));
    }

    /// A pressed row is black and white: paper dots of both sizes, and
    /// Solid's read part alone.
    #[test]
    fn pressed_rows_draw_paper_marks_only() {
        let t = Theme::for_dpi(300);
        let area = Rect::new(0, 0, 200, height(&t));
        let solid = marks(area, 0, Fill::Read(5000), SOLID, false, &t);
        assert_eq!(solid, [(area, INK3), (Rect { w: 100, ..area }, INK)]);
        let pressed = marks(area, 0, Fill::Read(5000), SOLID, true, &t);
        assert_eq!(pressed, [(Rect { w: 100, ..area }, PAPER)]);
        assert_eq!(marks(area, 0, Fill::Read(0), SOLID, true, &t), [], "a pressed track alone draws nothing");
        let dotted = marks(area, 0, Fill::Read(5000), DOTTED, true, &t);
        assert!(dotted.iter().all(|&(_, gray)| gray == PAPER));
        let sizes: Vec<i32> = dotted.iter().map(|(m, _)| m.w).collect();
        assert!(sizes.contains(&area.h) && sizes.contains(&(area.h / 2)), "{sizes:?}");
        let unpressed = marks(area, 0, Fill::Read(5000), DOTTED, false, &t);
        assert!(unpressed.iter().all(|&(_, gray)| gray == INK));
    }
}
