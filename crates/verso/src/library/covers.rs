//! Fixed-size cover cache (8-bit grayscale in `Gray8`, 24-bit RGB in `Color32`).
//! All source decoding happens on the library thread. Sleep covers are also
//! prepared there at the panel size into `cache/sleep/covers/`; sleep only
//! decodes that small PNG.
use super::format::BookFormat;
use super::{Book, Cover, LibraryIndex, Stamp, epub, fb2};
use crate::geom::Rect;
use crate::gfx::{Canvas, ColorMode, luma};
use crate::store::{SleepBackground, Store, atomic_batch, atomic_bytes};
use anyhow::{Context, Result, ensure};
use image::metadata::Orientation;
use image::{DynamicImage, GrayImage, ImageDecoder, ImageReader, RgbImage, RgbaImage};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

pub const WIDTH: u32 = 288;
pub const HEIGHT: u32 = 432;
/// The small thumbnail for folder preview slots: half of each side.
pub const SMALL_WIDTH: u32 = WIDTH / 2;
pub const SMALL_HEIGHT: u32 = HEIGHT / 2;
const VERSION: u8 = 1;
const CACHE_LIMIT: u64 = 1024 * 1024;
const HERO_CACHE_LIMIT: u64 = 4 * 1024 * 1024;
/// Hero covers kept for the active Continue reading book (e.g. portrait and
/// landscape). Switching books drops the previous book's files.
const HERO_KEEP: usize = 2;
/// Tile thumbnails kept per book: the browsing grid cover sizes the library
/// drew most recently. Portrait uses three (All books, books in a folder and
/// the folder preview's front cover), landscape three others; each costs
/// 32–46 KB a book on the Kindle.
pub const TILE_SIZES: usize = 6;

/// A decoded cover thumbnail or sleep cover: 8-bit grayscale on monochrome
/// devices, 24-bit RGB on color devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverImage {
    Gray(GrayImage),
    Rgb(RgbImage),
}

impl CoverImage {
    pub fn width(&self) -> u32 {
        match self {
            Self::Gray(i) => i.width(),
            Self::Rgb(i) => i.width(),
        }
    }

    pub fn height(&self) -> u32 {
        match self {
            Self::Gray(i) => i.height(),
            Self::Rgb(i) => i.height(),
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width(), self.height())
    }

    pub fn bytes(&self) -> usize {
        match self {
            Self::Gray(i) => i.as_raw().len(),
            Self::Rgb(i) => i.as_raw().len(),
        }
    }

    pub fn rotate90(&self) -> Self {
        match self {
            Self::Gray(i) => Self::Gray(image::imageops::rotate90(i)),
            Self::Rgb(i) => Self::Rgb(image::imageops::rotate90(i)),
        }
    }

    pub fn rotate270(&self) -> Self {
        match self {
            Self::Gray(i) => Self::Gray(image::imageops::rotate270(i)),
            Self::Rgb(i) => Self::Rgb(image::imageops::rotate270(i)),
        }
    }

    pub fn blit(&self, canvas: &mut Canvas, rect: Rect) {
        match self {
            Self::Gray(i) => canvas.blit_gray_picture(rect, i.as_raw(), i.width() as usize),
            Self::Rgb(i) => canvas.blit_rgb_picture(rect, i.as_raw(), i.width() as usize),
        }
    }

    fn write_to_png(&self, out: &mut Cursor<Vec<u8>>) -> Result<()> {
        use image::codecs::png::{CompressionType, FilterType, PngEncoder};
        // Adaptive filters: one fixed filter (Sub) encodes about 30% faster,
        // but real covers grow 12-13%, and resizing is most of the cost anyway.
        let encoder = PngEncoder::new_with_quality(out, CompressionType::Fast, FilterType::Adaptive);
        match self {
            Self::Gray(i) => i.write_with_encoder(encoder)?,
            Self::Rgb(i) => i.write_with_encoder(encoder)?,
        }
        Ok(())
    }
}

/// External cover file stamp for Markdown books with a `cover:` frontmatter
/// path, so replacing or removing the cover image invalidates the cache key.
fn external_cover_stamp(book: &Book) -> Option<Stamp> {
    if BookFormat::from_path(&book.path) != Some(BookFormat::Markdown) {
        return None;
    }
    let cover_ref = book.metadata.cover.as_deref()?;
    let cover_path = crate::markdown::resolve_cover_path(&book.path, cover_ref).ok()?;
    let meta = std::fs::metadata(&cover_path).ok()?;
    super::worker::stamp(&meta).ok()
}

/// Cache key for `book` in `color` mode and `stretch` framing. `Gray8` with
/// `stretch == false` keeps the original hash so existing monochrome caches
/// stay valid; `Color32` and `stretch` hash distinct keys so switching presets
/// or cover framing never mixes thumbnails.
pub fn key(book: &Book, color: ColorMode, stretch: bool) -> String {
    let external = external_cover_stamp(book);
    let value = match (color, stretch, external) {
        (ColorMode::Gray8, false, None) => serde_json::to_vec(&(VERSION, &book.id, &book.stamp)),
        (ColorMode::Color32, false, None) => serde_json::to_vec(&(VERSION, "color", &book.id, &book.stamp)),
        (ColorMode::Gray8, false, Some(cover_stamp)) => {
            serde_json::to_vec(&(VERSION, &book.id, &book.stamp, cover_stamp))
        }
        (ColorMode::Color32, false, Some(cover_stamp)) => {
            serde_json::to_vec(&(VERSION, "color", &book.id, &book.stamp, cover_stamp))
        }
        (ColorMode::Gray8, true, None) => serde_json::to_vec(&(VERSION, "stretch", &book.id, &book.stamp)),
        (ColorMode::Color32, true, None) => serde_json::to_vec(&(VERSION, "color", "stretch", &book.id, &book.stamp)),
        (ColorMode::Gray8, true, Some(cover_stamp)) => {
            serde_json::to_vec(&(VERSION, "stretch", &book.id, &book.stamp, cover_stamp))
        }
        (ColorMode::Color32, true, Some(cover_stamp)) => {
            serde_json::to_vec(&(VERSION, "color", "stretch", &book.id, &book.stamp, cover_stamp))
        }
    }
    .expect("serializable cover key");
    format!("{:x}", Sha256::digest(value))
}
fn limits(width: u32, height: u32, alloc: u64) -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(alloc);
    limits
}
fn read_cache_limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "cover cache too large");
    Ok(bytes)
}
fn read_cache(path: &Path) -> Result<Vec<u8>> {
    read_cache_limited(path, CACHE_LIMIT)
}
fn decode(bytes: Vec<u8>, width: u32, height: u32, color: ColorMode) -> Result<CoverImage> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let bpp = match color {
        ColorMode::Gray8 => 1u64,
        ColorMode::Color32 => 4u64,
    };
    let min_alloc = match color {
        ColorMode::Gray8 => 2 * 1024 * 1024,
        ColorMode::Color32 => 4 * 1024 * 1024,
    };
    let alloc = (width as u64 * height as u64 * bpp * 2).max(min_alloc);
    reader.limits(limits(width, height, alloc));
    let image = reader.decode()?;
    ensure!(image.width() == width && image.height() == height, "invalid thumbnail size");
    Ok(match color {
        ColorMode::Gray8 => CoverImage::Gray(image.into_luma8()),
        ColorMode::Color32 => CoverImage::Rgb(image.into_rgb8()),
    })
}
pub fn load(path: &Path, color: ColorMode) -> Result<CoverImage> {
    decode(read_cache(path)?, WIDTH, HEIGHT, color)
}
fn load_small_file(path: &Path, color: ColorMode) -> Result<CoverImage> {
    decode(read_cache(path)?, SMALL_WIDTH, SMALL_HEIGHT, color)
}
pub(crate) fn is_not_found(e: &anyhow::Error) -> bool {
    e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}
