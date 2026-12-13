//! The page beneath the overlays (`draw_page`), what the bars show
//! (`bar_data`) and whether a page draws as the one shown (`same_pixels`).
use super::*;

impl Reader {
    pub(super) fn draw_page(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        // Once per draw: the bars, the bookmark mark and the folded search bar.
        let geometry = self.page_geometry(t.dpi);
        if let Some(page) = &self.shown {
            if page.dark == self.dark {
                match page.color {
                    crate::gfx::ColorMode::Gray8 => cx.canvas.set_gray(&page.pixels),
                    crate::gfx::ColorMode::Color32 => cx.canvas.set_rgba_opaque(&page.pixels),
                }
            }
            let layout = &self.settings.page_layout;
            if layout.top.on || layout.bottom.on || layout.progress != crate::page_layout::ProgressLine::Off {
                let started = Instant::now();
                if layout.chapter_marks && self.bars.ticks.is_none() {
                    let ticks = bar_data(
                        &self.toc,
                        &self.metadata,
                        &self.page_map,
                        Some(page),
                        self.target,
                        self.pages,
                        &self.bars,
                        stable_pages(
                            &self.bars,
                            self.bars.stable_screen,
                            self.settings.page_chars(),
                            self.pdf.is_some(),
                        ),
                        cx.l10n,
                    )
                    .chapter_starts();
                    self.bars.ticks = Some(ticks);
                }
                let data = bar_data(
                    &self.toc,
                    &self.metadata,
                    &self.page_map,
                    Some(page),
                    self.target,
                    self.pages,
                    &self.bars,
                    stable_pages(&self.bars, self.bars.stable_screen, self.settings.page_chars(), self.pdf.is_some()),
                    cx.l10n,
                );
                bars::draw(cx, layout, &geometry, &data, self.is_rtl());
                log::debug!("bars drawn in {} us", started.elapsed().as_micros());
            }
        } else if let Some(error) = &self.error {
            let width = self.screen.w - 2 * t.margin;
            let r = Rect::new(t.margin, self.screen.h / 2 - t.mm(10.0), width, t.mm(20.0));
            cx.paragraph(error, t.body, r, HAlign::Center);
        } else {
            self.opening_dots.draw_notice(cx, &cx.l10n.t("reader-opening-book"), self.screen.inset(t.margin));
        }
        let matching_page = self.shown.as_ref().is_some_and(|p| p.dark == self.dark);
        if let Some(page) = &self.shown
            && page.dark == self.dark
        {
            // About 0.2 mm on gray screens, half as thick again in colour so
            // a line reads at Kaleido's half-resolution colour.
            let line = t.mm(0.2).max(1);
            let line = if cx.canvas.mode() == crate::gfx::ColorMode::Color32 { line * 3 / 2 } else { line };
            crate::document::thread::Paint::draw(&page.painted, cx.canvas, line);
        }
        if matching_page && let Some((_, rects)) = &self.highlight {
            for rect in rects {
                cx.canvas.invert_rect(*rect);
            }
        }
        // Looked up at draw time, so toggling never renders the page again.
        let mark = self.mark_in(t, &geometry);
        if self.page_bookmarked() {
            cx.icons.draw(cx.canvas, Icon::BookmarkRibbon, mark, INK);
        }
        if let Some(page) = &self.shown
            && page.dark == self.dark
            && self.settings.reading_mark
        {
            self.reading_mark.draw(cx, self.screen, &geometry, &page.position);
        }
        if let Some(bar) = &mut self.extension {
            bar.draw(cx, self.target, self.pages, self.selection.busy() || self.layout.running());
        }
        // After the bar, so a handle over its buttons stays visible.
        if matching_page {
            self.selection.draw(cx, self.handle_cover(t));
        }
        // Folded, the search bar shows in the bottom bar's band (the page
        // bars' geometry), or on the bottom edge; with no page there is
        // nothing to fold onto.
        if !self.selection.extending
            && self.search_bar.as_ref().is_some_and(|bar| !bar.folded() || self.shown.is_some())
            && let Some(bar) = &mut self.search_bar
        {
            bar.place_folded(geometry.bottom_bar);
            bar.draw(cx, &self.search);
        }
    }
}

/// Whether `next` draws exactly as `shown` does, highlights included.
pub(super) fn same_pixels(shown: &Page, next: &Page) -> bool {
    (shown.color, shown.dark, shown.contrast, shown.hinting) == (next.color, next.dark, next.contrast, next.hinting)
        && shown
            .painted
            .iter()
            .map(|p| (p.rect, p.style, p.color))
            .eq(next.painted.iter().map(|p| (p.rect, p.style, p.color)))
        && *shown.pixels == *next.pixels
}
/// What the bars show for `page` (or the target page before one is shown).
#[allow(clippy::too_many_arguments)]
pub(super) fn bar_data<'a>(
    toc: &'a [TocEntry],
    metadata: &'a Metadata,
    page_map: &'a PageMap,
    page: Option<&Page>,
    target: usize,
    pages: usize,
    bars: &'a BarState,
    stable: crate::document::GeneratedPages,
    l10n: crate::i18n::L10n,
) -> reader::bars::BarData<'a> {
    let measured = bars.speed.value().or_else(|| bars.global_speed.value());
    // The reopened page comes from the cache still offsetless; the text map
    // carries its offset by position.
    let offset =
        page.and_then(|p| p.offset.or_else(|| bars.text.as_deref().and_then(|t| t.opened.get(&p.position.0).copied())));
    reader::bars::BarData {
        toc,
        title: &metadata.title,
        author: &metadata.authors,
        // A preview's number belongs to its partial layout, not to these
        // contents and page count: the anchor's page in them stands in. Its
        // progress counts text, the same in any layout.
        page: page.filter(|_| !bars.pages_stale).map_or(target, |p| p.number),
        pages,
        progress: page.map_or(0, |p| bars.progress(p)),
        offset,
        label_anchor: bars.anchor_offset(),
        text: bars.text.as_deref(),
        hidden: Some(&bars.hidden),
        ticks: bars.ticks.as_deref(),
        // The book's own speed, else the one carried over from other books
        // (a book with a few samples of its own has started from neither),
        // else a typical one: time left shows from the first page.
        speed: Some(measured.unwrap_or(crate::reader::speed::TYPICAL_CHARS_PER_SEC)),
        speed_estimated: measured.is_none(),
        page_map: Some(page_map),
        stable,
        clock: bars.clock,
        battery: bars.battery,
        pages_stale: bars.pages_stale,
        l10n,
    }
}
