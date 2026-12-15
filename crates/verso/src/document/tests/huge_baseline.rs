//! Manual baseline for huge books (GitHub #40), ignored by default. Opens the
//! book in `VERSO_HUGE` in a fresh cache (`VERSO_HUGE_CACHE`, default
//! `/tmp/verso-huge-cache`; `VERSO_HUGE_KEEP=1` reopens from the cache left
//! there), then prints open, `toc()`, `page_map()` and render
//! times, the `.cr3` size and RSS, and again after six font-size changes:
//! `scripts/gen-huge-fb2.py /tmp/huge.fb2`, then
//! `VERSO_HUGE=/tmp/huge.fb2 cargo test --release -p verso huge_baseline -- --ignored --nocapture`.

use super::*;
use std::time::Instant;

fn rss_mb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find(|l| l.starts_with("VmRSS"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
        / 1024
}

fn cache_report(dir: &std::path::Path) -> String {
    let mut out = String::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "cr3") {
            out += &format!(
                "{} {:.1} MiB; ",
                p.file_name().unwrap().to_string_lossy(),
                e.metadata().unwrap().len() as f64 / 1048576.0
            );
        }
    }
    out
}

#[test]
#[ignore]
fn huge_baseline() {
    struct L;
    impl log::Log for L {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, r: &log::Record) {
            eprintln!("LOG {} {}", r.level(), r.args());
        }
        fn flush(&self) {}
    }
    let _ = log::set_logger(&L).map(|()| log::set_max_level(log::LevelFilter::Debug));
    let Ok(book) = std::env::var("VERSO_HUGE") else { return };
    let cache = std::path::PathBuf::from(std::env::var("VERSO_HUGE_CACHE").unwrap_or("/tmp/verso-huge-cache".into()));
    if std::env::var_os("VERSO_HUGE_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&cache);
    }
    let paths = Paths { cache: Some(cache.clone()), ..Paths::for_device() };
    let engine = CreEngine::new(paths, 300).expect("engine");
    let layout = Layout {
        width: 1072,
        height: 1448,
        margins: [60; 4],
        font_size: 40,
        shaping: TextShaping::Light,
        rtl: false,
        hanging_punctuation: true,
    };
    let t = Typography::default();
    let pl = PageLayout::default();
    let t0 = Instant::now();
    let mut doc = engine.open(std::path::Path::new(&book), &layout, Some((&t, &pl))).expect("open");
    let pages0 = doc.page_count();
    println!(
        "OPEN total {:?} load_ms={} layout_ms={} pages={} rss={}MB",
        t0.elapsed(),
        doc.stats.load_ms,
        doc.stats.layout_ms,
        pages0,
        rss_mb()
    );
    let step = |doc: &mut CreDocument, label: &str| {
        let a = Instant::now();
        let toc = doc.toc().unwrap();
        let toc_t = a.elapsed();
        let a = Instant::now();
        let pm = doc.page_map();
        let pm_t = a.elapsed();
        let a = Instant::now();
        doc.go_to_page(0);
        let mut buf = vec![255u8; 1072 * 1448];
        doc.draw(&mut buf, 1072, false).unwrap();
        let first = a.elapsed();
        let a = Instant::now();
        let n = doc.page_count();
        doc.go_to_page(n / 2);
        doc.draw(&mut buf, 1072, false).unwrap();
        let mid = a.elapsed();
        let a = Instant::now();
        doc.go_to_page(n / 2 + 1);
        doc.draw(&mut buf, 1072, false).unwrap();
        let next = a.elapsed();
        println!(
            "STEP {label}: pages={} toc={:?} ({} entries) page_map={:?} ({} entries) first_render={:?} mid_render={:?} next_render={:?} rss={}MB cache=[{}]",
            doc.page_count(),
            toc_t,
            toc.len(),
            pm_t,
            pm.entries.len(),
            first,
            mid,
            next,
            rss_mb(),
            cache_report(&cache)
        );
    };
    step(&mut doc, "open");
    for (i, size) in [11.0f32, 9.0, 12.0, 10.5, 9.5, 10.0].into_iter().enumerate() {
        let a = Instant::now();
        doc.set_typography(&Typography { size_pt: size, ..Typography::default() }, 300, &pl).unwrap();
        let relayout = a.elapsed();
        println!("RELAYOUT {} size={size}: {:?}", i + 1, relayout);
        step(&mut doc, &format!("relayout{} size={size}", i + 1));
    }
}
