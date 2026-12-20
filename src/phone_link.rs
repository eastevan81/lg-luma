//! Settings › System › Phone & web settings: a saved link for the owner's phone. While it is on,
//! a small server on the home network serves a page at a fixed address with a token
//! (`http://<tv>:8737/<token>/`): notes for Home, own lines for the girlfriend greeting, and the
//! main Luma settings. New link makes a new token, which stops the old one.
//!
//! The worker never touches the launcher's state: it serves the last published snapshot and
//! hands every change to the main loop as an [`Action`], which checks and applies it.
use crate::companion::{
    Request, Session, error_response, local_peer, random_token, read_exact, redirect_to_page,
    response, session,
};
use serde::{Deserialize, Serialize};
use std::{
    io::BufReader,
    net::{IpAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// A fixed port, so the saved link keeps working after a restart. Not 8080.
pub const PORT: u16 = 8737;
pub const NOTE_LIMIT: usize = 280;
pub const NOTES_KEPT: usize = 20;
pub const LINE_LIMIT: usize = 90;
pub const LINES_KEPT: usize = 40;
/// A whole style of greeting lines fits in one request.
const MAX_BODY: usize = 160 * 1024;
/// Greeting styles the phone can edit, by their saved names.
pub const EDITABLE_STYLES: [&str; 4] = ["nice", "rude", "naughty", "love"];
pub const STYLE_LINES_KEPT: usize = 400;
/// Tags a girlfriend line can carry: time of day and weekday.
const TAGS: [&str; 12] = [
    "morning", "afternoon", "evening", "night", "mon", "tue", "wed", "thu", "fri", "sat", "sun",
    "weekend",
];
const REQUEST_TIME: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Note {
    pub id: u64,
    pub text: String,
    /// Keep on screen: stays on Home until deleted.
    pub pinned: bool,
    pub created: i64,
    /// Unix time it disappears; pinned notes have none.
    pub expires: Option<i64>,
    /// Sent by Home Assistant rather than from the phone page.
    #[serde(default)]
    pub home_assistant: bool,
}

impl Note {
    pub fn from_home_assistant(&self) -> bool {
        self.home_assistant
    }
}

/// One greeting line as the phone edits it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct GreetingLine {
    pub category: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Line {
    pub title: String,
    pub subtitle: String,
}

/// What the phone link keeps on the TV, beside the preferences: `preferences.phone.json`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct PhoneData {
    pub token: String,
    /// A second key only for Home Assistant: `POST /<key>/notify`. Made once and kept, so
    /// Home Assistant's saved address keeps working.
    pub home_assistant: String,
    /// Home Assistant switched off: its key is kept for when it is switched on again.
    pub home_assistant_off: bool,
    pub notes: Vec<Note>,
    /// Own lines for girlfriend mode.
    pub lines: Vec<Line>,
    pub next_id: u64,
    /// Greeting styles edited on the phone, by saved style name; missing: the built-in lines.
    pub greetings: std::collections::BTreeMap<String, Vec<GreetingLine>>,
}

impl PhoneData {
    /// The key Home Assistant posts with, or empty while it is off.
    pub fn home_assistant_key(&self) -> &str {
        if self.home_assistant_off { "" } else { &self.home_assistant }
    }

    pub fn path(preferences: &Path) -> PathBuf {
        preferences.with_extension("phone.json")
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Ok(bytes) = serde_json::to_vec(self)
            && let Err(error) = crate::storage::write_atomic(path, &bytes)
        {
            eprintln!("Luma phone link: {error}");
        }
    }

    /// Drops notes past their time; true when one went.
    pub fn expire(&mut self, now: i64) -> bool {
        let before = self.notes.len();
        self.notes
            .retain(|note| note.pinned || note.expires.is_none_or(|end| end > now));
        self.notes.len() != before
    }

    /// Notes for Home: kept-on-screen ones first, then the newest.
    pub fn shown(&self) -> Vec<&Note> {
        let mut notes: Vec<&Note> = self.notes.iter().collect();
        notes.sort_by_key(|note| (!note.pinned, std::cmp::Reverse(note.created)));
        notes
    }

    /// A note from Home Assistant, marked as such.
    pub fn add_home_assistant_note(
        &mut self,
        text: &str,
        pinned: bool,
        hours: u32,
        now: i64,
    ) -> Result<(), String> {
        self.add_note(text, pinned, hours, now)?;
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == self.next_id) {
            note.home_assistant = true;
        }
        Ok(())
    }

    pub fn add_note(&mut self, text: &str, pinned: bool, hours: u32, now: i64) -> Result<(), String> {
        let text = clean(text, NOTE_LIMIT, true)?;
        if text.is_empty() {
            return Err("Write a note first.".into());
        }
        self.next_id += 1;
        let expires = (!pinned).then(|| now + i64::from(hours.clamp(1, 24 * 7)) * 3600);
        self.notes.push(Note {
            id: self.next_id,
            text,
            pinned,
            created: now,
            expires,
            home_assistant: false,
        });
        // The oldest unpinned notes go first when there are too many.
        while self.notes.len() > NOTES_KEPT {
            let oldest = self
                .notes
                .iter()
                .enumerate()
                .filter(|(_, note)| !note.pinned)
                .min_by_key(|(_, note)| note.created)
                .map(|(index, _)| index)
                .unwrap_or(0);
            self.notes.remove(oldest);
        }
        Ok(())
    }

    /// Saves a style's edited lines after checking each one.
    pub fn set_greetings(&mut self, style: &str, lines: Vec<GreetingLine>) -> Result<(), String> {
        if !EDITABLE_STYLES.contains(&style) {
            return Err("This style has no lines to edit.".into());
        }
        if lines.len() > STYLE_LINES_KEPT {
            return Err(format!("Up to {STYLE_LINES_KEPT} lines."));
        }
        let mut checked = Vec::with_capacity(lines.len());
        for line in lines {
            let title = clean(&line.title, LINE_LIMIT, false)?;
            if title.is_empty() {
                continue;
            }
            if crate::greetings::Category::from_label(&line.category).is_none() {
                return Err("Unknown weather group.".into());
            }
            let mut tags: Vec<String> = line
                .tags
                .into_iter()
                .filter(|tag| TAGS.contains(&tag.as_str()))
                .collect();
            tags.dedup();
            checked.push(GreetingLine {
                category: line.category,
                title,
                subtitle: clean(&line.subtitle, LINE_LIMIT, false)?,
                tags,
                hidden: line.hidden,
            });
        }
        self.greetings.insert(style.to_owned(), checked);
        Ok(())
    }

    /// The edited styles as the greeting engine reads them.
    pub fn custom_greetings(
        &self,
    ) -> std::collections::HashMap<crate::greetings::GreetingStyle, Vec<crate::greetings::Template>>
    {
        self.greetings
            .iter()
            .filter_map(|(style, lines)| {
                let style = style_named(style)?;
                let lines = lines
                    .iter()
                    .filter(|line| !line.hidden)
                    .filter_map(|line| {
                        Some(crate::greetings::Template {
                            category: crate::greetings::Category::from_label(&line.category)?,
                            title: line.title.clone(),
                            subtitle: line.subtitle.clone(),
                            tags: line.tags.clone(),
                        })
                    })
                    .collect();
                Some((style, lines))
            })
            .collect()
    }

    pub fn add_line(&mut self, title: &str, subtitle: &str) -> Result<(), String> {
        let title = clean(title, LINE_LIMIT, false)?;
        let subtitle = clean(subtitle, LINE_LIMIT, false)?;
        if title.is_empty() {
            return Err("Write the first line.".into());
        }
        if self.lines.len() >= LINES_KEPT {
            return Err(format!("Up to {LINES_KEPT} lines. Delete one first."));
        }
        self.lines.push(Line { title, subtitle });
        Ok(())
    }
}

