//! Immutable, app-owned wallpapers and a short-lived, capability-protected LAN upload server.
//! Network I/O, decoding, normalization, metadata discovery and QR generation stay on this worker.
pub use crate::companion::Session;
use crate::companion::{
    Request, error_response, listen, local_peer, random_token, read_exact, redirect_to_page,
    response, session,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufReader, Cursor, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const MAX_BODY: usize = 16 * 1024 * 1024;
const MAX_WALLPAPERS: usize = 20;
const SESSION_TIME: Duration = Duration::from_secs(600);
const SESSION_REQUEST_LIMIT: usize = 64;
const REQUEST_TIME: Duration = Duration::from_secs(20);
const STOP: u64 = u64::MAX;
/// An upload with the subtle, photo-aware gradient, next to `wallpaper.jpg` (the classic one).
const SUBTLE: &str = "subtle.jpg";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Wallpaper {
    pub id: String,
    #[serde(skip)]
    pub directory: PathBuf,
    #[serde(skip)]
    pub has_original: bool,
    /// Has `subtle.jpg`, the photo with the subtle gradient (see `shade_photo`).
    #[serde(skip)]
    pub has_subtle: bool,
}

impl Wallpaper {
    /// A prepared NAS picture in its cache directory.
    pub fn remote(id: String, directory: PathBuf) -> Self {
        Self {
            has_original: directory.join("original.jpg").is_file(),
            has_subtle: directory.join(SUBTLE).is_file(),
            id,
            directory,
        }
    }
    pub fn unshaded_image(&self) -> String {
        // Preserve full resolution for older uploads without an unshaded original.
        self.directory
            .join(if self.has_original {
                "original.jpg"
            } else {
                "wallpaper.jpg"
            })
            .to_string_lossy()
            .into_owned()
    }
    pub fn image(&self) -> String {
        self.directory
            .join("wallpaper.jpg")
            .to_string_lossy()
            .into_owned()
    }
    /// With the subtle gradient; the classic one until an older upload has been prepared.
    pub fn subtle_image(&self) -> String {
        self.directory
            .join(if self.has_subtle {
                SUBTLE
            } else {
                "wallpaper.jpg"
            })
            .to_string_lossy()
            .into_owned()
    }
    pub fn thumbnail(&self) -> String {
        self.directory
            .join("thumbnail.jpg")
            .to_string_lossy()
            .into_owned()
    }
}

pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("custom-").is_some_and(|id| {
        id.len() == 32
            && id
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

pub enum Event {
    Catalog(Vec<Wallpaper>),
    /// Bytes used by uploaded backgrounds, and bytes free on that volume.
    Storage {
        used: u64,
        free: Option<u64>,
    },
    /// Every upload removed (Settings › System › Delete all data).
    Cleared(Result<(), String>),
    Deleted(String, Result<(), String>),
    Session(u64, Result<Session, String>),
    Ended(u64),
}

enum Command {
    Wake,
    Delete {
        id: String,
        selected: String,
    },
    /// Give older uploads their subtle variant (they predate it).
    PrepareSubtle,
    DeleteAll,
}

pub struct Service {
    desired: Arc<AtomicU64>,
    wake: mpsc::Sender<Command>,
    pub receiver: mpsc::Receiver<Event>,
    active: bool,
    generation: u64,
}

impl Service {
    pub fn new(preferences: &Path, loopback_only: bool) -> Result<Self, String> {
        let directory = preferences
            .parent()
            .unwrap_or(Path::new("."))
            .join("wallpapers");
        let desired = Arc::new(AtomicU64::new(0));
        let worker_desired = desired.clone();
        let (sender, receiver) = mpsc::sync_channel(4);
        let (wake, updates) = mpsc::channel();
        thread::Builder::new()
            .name("luma-wallpapers".into())
            .spawn(move || {
                worker(
                    &directory,
                    &worker_desired,
                    &sender,
                    &updates,
                    loopback_only,
                );
            })
            .map_err(|e| format!("Could not start wallpaper worker: {e}"))?;
        Ok(Self {
            desired,
            wake,
            receiver,
            active: false,
            generation: 0,
        })
    }

    pub fn set_active(&mut self, active: bool) {
        if self.active != active {
            self.active = active;
            self.generation += 1;
            self.desired
                .store(if active { self.generation } else { 0 }, Ordering::Release);
            let _ = self.wake.send(Command::Wake);
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn delete(&self, id: String, selected: String) {
        let _ = self.wake.send(Command::Delete { id, selected });
    }

    /// Prepares the subtle variant of uploads that lack it, then reports the catalog again.
    pub fn prepare_subtle(&self) {
        let _ = self.wake.send(Command::PrepareSubtle);
    }

    /// The next event other than a storage report (tests read events in order).
    #[cfg(test)]
    pub fn next_event(&self, timeout: Duration) -> Result<Event, mpsc::RecvTimeoutError> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.receiver.recv_timeout(left)? {
                Event::Storage { .. } => {}
                event => return Ok(event),
            }
        }
    }

    pub fn delete_all(&self) {
        let _ = self.wake.send(Command::DeleteAll);
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.desired.store(STOP, Ordering::Release);
        let _ = self.wake.send(Command::Wake);
    }
}

fn random_id() -> Result<String, String> {
    let mut bytes = [0; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|e| format!("Secure random source unavailable: {e}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

fn small_file(path: &Path, maximum: u64) -> Option<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > maximum {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= maximum).then_some(bytes)
}

/// The uploaded pictures, read at once (the worker reads them again in the background).
pub fn uploaded(preferences: &Path) -> Vec<Wallpaper> {
    catalog(
        &preferences
            .parent()
            .unwrap_or(Path::new("."))
            .join("wallpapers"),
    )
}

fn catalog(directory: &Path) -> Vec<Wallpaper> {
    if !real_directory(directory) {
        return vec![];
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return vec![];
    };
    let mut result = Vec::new();
    // Bound discovery even if someone manually populates this private directory.
    for entry in entries.take(128).flatten() {
        let path = entry.path();
        let id = entry.file_name().to_string_lossy().into_owned();
        if !valid_id(&id) || !real_directory(&path) {
            continue;
        }
        let Some(bytes) = small_file(&path.join("metadata.json"), 2048) else {
            continue;
        };
        let Ok(mut item) = serde_json::from_slice::<Wallpaper>(&bytes) else {
            continue;
        };
        // Legacy metadata may contain a name; serde ignores it. Identity and
        // selection depend only on the generated ID, never a display label.
        if item.id != id {
            continue;
        }
        if ["wallpaper.jpg", "thumbnail.jpg"].iter().any(|file| {
            !fs::symlink_metadata(path.join(file))
                .is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_BODY as u64)
        }) {
            continue;
        }
        item.has_original = fs::symlink_metadata(path.join("original.jpg"))
            .is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_BODY as u64);
        item.has_subtle = fs::symlink_metadata(path.join(SUBTLE))
            .is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_BODY as u64);
        item.directory = path;
        result.push(item);
        if result.len() == MAX_WALLPAPERS {
            break;
        }
    }
    result.sort_by(|a, b| a.id.cmp(&b.id));
    result
}

/// Total size of the files below `path`, two directory levels deep.
pub fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .take(4096)
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_file() => meta.len(),
            Ok(meta) if meta.is_dir() => fs::read_dir(entry.path())
                .map(|inner| {
                    inner
                        .flatten()
                        .take(64)
                        .filter_map(|file| file.metadata().ok())
                        .filter(|meta| meta.is_file())
                        .map(|meta| meta.len())
                        .sum()
                })
                .unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// Free bytes on the volume holding `path` (or its nearest existing parent).
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(all(feature = "webos", unix))]
    {
        let existing = path.ancestors().find(|p| p.exists())?;
        let c_path = std::ffi::CString::new(existing.as_os_str().as_encoded_bytes()).ok()?;
        let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
            return None;
        }
        #[allow(clippy::unnecessary_cast)]
        Some(stat.f_bavail as u64 * stat.f_frsize as u64)
    }
    #[cfg(not(all(feature = "webos", unix)))]
    {
        let _ = path;
        None
    }
}

