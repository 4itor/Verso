//! A book's footnote, shown over the page its marker is on. The reading
//! position stays put; "Go to note" jumps to the note in the book, and the
//! reader's back pill returns from there.
use crate::{
    document::{FontFace, Note, Position},
    geom::Rect,
    gfx::Family,
    i18n::L10n,
    screens::styled_sheet::{StyledSheet, StyledSheetEvent},
    ui::{
        gesture::Gesture,
        theme::Theme,
        widget::DrawCx,
        widgets::{Button, ButtonKind, Sheet},
    },
};

pub enum FootnoteEvent {
    Close,
    GoTo(Position),
}

pub struct Footnote {
    view: StyledSheet,
    target: Position,
    /// The book's font, for the note's text.
    font: Option<FontFace>,
}

/// "Note 12" for a numbered marker, "Note" for a symbol or linked phrase.
fn title(label: &str, l10n: L10n) -> String {
    let numbered = !label.is_empty() && label.chars().count() <= 6 && label.chars().all(char::is_alphanumeric);
    if numbered {
        l10n.fmt("footnote-title-numbered", &[("label", label.into())])
    } else {
        l10n.t("footnote-title").into_owned()
    }
}

impl Footnote {
    /// `marker` is where the tapped link is on the page. A bottom sheet as
    /// tall as the note needs, up to 3/5 of the screen; in landscape a side
    /// panel away from the marker. The note's text is in `font`, or Literata
    /// for `None`, at `size_pt` points (`Typography::companion_pt`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        note: &Note,
        target: Position,
        font: Option<FontFace>,
        size_pt: i32,
        t: &Theme,
        screen: Rect,
        marker: Rect,
        l10n: L10n,
    ) -> Self {
        let side = screen.w > screen.h;
        let title = title(&note.label, l10n);
        let sheet = if side {
            let right = marker.center().x < screen.center().x;
            Sheet::side(title, (screen.w * 11 / 20).max(t.mm(72.0)).min(screen.w), right, screen, t)
        } else {
            Sheet::open(title, screen.h * 3 / 5, screen, t)
        };
        // Differs only in the text's styles, so `draw` can lay out with the
        // plain theme.
        let t = &t.with_dictionary_size(size_pt);
        let go = Button::new(l10n.t("footnote-go-to"), ButtonKind::Secondary);
        let mut view =
            StyledSheet::new(sheet, screen, &note.html, &l10n.t("footnote-empty"), "note", Family::Note, t, l10n)
                .with_button(go, t);
        if side {
            view = view.at_side();
        }
        Self { view, target, font }
    }

    #[cfg(test)]
    pub fn font(&self) -> Option<&str> {
        self.font.as_ref().map(|f| f.name.as_str())
    }

    #[cfg(test)]
    pub fn go_rect(&self) -> Rect {
        self.view.button.as_ref().unwrap().rect()
    }

    pub fn visual_state(&self) -> (bool, bool, (usize, usize, bool, bool, bool)) {
        self.view.visual_state()
    }

    pub fn on_gesture(&mut self, g: &Gesture) -> Option<FootnoteEvent> {
        match self.view.on_gesture(g)? {
            StyledSheetEvent::Close => Some(FootnoteEvent::Close),
            StyledSheetEvent::Button => Some(FootnoteEvent::GoTo(self.target.clone())),
        }
    }

    pub fn on_key(&mut self, key: crate::platform::KeyAction) -> bool {
        self.view.on_key(key)
    }

    pub fn draw(&mut self, cx: &mut DrawCx) {
        cx.text.set_note_font(self.font.as_ref().and_then(|f| Some((f.name.as_str(), f.file.as_deref()?))));
        self.view.draw(cx);
    }
}

