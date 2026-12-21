//! Drawing checks for the book test: color pages, small caps and translucent
//! backgrounds, image viewer replies and image scaling.

use super::*;

/// Small caps appear under every shaping mode, also while another book is
/// open under another one (fonts cache whether they synthesize them), and a translucent white
/// background over white stays pure white rather than 254.
pub(super) fn small_caps_and_blend_checks(engine: &CreEngine, layout: &Layout) {
    let path = std::env::temp_dir().join(format!("verso-small-caps-{}.epub", std::process::id()));
    let body = r#"<p>hello world</p><p style="font-variant: small-caps; background-color: rgba(255, 255, 255, 0.6); padding: 1em 0">hello world</p>"#;
    write_sections_epub(&path, &[body.to_string()]);
    // A book open under Full (an Arabic one, say) holds fonts that use the
    // font's own small caps while another opens under Light.
    let full = engine.open(&path, &Layout { shaping: TextShaping::Full, ..layout.clone() }, None).unwrap();
    let mut doc = engine.open(&path, &Layout { shaping: TextShaping::Light, ..layout.clone() }, None).unwrap();
    for shaping in [TextShaping::Light, TextShaping::Full, TextShaping::Light, TextShaping::FreeType] {
        doc.set_shaping(shaping);
        let (hits, _) = search_all(&mut doc, "hello", std::time::Duration::from_secs(1));
        assert_eq!(hits.len(), 2);
        let width = |doc: &mut CreDocument, hit: &SearchHit| {
            doc.select(hit.page, &SelectionQuery::Range(hit.range.clone())).unwrap().unwrap().rects[0].w
        };
        let (plain, small_caps) = (width(&mut doc, &hits[0]), width(&mut doc, &hits[1]));
        assert!(small_caps * 10 > plain * 11, "{shaping:?}: small caps {small_caps} vs plain {plain}");
        let mut buf = vec![255u8; layout.width as usize * layout.height as usize];
        doc.draw(&mut buf, layout.width as usize, false).unwrap();
        let near_white = buf.iter().filter(|&&v| (250..255).contains(&v)).count();
        assert!(near_white < 1000, "{shaping:?}: {near_white} near-white pixels behind the paragraph");
    }
    drop((doc, full));
    let _ = std::fs::remove_file(&path);
}

/// Characters no reading font has: a dingbat draws from the symbol fallback
/// and Word's Symbol bullet (U+F0B7) as "•", unlike an unknown private code.
pub(super) fn missing_glyph_checks(engine: &CreEngine, layout: &Layout) {
    let path = std::env::temp_dir().join(format!("verso-missing-glyphs-{}.epub", std::process::id()));
    let pages = ["", "", "✦", ""];
    write_sections_epub(&path, &pages.map(|c| format!("<p>{c}</p>")));
    let mut doc = engine.open(&path, layout, None).unwrap();
    let mut drawn = Vec::new();
    for page in 0..pages.len() {
        doc.go_to_page(page);
        let mut buf = vec![255u8; layout.width as usize * layout.height as usize];
        doc.draw(&mut buf, layout.width as usize, false).unwrap();
        drawn.push(buf);
    }
    for page in [0, 2] {
        assert!(drawn[page].iter().any(|&v| v < 128), "{:?} drew nothing", pages[page]);
    }
    assert_ne!(drawn[0], drawn[1], "the Symbol bullet drew as an unknown code");
    assert_ne!(drawn[2], drawn[3], "the dingbat drew as an unknown code");
    drop(doc);
    let _ = std::fs::remove_file(&path);
}