fn storage(directory: &Path) -> Event {
    Event::Storage {
        used: directory_size(directory),
        free: free_space(directory),
    }
}

fn delete_wallpaper(directory: &Path, id: &str, selected: &str) -> Result<(), String> {
    if id == selected || !valid_id(id) || !real_directory(directory) {
        return Err("Background cannot be deleted".into());
    }
    let path = directory.join(id);
    if !real_directory(&path) {
        return Err("Background directory unavailable".into());
    }
    // Only the strictly validated app-owned directory is removed; symlink
    // entries within it are unlinked, never followed by remove_dir_all.
    fs::remove_dir_all(path).map_err(|error| error.to_string())
}

/// Root Home creates files readable by the same app user after takeover is disabled.
fn create_directory(path: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(path) {
        Ok(()) => inherit_owner(path)?,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && real_directory(path) => {
        }
        Err(error) => return Err(error.to_string()),
    }
    if !real_directory(path) {
        return Err("Wallpaper storage is not a real directory".into());
    }
    Ok(())
}

fn inherit_owner(path: &Path) -> Result<(), String> {
    #[cfg(all(feature = "webos", unix))]
    if unsafe { libc::geteuid() } == 0 {
        use std::os::{fd::AsRawFd, unix::fs::MetadataExt};
        let parent = path.parent().ok_or("Missing wallpaper storage parent")?;
        let owner = fs::symlink_metadata(parent).map_err(|e| e.to_string())?;
        if !owner.is_dir() {
            return Err("Invalid wallpaper storage parent".into());
        }
        use std::os::unix::fs::OpenOptionsExt;
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
            .map_err(|e| e.to_string())?;
        if unsafe { libc::fchown(file.as_raw_fd(), owner.uid(), owner.gid()) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    let _ = path;
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    inherit_owner(path)
}

fn decode(bytes: &[u8]) -> Result<image::RgbImage, String> {
    if bytes.len() > MAX_BODY {
        return Err("Image exceeds 16 MiB".into());
    }
    let format = image::guess_format(bytes).map_err(|_| "Choose a JPEG, PNG or WebP image")?;
    if !matches!(
        format,
        image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP
    ) {
        return Err("Choose a JPEG, PNG or WebP image".into());
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(3840);
    limits.max_image_height = Some(2160);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Invalid image: {e}"))?;
    use image::ImageDecoder;
    let size = decoder.dimensions();
    if size != (1920, 1080) && size != (3840, 2160) {
        return Err("Crop the image to 3840 × 2160 or 1920 × 1080 before uploading".into());
    }
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    let image = crate::hdr::tone_map_if_hdr(bytes, image);
    if (image.width(), image.height()) != size {
        return Err("Unsupported image orientation".into());
    }
    Ok(flatten(&image))
}

/// Composite alpha against the launcher's base instead of exposing transparent pixels as black.
fn flatten(image: &image::DynamicImage) -> image::RgbImage {
    let rgba = image.to_rgba8();
    image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y).0;
        let alpha = p[3] as f32 / 255.;
        image::Rgb(std::array::from_fn(|i| {
            (p[i] as f32 * alpha + [23., 25., 28.][i] * (1. - alpha)).round() as u8
        }))
    })
}

