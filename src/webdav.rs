//! Background pictures from a WebDAV folder, e.g. on a Synology NAS (WebDAV Server package,
//! http on port 5005). The worker scans the folder and its subfolders (PROPFIND, depth 1 per
//! folder), downloads one random picture of the chosen ones, prepares it like an upload into
//! the NAS cache and reports how long that took. A second worker makes small previews for the
//! folder browser in Settings › Backgrounds › NAS pictures.
//! Credentials stay on the TV; nothing here runs on the SDL thread.

use crate::model::BackgroundType;
use crate::model::WebDavSettings;
use crate::wallpapers::Wallpaper;
use std::{
    collections::{BTreeSet, VecDeque},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

const MAX_LISTING: u64 = 4 * 1024 * 1024;
const MAX_PICTURE: u64 = 40 * 1024 * 1024;
const LISTING_TTL: Duration = Duration::from_secs(10 * 60);
const MAX_FILES: usize = 5000;
const MAX_FOLDERS: usize = 400;
const MAX_DEPTH: usize = 6;
/// The whole scan, for the TV and for the phone page's connection test.
pub const SCAN_TIME: Duration = Duration::from_secs(40);
pub const TEST_TIME: Duration = Duration::from_secs(12);
/// Previews asked for at once; the browser asks again as focus moves.
const MAX_WANTED: usize = 120;

/// What a NAS folder holds. Paths are decoded, relative to the folder address, use `/`, and
/// folders end with `/`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub folders: Vec<String>,
    pub pictures: Vec<String>,
    /// Videos for the experimental video background (MP4, MKV, MOV, WebM, M4V).
    pub videos: Vec<String>,
    /// Other files (documents, archives…); hidden and system files are not counted.
    pub others: usize,
    /// The scan stopped at a limit (time, folders, files or an unreadable subfolder).
    pub partial: bool,
    /// Pictures that already have a preview in the cache.
    pub previews: Vec<String>,
}

impl Catalog {
    /// Folders and pictures directly inside `folder` ("" is the start folder).
    pub fn children(&self, folder: &str) -> (Vec<&str>, Vec<&str>) {
        let direct = |path: &&String| {
            path.strip_prefix(folder).is_some_and(|rest| {
                let rest = rest.trim_end_matches('/');
                !rest.is_empty() && !rest.contains('/')
            })
        };
        (
            self.folders
                .iter()
                .filter(direct)
                .map(String::as_str)
                .collect(),
            self.pictures
                .iter()
                .filter(direct)
                .map(String::as_str)
                .collect(),
        )
    }

    /// The videos rotation may use, from the chosen folders (all when nothing is chosen).
    pub fn chosen_videos(&self, selection: &[String]) -> Vec<&str> {
        self.videos
            .iter()
            .filter(|path| selection.is_empty() || included(path, selection))
            .map(String::as_str)
            .collect()
    }

    /// The pictures rotation may use: all of them when nothing is chosen.
    pub fn chosen(&self, selection: &[String]) -> Vec<&str> {
        self.pictures
            .iter()
            .filter(|path| selection.is_empty() || included(path, selection))
            .map(String::as_str)
            .collect()
    }
}

/// Whether `path` is chosen itself or lies in a chosen folder.
pub fn included(path: &str, selection: &[String]) -> bool {
    selection
        .iter()
        .any(|chosen| chosen == path || (chosen.ends_with('/') && path.starts_with(chosen)))
}