/// The small thumbnail for a preview slot. While the worker hasn't written it
/// yet, the full thumbnail stands in, so nothing waits on the backfill; the
/// caller resizes either to its slot. A small file that exists but doesn't
/// decode is an error, and the caller asks for a repair as for a full one.
pub fn load_small(store: &Store, key: &str) -> Result<CoverImage> {
    let color = store.color_mode();
    match load_small_file(&store.small_cover_path(key), color) {
        Err(e) if is_not_found(&e) => load(&store.cover_path(key), color),
        result => result,
    }
}
/// Loads the thumbnail stored at tile size `width × height`, if the library
/// worker has written it. `Ok(None)` while it hasn't, so the caller resizes
/// a larger one instead; a file that exists but doesn't decode is an error,
/// and the caller asks for a repair as for a full one.
pub fn load_tile(store: &Store, key: &str, width: u32, height: u32) -> Result<Option<CoverImage>> {
    let color = store.color_mode();
    match read_cache(&store.tile_cover_path(key, width, height)) {
        Err(e) if is_not_found(&e) => Ok(None),
        result => result.and_then(|bytes| decode(bytes, width, height, color)).map(Some),
    }
}
/// Whether `size` gets tile thumbnails: larger than the small thumbnail,
/// which decodes cheaply enough, and not the full size itself.
pub fn tile_size(size: (u32, u32)) -> bool {
    (size.0 > SMALL_WIDTH || size.1 > SMALL_HEIGHT) && size != (WIDTH, HEIGHT) && size.0 <= 4096 && size.1 <= 4096
}
/// Whether a Continue reading slot exceeds the standard `288 × 432` thumbnail
/// and benefits from a full-resolution hero cover.
pub fn needs_hero(width: u32, height: u32) -> bool {
    (width > WIDTH || height > HEIGHT) && width > 0 && height > 0 && width <= 4096 && height <= 4096
}
/// Loads Home's cached high-resolution hero cover for `key` at `width × height`.
/// `Ok(None)` when absent; a corrupt file returns an error so the caller falls
/// back to the standard thumbnail and asks the worker to regenerate it.
pub fn load_hero(store: &Store, key: &str, width: u32, height: u32) -> Result<Option<CoverImage>> {
    if !needs_hero(width, height) {
        return Ok(None);
    }
    let color = store.color_mode();
    match read_cache_limited(&store.hero_cover_path(key, width, height), HERO_CACHE_LIMIT) {
        Err(e) if is_not_found(&e) => Ok(None),
        result => result.and_then(|bytes| decode(bytes, width, height, color)).map(Some),
    }
}
/// Extracts and caches a high-resolution hero cover for `book` at `width × height`,
/// using the same framing as the library thumbnail so upgrading sharpens in
/// place without shifting. Drops stale hero files from earlier books and keeps
/// at most [`HERO_KEEP`] sizes for the current key.
pub fn generate_hero(book: &Book, store: &Store, width: u32, height: u32, stretch: bool) -> Result<bool> {
    if !needs_hero(width, height) {
        return Ok(false);
    }
    let color = store.color_mode();
    let key = key(book, color, stretch);
    let path = store.hero_cover_path(&key, width, height);
    if has_png(&path, width, height) {
        return Ok(true);
    }
    let image = render_cover(book, width, height, 255, color, Frame::stretch(stretch))?;
    write_png(&path, &image)?;
    prune_hero_dir(&store.hero_cover_dir(), &key, &path);
    Ok(true)
}
fn prune_hero_dir(dir: &Path, key: &str, kept_path: &Path) {
    let prefix = format!("{key}-");
    let mut same_key = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path == kept_path {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix) && name.ends_with(".png") {
            let modified = entry.metadata().and_then(|m| m.modified()).ok();
            same_key.push((modified, path));
        } else if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing stale hero cover {}: {e}", path.display());
        }
    }
    same_key.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, path) in same_key.into_iter().skip(HERO_KEEP.saturating_sub(1)) {
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing excess hero cover {}: {e}", path.display());
        }
    }
}
/// The size an `iw × ih` image scales to so it just covers a `w × h` slot.
pub fn fill_size(iw: u32, ih: u32, w: u32, h: u32) -> (u32, u32) {
    let (iw, ih) = (iw.max(1) as u64, ih.max(1) as u64);
    let (w, h) = (w as u64, h as u64);
    let (sw, sh) = if w * ih >= h * iw { (w, (ih * w).div_ceil(iw)) } else { ((iw * h).div_ceil(ih), h) };
    (sw as u32, sh as u32)
}
/// The centred source size inside `iw × ih` that covers a `w × h` box's aspect
/// ratio, so filling an extreme strip crops before scaling instead of
/// allocating a huge intermediate buffer.
pub(super) fn fill_crop(iw: u32, ih: u32, w: u32, h: u32) -> (u32, u32) {
    let (iw, ih) = (iw.max(1) as u64, ih.max(1) as u64);
    let (w, h) = (w.max(1) as u64, h.max(1) as u64);
    if iw * h > w * ih {
        ((ih * w).div_ceil(h).clamp(1, iw) as u32, ih as u32)
    } else if iw * h < w * ih {
        (iw as u32, (iw * h).div_ceil(w).clamp(1, ih) as u32)
    } else {
        (iw as u32, ih as u32)
    }
}
/// A thumbnail scaled until it covers a `w × h` slot, cropped centred across
/// and from the top down, where titles usually sit. Cover-shaped slots lose at
/// most a rounding pixel. Made on the library thread, so it uses the
/// smoother Triangle filter.
pub fn tile(full: &CoverImage, w: u32, h: u32) -> CoverImage {
    let (sw, sh) = fill_size(full.width(), full.height(), w, h);
    crop(resize(full, sw, sh), w, h)
}
/// The `w × h` part of an image scaled by `fill_size`: centred across, from
/// the top down.
pub fn crop(scaled: CoverImage, w: u32, h: u32) -> CoverImage {
    if scaled.dimensions() == (w, h) {
        return scaled;
    }
    let x = (scaled.width() - w) / 2;
    match scaled {
        CoverImage::Gray(img) => CoverImage::Gray(image::imageops::crop_imm(&img, x, 0, w, h).to_image()),
        CoverImage::Rgb(img) => CoverImage::Rgb(image::imageops::crop_imm(&img, x, 0, w, h).to_image()),
    }
}
/// `image` scaled to `w × h` with the Triangle filter of
/// `image::imageops::resize` (bilinear, widened to the scale when
/// shrinking), in fixed point: within a level of it and several times faster.
pub fn resize(image: &CoverImage, w: u32, h: u32) -> CoverImage {
    let (iw, ih) = image.dimensions();
    resize_part(image, Rect::new(0, 0, iw as i32, ih as i32), w, h)
}
/// `resize` of the `part` of `image` (inside it), read in place.
pub fn resize_part(image: &CoverImage, part: Rect, w: u32, h: u32) -> CoverImage {
    let (x, y, pw, ph) = (part.x as usize, part.y as usize, part.w as u32, part.h as u32);
    let iw = image.width() as usize;
    match image {
        CoverImage::Gray(img) => {
            let src = &img.as_raw()[y * iw + x..];
            CoverImage::Gray(GrayImage::from_raw(w, h, resample::<1>(src, iw, pw, ph, w, h)).expect("sized"))
        }
        CoverImage::Rgb(img) => {
            let src = &img.as_raw()[(y * iw + x) * 3..];
            CoverImage::Rgb(RgbImage::from_raw(w, h, resample::<3>(src, iw * 3, pw, ph, w, h)).expect("sized"))
        }
    }
}
/// Fixed-point weights sum to this.
const ONE: i32 = 1 << 14;
/// Triangle taps from `from` pixels to `to`, as `image` places them: per
/// output pixel, its first input pixel and weights that sum to `ONE`.
fn taps(from: u32, to: u32) -> Vec<(usize, Vec<i32>)> {
    let ratio = from as f32 / to as f32;
    let scale = ratio.max(1.0);
    (0..to)
        .map(|out| {
            let center = (out as f32 + 0.5) * ratio;
            let left = ((center - scale).floor() as i64).clamp(0, from as i64 - 1);
            let right = ((center + scale).ceil() as i64).clamp(left + 1, from as i64);
            let weights: Vec<f32> =
                (left..right).map(|i| (1.0 - ((i as f32 - (center - 0.5)) / scale).abs()).max(0.0)).collect();
            let sum: f32 = weights.iter().sum();
            let mut fixed: Vec<i32> =
                weights.iter().map(|w| if sum > 0.0 { (w / sum * ONE as f32).round() as i32 } else { 0 }).collect();
            // The rounding remainder goes to the heaviest tap.
            let heaviest = (0..fixed.len()).max_by_key(|&i| fixed[i]).unwrap_or(0);
            fixed[heaviest] += ONE - fixed.iter().sum::<i32>();
            (left as usize, fixed)
        })
        .collect()
}
/// Resamples `C`-channel 8-bit pixels, `sw × sh` from the start of `src`
/// with rows `src_stride` bytes apart: across each row into 16 bits (8
/// fractional), then down. Taps are non-negative, so sums stay in range.
fn resample<const C: usize>(src: &[u8], src_stride: usize, sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (across, down) = (taps(sw, dw), taps(sh, dh));
    let stride = dw as usize * C;
    let mut rows = vec![0u16; sh as usize * stride];
    let lines = (0..sh as usize).map(|r| &src[r * src_stride..][..sw as usize * C]);
    for (row, out) in lines.zip(rows.chunks_exact_mut(stride)) {
        for ((start, weights), px) in across.iter().zip(out.as_chunks_mut::<C>().0) {
            let mut sum = [0i32; C];
            for (s, &w) in row[start * C..].as_chunks::<C>().0.iter().zip(weights) {
                for c in 0..C {
                    sum[c] += s[c] as i32 * w;
                }
            }
            for c in 0..C {
                px[c] = ((sum[c] + (1 << 5)) >> 6) as u16;
            }
        }
    }
    let mut out = vec![0u8; dh as usize * stride];
    let mut sum = vec![0i32; stride];
    for ((start, weights), line) in down.iter().zip(out.chunks_exact_mut(stride)) {
        sum.fill(0);
        for (k, &w) in weights.iter().enumerate() {
            for (s, &v) in sum.iter_mut().zip(&rows[(start + k) * stride..][..stride]) {
                *s += v as i32 * w;
            }
        }
        for (o, &s) in line.iter_mut().zip(&sum) {
            *o = ((s + (1 << 21)) >> 22).min(255) as u8;
        }
    }
    out
}
/// `resample` for RGBA pixels, which only sleep pictures have.
pub(super) fn resample_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    resample::<4>(src, sw as usize * 4, sw, sh, dw, dh)
}
/// `resample` for gray+alpha pixels interleaved, for the same reason.
pub(super) fn resample_gray_alpha(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    resample::<2>(src, sw as usize * 2, sw, sh, dw, dh)
}
/// The small thumbnail: half of each side, each pixel the rounded mean of
/// the 2 × 2 it covers.
fn shrink(full: &CoverImage) -> CoverImage {
    debug_assert_eq!(full.dimensions(), (WIDTH, HEIGHT));
    fn halve<const C: usize>(src: &[u8]) -> Vec<u8> {
        let stride = WIDTH as usize * C;
        let mut out = Vec::with_capacity(src.len() / 4);
        for rows in src.chunks_exact(2 * stride) {
            let (a, b) = rows.split_at(stride);
            for (a, b) in a.chunks_exact(2 * C).zip(b.chunks_exact(2 * C)) {
                for c in 0..C {
                    let sum = a[c] as u16 + a[C + c] as u16 + b[c] as u16 + b[C + c] as u16;
                    out.push(((sum + 2) >> 2) as u8);
                }
            }
        }
        out
    }
    match full {
        CoverImage::Gray(img) => {
            CoverImage::Gray(GrayImage::from_raw(SMALL_WIDTH, SMALL_HEIGHT, halve::<1>(img.as_raw())).expect("sized"))
        }
        CoverImage::Rgb(img) => {
            CoverImage::Rgb(RgbImage::from_raw(SMALL_WIDTH, SMALL_HEIGHT, halve::<3>(img.as_raw())).expect("sized"))
        }
    }
}
/// The tile sizes to keep, most recently drawn first.
pub fn tile_sizes(store: &Store) -> Vec<(u32, u32)> {
    let sizes: Vec<(u32, u32)> = std::fs::read(store.tile_sizes_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    sizes.into_iter().filter(|&s| tile_size(s) && seen.insert(s)).take(TILE_SIZES).collect()
}
pub fn save_tile_sizes(store: &Store, sizes: &[(u32, u32)]) -> Result<()> {
    std::fs::create_dir_all(store.tile_sizes_path().parent().unwrap())?;
    atomic_bytes(&store.tile_sizes_path(), &serde_json::to_vec(sizes)?)
}
/// `path`, with its shard folder made, for tests that write thumbnails.
#[cfg(test)]
pub fn in_shard(path: std::path::PathBuf) -> std::path::PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    path
}
/// The entries of every shard folder under `covers/`.
fn shard_entries(store: &Store) -> impl Iterator<Item = std::fs::DirEntry> {
    let shards = std::fs::read_dir(store.covers_dir()).into_iter().flatten().flatten();
    let shards = shards.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    shards.flat_map(|shard| std::fs::read_dir(shard.path()).into_iter().flatten().flatten())
}
/// The cover key a thumbnail is named for: `<key>.png`, `<key>-s.png` or
/// `<key>-WxH.png`.
fn thumbnail_key(name: &str) -> Option<&str> {
    name.strip_suffix(".png").and_then(|stem| stem.split('-').next()).filter(|key| !key.is_empty())
}
/// Deletes every book's tile thumbnail of `size`.
pub fn remove_tile_size(store: &Store, size: (u32, u32)) {
    let suffix = format!("-{}x{}.png", size.0, size.1);
    for entry in shard_entries(store) {
        if entry.file_name().to_str().is_some_and(|name| name.ends_with(&suffix))
            && let Err(e) = std::fs::remove_file(entry.path())
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing an unused cover size: {e}");
        }
    }
}
pub(crate) fn encode_png(image: &CoverImage) -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to_png(&mut bytes)?;
    Ok(bytes.into_inner())
}
fn push_png(batch: &mut Vec<(String, Vec<u8>)>, path: &Path, image: &CoverImage) -> Result<()> {
    let name = path.file_name().context("thumbnail has no file name")?.to_string_lossy().into_owned();
    batch.push((name, encode_png(image)?));
    Ok(())
}
/// Writes a book's thumbnails into its shard folder with one data sync.
fn write_png_batch(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<()> {
    if let (_, Some((_, err))) = atomic_batch(dir, files) {
        return Err(err);
    }
    Ok(())
}
/// Writes a thumbnail; `atomic_bytes` makes its shard folder the first time.
pub(super) fn write_png(path: &Path, image: &CoverImage) -> Result<()> {
    atomic_bytes(path, &encode_png(image)?)
}
/// Tidies `covers/` once at worker startup, before any cover writes begin:
/// removes temp files left by interrupted writes (`*.tmp`, and legacy
/// `*.json.tmp`) in it and its shards, and moves thumbnails from before
/// sharding, flat in `covers/`, into their shards. The move is one-off, and
/// one interrupted finishes on the next start. Returns the resulting shard
/// listing (after moves, without removed `.tmp` files) for the first cover
/// pass to reuse.
pub fn sweep(store: &Store) -> Listing {
    let remove = |path: &Path| {
        if let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing interrupted cover temp file: {e}");
        }
    };
    let (mut moved, mut failed) = (0, 0);
    for entry in std::fs::read_dir(store.covers_dir()).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if name.ends_with(".tmp") {
            remove(&entry.path());
        } else if let Some(key) = thumbnail_key(name) {
            let shard = store.cover_shard(key);
            match std::fs::create_dir_all(&shard).and_then(|()| std::fs::rename(entry.path(), shard.join(name))) {
                Ok(()) => moved += 1,
                Err(e) => {
                    failed += 1;
                    log::warn!("moving {name} into its cover shard: {e}");
                }
            }
        }
    }
    if moved + failed > 0 {
        log::info!("covers: moved {moved} thumbnails into shards, {failed} failed");
    }
    let mut files = std::collections::HashSet::new();
    for entry in shard_entries(store) {
        if entry.file_name().to_str().is_some_and(|name| name.ends_with(".tmp")) {
            remove(&entry.path());
        } else if entry.file_type().is_ok_and(|t| t.is_file()) {
            files.insert(entry.file_name());
        }
    }
    for entry in std::fs::read_dir(store.hero_cover_dir()).into_iter().flatten().flatten() {
        if entry.file_name().to_str().is_some_and(|name| name.ends_with(".tmp")) {
            remove(&entry.path());
        }
    }
    Listing(files)
}
/// Deletes the thumbnails `listed` has of keys not in `keep`: left by a
/// crash between writing a new cover and forgetting the old one, a color
/// preset switch, or books removed by another app. Call after a whole
/// cover pass, when `keep` holds every book's current key.
pub fn sweep_orphans(store: &Store, listed: &Listing, keep: &std::collections::HashSet<String>) {
    let mut removed = 0;
    for name in &listed.0 {
        let Some(key) = name.to_str().and_then(thumbnail_key) else { continue };
        if keep.contains(key) {
            continue;
        }
        match std::fs::remove_file(store.cover_shard(key).join(name)) {
            Ok(()) => removed += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("removing an orphaned cover: {e}"),
        }
    }
    if removed > 0 {
        log::info!("covers: removed {removed} orphaned thumbnails");
    }
}
/// Deletes the cached thumbnails of a cover key: full, small and tiles.
pub fn remove(store: &Store, key: &str, sizes: &[(u32, u32)]) {
    let tiles = sizes.iter().map(|&(w, h)| store.tile_cover_path(key, w, h));
    for path in [store.cover_path(key), store.small_cover_path(key)].into_iter().chain(tiles) {
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing deleted cover: {e}");
        }
    }
}
/// The largest cover side and area decoded: print-resolution covers run to
/// about 16 MP, decoded whole on the library thread (64 MiB as RGBA).
const COVER_SIDE: u32 = 6144;
const COVER_PIXELS: u64 = 16 * 1024 * 1024;

