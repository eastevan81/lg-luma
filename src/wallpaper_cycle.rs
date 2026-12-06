//! Automatic background cycling with one fixed interval and no per-image exclusions.
use serde::{Deserialize, Deserializer};
use std::time::Duration;

pub const INTERVAL: u64 = 15 * 60;

pub fn due(enabled: bool, changed: u64, now: u64) -> bool {
    enabled && now.saturating_sub(changed) >= INTERVAL
}

pub fn startup_due(enabled: bool, pending: bool, catalog_ready: bool, elapsed: Duration) -> bool {
    enabled && pending && (catalog_ready || elapsed >= Duration::from_secs(3))
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Bool(enabled) => enabled,
        // Preserve enabled preferences from the former duration-based UI.
        serde_json::Value::String(mode) => matches!(
            mode.as_str(),
            "on" | "launch" | "quarter" | "hourly" | "daily"
        ),
        _ => false,
    })
}

pub fn random_u64() -> u64 {
    let mut bytes = [0; 8];
    let _ = getrandom::getrandom(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// Shuffle bag: every id is picked once before any repeats, and never `current` twice in a
/// row. `shown` holds this round's picks; ids that no longer exist are dropped from it.
pub fn shuffle(ids: &[String], shown: &mut Vec<String>, current: &str) -> Option<String> {
    use std::collections::HashSet;
    let all: HashSet<&str> = ids.iter().map(String::as_str).collect();
    shown.retain(|id| all.contains(id.as_str()));
    // The picture on screen when a round starts counts as already shown.
    if shown.is_empty() && all.contains(current) {
        shown.push(current.to_owned());
    }
    let seen: HashSet<&str> = shown.iter().map(String::as_str).collect();
    let mut left: Vec<&String> = ids
        .iter()
        .filter(|id| *id != current && !seen.contains(id.as_str()))
        .collect();
    if left.is_empty() {
        // A new round; the picture on screen counts as already shown.
        shown.clear();
        if all.contains(current) {
            shown.push(current.to_owned());
        }
        left = ids.iter().filter(|id| *id != current).collect();
    }
    if left.is_empty() {
        return None;
    }
    let pick = left[(random_u64() % left.len() as u64) as usize].clone();
    shown.push(pick.clone());
    Some(pick)
}

/// Heads or tails, for mixing TV and NAS pictures.
pub fn coin() -> bool {
    random_u64() & 1 == 1
}

/// Advance in gallery order and wrap; unavailable images are absent from `ids`.
#[cfg(test)]
pub fn next(ids: &[String], current: &str) -> Option<String> {
    let start = ids
        .iter()
        .position(|id| id == current)
        .map_or(0, |index| index + 1);
    (0..ids.len())
        .map(|offset| &ids[(start + offset) % ids.len()])
        .find(|id| *id != current)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_available_background_participates_in_order_and_wraps() {
        let ids = vec!["slate".into(), "dunes".into(), "custom-id".into()];
        assert_eq!(next(&ids, "slate").as_deref(), Some("dunes"));
        assert_eq!(next(&ids, "dunes").as_deref(), Some("custom-id"));
        assert_eq!(next(&ids, "custom-id").as_deref(), Some("slate"));
        assert_eq!(next(&ids, "missing").as_deref(), Some("slate"));
        assert_eq!(next(&["slate".into()], "slate"), None);
        assert_eq!(next(&[], "slate"), None);
    }

    #[test]
    fn cycling_is_due_only_when_enabled_after_fifteen_minutes() {
        assert!(!due(false, 0, u64::MAX));
        assert!(!due(true, 100, 100 + INTERVAL - 1));
        assert!(due(true, 100, 100 + INTERVAL));
        assert!(!due(true, 1_800_000_000, 1_577_836_800));
        assert!(!due(true, u64::MAX, u64::MAX));
    }

    #[test]
    fn enabled_rotation_advances_once_after_startup_catalog_or_timeout() {
        assert!(!startup_due(false, true, true, Duration::ZERO));
        assert!(!startup_due(true, false, true, Duration::ZERO));
        assert!(!startup_due(true, true, false, Duration::from_secs(2)));
        assert!(startup_due(true, true, true, Duration::ZERO));
        assert!(startup_due(true, true, false, Duration::from_secs(3)));
    }

    #[test]
    fn on_off_preferences_default_off_round_trip_and_load_legacy_modes() {
        assert!(!crate::model::Preferences::default().wallpaper_cycle);
        for enabled in [false, true] {
            let preferences: crate::model::Preferences =
                serde_json::from_value(serde_json::json!({"wallpaper_cycle": enabled})).unwrap();
            assert_eq!(preferences.wallpaper_cycle, enabled);
            assert_eq!(
                serde_json::to_value(preferences).unwrap()["wallpaper_cycle"],
                enabled
            );
        }
        for mode in ["on", "launch", "quarter", "hourly", "daily"] {
            let preferences: crate::model::Preferences =
                serde_json::from_value(serde_json::json!({"wallpaper_cycle": mode})).unwrap();
            assert!(preferences.wallpaper_cycle);
        }
        for value in [
            serde_json::json!("off"),
            serde_json::json!("weekly"),
            serde_json::json!(3),
            serde_json::Value::Null,
        ] {
            let preferences: crate::model::Preferences = serde_json::from_value(
                serde_json::json!({"wallpaper_cycle": value, "show_greeting": false}),
            )
            .unwrap();
            assert!(!preferences.wallpaper_cycle);
            assert!(!preferences.show_greeting);
        }
    }
}

#[cfg(test)]
mod shuffle_tests {
    use super::shuffle;

    #[test]
    fn every_picture_once_before_repeats() {
        let ids: Vec<String> = (0..7).map(|i| format!("p{i}")).collect();
        let mut shown = vec![];
        let mut current = "p0".to_owned();
        let mut round = vec![];
        for _ in 0..6 {
            current = shuffle(&ids, &mut shown, &current).unwrap();
            round.push(current.clone());
        }
        round.sort();
        round.dedup();
        assert_eq!(
            round.len(),
            6,
            "six different pictures before p0 could repeat"
        );
        assert!(!round.contains(&"p0".to_owned()));
        // The bag is empty now: a new round starts, without repeating the current picture.
        let next = shuffle(&ids, &mut shown, &current).unwrap();
        assert_ne!(next, current);
    }

    #[test]
    fn deleted_pictures_leave_the_bag() {
        let ids = vec!["a".to_owned(), "b".to_owned()];
        let mut shown = vec!["gone".to_owned(), "a".to_owned()];
        assert_eq!(shuffle(&ids, &mut shown, "a").as_deref(), Some("b"));
        assert_eq!(shown, ["a", "b"]);
        assert_eq!(shuffle(&ids, &mut shown, "b").as_deref(), Some("a"));
        assert_eq!(shuffle(&["a".to_owned()], &mut vec![], "a"), None);
    }
}
