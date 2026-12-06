//! Background pictures from a WebDAV folder, e.g. on a Synology NAS (WebDAV Server package,
//! http on port 5005). The worker lists the folder (PROPFIND, depth 1), downloads one random
//! picture, prepares it like an upload into the NAS cache and reports how long that took.
//! Credentials stay on the TV; nothing here runs on the SDL thread.
use crate::model::WebDavSettings;
use crate::wallpapers::Wallpaper;
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX_LISTING: u64 = 4 * 1024 * 1024;
const MAX_PICTURE: u64 = 40 * 1024 * 1024;
const LISTING_TTL: Duration = Duration::from_secs(10 * 60);
const MAX_FILES: usize = 5000;

pub enum Command {
    /// Download one random picture, not `exclude` (the current one) when there is a choice.
    Pick {
        settings: WebDavSettings,
        exclude: String,
    },
    /// List the folder again and report how many pictures it has.
    Check(WebDavSettings),
}

pub enum Event {
    Ready {
        wallpaper: Wallpaper,
        /// File name on the NAS, for Settings.
        name: String,
    },
    Listed(Result<usize, String>),
    Failed(String),
}

pub struct Service {
    sender: mpsc::Sender<Command>,
    pub receiver: mpsc::Receiver<Event>,
    pub busy: bool,
}

