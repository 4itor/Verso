//! The Home screen: its summary layout, cards, settings and deferred
//! updates.

use super::*;

#[test]
fn home_is_summary_only_and_defers_updates_under_touch_and_details() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-lazy")?;
    let index = store.library();
    for (i, b) in index.books.iter().take(6).enumerate() {
        store.save_book(
            &b.id,
            &BookState {
                position: crate::document::Position("exact".into()),
                last_opened: i as u64 + 1,
                progress: 4321,
                ..Default::default()
            },
        )?;
    }
    store.rebuild_home_summary(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = Books::with_store(&t, screen, Rc::new(Worker::stub()), store.clone());
    assert!(books.is_home());
    assert!(!books.browsing_ready);
    assert!(books.index.books.is_empty() && books.states.is_empty() && books.collections.folders.is_empty());
    assert_eq!(books.home_view.continue_id.as_deref(), Some("5"));
    assert_eq!(books.books.len(), 4);
    with_cx(&t, screen, |cx| {
        let point = books.home_view.continue_rect.center();
        books.on_gesture(Gesture::Down(point), cx);
        books.pending_home = Some(Summary::default());
        books.pending = Some(Snapshot { index: Arc::new(index.clone()), ..Default::default() });
        books.apply_pending(cx);
        assert_eq!(books.home_view.continue_id.as_deref(), Some("5"));
        books.on_gesture(Gesture::LongPress(point), cx);
        books.on_gesture(Gesture::End(point), cx);
        assert!(books.menu().is_some());
        books.apply_pending(cx);
        assert!(books.pending_home.is_some());
        books.overlay = None;
        books.overlay = Some(Overlay::Details(Details::from_text(&t, screen, "Book", "details".into())));
        books.apply_pending(cx);
        assert!(books.pending_home.is_some());
        books.overlay = None;
        assert!(books.apply_pending(cx));
        assert!(books.books.is_empty() && books.home_view.continue_id.is_none());
        assert!(books.pending.is_some());
        assert!(!books.browsing_ready && books.states.is_empty());
        // Search from Home prepares the index once, then closes back to Home.
        books.toggle_search(cx);
        assert!(books.browsing_ready);
        assert_eq!(books.search.as_ref().unwrap().scope, Scope::All);
        assert!(!books.search.as_ref().unwrap().current.enabled);
        books.toggle_search(cx);
        assert!(books.is_home());
    });
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_portrait_layout_matches_mockup_dimensions_and_cover_outlines() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-portrait-spec")?;
    let mut index = store.library();
    for (i, b) in index.books.iter_mut().take(5).enumerate() {
        b.metadata.title = if i == 0 {
            "A Very Long Book Title That Should Wrap Cleanly Across Two Lines Without Overflowing".into()
        } else {
            format!("Recent Title {i}")
        };
        store.save_book(
            &b.id,
            &BookState {
                position: if i == 0 { crate::document::Position("p1".into()) } else { Default::default() },
                progress: if i == 0 { 3400 } else { 0 },
                last_opened: 100 - i as u64,
                ..Default::default()
            },
        )?;
    }
    store.save_library(&index)?;
    store.rebuild_home_summary(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    // Continue reading cover matches 312 × 468 at 300 dpi.
    let continue_cover = continue_cover_rect(books.home_view.continue_rect);
    assert_eq!((continue_cover.w, continue_cover.h), (312, 468));
    assert_eq!(continue_cover.x, t.margin);
    // Divider separates Continue reading from Recent books.
    let div_y = books.home_view.divider_y.expect("divider between Continue and Recent");
    assert!(div_y > books.home_view.continue_rect.bottom() && div_y < books.header.y);
    // 4-column flush Recent books row with 258 × 387 covers.
    let cells = books.grid.cells();
    assert_eq!(cells[0].1.x, t.margin);
    assert_eq!(cells[3].1.right(), screen.right() - t.margin);
    for (_, cell) in &cells {
        let cover = books.cover_rect(*cell, &t);
        assert_eq!((cover.w, cover.h), (258, 387));
    }
    assert_eq!(books.home_view.library_card.h, 156);
    // Drawing paints a 3 px black divider.
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    let mut hints = Vec::new();
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
    let px = |canvas: &crate::gfx::Canvas, x: i32, y: i32| canvas.gray_data()[y as usize * 1272 + x as usize];
    assert_eq!(px(&canvas, t.margin + 100, div_y), INK);
    // Pressing the Library card inverts it with a Fast hint.
    let card_pt = books.home_view.library_card.center();
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(card_pt), cx);
    });
    hints.clear();
    canvas.fill(PAPER);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut hints));
    assert!(hints.iter().any(|h| h.rect == books.home_view.library_card && h.mode == RefreshMode::Fast));
    assert_eq!(px(&canvas, books.home_view.library_card.x + 20, books.home_view.library_card.y + 20), INK_FILL);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_bottom_cards_fit_their_text_and_reading_stats_opens() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-cards")?;
    let mut text = crate::gfx::TextRenderer::new();
    for (w, h, dpi) in crate::ui::fit::SCREENS {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let mut books =
            Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
        // Where the cards go: books_layout_fits_six_screens.
        let stats = books.home_view.stats_card;
        let card = HomeCard::at(&t, stats);
        assert_eq!(card.narrow, (w, h) == (600, 800), "only a 6\" Kindle upright shortens the title");
        for &l10n in crate::i18n::locales() {
            let titles = [
                if card.narrow { l10n.t("home-card-stats-short") } else { l10n.t("home-card-stats") },
                l10n.t("home-card-library"),
            ];
            for title in titles {
                assert!(
                    text.width(&title, card.title_style) <= card.title.w as f32,
                    "{title} ({}) at {w}x{h}",
                    l10n.code()
                );
            }
            let today = l10n
                .fmt("home-stats-today", &[("duration", crate::screens::stats::short_duration(38 * 60, l10n).into())]);
            let week = l10n.fmt(
                "home-stats-week",
                &[("duration", crate::screens::stats::short_duration((12 * 60 + 45) * 60, l10n).into())],
            );
            let books_count =
                crate::screens::books::text::counted(345, crate::screens::books::text::CountNoun::Book, l10n);
            // The longest goal texts: the most a goal can be against, the
            // most read today (over the goal can't be longer), and a week.
            let goal_min_today = l10n.fmt(
                "home-stats-goal-min",
                &[
                    ("done", crate::screens::stats::short_mins(7 * 60 + 45, l10n).into()),
                    ("goal", crate::screens::stats::short_mins(8 * 60, l10n).into()),
                ],
            );
            let goal_min_short = l10n.fmt(
                "home-stats-goal-min-short",
                &[
                    ("done", crate::screens::stats::short_mins(7 * 60 + 45, l10n).into()),
                    ("goal", crate::screens::stats::short_mins(8 * 60, l10n).into()),
                ],
            );
            let goal_pages_short = l10n.fmt(
                "home-stats-goal-pages-short",
                &[
                    ("count", 1000_usize.into()),
                    ("done", crate::screens::stats::grouped(999, l10n).into()),
                    ("goal", crate::screens::stats::grouped(1000, l10n).into()),
                ],
            );
            // A week in pages, in its short form ("1,000 pages this week"
            // doesn't fit a 6" Kindle upright).
            let week_pages = l10n.fmt(
                "home-stats-pages-week",
                &[(
                    "amount",
                    l10n.fmt(
                        "stats-compact-pages",
                        &[("pages", crate::screens::stats::short_pages(9_999, l10n).into())],
                    )
                    .into(),
                )],
            );
            let goal_met = l10n.fmt(
                "home-stats-goal-met",
                &[("amount", crate::screens::stats::short_duration(8 * 60 * 60, l10n).into())],
            );
            for subtitle in [
                today,
                week,
                l10n.t("home-stats-none-yet").into_owned(),
                l10n.t("home-stats-none-week").into_owned(),
                books_count,
                goal_min_today,
                goal_min_short,
                goal_pages_short,
                week_pages,
                goal_met,
                l10n.t("home-stats-goal-met-short").into_owned(),
            ] {
                assert!(
                    text.width(&subtitle, t.small) <= card.subtitle.w as f32,
                    "{subtitle} ({}) at {w}x{h}",
                    l10n.code()
                );
            }
        }
        // Tapping the card opens Reading Stats.
        let mut pushed = false;
        with_cx(&t, screen, |cx| {
            books.on_gesture(Gesture::Down(stats.center()), cx);
            pushed = matches!(books.on_gesture(Gesture::Tap(stats.center()), cx), Action::Push(_));
        });
        assert!(pushed, "{w}x{h}");
    }
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn the_stats_card_rolls_over_to_the_week_and_reads_again_on_waking() -> anyhow::Result<()> {
    use crate::stats::{Day, store::StatsSummary};
    let summary = StatsSummary {
        version: 1,
        date: "2026-12-01".into(),
        today_secs: 38 * 60,
        today_pages: Some(38),
        week_start: "2026-11-30".into(),
        week_secs: 250 * 60,
        week_pages: Some(250),
    };
    let l10n = L10n::default();
    let on = |date: &str| stats_subtitle(Some(&summary), Day::parse(date), l10n);
    assert_eq!(on("2026-12-01"), "38 min today");
    assert_eq!(on("2026-12-02"), "4h 10m this week", "a new day");
    assert_eq!(on("2026-12-07"), "None this week", "a new week");
    let glance = StatsSummary { today_secs: 25, week_secs: 25, ..summary.clone() };
    assert_eq!(stats_subtitle(Some(&glance), Day::parse("2026-12-01"), l10n), "< 1 min today", "as in Overview");
    assert_eq!(stats_subtitle(None, Day::parse("2026-12-01"), l10n), "No reading yet");
    // With a goal: today against it, met, or this week in its measure.
    use crate::stats::aggregate::{Goal, Measure};
    let time_goal = Goal { measure: Measure::Time, target: 30 };
    let pages_goal = Goal { measure: Measure::Pages, target: 50 };
    let goal_text = |s: &StatsSummary, date: &str, goal: Goal| stats_subtitles(Some(s), Day::parse(date), goal, l10n);
    assert_eq!(goal_text(&summary, "2026-12-01", time_goal).0, "Goal met · 38 min today", "met in minutes");
    assert_eq!(goal_text(&summary, "2026-12-01", time_goal).1, "Goal met today", "its short form");
    let under_min = StatsSummary { today_secs: 20 * 60, ..summary.clone() };
    assert_eq!(goal_text(&under_min, "2026-12-01", time_goal).0, "20m / 30m today");
    assert_eq!(goal_text(&under_min, "2026-12-01", time_goal).1, "20m/30m", "an under-goal short form");
    assert_eq!(goal_text(&summary, "2026-12-02", time_goal).0, "4h 10m this week", "nothing today, this week");
    assert_eq!(goal_text(&summary, "2026-12-01", pages_goal).0, "38 / 50 pages today", "under a page goal");
    assert_eq!(goal_text(&summary, "2026-12-01", pages_goal).1, "38/50 pages", "its short form");
    let met_pages = StatsSummary { today_pages: Some(50), ..summary.clone() };
    assert_eq!(goal_text(&met_pages, "2026-12-01", pages_goal).0, "Goal met · 50 pages today");
    assert_eq!(goal_text(&met_pages, "2026-12-01", pages_goal).1, "Goal met today");
    let one_page = StatsSummary { today_pages: Some(1), ..summary.clone() };
    assert_eq!(goal_text(&one_page, "2026-12-01", pages_goal).0, "1 / 50 pages today", "the noun follows the goal");
    let unread_pages = StatsSummary { today_pages: Some(0), ..summary.clone() };
    assert_eq!(
        goal_text(&unread_pages, "2026-12-01", pages_goal).0,
        "0 / 50 pages today",
        "read by time, no pages yet"
    );
    assert_eq!(goal_text(&summary, "2026-12-02", pages_goal).0, "250 pages this week", "this week in pages");
    assert_eq!(goal_text(&summary, "2026-12-02", pages_goal).1, "250p this week", "its short form");
    assert_eq!(goal_text(&summary, "2026-12-07", pages_goal).0, "None this week", "a new week");
    // A page goal set, but the summary has no pages yet (written before pages
    // were kept): time, as with no goal.
    let no_pages = StatsSummary { today_pages: None, week_pages: None, ..summary.clone() };
    assert_eq!(goal_text(&no_pages, "2026-12-01", pages_goal).0, "38 min today", "no pages kept yet");
    assert_eq!(goal_text(&no_pages, "2026-12-02", pages_goal).0, "4h 10m this week");
    let (store, root) = collection_fixture("stats-card")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    assert_eq!(books.home_view.stats_subtitle, "No reading yet");
    let today = Day::today().unwrap();
    let written = StatsSummary {
        date: today.to_string(),
        week_start: today.monday().to_string(),
        today_secs: 45 * 60,
        week_secs: 45 * 60,
        ..summary
    };
    std::fs::create_dir_all(crate::stats::store::dir(&root))?;
    crate::store::atomic(&crate::stats::store::dir(&root).join("summary.json"), &written)?;
    books.on_wake(std::time::Instant::now());
    assert_eq!(books.home_view.stats_subtitle, "45 min today");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn the_stats_card_follows_a_goal_changed_in_settings_on_return() -> anyhow::Result<()> {
    use crate::stats::Day;
    let (store, root) = collection_fixture("stats-card-goal")?;
    let today = Day::today().unwrap();
    let written = crate::stats::store::StatsSummary {
        version: 1,
        date: today.to_string(),
        today_secs: 20 * 60,
        today_pages: Some(20),
        week_start: today.monday().to_string(),
        week_secs: 20 * 60,
        week_pages: Some(20),
    };
    std::fs::create_dir_all(crate::stats::store::dir(&root))?;
    crate::store::atomic(&crate::stats::store::dir(&root).join("summary.json"), &written)?;
    store.update_settings(|s| {
        s.daily_reading_goal_mins = 30;
        s.daily_reading_goal_pages = 50;
    })?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    assert_eq!(books.home_view.stats_subtitle, "20m / 30m today", "with the minutes goal");
    // The goal kind is switched under Home (Reading Stats was open over it):
    // coming back rebuilds the subtitle from the settings as they now stand.
    store.update_settings(|s| s.daily_goal_kind = crate::store::GoalKind::Pages)?;
    with_cx(&t, screen, |cx| books.on_return(cx));
    assert_eq!(books.home_view.stats_subtitle, "20 / 50 pages today", "with the page goal");
    assert_eq!(books.home_view.stats_subtitle_short, "20/50 pages");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_empty_and_partial_states_anchor_library_card() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-states")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    // 1. Fresh launch before scan completes: empty Home, "Scanning…" subtitle, card at bottom.
    assert!(books.home_view.continue_id.is_none() && books.books.is_empty());
    assert!(books.home_view.divider_y.is_none());
    assert_eq!(books.library_card_subtitle(), "Scanning…");
    assert_eq!(books.home_message(), Some(HomeMessage::Finding));
    assert_eq!(books.home_view.library_card.bottom(), screen.bottom() - t.margin);
    let empty_card = books.home_view.library_card;
    let empty_notice = books.home_view.notice_rect;
    // Prompt draws inside the empty region above notice_rect.
    let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    let gray = canvas.gray_data();
    let prompt_ink = (t.top_bar..books.home_view.notice_rect.y)
        .flat_map(|y| (t.margin..screen.right() - t.margin).map(move |x| gray[y as usize * 1272 + x as usize]))
        .any(|p| p < PAPER);
    assert!(prompt_ink, "empty Home shows the muted prompt above the Library card");
    // The worker calls the unscanned Home complete. Only a finished scan
    // of these folders says there are no books.
    books.home.complete = true;
    let background = |books: &mut Books| {
        let mut redraw = false;
        with_cx(&t, screen, |cx| {
            books.on_background(cx);
            redraw = *cx.needs_redraw;
        });
        redraw
    };
    assert!(!background(&mut books), "nothing new to show");
    assert_eq!(books.library_card_subtitle(), "Scanning…");
    books.scanning = false;
    for roots in [None, Some(vec![PathBuf::from("/old")])] {
        books.scanned = roots;
        assert_eq!(books.home_message(), Some(HomeMessage::Finding));
    }
    books.scanned = Some(books.roots.clone());
    for waiting in [true, false] {
        books.pending_home = waiting.then(Summary::default);
        let message = if waiting { HomeMessage::Finding } else { HomeMessage::NoBooks };
        assert_eq!(books.home_message(), Some(message));
    }
    books.changes = vec![(1, PathChange::Remove("/books/x.epub".into()))];
    assert_eq!(books.home_message(), Some(HomeMessage::Finding), "the worker's Home may still bring books");
    books.changes.clear();
    assert_eq!(books.library_card_subtitle(), "Empty");
    with_cx(&t, screen, |cx| {
        books.redraw_home_status(cx);
        assert!(*cx.needs_redraw, "an empty scan changes no book, but the message");
    });
    // No books: both ways to get some. Choose folders opens Settings'
    // Library page alone, so Back comes back here.
    let transfer = books.home_view.transfer.rect();
    assert!(transfer.y > t.top_bar && transfer.bottom() < books.home_view.notice_rect.y);
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(transfer.center()), cx);
        assert!(matches!(books.on_gesture(Gesture::Tap(transfer.center()), cx), Action::Push(_)));
    });
    let folders = books.home_view.folders.rect();
    assert!(folders.y > t.top_bar && folders.bottom() < books.home_view.notice_rect.y);
    with_cx(&t, screen, |cx| {
        books.on_gesture(Gesture::Down(folders.center()), cx);
        assert!(matches!(
            books.on_gesture(Gesture::Tap(folders.center()), cx),
            Action::OpenSettings(Some(crate::screens::settings::PageId::Library))
        ));
    });

    // The shelf: two rows while nothing was opened, one under the first
    // book opened, gone with the second.
    let index = store.library();
    for (opened, continues, shown) in [(0, false, 8), (1, true, 4), (2, true, 1)] {
        if opened > 0 {
            let state = BookState {
                position: crate::document::Position("p".into()),
                last_opened: opened,
                ..Default::default()
            };
            store.save_book(&index.books[opened as usize].id, &state)?;
        }
        store.rebuild_home_summary(&index)?;
        books.home = store.home_summary().unwrap();
        books.refresh(&t);
        assert_eq!((books.home_view.continue_id.is_some(), books.books.len()), (continues, shown), "{opened} opened");
        assert_eq!(books.home_message(), None);
        assert_eq!(books.home.shelf(8).is_empty(), opened == 2);
    }

    // 2. Recents-only (no Continue reading): Recent books starts near the top; card stays at bottom.
    for (i, b) in index.books.iter().take(3).enumerate() {
        store.save_book(&b.id, &BookState { last_opened: 10 + i as u64, ..Default::default() })?;
    }
    store.rebuild_home_summary(&index)?;
    books.home = store.home_summary().unwrap();
    books.refresh(&t);
    assert!(books.home_view.continue_id.is_none() && books.home_view.divider_y.is_none());
    assert_eq!(books.books.len(), 3);
    assert!(books.header.y < t.top_bar + t.mm(5.0), "Recent books starts near the top without Continue reading");
    assert_eq!(books.home_view.library_card, empty_card);
    assert_eq!(books.home_view.notice_rect, empty_notice);

    // 3. Continue-only (no Recent books): Continue reading shown, no orphan divider, card stays at bottom.
    books.home.books.truncate(1);
    books.home.books[0].status.has_position = true;
    books.refresh(&t);
    assert!(books.home_view.continue_id.is_some() && books.books.is_empty());
    assert!(books.home_view.divider_y.is_none(), "no divider without Recent books below");
    assert_eq!(books.home_view.library_card, empty_card);
    assert_eq!(books.home_view.notice_rect, empty_notice);
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_settings_hide_recent_books_and_reading_stats() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-settings")?;
    let mut index = store.library();
    for (i, b) in index.books.iter_mut().take(5).enumerate() {
        b.cover = library::Cover::Ready(format!("cover-{i}.png"));
        store.save_book(
            &b.id,
            &BookState {
                position: if i == 0 { crate::document::Position("p1".into()) } else { Default::default() },
                progress: 4500,
                last_opened: 50 - i as u64,
                ..Default::default()
            },
        )?;
    }
    store.rebuild_home_summary(&index)?;
    let (_, mut text, mut icons) = renderers(1, 1);

    // Every screen fits with both hidden: centered Library card (never narrow)
    // and a centered solo Continue reading card spanning full-width notice.
    store.update_settings(|s| (s.home_recent_books, s.home_reading_stats) = (false, false))?;
    for (w, h, dpi) in crate::ui::fit::SCREENS {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let mut books =
            Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
        assert!(books.home_view.continue_id.is_some(), "{w}x{h}");
        assert!(books.books.is_empty(), "{w}x{h}: Recent books hidden");
        assert!(books.home_view.divider_y.is_none(), "{w}x{h}");
        assert_eq!(books.home_covers(&t).len(), 1, "{w}x{h}: only Continue cover prefetched");
        assert!(books.home_view.stats_card.is_empty(), "{w}x{h}: Reading stats hidden");
        let lib = books.home_view.library_card;
        assert!((lib.center().x - w / 2).abs() <= 1, "{w}x{h}: Library card centered");
        assert!(!HomeCard::at(&t, lib).narrow, "{w}x{h}: centered Library card has room for full subtitle");
        assert_eq!(books.home_view.notice_rect.x, t.margin, "{w}x{h}: notice full width");
        assert_eq!(books.home_view.notice_rect.right(), w - t.margin, "{w}x{h}");
        let cont = books.home_view.continue_rect;
        let cover = books.home_view.continue_cover;
        assert!(cont.y >= t.top_bar && cont.bottom() < books.home_view.notice_rect.y, "{w}x{h}");
        assert!((cont.center().x - w / 2).abs() <= 1, "{w}x{h}: solo Continue centered horizontally");
        if h > w {
            assert!(books.home_view.continue_stacked, "{w}x{h}: portrait solo stacks vertically");
            assert!((cover.center().x - w / 2).abs() <= 1, "{w}x{h}: stacked cover centered");
            assert!(cover.y > cont.y && cover.bottom() < cont.bottom(), "{w}x{h}: room above and below cover");
        } else {
            assert!(!books.home_view.continue_stacked, "{w}x{h}: landscape solo stays side-by-side");
            assert_eq!(cover, continue_cover_rect(cont), "{w}x{h}");
        }
        let expected_fit = if covers::needs_hero(cover.w as u32, cover.h as u32) { Fit::Hero } else { Fit::Cover };
        assert_eq!(books.home_covers(&t)[0].fit, expected_fit, "{w}x{h}");
        // Tapping where the stats card would be does nothing.
        let old_stats = Point::new(w - t.margin - lib.w / 4, lib.center().y);
        with_cx(&t, screen, |cx| {
            books.on_gesture(Gesture::Down(old_stats), cx);
            assert!(matches!(books.on_gesture(Gesture::Tap(old_stats), cx), Action::None), "{w}x{h}");
        });
        let mut canvas = crate::gfx::Canvas::new(w as u32, h as u32);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    }

    // With nothing in progress and Recent books off, Start reading stays hidden
    // and Home asks to open a book from Library.
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    let unopened = index.books.iter().map(|b| library::home::Entry::new(b, &BookState::default()));
    books.home = Summary::select(unopened);
    books.refresh(&t);
    assert!(books.home_view.continue_id.is_none() && books.books.is_empty());
    assert_eq!(books.home_message(), Some(HomeMessage::OpenLibrary));

    // Turning the switches back on in Settings refreshes Home and reloads stats.
    let today = crate::stats::Day::today().unwrap();
    let written = crate::stats::store::StatsSummary {
        version: 1,
        date: today.to_string(),
        today_secs: 15 * 60,
        today_pages: Some(15),
        week_start: today.monday().to_string(),
        week_secs: 15 * 60,
        week_pages: Some(15),
    };
    std::fs::create_dir_all(crate::stats::store::dir(&root))?;
    crate::store::atomic(&crate::stats::store::dir(&root).join("summary.json"), &written)?;
    assert!(books.home_view.stats_subtitle.is_empty(), "stats file not read while hidden");
    store.update_settings(|s| (s.home_recent_books, s.home_reading_stats) = (true, true))?;
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert!(!books.home_view.stats_card.is_empty());
    assert_eq!(books.home_view.stats_subtitle, "15 min today");
    assert!(!books.books.is_empty(), "Start reading returns when Recent books is turned back on");

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_hero_cover_falls_back_then_upgrades_when_ready() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-hero-upgrade")?;
    store.update_settings(|s| (s.home_recent_books, s.home_reading_stats) = (false, false))?;
    let mut index = store.library();
    let book = &mut index.books[0];
    book.cover = Cover::Ready(book.id.clone());
    let key = book.id.clone();
    store.save_library(&index)?;
    store.save_book(
        &key,
        &BookState {
            position: crate::document::Position("p1".into()),
            progress: 2500,
            last_opened: 10,
            ..Default::default()
        },
    )?;
    store.rebuild_home_summary(&index)?;
    image::GrayImage::from_pixel(covers::WIDTH, covers::HEIGHT, image::Luma([102]))
        .save(crate::library::covers::in_shard(store.cover_path(&key)))?;

    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    let cover = books.home_view.continue_cover;
    assert!(covers::needs_hero(cover.w as u32, cover.h as u32));

    // First draw: hero PNG absent -> falls back to the 288x432 thumbnail and requests the hero once.
    let (_, mut text, mut icons) = renderers(1, 1);
    let mut canvas = crate::gfx::Canvas::new(screen.w as u32, screen.h as u32);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    let (cw, ch) = (cover.w as u32, cover.h as u32);
    let cache_key = (key.clone(), cover.w, cover.h, Fit::Hero);
    assert_eq!(books.thumbnails.images[&cache_key].cover.sample_pixel(cw / 2, ch / 2), 102);
    // Second draw before hero finishes does not duplicate the request.
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    assert!(books.thumbnails.take_hero_request().is_none());

    // Once the worker writes the hero PNG and notifies, the fallback entry is evicted and replaced.
    std::fs::create_dir_all(store.hero_cover_dir())?;
    image::GrayImage::from_pixel(cw, ch, image::Luma([221])).save(store.hero_cover_path(&key, cw, ch))?;
    books.thumbnails.hero_ready(&[(key.clone(), cw, ch)]);
    books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    assert_eq!(books.thumbnails.images[&cache_key].cover.sample_pixel(cw / 2, ch / 2), 221);
    assert!(books.thumbnails.take_hero_request().is_none());

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn noop_gestures_and_settled_home_status_do_not_redraw_but_presses_do() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("noop-redraws")?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books = browsing_books(&t, screen, Rc::new(Worker::stub()), store.clone());
    books.home_active = true;
    books.home.complete = true;
    books.refresh(&t);
    let run = |books: &mut Books, g: Gesture| {
        let mut redraw = false;
        with_cx(&t, screen, |cx| {
            books.on_gesture(g, cx);
            redraw = *cx.needs_redraw;
        });
        redraw
    };
    // No-op touch on empty corner changes nothing visually.
    let empty = Point::new(1, 1);
    assert!(!run(&mut books, Gesture::Down(empty)));
    assert!(!run(&mut books, Gesture::Move(empty)));
    assert!(!run(&mut books, Gesture::Cancel(empty)));
    // Pressing and cancelling the Library card keeps immediate feedback.
    let card = books.home_view.library_card.center();
    assert!(run(&mut books, Gesture::Down(card)), "press on library card redraws");
    assert!(run(&mut books, Gesture::Cancel(card)), "cancel on library card redraws");
    assert!(!run(&mut books, Gesture::Cancel(card)), "second cancel is a no-op");
    // Pressing and cancelling a grid cover in Library keeps immediate feedback.
    with_cx(&t, screen, |cx| books.open_library(cx));
    let cell = books.grid.cells()[0].1.center();
    assert!(run(&mut books, Gesture::Down(cell)), "press on grid item redraws");
    assert!(run(&mut books, Gesture::Cancel(cell)), "cancel on grid item redraws");
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn changing_library_folders_shows_scanning_on_home_library_card_until_new_scan_finishes() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-folder-change")?;
    let index = store.library();
    store.rebuild_home_summary(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    let old_roots = books.roots.clone();
    assert!(!books.browsing_ready);
    assert!(books.home.library_books > 0);
    assert_ne!(books.library_card_subtitle(), "Scanning…");
    assert_ne!(books.library_card_fallback(), "Scanning…");

    // 1. Replacing the library folder before Library was opened clears stale
    // counts and shows "Scanning…" until the new folder's pass finishes.
    let other = root.join("other");
    std::fs::create_dir_all(&other)?;
    store.save_library_folders(vec![other.clone()])?;
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_eq!((books.home.library_folders, books.home.library_books), (0, 0));
    assert_eq!(books.library_card_subtitle(), "Scanning…");
    assert_eq!(books.library_card_fallback(), "Scanning…");

    // Reopening before the new scan finishes does not show stale counts from home.json.
    let reopened = Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    assert!(reopened.library_counts_scanning);
    assert_eq!((reopened.home.library_folders, reopened.home.library_books), (0, 0));
    assert_eq!(reopened.library_card_subtitle(), "Scanning…");
    assert_eq!(reopened.library_card_fallback(), "Scanning…");
    drop(reopened);

    // An earlier pass finishing for the old roots does not clear "Scanning…".
    books.library.post_scanned(old_roots.clone());
    books.library.post_status(crate::library::worker::Status { scanning: false, working: false, ..Default::default() });
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_eq!(books.library_card_subtitle(), "Scanning…");
    assert_eq!(books.library_card_fallback(), "Scanning…");

    // Once the new folder's pass finishes, Home shows its result.
    books.library.post_scanned(vec![other.clone()]);
    books.library.post_status(crate::library::worker::Status { scanning: false, working: false, ..Default::default() });
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_eq!(books.library_card_subtitle(), "Empty");
    assert_eq!(books.library_card_fallback(), "Empty");

    // 2. With browsing_ready and existing counts > 0, adding a second folder
    // still shows "Scanning…" on both subtitle and fallback until the pass finishes.
    books.index = Arc::new(index);
    books.roots = old_roots.clone();
    books.scanned = Some(old_roots.clone());
    books.browsing_ready = true;
    books.rebuild_collections();
    books.home.set_library_counts(books.collections.top_level_counts(&books.roots));
    assert!(books.home.library_books > 0);
    let added = vec![old_roots[0].clone(), other];
    store.save_library_folders(added.clone())?;
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert!(books.home.library_books > 0, "existing folder's books remain in collections");
    assert_eq!(books.library_card_subtitle(), "Scanning…");
    assert_eq!(books.library_card_fallback(), "Scanning…");

    let mut updated = Summary::default();
    updated.set_library_counts((2, 2, 9));
    books.library.post_home(updated, 0);
    books.library.post_scanned(added);
    books.library.post_status(crate::library::worker::Status { scanning: false, working: false, ..Default::default() });
    with_cx(&t, screen, |cx| books.on_background(cx));
    assert_eq!(books.library_card_subtitle(), "2 folders · 9 books");
    assert_eq!(books.library_card_fallback(), "9 books");

    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_notice_for_an_update_from_a_file_reads_differently() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-notice-file")?;
    let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    let file = crate::screens::update::sample_file(&[], &[], &[]);
    let offer = file.found.update.as_ref().unwrap().offer.clone();
    let mut notice_pixels = |file: Option<Arc<crate::update::FileOffer>>| {
        books.notice = Some((offer.clone(), file));
        let (mut canvas, mut text, mut icons) = renderers(1272, 1696);
        books.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
        let r = books.home_view.notice_rect;
        let gray = canvas.gray_data();
        (r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| gray[y as usize * 1272 + x as usize]))
            .collect::<Vec<_>>()
    };
    let online = notice_pixels(None);
    assert!(online.iter().any(|&p| p < PAPER), "the notice draws");
    assert_ne!(notice_pixels(Some(file)), online, "from a file it says so");
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_book_opens_from_its_summary_without_library_json() -> anyhow::Result<()> {
    let (store, root) = collection_fixture("home-summary-open")?;
    let mut index = store.library();
    let id = index.books[0].id.clone();
    let b = &mut index.books[0];
    (b.metadata.language, b.metadata.series, b.metadata.series_index) = ("ru".into(), "Mistborn".into(), "1".into());
    b.fingerprint = "f".repeat(64);
    let book = b.clone();
    store.save_library(&index)?;
    let state = BookState { position: crate::document::Position("exact".into()), last_opened: 9, ..Default::default() };
    store.save_book(&id, &state)?;
    store.rebuild_home_summary(&index)?;
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let open = |store: &Store| {
        let (worker, commands) = Worker::recording_stub();
        let mut books = Books::with_library(&t, screen, Rc::new(worker), store.clone(), Some(LibraryWorker::stub()));
        assert!(books.is_home() && !books.browsing_ready);
        with_cx(&t, screen, |cx| books.open(id.clone(), cx));
        assert!(books.reader.is_some());
        let language = commands.try_iter().find_map(|c| match c {
            Command::Open { language, .. } => Some(language),
            _ => None,
        });
        (books, language)
    };
    // The summary keeps the language and fingerprint and strips the rest.
    let entry = &store.home_summary().unwrap().books[0].book;
    assert_eq!((entry.metadata.language.as_str(), entry.fingerprint.as_str()), ("ru", book.fingerprint.as_str()));
    assert!(entry.metadata.series.is_empty());
    // Opening a Home book doesn't read library.json: it would say "de".
    let mut other = index.clone();
    other.books[0].metadata.language = "de".into();
    store.save_library(&other)?;
    let (books, language) = open(&store);
    assert_eq!(language.as_deref(), Some("ru"));
    drop(books);
    // Version 7 wrote neither field. It is ignored, which makes the startup
    // rebuild run (`home_summary().is_none()`), and the rebuild brings both back.
    let mut old = store.home_summary().unwrap();
    old.version = 7;
    for entry in &mut old.books {
        entry.book.metadata.language.clear();
        entry.book.fingerprint.clear();
    }
    crate::store::atomic(&root.join("home.json"), &old)?;
    assert!(store.home_summary().is_none());
    store.rebuild_home_summary(&index)?;
    let entry = &store.home_summary().unwrap().books[0].book;
    assert_eq!((entry.metadata.language.as_str(), entry.fingerprint.as_str()), ("ru", book.fingerprint.as_str()));
    // Details on Home before any snapshot reads the full record.
    store.save_library(&index)?;
    let mut books =
        Books::with_library(&t, screen, Rc::new(Worker::stub()), store.clone(), Some(LibraryWorker::stub()));
    with_cx(&t, screen, |cx| books.book_menu_chosen(id.clone(), BookAction::Details, cx));
    assert!(!books.browsing_ready);
    assert!(books.details().unwrap().content.contains("Mistborn"));
    drop(books);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