/// Any picture (e.g. from the NAS): fill 16:9 and scale down to 3840 × 2160, or to
/// 1920 × 1080 when smaller. Pictures are never scaled up beyond 1080p's width.
pub fn cover(image: &image::DynamicImage) -> image::RgbImage {
    let (w, h) = (image.width().max(1), image.height().max(1));
    // Largest centred 16:9 region.
    let (cw, ch) = if u64::from(w) * 9 > u64::from(h) * 16 {
        ((u64::from(h) * 16 / 9) as u32, h)
    } else {
        (w, (u64::from(w) * 9 / 16) as u32)
    };
    let cropped = image.crop_imm((w - cw) / 2, (h - ch) / 2, cw.max(1), ch.max(1));
    let (tw, th) = if cw >= 3840 {
        (3840, 2160)
    } else {
        (1920, 1080)
    };
    flatten(&cropped.resize_exact(tw, th, filter_for(cw, tw)))
}

/// Lanczos keeps fine detail sharp when shrinking; Catmull-Rom stays crisp when a small
/// picture has to be enlarged.
fn filter_for(from: u32, to: u32) -> image::imageops::FilterType {
    if from >= to {
        image::imageops::FilterType::Lanczos3
    } else {
        image::imageops::FilterType::CatmullRom
    }
}

