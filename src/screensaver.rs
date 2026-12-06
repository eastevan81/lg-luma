//! Holds back the TV's own screen saver while Luma's slideshow runs.
//!
//! webOS starts its screen saver after a few minutes without remote input when no app reports
//! playing media; changing pictures alone does not count. Before it starts, the TV's power
//! service asks every registered client (`registerScreenSaverRequest`), and a client may answer
//! no (`responseScreenSaverRequest` with `ack: false`). Luma registers once, the first time a
//! slideshow starts, and answers no only while a slideshow runs; otherwise it lets the screen
//! saver start as usual (a paused YouTube video, for example).
//!
//! Luma's own connection is tried first. If the TV refuses it, the registration and answers go
//! through `luna-send` as root for Luma's app ID.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
const CLIENT: &str = "com.east.luma";

#[derive(Default)]
pub struct Holder {
    /// Whether to answer no right now.
    hold: Arc<AtomicBool>,
    #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
    registration: Registration,
}

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
#[derive(Default)]
enum Registration {
    #[default]
    None,
    /// Luma's own connection is trying; the channel says whether it worked.
    Direct(std::sync::mpsc::Receiver<bool>),
    Registered,
    /// Held by a root `luna-send` child.
    Root(crate::app_subscription::AppSubscription),
    Failed,
}

impl Holder {
    /// Answer no to the screen saver (`true`, while the slideshow runs) or let it start.
    pub fn hold(&mut self, hold: bool) {
        self.hold.store(hold, Ordering::SeqCst);
        #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
        if hold && matches!(self.registration, Registration::None) {
            let (sender, receiver) = std::sync::mpsc::channel();
            let flag = self.hold.clone();
            let spawned = std::thread::Builder::new()
                .name("luma-screensaver".into())
                .spawn(move || {
                    let result = crate::luna::subscribe(
                        None,
                        "luna://com.webos.service.tvpower/power/registerScreenSaverRequest",
                        &serde_json::json!({ "subscribe": true, "clientName": CLIENT }),
                        std::time::Duration::from_secs(4),
                        move |message| answer(&message, flag.load(Ordering::SeqCst), false),
                    );
                    if let Err(error) = &result {
                        eprintln!("Luma screen saver: {error}");
                    }
                    let _ = sender.send(result.is_ok());
                });
            self.registration = match spawned {
                Ok(_) => Registration::Direct(receiver),
                Err(_) => Registration::Failed,
            };
        }
    }

    /// Call each frame on the main thread: falls back to the root route if needed.
    pub fn poll(&mut self) {
        #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
        if let Registration::Direct(receiver) = &self.registration {
            match receiver.try_recv() {
                Ok(true) => {
                    eprintln!("Luma screen saver: registered");
                    self.registration = Registration::Registered;
                }
                Ok(false) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Must run on the main thread: the child ends with it.
                    let flag = self.hold.clone();
                    self.registration = match crate::luna::subscribe_as_app(
                        CLIENT,
                        "luna://com.webos.service.tvpower/power/registerScreenSaverRequest",
                        &serde_json::json!({ "subscribe": true, "clientName": CLIENT }),
                        std::time::Duration::from_secs(4),
                        move |message| answer(&message, flag.load(Ordering::SeqCst), true),
                        |accepted| {
                            eprintln!("Luma screen saver: root registration ended ({accepted})")
                        },
                    ) {
                        Ok(subscription) => {
                            eprintln!("Luma screen saver: registered as root");
                            Registration::Root(subscription)
                        }
                        Err(error) => {
                            eprintln!("Luma screen saver: {error}");
                            Registration::Failed
                        }
                    };
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    #[cfg(test)]
    pub fn holding(&self) -> bool {
        self.hold.load(Ordering::SeqCst)
    }
}

/// The TV is about to start its screen saver: answer no while holding.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn answer(message: &serde_json::Value, hold: bool, root: bool) {
    let Some(payload) = response(message, hold) else {
        return;
    };
    eprintln!(
        "Luma screen saver: {}",
        if hold { "held back" } else { "allowed" }
    );
    let uri = "luna://com.webos.service.tvpower/power/responseScreenSaverRequest";
    let _ = std::thread::Builder::new()
        .name("luma-screensaver-answer".into())
        .spawn(move || {
            let result = if root {
                std::process::Command::new("/usr/bin/luna-send")
                    .args(["-n", "1", "-a", CLIENT, uri, &payload.to_string()])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .map(drop)
                    .map_err(|error| error.to_string())
            } else {
                crate::luna::call_with_timeout(uri, &payload, std::time::Duration::from_secs(3))
                    .map(drop)
            };
            if let Err(error) = result {
                eprintln!("Luma screen saver: answer failed: {error}");
            }
        });
}

/// The answer to a screen saver request, or None for other replies (the registration's own).
#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
fn response(message: &serde_json::Value, hold: bool) -> Option<serde_json::Value> {
    let timestamp = message.get("timestamp")?.clone();
    Some(serde_json::json!({
        "clientName": CLIENT,
        "ack": !hold,
        "timestamp": timestamp,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_answered_no_only_while_holding() {
        let request = serde_json::json!({ "state": "Active", "timestamp": 1234 });
        assert_eq!(
            response(&request, true),
            Some(serde_json::json!({ "clientName": CLIENT, "ack": false, "timestamp": 1234 }))
        );
        assert_eq!(response(&request, false).unwrap()["ack"], true);
        // The registration's own reply carries no timestamp: nothing to answer.
        assert_eq!(
            response(
                &serde_json::json!({ "returnValue": true, "subscribed": true }),
                true
            ),
            None
        );
        let mut holder = Holder::default();
        holder.hold(true);
        assert!(holder.holding());
        holder.hold(false);
        assert!(!holder.holding());
    }
}
