//! Experimental NAS video backgrounds. The TV's media service (`com.webos.media`) plays the
//! video on its own video plane; while it plays, Luma fades the background picture out and
//! leaves the window transparent so the video shows through. Off unless Settings › Backgrounds
//! › Background type asks for videos.
//!
//! Starting a video can take a while on the TV (a large file on a NAS), so the media calls run
//! on their own thread and report back through `receiver`. The picture stays until then.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

pub enum Event {
    /// The TV's player accepted and started this video.
    #[cfg_attr(
        not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
        allow(dead_code)
    )]
    Playing(String),
    /// The video did not start: its name and why.
    Failed(String, String),
}

pub struct Player {
    #[cfg_attr(
        not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
        allow(dead_code)
    )]
    media_id: Arc<Mutex<Option<MediaHandle>>>,
    /// Bumped by each play and stop, so a slow start that was replaced is dropped.
    #[cfg_attr(
        not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
        allow(dead_code)
    )]
    generation: Arc<AtomicU64>,
    sender: mpsc::Sender<Event>,
    pub receiver: mpsc::Receiver<Event>,
}

impl Default for Player {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            media_id: Arc::default(),
            generation: Arc::default(),
            sender,
            receiver,
        }
    }
}

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
type MediaHandle = Media;
#[cfg(not(all(feature = "webos", target_os = "linux", target_arch = "arm")))]
type MediaHandle = String;

/// How long the TV's player may take to open and start a video from the NAS.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
const START_TIME: std::time::Duration = std::time::Duration::from_secs(15);

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
impl Player {
    /// Starts `url` (which may carry the NAS login: never log it) on a worker thread.
    pub fn play(&mut self, url: String, name: String) {
        self.stop();
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let current = self.generation.clone();
        let media_id = self.media_id.clone();
        let sender = self.sender.clone();
        let spawned = std::thread::Builder::new()
            .name("luma-video".into())
            .spawn(move || {
                let started = start(&url, &name);
                let replaced = current.load(Ordering::SeqCst) != generation;
                match started {
                    Ok(media) if replaced => {
                        eprintln!("Luma video: {name} was replaced while starting");
                        unload(&media);
                    }
                    Ok(media) => {
                        *media_id.lock().unwrap() = Some(media);
                        let _ = sender.send(Event::Playing(name));
                    }
                    Err(_) if replaced => {}
                    Err(error) => {
                        let _ = sender.send(Event::Failed(name, redact(&error, &url)));
                    }
                }
            });
        if let Err(error) = spawned {
            let _ = self
                .sender
                .send(Event::Failed(String::new(), error.to_string()));
        }
    }

    pub fn stop(&mut self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(media) = self.media_id.lock().unwrap().take() {
            // Unloading can be slow too: never hold up the frame for it.
            let _ = std::thread::Builder::new()
                .name("luma-video-stop".into())
                .spawn(move || unload(&media));
        }
    }

    pub fn active(&self) -> bool {
        self.media_id.lock().unwrap().is_some()
    }
}

/// A started video: its media ID and whether it was started as root (see `start`).
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
pub struct Media {
    id: String,
    root: bool,
}

/// Loads and plays the video. Luma's own connection is tried first; if the TV refuses it (a
/// native app may lack the media permission), the same calls go through `luna-send` as root,
/// acting for Luma's app ID.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn start(url: &str, name: &str) -> Result<Media, String> {
    eprintln!("Luma video: loading {name}");
    match start_as(url, name, false) {
        Ok(media) => Ok(media),
        Err(direct) => {
            eprintln!(
                "Luma video: refused ({}), trying as root",
                redact(&direct, url)
            );
            start_as(url, name, true).map_err(|root| format!("{direct} · as root: {root}"))
        }
    }
}

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn start_as(url: &str, name: &str, root: bool) -> Result<Media, String> {
    use serde_json::json;
    let loaded = call(
        "luna://com.webos.media/load",
        &json!({
            "uri": url,
            "type": "media",
            "payload": {
                "option": { "appId": "com.east.luma", "windowId": "_Window_Id_1" }
            },
        }),
        root,
    )?;
    let id = loaded
        .get("mediaId")
        .and_then(|id| id.as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("no media ID in the reply ({})", describe(&loaded)))?;
    let media = Media { id, root };
    eprintln!("Luma video: loaded {name}, starting");
    if let Err(error) = call(
        "luna://com.webos.media/play",
        &json!({ "mediaId": media.id }),
        root,
    ) {
        unload(&media);
        return Err(error);
    }
    Ok(media)
}

