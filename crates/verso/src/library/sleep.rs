//! Sleep pictures: the user's PNG and JPEG files in `verso/sleep/` (top
//! level only, dotfiles ignored), prepared once by the library worker into
//! `cache/sleep/<key>.png` at the panel's portrait size, colour mode and fit,
//! with a thumbnail beside it (`<key>-thumb-360x480.png`), so going to
//! sleep loads one small PNG and never decodes a photo, and the picture
//! picker draws a small file instead of the photo.
//!
//! The key hashes the file's name, size and mtime with the size, fit and
//! colour mode it was made for: a change to any of them never matches an old
//! entry, and entries no picture needs are pruned at the end of a pass.
//!
//! See-through pixels stay see-through: a [`Picture`] keeps its colours
//! already on black (premultiplied, so a hidden colour never bleeds into
//! edges when resizing) and an alpha mask, cached as a gray+alpha or RGBA
//! PNG. Fit's bars are see-through too. What shows through (the screen as
//! it was, white or black) is chosen at sleep, so changing it prepares
//! nothing again.
//! Pictures are decoded one at a time and resized before any colour or alpha
//! conversion, so the peak stays near one decoded picture, and how big a
//! picture may be depends on the device's memory. A picture that fails is
//! skipped, counted and logged once a session. Nothing happens while
//! Show is Book cover, and the cache is kept then.
//!
//! Readiness is the full PNG alone: its thumbnail may not exist yet (the
//! picker then draws an outline cell), and sleep never waits on it.
//!
//! At sleep, [`Chooser`] picks the next ready picture (a shuffled deck, the
//! name after the one in `cache/sleep/last`, or the one the user selected)
//! and [`load`] reads it back.

use super::Stamp;
use super::covers::{self, CoverImage};
use super::sort::Natural;
use crate::geom::Rect;
use crate::gfx::{ColorMode, luma};
use crate::store::{SleepFit, SleepOrder, SleepShow, Store};
use anyhow::{Context, Result, ensure};
use image::metadata::Orientation;
use image::{
    DynamicImage, GenericImageView, GrayAlphaImage, GrayImage, ImageDecoder, ImageReader, RgbImage, RgbaImage,
};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 2: see-through pixels are kept instead of put on black.
const VERSION: u8 = 2;
/// Photos are bigger than covers: up to this many pixels a side...
const MAX_SIDE: u32 = 8192;
/// The box a thumbnail fits inside, without upscaling: the widest picker
/// cell on the supported panels (a 3-column 1072 px panel), with spare.
/// The box is in the file name, so changing it renames every thumb.
const THUMB_WIDTH: u32 = 360;
const THUMB_HEIGHT: u32 = 480;

/// ...and this many in all, by the device's memory. On the PW6 a 24 MP JPEG
/// took Verso to 139 MB while decoding (167 MB if progressive), and 512 MB
/// Kindles can have under 150 MB available: they stop at 16 MP, or running
/// out of memory could end Verso at every launch. Others take phones' "24 MP"
/// photos, which are 5712x4284.
fn max_pixels(memory_kib: Option<u64>) -> u64 {
    // 512 MB Kindles report about 490,000 KiB, 1 GB ones about 980,000.
    if memory_kib.is_some_and(|kib| kib > 768 * 1024) { 25_000_000 } else { 16_000_000 }
}

fn device_max_pixels() -> u64 {
    static MAX: LazyLock<u64> = LazyLock::new(|| {
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let total = meminfo.lines().find_map(|l| l.strip_prefix("MemTotal:"));
        max_pixels(total.and_then(|t| t.split_whitespace().next()?.parse().ok()))
    });
    *MAX
}
/// How often a pass publishes the pictures ready so far: each publish clones
/// the whole list, so once per picture would be quadratic in a big folder.
const PUBLISH_EVERY: Duration = Duration::from_secs(1);

/// The last picture shown in order, in the cache folder.
pub const LAST: &str = "last";

/// A picture ready to show: its file name, its prepared PNG and its
/// thumbnail. The thumbnail path is deterministic; the file may not exist
/// yet (readiness is the full PNG alone), and the picker draws an outline
/// cell for a missing one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub name: String,
    pub path: PathBuf,
    pub thumb: PathBuf,
}

/// What a pass found: the ready pictures in natural name order, how many
/// files couldn't be used, and how many subfolders were passed over (their
/// pictures are never used, so Settings says so).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pictures {
    pub ready: Vec<Ready>,
    pub skipped: usize,
    pub subfolders: usize,
}

/// How a pass ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Show is Book cover, or the panel size is unknown: nothing was done.
    Off,
    /// Stopped before a picture, for other work; nothing was pruned.
    Interrupted,
    Done(Pictures),
}

/// A prepared sleep picture: its colours on black, and when any pixel is
/// see-through, how much of each pixel is the picture (255: all of it).
pub struct Picture {
    pub image: CoverImage,
    pub alpha: Option<GrayImage>,
}

impl Picture {
    pub fn dimensions(&self) -> (u32, u32) {
        self.image.dimensions()
    }

    pub fn rotate90(&self) -> Self {
        Self { image: self.image.rotate90(), alpha: self.alpha.as_ref().map(image::imageops::rotate90) }
    }

    pub fn rotate270(&self) -> Self {
        Self { image: self.image.rotate270(), alpha: self.alpha.as_ref().map(image::imageops::rotate270) }
    }

    /// The picture resized to `w × h`. With a mask, colour and alpha are
    /// resampled together interleaved: the colours are already on black,
    /// which is what keeps a hidden colour from bleeding into edges.
    pub fn resize(&self, w: u32, h: u32) -> Self {
        let Some(alpha) = &self.alpha else { return Self { image: covers::resize(&self.image, w, h), alpha: None } };
        let (sw, sh) = self.dimensions();
        let (image, alpha) = match &self.image {
            CoverImage::Gray(img) => {
                let raw: Vec<u8> = img.as_raw().iter().zip(alpha.as_raw()).flat_map(|(&g, &a)| [g, a]).collect();
                let small = covers::resample_gray_alpha(&raw, sw, sh, w, h);
                let gray = small.as_chunks::<2>().0.iter().map(|p| p[0]).collect();
                let a = small.as_chunks::<2>().0.iter().map(|p| p[1]).collect();
                (
                    CoverImage::Gray(GrayImage::from_raw(w, h, gray).expect("sized")),
                    GrayImage::from_raw(w, h, a).expect("sized"),
                )
            }
            CoverImage::Rgb(img) => {
                let raw: Vec<u8> = img
                    .as_raw()
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .zip(alpha.as_raw())
                    .flat_map(|(p, &a)| [p[0], p[1], p[2], a])
                    .collect();
                let small = covers::resample_rgba(&raw, sw, sh, w, h);
                let rgb = small.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                let a = small.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
                (
                    CoverImage::Rgb(RgbImage::from_raw(w, h, rgb).expect("sized")),
                    GrayImage::from_raw(w, h, a).expect("sized"),
                )
            }
        };
        Self::new(image, Some(alpha))
    }