/// Renders an EPUB with colored headings, links and an embedded RGB image
/// via `draw_rgba` and verifies full color reaches the output buffer.
pub(super) fn color_draw_checks(engine: &CreEngine, layout: &Layout) {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("verso-color-cre-{}.epub", std::process::id()));
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(120, 80, image::Rgb([20, 180, 40]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    out.start_file(
        "mimetype",
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .unwrap();
    out.write_all(b"application/epub+zip").unwrap();
    out.start_file("META-INF/container.xml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    )
    .unwrap();
    out.start_file("content.opf", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Color Fixture</dc:title></metadata><manifest><item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/><item id="txt" href="txt.xhtml" media-type="application/xhtml+xml"/><item id="pic" href="pic.xhtml" media-type="application/xhtml+xml"/><item id="img" href="green.png" media-type="image/png"/></manifest><spine><itemref idref="ch1"/><itemref idref="txt"/><itemref idref="pic"/></spine></package>"#,
    )
    .unwrap();
    out.start_file("green.png", opts).unwrap();
    out.write_all(png.get_ref()).unwrap();
    for (name, body) in [("txt.xhtml", "<p>Only text.</p>"), ("pic.xhtml", r#"<div><img src="green.png"/></div>"#)] {
        out.start_file(name, opts).unwrap();
        write!(out, r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#).unwrap();
    }
    out.start_file("ch1.xhtml", opts).unwrap();
    out.write_all(
        br##"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Color</title><style>h1 { color: #d02020; } a { color: #1840d8; }</style></head><body><h1>Red Heading</h1><p>A paragraph with a <a href="#%C3%A9nd">blue link</a>.</p><p><img src="green.png" alt="green"/></p><p id="&#233;nd">End.</p></body></html>"##,
    )
    .unwrap();
    out.finish().unwrap();

    let mut doc = engine.open(&path, layout, None).unwrap();
    // Dirty sentinel bytes prove draw_rgba and draw clear the full buffer
    // so recycled buffers never need an extra memset.
    let mut rgba = vec![0xAAu8; layout.width as usize * layout.height as usize * 4];
    doc.draw_rgba(&mut rgba, layout.width as usize * 4, false).unwrap();
    let pixels = rgba.as_chunks::<4>().0;
    assert!(pixels.iter().all(|p| p[3] == 255), "all pixels must be opaque");
    assert_eq!(pixels[0], [255, 255, 255, 255], "top-left margin cleared to white");
    let info = doc.page_info().unwrap();
    assert!(info.has_images, "page_info detects embedded image");
    assert!(!info.links.is_empty(), "page_info detects an internal link, its %-encoded target decoded");
    let reds = pixels.iter().filter(|p| p[0] > 160 && p[1] < 80 && p[2] < 80).count();
    let blues = pixels.iter().filter(|p| p[2] > 160 && p[0] < 80 && p[1] < 100).count();
    let greens = pixels.iter().filter(|p| p[1] > 150 && p[0] < 60 && p[2] < 80).count();
    assert!(reds > 20, "expected red heading pixels, got {reds}");
    assert!(blues > 20, "expected blue link pixels, got {blues}");
    assert!(greens > 2000, "expected green image pixels, got {greens}");

    // Dark-mode draw pre-flips colored text luma while keeping images readable after panel flip.
    let mut dark_rgba = vec![0xAAu8; layout.width as usize * layout.height as usize * 4];
    doc.draw_rgba(&mut dark_rgba, layout.width as usize * 4, true).unwrap();
    let flipped: Vec<[u8; 4]> =
        dark_rgba.as_chunks::<4>().0.iter().map(|p| [255 - p[0], 255 - p[1], 255 - p[2], p[3]]).collect();
    assert!(flipped.iter().all(|p| p[3] == 255), "all dark pixels stay opaque");
    assert_eq!(flipped[0], [0, 0, 0, 255], "top-left margin flips to dark paper");
    let dark_reds = flipped.iter().filter(|p| p[0] > 160 && p[1] < 130 && p[2] < 130).count();
    let dark_blues = flipped.iter().filter(|p| p[2] > 160 && p[0] < 130 && p[1] < 150).count();
    let dark_greens = flipped.iter().filter(|p| p[1] > 150 && p[0] < 60 && p[2] < 80).count();
    assert!(dark_reds > 20, "expected readable red heading pixels in dark mode, got {dark_reds}");
    assert!(dark_blues > 20, "expected readable blue link pixels in dark mode, got {dark_blues}");
    assert!(dark_greens > 2000, "expected intact green image pixels in dark mode, got {dark_greens}");

    // Compare against the 8-bit gray path: same page still draws cleanly.
    let mut gray = vec![0xAAu8; layout.width as usize * layout.height as usize];
    doc.draw(&mut gray, layout.width as usize, false).unwrap();
    assert_eq!(gray[0], 255, "top-left margin cleared to white on Gray8");
    assert!(gray.iter().filter(|&&v| v < 200).count() > 2000);
    // A picture-only page counts, though its page range is empty; the text
    // page before it doesn't, though its range ends at that picture.
    for (page, images) in [(1, false), (2, true)] {
        doc.go_to_page(page);
        let info = doc.page_info().unwrap();
        assert_eq!(info.has_images, images, "page {page}");
        assert_eq!(info.images.len(), images as usize, "page {page}");
    }
    drop(doc);
    let _ = std::fs::remove_file(&path);
}

/// Viewer images: rectangles where an <img> and an inline <svg> are
/// drawn, decoding onto white paper (transparency included) as gray or
/// RGB, SVGs rendered at about twice the screen's pixels, an oversized
/// raster averaged down under `MAX_IMAGE_PIXELS`, and no reply to a press
/// from another layout.
pub(super) fn viewer_image_checks(engine: &CreEngine, layout: &Layout) {
    use crate::gfx::ColorMode;
    use std::io::Write;
    use thread::{ImageRequest, Reply, image_reply};
    let path = std::env::temp_dir().join(format!("verso-viewer-images-{}.epub", std::process::id()));
    let png = |image: image::DynamicImage| {
        let mut out = std::io::Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    // Transparent, with a black square in the middle.
    let mark = png(image::RgbaImage::from_fn(200, 100, |x, y| {
        image::Rgba(if (75..125).contains(&x) && (25..75).contains(&y) { [0, 0, 0, 255] } else { [0; 4] })
    })
    .into());
    let big = png(image::GrayImage::from_fn(3000, 2000, |x, _| image::Luma([if x < 1500 { 0 } else { 255 }])).into());
    let chapters = [
        ("mark.xhtml", r#"<p>Before</p><div><img src="mark.png" alt=""/></div><p>After</p>"#),
        (
            "svg.xhtml",
            r##"<p>A drawing:</p><svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50"><rect x="25" y="10" width="50" height="30" fill="#000000"/></svg>"##,
        ),
        ("big.xhtml", r#"<div><img src="big.png" alt=""/></div>"#),
    ];
    let mut out = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    out.start_file("mimetype", opts.compression_method(zip::CompressionMethod::Stored)).unwrap();
    out.write_all(b"application/epub+zip").unwrap();
    out.start_file("META-INF/container.xml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    )
    .unwrap();
    out.start_file("content.opf", opts).unwrap();
    let items: String = chapters
        .iter()
        .map(|(name, _)| format!(r#"<item id="{name}" href="{name}" media-type="application/xhtml+xml"/>"#))
        .collect();
    let spine: String = chapters.iter().map(|(name, _)| format!(r#"<itemref idref="{name}"/>"#)).collect();
    write!(
        out,
        r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Viewer</dc:title></metadata><manifest>{items}<item id="mark" href="mark.png" media-type="image/png"/><item id="big" href="big.png" media-type="image/png"/></manifest><spine>{spine}</spine></package>"#
    )
    .unwrap();
    for (name, bytes) in [("mark.png", &mark), ("big.png", &big)] {
        out.start_file(name, opts).unwrap();
        out.write_all(bytes).unwrap();
    }
    for (name, body) in chapters {
        out.start_file(name, opts).unwrap();
        write!(out, r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#).unwrap();
    }
    out.finish().unwrap();

    let mut doc = engine.open(&path, layout, None).unwrap();
    let (w, h) = (layout.width as usize, layout.height as usize);
    let gray = |image: &ViewerImage, x: u32, y: u32| match &image.pixels {
        ViewerPixels::Gray8(p) => p[(y * image.width + x) as usize],
        ViewerPixels::Rgb8(_) => panic!("expected gray"),
    };
    // The <img> (page 0) and the inline <svg> (page 1): each listed where
    // it's drawn, its black middle inside, white paper at its corners.
    for page in [0, 1] {
        doc.go_to_page(page);
        let info = doc.page_info().unwrap();
        assert_eq!(info.images.len(), 1, "page {page}: {:?}", info.images);
        assert_eq!(info.images, doc.page_images(page));
        let r = info.images[0];
        assert!((r.w - 2 * r.h).abs() <= 3, "page {page}: a 2:1 image drawn as {r:?}");
        let mut drawn = vec![255u8; w * h];
        doc.draw(&mut drawn, w, false).unwrap();
        let at = |x: i32, y: i32| drawn[y as usize * w + x as usize];
        assert!(at(r.x + r.w / 2, r.y + r.h / 2) < 64, "page {page}: middle of {r:?} is dark");
        assert!(at(r.x + 2, r.y + 2) > 240 && at(r.right() - 3, r.bottom() - 3) > 240, "page {page}");
    }
    let mark = doc.image(0, 0, ColorMode::Gray8).unwrap();
    assert_eq!((mark.width, mark.height), (200, 100), "rasters keep their size");
    assert_eq!((gray(&mark, 0, 0), gray(&mark, 199, 99), gray(&mark, 100, 50)), (255, 255, 0));
    let color = doc.image(0, 0, ColorMode::Color32).unwrap();
    let ViewerPixels::Rgb8(rgb) = &color.pixels else { panic!("expected RGB") };
    assert_eq!(rgb.len(), 200 * 100 * 3);
    assert_eq!((&rgb[..3], &rgb[(50 * 200 + 100) * 3..][..3]), (&[255, 255, 255][..], &[0, 0, 0][..]));
    assert!(doc.image(0, 1, ColorMode::Gray8).is_err(), "no second image on the page");

    let svg = doc.image(1, 0, ColorMode::Gray8).unwrap();
    let pixels = u64::from(svg.width) * u64::from(svg.height);
    let screen = 2 * w as u64 * h as u64;
    assert!(pixels <= screen && pixels > screen * 9 / 10, "SVG renders sharp: {}x{}", svg.width, svg.height);
    assert!(svg.width.abs_diff(2 * svg.height) <= 2);
    let (cx, cy) = (svg.width / 2, svg.height / 2);
    assert_eq!((gray(&svg, 0, 0), gray(&svg, svg.width - 1, svg.height - 1), gray(&svg, cx, cy)), (255, 255, 0));

    let big = doc.image(2, 0, ColorMode::Gray8).unwrap();
    let pixels = u64::from(big.width) * u64::from(big.height);
    assert!(pixels <= u64::from(MAX_IMAGE_PIXELS) && pixels > 3_900_000, "{}x{}", big.width, big.height);
    assert!((big.width * 2).abs_diff(big.height * 3) <= 3, "keeps 3:2: {}x{}", big.width, big.height);
    assert_eq!((gray(&big, big.width / 4, big.height / 2), gray(&big, big.width * 3 / 4, big.height / 2)), (0, 255));

    let request = ImageRequest { generation: 1, page: 0, image: 0, id: 7 };
    assert!(image_reply(Some(&mut doc), 2, request, ColorMode::Gray8).is_none(), "stale press: no reply");
    let reply = image_reply(Some(&mut doc), 1, request, ColorMode::Gray8);
    assert!(matches!(reply, Some(Reply::Image { request: r, result: Ok(ref i) }) if r == request && i.width == 200));
    drop(doc);
    let _ = std::fs::remove_file(&path);
}

/// Raster images scale only by `PROP_RENDER_DPI` (not legacy `PROP_IMG_SCALING_*`
/// zoom-in multipliers) and use smooth interpolation on both RGBA and Gray8 paths.
pub(super) fn image_scaling_checks(engine: &CreEngine, layout: &Layout) {
    use std::collections::BTreeSet;
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("verso-img-scale-{}.epub", std::process::id()));
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_fn(16, 16, |x, _| if x < 8 { image::Rgb([10, 220, 10]) } else { image::Rgb([10, 10, 180]) })
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    out.start_file("mimetype", opts.compression_method(zip::CompressionMethod::Stored)).unwrap();
    out.write_all(b"application/epub+zip").unwrap();
    out.start_file("META-INF/container.xml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    )
    .unwrap();
    out.start_file("content.opf", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Scale Fixture</dc:title></metadata><manifest><item id="block" href="block.xhtml" media-type="application/xhtml+xml"/><item id="inline" href="inline.xhtml" media-type="application/xhtml+xml"/><item id="img" href="split.png" media-type="image/png"/></manifest><spine><itemref idref="block"/><itemref idref="inline"/></spine></package>"#,
    )
    .unwrap();
    out.start_file("split.png", opts).unwrap();
    out.write_all(png.get_ref()).unwrap();
    out.start_file("block.xhtml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Block</title></head><body><div><img src="split.png" alt=""/></div></body></html>"#,
    )
    .unwrap();
    out.start_file("inline.xhtml", opts).unwrap();
    out.write_all(
        br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>Inline</title></head><body><p>Before <img src="split.png" alt=""/> after.</p></body></html>"#,
    )
    .unwrap();
    out.finish().unwrap();

    let big_font = Layout { font_size: 52, ..layout.clone() };
    let mut doc = engine.open(&path, &big_font, None).unwrap();
    assert!(doc.page_count() >= 2);
    let (w, h) = (big_font.width as usize, big_font.height as usize);
    let mut rgba = vec![0u8; w * h * 4];
    let mut block_colors = BTreeSet::new();
    for (page, label) in [(0, "block"), (1, "inline")] {
        doc.go_to_page(page);
        doc.draw_rgba(&mut rgba, w * 4, false).unwrap();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0, 0);
        for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
            if p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) > 20 {
                let (x, y) = (i % w, i / w);
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                if page == 0 {
                    block_colors.insert([p[0], p[1], p[2]]);
                }
            }
        }
        let (iw, ih) = (max_x + 1 - min_x, max_y + 1 - min_y);
        assert!((46..=54).contains(&iw) && (46..=54).contains(&ih), "{label} scaled size {iw}x{ih}");
    }
    assert!(block_colors.len() >= 3, "expected smooth RGBA interpolation, got {block_colors:?}");

    doc.go_to_page(0);
    let mut gray = vec![255u8; w * h];
    doc.draw(&mut gray, w, false).unwrap();
    let shades: BTreeSet<u8> = gray.into_iter().filter(|&v| v < 250).collect();
    assert!(shades.len() >= 3, "expected smooth Gray8 interpolation, got {shades:?}");

    drop(doc);
    let _ = std::fs::remove_file(&path);
}
