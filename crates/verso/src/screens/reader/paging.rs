//! Moving through the book. Turns: `step`, `go`, `go_to`, `go_to_part`,
//! `commit_turn`. The end: `at_end`, `turned_forward_onto`, `mark_finished`,
//! `open_end`, `send_page_status`, `leave_book`. Jumps and the way back: `jump_position`,
//! `here`, `jump_away`, `back_visible`, `back_label`, `go_back`. Links and
//! pictures on the page: `follow_link`, `link_arrived`, `hold_image`,
//! `image_arrived`.
use super::*;

/// A status change that waits for its page or sheet to reach the screen,
/// like the page's position: a sleep or close before then must not save
/// "finished" over a place the reader never saw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PageStatus {
    /// The shown page came by a forward turn (`turned_forward_onto`).
    TurnedForward,
    /// The end sheet opened (`mark_finished`).
    End,
}

impl Reader {
    /// A page turn: one part or page back, or forward, or past the last
    /// page, which opens the end-of-book sheet (but not in the user guide).
    pub(super) fn step(&mut self, step: isize, cx: &mut EventCx) {
        if let LayoutState::Finalizing { pending_step } = &mut self.layout {
            // Pages are known once the layout lands; "Laying out…" shows until then.
            if pending_step.replace(step.signum()).is_none() {
                cx.redraw();
            }
            return;
        }
        if step > 0 && self.at_end() {
            // The user guide is never finished, so it has no end sheet (`crate::guide`).
            if !crate::guide::is(&self.id) {
                self.open_end(cx);
            }
        } else if let Some((page, part)) = self.neighbour(step > 0) {
            self.go_to_part(page, part, true, cx);
        }
    }
    /// The last page a turn reaches (the last main page when skipping
    /// hidden sections from it) is on screen, laid out, with no turn under way.
    fn at_end(&self) -> bool {
        !self.layout.busy()
            && !self.pending_turn
            && self.pages > 0
            && self.turn_page(true).is_none()
            && self
                .shown
                .as_ref()
                .is_some_and(|p| p.generation == self.cache.generation && self.is_target(p) && p.part + 1 >= p.parts)
    }
    /// A forward page turn showed `page`. Onto the last part of the last
    /// main page, or a hidden page after it, it marks the book finished; the
    /// session's first one elsewhere in a finished book starts a re-read, and
    /// in a did-not-finish book resumes it. Jumps never come here.
    pub(super) fn turned_forward_onto(&mut self, page: &Page) {
        let first = !std::mem::replace(&mut self.turned_forward, true);
        let last = self.bars.hidden.last_main_page(self.pages);
        if page.number > last || page.number == last && page.part + 1 >= page.parts {
            self.mark_finished();
        } else if first && self.finished && !self.rereading {
            self.rereading = true;
            self.persistence.status(Status::Rereading);
        } else if first && self.did_not_finish {
            self.did_not_finish = false;
            self.persistence.status(Status::Resumed(crate::update::unix_now()));
        }
    }
    /// Marks the book finished through the position writer, unless it
    /// already is (and isn't being re-read).
    fn mark_finished(&mut self) {
        // The user guide is never finished (`crate::guide`).
        if self.finished && !self.rereading || crate::guide::is(&self.id) {
            return;
        }
        self.finished = true;
        self.rereading = false;
        self.did_not_finish = false;
        self.persistence.status(Status::Finished(crate::update::unix_now()));
    }
    /// Sends the status the presented page or sheet set; called from
    /// `after_present` after its position.
    pub(super) fn send_page_status(&mut self) {
        match self.page_status.take() {
            Some(PageStatus::TurnedForward) => {
                if let Some(page) = self.shown.clone() {
                    self.turned_forward_onto(&page);
                }
            }
            Some(PageStatus::End) => self.mark_finished(),
            None => {}
        }
    }
    fn open_end(&mut self, cx: &mut EventCx) {
        self.clear_reading_mark();
        self.page_status = Some(PageStatus::End);
        let next_title = self.next_book.as_ref().map(book_title);
        let title = if self.metadata.title.is_empty() {
            self.book_path.as_deref().map(file_title).unwrap_or_default()
        } else {
            self.metadata.title.clone()
        };
        // The sheet covers the page: its dwell ends now and counts.
        self.stats.pause(Moment::now());
        let read = end::read_line(&self.stats_saved.with(&self.stats.sittings()), cx.l10n);
        self.overlay =
            Overlay::End(Box::new(EndSheet::new(cx.theme, self.screen, &title, read, next_title.as_deref(), cx.l10n)));
        cx.redraw();
    }
    /// Closes the book for `leave`, unless saving fails.
    pub(super) fn leave_book(&mut self, leave: Leave, cx: &mut EventCx) -> Action {
        match self.close() {
            Ok(()) => {
                self.leave = leave;
                Action::Pop
            }
            Err(e) => {
                cx.toast(e.to_string(), None);
                Action::None
            }
        }
    }
    pub(super) fn go(&mut self, page: usize, cx: &mut EventCx) {
        self.go_to(page, true, cx);
    }
    /// `stepping`: a page turn rather than a jump (the progress slider), for
    /// reading speed and the end of the book.
    pub(super) fn go_to(&mut self, page: usize, stepping: bool, cx: &mut EventCx) {
        self.go_to_part(page, 0, stepping, cx);
    }
    /// `go_to` a part of a PDF page (`LAST_PART` for its last).
    fn go_to_part(&mut self, page: usize, part: usize, stepping: bool, cx: &mut EventCx) {
        if self.layout.busy() || self.pages == 0 {
            return;
        }
        let page = page.min(self.pages - 1);
        if (self.target, self.target_part) == (page, part) {
            return;
        }
        self.back = None;
        self.jump = 0;
        self.jump_destination = None;
        let forward = (page, part) > (self.target, self.target_part);
        self.turn_direction = stepping.then_some(if forward { TurnDirection::Forward } else { TurnDirection::Back });
        self.target = page;
        self.target_part = part;
        self.turn_pending = true;
        self.bars.stepping = stepping;
        if self.batching {
            // Wait until the queued input batch finishes so rapid taps skip
            // intermediate pages rather than drawing or requesting them.
            self.pending_turn = true;
            return;
        }
        self.commit_turn(cx);
    }
    pub(super) fn commit_turn(&mut self, cx: &mut EventCx) {
        if !std::mem::take(&mut self.pending_turn) && self.batching {
            return;
        }
        if self.layout.busy() || self.pages == 0 {
            return;
        }
        if self.shown.as_ref().is_some_and(|p| self.is_target(p) && p.dark == self.dark) {
            self.turn_pending = false;
            self.bars.stepping = false;
            return;
        }
        if let Some(p) = self.cache.get(self.target, self.target_part) {
            self.display(p, cx);
        } else {
            self.request_target();
        }
    }
    /// `page` is the position's page in the current layout, when known.
    pub(super) fn jump_position(&mut self, page: Option<usize>, position: Position, cx: &mut EventCx) -> bool {
        self.pending_turn = false;
        if self.layout.busy() {
            // Page numbers will change. Keep only the stable text destination;
            // the latest choice wins after the new layout's first page arrives.
            self.pending_position = Some(position);
            self.jump = 0;
            self.jump_destination = None;
            return true;
        }
        self.pending_position = None;
        self.turn_pending = true;
        self.turn_direction = None;
        self.bars.stepping = false;
        // A PDF position names its part too.
        let part = pdf::parse_position(&position).filter(|_| self.pdf.is_some()).map_or(0, |(_, part)| part);
        if let Some(p) = page.map(|p| p.min(self.pages.saturating_sub(1))).and_then(|p| self.cache.get(p, part)) {
            self.jump = 0;
            self.jump_destination = None;
            self.target = p.number;
            self.target_part = p.part;
            self.display(p, cx);
        } else {
            self.next_jump += 1;
            self.jump = self.next_jump;
            if let Some(page) = page {
                self.target = page.min(self.pages.saturating_sub(1));
                self.target_part = part;
            }
            self.jump_destination = Some(position.clone());
            self.worker.send(Command::Position { generation: self.cache.generation, position, jump: self.jump });
        }
        true
    }
    /// The displayed page, as a place to come back to.
    pub(super) fn here(&self) -> Option<Origin> {
        self.shown.as_ref().map(|p| Origin {
            position: p.position.clone(),
            page: p.number,
            generation: p.generation,
            offset: self.shown_offset(),
        })
    }
    /// A jump that offers the way back to where the reader was.
    pub(super) fn jump_away(&mut self, page: Option<usize>, position: Position, cx: &mut EventCx) {
        let origin = self.back.take().or_else(|| self.here());
        self.jump_position(page, position, cx);
        self.back = origin;
    }
    /// `jump_away` to a page known only by its number.
    pub(super) fn jump_away_to_page(&mut self, page: usize, cx: &mut EventCx) {
        let origin = self.back.take().or_else(|| self.here());
        self.go_to(page, false, cx);
        self.back = origin;
    }
    /// Asks the book thread where the link under `p` leads: the nearest link
    /// text within `slop` pixels on the displayed page. False when there is
    /// none, so the tap turns the page as usual.
    pub(super) fn follow_link(&mut self, p: crate::geom::Point, slop: i32) -> bool {
        if self.layout.busy() {
            return false;
        }
        let Some(page) = self.shown.as_ref().filter(|page| page.generation == self.cache.generation) else {
            return false;
        };
        let distance = |r: &Rect| {
            let dx = i64::from((r.x - p.x).max(p.x - (r.right() - 1)).max(0));
            let dy = i64::from((r.y - p.y).max(p.y - (r.bottom() - 1)).max(0));
            dx * dx + dy * dy
        };
        let slop = i64::from(slop);
        let Some(&(link, rect)) =
            page.links.iter().filter(|(_, r)| distance(r) <= slop * slop).min_by_key(|(_, r)| distance(r))
        else {
            return false;
        };
        self.next_link += 1;
        let request = LinkRequest { generation: page.generation, page: page.number, link, id: self.next_link };
        self.link_pending = Some((request, rect));
        self.worker.send(Command::Link(request));
        true
    }
    /// A footnote opens over the page it's marked on; any other link jumps,
    /// with the way back offered. Only for the tap still waiting, while its
    /// page is shown with nothing over it and no selection under way (a hold
    /// that started meanwhile keeps its touch).
    pub(super) fn link_arrived(
        &mut self,
        request: LinkRequest,
        result: Result<Option<Link>, String>,
        cx: &mut EventCx,
    ) {
        let Some((_, marker)) = self.link_pending.take_if(|(pending, _)| *pending == request) else { return };
        let shown = self.shown.as_ref().is_some_and(|p| p.generation == request.generation && p.number == request.page);
        if !shown || !matches!(self.overlay, Overlay::None) || self.selection.active() {
            return;
        }
        match result {
            Ok(Some(Link { target, note: Some(note) })) => {
                let font = self.note_font();
                self.overlay = Overlay::Footnote(Box::new(Footnote::new(
                    &note,
                    target,
                    font,
                    self.settings.typography.companion_pt(),
                    cx.theme,
                    self.screen,
                    marker,
                    cx.l10n,
                )));
                cx.redraw();
            }
            Ok(Some(link)) => self.jump_away(None, link.target, cx),
            Ok(None) => {}
            Err(message) => log::warn!("link: {message}"),
        }
    }
    /// The book's font for a footnote's text. None is Literata, which is
    /// built in and also stands for the publisher's fonts: the sheet can't
    /// draw fonts embedded in a book.
    fn note_font(&self) -> Option<FontFace> {
        let name = &self.settings.typography.font;
        self.fonts.iter().find(|f| f.name == *name && f.name != "Literata").cloned()
    }
    /// Asks the book thread for the picture held at `p` on the displayed
    /// page. Only pictures at least 8 mm across or down count: smaller ones
    /// are inline icons and letters, which a hold selects like text. False
    /// when there is none.
    pub(super) fn hold_image(&mut self, p: crate::geom::Point, t: &Theme) -> bool {
        if self.layout.busy() {
            return false;
        }
        let Some(page) = self.shown.as_ref().filter(|page| page.generation == self.cache.generation) else {
            return false;
        };
        let min = t.mm(8.0);
        let Some(image) = (page.image_rects.iter().enumerate())
            .filter(|(_, r)| (r.w >= min || r.h >= min) && r.contains(p))
            .min_by_key(|(_, r)| i64::from(r.w) * i64::from(r.h))
            .map(|(i, _)| i)
        else {
            return false;
        };
        self.next_image += 1;
        let request = ImageRequest { generation: page.generation, page: page.number, image, id: self.next_image };
        self.image_pending = Some(request);
        self.worker.send(Command::Image(request));
        true
    }
    /// A long-press on a comic page: in Panels it goes back to the
    /// underlying view at once; otherwise it asks the book thread which
    /// detected panel is under the press (detection runs there, off the
    /// UI thread, where the part geometry that maps the point back is).
    /// False when there is nothing to do: not a comic, a layout under
    /// way, or the press is off the drawn page.
    pub(super) fn panel_long_press(&mut self, p: crate::geom::Point) -> bool {
        if self.layout.busy() || self.kind() != BookKind::Comic {
            return false;
        }
        if self.pdf.as_ref().is_some_and(|v| v.panels) {
            let mut view = self.pdf.clone().unwrap_or_default();
            view.panels = false;
            self.pdf_changed(view);
            self.panel_touch = true;
            return true;
        }
        if let Some(back) = self.grid_return.take() {
            let mut view = self.pdf.clone().unwrap_or_default();
            view.view = back;
            self.pdf_changed(view);
            self.anchor = pdf::position(self.target, 0);
            self.panel_touch = true;
            return true;
        }
        let Some(page) = self.shown.as_ref().filter(|page| page.generation == self.cache.generation) else {
            return false;
        };
        let Some((at, src, _)) = page.part_at else { return false };
        if !Rect::new(at.x, at.y, src.w, src.h).contains(p) {
            return false;
        }
        self.next_panel += 1;
        let request = PanelRequest {
            generation: page.generation,
            page: page.number,
            part: page.part,
            at: p,
            id: self.next_panel,
        };
        self.panel_pending = Some(request);
        self.panel_touch = true;
        self.worker.send(Command::Panel(request));
        true
    }
    /// The long-press's reply, while the page and part asked about are
    /// still shown with nothing over them: a panel switches Panels on at
    /// it; a quarter (a page without panels) switches to Grid at it,
    /// remembering the view to go back to. Already in Grid, or off the
    /// page, it toasts and changes nothing.
    pub(super) fn panel_arrived(&mut self, request: PanelRequest, zoom: Option<pdf::Zoom>, cx: &mut EventCx) {
        if self.panel_pending.take_if(|pending| *pending == request).is_none() {
            return;
        }
        let shown = self
            .shown
            .as_ref()
            .is_some_and(|p| p.generation == request.generation && p.number == request.page && p.part == request.part);
        if !shown || !matches!(self.overlay, Overlay::None) || self.selection.active() {
            return;
        }
        let view = self.pdf.clone().unwrap_or_default();
        match zoom {
            Some(pdf::Zoom::Panel(part)) => {
                let mut view = self.pdf.clone().unwrap_or_default();
                view.panels = true;
                self.pdf_changed(view);
                // After `pdf_changed`, whose Panels switch re-anchors to
                // part 0: the layout it debounces goes to the pressed
                // panel instead. (The guard in `display` keeps a stale
                // page drawn in the other mode from moving it back.)
                self.anchor = pdf::position(request.page, part);
            }
            Some(pdf::Zoom::Quarter(part)) if view.view != pdf::View::Grid => {
                let back = view.view;
                self.pdf_changed(pdf::PdfView { view: pdf::View::Grid, ..view });
                self.grid_return = Some(back);
                // As for a panel: the layout goes to the pressed quarter,
                // and `display` keeps a stale page from moving it back.
                self.anchor = pdf::position(request.page, part);
            }
            _ => cx.toast(cx.l10n.t("reader-no-panels-found"), None),
        }
    }
    /// The held picture opens full screen, while its page is still shown
    /// with nothing over it and no selection under way.
    pub(super) fn image_arrived(
        &mut self,
        request: ImageRequest,
        result: Result<crate::document::ViewerImage, String>,
        cx: &mut EventCx,
    ) {
        if self.image_pending.take_if(|pending| *pending == request).is_none() {
            return;
        }
        let shown = self.shown.as_ref().is_some_and(|p| p.generation == request.generation && p.number == request.page);
        if !shown || !matches!(self.overlay, Overlay::None) || self.selection.active() {
            return;
        }
        match result {
            Ok(image) => {
                self.bars.sampler.reset();
                self.overlay = Overlay::ImageViewer(Box::new(ImageViewer::new(image, self.screen, cx.theme)));
                cx.refresh(self.screen, RefreshMode::Clean);
            }
            Err(message) => {
                log::warn!("image: {message}");
                cx.toast(cx.l10n.t("reader-open-picture-error"), None);
            }
        }
    }
    /// The back pill shows on the page a jump arrived at, over the bare page.
    pub(super) fn back_visible(&self) -> bool {
        matches!(self.overlay, Overlay::None)
            && !self.selection.extending
            && self.selection.selected.is_none()
            && self.search_bar.is_none()
            && !self.layout.busy()
            && self.back.as_ref().is_some_and(|o| {
                self.shown.as_ref().is_some_and(|p| p.generation != o.generation || p.number != o.page)
            })
    }
    pub(super) fn back_label(&self) -> String {
        let l10n = self.store.l10n();
        let Some(origin) = &self.back else { return String::new() };
        if origin.generation != self.cache.generation {
            // Page numbers changed with the layout; the place itself didn't.
            return l10n.t("reader-back-previous").into_owned();
        }
        let Some(page) = self.page_numbering().point_label(origin.page, origin.offset) else {
            return l10n.t("reader-back-previous").into_owned();
        };
        let mut label = l10n.fmt("reader-back-page", &[("page", page.into())]);
        if let Some(title) = reader::chapter_title(&self.toc, origin.page) {
            label.push_str(" · ");
            label.push_str(&crate::gfx::isolate_bidi(&title));
        }
        label
    }
    pub(super) fn go_back(&mut self, cx: &mut EventCx) {
        let Some(origin) = self.back.take() else { return };
        let page = (origin.generation == self.cache.generation).then_some(origin.page);
        self.jump_position(page, origin.position, cx);
        cx.redraw();
    }
}