/// A note too long for one page, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    let note = Note { label: "12".into(), html: "<p>A long note that runs on. </p>".repeat(80) };
    let f = Footnote::new(
        &note,
        Position::default(),
        None,
        14,
        t,
        screen,
        Rect::new(screen.w / 4, screen.h / 3, 20, 20),
        l10n,
    );
    let v = &f.view;
    let line = t.body.line_height().ceil() as i32;
    vec![
        crate::ui::fit::Parts::new("Footnote", v.sheet.rect(), [v.text.pager.rect(), f.go_rect()])
            .body(v.text.body(), line),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{StyledBlock, TextRenderer};

    #[test]
    fn notes_keep_their_text_and_styles() {
        let t = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let note = Note {
            label: "2".into(),
            html: "<div><div><b></b></div><div> Second note, with <i>italic</i> words.</div><div></div></div>".into(),
        };
        let l10n = L10n::default();
        let f = Footnote::new(&note, Position("p".into()), None, 12, &t, screen, Rect::new(100, 100, 20, 20), l10n);
        let texts: Vec<_> = f
            .view
            .text
            .blocks()
            .iter()
            .filter_map(|b| if let StyledBlock::Paragraph(p) = b { Some(p.text.as_str()) } else { None })
            .collect();
        assert_eq!(texts, ["Second note, with italic words."]);
        let StyledBlock::Paragraph(p) = &f.view.text.blocks()[0] else { panic!() };
        assert!(
            p.spans
                .iter()
                .any(|s| &p.text[s.bytes.clone()] == "italic" && s.style.contains(crate::gfx::SpanStyle::ITALIC))
        );
        assert_eq!(f.view.sheet.title, "Note 2");
        assert_eq!(p.base.size, t.pt(12.0), "at the size asked for");
        let empty = Footnote::new(
            &Note { label: "*".into(), html: "<div></div>".into() },
            Position("p".into()),
            None,
            9,
            &t,
            screen,
            Rect::default(),
            l10n,
        );
        assert!(
            matches!(&empty.view.text.blocks()[0], StyledBlock::Paragraph(p) if p.text == "This note has no text.")
        );
    }

    #[test]
    fn short_notes_get_a_short_sheet_and_landscape_a_side_panel() {
        let t = Theme::for_dpi(300);
        let (mut canvas, mut text, mut icons) =
            (crate::gfx::Canvas::new(1272, 1696), TextRenderer::new(), crate::gfx::IconRenderer::default());
        let l10n = L10n::default();
        let note = Note { label: "1".into(), html: "<div>One line.</div>".into() };
        let screen = Rect::new(0, 0, 1272, 1696);
        let mut f = Footnote::new(&note, Position("p".into()), None, 9, &t, screen, Rect::default(), l10n);
        let full = f.view.sheet.rect();
        let mut hints = vec![];
        f.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
        assert!(
            f.view.sheet.rect().h < full.h / 2 && f.view.sheet.rect().bottom() == screen.bottom(),
            "{:?}",
            f.view.sheet.rect()
        );
        assert!(f.go_rect().bottom() <= screen.bottom() && f.view.text.body().bottom() <= f.go_rect().y);
        let long = Note { label: "1".into(), html: "<p>A long note sentence goes on.</p>".repeat(300) };
        let mut f = Footnote::new(&long, Position("p".into()), None, 9, &t, screen, Rect::default(), l10n);
        f.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
        assert_eq!(f.view.sheet.rect(), full, "a long note keeps the tall sheet");
        assert!(f.view.text.pager.pages > 1);
        assert!(
            f.on_gesture(&Gesture::Swipe {
                dir: crate::ui::gesture::Direction::Left,
                from: f.view.text.body().center(),
                to: f.view.text.body().center()
            })
            .is_none()
        );
        assert_eq!(f.view.text.pager.page, 1);
        let wide = Rect::new(0, 0, 1696, 1272);
        let f = Footnote::new(&note, Position("p".into()), None, 9, &t, wide, Rect::new(100, 100, 20, 20), l10n);
        assert_eq!(f.view.sheet.rect().right(), wide.right(), "away from a marker on the left");
    }

    #[test]
    fn titles_name_numbered_markers() {
        let l10n = L10n::default();
        assert_eq!(title("12", l10n), "Note 12");
        assert_eq!(title("iv", l10n), "Note iv");
        assert_eq!(title("*", l10n), "Note");
        assert_eq!(title("Gilfanon a · Davrobel", l10n), "Note");
        assert_eq!(title("", l10n), "Note");
    }
}