/// Any picture in the chosen fit: cover (as `cover`), the whole picture over a blurred and
/// darkened copy of itself, or the whole picture squeezed to 16:9. The same sizes as `cover`.
pub fn fitted(image: &image::DynamicImage, fit: crate::model::WallpaperFit) -> image::RgbImage {
    use crate::model::WallpaperFit;
    let (w, h) = (image.width().max(1), image.height().max(1));
    // Already 16:9 (within a pixel): every fit is the same.
    let ratio_matches = (i64::from(w) * 9 - i64::from(h) * 16).abs() <= 16;
    if fit == WallpaperFit::Fill || ratio_matches {
        return cover(image);
    }
    let (tw, th) = if w >= 3840 || h >= 2160 {
        (3840, 2160)
    } else {
        (1920, 1080)
    };
    if fit == WallpaperFit::Stretch {
        return flatten(&image.resize_exact(tw, th, filter_for(w, tw)));
    }
    // Fit shows the whole picture with black bars, like a TV showing a film.
    let mut canvas = image::RgbImage::new(tw, th);
    let scale = (tw as f32 / w as f32).min(th as f32 / h as f32);
    let inner = flatten(&image.resize(tw, th, filter_for(w, (w as f32 * scale) as u32)));
    let x = (tw - inner.width().min(tw)) / 2;
    let y = (th - inner.height().min(th)) / 2;
    image::imageops::replace(&mut canvas, &inner, i64::from(x), i64::from(y));
    canvas
}

fn shade(image: &mut image::RgbImage) {
    // Same base, image opacity and gradients as tools/assets.mjs. Only source-specific
    // saturation adjustments are omitted for owner-supplied photographs.
    let stops = [
        (0., [13., 16., 19.], 0.24),
        (0.19, [14., 17., 21.], 0.08),
        (0.35, [15., 17., 20.], 0.35),
        (0.63, [17., 19., 23.], 0.86),
        (0.85, [23., 25., 29.], 0.92157),
        (1., [23., 25., 29.], 0.96078),
    ];
    let (last_x, last_y) = (
        (image.width() - 1).max(1) as f32,
        (image.height() - 1).max(1) as f32,
    );
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let y = y as f32 / last_y;
        let pair = stops.windows(2).find(|s| y <= s[1].0).unwrap();
        let t = (y - pair[0].0) / (pair[1].0 - pair[0].0);
        let alpha = pair[0].2 * (1. - t) + pair[1].2 * t;
        let horizontal = 0.42 * (1. - x as f32 / (last_x * 0.75)).max(0.);
        for i in 0..3 {
            let base = pixel[i] as f32 * 0.92 + [23., 25., 28.][i] * 0.08;
            let base = base * (1. - horizontal) + [17., 20., 23.][i] * horizontal;
            // SVG gradients interpolate premultiplied colors.
            let gradient = pair[0].1[i] * pair[0].2 * (1. - t) + pair[1].1[i] * pair[1].2 * t;
            pixel[i] = (base * (1. - alpha) + gradient).round() as u8;
        }
    }
}