/// Trimmed text without control characters (line breaks only where allowed), within a limit.
fn clean(text: &str, limit: usize, lines: bool) -> Result<String, String> {
    let text: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control() || (lines && *c == '\n'))
        .collect();
    if text.chars().count() > limit {
        return Err(format!("Keep it under {limit} characters."));
    }
    Ok(smileys(&text))
}

/// Typed smileys such as :) or <3 become emoji. Only whole words: a time like 10:30 or a
/// link stays as it is.
pub fn smileys(text: &str) -> String {
    const SMILEYS: [(&str, &str); 22] = [
        (":)", "🙂"),
        (":-)", "🙂"),
        ("(:", "🙂"),
        (":D", "😄"),
        (":-D", "😄"),
        ("xD", "😆"),
        ("XD", "😆"),
        (";)", "😉"),
        (";-)", "😉"),
        (":(", "🙁"),
        (":-(", "🙁"),
        (":'(", "😢"),
        (":P", "😛"),
        (":p", "😛"),
        (":-P", "😛"),
        (":O", "😮"),
        (":o", "😮"),
        (":*", "😘"),
        ("<3", "❤️"),
        (":/", "😕"),
        ("B)", "😎"),
        ("^^", "😊"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        match SMILEYS.iter().find(|(typed, _)| *typed == word.as_str()) {
            Some((_, emoji)) => out.push_str(emoji),
            None => out.push_str(word),
        }
        word.clear();
    };
    for ch in text.chars() {
        if ch.is_whitespace() {
            flush(&mut word, &mut out);
            out.push(ch);
        } else {
            word.push(ch);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A change from the page, for the main loop to check and apply.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    AddNote {
        text: String,
        #[serde(default)]
        pinned: bool,
        #[serde(default = "default_hours")]
        hours: u32,
    },
    DeleteNote {
        id: u64,
    },
    PinNote {
        id: u64,
        pinned: bool,
    },
    AddLine {
        title: String,
        #[serde(default)]
        subtitle: String,
    },
    DeleteLine {
        index: usize,
    },
    /// Replaces a style's lines with these (edited, hidden or added on the phone).
    SetGreetings {
        style: String,
        lines: Vec<GreetingLine>,
    },
    /// Back to the built-in lines of a style.
    ResetGreetings {
        style: String,
    },
    /// From Home Assistant: a note, and with alert also shown large for a moment.
    Notify {
        text: String,
        #[serde(default)]
        pinned: bool,
        #[serde(default = "default_hours")]
        hours: u32,
        #[serde(default)]
        alert: bool,
    },
    Setting {
        key: String,
        value: serde_json::Value,
    },
}

fn style_named(name: &str) -> Option<crate::greetings::GreetingStyle> {
    use crate::greetings::GreetingStyle;
    Some(match name {
        "nice" => GreetingStyle::Nice,
        "rude" => GreetingStyle::Rude,
        "naughty" => GreetingStyle::Naughty,
        "love" => GreetingStyle::Love,
        _ => return None,
    })
}

/// Every editable style's lines for the phone: the edited ones, or the built-in ones.
pub fn greeting_lines(
    edited: &std::collections::BTreeMap<String, Vec<GreetingLine>>,
) -> serde_json::Value {
    let mut styles = serde_json::Map::new();
    for name in EDITABLE_STYLES {
        let Some(style) = style_named(name) else {
            continue;
        };
        let (lines, custom) = match edited.get(name) {
            Some(lines) => (lines.clone(), true),
            None => (
                crate::greetings::templates_for(style)
                    .iter()
                    .map(|template| GreetingLine {
                        category: template.category.key().to_owned(),
                        title: template.title.clone(),
                        subtitle: template.subtitle.clone(),
                        tags: template.tags.clone(),
                        hidden: false,
                    })
                    .collect(),
                false,
            ),
        };
        styles.insert(
            name.to_owned(),
            serde_json::json!({"lines": lines, "custom": custom}),
        );
    }
    serde_json::json!({
        "styles": styles,
        "categories": crate::greetings::Category::ALL.map(|category| category.key()),
        "tags": TAGS,
    })
}

fn default_hours() -> u32 {
    24
}

pub enum Event {
    /// The link is on at this address (or could not start).
    Started(Result<Session, String>),
    Action(Action),
}

struct Shared {
    token: String,
    home_assistant: String,
    snapshot: serde_json::Value,
}

pub struct Service {
    shared: Arc<Mutex<Shared>>,
    running: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    sender: mpsc::SyncSender<Event>,
    pub receiver: mpsc::Receiver<Event>,
    loopback_only: bool,
}

impl Service {
    pub fn new(loopback_only: bool) -> Self {
        let (sender, receiver) = mpsc::sync_channel(32);
        Self {
            shared: Arc::new(Mutex::new(Shared {
                token: String::new(),
                home_assistant: String::new(),
                snapshot: serde_json::Value::Null,
            })),
            running: Arc::new(AtomicBool::new(false)),
            worker: None,
            sender,
            receiver,
            loopback_only,
        }
    }

    pub fn running(&self) -> bool {
        self.worker.is_some()
    }

    /// Starts serving with this token, or switches to it (the old link stops at once).
    pub fn start(&mut self, token: &str) {
        self.shared.lock().unwrap().token = token.to_owned();
        if self.worker.is_some() {
            return;
        }
        let listener = match listen(self.loopback_only) {
            Ok(listener) => listener,
            Err(error) => {
                let _ = self.sender.try_send(Event::Started(Err(error)));
                return;
            }
        };
        let address = match listener.local_addr() {
            Ok(address) => address,
            Err(error) => {
                let _ = self.sender.try_send(Event::Started(Err(error.to_string())));
                return;
            }
        };
        let _ = self.sender.try_send(Event::Started(session(address, token)));
        self.running.store(true, Ordering::Release);
        let (shared, running, sender) =
            (self.shared.clone(), self.running.clone(), self.sender.clone());
        self.worker = thread::Builder::new()
            .name("luma-phone-link".into())
            .spawn(move || worker(listener, &address.to_string(), &shared, &running, &sender))
            .ok();
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    /// The Home Assistant key (empty: off); takes effect at once.
    pub fn set_home_assistant(&self, key: &str) {
        self.shared.lock().unwrap().home_assistant = key.to_owned();
    }

    /// What the page sees next: notes, lines and settings.
    pub fn publish(&self, snapshot: serde_json::Value) {
        self.shared.lock().unwrap().snapshot = snapshot;
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The new token for New link.
pub fn new_token() -> Result<String, String> {
    // Two of the companion's tokens: 16 characters for a link that stays.
    Ok(format!("{}{}", random_token()?, random_token()?))
}

fn listen(loopback_only: bool) -> Result<TcpListener, String> {
    let address: IpAddr = if loopback_only {
        IpAddr::from([127, 0, 0, 1])
    } else {
        if_addrs::get_if_addrs()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|interface| interface.ip())
            .find(|ip| matches!(ip, IpAddr::V4(ip) if ip.is_private()))
            .ok_or("Connect the TV to your home network first.")?
    };
    let listener = TcpListener::bind((address, if loopback_only { 0 } else { PORT }))
        .map_err(|e| format!("The phone link could not start: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    Ok(listener)
}

fn worker(
    listener: TcpListener,
    host: &str,
    shared: &Mutex<Shared>,
    running: &AtomicBool,
    sender: &mpsc::SyncSender<Event>,
) {
    while running.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, peer)) => {
                if !local_peer(peer.ip()) {
                    continue;
                }
                let (token, home_assistant, snapshot) = {
                    let shared = shared.lock().unwrap();
                    (
                        shared.token.clone(),
                        shared.home_assistant.clone(),
                        shared.snapshot.clone(),
                    )
                };
                let valid = || running.load(Ordering::Acquire);
                let keys = Keys {
                    page: &token,
                    home_assistant: &home_assistant,
                };
                if let Err(error) = serve(&mut stream, host, keys, &snapshot, valid, |action| {
                    sender
                        .try_send(Event::Action(action))
                        .map_err(|_| "The TV is busy. Try again.".to_owned())
                }) {
                    eprintln!("Luma phone link: {error}");
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(40))
            }
            Err(error) => {
                eprintln!("Luma phone link server: {error}");
                thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

fn json(stream: &mut TcpStream, status: &str, body: &serde_json::Value) -> Result<(), String> {
    response(
        stream,
        status,
        "application/json; charset=utf-8",
        body.to_string().as_bytes(),
    )
}

/// The phone page's key, and Home Assistant's own one for notes only.
#[derive(Clone, Copy)]
struct Keys<'a> {
    page: &'a str,
    home_assistant: &'a str,
}

fn serve(
    stream: &mut TcpStream,
    host: &str,
    keys: Keys,
    snapshot: &serde_json::Value,
    valid: impl Fn() -> bool,
    send: impl FnOnce(Action) -> Result<(), String>,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(Duration::from_millis(100)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + REQUEST_TIME;
    let mut reader = BufReader::new(&mut *stream);
    let request =
        match crate::companion::request(&mut reader, &valid, deadline, MAX_BODY, "Too long") {
            Ok(request) => request,
            Err(error) => return error_response(stream, "400 Bad Request", &error),
        };
    if request.foreign(host) {
        return error_response(stream, "403 Forbidden", "Open the saved link from your TV");
    }
    // Home Assistant may only post notes, with a key of its own.
    if keys.home_assistant.len() >= 16
        && request.target == format!("/{}/notify", keys.home_assistant)
    {
        if request.method != "POST" {
            return error_response(stream, "405 Method Not Allowed", "Not allowed");
        }
        let action = match read_action(&mut reader, &request, &valid, deadline) {
            Ok(Action::Notify {
                text,
                pinned,
                hours,
                alert,
            }) => Action::Notify {
                text,
                pinned,
                hours,
                alert,
            },
            Ok(Action::AddNote { text, pinned, hours }) => Action::Notify {
                text,
                pinned,
                hours,
                alert: false,
            },
            Ok(_) => {
                drop(reader);
                return error_response(stream, "403 Forbidden", "Only notes");
            }
            Err(error) => {
                drop(reader);
                return error_response(stream, "400 Bad Request", &error);
            }
        };
        drop(reader);
        return match send(action) {
            Ok(()) => json(stream, "202 Accepted", &serde_json::json!({"ok": true})),
            Err(error) => error_response(stream, "503 Service Unavailable", &error),
        };
    }
    let token = keys.page;
    if token.is_empty() {
        return error_response(stream, "404 Not Found", "Not found");
    }
    if request.method == "GET" && request.length == 0 && request.target == format!("/{token}") {
        return redirect_to_page(stream, token);
    }
    let Some(route) = request.target.strip_prefix(&format!("/{token}/")) else {
        return error_response(stream, "404 Not Found", "This link is no longer valid");
    };
    if request.method == "GET" && request.length == 0 {
        let (kind, body): (&str, &[u8]) = match route {
            "state.json" => return json(stream, "200 OK", snapshot),
            "greetings.json" => {
                let edited = serde_json::from_value(snapshot["greetings"].clone()).unwrap_or_default();
                return json(stream, "200 OK", &greeting_lines(&edited));
            }
            "" => (
                "text/html; charset=utf-8",
                include_bytes!("../assets/phone-link/index.html"),
            ),
            "app.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../assets/tile-editor/app.css"),
            ),
            "link.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../assets/phone-link/link.css"),
            ),
            "app.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/phone-link/app.js"),
            ),
            "luma-mark.svg" => ("image/svg+xml", include_bytes!("../assets/app-icon.svg")),
            _ => return error_response(stream, "404 Not Found", "Not found"),
        };
        return response(stream, "200 OK", kind, body);
    }
    if request.method != "POST" || route != "action" {
        return error_response(stream, "405 Method Not Allowed", "Not allowed");
    }
    let action = match read_action(&mut reader, &request, &valid, deadline) {
        Ok(action) => action,
        Err(error) => {
            drop(reader);
            return error_response(stream, "400 Bad Request", &error);
        }
    };
    drop(reader);
    match send(action) {
        Ok(()) => json(stream, "202 Accepted", &serde_json::json!({"ok": true})),
        Err(error) => error_response(stream, "503 Service Unavailable", &error),
    }
}

fn read_action(
    reader: &mut impl std::io::Read,
    request: &Request,
    valid: &impl Fn() -> bool,
    deadline: Instant,
) -> Result<Action, String> {
    let mut body = vec![0; request.length];
    read_exact(reader, &mut body, valid, deadline)?;
    let mut value: serde_json::Value =
        serde_json::from_slice(&body).map_err(|_| "Invalid request".to_owned())?;
    // Home Assistant may send just {"text": …}: that is a notify.
    if let Some(object) = value.as_object_mut()
        && !object.contains_key("action")
    {
        object.insert("action".into(), "notify".into());
    }
    serde_json::from_value(value).map_err(|_| "Invalid request".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn typed_smileys_become_emoji_but_times_and_links_stay() {
        assert_eq!(super::smileys("Hi :) see you <3"), "Hi 🙂 see you ❤️");
        assert_eq!(super::smileys(":D\nxD"), "😄\n😆");
        assert_eq!(super::smileys("at 10:30 http://a.b/:)x"), "at 10:30 http://a.b/:)x");
    }

    #[test]
    fn notes_expire_pinned_ones_stay_and_text_is_checked() {
        let mut data = PhoneData::default();
        data.add_note("  Hello\nthere\u{7}  ", false, 1, 1000).unwrap();
        data.add_note("Pinned", true, 1, 1001).unwrap();
        assert_eq!(data.notes[0].text, "Hello\nthere");
        assert_eq!(data.notes[0].expires, Some(1000 + 3600));
        assert_eq!(data.notes[1].expires, None);
        assert!(data.add_note("   ", false, 1, 1002).is_err());
        assert!(data.add_note(&"x".repeat(NOTE_LIMIT + 1), false, 1, 1002).is_err());
        assert_eq!(data.shown()[0].text, "Pinned");
        assert!(!data.expire(1000 + 3599));
        assert!(data.expire(1000 + 3600));
        assert_eq!(data.notes.len(), 1);
        for index in 0..NOTES_KEPT + 3 {
            data.add_note(&format!("n{index}"), false, 24, 2000 + index as i64).unwrap();
        }
        assert_eq!(data.notes.len(), NOTES_KEPT);
        assert!(data.notes.iter().any(|note| note.pinned));
        assert!(!data.notes.iter().any(|note| note.text == "n0"));
        assert!(data.add_line("Hi, {name}", "Line two").is_ok());
        assert!(data.add_line("", "x").is_err());
        let action: Action =
            serde_json::from_str(r#"{"action":"add_note","text":"Hi"}"#).unwrap();
        assert_eq!(
            action,
            Action::AddNote { text: "Hi".into(), pinned: false, hours: 24 }
        );
    }

    #[test]
    fn the_page_needs_the_current_token_and_changes_reach_the_launcher() {
        let mut service = Service::new(true);
        service.publish(serde_json::json!({"notes": []}));
        service.start("Token1234Token123");
        let Ok(Event::Started(Ok(session))) = service.receiver.recv() else {
            panic!("no session");
        };
        let host = session.url.trim_start_matches("http://").split('/').next().unwrap().to_owned();
        let ask = |request: &str| {
            let mut stream = TcpStream::connect(&host).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            reply
        };
        let get = |path: &str| ask(&format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        assert!(get("/Token1234Token123/state.json").contains(r#"{"notes":[]}"#));
        assert!(get("/Token1234Token123/").contains("200 OK"));
        assert!(get("/wrong/state.json").contains("404"));
        let body = r#"{"action":"add_note","text":"Dinner at 7","pinned":true}"#;
        let reply = ask(&format!(
            "POST /Token1234Token123/action HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ));
        assert!(reply.contains("202"), "{reply}");
        let Ok(Event::Action(action)) = service.receiver.recv_timeout(Duration::from_secs(2)) else {
            panic!("no action");
        };
        assert_eq!(
            action,
            Action::AddNote { text: "Dinner at 7".into(), pinned: true, hours: 24 }
        );
        // New link: the old token stops at once.
        service.start("NewToken5678New56");
        assert!(get("/Token1234Token123/state.json").contains("404"));
        assert!(get("/NewToken5678New56/state.json").contains("200 OK"));
        service.stop();
        assert!(!service.running());
    }

    #[test]
    fn home_assistant_posts_notes_with_its_own_key_and_nothing_else() {
        let mut service = Service::new(true);
        service.publish(serde_json::json!({"notes": []}));
        service.start("Token1234Token123");
        let Ok(Event::Started(Ok(session))) = service.receiver.recv() else {
            panic!("no session");
        };
        let host = session.url.trim_start_matches("http://").split('/').next().unwrap().to_owned();
        let post = |path: &str, body: &str| {
            let mut stream = TcpStream::connect(&host).unwrap();
            stream
                .write_all(
                    format!(
                        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            reply
        };
        // Off until a key is set.
        assert!(post("/HomeAssistantKey01/notify", r#"{"text":"Bins"}"#).contains("404"));
        service.set_home_assistant("HomeAssistantKey01");
        let reply = post(
            "/HomeAssistantKey01/notify",
            r#"{"text":"Bring out the garbage","hours":2,"alert":true}"#,
        );
        assert!(reply.contains("202"), "{reply}");
        let Ok(Event::Action(action)) = service.receiver.recv_timeout(Duration::from_secs(2)) else {
            panic!("no action");
        };
        assert_eq!(
            action,
            Action::Notify {
                text: "Bring out the garbage".into(),
                pinned: false,
                hours: 2,
                alert: true
            }
        );
        // Its key only posts notes: no settings, no page.
        let reply = post(
            "/HomeAssistantKey01/notify",
            r#"{"action":"setting","key":"phone_link","value":false}"#,
        );
        assert!(reply.contains("403"), "{reply}");
        assert!(post("/HomeAssistantKey01/action", r#"{"text":"x"}"#).contains("404"));
        service.stop();
    }

    #[test]
    fn edited_greetings_are_checked_and_replace_the_built_in_lines() {
        use crate::greetings::GreetingStyle;
        let mut data = PhoneData::default();
        let line = |category: &str, title: &str, hidden: bool| GreetingLine {
            category: category.into(),
            title: title.into(),
            subtitle: "Second".into(),
            tags: vec!["morning".into(), "bogus".into()],
            hidden,
        };
        assert!(data.set_greetings("classic", vec![]).is_err());
        assert!(data.set_greetings("rude", vec![line("nowhere", "x", false)]).is_err());
        data.set_greetings(
            "rude",
            vec![
                line("rain", "Wet again, {name}", false),
                line("rain", "Hidden one", true),
                line("rain", "   ", false),
            ],
        )
        .unwrap();
        assert_eq!(data.greetings["rude"].len(), 2);
        assert_eq!(data.greetings["rude"][0].tags, vec!["morning".to_owned()]);
        let custom = data.custom_greetings();
        assert_eq!(custom[&GreetingStyle::Rude].len(), 1);
        assert_eq!(custom[&GreetingStyle::Rude][0].title, "Wet again, {name}");
        let listing = greeting_lines(&data.greetings);
        assert_eq!(listing["styles"]["rude"]["custom"], true);
        assert_eq!(listing["styles"]["nice"]["custom"], false);
        assert!(listing["styles"]["love"]["lines"].as_array().unwrap().len() > 10);
    }
}
