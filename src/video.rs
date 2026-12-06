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
    media_id: Arc<Mutex<Option<String>>>,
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

/// How long the TV's player may take to open and start a video from the NAS.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
const START_TIME: std::time::Duration = std::time::Duration::from_secs(15);

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
impl Player {
    /// Starts `url` (which may carry the NAS login: never log it) on a worker thread.
    pub fn play(&mut self, url: String, name: String) {
        use serde_json::json;
        self.stop();
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let current = self.generation.clone();
        let media_id = self.media_id.clone();
        let sender = self.sender.clone();
        let spawned = std::thread::Builder::new()
            .name("luma-video".into())
            .spawn(move || {
                eprintln!("Luma video: loading {name}");
                let loaded = crate::luna::call_with_timeout(
                    "luna://com.webos.media/load",
                    &json!({
                        "uri": url,
                        "type": "media",
                        "payload": {
                            "option": { "appId": "com.east.luma", "windowId": "_Window_Id_1" }
                        },
                    }),
                    START_TIME,
                )
                .and_then(|reply| {
                    reply
                        .get("mediaId")
                        .and_then(|id| id.as_str())
                        .map(str::to_owned)
                        .ok_or_else(|| "the TV's player did not accept the video".to_owned())
                });
                let id = match loaded {
                    Ok(id) => id,
                    Err(error) => {
                        let _ = sender.send(Event::Failed(name, error));
                        return;
                    }
                };
                eprintln!("Luma video: loaded {name}, starting");
                let played = crate::luna::call_with_timeout(
                    "luna://com.webos.media/play",
                    &json!({ "mediaId": id }),
                    START_TIME,
                );
                let replaced = current.load(Ordering::SeqCst) != generation;
                if played.is_err() || replaced {
                    unload(&id);
                }
                if replaced {
                    eprintln!("Luma video: {name} was replaced while starting");
                    return;
                }
                match played {
                    Ok(_) => {
                        *media_id.lock().unwrap() = Some(id);
                        let _ = sender.send(Event::Playing(name));
                    }
                    Err(error) => {
                        let _ = sender.send(Event::Failed(name, error));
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
        if let Some(id) = self.media_id.lock().unwrap().take() {
            // Unloading can be slow too: never hold up the frame for it.
            let _ = std::thread::Builder::new()
                .name("luma-video-stop".into())
                .spawn(move || unload(&id));
        }
    }

    pub fn active(&self) -> bool {
        self.media_id.lock().unwrap().is_some()
    }
}

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn unload(id: &str) {
    let _ = crate::luna::call_with_timeout(
        "luna://com.webos.media/unload",
        &serde_json::json!({ "mediaId": id }),
        std::time::Duration::from_secs(4),
    );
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
