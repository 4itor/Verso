//! Laying out and drawing the card: `draw`, `draw_header`,
//! `draw_switcher`, `draw_wikipedia_row`, `draw_translate_row`,
//! `paginate`, `resolve_word`, the idle pagination `on_idle`, `busy`,
//! `paginating`, and the switcher's `title` and `status`.
use super::*;
use content::content;

impl Lookup {
    /// The name, plus its source when another dictionary has the same name.
    pub(super) fn title(&self, d: &Dictionary) -> String {
        if self.catalog.iter().filter(|o| o.name == d.name).count() > 1 {
            let source = self.sources.get(d.source).map_or_else(String::new, Source::label);
            format!("{} · {}", crate::gfx::isolate_bidi(&d.name), crate::gfx::isolate_bidi(&source))
        } else {
            d.name.clone()
        }
    }
    pub fn busy(&self) -> bool {
        // "Connecting to Wi-Fi…" is settled enough for a screenshot.
        let online = self.tabs.waiting() && !self.tabs.joining();
        let waiting = if self.on_dictionary() { !self.complete || self.pending } else { online };
        let laid_out = self.pages.is_some() || self.layout_error.is_some() || self.list.is_some();
        // Nothing is laid out under a picker.
        waiting || !laid_out && !self.picking() || self.paginating()
    }
    pub fn paginating(&self) -> bool {
        self.pages.as_ref().is_some_and(|p| !p.is_complete())
    }
    /// One bounded piece per idle turn, after the visible page was presented.
    pub fn on_idle(&mut self, text: &mut TextRenderer) -> bool {
        let Some(pages) = self.pages.as_mut().filter(|p| !p.is_complete()) else { return false };
        let had_next = self.pager.page + 1 < pages.pages().len();
        let started = std::time::Instant::now();
        let step = text.paginate_styled_step(pages);
        self.layout_timing.1 += started.elapsed();
        if let Err(e) = step {
            self.layout_error = Some(self.l10n.fmt("lookup-layout-error", &[("error", e.to_string().into())]));
            self.pages = None;
            self.pager.set(0, 1);
            self.pager.incomplete = false;
            return true;
        }
        self.pager.set(self.pager.page, pages.pages().len());
        self.pager.incomplete = !pages.is_complete();
        if pages.is_complete() {
            log::debug!(
                "dictionary pagination complete: {} pages, {} pieces, layout {:?}, wall {:?}",
                pages.pages().len(),
                pages.paragraphs().len(),
                self.layout_timing.1,
                self.layout_timing.0.elapsed()
            );
        }
        pages.is_complete() || !had_next && self.pager.page + 1 < pages.pages().len()
    }
    /// The switcher's counter ("2 / 13"), with a quiet suffix while the
    /// search is still running.
    pub(super) fn status(&self) -> String {
        let n = self.matches.len();
        let mut parts = Vec::new();
        match self.matches.iter().position(|m| Some(&m.dictionary) == self.selected.as_ref()) {
            Some(i) => parts.push(format!("{} / {n}", i + 1)),
            None if n > 0 || self.complete => parts.push(self.l10n.count("lookup-found-count", n)),
            None => {}
        }
        if !self.complete {
            let key = if self.preparing.is_some() { "lookup-preparing" } else { "lookup-searching" };
            parts.push(self.l10n.t(key).into_owned());
        }
        parts.join(" · ")
    }
    /// Finds the pressed word on the page drawn last, and looks it up if the
    /// finger already lifted; true when it looked one up.
    fn resolve_word(&mut self, cx: &mut DrawCx) -> bool {
        let Some(press) = &mut self.word_press else { return false };
        if press.hit.is_none() {
            press.hit = Some(self.pages.as_mut().and_then(|pages| {
                cx.text.hit_test_styled_page(pages, self.pager.page, self.body, press.at, cx.theme.mm(2.0))
            }));
        }
        if press.released {
            let hit = press.hit.take().flatten();
            self.word_press = None;
            if let Some(hit) = hit {
                self.look_up_word(hit.query, hit.context);
                return true;
            }
        }
        false
    }
    /// The query (or "Look up word" while typing), then ⤢ and ×. Deeper in
    /// a chain: ← first, and the previous word beside the query.
    fn draw_header(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let r = self.heading;
        if self.keyboard.visible {
            let key = match self.tabs.current() {
                Tab::Dictionary => "lookup-title-dictionary",
                Tab::Wikipedia => "lookup-title-wikipedia",
                Tab::Translate => "lookup-title-translate",
            };
            cx.line(&cx.l10n.t(key), t.heading, r, HAlign::Left);
        } else {
            // As much as may show.
            let start = |query: &str| one_line(&query.chars().take(QUERY_LIMIT).collect::<String>());
            let words = start(self.shown_query());
            let empty_label = cx.l10n.t("lookup-empty-query");
            let label = if words.is_empty() { empty_label.as_ref() } else { words.as_str() };
            let style = t.dictionary_headword;
            let gap = t.mm(1.5);
            // Beside the query: ✎ at the book's word, "← previous" deeper, or
            // the length of a passage too long to edit.
            let crumb = match self.history.last() {
                Some(v) => Some(format!("← {}", start(&v.query))),
                // Characters, as Translate counts: not every script has spaces.
                None => {
                    too_long(&self.query).then(|| cx.l10n.count("lookup-char-count", self.query.trim().chars().count()))
                }
            };
            let crumb_style = t.small;
            let after = match &crumb {
                // A length has to show whole, even on a side panel.
                Some(crumb) => {
                    let most = if self.history.is_empty() { r.w / 2 } else { r.w / 3 };
                    (cx.text.width(crumb, crumb_style).ceil() as i32 + 2).min(most)
                }
                None if !self.picking() => t.icon_small,
                None => 0,
            };
            let w = (cx.text.width(label, style).ceil() as i32).min((r.w - gap - after).max(0));
            let pressed = self.heading_press.is_down();
            let (fg, quiet) = if pressed { (PAPER, PAPER) } else { (INK, INK2) };
            if pressed {
                let pill = Rect::new(r.x - t.mm(1.0), r.y + t.mm(0.6), w + gap + after + t.mm(2.0), r.h - t.mm(1.2));
                cx.canvas.fill_rounded_rect(pill, t.radius, INK_FILL);
                cx.hint(pill, RefreshMode::Fast);
            }
            cx.line(label, style.gray(fg), Rect::new(r.x, r.y, w + 2, r.h), HAlign::Left);
            let beside = Rect::new(r.x + w + gap, r.y, after, r.h);
            match &crumb {
                Some(crumb) => cx.line(crumb, crumb_style.gray(quiet), beside, HAlign::Left),
                None if !self.picking() => cx.icon(Icon::Pencil, beside, t.icon_small, quiet),
                None => {}
            }
        }
        if self.back.rect().w > 0 {
            if !self.back.is_pressed() {
                cx.canvas.stroke_rounded_rect(self.back.rect(), t.radius, t.border as f32, LINE);
            }
            self.back.draw(cx);
        }
        if self.expand.rect().w > 0 {
            self.expand.draw(cx);
        }
        if self.text_button.rect().w > 0 {
            self.text_button.draw(cx);
        }
        self.close.draw(cx);
    }
    fn draw_switcher(&mut self, cx: &mut DrawCx, status: &str) {
        let index = self.matches.iter().position(|m| Some(&m.dictionary) == self.selected.as_ref());
        self.previous.enabled = index.is_some_and(|i| i > 0);
        self.next.enabled = index.is_some_and(|i| i + 1 < self.matches.len());
        self.previous.draw(cx);
        self.next.draw(cx);
        let name = self
            .catalog
            .iter()
            .find(|d| Some(&d.id) == self.selected.as_ref())
            .map_or_else(|| cx.l10n.t("dicts-title").into_owned(), |d| self.title(d));
        self.switcher.draw(cx, &name, status);
    }
    fn draw_wikipedia_row(&self, cx: &mut DrawCx) {
        let found = self.tabs.wikipedia();
        self.other_matches.draw(
            cx,
            &cx.l10n.t("lookup-wiki-other-matches"),
            &found.matches().len().saturating_sub(1).to_string(),
        );
        if let Some(hits) = found.listing() {
            let style = cx.theme.small.gray(INK2);
            let count = cx.l10n.count("lookup-wiki-result-count", hits.len());
            let full = cx.l10n.fmt("lookup-wiki-no-exact", &[("count", count.as_str().into())]);
            let fits = cx.text.width(&full, style) <= self.hit_count.w as f32;
            cx.line(if fits { &full } else { &count }, style, self.hit_count, HAlign::Left);
        }
        let edition = crate::screens::format::language_label(self.tabs.languages().wikipedia.code(), cx.l10n);
        self.edition.draw(cx, &edition, "");
    }
    fn draw_translate_row(&self, cx: &mut DrawCx) {
        let (t, row) = (cx.theme, self.translate_row);
        let languages = self.tabs.languages();
        let Some(target) = languages.target else {
            return cx.line(&cx.l10n.t("lookup-translate-into-which"), t.button, row, HAlign::Left);
        };
        let (from, into) = (self.source.rect(), self.target.rect());
        let mut source = self.tabs.translate().source_label(languages, cx.l10n);
        // Beside the service button "Auto (Portuguese)" may not fit: the
        // detected language is in the source list too.
        let room = from.w - 2 * t.mm(2.2) - t.icon_small - t.mm(1.0);
        if languages.source.is_none() && cx.text.width(&source, t.button) > room as f32 {
            source = cx.l10n.t("lookup-translate-auto").into_owned();
        }
        self.source.draw(cx, &source, "");
        cx.line("→", t.body, Rect::new(from.right(), row.y, into.x - from.right(), row.h), HAlign::Center);
        self.target.draw(cx, &crate::screens::format::language_label(target, cx.l10n), "");
        self.service.draw(cx, languages.provider.short_name(), "");
    }
    /// The theme for the content: prose at the chosen size, or the largest
    /// whose lines fit the body (a short one while typing).
    pub(super) fn prose(&self, t: &Theme) -> Theme {
        let fits = |pt: &i32| t.with_dictionary_size(*pt).dictionary_headword.line_height() <= self.body_full.h as f32;
        let smallest = crate::store::Settings::DICTIONARY_SIZE.min;
        t.with_dictionary_size((smallest..=self.text_size.pt()).rev().find(fits).unwrap_or(smallest))
    }
    /// Lays out the first page. A definition that fits one page uses the
    /// pager's row too; a longer one gives that row back to the pager,
    /// re-breaking the lines already shaped.
    fn paginate(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        if let Some(pages) = &self.pages {
            let want = if self.paged { self.body_paged } else { self.body_full };
            if pages.size() != (want.w, want.h) {
                // The card changed size (expanded, collapsed, or typing), or
                // the size row took some of it: the same text stays.
                if self.restore_page.is_none() && self.restore_at.is_none() {
                    self.restore_at = pages.page_start(self.pager.page);
                }
                self.pages = None;
            }
        }
        if self.pages.is_some() || self.layout_error.is_some() || self.list.is_some() {
            return;
        }
        let started = std::time::Instant::now();
        // After Back, lay out as far as the page that was showing.
        let waiting = if self.on_dictionary() { self.pending } else { self.tabs.waiting() };
        let target = if waiting { 0 } else { self.restore_page.take().unwrap_or(0) };
        let at = if waiting { None } else { self.restore_at.take() };
        let (mut result, mut bytes);
        loop {
            let prose = self.prose(t);
            let blocks = if self.on_dictionary() {
                content(
                    &self.state,
                    self.pending,
                    too_long(&self.query),
                    &self.warnings,
                    self.forms_hint(),
                    &prose,
                    cx.l10n,
                )
            } else {
                self.tabs.content(&prose, cx.l10n)
            };
            bytes =
                blocks.iter().map(|b| if let StyledBlock::Paragraph(p) = b { p.text.len() } else { 0 }).sum::<usize>();
            let (full, paged_h) = (self.body_full, self.body_paged.h);
            // The pager row is worth it only if a few lines stay beside it, at
            // the interface's size: larger text keeps the same card.
            let roomy = paged_h >= 3 * t.dictionary_body.line_height().ceil() as i32;
            let pager = roomy && prose.dictionary_headword.line_height() <= paged_h as f32;
            result = StyledPagination::new(blocks, full.w, full.h).and_then(|mut pages| {
                cx.text.paginate_styled_until(&mut pages, 1)?;
                let paged = !(pages.is_complete() && pages.pages().len() <= 1);
                if paged && pager {
                    pages.repage(paged_h)?;
                    cx.text.paginate_styled_until(&mut pages, 1)?;
                }
                let target = match at {
                    Some(at) => cx.text.paginate_styled_to(&mut pages, at)?,
                    None => target,
                };
                cx.text.paginate_styled_until(&mut pages, target + 1)?;
                Ok((pages, paged, target))
            });
            // Long status text in a compact card with Manage and the query
            // field: grow once to the expanded card rather than squeezing it.
            if matches!(&result, Ok((_, true, _))) && !roomy && !self.landscape() && !self.tall() && !self.grew {
                self.grew = true;
                // As ⤢ does: Wikipedia's size isn't the card's.
                if self.on_wikipedia() {
                    self.folded = false;
                } else {
                    self.expanded = true;
                }
                self.place(t);
                continue;
            }
            // Otherwise pages turn by swipe alone.
            if let Ok((_, paged, _)) = &mut result {
                *paged &= pager;
            }
            break;
        }
        match result {
            Ok((pages, paged, target)) => {
                self.paged = paged;
                let count = pages.pages().len();
                self.pager.set(target.min(count.saturating_sub(1)), count);
                self.pager.incomplete = !pages.is_complete();
                self.text_height = pages.pages().first().map(|p| p.height.ceil() as i32);
                self.pages = Some(pages);
            }
            Err(e) => {
                self.layout_error = Some(cx.l10n.fmt("lookup-layout-error", &[("error", e.to_string().into())]));
                self.paged = false;
                self.pager.set(0, 1);
                self.pager.incomplete = false;
            }
        }
        self.place(t);
        self.layout_timing = (started, started.elapsed());
        log::debug!(
            "dictionary first page pagination: {:?}, {bytes} text bytes, {} pages, complete {}",
            self.layout_timing.1,
            self.pages.as_ref().map_or(0, |p| p.pages().len()),
            self.pages.as_ref().is_some_and(StyledPagination::is_complete)
        );
    }
    pub fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        self.place(t);
        // On the page the finger touched, before a reply replaces it.
        if self.resolve_word(cx) {
            self.place(t);
        }
        self.sheet.draw(cx);
        // Drawing the cached book page takes long enough that a warm lookup
        // may finish while the sheet chrome is drawn. Consume it before
        // laying out content so the first update can contain the definition.
        // The reply, or a request it repeated, may change which rows show.
        let request = self.request;
        if self.take_reply(t, true) || self.request != request {
            self.place(t);
        }
        // Lay out before drawing any control: content too long for the
        // compact card grows it (`paginate`), and every control must stand
        // where the grown card puts it. The taller card covers the compact
        // one, so its panel is drawn again over the first.
        if self.picker.is_none() && self.chooser.is_none() {
            let before = self.sheet.rect();
            self.paginate(cx);
            if self.sheet.rect() != before {
                self.sheet.draw(cx);
            }
        }
        let status = self.status();
        log::debug!("dictionary status draw: {status}, set {}", self.active_set);
        self.draw_header(cx);
        if !self.keyboard.visible {
            self.tabs.draw(cx);
        }
        let rule = |cx: &mut DrawCx, y: i32, r: Rect| cx.fill(Rect::new(r.x, y, r.w, t.hairline), LINE);
        if let Some(p) = &mut self.picker {
            p.draw(cx, &status);
            return;
        }
        if let Some((_, chooser)) = &mut self.chooser {
            rule(cx, self.divider, self.body_full);
            chooser.draw(cx);
            return;
        }
        if !self.keyboard.visible && self.on_dictionary() {
            self.draw_switcher(cx, &status);
        }
        if !self.keyboard.visible && self.on_wikipedia() {
            self.draw_wikipedia_row(cx);
        }
        if !self.keyboard.visible && self.tabs.current() == Tab::Translate {
            self.draw_translate_row(cx);
        }
        if self.edit_row() {
            self.field.draw(cx);
            self.search.draw(cx);
        }
        rule(cx, self.divider, self.body_full);
        if let Some(y) = self.actions_divider {
            rule(cx, y, self.body_full);
            if let Some(picker) = &self.style_picker {
                picker.draw(cx);
            } else if let Some(row) = &self.size_row {
                row.draw(cx);
            } else {
                for b in &self.actions {
                    b.draw(cx);
                }
            }
        }
        if self.manage_shown() {
            self.manage.draw(cx);
        }
        if let Some(pages) = &mut self.pages {
            let started = std::time::Instant::now();
            // Keep accents, italic overhangs and descenders in the controls' gap.
            let clip = self.body.inset(-t.mm(0.5).max(2));
            if let Err(e) = cx.text.draw_styled_page(cx.canvas, pages, self.pager.page, self.body, clip, t.hairline) {
                log::error!("dictionary page draw: {e:#}");
            }
            log::debug!("dictionary page draw: {:?}", started.elapsed());
        }
        if let Some(WordPress { hit: Some(Some(hit)), .. }) = &self.word_press {
            for r in &hit.rects {
                let r = r.inset_xy(-t.mm(0.5), 0);
                cx.canvas.invert_rect(r);
                cx.hint(r, RefreshMode::Fast);
            }
        }
        if let Some(list) = self.list.as_ref().filter(|l| l.fits()) {
            list.draw(cx);
        }
        if self.retry_shown() {
            self.retry.draw(cx);
        }
        if self.another_language_shown() {
            self.another_language.draw(cx);
        }
        if self.download_shown() {
            self.download.draw(cx);
        }
        if let Some(error) = &self.layout_error {
            cx.text.draw(cx.canvas, error, t.body, self.body, HAlign::Left);
        }
        if self.paged {
            self.pager.draw(cx);
        }
        self.keyboard.draw(cx);
    }
}