/// A fetched cover's bytes (a catalogue server's image, say) as a
/// `width` × `height` [`CoverImage`] fitted on white, in `color`: the
/// same decode a book's cover gets, without reading a book. The caller
/// bounds the bytes and, for rasters, the pixel count first.
pub fn from_bytes(bytes: &[u8], width: u32, height: u32, color: ColorMode) -> Result<CoverImage> {
    let image = if bytes.windows(4).take(1024).any(|w| w == b"<svg") {
        svg(bytes, width, height, Frame::Fit)?
    } else {
        raster(bytes, width, height, Frame::Fit)?
    };
    Ok(composite(&image, width, height, 255, color))
}
/// `image` centred on a `width` × `height` field of `background` gray,
/// its alpha blended over it, in `color`. `image` must fit the field.
fn composite(image: &RgbaImage, width: u32, height: u32, background: u8, color: ColorMode) -> CoverImage {
    let dx = (width - image.width()) / 2;
    let dy = (height - image.height()) / 2;
    match color {
        ColorMode::Gray8 => {
            let mut gray = GrayImage::from_pixel(width, height, image::Luma([background]));
            for (x, y, p) in image.enumerate_pixels() {
                let a = p[3] as u32;
                let g = (luma(p[0], p[1], p[2]) as u32 * a + background as u32 * (255 - a) + 127) / 255;
                gray.put_pixel(dx + x, dy + y, image::Luma([g as u8]));
            }
            CoverImage::Gray(gray)
        }
        ColorMode::Color32 => {
            let mut rgb = RgbImage::from_pixel(width, height, image::Rgb([background, background, background]));
            for (x, y, p) in image.enumerate_pixels() {
                let a = p[3] as u32;
                let bg = background as u32 * (255 - a) + 127;
                let r = ((p[0] as u32 * a + bg) / 255) as u8;
                let g = ((p[1] as u32 * a + bg) / 255) as u8;
                let b = ((p[2] as u32 * a + bg) / 255) as u8;
                rgb.put_pixel(dx + x, dy + y, image::Rgb([r, g, b]));
            }
            CoverImage::Rgb(rgb)
        }
    }
}
/// A PNG, JPEG, WebP or GIF (its first frame) cover, framed by `frame` (Fill
/// crops the source to the box's aspect ratio before scaling, leaving any
/// rounding overflow to the caller) and turned upright by its EXIF orientation
/// (phone photos are stored sideways).
fn raster(bytes: &[u8], width: u32, height: u32, frame: Frame) -> Result<RgbaImage> {
    use image::ImageFormat::{Gif, Jpeg, Png, WebP};
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    ensure!(matches!(reader.format(), Some(Png | Jpeg | WebP | Gif)), "unsupported cover codec");
    reader.limits(limits(COVER_SIDE, COVER_SIDE, 4 * COVER_PIXELS));
    let mut decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    ensure!(
        w > 0 && h > 0 && w <= COVER_SIDE && h <= COVER_SIDE && w as u64 * h as u64 <= COVER_PIXELS,
        "cover dimensions too large"
    );
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let image = DynamicImage::from_decoder(decoder)?;
    let turned = matches!(
        orientation,
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
    );
    // Scale first, in the box as stored, then turn the small image.
    let (tw, th) = if turned { (height, width) } else { (width, height) };
    let mut image = match frame {
        Frame::Fit => image.thumbnail(tw, th),
        Frame::Stretch => image.thumbnail_exact(tw, th),
        Frame::Fill => {
            let (iw, ih) = (image.width(), image.height());
            let (cw, ch) = fill_crop(iw, ih, tw, th);
            let (fw, fh) = fill_size(cw, ch, tw, th);
            thumbnail_part(&image, ((iw - cw) / 2, (ih - ch) / 2, cw, ch), (fw, fh))
        }
    };
    image.apply_orientation(orientation);
    Ok(image.to_rgba8())
}
/// `thumbnail_exact` of the `(x, y, w, h)` part of `image`, read in place
/// instead of from a cropped copy of a full-size photo.
fn thumbnail_part(image: &DynamicImage, (x, y, w, h): (u32, u32, u32, u32), (tw, th): (u32, u32)) -> DynamicImage {
    use DynamicImage as D;
    use image::GenericImageView;
    macro_rules! in_place {
        ($($variant:ident),*) => {
            match image {
                $(D::$variant(img) => D::$variant(image::imageops::thumbnail(&*img.view(x, y, w, h), tw, th)),)*
                other => other.crop_imm(x, y, w, h).thumbnail_exact(tw, th),
            }
        };
    }
    in_place!(
        ImageLuma8,
        ImageLumaA8,
        ImageRgb8,
        ImageRgba8,
        ImageLuma16,
        ImageLumaA16,
        ImageRgb16,
        ImageRgba16,
        ImageRgb32F,
        ImageRgba32F
    )
}
fn svg(bytes: &[u8], width: u32, height: u32, frame: Frame) -> Result<RgbaImage> {
    ensure!(bytes.len() as u64 <= epub::XML_LIMIT, "SVG cover too large");
    epub::validate_svg(bytes)?;
    let options = resvg::usvg::Options {
        image_href_resolver: resvg::usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_data(bytes, &options)?;
    let size = tree.size();
    ensure!(size.width() <= 4096.0 && size.height() <= 4096.0, "SVG dimensions too large");
    let (sx, sy) = (width as f32 / size.width(), height as f32 / size.height());
    let transform = match frame {
        Frame::Stretch => tiny_skia::Transform::from_scale(sx, sy),
        Frame::Fit => tiny_skia::Transform::from_scale(sx.min(sy), sx.min(sy)),
        // Drawn straight into the box, the overflow cut off centred.
        Frame::Fill => {
            let s = sx.max(sy);
            let (dx, dy) = ((width as f32 - size.width() * s) / 2.0, (height as f32 - size.height() * s) / 2.0);
            tiny_skia::Transform::from_row(s, 0.0, 0.0, s, dx, dy)
        }
    };
    let (w, h) = match frame {
        Frame::Fit => (
            (size.width() * transform.sx).round().clamp(1.0, width as f32) as u32,
            (size.height() * transform.sy).round().clamp(1.0, height as f32) as u32,
        ),
        Frame::Stretch | Frame::Fill => (width, height),
    };
    let mut pixmap = tiny_skia::Pixmap::new(w, h).context("allocate SVG thumbnail")?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // tiny-skia stores premultiplied pixels; unpremultiply before compositing below.
    let mut image = RgbaImage::new(w, h);
    for (out, p) in image.pixels_mut().zip(pixmap.pixels()) {
        let p = p.demultiply();
        *out = image::Rgba([p.red(), p.green(), p.blue(), p.alpha()]);
    }
    Ok(image)
}
fn read_bounded_image(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    ensure!(file.metadata()?.len() <= limit, "cover image exceeds {limit} bytes");
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "cover image exceeds {limit} bytes");
    Ok(bytes)
}

/// How a cover meets its box's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// The whole cover, centred on the background.
    Fit,
    /// Stretched to the box's shape.
    Stretch,
    /// Scaled to cover the box and cropped centred.
    Fill,
}

impl Frame {
    fn stretch(stretch: bool) -> Self {
        if stretch { Self::Stretch } else { Self::Fit }
    }
}

/// The cover at `width` x `height`: fitted and centred on a `background`
/// gray, or filling it and cropped centred when `fill` is true.
fn sleep_cover(
    book: &Book,
    width: u32,
    height: u32,
    background: u8,
    color: ColorMode,
    fill: bool,
) -> Result<CoverImage> {
    render_cover(book, width, height, background, color, if fill { Frame::Fill } else { Frame::Fit })
}

/// The prepared sleep cover for a thumbnail `key`, panel size, framing and
/// baked background. Black keeps the name covers had before the background
/// choice, so every cached black cover is found where it was; White gets a
/// `white` suffix, and the caches never collide.
pub fn sleep_path(
    store: &Store,
    key: &str,
    width: u32,
    height: u32,
    fill: bool,
    background: SleepBackground,
) -> PathBuf {
    let fit = if fill { "fill" } else { "fit" };
    let suffix = if background == SleepBackground::White { "-white" } else { "" };
    store.sleep_cache_dir().join("covers").join(format!("{key}-{width}x{height}-{fit}{suffix}.png"))
}

/// Reads a prepared sleep cover. Source books are never opened here.
pub fn load_sleep(path: &Path, width: u32, height: u32, color: ColorMode) -> Result<CoverImage> {
    Ok(super::sleep::load(path, width, height, color)?.image)
}

/// Whether `path` is a PNG of `width` × `height`, from its header alone
/// (no pixels decoded): `write_png` is atomic, so a complete header means a
/// complete file.
fn has_png(path: &Path, width: u32, height: u32) -> bool {
    let Ok(file) = std::fs::File::open(path) else { return false };
    ImageReader::with_format(std::io::BufReader::new(file), image::ImageFormat::Png)
        .into_dimensions()
        .is_ok_and(|dims| dims == (width, height))
}