/// The last part of a path, for display.
pub fn name(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

/// The folder a path is in ("" for the start folder).
pub fn parent(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    trimmed.rfind('/').map_or("", |index| &path[..=index])
}

pub enum Command {
    /// Download one random chosen picture, not `exclude` (the current one) when there is a
    /// choice.
    Pick {
        settings: WebDavSettings,
        selection: Vec<String>,
        exclude: String,
        fit: crate::model::WallpaperFit,
        /// Pictures, videos or both (videos are experimental).
        kind: crate::model::BackgroundType,
        /// How many prepared pictures to keep ready on the TV (0: none).
        pool: usize,
    },
    /// Scan the folder again and report what it holds.
    Check(WebDavSettings),
}

pub enum Event {
    Ready {
        wallpaper: Wallpaper,
        /// Path of the picture on the NAS, for Settings.
        name: String,
    },
    Listed(Result<Catalog, String>),
    /// A NAS video to play as the background. `url` carries the NAS login for the TV's media
    /// player: never log or save it.
    Video {
        url: String,
        name: String,
        /// The prepared start frame: a picture with the video's name (clip.mp4, clip.jpg).
        poster: Option<Wallpaper>,
    },
    Failed(String),
    /// A preview for this picture is now in the cache.
    Preview(String),
}

#[derive(Default)]
struct Wanted {
    settings: WebDavSettings,
    paths: Vec<String>,
    stop: bool,
}

pub struct Service {
    sender: mpsc::Sender<Command>,
    pub receiver: mpsc::Receiver<Event>,
    pub busy: bool,
    cache: PathBuf,
    wanted: Arc<(Mutex<Wanted>, Condvar)>,
    asked: Vec<String>,
}

impl Service {
    pub fn new(cache: PathBuf) -> Result<Self, String> {
        let (sender, commands) = mpsc::channel();
        let (events, receiver) = mpsc::channel();
        let worker_cache = cache.clone();
        let preview_events = events.clone();
        thread::Builder::new()
            .name("luma-webdav".into())
            .spawn(move || worker(&worker_cache, &commands, &events))
            .map_err(|e| format!("Could not start NAS worker: {e}"))?;
        let wanted = Arc::new((Mutex::new(Wanted::default()), Condvar::new()));
        let preview_wanted = wanted.clone();
        let preview_cache = cache.clone();
        thread::Builder::new()
            .name("luma-webdav-previews".into())
            .spawn(move || previews(&preview_cache, &preview_wanted, &preview_events))
            .map_err(|e| format!("Could not start NAS preview worker: {e}"))?;
        Ok(Self {
            sender,
            receiver,
            busy: false,
            cache,
            wanted,
            asked: vec![],
        })
    }

    pub fn send(&mut self, command: Command) {
        if matches!(command, Command::Pick { .. }) {
            self.busy = true;
        }
        let _ = self.sender.send(command);
    }

    /// Previews to make, most important first. Repeating the same list costs nothing.
    pub fn want(&mut self, settings: &WebDavSettings, mut paths: Vec<String>) {
        paths.truncate(MAX_WANTED);
        if paths == self.asked {
            return;
        }
        self.asked = paths.clone();
        let (lock, wake) = &*self.wanted;
        let mut wanted = lock.lock().unwrap();
        wanted.settings = settings.clone();
        wanted.paths = paths;
        wake.notify_all();
    }

    /// Where the preview of a picture is cached.
    pub fn preview_path(&self, settings: &WebDavSettings, path: &str) -> String {
        preview_file(&self.cache, settings, path)
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let (lock, wake) = &*self.wanted;
        lock.lock().unwrap().stop = true;
        wake.notify_all();
    }
}

/// Previously prepared NAS pictures, newest last.
pub fn cached(cache: &Path) -> Vec<Wallpaper> {
    let Ok(entries) = std::fs::read_dir(cache) else {
        return vec![];
    };
    let mut items: Vec<_> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("nas-"))
        .filter(|entry| entry.path().join("wallpaper.jpg").is_file())
        .filter_map(|entry| {
            let modified = entry.metadata().ok()?.modified().ok()?;
            let id = entry.file_name().to_string_lossy().into_owned();
            Some((modified, Wallpaper::remote(id, entry.path())))
        })
        .collect();
    items.sort_by_key(|(modified, _)| *modified);
    items.into_iter().map(|(_, item)| item).collect()
}