impl Service {
    pub fn new(cache: PathBuf) -> Result<Self, String> {
        let (sender, commands) = mpsc::channel();
        let (events, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("luma-webdav".into())
            .spawn(move || worker(&cache, &commands, &events))
            .map_err(|e| format!("Could not start NAS worker: {e}"))?;
        Ok(Self {
            sender,
            receiver,
            busy: false,
        })
    }
    pub fn send(&mut self, command: Command) {
        if matches!(command, Command::Pick { .. }) {
            self.busy = true;
        }
        let _ = self.sender.send(command);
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

fn agent() -> ureq::Agent {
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

pub fn valid_url(url: &str) -> bool {
    origin(url).is_some_and(|origin| {
        let host = origin.split("://").nth(1).unwrap_or("");
        !host.is_empty() && !host.contains(['@', ' ', '?', '#'])
    }) && !url.contains([' ', '\n', '\r'])
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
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

fn is_picture(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Absolute URLs of the pictures in a listing.
pub fn pictures(base: &str, xml: &str) -> Vec<String> {
    let Some(origin) = origin(base) else {
        return vec![];
    };
    hrefs(xml)
        .into_iter()
        .filter(|href| is_picture(href))
        .filter(|href| {
            !percent_decode(href)
                .split('/')
                .any(|part| part.starts_with('.') || part == "@eaDir" || part == "#recycle")
        })
        .map(|href| {
            if href.starts_with("http://") || href.starts_with("https://") {
                href
            } else if href.starts_with('/') {
                format!("{origin}{href}")
            } else {
                format!("{}/{href}", base.trim_end_matches('/'))
            }
        })
        .collect()
}

fn list(agent: &ureq::Agent, settings: &WebDavSettings) -> Result<Vec<String>, String> {
    let url = format!("{}/", settings.url.trim_end_matches('/'));
    let mut request = ureq::http::Request::builder()
        .method("PROPFIND")
        .uri(&url)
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
        code => return Err(format!("The NAS answered with HTTP {code}.")),
    }
    let mut xml = String::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_LISTING)
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    Ok(pictures(&settings.url, &xml))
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

fn random_index(count: usize) -> usize {
    let mut bytes = [0; 8];
    let _ = getrandom::getrandom(&mut bytes);
    (u64::from_le_bytes(bytes) % count.max(1) as u64) as usize
}

fn worker(cache: &Path, commands: &mpsc::Receiver<Command>, events: &mpsc::Sender<Event>) {
    let agent = agent();
    let mut listing: Option<(String, Instant, Vec<String>)> = None;
    let mut last = String::new();
    while let Ok(command) = commands.recv() {
        let (settings, pick, exclude) = match command {
            Command::Pick { settings, exclude } => (settings, true, exclude),
            Command::Check(settings) => {
                listing = None;
                (settings, false, String::new())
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
        let key = format!("{}\n{}", settings.url, settings.username);
        let fresh = listing
            .as_ref()
            .is_some_and(|(k, at, _)| *k == key && at.elapsed() < LISTING_TTL);
        if !fresh {
            match list(&agent, &settings) {
                Ok(files) => listing = Some((key, Instant::now(), files)),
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
        let files = &listing.as_ref().unwrap().2;
        if !pick {
            let _ = events.send(Event::Listed(Ok(files.len())));
            continue;
        }
        if files.is_empty() {
            let _ = events.send(Event::Failed(
                "The NAS folder has no JPEG, PNG or WebP pictures.".into(),
            ));
            continue;
        }
        let mut index = random_index(files.len());
        if files.len() > 1 && (files[index] == last || files[index].ends_with(&exclude)) {
            index = (index + 1) % files.len();
        }
        let url = files[index].clone();
        let result = download(&agent, &settings, &url)
            .and_then(|bytes| crate::wallpapers::prepare_remote(cache, &bytes));
        match result {
            Ok(wallpaper) => {
                last = url.clone();
                let name = percent_decode(url.rsplit('/').next().unwrap_or(&url));
                eprintln!(
                    "Luma NAS: {name} ready in {} ms",
                    started.elapsed().as_millis()
                );
                let _ = events.send(Event::Ready { wallpaper, name });
            }
            Err(error) => {
                let _ = events.send(Event::Failed(error));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn listing_is_parsed_for_pictures_only() {
        let xml = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:">
<D:response><D:href>/photo/TV/</D:href></D:response>
<D:response><D:href>/photo/TV/Beach%20Day.JPG</D:href></D:response>
<D:response><D:href>/photo/TV/notes.txt</D:href></D:response>
<D:response><D:href>/photo/TV/@eaDir/thumb.jpg</D:href></D:response>
<D:response><D:href>/photo/TV/b.webp</D:href></D:response></D:multistatus>"#;
        assert_eq!(
            pictures("http://192.168.1.20:5005/photo/TV", xml),
            vec![
                "http://192.168.1.20:5005/photo/TV/Beach%20Day.JPG",
                "http://192.168.1.20:5005/photo/TV/b.webp"
            ]
        );
        let plain = "<multistatus><response><href>/a/x.png</href></response></multistatus>";
        assert_eq!(
            pictures("https://nas:5006/a", plain),
            vec!["https://nas:5006/a/x.png"]
        );
    }
    /// A loopback stand-in for the Synology WebDAV server.
    fn mock_nas(picture: Vec<u8>) -> String {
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
                let (status, kind, bytes) = if !auth {
                    ("401 Unauthorized", "text/plain", b"no".to_vec())
                } else if line.starts_with("PROPFIND /photo/TV/ ") {
                    (
                        "207 Multi-Status",
                        "application/xml",
                        br#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"><D:response><D:href>/photo/TV/</D:href></D:response><D:response><D:href>/photo/TV/Sea%20view.jpg</D:href></D:response></D:multistatus>"#.to_vec(),
                    )
                } else if line.starts_with("GET /photo/TV/Sea%20view.jpg ") {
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
        format!("http://{address}/photo/TV")
    }

    #[test]
    fn worker_lists_downloads_and_prepares_a_nas_picture() {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
            .encode_image(&image::RgbImage::from_pixel(
                1600,
                1200,
                image::Rgb([90, 120, 160]),
            ))
            .unwrap();
        let url = mock_nas(jpeg);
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
        assert!(matches!(
            service
                .receiver
                .recv_timeout(Duration::from_secs(20))
                .unwrap(),
            Event::Listed(Ok(1))
        ));
        service.send(Command::Pick {
            settings,
            exclude: String::new(),
        });
        match service
            .receiver
            .recv_timeout(Duration::from_secs(120))
            .unwrap()
        {
            Event::Ready {
                wallpaper, name, ..
            } => {
                assert_eq!(name, "Sea view.jpg");
                assert!(wallpaper.id.starts_with("nas-"));
                assert!(std::path::Path::new(&wallpaper.image()).is_file());
                assert_eq!(cached(&cache).len(), 1);
            }
            Event::Failed(error) => panic!("{error}"),
            _ => panic!("expected a picture"),
        }
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn basic_auth_and_urls() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"ab"), "YWI=");
        assert!(valid_url("http://192.168.1.20:5005/photo"));
        assert!(!valid_url("ftp://nas/photo"));
        assert!(!valid_url("http://"));
        assert_eq!(percent_decode("Beach%20Day.jpg"), "Beach Day.jpg");
    }
}
