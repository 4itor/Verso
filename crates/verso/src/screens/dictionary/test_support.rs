//! Test-only samples of the card: its layouts for `screens/fit_tests.rs`
//! and the Russian word-forms pack the card offers.

use super::*;

/// The card on each tab, at both edges, with the pager where it has one.
pub(in crate::screens) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    use crate::{platform::Waker, store::Store, ui::fit::Parts};
    let root = std::env::temp_dir().join(format!("verso-lookup-fit-{}", std::process::id()));
    let worker = Rc::new(Worker::new(Store::at(root), Waker::new(|| {})));
    let word = |y| Rect::new(screen.w / 4, y, t.mm(15.0), t.mm(4.0));
    let line = t.dictionary_body.line_height().ceil() as i32;
    let mut samples = Vec::new();
    for word in [word(screen.h / 8), word(screen.h * 7 / 8)] {
        for (tab, typing) in [
            (Tab::Dictionary, false),
            (Tab::Wikipedia, false),
            (Tab::Translate, false),
            (Tab::Dictionary, true),
            (Tab::Wikipedia, true),
        ] {
            let tabs = Tabs::offline_in(tab, l10n);
            let mut l =
                Lookup::in_context("word", None, worker.clone(), t, screen, Some(word), Default::default(), tabs, l10n);
            worker.cancel();
            // A definition of several pages.
            l.pending = false;
            l.state = State::Definition { entries: Vec::new(), base_forms: None };
            l.keyboard.visible = typing;
            l.paged = true;
            l.place(t);
            let mut buttons = vec![];
            if typing {
                buttons.push(l.search.rect());
            } else {
                buttons.extend([l.tabs.rect(), l.pager.rect()]);
                buttons.extend(l.actions.iter().map(Button::rect));
                if tab == Tab::Dictionary {
                    buttons.extend([l.previous.rect(), l.switcher.rect(), l.next.rect()]);
                }
                if tab == Tab::Wikipedia {
                    // Other matches has the place of their count.
                    buttons.extend([l.hit_count, l.edition.rect()]);
                }
            }
            // Hidden while Translate asks for a language.
            if !typing && tab != Tab::Translate {
                buttons.push(l.text_button.rect());
            }
            let body = if typing { l.body_full } else { l.body };
            let mut parts = Parts::new("Lookup", l.sheet.rect(), buttons).body(l.heading, l.heading.h);
            parts = parts.body(body, 3 * line).dense(t.mm(7.0));
            if typing {
                parts = parts.keyboard(l.keyboard.rect());
            }
            samples.push(parts);
            if tab == Tab::Dictionary && !typing {
                l.size_row = Some(SizeRow::new(l.text_size, t, l10n));
                l.place(t);
                let buttons = l.size_row.as_ref().unwrap().targets();
                samples.push(Parts::new("Lookup text size", l.sheet.rect(), buttons).dense(t.mm(7.0)));
                // A Russian miss: the field, and Download beside Manage.
                let mut l = Lookup::in_context(
                    "читала",
                    None,
                    worker.clone(),
                    t,
                    screen,
                    Some(word),
                    Default::default(),
                    Tabs::offline_in(tab, l10n),
                    l10n,
                )
                .with_forms_offer(Some(forms_pack()), t);
                worker.cancel();
                l.pending = false;
                l.state = State::NoResult;
                l.place(t);
                let rows = [l.search.rect(), l.previous.rect(), l.switcher.rect(), l.next.rect()];
                let buttons = rows.into_iter().chain([l.download.rect(), l.manage.rect()]);
                let buttons = buttons.chain(l.actions.iter().map(Button::rect));
                samples.push(Parts::new("Lookup Russian miss", l.sheet.rect(), buttons).dense(t.mm(7.0)));
            }
            if tab == Tab::Translate {
                // First use: at least two languages a page.
                let list = l.list.as_ref().unwrap();
                let rows = (0..2).map(|i| list.row_rect(i));
                let buttons = rows.chain([l.pager.rect()]).chain(l.actions.iter().map(Button::rect));
                samples.push(Parts::new("Lookup first language", l.sheet.rect(), buttons).dense(t.mm(7.0)));
                // The same language on both sides: its message and the way out.
                let languages = Languages { source: Some("en"), ..Languages::for_test(None, Some("en")) };
                l.tabs.set_languages(languages);
                l.show_new_reply();
                l.paged = false;
                l.place(t);
                let pickers = [l.source.rect(), l.target.rect(), l.another_language.rect()];
                let buttons = pickers.into_iter().chain(l.actions.iter().map(Button::rect));
                samples.push(
                    Parts::new("Lookup same language", l.sheet.rect(), buttons).body(l.body, 3 * line).dense(t.mm(7.0)),
                );
            }
            if tab != Tab::Wikipedia || typing {
                continue;
            }
            // Offline: the message, Retry and no pager.
            while l.tabs.waiting() {
                l.tabs.receive();
                std::thread::yield_now();
            }
            l.paged = false;
            l.place(t);
            let buttons = [l.edition.rect(), l.retry.rect()].into_iter().chain(l.actions.iter().map(Button::rect));
            samples.push(Parts::new("Lookup error", l.sheet.rect(), buttons).body(l.body, 3 * line).dense(t.mm(7.0)));
            l.choose_edition();
            l.place(t);
            let (_, chooser) = l.chooser.as_ref().unwrap();
            let buttons = chooser.targets().into_iter().chain([l.tabs.rect()]);
            samples.push(Parts::new("Lookup languages", l.sheet.rect(), buttons).dense(t.mm(7.0)));
        }
    }
    samples
}

/// The Russian word-forms pack as `Updates::offer` returns it.
pub(crate) fn forms_pack() -> Module {
    Module {
        id: "wordforms-ru".into(),
        name: "Russian word forms".into(),
        description: String::new(),
        download: 2_800_000,
        unpacked: 9_000_000,
        min_app: None,
        hash: String::new(),
        install: "verso/wordforms".into(),
    }
}