/// The subtle gradient for photographs: no grey veil and an untouched middle. Only the top
/// (header, greeting and widgets) and the bottom (dock) darken, each just as much as this photo
/// needs for white text there: its bright parts, the 90th percentile of luma, end up below a
/// fixed level.
fn shade_photo(image: &mut image::RgbImage) {
    const BASE: [f32; 3] = [13., 16., 19.];
    let (width, height) = image.dimensions();
    let luma = |pixel: &image::Rgb<u8>| {
        0.2126 * f32::from(pixel[0]) + 0.7152 * f32::from(pixel[1]) + 0.0722 * f32::from(pixel[2])
    };
    let bright = |rows: std::ops::Range<u32>| {
        let mut histogram = [0u32; 256];
        let mut count = 0;
        for y in rows.step_by(2) {
            for x in (0..width).step_by(2) {
                histogram[luma(image.get_pixel(x, y)).round().min(255.) as usize] += 1;
                count += 1;
            }
        }
        let mut seen = 0;
        let level = histogram
            .iter()
            .position(|bin| {
                seen += bin;
                seen * 10 >= count * 9
            })
            .unwrap_or(255);
        (level as f32 / 255.).max(0.001)
    };
    let top = (1. - 0.42 / bright(0..height * 45 / 100)).clamp(0.18, 0.72);
    let bottom = (1. - 0.5 / bright(height * 72 / 100..height)).clamp(0.12, 0.6);
    let (last_x, last_y) = ((width - 1).max(1) as f32, (height - 1).max(1) as f32);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let (x, y) = (x as f32 / last_x, y as f32 / last_y);
        // Strongest at the top left, where the greeting sits.
        let upper =
            top * (1. - y / 0.58).max(0.).powf(1.6) * (0.72 + 0.28 * (1. - x / 0.65).max(0.));
        let t = ((y - 0.6) / 0.4).clamp(0., 1.);
        let lower = bottom * t * t * (3. - 2. * t);
        let alpha = 1. - (1. - upper) * (1. - lower);
        for (channel, base) in pixel.0.iter_mut().zip(BASE) {
            *channel = (f32::from(*channel) * (1. - alpha) + base * alpha).round() as u8;
        }
    }
}

/// Writes the subtle variant of an upload that predates it, from its unshaded original. Both
/// files appear complete or not at all.
fn prepare_subtle(directory: &Path) -> Result<(), String> {
    let bytes = fs::read(directory.join("original.jpg")).map_err(|e| e.to_string())?;
    let mut image = decode(&bytes)?;
    shade_photo(&mut image);
    let jpeg = jpeg(&image, 94)?;
    let decoded = image::load_from_memory(&jpeg).map_err(|error| error.to_string())?;
    let mut png = std::io::Cursor::new(Vec::new());
    crate::glass_backdrop::prepare(decoded)
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    let target = directory.join(SUBTLE);
    let sidecar = crate::glass_backdrop::sidecar_path(&target);
    let staged = directory.join(".subtle.jpg");
    let staged_sidecar = crate::glass_backdrop::sidecar_path(&staged);
    for file in [&staged, &staged_sidecar] {
        let _ = fs::remove_file(file);
    }
    write_new(&staged_sidecar, png.get_ref())?;
    write_new(&staged, &jpeg)?;
    // The sidecar first: an image is only discovered once its glass backdrop is in place.
    fs::rename(&staged_sidecar, &sidecar).map_err(|e| e.to_string())?;
    fs::rename(&staged, &target).map_err(|e| e.to_string())
}