    /// Draws the picture over what the canvas holds at `rect`.
    pub fn draw(&self, canvas: &mut crate::gfx::Canvas, rect: crate::geom::Rect) {
        let Some(alpha) = &self.alpha else { return self.image.blit(canvas, rect) };
        let (src, channels) = match &self.image {
            CoverImage::Gray(i) => (i.as_raw(), 1),
            CoverImage::Rgb(i) => (i.as_raw(), 3),
        };
        canvas.blend_picture(rect, src, channels, alpha.as_raw(), self.image.width() as usize);
    }

    /// The alpha mask only when some pixel is see-through.
    fn new(image: CoverImage, alpha: Option<GrayImage>) -> Self {
        Self { image, alpha: alpha.filter(|a| a.as_raw().iter().any(|&a| a < 255)) }
    }

    fn write_png(&self, path: &Path) -> Result<()> {
        use image::codecs::png::{CompressionType, FilterType, PngEncoder};
        let Some(alpha) = &self.alpha else { return covers::write_png(path, &self.image) };
        let (w, h) = self.dimensions();
        let a = alpha.as_raw();
        let image = match &self.image {
            CoverImage::Gray(i) => {
                let raw = i.as_raw().iter().zip(a).flat_map(|(&g, &a)| [g, a]).collect();
                DynamicImage::ImageLumaA8(GrayAlphaImage::from_raw(w, h, raw).expect("sized"))
            }
            CoverImage::Rgb(i) => {
                let raw =
                    i.as_raw().as_chunks::<3>().0.iter().zip(a).flat_map(|(p, &a)| [p[0], p[1], p[2], a]).collect();
                DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, raw).expect("sized"))
            }
        };
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_with_encoder(PngEncoder::new_with_quality(
            &mut bytes,
            CompressionType::Fast,
            FilterType::Adaptive,
        ))?;
        crate::store::atomic_bytes(path, bytes.get_ref())
    }
}

/// The size, fit and colour mode pictures are prepared for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub width: u32,
    pub height: u32,
    pub fit: SleepFit,
    pub color: ColorMode,
}

/// The cache key of a picture file prepared for `target`.
pub fn key(name: &str, stamp: &Stamp, target: Target) -> String {
    let color = match target.color {
        ColorMode::Gray8 => "gray",
        ColorMode::Color32 => "color",
    };
    let value = (VERSION, name, stamp, target.width, target.height, target.fit, color);
    let bytes = serde_json::to_vec(&value).expect("serializable sleep picture key");
    format!("{:x}", Sha256::digest(bytes))
}

/// The worker's side: remembers the pictures that failed and the pictures
/// whose thumbnail write failed, so each is tried and logged once a
/// session.
#[derive(Default)]
pub struct Sleep {
    failed: HashSet<String>,
    thumb_failed: HashSet<String>,
    /// Pictures decoded and written, for the log and tests.
    pub prepared: usize,
}

impl Sleep {
    /// Lists the folder, prepares new pictures, derives missing thumbnails
    /// from the cached full PNGs and prunes unused entries. `interrupted` is
    /// asked before each picture is decoded or derived. `publish` gets every
    /// picture ready so far (all the cached ones and those this pass made)
    /// before the first of them, at most every [`PUBLISH_EVERY`] after, and
    /// when the pass is interrupted, so the caller holds them before it waits
    /// behind an open book; a finished pass returns them instead.
    pub fn pass(
        &mut self,
        store: &Store,
        interrupted: &dyn Fn() -> bool,
        publish: &mut dyn FnMut(Pictures),
    ) -> Outcome {
        let settings = store.settings();
        let (width, height) = store.panel();
        if settings.sleep_show == SleepShow::BookCover || width == 0 || height == 0 {
            return Outcome::Off;
        }
        let target = Target { width, height, fit: settings.sleep_fit, color: store.color_mode() };
        let cache = store.sleep_cache_dir();
        let mut cached_pngs = HashSet::new();
        let mut prune_candidates = Vec::new();
        for entry in std::fs::read_dir(&cache).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if (name.ends_with(".png") || name.ends_with(".tmp")) && !name.starts_with(LAST) {
                if name.ends_with(".png") && entry.file_type().is_ok_and(|t| t.is_file()) {
                    cached_pngs.insert(name.clone());
                }
                prune_candidates.push((name, entry.path()));
            }
        }
        let mut keep = HashSet::new();
        let (files, subfolders) = list(&store.sleep_dir());
        let mut entries: Vec<Entry> = files
            .into_iter()
            .map(|(name, source, stamp)| {
                let key = key(&name, &stamp, target);
                let file = format!("{key}.png");
                let thumb_file = thumb_name(&key);
                let ready = cached_pngs.contains(&file);
                let thumb = cached_pngs.contains(&thumb_file);
                let out = cache.join(&file);
                let thumb_out = cache.join(&thumb_file);
                keep.insert(file);
                keep.insert(thumb_file);
                Entry { name, source, key, out, thumb_out, ready, thumb }
            })
            .collect();
        let mut skipped = 0;
        let mut published: Option<Instant> = None;
        for i in 0..entries.len() {
            let entry = &entries[i];
            if entry.ready && entry.thumb {
                continue;
            }
            if self.failed.contains(&entry.key) {
                // Counted as skipped only until it's ready: a ready entry
                // whose corrupt full PNG couldn't be deleted stays ready,
                // but isn't re-prepared from its source every pass.
                skipped += !entry.ready as usize;
                continue;
            }
            if self.thumb_failed.contains(&entry.key) {
                // A failed thumb write isn't retried this session; the
                // picture is (if it were ever not ready) already counted
                // by `failed`, so nothing is added here.
                continue;
            }
            if interrupted() {
                publish(ready(&entries, skipped, subfolders));
                return Outcome::Interrupted;
            }
            if published.is_none_or(|at| at.elapsed() >= PUBLISH_EVERY) {
                publish(ready(&entries, skipped, subfolders));
                published = Some(Instant::now());
            }
            let entry = &mut entries[i];
            let name = entry.name.clone();
            if entry.ready {
                // Full PNG cached, thumbnail missing: derive it from the
                // cached PNG (no source decode). If that load fails, fall
                // through to preparing from the source in this pass.
                match load(&entry.out, width, height, target.color) {
                    Ok(full) => {
                        entry.thumb = write_thumb(&full, &entry.thumb_out, &name);
                        if !entry.thumb {
                            self.thumb_failed.insert(entry.key.clone());
                        }
                        continue;
                    }
                    Err(e) => {
                        entry.ready = false;
                        log::debug!("deriving the thumbnail of {name:?} from its cached picture failed: {e:#}");
                    }
                }
            }
            // No usable full PNG: prepare from the source and write both.
            let image = match prepare(&entry.source, target) {
                Ok(image) => image,
                Err(e) => {
                    log::warn!("sleep picture {name:?} skipped: {e:#}");
                    self.failed.insert(entry.key.clone());
                    // A corrupt cached full PNG must not be offered again
                    // next pass; this pass's keep set already holds the name.
                    if let Err(e) = std::fs::remove_file(&entry.out)
                        && e.kind() != std::io::ErrorKind::NotFound
                    {
                        log::warn!("removing the unreadable cached sleep picture {name:?}: {e}");
                    }
                    skipped += 1;
                    continue;
                }
            };
            if let Err(e) = image.write_png(&entry.out) {
                // Not the picture's fault: tried again next pass. (Not
                // remembered for the session, or it would never be retried.)
                log::warn!("saving sleep picture {name:?}: {e:#}");
                skipped += 1;
                continue;
            }
            self.prepared += 1;
            entry.ready = true;
            entry.thumb = write_thumb(&image, &entry.thumb_out, &name);
            if !entry.thumb {
                self.thumb_failed.insert(entry.key.clone());
            }
        }
        prune(prune_candidates, &keep);
        Outcome::Done(ready(&entries, skipped, subfolders))
    }
}

