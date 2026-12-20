//! The settings the phone link page can change. Only the fields listed here are shown or
//! accepted: connection details, tokens and passwords stay on the TV.
use crate::model::Preferences;
use serde::Serialize;
use serde_json::{Value, json};

enum Kind {
    Toggle,
    /// The allowed values, as saved, with labels.
    Choice(Vec<(Value, String)>),
    Text(usize),
}

struct Field {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    kind: Kind,
}

/// "one_line" → "One line".
fn label(value: &Value) -> String {
    let text = match value {
        Value::String(text) => text.replace('_', " "),
        other => other.to_string(),
    };
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn choice<T: Serialize>(values: impl IntoIterator<Item = T>) -> Kind {
    Kind::Choice(
        values
            .into_iter()
            .filter_map(|value| serde_json::to_value(value).ok())
            .map(|value| {
                let label = label(&value);
                (value, label)
            })
            .collect(),
    )
}

fn numbers<T: Serialize + Copy>(values: &[T], unit: &str) -> Kind {
    Kind::Choice(
        values
            .iter()
            .filter_map(|value| serde_json::to_value(value).ok())
            .map(|value| {
                let label = if value == json!(0) {
                    "Off".to_owned()
                } else {
                    format!("{value} {unit}")
                };
                (value, label)
            })
            .collect(),
    )
}

fn fields() -> Vec<Field> {
    use crate::model::*;
    let field = |key, group, label, kind| Field {
        key,
        group,
        label,
        kind,
    };
    vec![
        field("ui_style", "Appearance", "Style", choice(UiStyle::ALL)),
        field(
            "language",
            "Appearance",
            "Language",
            Kind::Choice(
                crate::i18n::Language::ALL
                    .into_iter()
                    .filter_map(|language| {
                        serde_json::to_value(language)
                            .ok()
                            .map(|value| (value, language.name().to_owned()))
                    })
                    .collect(),
            ),
        ),
        field("hour_24", "Appearance", "24-hour clock", Kind::Toggle),
        field("show_seconds", "Appearance", "Show seconds", Kind::Toggle),
        field("date_format", "Appearance", "Date format", choice(DateFormat::ALL)),
        field("reduced_motion", "Appearance", "Reduce motion", Kind::Toggle),
        field("ui_sounds", "Appearance", "Sounds", Kind::Toggle),
        field("show_greeting", "Greeting", "Show greeting", Kind::Toggle),
        field(
            "greeting_style",
            "Greeting",
            "Greeting style",
            choice(crate::greetings::GreetingStyle::ALL),
        ),
        field("greeting_name", "Greeting", "Her name (girlfriend mode)", Kind::Text(40)),
        field("greeting_weather", "Greeting", "Show weather", Kind::Toggle),
        field("show_date", "Greeting", "Show date", Kind::Toggle),
        field("show_weather", "Widgets", "Weather", Kind::Toggle),
        field(
            "temperature_unit",
            "Widgets",
            "Temperature",
            choice([crate::weather::Unit::Celsius, crate::weather::Unit::Fahrenheit]),
        ),
        field("weather_style", "Widgets", "Weather style", choice(WeatherStyle::ALL)),
        field("weather_icons", "Widgets", "Weather icons", choice(WeatherIconStyle::ALL)),
        field("show_forecast", "Widgets", "5-day forecast", Kind::Toggle),
        field("show_notes", "Widgets", "Notes", Kind::Toggle),
        field("widget_shadow", "Widgets", "Widget shadow", choice(WidgetShadow::ALL)),
        field(
            "widget_shadow_strength",
            "Widgets",
            "Shadow strength",
            choice(ShadowStrength::ALL),
        ),
        field("notes_right", "Widgets", "Notes on the right", Kind::Toggle),
        field("theme_filter", "Backgrounds", "Theme filter on pictures", Kind::Toggle),
        field("themed_icons", "Appearance", "Themed app icons", Kind::Toggle),
        field("color_emoji", "Widgets", "Colour emoji", Kind::Toggle),
        field("connect_widgets", "Widgets", "Connect widget tiles", Kind::Toggle),
        field("glass_frost", "Widgets", "Glass frost", numbers(&crate::model::GLASS_FROSTS, "%")),
        field("app_sorting", "Apps", "Sort apps", choice(AppSorting::ALL)),
        field("app_drawer_style", "Apps", "App drawer", choice(AppDrawerStyle::ALL)),
        field("show_drawer_app_names", "Apps", "App names", Kind::Toggle),
        field(
            "recent_apps_behavior",
            "Apps",
            "Recent apps",
            choice(RecentAppsBehavior::ALL),
        ),
        field("wallpaper_source", "Backgrounds", "Pictures from", choice(WallpaperSource::ALL)),
        field("wallpaper_fit", "Backgrounds", "Fit", choice(WallpaperFit::ALL)),
        field("wallpaper_vignette", "Backgrounds", "Vignette", choice(crate::model::Vignette::ALL)),
        field("wallpaper_effect", "Backgrounds", "Effect", choice(crate::model::PictureEffect::ALL)),
        field(
            "text_size",
            "Appearance",
            "Text size (%)",
            Kind::Choice(crate::state::TEXT_SIZES.iter().map(|size| (json!(size), format!("{size} %"))).collect()),
        ),
        field("wallpaper_tone", "Backgrounds", "Colour tone", choice(crate::model::PictureTone::ALL)),
        field("wallpaper_cycle", "Backgrounds", "Change daily", Kind::Toggle),
        field("wallpaper_gradient", "Backgrounds", "Gradient", Kind::Toggle),
        field(
            "slideshow_after",
            "Slideshow",
            "Start after",
            numbers(&SLIDESHOW_AFTER, "min"),
        ),
        field(
            "slideshow_interval",
            "Slideshow",
            "Each picture",
            numbers(&SLIDESHOW_INTERVALS, "s"),
        ),
        field("slideshow_zoom", "Slideshow", "Zoom", numbers(&SLIDE_ZOOMS, "%")),
        field("slideshow_fade", "Slideshow", "Transition time", numbers(&crate::model::SLIDE_FADES, "s")),
        field("slideshow_pan", "Slideshow", "Pan", numbers(&SLIDE_PANS, "%")),
        field(
            "slideshow_tilt_tenths",
            "Slideshow",
            "Tilt",
            Kind::Choice(
                SLIDE_TILTS
                    .iter()
                    .map(|tenths| {
                        (
                            json!(tenths),
                            if *tenths == 0 {
                                "Off".to_owned()
                            } else {
                                format!("± {}°", f32::from(*tenths) / 10.)
                            },
                        )
                    })
                    .collect(),
            ),
        ),
        field("slideshow_speed", "Slideshow", "Speed", choice(MotionSpeed::ALL)),
        field("slideshow_fill", "Slideshow", "Fill screen", Kind::Toggle),
        field("slideshow_clock", "Slideshow", "Clock", Kind::Toggle),
        field("slideshow_name", "Slideshow", "Picture name", Kind::Toggle),
        field("slideshow_notes", "Slideshow", "Notes", Kind::Toggle),
    ]
}

/// The fields with their current values, for the page.
pub fn listing(preferences: &Preferences) -> Value {
    let saved = serde_json::to_value(preferences).unwrap_or_default();
    Value::Array(
        fields()
            .into_iter()
            .map(|field| {
                let mut entry = json!({
                    "key": field.key,
                    "group": field.group,
                    "label": field.label,
                    "value": saved[field.key],
                });
                match field.kind {
                    Kind::Toggle => entry["kind"] = "toggle".into(),
                    Kind::Text(limit) => {
                        entry["kind"] = "text".into();
                        entry["limit"] = limit.into();
                    }
                    Kind::Choice(options) => {
                        entry["kind"] = "choice".into();
                        entry["options"] = options
                            .into_iter()
                            .map(|(value, label)| json!({"value": value, "label": label}))
                            .collect();
                    }
                }
                entry
            })
            .collect(),
    )
}

/// Applies one change from the page; only listed fields and allowed values.
pub fn apply(preferences: &mut Preferences, key: &str, value: Value) -> Result<(), String> {
    let field = fields()
        .into_iter()
        .find(|field| field.key == key)
        .ok_or("This setting can only be changed on the TV.")?;
    let value = match (&field.kind, value) {
        (Kind::Toggle, value @ Value::Bool(_)) => value,
        (Kind::Text(limit), Value::String(text)) => {
            let text: String = text.trim().chars().filter(|c| !c.is_control()).collect();
            if text.chars().count() > *limit {
                return Err(format!("Keep it under {limit} characters."));
            }
            Value::String(text)
        }
        (Kind::Choice(options), value) if options.iter().any(|(option, _)| *option == value) => {
            value
        }
        _ => return Err("That value is not allowed.".into()),
    };
    let mut saved = serde_json::to_value(&*preferences).map_err(|e| e.to_string())?;
    saved[key] = value;
    *preferences = serde_json::from_value(saved).map_err(|_| "That value is not allowed.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_settings_and_values_change() {
        let mut preferences = Preferences::default();
        let listing = listing(&preferences);
        let keys: Vec<&str> = listing
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["key"].as_str().unwrap())
            .collect();
        assert!(!keys.iter().any(|key| key.contains("webdav")));
        // Every listed key exists in the saved preferences.
        let saved = serde_json::to_value(&preferences).unwrap();
        for key in &keys {
            assert!(saved.get(key).is_some(), "{key}");
        }
        apply(&mut preferences, "slideshow_tilt_tenths", json!(15)).unwrap();
        assert_eq!(preferences.slideshow_tilt_tenths, 15);
        apply(&mut preferences, "ui_style", json!("tiles")).unwrap();
        assert_eq!(preferences.ui_style, crate::model::UiStyle::Tiles);
        apply(&mut preferences, "slideshow_after", json!(10)).unwrap();
        assert_eq!(preferences.slideshow_after, 10);
        apply(&mut preferences, "greeting_name", json!("  Anna\u{7} ")).unwrap();
        assert_eq!(preferences.greeting_name, "Anna");
        assert!(apply(&mut preferences, "slideshow_after", json!(7)).is_err());
        assert!(apply(&mut preferences, "ui_style", json!("disco")).is_err());
        assert!(apply(&mut preferences, "slideshow_notes", json!("yes")).is_err());
        assert!(apply(&mut preferences, "slideshow_tilt_tenths", json!(30)).is_err());
        assert!(apply(&mut preferences, "webdav", json!({})).is_err());
        assert!(apply(&mut preferences, "greeting_name", json!("x".repeat(41))).is_err());
    }
}
