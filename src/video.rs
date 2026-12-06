//! Experimental NAS video backgrounds. The TV's media service (`com.webos.media`) plays the
//! video on its own video plane; while it plays, Luma draws no background picture and leaves
//! the window transparent so the video shows through. Off unless Settings › Backgrounds ›
//! Background type asks for videos.

#[derive(Default)]
pub struct Player {
    #[cfg_attr(
        not(all(feature = "webos", target_os = "linux", target_arch = "arm")),
        allow(dead_code)
    )]
    media_id: Option<String>,
}

#[cfg(all(feature = "webos", target_os = "linux", target_arch = "arm"))]
impl Player {
    /// Loads and starts `url` (which may carry the NAS login: never log it).
    pub fn play(&mut self, url: &str) -> Result<(), String> {
        use serde_json::json;
        use std::time::Duration;
        self.stop();
        let reply = crate::luna::call_with_timeout(
            "luna://com.webos.media/load",
            &json!({
                "uri": url,
                "type": "media",
                "payload": { "option": { "appId": "com.east.luma", "windowId": "_Window_Id_1" } },
            }),
            Duration::from_secs(4),
        )?;
        let id = reply
            .get("mediaId")
            .and_then(|id| id.as_str())
            .ok_or("The TV's media player did not accept the video.")?
            .to_owned();
        crate::luna::call_with_timeout(
            "luna://com.webos.media/play",
            &json!({ "mediaId": id }),
            Duration::from_secs(4),
        )?;
        self.media_id = Some(id);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(id) = self.media_id.take() {
            let _ = crate::luna::call_with_timeout(
                "luna://com.webos.media/unload",
                &serde_json::json!({ "mediaId": id }),
                std::time::Duration::from_secs(2),
            );
        }
    }

    pub fn active(&self) -> bool {
        self.media_id.is_some()
    }
}

#[cfg(not(all(feature = "webos", target_os = "linux", target_arch = "arm")))]
impl Player {
    pub fn play(&mut self, _url: &str) -> Result<(), String> {
        Err("Videos play only on the TV.".into())
    }
    pub fn stop(&mut self) {}
    pub fn active(&self) -> bool {
        false
    }
}