/// One file in the folder and its cache entry. `ready` is the full PNG's
/// presence, `thumb` the thumbnail's; readiness needs only the full one.
struct Entry {
    name: String,
    source: PathBuf,
    key: String,
    out: PathBuf,
    thumb_out: PathBuf,
    ready: bool,
    thumb: bool,
}

fn ready(entries: &[Entry], skipped: usize, subfolders: usize) -> Pictures {
    let ready = entries.iter().filter(|e| e.ready).map(|e| Ready {
        name: e.name.clone(),
        path: e.out.clone(),
        thumb: e.thumb_out.clone(),
    });
    Pictures { ready: ready.collect(), skipped, subfolders }
}

/// The thumbnail's file name for a prepared picture's `key`.
fn thumb_name(key: &str) -> String {
    format!("{key}-thumb-{THUMB_WIDTH}x{THUMB_HEIGHT}.png")
}

/// The size a prepared picture is thumbed to: fitted inside the thumb box
/// without upscaling, so thumbs keep the panel's aspect (clamped to the
/// prepared picture's size, which is the panel's).
fn thumb_size(picture: &Picture) -> (u32, u32) {
    let (w, h) = picture.dimensions();
    fit_size(w, h, w.min(THUMB_WIDTH), h.min(THUMB_HEIGHT))
}

/// Writes `picture`'s thumbnail to `out` (its alpha kept, like the full
/// PNG's). A failure is not the picture's fault: the picture stays ready
/// and the thumbnail is retried next session.
fn write_thumb(picture: &Picture, out: &Path, name: &str) -> bool {
    let (w, h) = thumb_size(picture);
    let thumb = picture.resize(w, h);
    match thumb.write_png(out) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("saving the thumbnail of the sleep picture {name:?}: {e:#}");
            false
        }
    }
}

/// The folder's files, top level only and without dotfiles, in natural
/// order. A missing folder has none.
/// The folder's pictures (top level, no dotfiles) in natural order, and how
/// many subfolders it has that aren't dot folders.
fn list(dir: &Path) -> (Vec<(String, PathBuf, Stamp)>, usize) {
    let mut subfolders = 0;
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let path = entry.path();
            let meta = std::fs::metadata(&path).ok()?;
            if meta.is_dir() {
                subfolders += 1;
            }
            let meta = Some(meta).filter(|m| m.is_file())?;
            let stamp = super::worker::stamp(&meta).ok()?;
            Some((name, path, stamp))
        })
        .collect();
    files.sort_by_cached_key(|(name, ..)| (Natural::new(name), name.clone()));
    (files, subfolders)
}

/// Deletes prepared pictures (and interrupted writes) that `keep` doesn't
/// name; other files in the folder stay.
fn prune(candidates: Vec<(String, PathBuf)>, keep: &HashSet<String>) {
    for (name, path) in candidates {
        if !keep.contains(&name)
            && let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing an unused sleep picture: {e}");
        }
    }
}

/// Decodes the picture at `path` and makes it `target`'s size and colour
/// mode: filling and cropped centred, or whole and centred with
/// see-through bars.
pub fn prepare(path: &Path, target: Target) -> Result<Picture> {
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut reader = ImageReader::new(file).with_guessed_format()?;
    ensure!(
        matches!(reader.format(), Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)),
        "not a PNG or JPEG picture"
    );
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    let max_pixels = device_max_pixels();
    // A decoded RGBA picture at the pixel limit, with room to spare.
    limits.max_alloc = Some(max_pixels * 4 + (4 << 20));
    reader.limits(limits);
    let mut decoder = reader.into_decoder().context("picture too large or unreadable")?;
    let (w, h) = decoder.dimensions();
    ensure!(w > 0 && h > 0 && w as u64 * h as u64 <= max_pixels, "picture too large ({w}x{h})");
    // Phone photos are often stored sideways with an EXIF turn.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let image = DynamicImage::from_decoder(decoder)?;
    let turned = matches!(
        orientation,
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
    );
    // Fill takes the screen's shape from the middle first, in the picture as
    // stored: a long strip scaled whole would be a huge intermediate picture.
    let (w, h) = image.dimensions();
    let (cw, ch) = match target.fit {
        SleepFit::Fill => {
            let (bw, bh) = if turned { (target.height, target.width) } else { (target.width, target.height) };
            covers::fill_crop(w, h, bw, bh)
        }
        SleepFit::Fit => (w, h),
    };
    let part = Rect::new(((w - cw) / 2) as i32, ((h - ch) / 2) as i32, cw as i32, ch as i32);
    // Sizes as shown, after the turn.
    let (sw, sh) = if turned { (ch, cw) } else { (cw, ch) };
    let (tw, th) = match target.fit {
        SleepFit::Fill => covers::fill_size(sw, sh, target.width, target.height),
        SleepFit::Fit => fit_size(sw, sh, target.width, target.height),
    };
    let (scaled, alpha) = scale(image, part, if turned { (th, tw) } else { (tw, th) });
    let scaled = convert(turn(scaled, orientation), target.color);
    let alpha = alpha.map(|a| match turn(CoverImage::Gray(a), orientation) {
        CoverImage::Gray(a) => a,
        CoverImage::Rgb(_) => unreachable!("a turned mask stays gray"),
    });
    Ok(match target.fit {
        SleepFit::Fill => crop_centred(scaled, alpha, target.width, target.height),
        SleepFit::Fit => letterbox(scaled, alpha, target.width, target.height),
    })
}

/// The size an `iw × ih` picture scales to so it fits inside `w × h`.
fn fit_size(iw: u32, ih: u32, w: u32, h: u32) -> (u32, u32) {
    let (iw, ih, w64, h64) = (iw as u64, ih as u64, w as u64, h as u64);
    if w64 * ih <= h64 * iw {
        (w, ((ih * w64 + iw / 2) / iw).clamp(1, h64) as u32)
    } else {
        (((iw * h64 + ih / 2) / ih).clamp(1, w64) as u32, h)
    }
}

