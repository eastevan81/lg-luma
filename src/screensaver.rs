//! Holds back the TV's own screen saver while Luma's slideshow runs.
//!
//! webOS starts its screen saver after a few minutes without remote input when no app reports
//! playing media; changing pictures alone does not count. Before it starts, the TV's power
//! service asks every registered client (`registerScreenSaverRequest`), and a client may answer
//! no (`responseScreenSaverRequest` with `ack: false`).
//!
//! Luma runs as an app user and may not register for its app ID (3.18.0: "Permission denied"),
//! so `tv/screensaver.sh` does it as root, started once through Homebrew Channel's exec. It
//! answers no only while the marker file exists and Luma runs. Luma creates the marker when a
//! slideshow starts and removes it when the slideshow ends. This TV starts its screen saver even
//! after a no, so the watcher also switches the TV's screen saver setting off while the marker
//! exists and restores it afterwards. Luma starts the watcher at launch, so it already listens
//! when the first slideshow starts. Every step is written to /tmp/luma-screensaver.log.

#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
const CLIENT: &str = "com.east.luma";
#[cfg_attr(
    not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
    allow(dead_code)
)]
const MARKER: &str = "/tmp/luma-screensaver.hold";

#[derive(Default)]
pub struct Holder {
    hold: bool,
    /// The root watcher was asked to start in this run.
    #[cfg_attr(
        not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
        allow(dead_code)
    )]
    started: bool,
}

impl Holder {
    /// Starts the root watcher once per run, before any slideshow (it replaces an older one).
    pub fn start(&mut self) {
        #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
        if !self.started {
            self.started = true;
            start_watcher();
        }
    }

    /// Answer no to the screen saver (`true`, while the slideshow runs) or let it start.
    pub fn hold(&mut self, hold: bool) {
        if self.hold != hold {
            log(if hold { "slideshow: hold" } else { "slideshow: release" });
        }
        self.hold = hold;
        #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
        {
            if hold {
                if let Err(error) = std::fs::write(MARKER, b"1") {
                    log(&format!("marker failed: {error}"));
                }
                if !self.started {
                    self.started = true;
                    start_watcher();
                }
            } else {
                let _ = std::fs::remove_file(MARKER);
            }
        }
    }

    /// Kept for the main loop; the root watcher needs no polling.
    pub fn poll(&mut self) {}

    #[cfg(test)]
    pub fn holding(&self) -> bool {
        self.hold
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
        let _ = std::fs::remove_file(MARKER);
    }
}

/// Starts `screensaver.sh` as root through Homebrew Channel; it keeps running on its own.
#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
fn start_watcher() {
    let _ = std::thread::Builder::new()
        .name("luma-screensaver-start".into())
        .spawn(|| {
            let script = match crate::platform::install_dir() {
                Ok(directory) => directory.join("screensaver.sh"),
                Err(error) => return log(&format!("no install directory: {error}")),
            };
            let quoted = format!("'{}'", script.to_string_lossy().replace('\'', "'\\''"));
            let result = crate::luna::call_with_timeout(
                "luna://org.webosbrew.hbchannel.service/exec",
                &serde_json::json!({ "command": format!("/bin/sh {quoted} start") }),
                std::time::Duration::from_secs(15),
            );
            match result {
                Ok(reply) => log(&format!("watcher start: {reply}")),
                Err(error) => log(&format!("watcher start failed: {error}")),
            }
        });
}

/// Appends one line to /tmp/luma-screensaver.log on the TV (kept under 64 KiB).
fn log(line: &str) {
    #[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
    {
        use std::io::Write;
        const PATH: &str = "/tmp/luma-screensaver.log";
        if std::fs::metadata(PATH).is_ok_and(|meta| meta.len() > 64 * 1024) {
            let _ = std::fs::remove_file(PATH);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(PATH) {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_secs());
            let _ = writeln!(file, "{now} {line}");
        }
    }
    #[cfg(not(all(feature = "webos", target_os = "linux", target_arch = "arm")))]
    let _ = line;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hold_follows_the_slideshow() {
        let mut holder = Holder::default();
        holder.hold(true);
        assert!(holder.holding());
        holder.hold(false);
        assert!(!holder.holding());
    }
}