/// Prepares a book's sleep cover on the library worker. The key is computed
/// before the metadata fallback, matching what the screen's index holds.
/// An existing PNG at the panel size is reused; a missing or invalid one is
/// replaced. Returns whether a new PNG was rendered and written.
pub fn prepare_sleep(
    book: &Book,
    store: &Store,
    width: u32,
    height: u32,
    fill: bool,
    background: SleepBackground,
) -> Result<bool> {
    ensure!(width > 0 && height > 0, "sleep cover has no panel size");
    let color = store.color_mode();
    let key = key(book, color, false);
    let path = sleep_path(store, &key, width, height, fill, background);
    if has_png(&path, width, height) {
        prune_sleep(&path);
        return Ok(false);
    }
    let mut source = book.clone();
    if source.metadata.cover.is_none()
        && let Ok(metadata) = super::read_metadata(&source.path)
    {
        source.metadata = metadata;
    }
    // Covers bake their bars: White is 255, Black (and a hand-edited
    // Transparent normalize already mapped) is today's 0.
    let gray = if background == SleepBackground::White { 255 } else { 0 };
    let image = sleep_cover(&source, width, height, gray, color, fill)?;
    write_png(&path, &image)?;
    prune_sleep(&path);
    Ok(true)
}

/// Only a few opened books need a screen-sized sleep cover. Keep the one just
/// prepared and the seven most recently prepared others, including the other
/// fit and background: fit × background is four files per book, so eight
/// keeps about two books' worth of every combination.
fn prune_sleep(kept: &Path) {
    const KEEP: usize = 8;
    let Some(dir) = kept.parent() else { return };
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let path = entry.path();
        if path == kept {
            continue;
        }
        if path.extension().is_some_and(|ext| ext == "tmp") {
            if let Err(e) = std::fs::remove_file(&path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                log::warn!("removing an interrupted sleep cover {}: {e}", path.display());
            }
            continue;
        }
        let modified = entry.metadata().and_then(|m| m.modified()).ok();
        files.push((modified, path));
    }
    files.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    for (_, path) in files.into_iter().skip(KEEP - 1) {
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("removing an old sleep cover {}: {e}", path.display());
        }
    }
}

/// Renders the book's cover into `width` x `height` on `background` gray,
/// framed by `frame`.
fn render_cover(
    book: &Book,
    width: u32,
    height: u32,
    background: u8,
    color: ColorMode,
    frame: Frame,
) -> Result<CoverImage> {
    let cover = book.metadata.cover.as_ref().context("no cover")?;
    let bytes = match BookFormat::from_path(&book.path) {
        Some(BookFormat::Epub) => Some(epub::entry(&mut epub::open(&book.path)?, cover, epub::IMAGE_LIMIT)?),
        Some(BookFormat::Markdown) => {
            let cover_path = crate::markdown::resolve_cover_path(&book.path, cover)?;
            Some(read_bounded_image(&cover_path, epub::IMAGE_LIMIT)?)
        }
        Some(BookFormat::Fb2) => Some(fb2::cover(&book.path, cover, epub::IMAGE_LIMIT)?),
        Some(BookFormat::Pdf | BookFormat::Comic) => None,
        Some(BookFormat::Text) | None => anyhow::bail!("unsupported book format"),
    };
    let image = match bytes {
        // A PDF's or comic's page 1, drawn to fit or fill (and stretched when asked).
        None => {
            let (w, h, px) = crate::document::pdf::cover(&book.path, width, height, frame == Frame::Fill)?;
            if frame == Frame::Stretch && (w, h) != (width, height) {
                let px = resample_rgba(&px, w, h, width, height);
                RgbaImage::from_raw(width, height, px).context("page cover size")?
            } else {
                RgbaImage::from_raw(w, h, px).context("page cover size")?
            }
        }
        Some(bytes) if cover.rsplit('.').next().is_some_and(|s| s.eq_ignore_ascii_case("svg")) => {
            svg(&bytes, width, height, frame)?
        }
        Some(bytes) => raster(&bytes, width, height, frame)?,
    };
    // Fill's overflow, cut off centred.
    let image = if image.width() > width || image.height() > height {
        let (w, h) = (image.width().min(width), image.height().min(height));
        image::imageops::crop_imm(&image, (image.width() - w) / 2, (image.height() - h) / 2, w, h).to_image()
    } else {
        image
    };
    Ok(composite(&image, width, height, background, color))
}

/// The names of the files in the `covers/` shards, listed once for a pass
/// of [`generate`]. FAT has no directory index: a stat per file would scan
/// the directory each time, several times per book. A name's key picks its
/// shard, so names are unique across them. Files written or removed since
/// only cost a needless backfill or a visible failure's repair.
#[derive(Default)]
pub struct Listing(std::collections::HashSet<std::ffi::OsString>);
impl Listing {
    pub fn of(store: &Store) -> Self {
        let files = shard_entries(store).filter(|e| e.file_type().is_ok_and(|t| t.is_file()));
        Self(files.map(|e| e.file_name()).collect())
    }
    /// Lists only the single shard folder that holds `key`'s thumbnails.
    pub fn of_shard(store: &Store, key: &str) -> Self {
        let files = std::fs::read_dir(store.cover_shard(key))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()));
        Self(files.map(|e| e.file_name()).collect())
    }
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.0.len()
    }
    pub fn has_name(&self, name: &str) -> bool {
        self.0.contains(std::ffi::OsStr::new(name))
    }
    #[cfg(test)]
    fn has(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|name| self.0.contains(name))
    }
}

/// Reuses current cache files that `listed` has, without reading them. The
/// key includes the source stamp and color mode, so a changed book or preset
/// switch never matches an old entry. Missing small and tile thumbnails (one
/// per `sizes` entry) are made from the full one, without reading the book.
/// Visible-load failures go through [`repair`], which decodes the files. Cache
/// I/O failures are surfaced; absent/unsupported source art is a normal fallback.
pub fn generate(book: &Book, store: &Store, sizes: &[(u32, u32)], listed: &Listing, stretch: bool) -> Result<Cover> {
    let color = store.color_mode();
    let key = key(book, color, stretch);
    if matches!(&book.cover, Cover::Unavailable(old) if *old == unavailable(&key)) {
        return Ok(book.cover.clone());
    }
    if matches!(&book.cover, Cover::Ready(old) if old == &key) {
        use std::fmt::Write;
        let mut name = String::with_capacity(key.len() + 20);
        let _ = write!(name, "{key}.png");
        if listed.has_name(&name) {
            name.truncate(key.len());
            name.push_str("-s.png");
            let small = !listed.has_name(&name);
            let mut tiles = Vec::new();
            for &(w, h) in sizes {
                name.truncate(key.len());
                let _ = write!(name, "-{w}x{h}.png");
                if !listed.has_name(&name) {
                    tiles.push((w, h));
                }
            }
            if !small && tiles.is_empty() {
                return Ok(book.cover.clone());
            }
            if let Ok(full) = load(&store.cover_path(&key), color) {
                let mut batch = Vec::with_capacity(usize::from(small) + tiles.len());
                if small {
                    push_png(&mut batch, &store.small_cover_path(&key), &shrink(&full))?;
                }
                for (w, h) in tiles {
                    push_png(&mut batch, &store.tile_cover_path(&key, w, h), &tile(&full, w, h))?;
                }
                write_png_batch(&store.cover_shard(&key), &batch)?;
                return Ok(book.cover.clone());
            }
        }
    }
    repair_with_key(book, store, sizes, color, key, stretch)
}
/// The key a cover without art is remembered by: `key` and the decoders'
/// generation, so art an older Verso couldn't decode (WebP, GIF, over 6 MP)
/// is tried again once.
fn unavailable(key: &str) -> String {
    format!("{key}-2")
}
/// Whether a cover failed on an I/O error that may pass. A missing file,
/// damaged contents and a short read are lasting: they mean no art.
fn transient(e: &anyhow::Error) -> bool {
    use std::io::ErrorKind::{InvalidData, InvalidInput, NotFound, UnexpectedEof, Unsupported};
    e.chain()
        .filter_map(|c| c.downcast_ref::<std::io::Error>())
        .any(|e| !matches!(e.kind(), NotFound | InvalidData | InvalidInput | UnexpectedEof | Unsupported))
}
fn cached(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= CACHE_LIMIT)
}
/// Decodes the cached thumbnails and regenerates what is invalid: the small
/// and tile ones from the full one, and all from the source when the full one fails.
pub fn repair(book: &Book, store: &Store, sizes: &[(u32, u32)], stretch: bool) -> Result<Cover> {
    let color = store.color_mode();
    let key = key(book, color, stretch);
    repair_with_key(book, store, sizes, color, key, stretch)
}
fn repair_with_key(
    book: &Book,
    store: &Store,
    sizes: &[(u32, u32)],
    color: ColorMode,
    key: String,
    stretch: bool,
) -> Result<Cover> {
    if matches!(&book.cover, Cover::Unavailable(old) if *old == unavailable(&key)) {
        return Ok(book.cover.clone());
    }
    let shard = store.cover_shard(&key);
    let (path, small) = (store.cover_path(&key), store.small_cover_path(&key));
    if let Ok(full) = load(&path, color) {
        let mut batch = Vec::new();
        if load_small_file(&small, color).is_err() {
            push_png(&mut batch, &small, &shrink(&full))?;
        }
        for &(w, h) in sizes {
            if !matches!(load_tile(store, &key, w, h), Ok(Some(_))) {
                push_png(&mut batch, &store.tile_cover_path(&key, w, h), &tile(&full, w, h))?;
            }
        }
        write_png_batch(&shard, &batch)?;
        return Ok(Cover::Ready(key));
    }
    let image = match render_cover(book, WIDTH, HEIGHT, 255, color, Frame::stretch(stretch)) {
        Ok(image) => image,
        // A read that may pass (an EIO from a reconnecting share) stays
        // pending for the next pass rather than being remembered as no art.
        Err(e) if transient(&e) => return Err(e.context(format!("reading {}", book.path.display()))),
        Err(e) => {
            log::debug!("title cover for {}: {e:#}", book.path.display());
            return Ok(Cover::Unavailable(unavailable(&key)));
        }
    };
    let mut batch = Vec::with_capacity(2 + sizes.len());
    push_png(&mut batch, &path, &image)?;
    push_png(&mut batch, &small, &shrink(&image))?;
    for &(w, h) in sizes {
        push_png(&mut batch, &store.tile_cover_path(&key, w, h), &tile(&image, w, h))?;
    }
    write_png_batch(&shard, &batch)?;
    Ok(Cover::Ready(key))
}