fn jpeg(image: &image::RgbImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(image)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn store(directory: &Path, bytes: &[u8], valid: impl Fn() -> bool) -> Result<Wallpaper, String> {
    if catalog(directory).len() >= MAX_WALLPAPERS {
        return Err("The wallpaper gallery is full (20 images)".into());
    }
    let full = decode(bytes)?;
    let id = format!("custom-{}", random_id()?);
    write_item(directory, id, full, valid)
}

/// A picture from the NAS, prepared like an upload into the NAS cache directory, which keeps
/// only the newest few.
/// A JPEG, PNG or WebP picture from outside, upright, within memory limits.
fn decode_remote(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let format = image::guess_format(bytes).map_err(|_| "Not a JPEG, PNG or WebP picture")?;
    if !matches!(
        format,
        image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP
    ) {
        return Err("Not a JPEG, PNG or WebP picture".into());
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(320 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    use image::ImageDecoder;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(crate::hdr::tone_map_if_hdr(bytes, image))
}

/// A small 16:9 preview (JPEG) of a NAS picture for the folder browser.
pub fn remote_thumbnail(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let image = decode_remote(bytes)?;
    let (w, h) = (image.width().max(1), image.height().max(1));
    let (cw, ch) = if u64::from(w) * 9 > u64::from(h) * 16 {
        ((u64::from(h) * 16 / 9) as u32, h)
    } else {
        (w, (u64::from(w) * 9 / 16) as u32)
    };
    let cropped = image.crop_imm((w - cw) / 2, (h - ch) / 2, cw.max(1), ch.max(1));
    drop(image);
    jpeg(
        &flatten(&cropped.resize_exact(480, 270, filter_for(cw, 480))),
        82,
    )
}

pub fn prepare_remote(
    directory: &Path,
    bytes: &[u8],
    fit: crate::model::WallpaperFit,
) -> Result<Wallpaper, String> {
    let image = decode_remote(bytes)?;
    let full = fitted(&image, fit);
    drop(image);
    if let Some(parent) = directory.parent()
        && !parent.exists()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    create_directory(directory)?;
    // Keep the two newest: the current picture and the one it may still be fading from.
    keep_newest_remote(directory, 1);
    let id = format!("nas-{}", random_id()?);
    write_item(directory, id, full, || true)
}

/// Prepares a NAS picture without removing others (the kept-ready pool).
pub fn prepare_pooled(
    directory: &Path,
    bytes: &[u8],
    fit: crate::model::WallpaperFit,
) -> Result<Wallpaper, String> {
    let image = decode_remote(bytes)?;
    let full = fitted(&image, fit);
    drop(image);
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let id = format!("nas-{}", random_id()?);
    write_item(directory, id, full, || true)
}

/// Removes prepared NAS pictures in `directory` except the `keep` newest.
pub fn keep_newest_remote(directory: &Path, keep: usize) {
    let mut old: Vec<_> = fs::read_dir(directory)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("nas-"))
                .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
                .collect()
        })
        .unwrap_or_default();
    old.sort();
    for (_, path) in old.iter().rev().skip(keep) {
        let _ = fs::remove_dir_all(path);
    }
}

fn write_item(
    directory: &Path,
    id: String,
    full: image::RgbImage,
    valid: impl Fn() -> bool,
) -> Result<Wallpaper, String> {
    // 4K pictures also keep @2x variants, used when the TV draws at 3840 × 2160.
    let uhd = full.width() >= 3840;
    let mut variants = Vec::new();
    let mut image = if uhd {
        let base =
            image::imageops::resize(&full, 1920, 1080, image::imageops::FilterType::Lanczos3);
        variants.push(("original@2x.jpg", jpeg(&full, 92)?));
        let mut photo = full.clone();
        shade_photo(&mut photo);
        variants.push(("subtle@2x.jpg", jpeg(&photo, 92)?));
        drop(photo);
        let mut shaded = full;
        shade(&mut shaded);
        variants.push(("wallpaper@2x.jpg", jpeg(&shaded, 92)?));
        base
    } else {
        full
    };
    let original = jpeg(&image, 94)?;
    let mut photo = image.clone();
    shade_photo(&mut photo);
    let subtle = jpeg(&photo, 94)?;
    let thumbnail =
        image::imageops::resize(&image, 480, 270, image::imageops::FilterType::Triangle);
    shade(&mut image);
    let image = jpeg(&image, 94)?;
    let thumbnail = jpeg(&thumbnail, 82)?;
    if !valid() {
        return Err("Upload session ended".into());
    }
    let parent = directory
        .parent()
        .ok_or("Missing wallpaper directory parent")?;
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if !real_directory(parent) {
        return Err("Invalid wallpaper storage parent".into());
    }
    create_directory(directory)?;
    let staging = directory.join(format!(".{id}"));
    create_directory(&staging)?;
    let item = Wallpaper {
        id: id.clone(),
        directory: directory.join(&id),
        has_original: true,
        has_subtle: true,
    };
    let result = (|| {
        write_new(&staging.join("wallpaper.jpg"), &image)?;
        write_new(&staging.join("original.jpg"), &original)?;
        write_new(&staging.join("thumbnail.jpg"), &thumbnail)?;
        write_new(&staging.join(SUBTLE), &subtle)?;
        for (name, bytes) in &variants {
            write_new(&staging.join(name), bytes)?;
        }
        // Derive from the final JPEG bytes, just like legacy rendering, without
        // adding blur/decode work to the SDL thread on the next app start.
        for (name, bytes) in [
            ("wallpaper.jpg", &image),
            ("original.jpg", &original),
            (SUBTLE, &subtle),
        ] {
            if !valid() {
                return Err("Upload session ended".into());
            }
            let decoded = image::load_from_memory(bytes).map_err(|error| error.to_string())?;
            let atlas = crate::glass_backdrop::prepare(decoded);
            let mut png = std::io::Cursor::new(Vec::new());
            atlas
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|error| error.to_string())?;
            write_new(
                &crate::glass_backdrop::sidecar_path(&staging.join(name)),
                png.get_ref(),
            )?;
        }
        write_new(
            &staging.join("metadata.json"),
            &serde_json::to_vec(&item).map_err(|e| e.to_string())?,
        )?;
        if !valid() {
            return Err("Upload session ended".into());
        }
        fs::rename(&staging, &item.directory).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        // Only the files and fresh directory created by this operation.
        for file in [
            "wallpaper.jpg",
            "original.jpg",
            "thumbnail.jpg",
            SUBTLE,
            "wallpaper.glass.png",
            "original.glass.png",
            "subtle.glass.png",
            "metadata.json",
            "original@2x.jpg",
            "subtle@2x.jpg",
            "wallpaper@2x.jpg",
        ] {
            let _ = fs::remove_file(staging.join(file));
        }
        let _ = fs::remove_dir(&staging);
    }
    result.map(|()| item)
}