/// The `part` of the decoded picture at `(w, h)`. Gray and RGB pictures
/// are resized as they are, the part read in place; others go through an
/// RGBA copy of the part, put on black before resizing, and come back with
/// their alpha mask.
fn scale(image: DynamicImage, part: Rect, (w, h): (u32, u32)) -> (CoverImage, Option<GrayImage>) {
    match image {
        DynamicImage::ImageLuma8(img) => (covers::resize_part(&CoverImage::Gray(img), part, w, h), None),
        DynamicImage::ImageRgb8(img) => (covers::resize_part(&CoverImage::Rgb(img), part, w, h), None),
        other => {
            let (x, y, pw, ph) = (part.x as u32, part.y as u32, part.w as u32, part.h as u32);
            let other = if (pw, ph) != other.dimensions() { other.crop_imm(x, y, pw, ph) } else { other };
            let mut rgba = other.into_rgba8();
            for p in rgba.as_mut().as_chunks_mut::<4>().0 {
                let a = p[3] as u32;
                for c in &mut p[..3] {
                    *c = ((*c as u32 * a + 127) / 255) as u8;
                }
            }
            let small = covers::resample_rgba(rgba.as_raw(), rgba.width(), rgba.height(), w, h);
            drop(rgba);
            let pixels = small.as_chunks::<4>().0;
            let rgb = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            let alpha = pixels.iter().map(|p| p[3]).collect();
            (
                CoverImage::Rgb(RgbImage::from_raw(w, h, rgb).expect("sized")),
                Some(GrayImage::from_raw(w, h, alpha).expect("sized")),
            )
        }
    }
}

/// Applies the EXIF turn to the small picture.
fn turn(image: CoverImage, orientation: Orientation) -> CoverImage {
    if orientation == Orientation::NoTransforms {
        return image;
    }
    let mut dynamic = match image {
        CoverImage::Gray(img) => DynamicImage::ImageLuma8(img),
        CoverImage::Rgb(img) => DynamicImage::ImageRgb8(img),
    };
    dynamic.apply_orientation(orientation);
    match dynamic {
        DynamicImage::ImageLuma8(img) => CoverImage::Gray(img),
        other => CoverImage::Rgb(other.into_rgb8()),
    }
}

fn convert(image: CoverImage, color: ColorMode) -> CoverImage {
    match (image, color) {
        (CoverImage::Rgb(img), ColorMode::Gray8) => {
            let (w, h) = img.dimensions();
            let gray = img.as_raw().as_chunks::<3>().0.iter().map(|p| luma(p[0], p[1], p[2])).collect();
            CoverImage::Gray(GrayImage::from_raw(w, h, gray).expect("sized"))
        }
        (CoverImage::Gray(img), ColorMode::Color32) => {
            let (w, h) = img.dimensions();
            let rgb = img.as_raw().iter().flat_map(|&g| [g, g, g]).collect();
            CoverImage::Rgb(RgbImage::from_raw(w, h, rgb).expect("sized"))
        }
        (image, _) => image,
    }
}

/// The centred `w × h` part of a picture that covers it.
fn crop_centred(image: CoverImage, alpha: Option<GrayImage>, w: u32, h: u32) -> Picture {
    if image.dimensions() == (w, h) {
        return Picture::new(image, alpha);
    }
    let (x, y) = ((image.width() - w) / 2, (image.height() - h) / 2);
    let alpha = alpha.map(|a| image::imageops::crop_imm(&a, x, y, w, h).to_image());
    let image = match image {
        CoverImage::Gray(img) => CoverImage::Gray(image::imageops::crop_imm(&img, x, y, w, h).to_image()),
        CoverImage::Rgb(img) => CoverImage::Rgb(image::imageops::crop_imm(&img, x, y, w, h).to_image()),
    };
    Picture::new(image, alpha)
}

/// The picture centred on a `w × h` screen, with see-through bars.
fn letterbox(image: CoverImage, alpha: Option<GrayImage>, w: u32, h: u32) -> Picture {
    if image.dimensions() == (w, h) {
        return Picture::new(image, alpha);
    }
    let (x, y) = ((w - image.width()) / 2, (h - image.height()) / 2);
    let inside = alpha.unwrap_or_else(|| GrayImage::from_pixel(image.width(), image.height(), image::Luma([255])));
    let mut mask = GrayImage::new(w, h);
    image::imageops::replace(&mut mask, &inside, x.into(), y.into());
    let image = match image {
        CoverImage::Gray(img) => {
            let mut out = GrayImage::new(w, h);
            image::imageops::replace(&mut out, &img, x.into(), y.into());
            CoverImage::Gray(out)
        }
        CoverImage::Rgb(img) => {
            let mut out = RgbImage::new(w, h);
            image::imageops::replace(&mut out, &img, x.into(), y.into());
            CoverImage::Rgb(out)
        }
    };
    Picture::new(image, Some(mask))
}

/// Picks the picture each sleep shows. Shuffle deals the ready list in a
/// random order and shows every picture once before dealing again; a new
/// deck never starts with the picture just shown, and a changed list deals a
/// new one. In order shows the name after the last one shown, wrapping, and
/// starts from the first when that name is missing or gone. Selected shows
/// the one ready picture with the selected name, or none; it leaves the
/// deck, the last shown and the rng untouched, so Shuffle and In order
/// resume undisturbed. Nothing of the deck is saved.
pub struct Chooser {
    /// Names still to show, the next one last.
    deck: Vec<String>,
    /// The ready names the deck was dealt from.
    dealt: Vec<String>,
    /// The name shown last.
    shown: Option<String>,
    rng: u64,
}

impl Default for Chooser {
    fn default() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let seed = std::collections::hash_map::RandomState::new().build_hasher().finish();
        Self { deck: Vec::new(), dealt: Vec::new(), shown: None, rng: seed | 1 }
    }
}

impl Chooser {
    /// The next picture of `ready` (in natural order), or none when there
    /// are none. `last` is the name in order shown last; `selected` is the
    /// name `Selected` shows.
    pub fn next<'a>(
        &mut self,
        ready: &'a [Ready],
        order: SleepOrder,
        last: Option<&str>,
        selected: Option<&str>,
    ) -> Option<&'a Ready> {
        if ready.is_empty() {
            return None;
        }
        if order == SleepOrder::Selected {
            // Before the shared tail: no deck, shown or rng is touched.
            return ready.iter().find(|r| Some(r.name.as_str()) == selected);
        }
        let name = match order {
            SleepOrder::InOrder => {
                let next = last.and_then(|last| ready.iter().position(|r| r.name == last)).map_or(0, |i| i + 1);
                ready[next % ready.len()].name.clone()
            }
            SleepOrder::Shuffle => {
                let names: Vec<_> = ready.iter().map(|r| r.name.clone()).collect();
                if self.deck.is_empty() || names != self.dealt {
                    self.deal(names);
                }
                self.deck.pop()?
            }
            SleepOrder::Selected => unreachable!("handled above"),
        };
        self.shown = Some(name.clone());
        ready.iter().find(|r| r.name == name)
    }

    fn deal(&mut self, names: Vec<String>) {
        let mut deck = names.clone();
        // Fisher-Yates with xorshift: no need for more than this.
        for i in (1..deck.len()).rev() {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 7;
            self.rng ^= self.rng << 17;
            deck.swap(i, (self.rng % (i as u64 + 1)) as usize);
        }
        // The first to show is the last of the deck.
        let n = deck.len();
        if n > 1 && deck.last() == self.shown.as_ref() {
            deck.swap(0, n - 1);
        }
        self.deck = deck;
        self.dealt = names;
    }
}