/// Explicit opt-in diagnostic (`VERSO_COVER_BENCH=1`): the cost of a full and a
/// small thumbnail from file open to an image resized for a preview slot, over
/// the cached covers. Small files are made in a scratch folder next to the
/// cache and removed afterwards. Page-cache drops are advisory, so "cold" is
/// only as cold as the filesystem allows. Emits aggregate numbers only.
pub fn benchmark(store: &Store, index: &LibraryIndex) -> serde_json::Value {
    use std::time::Instant;
    const SAMPLE: usize = 200;
    const SLOT: (u32, u32) = (140, 210);
    fn percentile(values: &[f64], p: usize) -> f64 {
        let mut values = values.to_vec();
        values.sort_by(f64::total_cmp);
        values.get((values.len() * p).div_ceil(100).saturating_sub(1)).copied().unwrap_or(0.0)
    }
    #[cfg(target_os = "linux")]
    fn drop_cached(path: &Path) {
        if let Ok(file) = std::fs::File::open(path) {
            use std::os::fd::AsRawFd;
            // SAFETY: a valid open descriptor; the call only advises the kernel.
            unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        }
    }
    /// Open + read, then decode, then total ms to a slot-sized image.
    fn time(path: &Path, width: u32, height: u32, color: ColorMode) -> Option<(f64, f64, f64, f64)> {
        let started = Instant::now();
        let bytes = read_cache(path).ok()?;
        let read = started.elapsed().as_secs_f64() * 1000.0;
        let image = decode(bytes, width, height, color).ok()?;
        let decoded = started.elapsed().as_secs_f64() * 1000.0;
        std::hint::black_box(resize(&image, SLOT.0, SLOT.1));
        let total = started.elapsed().as_secs_f64() * 1000.0;
        let fast = Instant::now();
        match &image {
            CoverImage::Gray(img) => {
                std::hint::black_box(image::imageops::thumbnail(img, SLOT.0, SLOT.1));
            }
            CoverImage::Rgb(img) => {
                std::hint::black_box(image::imageops::thumbnail(img, SLOT.0, SLOT.1));
            }
        }
        Some((read, decoded - read, total, decoded + fast.elapsed().as_secs_f64() * 1000.0))
    }
    fn summary(times: &[(f64, f64, f64, f64)]) -> serde_json::Value {
        let fast: Vec<_> = times.iter().map(|t| t.3).collect();
        let read: Vec<_> = times.iter().map(|t| t.0).collect();
        let decode: Vec<_> = times.iter().map(|t| t.1).collect();
        let total: Vec<_> = times.iter().map(|t| t.2).collect();
        serde_json::json!({
            "n": times.len(),
            "read_p50_ms": percentile(&read, 50), "read_p90_ms": percentile(&read, 90),
            "decode_p50_ms": percentile(&decode, 50),
            "total_area_resize_p50_ms": percentile(&fast, 50), "total_area_resize_p90_ms": percentile(&fast, 90),
            "total_p50_ms": percentile(&total, 50), "total_p90_ms": percentile(&total, 90),
            "total_mean_ms": total.iter().sum::<f64>() / total.len().max(1) as f64,
        })
    }
    let cache_dir = store.covers_dir();
    let (mut cache_files, mut cache_bytes) = (0u64, 0u64);
    for entry in shard_entries(store) {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            cache_files += 1;
            cache_bytes += meta.len();
        }
    }
    let scratch = cache_dir.with_file_name("cover-bench");
    let _ = std::fs::remove_dir_all(&scratch);
    if let Err(e) = std::fs::create_dir_all(&scratch) {
        return serde_json::json!({ "error": format!("scratch folder: {e}") });
    }
    let keys: Vec<_> = index
        .books
        .iter()
        .filter(|b| b.available)
        .filter_map(|b| match &b.cover {
            Cover::Ready(key) if cached(&store.cover_path(key)) => Some(key.clone()),
            _ => None,
        })
        .take(SAMPLE)
        .collect();
    let (mut full_bytes, mut small_bytes) = (0u64, 0u64);
    let mut shrink_ms = Vec::new();
    let mut pairs = Vec::new();
    let color = store.color_mode();
    for key in &keys {
        let full = store.cover_path(key);
        let Ok(image) = load(&full, color) else { continue };
        let started = Instant::now();
        let small = shrink(&image);
        let mut bytes = Cursor::new(Vec::new());
        if small.write_to_png(&mut bytes).is_err() {
            continue;
        }
        shrink_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        let path = scratch.join(format!("{key}-s.png"));
        let written = std::fs::File::create(&path).and_then(|mut f| {
            std::io::Write::write_all(&mut f, bytes.get_ref())?;
            f.sync_all()
        });
        if written.is_err() {
            continue;
        }
        full_bytes += std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
        small_bytes += bytes.get_ref().len() as u64;
        pairs.push((full, path));
    }
    let run = |small: bool, _cold: bool| {
        let times: Vec<_> = pairs
            .iter()
            .filter_map(|(full, path)| {
                let (path, width, height) =
                    if small { (path, SMALL_WIDTH, SMALL_HEIGHT) } else { (full, WIDTH, HEIGHT) };
                #[cfg(target_os = "linux")]
                if _cold {
                    drop_cached(path);
                }
                time(path, width, height, color)
            })
            .collect();
        summary(&times)
    };
    let result = serde_json::json!({
        "slot": [SLOT.0, SLOT.1],
        "cache_files": cache_files, "cache_bytes": cache_bytes,
        "sample": pairs.len(), "sample_full_bytes": full_bytes, "sample_small_bytes": small_bytes,
        "make_small_p50_ms": percentile(&shrink_ms, 50),
        "full_cold": run(false, true), "small_cold": run(true, true),
        "full_warm": run(false, false), "small_warm": run(true, false),
    });
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::worker::scan;
    /// [`generate`] with the files as they are now, as a pass lists them.
    fn listed_generate(book: &Book, store: &Store, sizes: &[(u32, u32)]) -> Result<Cover> {
        generate(book, store, sizes, &Listing::of(store), false)
    }

    #[test]
    fn png_svg_invalidation_and_corrupt_cache_recovery() -> Result<()> {
        let root = std::env::temp_dir().join(format!("verso-covers-{}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let store = Store::at(root.join("data"));
        for version in [2, 3] {
            std::fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/library{version}.epub")),
                root.join(format!("{version}.epub")),
            )?;
        }
        let scan = scan(&root, &Default::default(), false, &|| false, |_| {}).unwrap();
        for mut book in scan.index.books {
            let Cover::Ready(k) = listed_generate(&book, &store, &[])? else { panic!("fixture cover missing") };
            let CoverImage::Gray(image) = load(&store.cover_path(&k), ColorMode::Gray8)? else {
                panic!("expected gray thumbnail");
            };
            assert_eq!(image.dimensions(), (WIDTH, HEIGHT));
            assert!(image.pixels().any(|p| p[0] < 200));
            let CoverImage::Gray(sleep) = sleep_cover(&book, 600, 800, 0, ColorMode::Gray8, false)? else {
                panic!("expected gray sleep cover");
            };
            assert_eq!(sleep.get_pixel(0, 0)[0], 0, "padding is black");
            assert_eq!(sleep.dimensions(), (600, 800));
            assert!(sleep.pixels().any(|p| p[0] < 200));
            book.cover = Cover::Ready(k.clone());
            std::fs::write(store.cover_path(&k), b"broken")?;
            assert_eq!(listed_generate(&book, &store, &[])?, Cover::Ready(k.clone()));
            assert!(load(&store.cover_path(&k), ColorMode::Gray8).is_err(), "unchanged confirmations do not decode");
            assert_eq!(repair(&book, &store, &[], false)?, Cover::Ready(k.clone()));
            assert!(load(&store.cover_path(&k), ColorMode::Gray8).is_ok());
            std::fs::remove_file(store.cover_path(&k))?;
            assert_eq!(listed_generate(&book, &store, &[])?, Cover::Ready(k.clone()));
            book.stamp.modified_nanos += 1;
            assert_ne!(key(&book, ColorMode::Gray8, false), k);
            // A book that fails to read in passing (here, permission denied)
            // is retried later, not remembered as having no art.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let locked = root.join("locked.epub");
                std::fs::copy(&book.path, &locked)?;
                std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))?;
                let saved = std::mem::replace(&mut book.path, locked);
                // Root reads it anyway.
                if std::fs::File::open(&book.path).is_err() {
                    assert!(listed_generate(&book, &store, &[]).is_err());
                }
                std::fs::remove_file(std::mem::replace(&mut book.path, saved))?;
            }
            book.metadata.cover = None;
            assert!(matches!(listed_generate(&book, &store, &[])?, Cover::Unavailable(_)));
        }
        assert!(
            svg(
                br##"<svg xmlns="http://www.w3.org/2000/svg"><image href="/tmp/private.png"/></svg>"##,
                WIDTH,
                HEIGHT,
                Frame::Fit
            )
            .is_err()
        );
        assert!(raster(b"broken", WIDTH, HEIGHT, Frame::Fit).is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn large_jpeg_and_png_and_webp_and_gif_covers_make_thumbnails() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        // Dark art on white: 12 MP, past the old 6 MP limit, and small ones.
        let art =
            |w, h| image::RgbImage::from_fn(w, h, |_, y| image::Rgb(if y < h / 2 { [20, 30, 40] } else { [255; 3] }));
        let covers = [
            ("big.jpg", art(4000, 3000)),
            ("big.png", art(3000, 4000)),
            ("a.webp", art(300, 450)),
            ("a.gif", art(300, 450)),
        ];
        for (name, image) in &covers {
            image.save(root.join(name))?;
            std::fs::write(root.join(format!("{name}.md")), format!("---\ntitle: T\ncover: {name}\n---\n\nBody\n"))?;
        }
        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        assert_eq!(scanned.books.len(), covers.len());
        for book in &scanned.books {
            let Cover::Ready(k) = listed_generate(book, &store, &[])? else {
                panic!("{}: no cover", book.path.display())
            };
            let CoverImage::Gray(thumbnail) = load(&store.cover_path(&k), ColorMode::Gray8)? else { unreachable!() };
            assert!(thumbnail.pixels().any(|p| p[0] < 60), "{}", book.path.display());
        }
        Ok(())
    }

    #[test]
    fn exif_turned_cover_is_upright() -> Result<()> {
        // A wide JPEG whose EXIF orientation (6: rotate 90) makes it a tall cover.
        let mut jpeg = Vec::new();
        image::RgbImage::from_pixel(400, 200, image::Rgb([20, 30, 40]))
            .write_to(&mut Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)?;
        let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut segment = vec![0xff, 0xe1];
        segment.extend((exif.len() as u16 + 2).to_be_bytes());
        segment.extend(exif);
        jpeg.splice(2..2, segment);
        let (w, h) = raster(&jpeg, 100, 150, Frame::Fit)?.dimensions();
        assert!(h > w, "turned upright, not {w}x{h}");
        Ok(())
    }

    #[test]
    fn small_thumbnails_backfill_repair_and_fall_back_without_reading_the_book() -> Result<()> {
        let root = std::env::temp_dir().join(format!("verso-small-covers-{}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let store = Store::at(root.join("data"));
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"), root.join("3.epub"))?;
        let scan = scan(&root, &Default::default(), false, &|| false, |_| {}).unwrap();
        let mut book = scan.index.books[0].clone();
        // A new book gets both thumbnails from one source read.
        let Cover::Ready(k) = listed_generate(&book, &store, &[])? else { panic!("fixture cover missing") };
        let (full, small) = (store.cover_path(&k), store.small_cover_path(&k));
        let CoverImage::Gray(image) = load_small_file(&small, ColorMode::Gray8)? else {
            panic!("expected gray small thumbnail");
        };
        assert_eq!(image.dimensions(), (SMALL_WIDTH, SMALL_HEIGHT));
        assert!(image.pixels().any(|p| p[0] < 200));
        book.cover = Cover::Ready(k.clone());
        // From here the book file is gone: everything below is made from the
        // full thumbnail. The key covers identity and stamp, not the path.
        std::fs::remove_file(root.join("3.epub"))?;
        // Missing: the slot shows the full thumbnail until the backfill writes it.
        std::fs::remove_file(&small)?;
        assert_eq!(load_small(&store, &k)?.dimensions(), (WIDTH, HEIGHT));
        assert_eq!(listed_generate(&book, &store, &[])?, Cover::Ready(k.clone()));
        assert_eq!(load_small(&store, &k)?.dimensions(), (SMALL_WIDTH, SMALL_HEIGHT));
        // Corrupt: the pass only checks its size; a visible failure repairs it.
        std::fs::write(&small, b"broken")?;
        assert_eq!(listed_generate(&book, &store, &[])?, Cover::Ready(k.clone()));
        assert!(load_small(&store, &k).is_err(), "a broken small file is not hidden by the full one");
        assert_eq!(repair(&book, &store, &[], false)?, Cover::Ready(k.clone()));
        assert_eq!(load_small(&store, &k)?.dimensions(), (SMALL_WIDTH, SMALL_HEIGHT));
        // A new key (changed file) has neither thumbnail.
        book.stamp.modified_nanos += 1;
        assert!(!store.small_cover_path(&key(&book, ColorMode::Gray8, false)).exists());
        // Deleting a book removes both files.
        remove(&store, &k, &[]);
        assert!(!full.exists() && !small.exists());
        remove(&store, &k, &[]);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn tile_thumbnails_backfill_repair_and_go_with_their_size() -> Result<()> {
        let root = std::env::temp_dir().join(format!("verso-tile-covers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let store = Store::at(root.join("data"));
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"), root.join("3.epub"))?;
        let scan = scan(&root, &Default::default(), false, &|| false, |_| {}).unwrap();
        let mut book = scan.index.books[0].clone();
        let sizes = [(243, 365), (209, 313)];
        // A new book gets every tile from the same source read, with one data sync.
        let before = crate::store::batch_sync_count();
        let Cover::Ready(k) = listed_generate(&book, &store, &sizes)? else { panic!("fixture cover missing") };
        assert_eq!(crate::store::batch_sync_count(), before + 1, "one data sync for full, small and tiles");
        book.cover = Cover::Ready(k.clone());
        let full = load(&store.cover_path(&k), ColorMode::Gray8)?;
        for (w, h) in sizes {
            assert_eq!(load_tile(&store, &k, w, h)?, Some(tile(&full, w, h)));
        }
        std::fs::remove_file(root.join("3.epub"))?;
        // Backfilling several thumbnails from the full one uses one data sync too.
        std::fs::remove_file(store.small_cover_path(&k))?;
        std::fs::remove_file(store.tile_cover_path(&k, 243, 365))?;
        let before = crate::store::batch_sync_count();
        assert_eq!(listed_generate(&book, &store, &sizes)?, Cover::Ready(k.clone()));
        assert_eq!(crate::store::batch_sync_count(), before + 1, "one data sync for backfilled files");
        // A single size added later uses a per-file sync, not a batch sync.
        assert_eq!(load_tile(&store, &k, 180, 270)?, None, "not written yet");
        let before = crate::store::batch_sync_count();
        assert_eq!(listed_generate(&book, &store, &[(180, 270)])?, Cover::Ready(k.clone()));
        assert_eq!(crate::store::batch_sync_count(), before, "single file avoids batch sync");
        assert_eq!(load_tile(&store, &k, 180, 270)?.map(|i| i.dimensions()), Some((180, 270)));
        // Broken thumbnails are only presence-checked by a pass and fixed in one batch by a repair.
        std::fs::write(store.small_cover_path(&k), b"broken")?;
        std::fs::write(store.tile_cover_path(&k, 243, 365), b"broken")?;
        assert_eq!(listed_generate(&book, &store, &sizes)?, Cover::Ready(k.clone()));
        assert!(load_tile(&store, &k, 243, 365).is_err());
        let before = crate::store::batch_sync_count();
        assert_eq!(repair(&book, &store, &sizes, false)?, Cover::Ready(k.clone()));
        assert_eq!(crate::store::batch_sync_count(), before + 1, "one data sync for repaired files");
        assert!(load_small(&store, &k).is_ok());
        assert!(load_tile(&store, &k, 243, 365)?.is_some());
        // Dropping a size removes it for every book; deleting a book removes its tiles.
        remove_tile_size(&store, (180, 270));
        assert!(!store.tile_cover_path(&k, 180, 270).exists());
        assert!(store.tile_cover_path(&k, 209, 313).exists() && store.cover_path(&k).exists());
        remove(&store, &k, &sizes);
        assert!(std::fs::read_dir(store.cover_path(&k).parent().unwrap())?.next().is_none());
        // The size list keeps valid, distinct sizes, most recent first.
        assert!(tile_sizes(&store).is_empty());
        save_tile_sizes(&store, &[(243, 365), (100, 150), (WIDTH, HEIGHT), (243, 365), (209, 313)])?;
        assert_eq!(tile_sizes(&store), [(243, 365), (209, 313)]);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn an_epub_over_the_entry_limit_gets_no_cover() -> Result<()> {
        use std::io::Write;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("many.epub");
        let write_epub = |fillers: usize| -> Result<()> {
            let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&path)?));
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("META-INF/container.xml", opts)?;
            zip.write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )?;
            zip.start_file("content.opf", opts)?;
            zip.write_all(
                br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Many</dc:title></metadata><manifest><item id="cover" href="cover.svg" media-type="image/svg+xml" properties="cover-image"/></manifest><spine/></package>"#,
            )?;
            zip.start_file("cover.svg", opts)?;
            zip.write_all(br#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="300"><rect width="200" height="300"/></svg>"#)?;
            for i in 0..fillers {
                zip.start_file(format!("filler/{i}"), opts)?;
            }
            zip.finish()?;
            Ok(())
        };
        write_epub(0)?;
        let book = scan(dir.path(), &Default::default(), false, &|| false, |_| {}).unwrap().index.books.remove(0);
        assert!(render_cover(&book, WIDTH, HEIGHT, 255, ColorMode::Gray8, Frame::Fit).is_ok());
        // The same book grown past 50,000 entries, its metadata as read before.
        write_epub(50_000)?;
        let store = Store::at(dir.path().join("data"));
        assert!(matches!(listed_generate(&book, &store, &[])?, Cover::Unavailable(_)));
        Ok(())
    }

    #[test]
    fn color_covers_use_distinct_keys_and_write_rgb_pngs_and_sleep_covers() -> Result<()> {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("verso-color-covers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        // Build a minimal EPUB with a red SVG cover so we can verify color survives end-to-end.
        let epub_path = root.join("color.epub");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&epub_path)?);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("META-INF/container.xml", opts)?;
        zip.write_all(
            br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
        )?;
        zip.start_file("content.opf", opts)?;
        zip.write_all(
            br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Color Book</dc:title></metadata><manifest><item id="cover" href="cover.svg" media-type="image/svg+xml" properties="cover-image"/></manifest><spine/></package>"#,
        )?;
        zip.start_file("cover.svg", opts)?;
        zip.write_all(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="300"><rect width="200" height="300" fill="#d03020"/></svg>"##,
        )?;
        zip.finish()?;

        let scan = scan(&root, &Default::default(), false, &|| false, |_| {}).unwrap();
        let book = &scan.index.books[0];
        let gray_key = key(book, ColorMode::Gray8, false);
        let color_key = key(book, ColorMode::Color32, false);
        assert_ne!(gray_key, color_key, "color mode must be part of the cover cache key");

        let gray_store = Store::at(root.join("data")).with_color(ColorMode::Gray8);
        let color_store = Store::at(root.join("data")).with_color(ColorMode::Color32);
        assert_eq!(listed_generate(book, &gray_store, &[(200, 300)])?, Cover::Ready(gray_key.clone()));
        assert_eq!(listed_generate(book, &color_store, &[(200, 300)])?, Cover::Ready(color_key.clone()));

        // Verify the on-disk PNG color types: Gray8 writes L8, Color32 writes Rgb8.
        let gray_on_disk = image::open(gray_store.cover_path(&gray_key))?;
        assert!(matches!(gray_on_disk, image::DynamicImage::ImageLuma8(_)));
        let color_on_disk = image::open(color_store.cover_path(&color_key))?;
        assert!(matches!(color_on_disk, image::DynamicImage::ImageRgb8(_)));

        let CoverImage::Rgb(full) = load(&color_store.cover_path(&color_key), ColorMode::Color32)? else {
            panic!("expected RGB full thumbnail");
        };
        let p = full.get_pixel(WIDTH / 2, HEIGHT / 2).0;
        assert!(p[0] > 180 && p[1] < 80 && p[2] < 80, "expected red pixel, got {p:?}");

        let CoverImage::Rgb(small) = load_small(&color_store, &color_key)? else {
            panic!("expected RGB small thumbnail");
        };
        let p = small.get_pixel(SMALL_WIDTH / 2, SMALL_HEIGHT / 2).0;
        assert!(p[0] > 180 && p[1] < 80 && p[2] < 80, "expected red small pixel, got {p:?}");

        let Some(CoverImage::Rgb(tile_img)) = load_tile(&color_store, &color_key, 200, 300)? else {
            panic!("expected RGB tile thumbnail");
        };
        let p = tile_img.get_pixel(100, 150).0;
        assert!(p[0] > 180 && p[1] < 80 && p[2] < 80, "expected red tile pixel, got {p:?}");

        let CoverImage::Rgb(sleep) = sleep_cover(book, 600, 800, 0, ColorMode::Color32, false)? else {
            panic!("expected RGB sleep cover");
        };
        assert_eq!(sleep.get_pixel(0, 0).0, [0, 0, 0], "padding is black");
        let p = sleep.get_pixel(300, 400).0;
        assert!(p[0] > 180 && p[1] < 80 && p[2] < 80, "expected red sleep cover pixel, got {p:?}");

        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn fixed_point_resizing_matches_the_triangle_filter() {
        // Noise is the worst case for rounding; sizes shrink and grow.
        let mut seed = 0x9e37_79b9_u32;
        let mut noise = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        };
        let gray = GrayImage::from_fn(WIDTH, HEIGHT, |_, _| image::Luma([noise()]));
        let rgb = RgbImage::from_fn(WIDTH, HEIGHT, |_, _| image::Rgb([noise(), noise(), noise()]));
        let triangle = image::imageops::FilterType::Triangle;
        for (w, h) in [(243, 365), (209, 313), (144, 216), (97, 1), (1, 431), (300, 450), (576, 864)] {
            let pairs = [
                (
                    resize(&CoverImage::Gray(gray.clone()), w, h),
                    CoverImage::Gray(image::imageops::resize(&gray, w, h, triangle)),
                ),
                (
                    resize(&CoverImage::Rgb(rgb.clone()), w, h),
                    CoverImage::Rgb(image::imageops::resize(&rgb, w, h, triangle)),
                ),
            ];
            for (ours, theirs) in pairs {
                let (ours, theirs) = match (&ours, &theirs) {
                    (CoverImage::Gray(a), CoverImage::Gray(b)) => (a.as_raw(), b.as_raw()),
                    (CoverImage::Rgb(a), CoverImage::Rgb(b)) => (a.as_raw(), b.as_raw()),
                    _ => unreachable!(),
                };
                let worst = ours.iter().zip(theirs).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(worst <= Some(1), "{w}×{h}: off by {worst:?}");
            }
        }
        // A part read in place resizes exactly as its copy does.
        let part = Rect::new(37, 51, 101, 77);
        let (x, y, w, h) = (37, 51, 101, 77);
        for image in [CoverImage::Gray(gray.clone()), CoverImage::Rgb(rgb.clone())] {
            let copy = match &image {
                CoverImage::Gray(i) => CoverImage::Gray(image::imageops::crop_imm(i, x, y, w, h).to_image()),
                CoverImage::Rgb(i) => CoverImage::Rgb(image::imageops::crop_imm(i, x, y, w, h).to_image()),
            };
            assert!(resize_part(&image, part, 60, 90) == resize(&copy, 60, 90));
        }
        // The small thumbnail is the exact 2 × 2 mean.
        let CoverImage::Gray(small) = shrink(&CoverImage::Gray(gray.clone())) else { unreachable!() };
        let mean = |x: u32, y: u32| {
            let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .map(|(dx, dy)| gray.get_pixel(2 * x + dx, 2 * y + dy)[0] as u32)
                .sum();
            ((sum + 2) / 4) as u8
        };
        assert!(small.enumerate_pixels().all(|(x, y, p)| p[0] == mean(x, y)));
    }

    #[test]
    fn tiles_fill_their_slot_and_crop_like_previews() {
        let cover = CoverImage::Gray(GrayImage::from_fn(WIDTH, HEIGHT, |_, y| {
            image::Luma([if y < HEIGHT / 3 { 0xff } else { 0 }])
        }));
        assert_eq!(fill_size(WIDTH, HEIGHT, 240, 360), (240, 360));
        assert_eq!(fill_size(WIDTH, HEIGHT, 243, 365), (244, 365), "a rounding pixel is cropped");
        assert_eq!(fill_size(WIDTH, HEIGHT, 240, 300), (240, 360), "wide slots crop the bottom");
        assert_eq!(fill_size(WIDTH, HEIGHT, 120, 300), (200, 300), "tall slots crop the sides");
        assert_eq!(fill_crop(6144, 100, 1264, 1680), (76, 100));
        assert_eq!(fill_size(76, 100, 1264, 1680), (1277, 1680));
        assert_eq!(fill_crop(100, 6144, 1264, 1680), (100, 133));
        assert_eq!(fill_size(100, 133, 1264, 1680), (1264, 1682));
        let CoverImage::Gray(wide) = tile(&cover, 240, 300) else { panic!("expected gray tile") };
        assert_eq!(wide.dimensions(), (240, 300));
        assert_eq!((wide.get_pixel(0, 0)[0], wide.get_pixel(0, 299)[0]), (0xff, 0));
        assert!(tile_size((145, 200)) && tile_size((100, 217)));
        assert!(!tile_size((SMALL_WIDTH, SMALL_HEIGHT)) && !tile_size((WIDTH, HEIGHT)) && !tile_size((5000, 9000)));
    }

    #[test]
    fn sweep_shards_legacy_flat_thumbnails_and_removes_temps_and_orphans() -> Result<()> {
        let root = tempfile::tempdir()?;
        let books = root.path().join("books");
        std::fs::create_dir_all(&books)?;
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"),
            books.join("3.epub"),
        )?;
        let mut book = scan(&books, &Default::default(), false, &|| false, |_| {}).unwrap().index.books.remove(0);
        let store = Store::at(root.path().join("state"));
        let kept = key(&book, ColorMode::Gray8, false);
        let orphan = "cd34".to_owned();
        book.cover = Cover::Ready(kept.clone());
        let prefix = &kept[..2];
        assert_eq!(store.cover_path(&kept), store.covers_dir().join(format!("{prefix}/{kept}.png")));
        assert_eq!(store.small_cover_path(&kept), store.covers_dir().join(format!("{prefix}/{kept}-s.png")));
        assert_eq!(
            store.tile_cover_path(&kept, 200, 300),
            store.covers_dir().join(format!("{prefix}/{kept}-200x300.png"))
        );
        // Before sharding: thumbnails, a temp and a legacy temp, flat.
        let dir = store.covers_dir();
        std::fs::create_dir_all(&dir)?;
        let flat_files = [
            format!("{kept}.png"),
            format!("{kept}-s.png"),
            format!("{kept}-200x300.png"),
            "cd34.png".into(),
            "x.png.tmp".into(),
            "legacy.json.tmp".into(),
        ];
        for name in &flat_files {
            std::fs::write(dir.join(name), name)?;
        }
        std::fs::write(store.tile_sizes_path(), b"[]")?;
        std::fs::create_dir_all(store.cover_shard(&orphan))?;
        let shard_tmp = store.cover_shard(&orphan).join("cd34-s.png.tmp");
        std::fs::write(&shard_tmp, b"partial")?;
        let listed = sweep(&store);
        let flat: Vec<_> = std::fs::read_dir(&dir)?.flatten().filter(|e| e.path().is_file()).collect();
        assert_eq!(flat.iter().map(|e| e.file_name()).collect::<Vec<_>>(), ["sizes.json"]);
        assert_eq!(std::fs::read(store.tile_cover_path(&kept, 200, 300))?, format!("{kept}-200x300.png").as_bytes());
        assert!(store.cover_path(&orphan).exists() && !shard_tmp.exists());
        // The listing built by sweep sees the moved flat files and omits removed temps.
        assert!(listed.has(&store.cover_path(&kept)));
        assert!(listed.has(&store.small_cover_path(&kept)));
        assert!(listed.has(&store.tile_cover_path(&kept, 200, 300)));
        assert!(listed.has(&store.cover_path(&orphan)));
        assert!(!listed.has(&shard_tmp));
        // Reusing sweep's listing confirms the moved covers without regenerating them.
        assert_eq!(generate(&book, &store, &[(200, 300)], &listed, false)?, Cover::Ready(kept.clone()));
        assert_eq!(std::fs::read(store.cover_path(&kept))?, format!("{kept}.png").as_bytes());
        // After a cover pass, only the keys of the library's books stay.
        sweep_orphans(&store, &listed, &[kept.clone()].into());
        assert!(!store.cover_path(&orphan).exists());
        for path in [store.cover_path(&kept), store.small_cover_path(&kept), store.tile_sizes_path()] {
            assert!(path.exists(), "{}", path.display());
        }
        Ok(())
    }

    #[test]
    fn markdown_covers_generate_invalidate_on_cover_edit_and_fall_back() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");

        // 1. Markdown with a valid relative PNG cover generates thumbnails and sleep cover.
        std::fs::copy(fixtures.join("rich.md"), root.join("rich.md"))?;
        std::fs::copy(fixtures.join("markdown-cover.png"), root.join("markdown-cover.png"))?;
        // 2. Markdown with an SVG cover.
        std::fs::write(root.join("svg.md"), "---\ntitle: SVG\ncover: art.svg\n---\n\nBody\n")?;
        std::fs::write(
            root.join("art.svg"),
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="180"><rect width="120" height="180" fill="#202020"/></svg>"##,
        )?;
        // 3. Markdown without cover -> clean Unavailable fallback.
        std::fs::copy(fixtures.join("prose.markdown"), root.join("prose.markdown"))?;
        // 4. Markdown pointing at a missing cover -> clean Unavailable fallback, then recovers when file appears.
        std::fs::write(root.join("missing.md"), "---\ntitle: Missing\ncover: soon.png\n---\n\nText\n")?;

        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        let find = |name: &str| scanned.books.iter().find(|b| b.path.ends_with(name)).unwrap().clone();

        let rich = find("rich.md");
        let Cover::Ready(k_png) = listed_generate(&rich, &store, &[])? else { panic!("rich.md cover missing") };
        assert_eq!(load(&store.cover_path(&k_png), ColorMode::Gray8)?.dimensions(), (WIDTH, HEIGHT));
        assert_eq!(sleep_cover(&rich, 600, 800, 0, ColorMode::Gray8, false)?.dimensions(), (600, 800));

        // Replacing the external cover image changes covers::key even when rich.md is untouched.
        let bigger = image::DynamicImage::ImageLuma8(GrayImage::from_pixel(40, 60, image::Luma([32])));
        bigger.save(root.join("markdown-cover.png"))?;
        let k_png_edited = key(&rich, ColorMode::Gray8, false);
        assert_ne!(k_png_edited, k_png, "external cover edit must invalidate cache key");
        let Cover::Ready(k_new) = listed_generate(&rich, &store, &[])? else { panic!("edited cover failed") };
        assert_eq!(k_new, k_png_edited);
        // A sleep cover fits with bars of the background, or fills with none.
        let sleep = |book: &Book, fill| match sleep_cover(book, 600, 800, 255, ColorMode::Gray8, fill) {
            Ok(CoverImage::Gray(image)) => image,
            other => panic!("expected a gray sleep cover, got {:?}", other.map(|i| i.dimensions())),
        };
        let fitted = sleep(&rich, false);
        assert_eq!((fitted.get_pixel(0, 0)[0], fitted.get_pixel(300, 400)[0]), (255, 32));
        let filled = sleep(&rich, true);
        assert_eq!(filled.dimensions(), (600, 800));
        assert!(filled.pixels().all(|p| p[0].abs_diff(32) <= 1), "a filled 2:3 cover leaves no bars");
        // An extreme wide strip crops to the centred band before scaling.
        let strip = GrayImage::from_fn(4000, 40, |x, _| image::Luma([if (1980..2020).contains(&x) { 120 } else { 0 }]));
        image::DynamicImage::ImageLuma8(strip).save(root.join("markdown-cover.png"))?;
        let filled_strip = sleep(&rich, true);
        assert_eq!(filled_strip.dimensions(), (600, 800));
        assert!(filled_strip.pixels().all(|p| p[0].abs_diff(120) <= 1), "filled strip keeps only the centred band");

        let svg_book = find("svg.md");
        let Cover::Ready(k_svg) = listed_generate(&svg_book, &store, &[])? else { panic!("svg.md cover missing") };
        assert_eq!(load(&store.cover_path(&k_svg), ColorMode::Gray8)?.dimensions(), (WIDTH, HEIGHT));
        assert_eq!(sleep(&svg_book, false).get_pixel(0, 0)[0], 255);
        assert!(sleep(&svg_book, true).pixels().all(|p| p[0].abs_diff(0x20) <= 1), "a filled SVG cover leaves no bars");

        let prose = find("prose.markdown");
        assert!(matches!(listed_generate(&prose, &store, &[])?, Cover::Unavailable(_)));

        let mut missing = find("missing.md");
        let Cover::Unavailable(k_miss) = listed_generate(&missing, &store, &[])? else {
            panic!("missing cover should fall back")
        };
        missing.cover = Cover::Unavailable(k_miss.clone());
        // Adding the cover image later changes the key and generates the thumbnail.
        std::fs::copy(fixtures.join("markdown-cover.png"), root.join("soon.png"))?;
        assert_ne!(key(&missing, ColorMode::Gray8, false), k_miss);
        assert!(matches!(listed_generate(&missing, &store, &[])?, Cover::Ready(_)));

        // Escaping cover paths are rejected by sleep_cover and fall back cleanly.
        std::fs::write(root.join("outside.png"), std::fs::read(fixtures.join("markdown-cover.png"))?)?;
        let mut escaping = prose.clone();
        escaping.metadata.cover = Some("../outside.png".into());
        assert!(sleep_cover(&escaping, WIDTH, HEIGHT, 255, ColorMode::Gray8, false).is_err());
        assert!(matches!(listed_generate(&escaping, &store, &[])?, Cover::Unavailable(_)));

        #[cfg(unix)]
        {
            let outside_dir = tempfile::tempdir()?;
            std::fs::copy(fixtures.join("markdown-cover.png"), outside_dir.path().join("secret.png"))?;
            std::os::unix::fs::symlink(outside_dir.path().join("secret.png"), root.join("escape.png"))?;
            let mut symlink_book = prose;
            symlink_book.metadata.cover = Some("escape.png".into());
            assert!(sleep_cover(&symlink_book, WIDTH, HEIGHT, 255, ColorMode::Gray8, false).is_err());
            assert!(matches!(listed_generate(&symlink_book, &store, &[])?, Cover::Unavailable(_)));
        }

        Ok(())
    }

    #[test]
    fn fb2_covers_come_from_their_binary_or_fall_back() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        std::fs::copy(fixtures.join("tale.fb2"), root.join("tale.fb2"))?;
        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        let mut tale = scanned.books.into_iter().next().unwrap();
        assert!(matches!(listed_generate(&tale, &store, &[])?, Cover::Ready(_)));
        // A cover id with no binary (or one over the limit) gets the title card.
        tale.metadata.cover = Some("missing.png".into());
        tale.stamp.size += 1;
        assert!(matches!(listed_generate(&tale, &store, &[])?, Cover::Unavailable(_)));
        Ok(())
    }

    #[test]
    fn pdf_and_comic_covers_are_page_one_cropped_to_its_content() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for name in ["text.pdf", "locked.pdf", "comic.cbz"] {
            std::fs::copy(fixtures.join(name), root.join(name))?;
        }
        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        let find = |name: &str| scanned.books.iter().find(|b| b.path.ends_with(name)).unwrap().clone();

        let text = find("text.pdf");
        let Cover::Ready(k) = generate(&text, &store, &[], &Listing::default(), false)? else {
            panic!("text.pdf cover missing")
        };
        assert_eq!(load(&store.cover_path(&k), ColorMode::Gray8)?.dimensions(), (WIDTH, HEIGHT));
        // Page 1 holds a two-line title in wide margins: cropped, it fills the
        // width and is much shorter than the page.
        let (w, h, px) = crate::document::pdf::cover(&text.path, WIDTH, HEIGHT, false)?;
        assert!(w == WIDTH && h < WIDTH / 2, "{w}x{h}");
        let ink = |x: u32| (0..h).any(|y| px[((y * w + x) * 4) as usize] < 128);
        assert!((0..w / 10).any(ink) && (w - w / 10..w).any(ink), "the title reaches near both sides");
        // Filling, the short title block covers the whole box, its sides cut off.
        let (w, h, _) = crate::document::pdf::cover(&text.path, WIDTH, HEIGHT, true)?;
        assert_eq!((w, h), (WIDTH, HEIGHT));
        // Locked: no cover to draw.
        assert!(matches!(
            generate(&find("locked.pdf"), &store, &[], &Listing::default(), false)?,
            Cover::Unavailable(_)
        ));
        // A comic's cover is its first page by name, cropped like a PDF's.
        let comic = find("comic.cbz");
        assert_eq!(comic.metadata.title, "The Lighthouse Keeper");
        let Cover::Ready(k) = generate(&comic, &store, &[], &Listing::default(), false)? else {
            panic!("comic.cbz cover missing")
        };
        assert_eq!(load(&store.cover_path(&k), ColorMode::Gray8)?.dimensions(), (WIDTH, HEIGHT));
        let (w, h, _) = crate::document::pdf::cover(&comic.path, WIDTH, HEIGHT, false)?;
        assert!(w < WIDTH && h == HEIGHT, "a portrait page: {w}x{h}");
        Ok(())
    }

    #[test]
    fn hero_cover_generates_at_slot_size_and_prunes_older_files() -> Result<()> {
        assert!(!needs_hero(WIDTH, HEIGHT));
        assert!(!needs_hero(SMALL_WIDTH, SMALL_HEIGHT));
        assert!(needs_hero(500, 750));

        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        std::fs::copy(fixtures.join("library2.epub"), root.join("a.epub"))?;
        std::fs::copy(fixtures.join("library3.epub"), root.join("b.epub"))?;
        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        let book_a = scanned.books.iter().find(|b| b.path.ends_with("a.epub")).unwrap().clone();
        let book_b = scanned.books.iter().find(|b| b.path.ends_with("b.epub")).unwrap().clone();
        let key_a = key(&book_a, ColorMode::Gray8, false);
        let key_b = key(&book_b, ColorMode::Gray8, false);

        assert!(load_hero(&store, &key_a, 500, 750)?.is_none());
        assert!(generate_hero(&book_a, &store, 500, 750, false)?);
        let hero = load_hero(&store, &key_a, 500, 750)?.expect("hero cached");
        assert_eq!(hero.dimensions(), (500, 750));
        // A hero of the wrong size under the right name is rendered again.
        write_png(&store.hero_cover_path(&key_a, 500, 750), &CoverImage::Gray(GrayImage::new(10, 10)))?;
        assert!(generate_hero(&book_a, &store, 500, 750, false)?);
        assert_eq!(load_hero(&store, &key_a, 500, 750)?.expect("hero regenerated").dimensions(), (500, 750));

        // Second size for the same book (e.g. landscape) stays alongside the first.
        assert!(generate_hero(&book_a, &store, 450, 675, false)?);
        assert!(load_hero(&store, &key_a, 500, 750)?.is_some());
        assert!(load_hero(&store, &key_a, 450, 675)?.is_some());

        // A third size for the same book trims the directory back to HERO_KEEP.
        assert!(generate_hero(&book_a, &store, 600, 900, false)?);
        let count_a = std::fs::read_dir(store.hero_cover_dir())?.count();
        assert_eq!(count_a, HERO_KEEP);

        // Switching to a different Continue reading book drops the previous book's hero files.
        assert!(generate_hero(&book_b, &store, 500, 750, false)?);
        assert!(load_hero(&store, &key_a, 600, 900)?.is_none());
        assert!(load_hero(&store, &key_b, 500, 750)?.is_some());
        assert_eq!(std::fs::read_dir(store.hero_cover_dir())?.count(), 1);

        // Startup sweep removes leftover temp files in home-covers/.
        let tmp = store.hero_cover_dir().join("interrupted.tmp");
        std::fs::write(&tmp, b"partial")?;
        sweep(&store);
        assert!(!tmp.exists());
        assert!(load_hero(&store, &key_b, 500, 750)?.is_some());
        Ok(())
    }

    #[test]
    fn stretch_covers_fill_frame_without_margins_and_use_distinct_keys() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        // A wide 100×50 solid-dark PNG cover leaves white top/bottom margins
        // when fitted to 2:3, and fills every corner when stretched.
        let img = RgbImage::from_pixel(100, 50, image::Rgb([40, 40, 40]));
        img.save(root.join("wide.png"))?;
        std::fs::write(root.join("wide.md"), "---\ntitle: Wide\ncover: wide.png\n---\nBody\n")?;
        // A square SVG cover behaves the same way.
        std::fs::write(
            root.join("square.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect width="100" height="100" fill="#282828"/></svg>"##,
        )?;
        std::fs::write(root.join("square.md"), "---\ntitle: Square\ncover: square.svg\n---\nBody\n")?;
        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        for name in ["wide.md", "square.md"] {
            let book = scanned.books.iter().find(|b| b.path.ends_with(name)).unwrap().clone();
            let fit_key = key(&book, ColorMode::Gray8, false);
            let stretch_key = key(&book, ColorMode::Gray8, true);
            assert_ne!(fit_key, stretch_key, "{name}: distinct cache keys");

            let Cover::Ready(fk) = generate(&book, &store, &[], &Listing::of(&store), false)? else {
                panic!("{name}: fit cover missing")
            };
            let CoverImage::Gray(fitted) = load(&store.cover_path(&fk), ColorMode::Gray8)? else { unreachable!() };
            assert_eq!(fitted.get_pixel(0, 0)[0], 255, "{name}: fitted cover has white top margin");
            assert!(fitted.get_pixel(WIDTH / 2, HEIGHT / 2)[0] < 100, "{name}: centre is dark");

            let Cover::Ready(sk) = generate(&book, &store, &[], &Listing::of(&store), true)? else {
                panic!("{name}: stretched cover missing")
            };
            let CoverImage::Gray(stretched) = load(&store.cover_path(&sk), ColorMode::Gray8)? else { unreachable!() };
            assert!(stretched.get_pixel(0, 0)[0] < 100, "{name}: stretched cover fills top-left");
            assert!(stretched.get_pixel(WIDTH - 1, HEIGHT - 1)[0] < 100, "{name}: stretched cover fills bottom-right");
        }
        Ok(())
    }

    #[test]
    fn sleep_paths_distinguish_background_and_keep_blacks_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("state"));
        let black = sleep_path(&store, "k", 600, 800, false, SleepBackground::Black);
        let white = sleep_path(&store, "k", 600, 800, false, SleepBackground::White);
        let transparent = sleep_path(&store, "k", 600, 800, false, SleepBackground::Transparent);
        assert_eq!(black.file_name().unwrap(), "k-600x800-fit.png", "Black keeps today's name");
        assert_eq!(white.file_name().unwrap(), "k-600x800-fit-white.png");
        assert_eq!(transparent, black, "Transparent shares Black's path");
        assert_ne!(
            sleep_path(&store, "k", 600, 800, true, SleepBackground::White),
            white,
            "fit and fill stay distinct within a background"
        );
    }

    #[test]
    fn prepare_sleep_bakes_the_background_into_the_bars() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let store = Store::at(root.join("state"));
        // A 2:3 cover fitted to 600x800 leaves bars top and bottom.
        let img = GrayImage::from_pixel(200, 300, image::Luma([40u8]));
        img.save(root.join("cover.png"))?;
        std::fs::write(root.join("book.md"), "---\ntitle: Bars\ncover: cover.png\n---\nBody\n")?;
        let scanned = scan(root, &Default::default(), false, &|| false, |_| {}).unwrap().index;
        let book = scanned.books.into_iter().next().unwrap();
        for (background, gray) in [(SleepBackground::White, 255u8), (SleepBackground::Black, 0u8)] {
            assert!(prepare_sleep(&book, &store, 600, 800, false, background)?, "{background:?}: first render");
            let path = sleep_path(&store, &key(&book, store.color_mode(), false), 600, 800, false, background);
            let CoverImage::Gray(image) = load_sleep(&path, 600, 800, store.color_mode())? else {
                panic!("expected a gray sleep cover for {background:?}")
            };
            assert_eq!(image.get_pixel(0, 0)[0], gray, "{background:?}: corner is the baked bar");
            assert_eq!(image.get_pixel(WIDTH, 400)[0], 40, "{background:?}: the cover itself is untouched");
            assert!(
                !prepare_sleep(&book, &store, 600, 800, false, background)?,
                "{background:?}: a valid cache is not rendered again"
            );
        }
        Ok(())
    }

    #[test]
    fn prune_sleep_keeps_eight_covers() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().join("state"));
        let dir = store.sleep_cache_dir().join("covers");
        std::fs::create_dir_all(&dir)?;
        // The kept cover plus eight others, oldest first; at the old budget
        // of four most of them would be evicted.
        let mut paths = Vec::new();
        for i in 0..9 {
            let path = dir.join(format!("book{i}-600x800-fit.png"));
            std::fs::write(&path, b"x")?;
            paths.push(path);
        }
        prune_sleep(&paths[8]);
        let remaining: Vec<_> = (0..9).filter(|&i| paths[i].exists()).collect();
        assert_eq!(remaining.len(), 8, "eight covers survive: {remaining:?}");
        assert!(paths[8].exists(), "the just-prepared cover is kept");
        Ok(())
    }

    #[test]
    fn raster_fill_equals_scaling_a_cropped_copy() -> Result<()> {
        let rgba = RgbaImage::from_fn(97, 41, |x, y| image::Rgba([(x * 2) as u8, (y * 6) as u8, (x ^ y) as u8, 200]));
        let wide = DynamicImage::ImageRgba8(rgba);
        let tall = wide.rotate90();
        for source in [&wide, &tall] {
            for image in [
                DynamicImage::ImageLuma8(source.to_luma8()),
                DynamicImage::ImageLumaA8(source.to_luma_alpha8()),
                DynamicImage::ImageRgb8(source.to_rgb8()),
                source.clone(),
                DynamicImage::ImageRgb16(source.to_rgb16()),
            ] {
                let mut png = Vec::new();
                image.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
                for (w, h) in [(30, 40), (40, 30), (97, 41)] {
                    let (iw, ih) = (image.width(), image.height());
                    let (cw, ch) = fill_crop(iw, ih, w, h);
                    let (fw, fh) = fill_size(cw, ch, w, h);
                    let copy = image.crop_imm((iw - cw) / 2, (ih - ch) / 2, cw, ch).thumbnail_exact(fw, fh);
                    let fill = raster(&png, w, h, Frame::Fill)?;
                    assert!(fill == copy.to_rgba8(), "{:?} {iw}x{ih} into {w}x{h}", image.color());
                }
            }
        }
        Ok(())
    }
}