fn worker(
    directory: &Path,
    desired: &AtomicU64,
    sender: &mpsc::SyncSender<Event>,
    updates: &mpsc::Receiver<Command>,
    loopback_only: bool,
) {
    let report = || {
        sender.send(Event::Catalog(catalog(directory))).is_ok()
            && sender.send(storage(directory)).is_ok()
    };
    if !report() {
        return;
    }
    let update = |command| match command {
        Command::Wake => true,
        Command::Delete { id, selected } => {
            let result = delete_wallpaper(directory, &id, &selected);
            sender.send(Event::Deleted(id, result)).is_ok() && report()
        }
        Command::DeleteAll => {
            let result = if real_directory(directory) {
                fs::remove_dir_all(directory).map_err(|e| e.to_string())
            } else {
                Ok(())
            };
            sender.send(Event::Cleared(result)).is_ok() && report()
        }
        Command::PrepareSubtle => {
            let missing: Vec<_> = catalog(directory)
                .into_iter()
                .filter(|item| item.has_original && !item.has_subtle)
                .collect();
            for item in &missing {
                if let Err(error) = prepare_subtle(&item.directory) {
                    eprintln!("Luma wallpapers: subtle variant of {}: {error}", item.id);
                }
            }
            missing.is_empty() || sender.send(Event::Catalog(catalog(directory))).is_ok()
        }
    };
    let mut handled = 0;
    loop {
        // Finish queued mutations before starting another upload session.
        for command in updates.try_iter() {
            if !update(command) {
                return;
            }
        }
        let generation = desired.load(Ordering::Acquire);
        if generation == STOP {
            break;
        }
        if generation == 0 || generation == handled {
            match updates.recv() {
                Ok(command) => {
                    if !update(command) {
                        break;
                    }
                }
                Err(_) => break,
            }
            continue;
        }
        handled = generation;
        let opened = (|| {
            let listener = listen(loopback_only)?;
            let token = random_token()?;
            let address = listener.local_addr().map_err(|e| e.to_string())?;
            let info = session(address, &token)?;
            Ok::<_, String>((listener, token, address, info))
        })();
        let (listener, token, address, info) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                let _ = sender.send(Event::Session(generation, Err(error)));
                continue;
            }
        };
        if sender.send(Event::Session(generation, Ok(info))).is_err() {
            break;
        }
        let deadline = Instant::now() + SESSION_TIME;
        let mut requests = 0;
        while desired.load(Ordering::Acquire) == generation
            && Instant::now() < deadline
            && requests < SESSION_REQUEST_LIMIT
        {
            match listener.accept() {
                Ok((mut stream, peer)) => {
                    if !local_peer(peer.ip()) {
                        continue;
                    }
                    requests += 1;
                    let valid = || {
                        desired.load(Ordering::Acquire) == generation && Instant::now() < deadline
                    };
                    match serve(&mut stream, &address.to_string(), &token, directory, valid) {
                        Ok(true) => {
                            if !report() {
                                return;
                            }
                        }
                        Ok(false) => {}
                        Err(error) => eprintln!("Luma wallpaper upload: {error}"),
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25))
                }
                Err(error) => {
                    eprintln!("Luma wallpaper server: {error}");
                    break;
                }
            }
        }
        drop(listener);
        if sender.send(Event::Ended(generation)).is_err() {
            break;
        }
    }
}