fn preview_file(cache: &Path, settings: &WebDavSettings, path: &str) -> PathBuf {
    // FNV-1a: stable across versions, file-name safe.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in settings
        .url
        .trim_end_matches('/')
        .bytes()
        .chain([b'\n'])
        .chain(path.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    cache.join("previews").join(format!("{hash:016x}.jpg"))
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .timeout_connect(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .max_redirects(0)
        .proxy(None)
        .build()
        .new_agent()
}

fn base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[((n >> (18 - i * 6)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn authorization(settings: &WebDavSettings) -> Option<String> {
    (!settings.username.is_empty()).then(|| {
        format!(
            "Basic {}",
            base64(format!("{}:{}", settings.username, settings.password).as_bytes())
        )
    })
}

/// Scheme, host and port of a URL, without a trailing slash.
fn origin(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    let end = rest
        .find('/')
        .map_or(url.len(), |i| url.len() - rest.len() + i);
    Some(&url[..end])
}

/// The path of a URL or of an absolute path, still encoded.
fn path_of(href: &str) -> &str {
    match origin(href) {
        Some(origin) => &href[origin.len()..],
        None => href,
    }
}

pub fn valid_url(url: &str) -> bool {
    origin(url).is_some_and(|origin| {
        let host = origin.split("://").nth(1).unwrap_or("");
        !host.is_empty() && !host.contains(['@', ' ', '?', '#'])
    }) && !url.contains(['\n', '\r', '\t'])
}

/// A folder address as typed: spaces become `%20`, everything else stays as entered.
pub fn normalized_url(url: &str) -> String {
    url.trim().replace(' ', "%20")
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
            && let Ok(value) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(value);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Encodes a decoded relative path for a request, keeping the `/` separators.
fn percent_encode(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn unescape_xml(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Every `href` of a multistatus reply, whatever its namespace prefix.
pub fn hrefs(xml: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("href>") {
        // Must be an opening tag: `<href>` or `<x:href>`, not `</x:href>`.
        let before = &rest[..start];
        let open = before.rfind('<').is_some_and(|lt| {
            let tag = &before[lt + 1..];
            !tag.starts_with('/') && !tag.contains(['>', ' '])
        });
        rest = &rest[start + 5..];
        if !open {
            continue;
        }
        if let Some(end) = rest.find('<') {
            found.push(unescape_xml(rest[..end].trim()));
            rest = &rest[end..];
        }
        if found.len() >= MAX_FILES {
            break;
        }
    }
    found
}

/// Each response of a multistatus reply: its href and whether it is a folder.
fn entries(xml: &str) -> Vec<(String, bool)> {
    xml.split("response>")
        .filter_map(|block| {
            let href = hrefs(block).into_iter().next()?;
            let folder = block.contains("collection") || href.ends_with('/');
            Some((href, folder))
        })
        .collect()
}

pub fn is_video(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".mp4", ".mkv", ".mov", ".webm", ".m4v"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

pub fn is_picture(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn hidden(path: &str) -> bool {
    path.split('/').any(|part| {
        part.starts_with('.') || part == "@eaDir" || part == "#recycle" || part == "#snapshot"
    })
}

/// The URL of a folder or picture below the folder address.
pub fn url_of(settings: &WebDavSettings, path: &str) -> String {
    format!(
        "{}/{}",
        settings.url.trim().trim_end_matches('/'),
        percent_encode(path)
    )
}

/// The video's URL with the NAS login in it, for the TV's media player (which cannot send an
/// Authorization header).
pub fn media_url(settings: &WebDavSettings, path: &str) -> String {
    let url = url_of(settings, path);
    let user = settings.username.trim();
    if user.is_empty() {
        return url;
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return url;
    };
    let encode = |text: &str| {
        text.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                    (byte as char).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect::<String>()
    };
    format!(
        "{scheme}://{}:{}@{rest}",
        encode(user),
        encode(&settings.password)
    )
}

fn propfind(agent: &ureq::Agent, settings: &WebDavSettings, url: &str) -> Result<String, String> {
    let mut request = ureq::http::Request::builder()
        .method("PROPFIND")
        .uri(url)
        .header("Depth", "1")
        .header("Content-Type", "application/xml; charset=utf-8")
        .header("User-Agent", "LumaNative");
    if let Some(auth) = authorization(settings) {
        request = request.header("Authorization", auth);
    }
    let body = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>"#;
    let request = request.body(body).map_err(|e| e.to_string())?;
    let mut response = agent
        .run(request)
        .map_err(|e| connection_error(&e.to_string()))?;
    match response.status().as_u16() {
        207 | 200 => {}
        401 | 403 => return Err("The NAS refused the user name or password.".into()),
        404 => return Err("The NAS folder was not found. Check the folder address.".into()),
        301 | 302 | 307 | 308 => {
            return Err(
                "The NAS redirected the request. Use the exact WebDAV address (http://…:5005/…)."
                    .into(),
            );
        }
        405 => {
            return Err(
                "This address does not accept WebDAV. Use the WebDAV port (http://…:5005/…)."
                    .into(),
            );
        }
        code => return Err(format!("The NAS answered with HTTP {code}.")),
    }
    let mut xml = String::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_LISTING)
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    if !xml.contains("multistatus") {
        return Err(
            "This address answered with a web page, not a WebDAV folder. Use the WebDAV port (http://…:5005/…)."
                .into(),
        );
    }
    Ok(xml)
}

/// Lists the folder and its subfolders, breadth first, within the limits and `time`.
pub fn scan(
    agent: &ureq::Agent,
    settings: &WebDavSettings,
    time: Duration,
) -> Result<Catalog, String> {
    let deadline = Instant::now() + time;
    let base = format!("{}/", settings.url.trim().trim_end_matches('/'));
    let base_path = percent_decode(path_of(&base));
    let mut catalog = Catalog::default();
    let mut folders = BTreeSet::new();
    let mut pictures = BTreeSet::new();
    let mut videos = BTreeSet::new();
    let mut queue = VecDeque::from([(String::new(), 0)]);
    let mut visited = 0;
    while let Some((folder, depth)) = queue.pop_front() {
        if visited >= MAX_FOLDERS || (visited > 0 && Instant::now() >= deadline) {
            catalog.partial = true;
            break;
        }
        visited += 1;
        let xml = match propfind(agent, settings, &url_of(settings, &folder)) {
            Ok(xml) => xml,
            Err(error) if folder.is_empty() => return Err(error),
            Err(_) => {
                catalog.partial = true;
                continue;
            }
        };
        for (href, is_folder) in entries(&xml) {
            let path = percent_decode(path_of(&href));
            let Some(relative) = path.strip_prefix(&base_path) else {
                continue;
            };
            let relative = relative.trim_start_matches('/');
            if relative.trim_end_matches('/') == folder.trim_end_matches('/') || hidden(relative) {
                continue;
            }
            if is_folder {
                let relative = format!("{}/", relative.trim_end_matches('/'));
                if folders.insert(relative.clone()) {
                    if depth + 1 < MAX_DEPTH {
                        queue.push_back((relative, depth + 1));
                    } else {
                        catalog.partial = true;
                    }
                }
            } else if is_picture(relative) {
                if pictures.len() >= MAX_FILES {
                    catalog.partial = true;
                } else {
                    pictures.insert(relative.to_owned());
                }
            } else if is_video(relative) {
                if videos.len() < MAX_FILES {
                    videos.insert(relative.to_owned());
                }
            } else {
                catalog.others += 1;
            }
        }
    }
    catalog.folders = folders.into_iter().collect();
    catalog.pictures = pictures.into_iter().collect();
    catalog.videos = videos.into_iter().collect();
    Ok(catalog)
}

/// A one-line result for the phone page.
pub fn summary(catalog: &Catalog) -> String {
    let more = if catalog.partial { "+" } else { "" };
    if catalog.pictures.is_empty() {
        format!(
            "Connected, but no JPEG, PNG or WebP pictures were found ({}{more} folders).",
            catalog.folders.len()
        )
    } else {
        format!(
            "Connected · {}{more} pictures · {} videos · {} other files in {} folders.",
            catalog.pictures.len(),
            catalog.videos.len(),
            catalog.others,
            catalog.folders.len() + 1
        )
    }
}

fn connection_error(error: &str) -> String {
    if error.contains("certificate") || error.contains("Certificate") {
        "The NAS certificate is not trusted. Use the http address on port 5005 instead.".into()
    } else if error.contains("resolve") || error.contains("dns") || error.contains("Dns") {
        "The NAS name could not be found. Use its IP address.".into()
    } else {
        format!("The NAS could not be reached: {error}")
    }
}

fn download(agent: &ureq::Agent, settings: &WebDavSettings, url: &str) -> Result<Vec<u8>, String> {
    let mut request = ureq::http::Request::builder()
        .method("GET")
        .uri(url)
        .header("User-Agent", "LumaNative");
    if let Some(auth) = authorization(settings) {
        request = request.header("Authorization", auth);
    }
    let request = request.body(()).map_err(|e| e.to_string())?;
    let mut response = agent
        .run(request)
        .map_err(|e| connection_error(&e.to_string()))?;
    if response.status().as_u16() != 200 {
        return Err(format!(
            "The NAS answered with HTTP {}.",
            response.status().as_u16()
        ));
    }
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_PICTURE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PICTURE {
        return Err("The picture is larger than 40 MiB.".into());
    }
    Ok(bytes)
}

/// NAS pictures already shown in this round of the shuffle bag (one path per line).
const SHUFFLE_FILE: &str = "shuffle.txt";
const VIDEO_SHUFFLE_FILE: &str = "shuffle-videos.txt";

fn with_previews(cache: &Path, settings: &WebDavSettings, mut catalog: Catalog) -> Catalog {
    catalog.previews = catalog
        .pictures
        .iter()
        .filter(|path| preview_file(cache, settings, path).is_file())
        .cloned()
        .collect();
    catalog
}

fn worker(cache: &Path, commands: &mpsc::Receiver<Command>, events: &mpsc::Sender<Event>) {
    let agent = agent();
    let mut listing: Option<(String, Instant, Catalog)> = None;
    let mut last = String::new();
    let mut bag: Vec<String> = std::fs::read_to_string(cache.join(SHUFFLE_FILE))
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default();
    let mut video_bag: Vec<String> = std::fs::read_to_string(cache.join(VIDEO_SHUFFLE_FILE))
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default();
    // Kept-ready pictures are prepared one at a time while no command waits.
    let mut refill: Option<Refill> = None;
    loop {
        let command = if refill.is_some() {
            match commands.recv_timeout(Duration::from_millis(300)) {
                Ok(command) => command,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let job = refill.take().unwrap();
                    if refill_pool(&agent, cache, &mut listing, &mut bag, &last, &job) {
                        refill = Some(job);
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match commands.recv() {
                Ok(command) => command,
                Err(_) => break,
            }
        };
        let (settings, pick, selection, exclude, fit, kind, pool) = match command {
            Command::Pick {
                settings,
                selection,
                exclude,
                fit,
                kind,
                pool,
            } => (settings, true, selection, exclude, fit, kind, pool),
            Command::Check(settings) => {
                listing = None;
                let (fit, kind) = Default::default();
                (settings, false, vec![], String::new(), fit, kind, 0)
            }
        };
        if !settings.configured() || !valid_url(&settings.url) {
            let _ = events.send(if pick {
                Event::Failed("Set up the NAS folder from the phone page first.".into())
            } else {
                Event::Listed(Err("No NAS folder is set up.".into()))
            });
            continue;
        }
        let started = Instant::now();
        if pick {
            if pool == 0 {
                let _ = std::fs::remove_dir_all(cache.join(POOL_DIR));
            } else {
                refill = Some(Refill {
                    settings: settings.clone(),
                    selection: selection.clone(),
                    fit,
                    size: pool,
                });
            }
        }
        // A kept-ready picture shows at once, without waiting for the NAS.
        let picture = match kind {
            BackgroundType::Pictures => true,
            BackgroundType::Videos => false,
            BackgroundType::Both => !crate::wallpaper_cycle::coin(),
        };
        if pick && pool > 0 && picture {
            let current = if exclude.is_empty() { &last } else { &exclude };
            if let Some((wallpaper, name)) =
                take_pooled(cache, &pool_key(&settings, fit), &selection, current)
            {
                eprintln!(
                    "Luma NAS: {name} from the kept pictures in {} ms",
                    started.elapsed().as_millis()
                );
                last = name.clone();
                let _ = events.send(Event::Ready { wallpaper, name });
                continue;
            }
        }
        let key = format!("{}\n{}", settings.url, settings.username);
        let fresh = listing
            .as_ref()
            .is_some_and(|(k, at, _)| *k == key && at.elapsed() < LISTING_TTL);
        if !fresh {
            match scan(&agent, &settings, SCAN_TIME) {
                Ok(catalog) => {
                    let catalog = with_previews(cache, &settings, catalog);
                    if pick {
                        let _ = events.send(Event::Listed(Ok(catalog.clone())));
                    }
                    listing = Some((key, Instant::now(), catalog));
                }
                Err(error) => {
                    let _ = events.send(if pick {
                        Event::Failed(error)
                    } else {
                        Event::Listed(Err(error))
                    });
                    continue;
                }
            }
        }
        let catalog = &listing.as_ref().unwrap().2;
        if !pick {
            let _ = events.send(Event::Listed(Ok(catalog.clone())));
            continue;
        }
        // Experimental video background: Videos always, Both about half of the time.
        let videos = catalog.chosen_videos(&selection);
        let want_video = match kind {
            BackgroundType::Pictures => false,
            BackgroundType::Videos => true,
            BackgroundType::Both => {
                crate::wallpaper_cycle::coin() || catalog.chosen(&selection).is_empty()
            }
        };
        if want_video && !videos.is_empty() {
            let names: Vec<String> = videos.iter().map(|path| path.to_string()).collect();
            let path = crate::wallpaper_cycle::shuffle(&names, &mut video_bag, &last)
                .unwrap_or_else(|| names[0].clone());
            let _ = std::fs::write(
                cache.join(VIDEO_SHUFFLE_FILE),
                video_bag.join(
                    "
",
                ),
            );
            eprintln!("Luma NAS: video {path}");
            let poster = poster(&agent, cache, &settings, catalog, &path, fit);
            last = path.clone();
            let _ = events.send(Event::Video {
                url: media_url(&settings, &path),
                name: path,
                poster,
            });
            continue;
        }
        if want_video && kind == BackgroundType::Videos {
            let _ = events.send(Event::Failed(
                "No MP4, MKV, MOV or WebM videos were found in the chosen NAS folders.".into(),
            ));
            continue;
        }
        let files = catalog.chosen(&selection);
        if files.is_empty() {
            let _ = events.send(Event::Failed(if catalog.pictures.is_empty() {
                "The NAS folder has no JPEG, PNG or WebP pictures.".into()
            } else {
                "None of the chosen NAS pictures were found.".into()
            }));
            continue;
        }
        // Shuffle bag, kept in the cache folder: every picture once before any repeats.
        let names: Vec<String> = files.iter().map(|path| path.to_string()).collect();
        let current = if exclude.is_empty() { &last } else { &exclude };
        let Some(path) = crate::wallpaper_cycle::shuffle(&names, &mut bag, current)
            .or_else(|| names.first().cloned())
        else {
            continue;
        };
        let _ = std::fs::write(cache.join(SHUFFLE_FILE), bag.join("\n"));
        let result = download(&agent, &settings, &url_of(&settings, &path))
            .and_then(|bytes| crate::wallpapers::prepare_remote(cache, &bytes, fit));
        match result {
            Ok(wallpaper) => {
                eprintln!(
                    "Luma NAS: {path} ready in {} ms",
                    started.elapsed().as_millis()
                );
                last = path.clone();
                let _ = events.send(Event::Ready {
                    wallpaper,
                    name: path,
                });
            }
            Err(error) => {
                let _ = events.send(Event::Failed(error));
            }
        }
    }
}

/// Prepared pictures kept on the TV, so the next one shows at once.
const POOL_DIR: &str = "pool";
const POOL_SOURCE: &str = "source.txt";

struct Refill {
    settings: WebDavSettings,
    selection: Vec<String>,
    fit: crate::model::WallpaperFit,
    size: usize,
}

/// Which NAS folder and fit a kept picture was prepared for. The address and login are hashed,
/// never saved in clear.
fn pool_key(settings: &WebDavSettings, fit: crate::model::WallpaperFit) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in settings
        .url
        .trim_end_matches('/')
        .bytes()
        .chain([b'\n'])
        .chain(settings.username.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x} {fit:?}")
}

/// Kept pictures for this folder, fit and choice, oldest first, with their NAS paths. Others
/// (another folder, fit or choice, or half written) are removed.
fn pooled(cache: &Path, key: &str, selection: &[String]) -> Vec<(PathBuf, String)> {
    let Ok(entries) = std::fs::read_dir(cache.join(POOL_DIR)) else {
        return vec![];
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(source) = std::fs::read_to_string(path.join(POOL_SOURCE)) else {
            // Still being written (or its staging folder): only clear it out when stale.
            let stale = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.elapsed().ok())
                .is_some_and(|age| age > Duration::from_secs(600));
            if stale {
                let _ = std::fs::remove_dir_all(&path);
            }
            continue;
        };
        let mut lines = source.lines();
        let (owner, name) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
        let chosen = selection.is_empty() || included(name, selection);
        if owner == key && !name.is_empty() && chosen && path.join("wallpaper.jpg").is_file() {
            let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
            items.push((modified, path, name.to_owned()));
        } else {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
    items.sort();
    items
        .into_iter()
        .map(|(_, path, name)| (path, name))
        .collect()
}

/// Moves the oldest kept picture (not the one on screen) next to the shown ones.
fn take_pooled(
    cache: &Path,
    key: &str,
    selection: &[String],
    current: &str,
) -> Option<(Wallpaper, String)> {
    let (directory, name) = pooled(cache, key, selection)
        .into_iter()
        .find(|(_, name)| name != current)?;
    // The TV keeps the picture on screen (to fade from) and the new one.
    crate::wallpapers::keep_newest_remote(cache, 1);
    let id = directory.file_name()?.to_string_lossy().into_owned();
    let target = cache.join(&id);
    std::fs::rename(&directory, &target).ok()?;
    // A new file marks the folder as the newest shown picture.
    let _ = std::fs::remove_file(target.join(POOL_SOURCE));
    let _ = std::fs::write(target.join("shown"), b"");
    Some((Wallpaper::remote(id, target), name))
}

/// Start frames of videos, kept like the ready pictures.
const POSTER_DIR: &str = "posters";
const MAX_POSTERS: usize = 20;

/// The picture with the same name as `video` (clip.mp4 → clip.jpg), if the folder has one.
pub fn poster_of<'a>(catalog: &'a Catalog, video: &str) -> Option<&'a str> {
    let stem = video.rsplit_once('.').map_or(video, |(stem, _)| stem);
    catalog.pictures.iter().map(String::as_str).find(|picture| {
        picture
            .rsplit_once('.')
            .is_some_and(|(other, _)| other == stem)
    })
}

/// The prepared start frame for `video`: from the TV when it was prepared before, otherwise
/// downloaded and prepared now. None when the video has no same-name picture.
fn poster(
    agent: &ureq::Agent,
    cache: &Path,
    settings: &WebDavSettings,
    catalog: &Catalog,
    video: &str,
    fit: crate::model::WallpaperFit,
) -> Option<Wallpaper> {
    let picture = poster_of(catalog, video)?;
    let directory = cache.join(POSTER_DIR);
    let source = format!("{}\n{picture}\n", pool_key(settings, fit));
    let known = std::fs::read_dir(&directory).ok().and_then(|entries| {
        entries.flatten().map(|entry| entry.path()).find(|path| {
            std::fs::read_to_string(path.join(POOL_SOURCE)).is_ok_and(|text| text == source)
                && path.join("wallpaper.jpg").is_file()
        })
    });
    if let Some(path) = known {
        eprintln!("Luma NAS: start frame {picture} from the TV");
        // A new file marks it as recently used.
        let _ = std::fs::remove_file(path.join("shown"));
        let _ = std::fs::write(path.join("shown"), b"");
        let id = path.file_name()?.to_string_lossy().into_owned();
        return Some(Wallpaper::remote(id, path));
    }
    let started = Instant::now();
    let result = download(agent, settings, &url_of(settings, picture))
        .and_then(|bytes| crate::wallpapers::prepare_pooled(&directory, &bytes, fit));
    match result {
        Ok(wallpaper) => {
            let _ = std::fs::write(wallpaper.directory.join(POOL_SOURCE), source);
            crate::wallpapers::keep_newest_remote(&directory, MAX_POSTERS);
            eprintln!(
                "Luma NAS: start frame {picture} ready in {} ms",
                started.elapsed().as_millis()
            );
            Some(wallpaper)
        }
        Err(error) => {
            eprintln!("Luma NAS: start frame {picture} failed: {error}");
            None
        }
    }
}

/// Prepares one more kept picture. Returns whether the pool still needs more.
fn refill_pool(
    agent: &ureq::Agent,
    cache: &Path,
    listing: &mut Option<(String, Instant, Catalog)>,
    bag: &mut Vec<String>,
    last: &str,
    job: &Refill,
) -> bool {
    let settings = &job.settings;
    let key = pool_key(settings, job.fit);
    let pool = pooled(cache, &key, &job.selection);
    if pool.len() >= job.size || !settings.configured() || !valid_url(&settings.url) {
        return false;
    }
    let listing_key = format!("{}\n{}", settings.url, settings.username);
    let fresh = listing
        .as_ref()
        .is_some_and(|(k, at, _)| *k == listing_key && at.elapsed() < LISTING_TTL);
    if !fresh {
        match scan(agent, settings, SCAN_TIME) {
            Ok(catalog) => {
                *listing = Some((
                    listing_key,
                    Instant::now(),
                    with_previews(cache, settings, catalog),
                ))
            }
            Err(error) => {
                eprintln!("Luma NAS: kept pictures not refilled: {error}");
                return false;
            }
        }
    }
    let catalog = &listing.as_ref().unwrap().2;
    let names: Vec<String> = catalog
        .chosen(&job.selection)
        .into_iter()
        .filter(|path| !pool.iter().any(|(_, name)| name == path))
        .map(str::to_owned)
        .collect();
    // The shuffle bag still decides the order: every picture once before any repeats.
    let Some(path) = crate::wallpaper_cycle::shuffle(&names, bag, last) else {
        return false;
    };
    let _ = std::fs::write(cache.join(SHUFFLE_FILE), bag.join("\n"));
    let started = Instant::now();
    let result = download(agent, settings, &url_of(settings, &path)).and_then(|bytes| {
        crate::wallpapers::prepare_pooled(&cache.join(POOL_DIR), &bytes, job.fit)
    });
    match result {
        Ok(wallpaper) => {
            let _ = std::fs::write(
                wallpaper.directory.join(POOL_SOURCE),
                format!("{key}\n{path}\n"),
            );
            eprintln!(
                "Luma NAS: kept {path} ready ({}/{}) in {} ms",
                pool.len() + 1,
                job.size,
                started.elapsed().as_millis()
            );
            pool.len() + 1 < job.size
        }
        Err(error) => {
            eprintln!("Luma NAS: kept picture failed: {error}");
            false
        }
    }
}

fn previews(cache: &Path, wanted: &(Mutex<Wanted>, Condvar), events: &mpsc::Sender<Event>) {
    let agent = agent();
    let (lock, wake) = wanted;
    loop {
        let (settings, path) = {
            let mut state = lock.lock().unwrap();
            while !state.stop && state.paths.is_empty() {
                state = wake.wait(state).unwrap();
            }
            if state.stop {
                return;
            }
            let path = state.paths.remove(0);
            (state.settings.clone(), path)
        };
        let file = preview_file(cache, &settings, &path);
        if file.is_file() {
            continue;
        }
        let result = download(&agent, &settings, &url_of(&settings, &path))
            .and_then(|bytes| crate::wallpapers::remote_thumbnail(&bytes))
            .and_then(|jpeg| {
                let directory = file.parent().unwrap();
                std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
                let staged = file.with_extension("part");
                std::fs::write(&staged, jpeg).map_err(|e| e.to_string())?;
                std::fs::rename(&staged, &file).map_err(|e| e.to_string())
            });
        match result {
            Ok(()) => {
                if events.send(Event::Preview(path)).is_err() {
                    return;
                }
            }
            Err(error) => eprintln!("Luma NAS preview of {path}: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
<D:response xmlns:lp1="DAV:"><D:href>/home/</D:href><D:propstat><D:prop><lp1:resourcetype><D:collection/></lp1:resourcetype><D:getcontenttype>httpd/unix-directory</D:getcontenttype></D:prop></D:propstat></D:response>
<D:response xmlns:lp1="DAV:"><D:href>/home/Photos/</D:href><D:propstat><D:prop><lp1:resourcetype><D:collection/></lp1:resourcetype></D:prop></D:propstat></D:response>
<D:response xmlns:lp1="DAV:"><D:href>/home/Sea%20light.png</D:href><D:propstat><D:prop><lp1:resourcetype/><D:getcontenttype>image/png</D:getcontenttype></D:prop></D:propstat></D:response>
<D:response><D:href>/home/notes.txt</D:href></D:response>
<D:response><D:href>/home/@eaDir/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat></D:response>
</D:multistatus>"#;

    #[test]
    fn synology_listing_has_folders_and_pictures() {
        let found = entries(LISTING);
        assert_eq!(
            found,
            vec![
                ("/home/".to_owned(), true),
                ("/home/Photos/".to_owned(), true),
                ("/home/Sea%20light.png".to_owned(), false),
                ("/home/notes.txt".to_owned(), false),
                ("/home/@eaDir/".to_owned(), true),
            ]
        );
        let plain =
            "<multistatus><response><href>http://nas:5005/a/x.png</href></response></multistatus>";
        assert_eq!(
            entries(plain),
            vec![("http://nas:5005/a/x.png".into(), false)]
        );
    }

    #[test]
    fn paths_names_and_selection() {
        let settings = WebDavSettings {
            url: "http://192.0.2.10:5005/home/".into(),
            ..Default::default()
        };
        assert_eq!(
            url_of(&settings, "Photos/Pictures/a b.png"),
            "http://192.0.2.10:5005/home/Photos/Pictures/a%20b.png"
        );
        assert_eq!(url_of(&settings, ""), "http://192.0.2.10:5005/home/");
        assert_eq!(name("Photos/Pictures/"), "Pictures");
        assert_eq!(name("a.png"), "a.png");
        assert_eq!(parent("Photos/Pictures/"), "Photos/");
        assert_eq!(parent("Photos/a.png"), "Photos/");
        assert_eq!(parent("a.png"), "");
        let catalog = Catalog {
            folders: vec!["A/".into(), "A/B/".into(), "C/".into()],
            pictures: vec!["x.png".into(), "A/y.jpg".into(), "A/B/z.webp".into()],
            ..Default::default()
        };
        assert_eq!(catalog.children(""), (vec!["A/", "C/"], vec!["x.png"]));
        assert_eq!(catalog.children("A/"), (vec!["A/B/"], vec!["A/y.jpg"]));
        assert_eq!(catalog.chosen(&[]).len(), 3);
        assert_eq!(
            catalog.chosen(&["A/".into()]),
            vec!["A/y.jpg", "A/B/z.webp"]
        );
        assert_eq!(
            catalog.chosen(&["A/B/".into(), "x.png".into()]),
            vec!["x.png", "A/B/z.webp"]
        );
        assert!(!included("AB/q.png", &["A/".into()]));
        assert_eq!(
            normalized_url(" http://nas:5005/photo/TV Bilder "),
            "http://nas:5005/photo/TV%20Bilder"
        );
    }

    /// A loopback stand-in for the Synology WebDAV server: /home/ with a picture and a
    /// subfolder holding another picture.
    fn mock_nas(picture: Vec<u8>, web_page: bool) -> String {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut auth = false;
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    auth |= lower.starts_with("authorization: basic dhy6c2vjcmv0");
                    if let Some(n) = lower.strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                std::io::Read::read_exact(&mut reader, &mut body).unwrap();
                let mut stream = stream;
                let (status, kind, bytes) = if web_page {
                    ("200 OK", "text/html", b"<html>DSM</html>".to_vec())
                } else if !auth {
                    ("401 Unauthorized", "text/plain", b"no".to_vec())
                } else if line.starts_with("PROPFIND /home/ ") {
                    (
                        "207 Multi-Status",
                        "application/xml",
                        LISTING.as_bytes().to_vec(),
                    )
                } else if line.starts_with("PROPFIND /home/Photos/ ") {
                    (
                        "207 Multi-Status",
                        "application/xml",
                        br#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"><D:response><D:href>/home/Photos/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat></D:response><D:response><D:href>/home/Photos/Sea%20view.jpg</D:href></D:response></D:multistatus>"#.to_vec(),
                    )
                } else if line.starts_with("GET /home/Photos/Sea%20view.jpg ")
                    || line.starts_with("GET /home/Sea%20light.png ")
                {
                    ("200 OK", "image/jpeg", picture.clone())
                } else {
                    ("404 Not Found", "text/plain", b"missing".to_vec())
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                let _ = stream.write_all(&bytes);
            }
        });
        format!("http://{address}/home")
    }

    fn jpeg() -> Vec<u8> {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
            .encode_image(&image::RgbImage::from_pixel(
                1600,
                1200,
                image::Rgb([90, 120, 160]),
            ))
            .unwrap();
        jpeg
    }

    #[test]
    fn a_web_page_is_not_an_empty_folder() {
        let settings = WebDavSettings {
            url: mock_nas(vec![], true),
            username: "tv".into(),
            password: "secret".into(),
        };
        let error = scan(&agent(), &settings, TEST_TIME).unwrap_err();
        assert!(error.contains("web page"), "{error}");
    }

    #[test]
    fn worker_scans_subfolders_downloads_chosen_pictures_and_makes_previews() {
        let url = mock_nas(jpeg(), false);
        let cache = std::env::temp_dir().join(format!("luma-nas-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let mut service = Service::new(cache.clone()).unwrap();
        let wrong = WebDavSettings {
            url: url.clone(),
            username: "tv".into(),
            password: "wrong".into(),
        };
        service.send(Command::Check(wrong));
        match service
            .receiver
            .recv_timeout(Duration::from_secs(20))
            .unwrap()
        {
            Event::Listed(Err(error)) => assert!(error.contains("password"), "{error}"),
            _ => panic!("expected a refused listing"),
        }
        let settings = WebDavSettings {
            url,
            username: "tv".into(),
            password: "secret".into(),
        };
        service.send(Command::Check(settings.clone()));
        match service
            .receiver
            .recv_timeout(Duration::from_secs(20))
            .unwrap()
        {
            Event::Listed(Ok(catalog)) => {
                assert_eq!(catalog.folders, vec!["Photos/"]);
                assert_eq!(
                    catalog.pictures,
                    vec!["Photos/Sea view.jpg", "Sea light.png"]
                );
                assert!(!catalog.partial);
                assert!(catalog.previews.is_empty());
                assert_eq!(catalog.others, 1);
                assert_eq!(
                    summary(&catalog),
                    "Connected · 2 pictures · 0 videos · 1 other files in 2 folders."
                );
            }
            _ => panic!("expected a listing"),
        }
        service.send(Command::Pick {
            settings: settings.clone(),
            selection: vec!["Photos/".into()],
            exclude: String::new(),
            fit: Default::default(),
            kind: Default::default(),
            pool: 0,
        });
        match service
            .receiver
            .recv_timeout(Duration::from_secs(120))
            .unwrap()
        {
            Event::Ready { wallpaper, name } => {
                assert_eq!(name, "Photos/Sea view.jpg");
                assert!(wallpaper.id.starts_with("nas-"));
                assert!(std::path::Path::new(&wallpaper.image()).is_file());
                assert_eq!(cached(&cache).len(), 1);
            }
            Event::Failed(error) => panic!("{error}"),
            _ => panic!("expected a picture"),
        }
        service.want(&settings, vec!["Photos/Sea view.jpg".into()]);
        match service
            .receiver
            .recv_timeout(Duration::from_secs(120))
            .unwrap()
        {
            Event::Preview(path) => assert_eq!(path, "Photos/Sea view.jpg"),
            _ => panic!("expected a preview"),
        }
        let preview = service.preview_path(&settings, "Photos/Sea view.jpg");
        let bytes = std::fs::read(&preview).unwrap();
        let image = image::load_from_memory(&bytes).unwrap();
        assert_eq!((image.width(), image.height()), (480, 270));
        // A fresh check knows the preview already exists.
        service.send(Command::Check(settings.clone()));
        match service
            .receiver
            .recv_timeout(Duration::from_secs(20))
            .unwrap()
        {
            Event::Listed(Ok(catalog)) => {
                assert_eq!(catalog.previews, vec!["Photos/Sea view.jpg"]);
            }
            _ => panic!("expected a listing"),
        }
        // Kept-ready pictures: after a pick the worker prepares one in the background, and the
        // next pick shows it at once, a different picture than the one on screen.
        let pick = |service: &mut Service| {
            service.send(Command::Pick {
                settings: settings.clone(),
                selection: vec![],
                exclude: String::new(),
                fit: Default::default(),
                kind: Default::default(),
                pool: 1,
            });
            loop {
                match service
                    .receiver
                    .recv_timeout(Duration::from_secs(120))
                    .unwrap()
                {
                    Event::Ready { wallpaper, name } => break (wallpaper, name),
                    Event::Failed(error) => panic!("{error}"),
                    _ => {}
                }
            }
        };
        let (_, first) = pick(&mut service);
        let key = pool_key(&settings, Default::default());
        let deadline = Instant::now() + Duration::from_secs(120);
        while pooled(&cache, &key, &[]).is_empty() {
            assert!(Instant::now() < deadline, "no picture was kept ready");
            std::thread::sleep(Duration::from_millis(100));
        }
        let (wallpaper, second) = pick(&mut service);
        assert_ne!(first, second);
        assert_eq!(wallpaper.directory.parent(), Some(cache.as_path()));
        assert!(std::path::Path::new(&wallpaper.image()).is_file());
        drop(service);
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn videos_find_their_same_name_start_frame() {
        let catalog = Catalog {
            pictures: vec![
                "a/clip.jpg".into(),
                "a/clip2.png".into(),
                "b/clip.png".into(),
            ],
            videos: vec!["a/clip.mp4".into(), "a/other.mov".into()],
            ..Catalog::default()
        };
        assert_eq!(poster_of(&catalog, "a/clip.mp4"), Some("a/clip.jpg"));
        assert_eq!(poster_of(&catalog, "a/other.mov"), None);
    }

    #[test]
    fn basic_auth_and_urls() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"ab"), "YWI=");
        assert!(valid_url("http://192.168.1.20:5005/photo"));
        assert!(!valid_url("ftp://nas/photo"));
        assert!(!valid_url("http://"));
        assert_eq!(percent_decode("Beach%20Day.jpg"), "Beach Day.jpg");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_encode("a b/ü.png"), "a%20b/%C3%BC.png");
    }
}
