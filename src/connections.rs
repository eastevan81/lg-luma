//! Settings › System › Phone setup: Home Assistant and NAS connection details typed on the owner's
//! phone instead of with the remote. While the TV shows the QR dialog this worker serves a small
//! page; every saved change goes back to the launcher, which stores it in its preferences.
//! Secrets are write-only: the page learns whether a token or password is stored, never its value.
use crate::companion::{
    Request, Session, error_response, listen, local_peer, random_token, read_exact,
    redirect_to_page, response, session,
};
use crate::model::{HomeAssistantSettings, WebDavSettings};
use serde::Deserialize;
use std::{
    io::BufReader,
    net::TcpStream,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const MAX_BODY: usize = 8192;
const SESSION_TIME: Duration = Duration::from_secs(600);
const SESSION_REQUEST_LIMIT: usize = 128;
const REQUEST_TIME: Duration = Duration::from_secs(20);
const STOP: u64 = u64::MAX;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connections {
    pub home_assistant: HomeAssistantSettings,
    pub webdav: WebDavSettings,
}

pub enum Event {
    Session(u64, Result<Session, String>),
    Saved(Connections),
    Ended(u64),
}

pub struct Service {
    desired: Arc<AtomicU64>,
    current: Arc<Mutex<Connections>>,
    wake: mpsc::Sender<()>,
    pub receiver: mpsc::Receiver<Event>,
    active: bool,
    generation: u64,
}

impl Service {
    pub fn new(loopback_only: bool) -> Result<Self, String> {
        let desired = Arc::new(AtomicU64::new(0));
        let current = Arc::new(Mutex::new(Connections::default()));
        let (worker_desired, worker_current) = (desired.clone(), current.clone());
        let (sender, receiver) = mpsc::sync_channel(4);
        let (wake, updates) = mpsc::channel();
        thread::Builder::new()
            .name("luma-phone-setup".into())
            .spawn(move || {
                worker(
                    &worker_desired,
                    &worker_current,
                    &sender,
                    &updates,
                    loopback_only,
                )
            })
            .map_err(|e| format!("Could not start phone setup worker: {e}"))?;
        Ok(Self {
            desired,
            current,
            wake,
            receiver,
            active: false,
            generation: 0,
        })
    }

    pub fn set_active(&mut self, active: bool, connections: Connections) {
        if self.active != active {
            self.active = active;
            self.generation += 1;
            if active {
                *self.current.lock().unwrap() = connections;
            }
            self.desired
                .store(if active { self.generation } else { 0 }, Ordering::Release);
            let _ = self.wake.send(());
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.desired.store(STOP, Ordering::Release);
        let _ = self.wake.send(());
    }
}

/// What the page submits. Empty secrets keep the stored ones unless `clear_*` is set.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Form {
    ha_url: String,
    ha_token: String,
    clear_ha: bool,
    webdav_url: String,
    webdav_username: String,
    webdav_password: String,
    clear_webdav: bool,
}

fn clean(text: &str, limit: usize) -> Result<String, String> {
    let text = text.trim();
    if text.len() > limit || text.chars().any(char::is_control) {
        return Err("One of the values is too long or contains invalid characters.".into());
    }
    Ok(text.to_owned())
}

fn apply(current: &Connections, form: &Form) -> Result<Connections, String> {
    let mut next = current.clone();
    if form.clear_ha {
        next.home_assistant = HomeAssistantSettings::default();
    } else {
        let url = clean(&form.ha_url, 300)?.trim_end_matches('/').to_owned();
        if !url.is_empty() && crate::home_assistant::websocket_url(&url).is_none() {
            return Err("Enter the Home Assistant address as http://… or https://…, e.g. http://homeassistant.local:8123".into());
        }
        next.home_assistant.url = url;
        let token = clean(&form.ha_token, 1000)?;
        if !token.is_empty() {
            if token.contains(char::is_whitespace) {
                return Err("The access token must not contain spaces.".into());
            }
            next.home_assistant.token = token;
        }
    }
    if form.clear_webdav {
        next.webdav = WebDavSettings::default();
    } else {
        let url = crate::webdav::normalized_url(&clean(&form.webdav_url, 500)?);
        if !url.is_empty() && !crate::webdav::valid_url(&url) {
            return Err(
                "Enter the NAS folder as http://…, e.g. http://192.168.1.20:5005/photo/TV".into(),
            );
        }
        next.webdav.url = url;
        next.webdav.username = clean(&form.webdav_username, 200)?;
        let password = clean(&form.webdav_password, 300)?;
        if !password.is_empty() {
            next.webdav.password = password;
        }
    }
    Ok(next)
}

/// Connects to what is set up and says how it went, for the phone page. Unset services are
/// `null`. Runs on the phone setup worker, never on the SDL thread.
fn check(connections: &Connections) -> serde_json::Value {
    let result = |ok: bool, message: String| serde_json::json!({"ok": ok, "message": message});
    let home_assistant = connections.home_assistant.configured().then(|| {
        match crate::home_assistant::check(&connections.home_assistant) {
            Ok(()) => result(true, "Connected to Home Assistant.".into()),
            Err(error) => result(false, error),
        }
    });
    let nas = connections.webdav.configured().then(|| {
        match crate::webdav::scan(
            &crate::webdav::agent(),
            &connections.webdav,
            crate::webdav::TEST_TIME,
        ) {
            Ok(catalog) => result(
                !catalog.pictures.is_empty(),
                crate::webdav::summary(&catalog),
            ),
            Err(error) => result(false, error),
        }
    });
    serde_json::json!({"home_assistant": home_assistant, "nas": nas})
}

fn listing(current: &Connections) -> serde_json::Value {
    serde_json::json!({
        "ha_url": current.home_assistant.url,
        "ha_token_set": !current.home_assistant.token.is_empty(),
        "webdav_url": current.webdav.url,
        "webdav_username": current.webdav.username,
        "webdav_password_set": !current.webdav.password.is_empty(),
    })
}

fn worker(
    desired: &AtomicU64,
    shared: &Mutex<Connections>,
    sender: &mpsc::SyncSender<Event>,
    wake: &mpsc::Receiver<()>,
    loopback_only: bool,
) {
    let mut handled = 0;
    loop {
        let generation = desired.load(Ordering::Acquire);
        if generation == STOP {
            break;
        }
        if generation == 0 || generation == handled {
            if wake.recv().is_err() {
                break;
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
                    let host = address.to_string();
                    let commit = |next: Connections| {
                        let mut current = shared.lock().unwrap();
                        if !valid() {
                            return Err("Setup session ended".to_owned());
                        }
                        *current = next.clone();
                        sender
                            .send(Event::Saved(next))
                            .map_err(|_| "Launcher stopped".to_owned())
                    };
                    let snapshot = shared.lock().unwrap().clone();
                    if let Err(error) = serve(&mut stream, &host, &token, &snapshot, valid, commit)
                    {
                        eprintln!("Luma phone setup: {error}");
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25))
                }
                Err(error) => {
                    eprintln!("Luma phone setup server: {error}");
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

fn json(stream: &mut TcpStream, status: &str, body: &serde_json::Value) -> Result<(), String> {
    response(
        stream,
        status,
        "application/json; charset=utf-8",
        body.to_string().as_bytes(),
    )
}

fn serve(
    stream: &mut TcpStream,
    host: &str,
    token: &str,
    current: &Connections,
    valid: impl Fn() -> bool,
    commit: impl FnOnce(Connections) -> Result<(), String>,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(Duration::from_millis(100)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + REQUEST_TIME;
    let mut reader = BufReader::new(&mut *stream);
    let request = match crate::companion::request(
        &mut reader,
        &valid,
        deadline,
        MAX_BODY,
        "Request too large",
    ) {
        Ok(request) => request,
        Err(error) => return error_response(stream, "400 Bad Request", &error),
    };
    if request.foreign(host) {
        return error_response(stream, "403 Forbidden", "Open the address shown on your TV");
    }
    if request.method == "GET" && request.length == 0 && request.target == format!("/{token}") {
        return redirect_to_page(stream, token);
    }
    let Some(route) = request.target.strip_prefix(&format!("/{token}/")) else {
        return error_response(stream, "404 Not Found", "Setup session not found");
    };
    if request.method == "GET" && request.length == 0 {
        let (kind, body): (&str, &[u8]) = match route {
            "config.json" => return json(stream, "200 OK", &listing(current)),
            "" => (
                "text/html; charset=utf-8",
                include_bytes!("../assets/phone-setup/index.html"),
            ),
            "app.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../assets/tile-editor/app.css"),
            ),
            "setup.css" => (
                "text/css; charset=utf-8",
                include_bytes!("../assets/phone-setup/setup.css"),
            ),
            "app.js" => (
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/phone-setup/app.js"),
            ),
            "luma-mark.svg" => ("image/svg+xml", include_bytes!("../assets/app-icon.svg")),
            _ => return error_response(stream, "404 Not Found", "Not found"),
        };
        return response(stream, "200 OK", kind, body);
    }
    if request.method != "POST" || !matches!(route, "save" | "test") {
        return error_response(stream, "405 Method Not Allowed", "Not allowed");
    }
    let form = match read_form(&mut reader, &request, &valid, deadline) {
        Ok(form) => form,
        Err(error) => {
            drop(reader);
            return error_response(stream, "400 Bad Request", &error);
        }
    };
    drop(reader);
    match apply(current, &form) {
        Ok(next) => {
            let mut body = listing(&next);
            if route == "save" {
                commit(next.clone())?;
            }
            // Save and Test both report whether the TV can actually connect.
            body["checks"] = check(&next);
            body["saved"] = (route == "save").into();
            let _ = json(stream, "200 OK", &body);
            Ok(())
        }
        Err(error) => error_response(stream, "422 Unprocessable Content", &error),
    }
}

fn read_form(
    reader: &mut impl std::io::Read,
    request: &Request,
    valid: &impl Fn() -> bool,
    deadline: Instant,
) -> Result<Form, String> {
    let mut body = vec![0; request.length];
    read_exact(reader, &mut body, valid, deadline)?;
    serde_json::from_slice(&body).map_err(|_| "Invalid form".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_secrets_keep_the_stored_ones() {
        let current = Connections {
            home_assistant: HomeAssistantSettings {
                url: "http://ha:8123".into(),
                token: "secret".into(),
            },
            webdav: WebDavSettings {
                url: "http://nas:5005/photo".into(),
                username: "tv".into(),
                password: "pw".into(),
            },
        };
        let form = Form {
            ha_url: "http://192.168.1.20:8123/".into(),
            webdav_url: "http://nas:5005/photo/TV".into(),
            webdav_username: "tv".into(),
            ..Default::default()
        };
        let next = apply(&current, &form).unwrap();
        assert_eq!(next.home_assistant.url, "http://192.168.1.20:8123");
        assert_eq!(next.home_assistant.token, "secret");
        assert_eq!(next.webdav.password, "pw");
        assert!(!listing(&next).to_string().contains("secret"));
        let cleared = apply(
            &current,
            &Form {
                clear_ha: true,
                clear_webdav: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cleared, Connections::default());
        assert!(
            apply(
                &current,
                &Form {
                    ha_url: "ha:8123".into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
}