fn request(
    reader: &mut impl Read,
    valid: &impl Fn() -> bool,
    deadline: Instant,
) -> Result<Request, String> {
    crate::companion::request(reader, valid, deadline, MAX_BODY, "Image exceeds 16 MiB")
}

fn serve(
    stream: &mut TcpStream,
    host: &str,
    token: &str,
    directory: &Path,
    valid: impl Fn() -> bool,
) -> Result<bool, String> {
    stream
        .set_read_timeout(Some(Duration::from_millis(100)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + REQUEST_TIME;
    let mut reader = BufReader::new(&mut *stream);
    let request = match request(&mut reader, &valid, deadline) {
        Ok(request) => request,
        Err(error) => {
            error_response(stream, "400 Bad Request", &error)?;
            return Ok(false);
        }
    };
    if request.foreign(host) {
        error_response(stream, "403 Forbidden", "Open the address shown on your TV")?;
        return Ok(false);
    }
    if !valid() {
        return Err("Upload session ended".into());
    }
    if request.method == "GET" && request.length == 0 && request.target == format!("/{token}") {
        redirect_to_page(stream, token)?;
        return Ok(false);
    }
    let Some(route) = request.target.strip_prefix(&format!("/{token}/")) else {
        error_response(stream, "404 Not Found", "Upload session not found")?;
        return Ok(false);
    };
    if request.method == "GET" && request.length == 0 {
        if route == "info.json" {
            let body = serde_json::json!({"path": directory.to_string_lossy()}).to_string();
            response(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )?;
            return Ok(false);
        }
        let (kind, body): (&str, &[u8]) = match route {
            "" => (
                "text/html; charset=utf-8",
                include_bytes!("../assets/wallpaper-upload/index.html"),
            ),
            "app.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../assets/wallpaper-upload/app.css"),
            ),
            "app.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/wallpaper-upload/app.js"),
            ),
            "crop.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/wallpaper-upload/crop.js"),
            ),
            "storage.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/wallpaper-upload/storage.js"),
            ),
            "luma-mark.svg" => ("image/svg+xml", include_bytes!("../assets/app-icon.svg")),
            _ => {
                error_response(stream, "404 Not Found", "Not found")?;
                return Ok(false);
            }
        };
        response(stream, "200 OK", kind, body)?;
        return Ok(false);
    }
    if request.method != "POST"
        || route != "upload"
        || request.headers.get("x-luma-upload").map(String::as_str) != Some(token)
    {
        error_response(stream, "403 Forbidden", "Invalid upload request")?;
        return Ok(false);
    }
    if !request
        .headers
        .get("content-type")
        .is_some_and(|value| matches!(value.as_str(), "image/jpeg" | "image/png" | "image/webp"))
    {
        error_response(
            stream,
            "415 Unsupported Media Type",
            "Choose a JPEG, PNG or WebP image",
        )?;
        return Ok(false);
    }
    let mut body = vec![0; request.length];
    read_exact(&mut reader, &mut body, &valid, deadline)?;
    drop(reader);
    match store(directory, &body, valid) {
        Ok(item) => {
            // The commit succeeded even if the phone disconnects before receiving its reply.
            let _ = response(
                stream,
                "201 Created",
                "application/json; charset=utf-8",
                serde_json::json!({"id":item.id}).to_string().as_bytes(),
            );
            Ok(true)
        }
        Err(error) => {
            error_response(stream, "422 Unprocessable Content", &error)?;
            Ok(false)
        }
    }
}

#[cfg(test)]
#[path = "wallpapers-tests.rs"]
mod tests;