/// Reads a prepared picture back at sleep: a PNG exactly `width × height`.
pub fn load(path: &Path, width: u32, height: u32, color: ColorMode) -> Result<Picture> {
    let picture = load_png(path, width, height, width as u64 * height as u64 * 4 + (1 << 20), color)?;
    ensure!(picture.dimensions() == (width, height), "prepared for another screen size");
    Ok(picture)
}

/// Reads a thumbnail back: a PNG inside the thumb box, at most the box's
/// raw RGBA size plus 64 KB (a noisy colour photo written with fast
/// compression can come near the raw size). Unlike [`load`] there is no
/// exact-size assert: the stored size is what the picker resizes from.
pub fn load_thumb(path: &Path, color: ColorMode) -> Result<Picture> {
    load_png(path, THUMB_WIDTH, THUMB_HEIGHT, THUMB_WIDTH as u64 * THUMB_HEIGHT as u64 * 4 + (64 << 10), color)
}

/// A prepared PNG at most `max_width × max_height` and `max_alloc` bytes,
/// its mask split out and its colours converted on read.
fn load_png(path: &Path, max_width: u32, max_height: u32, max_alloc: u64, color: ColorMode) -> Result<Picture> {
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut reader = ImageReader::with_format(file, image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_width);
    limits.max_image_height = Some(max_height);
    limits.max_alloc = Some(max_alloc);
    reader.limits(limits);
    let image = reader.decode()?;
    let (width, height) = image.dimensions();
    let alpha = match &image {
        DynamicImage::ImageLumaA8(i) => Some(i.pixels().map(|p| p[1]).collect()),
        DynamicImage::ImageRgba8(i) => Some(i.pixels().map(|p| p[3]).collect()),
        _ => None,
    };
    let alpha = alpha.map(|a| GrayImage::from_raw(width, height, a).expect("sized"));
    // Dropping alpha keeps the colours as stored: already on black.
    let image = match color {
        ColorMode::Gray8 => CoverImage::Gray(image.into_luma8()),
        ColorMode::Color32 => CoverImage::Rgb(image.into_rgb8()),
    };
    Ok(Picture { image, alpha })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    const W: u32 = 30;
    const H: u32 = 40;

    fn store(dir: &Path, show: SleepShow) -> Store {
        let store = Store::at(dir.join("data")).with_panel((W, H));
        store.update_settings(|s| s.sleep_show = show).unwrap();
        std::fs::create_dir_all(store.sleep_dir()).unwrap();
        store
    }

    fn picture(store: &Store, name: &str, w: u32, h: u32) {
        GrayImage::from_pixel(w, h, image::Luma([255])).save(store.sleep_dir().join(name)).unwrap();
    }

    fn cached(store: &Store) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(store.sleep_cache_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn done(outcome: Outcome) -> Pictures {
        match outcome {
            Outcome::Done(pictures) => pictures,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn fill_crops_to_the_screen_and_fit_letterboxes_with_see_through_bars() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wide.png");
        // White, with a black stripe down the middle.
        GrayImage::from_fn(80, 20, |x, _| image::Luma([if (38..42).contains(&x) { 0 } else { 255 }]))
            .save(&path)
            .unwrap();
        for color in [ColorMode::Gray8, ColorMode::Color32] {
            let target = |fit| Target { width: W, height: H, fit, color };
            let gray = |image: &CoverImage, x, y| match image {
                CoverImage::Gray(img) => img.get_pixel(x, y)[0],
                CoverImage::Rgb(img) => luma(img.get_pixel(x, y)[0], img.get_pixel(x, y)[1], img.get_pixel(x, y)[2]),
            };
            let Picture { image: fill, alpha: None } = prepare(&path, target(SleepFit::Fill)).unwrap() else {
                panic!("an opaque picture filling the screen has no mask")
            };
            assert_eq!(fill.dimensions(), (W, H));
            assert_eq!(matches!(fill, CoverImage::Rgb(_)), color == ColorMode::Color32);
            // Scaled to 160x40 and cropped centred: the stripe stays in the middle.
            assert!(gray(&fill, W / 2, H / 2) < 64, "{color:?}");
            assert_eq!((gray(&fill, 0, 0), gray(&fill, W - 1, H - 1)), (255, 255));
            let Picture { image: fit, alpha: Some(alpha) } = prepare(&path, target(SleepFit::Fit)).unwrap() else {
                panic!("Fit's bars are see-through")
            };
            assert_eq!(fit.dimensions(), (W, H));
            // 30x8, centred: see-through above and below, white beside the stripe.
            assert_eq!((gray(&fit, 0, 0), alpha[(0, 0)][0], alpha[(W - 1, H - 1)][0]), (0, 0, 0));
            assert_eq!((gray(&fit, 2, H / 2), alpha[(2, H / 2)][0]), (255, 255));
        }
        // A strip is cropped before scaling: scaled whole to cover a real
        // screen, this one would be 11,862,016 pixels wide.
        let strip = dir.path().join("strip.png");
        GrayImage::from_pixel(MAX_SIDE, 1, image::Luma([0])).save(&strip).unwrap();
        let target = Target { width: 1072, height: 1448, fit: SleepFit::Fill, color: ColorMode::Gray8 };
        assert_eq!(prepare(&strip, target).unwrap().image.dimensions(), (1072, 1448));
    }

    #[test]
    fn see_through_pixels_survive_the_cache_on_black() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cat.png");
        // Left half see-through (with a hidden white), right half opaque mid-gray.
        image::RgbaImage::from_fn(W, H, |x, _| {
            image::Rgba(if x < W / 2 { [255, 255, 255, 0] } else { [128, 128, 128, 255] })
        })
        .save(&path)
        .unwrap();
        for color in [ColorMode::Gray8, ColorMode::Color32] {
            let target = Target { width: W, height: H, fit: SleepFit::Fill, color };
            let out = dir.path().join("cached.png");
            prepare(&path, target).unwrap().write_png(&out).unwrap();
            let Picture { image, alpha: Some(alpha) } = load(&out, W, H, color).unwrap() else { panic!("{color:?}") };
            let first = |x| match &image {
                CoverImage::Gray(img) => img.get_pixel(x, 0)[0],
                CoverImage::Rgb(img) => img.get_pixel(x, 0)[0],
            };
            assert_eq!((first(0), alpha[(0, 0)][0]), (0, 0), "{color:?}: the hidden white stays hidden");
            assert_eq!((first(W - 1), alpha[(W - 1, 0)][0]), (128, 255), "{color:?}");
        }
    }

    #[test]
    fn changes_get_new_keys_old_entries_go_and_unchanged_passes_decode_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "10.png", 20, 20);
        picture(&store, "2.png", 20, 20);
        let mut sleep = Sleep::default();
        let first = done(sleep.pass(&store, &|| false, &mut |_| {}));
        let names: Vec<_> = first.ready.iter().map(|r| r.name.as_str()).collect();
        assert_eq!((names, first.skipped, sleep.prepared), (vec!["2.png", "10.png"], 0, 2));
        assert_eq!(image::open(&first.ready[0].path).unwrap().dimensions(), (W, H));
        assert_eq!(
            image::open(&first.ready[0].thumb).unwrap().dimensions(),
            (W, H),
            "a panel smaller than the thumb box gives a thumb at the panel size, not upscaled"
        );
        let before = cached(&store);
        assert_eq!(before.len(), 4, "two files per picture: the full PNG and its thumbnail");

        // Nothing changed: nothing decoded, nothing removed.
        let again = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!((again, sleep.prepared, cached(&store)), (first.clone(), 2, before.clone()));

        // A changed picture: both its files are replaced.
        picture(&store, "2.png", 24, 20);
        done(sleep.pass(&store, &|| false, &mut |_| {}));
        let after = cached(&store);
        assert_eq!((sleep.prepared, after.len()), (3, 4));
        let gone: Vec<_> = before.iter().filter(|k| !after.contains(k)).collect();
        assert_eq!(gone.len(), 2, "the changed picture's old pair went: {after:?}");

        // A changed fit, then colour mode: every entry is new.
        store.update_settings(|s| s.sleep_fit = SleepFit::Fit).unwrap();
        for store in [store.clone(), store.clone().with_color(ColorMode::Color32)] {
            let before = cached(&store);
            let prepared = sleep.prepared;
            done(sleep.pass(&store, &|| false, &mut |_| {}));
            let after = cached(&store);
            assert_eq!((sleep.prepared - prepared, after.len()), (2, 4));
            assert!(after.iter().all(|k| !before.contains(k)), "{before:?} {after:?}");
        }
    }

    #[test]
    fn bad_files_are_skipped_and_counted_subfolders_counted_and_dotfiles_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::CoverWhileReading);
        let folder = store.sleep_dir();
        picture(&store, "good.jpg", 10, 10);
        picture(&store, "huge.png", MAX_SIDE + 1, 1);
        std::fs::write(folder.join("corrupt.jpg"), b"\xff\xd8\xff\xe0 not really a jpeg").unwrap();
        std::fs::write(folder.join("notes.txt"), "not a picture").unwrap();
        // macOS leaves these beside every copied file.
        std::fs::write(folder.join("._good.jpg"), "resource fork").unwrap();
        picture(&store, ".hidden.png", 10, 10);
        std::fs::create_dir(folder.join("nested")).unwrap();
        picture(&store, "nested/inside.png", 10, 10);
        std::fs::create_dir(folder.join(".Trashes")).unwrap();
        let mut sleep = Sleep::default();
        let pictures = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(pictures.ready.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["good.jpg"]);
        // A subfolder is passed over but counted, so Settings can say so.
        assert_eq!((pictures.skipped, pictures.subfolders, sleep.prepared), (3, 1, 1));
        // Failures aren't tried again this session, but still count.
        let failed = sleep.failed.len();
        assert_eq!(done(sleep.pass(&store, &|| false, &mut |_| {})).skipped, 3);
        assert_eq!(sleep.failed.len(), failed);
    }

    #[test]
    fn the_pixel_limit_follows_the_devices_memory() {
        // MemTotal on the PW6, a PW4, a PW5, and unreadable.
        let limits = [Some(979_852), Some(502_340), Some(485_604), None].map(max_pixels);
        assert_eq!(limits, [25_000_000, 16_000_000, 16_000_000, 16_000_000]);
        assert!(5712 * 4284 <= limits[0]);
    }

    #[test]
    fn book_cover_does_nothing_and_keeps_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "a.png", 10, 10);
        let mut sleep = Sleep::default();
        done(sleep.pass(&store, &|| false, &mut |_| {}));
        let before = cached(&store);
        store.update_settings(|s| s.sleep_show = SleepShow::BookCover).unwrap();
        picture(&store, "b.png", 10, 10);
        std::fs::remove_file(store.sleep_dir().join("a.png")).unwrap();
        assert_eq!(sleep.pass(&store, &|| false, &mut |_| {}), Outcome::Off);
        assert_eq!((sleep.prepared, cached(&store)), (1, before));
        // An interrupted pass prunes nothing either.
        store.update_settings(|s| s.sleep_show = SleepShow::Pictures).unwrap();
        assert_eq!(sleep.pass(&store, &|| true, &mut |_| {}), Outcome::Interrupted);
        assert_eq!(cached(&store).len(), 2, "the picture's PNG and its thumbnail both survive");
    }

    #[test]
    fn an_interrupted_pass_publishes_every_picture_ready_so_far() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "a.png", 10, 10);
        picture(&store, "c.png", 10, 10);
        let mut sleep = Sleep::default();
        done(sleep.pass(&store, &|| false, &mut |_| {}));
        picture(&store, "b.png", 10, 10);
        picture(&store, "d.png", 10, 10);
        let mut published = Vec::new();
        let names = |p: Pictures| p.ready.into_iter().map(|r| r.name).collect::<Vec<_>>();
        let polls = std::cell::Cell::new(0);
        let stop_after = |n: usize| {
            let polls = &polls;
            polls.set(0);
            move || {
                polls.set(polls.get() + 1);
                polls.get() > n
            }
        };
        // A book opens before the first decode: the caller gets every
        // cached picture, also those after the new one.
        assert_eq!(sleep.pass(&store, &stop_after(0), &mut |p| published.push(names(p))), Outcome::Interrupted);
        assert_eq!(published, [["a.png", "c.png"]]);
        // Interrupted after one decode: that picture counts. The list went
        // out once before the first decode too, not before every picture.
        published.clear();
        assert_eq!(sleep.pass(&store, &stop_after(1), &mut |p| published.push(names(p))), Outcome::Interrupted);
        assert_eq!(published, [vec!["a.png", "c.png"], vec!["a.png", "b.png", "c.png"]]);
    }

    #[test]
    fn an_interrupted_derivation_offers_derived_so_far_and_prunes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        for name in ["a.png", "b.png", "c.png"] {
            picture(&store, name, 10, 10);
        }
        let mut sleep = Sleep::default();
        let first = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(first.ready.len(), 3);
        // An upgrade's cache: full PNGs only. One stale entry, too.
        for r in &first.ready {
            std::fs::remove_file(&r.thumb).unwrap();
        }
        let stale = store.sleep_cache_dir().join("stale.png");
        std::fs::write(&stale, b"x").unwrap();
        let before = cached(&store);
        assert_eq!(before.len(), 4);
        // Interrupted before the second derivation: the first picture's
        // thumb is made, the others are not, and nothing is pruned. The
        // ready list is published progressively, thumbs missing or not.
        let calls = std::cell::Cell::new(0);
        let mut offered = Vec::new();
        let stop_second = || {
            calls.set(calls.get() + 1);
            calls.get() > 1
        };
        let mut publish = |p: Pictures| offered.push(p.ready.into_iter().map(|r| r.name).collect::<Vec<_>>());
        assert_eq!(sleep.pass(&store, &stop_second, &mut publish), Outcome::Interrupted);
        assert_eq!(offered, [["a.png", "b.png", "c.png"], ["a.png", "b.png", "c.png"]]);
        assert!(first.ready[0].thumb.is_file(), "the derived thumbnail exists");
        assert!(!first.ready[1].thumb.exists() && !first.ready[2].thumb.exists(), "the rest are not derived yet");
        assert_eq!(cached(&store).len(), 5, "the derived thumb joined; the stale entry survives unpruned");
        assert!(sleep.failed.is_empty() && sleep.prepared == 3, "derivation decodes nothing new");
        // A completed pass derives the rest, still without decoding.
        let finished = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(finished.ready.len(), 3, "readiness needs only the full PNG");
        assert!(first.ready.iter().all(|r| r.thumb.is_file()), "every thumbnail is remade");
        assert_eq!(sleep.prepared, 3, "the sources were not re-decoded");
    }

    #[test]
    fn a_corrupt_cached_picture_with_a_missing_thumbnail_is_reprepared_from_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "a.png", 10, 10);
        let mut sleep = Sleep::default();
        let first = done(sleep.pass(&store, &|| false, &mut |_| {}));
        std::fs::remove_file(&first.ready[0].thumb).unwrap();
        std::fs::write(&first.ready[0].path, b"not a png").unwrap();
        let again = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(again.ready.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["a.png"]);
        assert_eq!(sleep.prepared, 2, "the corrupt cache was re-prepared from the source");
        assert!(again.ready[0].thumb.is_file());
        assert!(load(&again.ready[0].path, W, H, ColorMode::Gray8).is_ok());
    }

    #[test]
    fn a_corrupt_cached_picture_whose_source_also_fails_is_skipped_and_gone() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "a.png", 10, 10);
        let mut sleep = Sleep::default();
        let first = done(sleep.pass(&store, &|| false, &mut |_| {}));
        std::fs::remove_file(&first.ready[0].thumb).unwrap();
        std::fs::write(&first.ready[0].path, b"not a png").unwrap();
        // The source cannot be prepared either. Same size and mtime, so the
        // key, and the corrupt cached PNG it names, stay the same.
        let source = store.sleep_dir().join("a.png");
        let meta = std::fs::metadata(&source).unwrap();
        std::fs::write(&source, vec![0u8; meta.len() as usize]).unwrap();
        std::fs::File::options().write(true).open(&source).unwrap().set_modified(meta.modified().unwrap()).unwrap();
        let pictures = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert!(pictures.ready.is_empty(), "not offered");
        assert_eq!(pictures.skipped, 1, "counted as skipped");
        assert!(!first.ready[0].path.exists(), "the corrupt full PNG is deleted");
        // Next pass, with a fresh session: still not offered.
        let again = done(Sleep::default().pass(&store, &|| false, &mut |_| {}));
        assert!(again.ready.is_empty());
        assert_eq!(again.skipped, 1);
    }

    #[test]
    fn a_thumbnail_write_failure_leaves_the_picture_ready_and_is_retried_next_session() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "a.png", 10, 10);
        let mut sleep = Sleep::default();
        let first = done(sleep.pass(&store, &|| false, &mut |_| {}));
        let thumb = first.ready[0].thumb.clone();
        assert!(thumb.is_file());
        // A directory in place of the thumbnail's temp file makes its
        // atomic write fail, as in the library navigation test.
        std::fs::remove_file(&thumb).unwrap();
        let tmp = {
            let mut t = thumb.as_os_str().to_owned();
            t.push(".tmp");
            PathBuf::from(t)
        };
        std::fs::create_dir(&tmp).unwrap();
        let failed = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(failed.ready.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["a.png"], "still ready");
        assert_eq!(failed.skipped, 0, "not counted as skipped");
        assert!(sleep.failed.is_empty(), "not failed for the session");
        assert_eq!(sleep.prepared, 1, "not counted as prepared again");
        assert!(!thumb.exists(), "the thumbnail was not written");
        // A second pass this session does not retry it: clearing the
        // blockage doesn't help until restart.
        std::fs::remove_dir(&tmp).unwrap();
        let again = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(again.ready.len(), 1, "still ready, on the full PNG alone");
        assert_eq!(again.skipped, 0, "not counted as skipped");
        assert!(!thumb.exists(), "not retried this session");
        // A fresh session tries again and derives it.
        let next = done(Sleep::default().pass(&store, &|| false, &mut |_| {}));
        assert_eq!(next.ready.len(), 1);
        assert!(thumb.is_file(), "retried next session");
    }

    #[test]
    fn removing_a_picture_prunes_its_thumbnail_too() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        picture(&store, "a.png", 10, 10);
        picture(&store, "b.png", 10, 10);
        let mut sleep = Sleep::default();
        let first = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(cached(&store).len(), 4);
        let gone = first.ready.iter().find(|r| r.name == "a.png").unwrap();
        let (full, thumb) = (gone.path.clone(), gone.thumb.clone());
        std::fs::remove_file(store.sleep_dir().join("a.png")).unwrap();
        let again = done(sleep.pass(&store, &|| false, &mut |_| {}));
        assert_eq!(again.ready.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["b.png"]);
        assert_eq!(cached(&store).len(), 2, "only b's pair remains");
        assert!(!full.exists() && !thumb.exists(), "a's thumbnail is pruned with it");
    }

    #[test]
    fn thumbnails_fit_the_box_keep_alpha_and_load_back_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        // A panel bigger than the thumb box, so thumbs shrink. Fill and Fit
        // are prepared in separate passes, each with its own key.
        let big = |fit: SleepFit| Store::at(dir.path().join(format!("data-{fit:?}"))).with_panel((720, 960));
        let mut sleep = Sleep::default();
        let mut thumbs = Vec::new();
        for (fit, name, w, h) in [(SleepFit::Fill, "fill.png", 40, 30), (SleepFit::Fit, "fit.png", 80, 20)] {
            let store = big(fit);
            store
                .update_settings(|s| {
                    s.sleep_show = SleepShow::Pictures;
                    s.sleep_fit = fit;
                })
                .unwrap();
            std::fs::create_dir_all(store.sleep_dir()).unwrap();
            GrayImage::from_pixel(w, h, image::Luma([200])).save(store.sleep_dir().join(name)).unwrap();
            let pictures = done(sleep.pass(&store, &|| false, &mut |_| {}));
            assert_eq!(pictures.ready.len(), 1, "{fit:?}");
            let (tw, th) = image::open(&pictures.ready[0].thumb).unwrap().dimensions();
            assert!(tw <= THUMB_WIDTH && th <= THUMB_HEIGHT, "{fit:?}: {tw}x{th} exceeds the box");
            assert_eq!(tw * 960, th * 720, "{fit:?}: the thumb keeps the panel aspect ({tw}x{th})");
            thumbs.push((fit, pictures.ready[0].thumb.clone()));
        }
        // Opaque Fill thumb: no mask.
        let fill = thumbs.iter().find(|(fit, _)| *fit == SleepFit::Fill).unwrap();
        let loaded = load_thumb(&fill.1, ColorMode::Gray8).unwrap();
        assert!(loaded.alpha.is_none(), "an opaque picture's thumb has no mask");
        // Fit thumb: the bars stay see-through, hidden colour gone, and
        // load_thumb reads it back at the stored size unchanged.
        let fit = thumbs.iter().find(|(fit, _)| *fit == SleepFit::Fit).unwrap();
        let loaded = load_thumb(&fit.1, ColorMode::Gray8).unwrap();
        let Picture { image: CoverImage::Gray(img), alpha: Some(alpha) } = &loaded else {
            panic!("Fit keeps its mask")
        };
        assert_eq!(alpha[(0, 0)][0], 0, "the bar is see-through");
        assert_eq!(img.get_pixel(0, 0)[0], 0, "the hidden colour stays gone");
        assert_eq!(loaded.dimensions(), image::open(&fit.1).unwrap().dimensions());
    }

    #[test]
    fn a_transparent_pictures_thumb_keeps_its_mask_through_a_downscale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cat.png");
        // Left half see-through (hidden white), right half opaque mid-gray.
        image::RgbaImage::from_fn(W, H, |x, _| {
            image::Rgba(if x < W / 2 { [255, 255, 255, 0] } else { [128, 128, 128, 255] })
        })
        .save(&path)
        .unwrap();
        // Gray+alpha and RGB+alpha resample through different paths.
        for color in [ColorMode::Gray8, ColorMode::Color32] {
            let target = Target { width: W, height: H, fit: SleepFit::Fill, color };
            let thumb = prepare(&path, target).unwrap().resize(W / 2, H / 2);
            let Picture { image, alpha: Some(alpha) } = &thumb else { panic!("{color:?}: the mask survives") };
            let first = |x| match image {
                CoverImage::Gray(img) => [img.get_pixel(x, 0)[0]; 3],
                CoverImage::Rgb(img) => img.get_pixel(x, 0).0,
            };
            assert_eq!(matches!(image, CoverImage::Rgb(_)), color == ColorMode::Color32);
            assert_eq!((first(0), alpha[(0, 0)][0]), ([0; 3], 0), "{color:?}: see-through, hidden colour gone");
            let opaque = (first(W / 2 - 1), alpha[(W / 2 - 1, 0)][0]);
            assert_eq!(opaque, ([128; 3], 255), "{color:?}: opaque stays opaque");
        }
    }

    fn ready(names: &[&str]) -> Vec<Ready> {
        names.iter().map(|n| Ready { name: (*n).into(), path: PathBuf::from(n), thumb: PathBuf::from(n) }).collect()
    }

    #[test]
    fn shuffle_shows_each_picture_once_per_deck_and_never_twice_in_a_row() {
        let names = ["a", "b", "c", "d", "e"];
        let list = ready(&names);
        let mut chooser = Chooser::default();
        let mut shown = Vec::new();
        for _ in 0..names.len() * 40 {
            shown.push(chooser.next(&list, SleepOrder::Shuffle, None, None).unwrap().name.clone());
        }
        for deck in shown.chunks(names.len()) {
            let mut deck = deck.to_vec();
            deck.sort();
            assert_eq!(deck, names);
        }
        assert!(shown.windows(2).all(|w| w[0] != w[1]), "{shown:?}");
        // Two pictures alternate; a changed list deals again from it.
        let two = ready(&["x", "y"]);
        let mut last = chooser.next(&two, SleepOrder::Shuffle, None, None).unwrap().name.clone();
        for _ in 0..20 {
            let next = chooser.next(&two, SleepOrder::Shuffle, None, None).unwrap().name.clone();
            assert_ne!(next, last);
            last = next;
        }
        assert!(chooser.next(&[], SleepOrder::Shuffle, None, None).is_none());
    }

    #[test]
    fn in_order_follows_natural_order_wraps_and_restarts_on_a_stale_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), SleepShow::Pictures);
        for name in ["b10.png", "B2.png", "a.png"] {
            picture(&store, name, 10, 10);
        }
        let list = done(Sleep::default().pass(&store, &|| false, &mut |_| {})).ready;
        let mut chooser = Chooser::default();
        let mut next = |last| chooser.next(&list, SleepOrder::InOrder, last, None).unwrap().name.clone();
        assert_eq!(next(None), "a.png");
        assert_eq!(next(Some("a.png")), "B2.png");
        assert_eq!(next(Some("B2.png")), "b10.png");
        assert_eq!(next(Some("b10.png")), "a.png");
        assert_eq!(next(Some("gone.png")), "a.png");
    }

    #[test]
    fn selected_shows_the_named_picture_and_leaves_the_deck_alone() {
        let list = ready(&["a", "b", "c"]);
        let mut chooser = Chooser::default();
        let before = chooser.next(&list, SleepOrder::Shuffle, None, None).unwrap().name.clone();
        let state = (chooser.deck.clone(), chooser.shown.clone(), chooser.rng, chooser.dealt.clone());
        assert_eq!(
            chooser.next(&list, SleepOrder::Selected, None, Some("c")).unwrap().name,
            "c",
            "the named ready picture"
        );
        assert_eq!(
            (chooser.deck.clone(), chooser.shown.clone(), chooser.rng, chooser.dealt.clone()),
            state,
            "a selected pick leaves the deck, shown and rng untouched"
        );
        assert!(chooser.next(&list, SleepOrder::Selected, None, Some("gone")).is_none(), "an unmatched name");
        assert!(chooser.next(&list, SleepOrder::Selected, None, None).is_none(), "an unset name");
        assert!(chooser.next(&[], SleepOrder::Selected, None, Some("c")).is_none(), "an empty list");
        // Shuffle resumes where its deck left off: the rest of it comes out,
        // none of it the pre-Selected picture. (A later fresh deal avoids
        // whatever was shown last then, as the shuffle test above covers.)
        let rest: Vec<_> =
            (0..2).map(|_| chooser.next(&list, SleepOrder::Shuffle, None, None).unwrap().name.clone()).collect();
        assert!(rest.iter().all(|name| name != &before) && rest[0] != rest[1], "{rest:?}");
    }
}