/// One request to the TV; a refused reply becomes its error text.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn call(uri: &str, payload: &serde_json::Value, root: bool) -> Result<serde_json::Value, String> {
    let reply = if root {
        luna_send(uri, payload)?
    } else {
        crate::luna::call_with_timeout(uri, payload, START_TIME)?
    };
    if reply
        .get("returnValue")
        .and_then(serde_json::Value::as_bool)
        == Some(false)
    {
        return Err(describe(&reply));
    }
    Ok(reply)
}

/// `luna-send` as root for Luma's app ID, with the same time limit.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn luna_send(uri: &str, payload: &serde_json::Value) -> Result<serde_json::Value, String> {
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let mut child = Command::new("/usr/bin/luna-send")
        .args(["-n", "1", "-a", "com.east.luma", uri, &payload.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("luna-send: {error}"))?;
    let deadline = Instant::now() + START_TIME;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the TV service timed out".into());
            }
            Err(error) => return Err(format!("luna-send: {error}")),
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("luna-send: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let json = text
        .find('{')
        .zip(text.rfind('}'))
        .and_then(|(start, end)| text.get(start..=end));
    match json.and_then(|json| serde_json::from_str(json).ok()) {
        Some(reply) => Ok(reply),
        None => {
            let error = String::from_utf8_lossy(&output.stderr);
            Err(format!("luna-send: {}", first_line(&error, &text)))
        }
    }
}

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn unload(media: &Media) {
    let payload = serde_json::json!({ "mediaId": media.id });
    let _ = if media.root {
        luna_send("luna://com.webos.media/unload", &payload)
    } else {
        crate::luna::call_with_timeout(
            "luna://com.webos.media/unload",
            &payload,
            std::time::Duration::from_secs(4),
        )
    };
}

#[cfg(not(all(feature = "webos", target_os = "linux", target_arch = "arm")))]
impl Player {
    pub fn play(&mut self, _url: String, name: String) {
        let _ = self
            .sender
            .send(Event::Failed(name, "videos play only on the TV".into()));
    }
    pub fn stop(&mut self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
    pub fn active(&self) -> bool {
        false
    }
}

/// The error text of a refused reply: errorText and errorCode when the TV gives them,
/// otherwise the reply itself.
#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
fn describe(reply: &serde_json::Value) -> String {
    let text = reply
        .get("errorText")
        .or_else(|| reply.get("errorMessage"))
        .and_then(serde_json::Value::as_str);
    let code = reply.get("errorCode").map(|code| match code {
        serde_json::Value::String(code) => code.clone(),
        other => other.to_string(),
    });
    match (text, code) {
        (Some(text), Some(code)) => format!("{text} (code {code})"),
        (Some(text), None) => text.to_owned(),
        (None, Some(code)) => format!("error code {code}"),
        (None, None) => reply.to_string(),
    }
}

#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
fn first_line<'a>(error: &'a str, output: &'a str) -> &'a str {
    error
        .lines()
        .chain(output.lines())
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("no reply")
}

/// Removes the NAS login from text that may echo the video address.
#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
fn redact(text: &str, url: &str) -> String {
    let mut text = text.replace(url, "(video address)");
    // Any other `scheme://user:password@host` form.
    let mut from = 0;
    while let Some(found) = text[from..].find("://") {
        let begin = from + found + 3;
        let rest = &text[begin..];
        let end = rest
            .find(|c: char| c == '/' || c.is_whitespace() || c == '"')
            .unwrap_or(rest.len());
        if let Some(at) = rest[..end].rfind('@') {
            text.replace_range(begin..begin + at + 1, "");
        }
        from = begin;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_replies_explain_themselves_without_the_login() {
        let reply = serde_json::json!({
            "returnValue": false,
            "errorCode": -1,
            "errorText": "Denied method call",
        });
        assert_eq!(describe(&reply), "Denied method call (code -1)");
        assert_eq!(
            describe(&serde_json::json!({"errorCode": "7"})),
            "error code 7"
        );
        let url = "http://tv:secret@nas:5005/home/clip.mp4";
        assert_eq!(
            redact(&format!("cannot open {url}"), url),
            "cannot open (video address)"
        );
        assert_eq!(
            redact("open http://tv:secret@nas/x.mp4 failed", url),
            "open http://nas/x.mp4 failed"
        );
        assert_eq!(first_line("", "\n  luna error\n"), "luna error");
    }
}
