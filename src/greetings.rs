//! Greeting styles. "Classic" is Luma's time-of-day greeting; "Nice", "Rude" and "Naughty" are
//! weather-aware headlines with a subtitle, and "Random" picks one of those three for each
//! rotation. The Rude lines, categories and selection rules are ported from
//! funnymataleao/luma-webos-launcher 2.2.160 (MIT, © Luma contributors); see `greeting-phrases.md`.
use crate::weather::Reading;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GreetingStyle {
    #[default]
    Classic,
    Nice,
    Rude,
    Naughty,
    /// Girlfriend mode: loving lines with the name from Settings.
    Love,
    Random,
}

impl GreetingStyle {
    pub const ALL: [Self; 6] = [
        Self::Classic,
        Self::Nice,
        Self::Rude,
        Self::Naughty,
        Self::Love,
        Self::Random,
    ];
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Classic => "greetingClassic",
            Self::Nice => "greetingNice",
            Self::Rude => "greetingRude",
            Self::Naughty => "greetingNaughty",
            Self::Love => "greetingLove",
            Self::Random => "greetingRandom",
        }
    }
    pub fn hint_key(self) -> &'static str {
        match self {
            Self::Classic => "greetingClassicHint",
            Self::Nice => "greetingNiceHint",
            Self::Rude => "greetingRudeHint",
            Self::Naughty => "greetingNaughtyHint",
            Self::Love => "greetingLoveHint",
            Self::Random => "greetingRandomHint",
        }
    }
    /// Weather headlines instead of the time-of-day greeting.
    pub fn headlines(self) -> bool {
        self != Self::Classic
    }
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|style| *style == self)
            .unwrap_or(0)
    }
}

/// The weather category seen on one local day, so repeated harsh days can be called out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayRecord {
    pub day: i32,
    pub category: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    ClearNice,
    Chilly,
    Cold,
    Frost,
    Hot,
    Cloudy,
    Rain,
    Thunder,
    Snow,
    Wind,
    Fog,
    Night,
    Still,
    Change,
    /// Girlfriend mode lines that fit any weather.
    Any,
}

impl Category {
    pub const ALL: [Self; 15] = [
        Self::ClearNice,
        Self::Chilly,
        Self::Cold,
        Self::Frost,
        Self::Hot,
        Self::Cloudy,
        Self::Rain,
        Self::Thunder,
        Self::Snow,
        Self::Wind,
        Self::Fog,
        Self::Night,
        Self::Still,
        Self::Change,
        Self::Any,
    ];
    /// The name in the phrase files and on the phone page.
    pub fn key(self) -> &'static str {
        match self {
            Self::ClearNice => "clear_nice",
            Self::Chilly => "chilly",
            Self::Cold => "cold",
            Self::Frost => "frost",
            Self::Hot => "hot",
            Self::Cloudy => "cloudy",
            Self::Rain => "rain",
            Self::Thunder => "thunder",
            Self::Snow => "snow",
            Self::Wind => "wind",
            Self::Fog => "fog",
            Self::Night => "night",
            Self::Still => "still",
            Self::Change => "change",
            Self::Any => "any",
        }
    }
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s {
            "clear_nice" => Self::ClearNice,
            "chilly" => Self::Chilly,
            "cold" => Self::Cold,
            "frost" => Self::Frost,
            "hot" => Self::Hot,
            "cloudy" => Self::Cloudy,
            "rain" => Self::Rain,
            "thunder" => Self::Thunder,
            "snow" => Self::Snow,
            "wind" => Self::Wind,
            "fog" => Self::Fog,
            "night" => Self::Night,
            "still" => Self::Still,
            "change" => Self::Change,
            "any" => Self::Any,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ClearNice => "sunny",
            Self::Chilly => "chilly",
            Self::Cold => "cold",
            Self::Frost => "frost",
            Self::Hot => "hot",
            Self::Cloudy => "grey",
            Self::Rain => "rain",
            Self::Thunder => "storm",
            Self::Snow => "snow",
            Self::Wind => "windy",
            Self::Fog => "fog",
            Self::Night => "night",
            Self::Still => "still",
            Self::Change => "change",
            Self::Any => "any",
        }
    }
    pub fn harsh(self) -> bool {
        matches!(
            self,
            Self::Cold | Self::Frost | Self::Rain | Self::Cloudy | Self::Hot
        )
    }
    /// Highlight colour of the original design, used when the Appearance accent is not applied.
    pub fn accent(self) -> u32 {
        match self {
            Self::Frost | Self::Cold | Self::Chilly => 0x7db9ff,
            Self::Hot => 0xffb651,
            Self::Snow | Self::Rain | Self::Thunder => 0x9bdbfa,
            Self::Cloudy | Self::Fog => 0xc4c7d3,
            Self::ClearNice | Self::Any => 0xff859d,
            _ => 0xffa66c,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub category: Category,
    pub title: String,
    pub subtitle: String,
    /// Time of day or weekday the line is for (girlfriend mode); empty: always.
    pub tags: Vec<String>,
}

/// The Rude lines.
#[cfg(test)]
pub fn templates() -> &'static [Template] {
    templates_for(GreetingStyle::Rude)
}

/// The lines of one headline style; Classic and Random have none of their own.
pub fn templates_for(style: GreetingStyle) -> &'static [Template] {
    static NICE: OnceLock<Vec<Template>> = OnceLock::new();
    static RUDE: OnceLock<Vec<Template>> = OnceLock::new();
    static NAUGHTY: OnceLock<Vec<Template>> = OnceLock::new();
    static LOVE: OnceLock<Vec<Template>> = OnceLock::new();
    match style {
        GreetingStyle::Love => LOVE.get_or_init(|| parse(include_str!("greeting-phrases-love.md"))),
        GreetingStyle::Nice => NICE.get_or_init(|| parse(include_str!("greeting-phrases-nice.md"))),
        GreetingStyle::Naughty => {
            NAUGHTY.get_or_init(|| parse(include_str!("greeting-phrases-naughty.md")))
        }
        _ => RUDE.get_or_init(|| parse(include_str!("greeting-phrases.md"))),
    }
}

fn parse(source: &str) -> Vec<Template> {
    {
        let mut current = None;
        let mut table = Vec::new();
        for line in source.lines() {
            if let Some(heading) = line.strip_prefix("## ") {
                current = Category::from_label(heading.split_whitespace().next().unwrap_or(""));
            } else if let (Some(category), Some(phrase)) = (current, line.strip_prefix("- "))
                && let Some((title, subtitle)) = phrase.split_once(" — ")
            {
                let (subtitle, tags) = match subtitle.strip_suffix(']').and_then(|s| s.rsplit_once(" [")) {
                    Some((subtitle, tags)) => (
                        subtitle,
                        tags.split(',').map(|tag| tag.trim().to_owned()).collect(),
                    ),
                    None => (subtitle, Vec::new()),
                };
                table.push(Template {
                    category,
                    title: title.into(),
                    subtitle: subtitle.into(),
                    tags,
                });
            }
        }
        table
    }
}

pub fn weather_category(reading: Reading, hour: u8) -> Category {
    // WMO codes. Unknown codes still resolve to temperature/sky, never to a blank title.
    match reading.code {
        95 | 96 | 99 => return Category::Thunder,
        71 | 73 | 75 | 77 | 85 | 86 => return Category::Snow,
        51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => return Category::Rain,
        45 | 48 => return Category::Fog,
        _ => {}
    }
    if reading.wind_speed >= 35.0 {
        return Category::Wind;
    }
    if !reading.is_day || !(5..23).contains(&hour) {
        return Category::Night;
    }
    if reading.temperature < 0.0 {
        return Category::Frost;
    }
    if reading.temperature < 5.0 {
        return Category::Cold;
    }
    if reading.temperature >= 25.0 {
        return Category::Hot;
    }
    if matches!(reading.code, 2 | 3) {
        return Category::Cloudy;
    }
    if reading.temperature < 15.0 {
        Category::Chilly
    } else {
        Category::ClearNice
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Phrase {
    pub category: Category,
    pub title: String,
    pub subtitle: String,
}

#[derive(Default)]
pub struct Engine {
    pub current: Option<Phrase>,
    pub previous: Option<Phrase>,
    pub changed_at: Option<Instant>,
    last_category: Option<Category>,
    last_reading: Option<Reading>,
    last_update: i64,
    last_choice: Option<usize>,
    chosen_category: Option<Category>,
    chosen_bucket: i64,
    change_until: i64,
    old_label: String,
    new_label: String,
    delta: i32,
    chosen_style: Option<GreetingStyle>,
    /// The name girlfriend mode puts into its lines.
    pub name: String,
    /// Own lines sent from the phone for girlfriend mode, mixed in with the built-in ones.
    pub own_lines: Vec<(String, String)>,
    /// Lines edited on the phone, replacing a style's built-in ones (hidden lines left out).
    custom: std::collections::HashMap<GreetingStyle, Vec<Template>>,
    chosen_own: usize,
    chosen_name: String,
}

impl Engine {
    /// A style's lines: edited on the phone, or the built-in ones.
    pub fn lines(&self, style: GreetingStyle) -> &[Template] {
        self.custom
            .get(&style)
            .map_or_else(|| templates_for(style), Vec::as_slice)
    }

    /// Takes the phone's edited lines; the next sync picks a new line when they changed.
    pub fn set_custom(&mut self, custom: std::collections::HashMap<GreetingStyle, Vec<Template>>) {
        if self.custom != custom {
            self.custom = custom;
            self.chosen_style = None;
            self.current = None;
        }
    }

    /// Choose the headline for the current reading. Returns true when `history` changed and
    /// preferences should be saved. Without a valid reading the Classic greeting is shown.
    pub fn sync(
        &mut self,
        style: GreetingStyle,
        history: &mut Vec<DayRecord>,
        reading: Option<(Reading, i64)>,
        now: i64,
        day: i32,
        hour: u8,
    ) -> bool {
        if style == GreetingStyle::Love {
            self.sync_love(reading.map(|(r, _)| r).filter(|r| r.valid()), now, day, hour);
            return false;
        }
        let Some((reading, updated_at)) = reading.filter(|(r, _)| r.valid()) else {
            if self.current.is_some() {
                self.previous = self.current.take();
                self.changed_at = Some(Instant::now());
            }
            return false;
        };
        let base = weather_category(reading, hour);
        let changed_reading = self.last_update != updated_at || self.last_reading != Some(reading);
        let mut save = false;
        if changed_reading {
            if let Some(old) = self.last_category
                && old != base
            {
                self.change_until = now + 3600;
                self.old_label = old.label().into();
                self.new_label = base.label().into();
                self.delta = self
                    .last_reading
                    .map_or(0, |r| (reading.temperature - r.temperature).round() as i32);
            }
            if let Some(three_hours_ago) = reading.temperature_3h_ago
                && (reading.temperature - three_hours_ago).abs() >= 6.0
                && (now - updated_at).abs() < 3600
            {
                self.change_until = now + 3600;
                self.old_label = format!("{three_hours_ago:.0}°");
                self.new_label = format!("{:.0}°", reading.temperature);
                self.delta = (reading.temperature - three_hours_ago).round() as i32;
            }
            self.last_reading = Some(reading);
            self.last_category = Some(base);
            self.last_update = updated_at;
            if !history
                .iter()
                .any(|record| record.day == day && record.category == base.label())
            {
                history.retain(|record| record.day != day);
                history.push(DayRecord {
                    day,
                    category: base.label().into(),
                });
                history.sort_by_key(|r| r.day);
                if history.len() > 14 {
                    history.drain(..history.len() - 14);
                }
                save = true;
            }
        }
        let mut run = 0;
        if base.harsh() {
            let mut d = day;
            for entry in history.iter().rev() {
                if entry.day == d && entry.category == base.label() {
                    run += 1;
                    d -= 1;
                } else if entry.day < d {
                    break;
                }
            }
        }
        let category = if now < self.change_until {
            Category::Change
        } else if run >= 2 {
            Category::Still
        } else {
            base
        };
        let bucket = now.div_euclid(3 * 3600);
        // Random: one of the three headline styles per rotation, stable within it.
        let style = if style == GreetingStyle::Random {
            let mix = (bucket as u64)
                .wrapping_mul(0x9e3779b97f4a7c15)
                .rotate_left(29);
            [
                GreetingStyle::Nice,
                GreetingStyle::Rude,
                GreetingStyle::Naughty,
            ][(mix % 3) as usize]
        } else {
            style
        };
        if self
            .current
            .as_ref()
            .is_some_and(|p| p.category == category)
            && self.chosen_category == Some(category)
            && self.chosen_bucket == bucket
            && self.chosen_style == Some(style)
        {
            return save;
        }
        let choices: Vec<_> = self
            .lines(style)
            .iter()
            .filter(|t| {
                if t.category != category {
                    return false;
                }
                if category == Category::Still {
                    let keyword = match base {
                        Category::Cold | Category::Frost => "cold",
                        Category::Rain => "raining",
                        Category::Cloudy => "grey",
                        Category::Hot => "hot",
                        _ => return false,
                    };
                    return t.title.to_ascii_lowercase().contains(keyword);
                }
                if category == Category::Change && t.title.contains("colder") {
                    return self.delta < 0;
                }
                true
            })
            .collect();
        if choices.is_empty() {
            return save;
        }
        // Pseudorandom across category and elapsed time, but stable until the next rotation.
        let seed = (now as u64).rotate_left(17)
            ^ ((reading.temperature.to_bits() >> 16).wrapping_mul(0x9e3779b97f4a7c15))
            ^ (category as u64).wrapping_mul(0xbf58476d1ce4e5b9);
        let mut index = (seed as usize) % choices.len();
        if self.chosen_category == Some(category)
            && self.last_choice == Some(index)
            && choices.len() > 1
        {
            index = (index + 1) % choices.len();
        }
        let selected = choices[index];
        let name = self.name.trim();
        let name = if name.is_empty() { "you" } else { name };
        let fill = |text: &str| {
            text.replace("{name}", name)
                .replace("{N}", &run.to_string())
                .replace("{old}", &self.old_label)
                .replace("{new}", &self.new_label)
                .replace("{delta}", &self.delta.abs().to_string())
        };
        let phrase = Phrase {
            category,
            title: fill(&selected.title),
            subtitle: fill(&selected.subtitle),
        };
        self.previous = self.current.replace(phrase);
        self.changed_at = Some(Instant::now());
        self.last_choice = Some(index);
        self.chosen_category = Some(category);
        self.chosen_bucket = bucket;
        self.chosen_style = Some(style);
        save
    }
}

impl Engine {
    /// Girlfriend mode: a loving line for the weather (or any weather), the time of day and the
    /// weekday, with the name filled in. Works without a weather location too. Changes every
    /// three hours.
    fn sync_love(&mut self, reading: Option<Reading>, now: i64, day: i32, hour: u8) {
        let weather = reading.map(|reading| weather_category(reading, hour));
        let weekday = day.rem_euclid(7) as usize; // 1970-01-01 was a Thursday.
        let weekday = (weekday + 3) % 7; // 0 = Monday
        let time = match hour {
            5..=11 => "morning",
            12..=17 => "afternoon",
            18..=22 => "evening",
            _ => "night",
        };
        let today = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"][weekday];
        let fits = |template: &&Template| {
            (template.category == Category::Any || Some(template.category) == weather)
                && template.tags.iter().all(|tag| {
                    tag == time || tag == today || (tag == "weekend" && weekday >= 5)
                })
        };
        let bucket = now.div_euclid(3 * 3600);
        let category = weather.unwrap_or(Category::Any);
        if self.current.is_some()
            && self.chosen_style == Some(GreetingStyle::Love)
            && self.chosen_bucket == bucket
            && self.chosen_category == Some(category)
            && self.chosen_name == self.name
            && self.chosen_own == self.own_lines.len()
        {
            return;
        }
        let own: Vec<Template> = self
            .own_lines
            .iter()
            .map(|(title, subtitle)| Template {
                category: Category::Any,
                title: title.clone(),
                subtitle: subtitle.clone(),
                tags: Vec::new(),
            })
            .collect();
        let choices: Vec<_> = self
            .lines(GreetingStyle::Love)
            .iter()
            .filter(fits)
            .chain(own.iter())
            .collect();
        if choices.is_empty() {
            return;
        }
        let seed = (bucket as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23)
            ^ (category as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let index = (seed % choices.len() as u64) as usize;
        let selected = choices[index];
        let name = self.name.trim();
        let name = if name.is_empty() { "love" } else { name };
        let phrase = Phrase {
            category,
            title: selected.title.replace("{name}", name),
            subtitle: selected.subtitle.replace("{name}", name),
        };
        self.previous = self.current.replace(phrase);
        self.changed_at = Some(Instant::now());
        self.last_choice = Some(index);
        self.chosen_category = Some(category);
        self.chosen_bucket = bucket;
        self.chosen_style = Some(GreetingStyle::Love);
        self.chosen_name = self.name.clone();
        self.chosen_own = self.own_lines.len();
    }
}

/// Words that take the highlight colour.
pub fn is_swear(word: &str) -> bool {
    let w = word
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .to_lowercase();
    const ROOTS: [&str; 11] = [
        "fuck", "shit", "damn", "bitch", "crap", "piss", "bastard", "arse", "bollock", "wank",
        "dick",
    ];
    ROOTS.iter().any(|root| w.contains(root))
        || matches!(w.as_str(), "hell" | "ass" | "balls" | "bloody" | "wtf")
        || w.starts_with("balls-")
}

/// A clean phrase highlights one weather word instead.
pub fn accent_word(title: &str) -> Option<&str> {
    if title.split_whitespace().any(is_swear) {
        return None;
    }
    title.split_whitespace().find(|token| {
        [
            "oven",
            "fridge",
            "grey",
            "snow",
            "sun",
            "rain",
            "wind",
            "cold",
            "fog",
            "hot",
            "night",
            "thunder",
            "sexy",
            "gorgeous",
            "babe",
            "handsome",
            "cutie",
            "lovely",
            "beautiful",
            "frost",
        ]
        .iter()
        .any(|key| token.to_ascii_lowercase().contains(key))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn girlfriend_mode_fits_time_day_and_weather_and_uses_the_name() {
        let lines = templates_for(GreetingStyle::Love);
        assert!((60..=80).contains(&lines.len()), "{}", lines.len());
        assert!(lines.iter().all(|line| !line.subtitle.contains('[')));
        let mut engine = Engine {
            name: "Mia".into(),
            ..Engine::default()
        };
        // A Friday evening, no weather location.
        let friday = 20_000 + ((4 - (20_000 + 3) % 7) + 7) % 7;
        let now = i64::from(friday) * 86_400 + 19 * 3600;
        engine.sync(GreetingStyle::Love, &mut Vec::new(), None, now, friday, 19);
        let phrase = engine.current.clone().expect("a line without weather");
        assert!(!phrase.title.contains("{name}") && !phrase.subtitle.contains("{name}"));
        let chosen = lines
            .iter()
            .find(|line| line.title.replace("{name}", "Mia") == phrase.title)
            .unwrap();
        assert!(chosen.tags.iter().all(|tag| ["evening", "fri"].contains(&tag.as_str())));
        // Stable within the three hours, new after.
        engine.sync(GreetingStyle::Love, &mut Vec::new(), None, now + 60, friday, 19);
        assert_eq!(engine.current.as_ref(), Some(&phrase));
        engine.name = String::new();
        engine.sync(GreetingStyle::Love, &mut Vec::new(), None, now + 60, friday, 19);
        assert!(!engine.current.as_ref().unwrap().title.contains("Mia"));
    }

    use super::*;
    fn reading(t: f64, code: u8) -> Reading {
        Reading {
            temperature: t,
            code,
            is_day: true,
            wind_speed: 0.,
            temperature_3h_ago: None,
        }
    }
    #[test]
    fn all_original_phrases_are_loaded() {
        assert_eq!(templates().len(), 60);
        for row in templates() {
            assert!(!row.title.is_empty() && !row.subtitle.is_empty());
        }
    }
    #[test]
    fn priority_and_wmo_codes() {
        assert_eq!(weather_category(reading(30., 95), 12), Category::Thunder);
        assert_eq!(weather_category(reading(30., 85), 12), Category::Snow);
        assert_eq!(weather_category(reading(30., 51), 12), Category::Rain);
        assert_eq!(weather_category(reading(20., 45), 12), Category::Fog);
        let windy = Reading {
            wind_speed: 36.,
            ..reading(20., 0)
        };
        assert_eq!(weather_category(windy, 12), Category::Wind);
        assert_eq!(weather_category(reading(-1., 0), 12), Category::Frost);
        assert_eq!(weather_category(reading(4., 0), 12), Category::Cold);
        assert_eq!(weather_category(reading(14., 0), 12), Category::Chilly);
        assert_eq!(weather_category(reading(15., 0), 12), Category::ClearNice);
        assert_eq!(weather_category(reading(25., 0), 12), Category::Hot);
        assert_eq!(weather_category(reading(20., 3), 12), Category::Cloudy);
        assert_eq!(weather_category(reading(20., 0), 0), Category::Night);
    }
    #[test]
    fn stable_within_a_rotation() {
        let mut history = vec![];
        let mut engine = Engine::default();
        engine.sync(
            GreetingStyle::Rude,
            &mut history,
            Some((reading(12., 0), 100)),
            101,
            10,
            12,
        );
        let first = engine.current.clone().unwrap();
        engine.sync(
            GreetingStyle::Rude,
            &mut history,
            Some((reading(12., 0), 100)),
            300,
            10,
            12,
        );
        assert_eq!(engine.current, Some(first));
    }
    #[test]
    fn still_change_and_interpolation() {
        let mut history = vec![];
        let mut engine = Engine::default();
        engine.sync(
            GreetingStyle::Rude,
            &mut history,
            Some((reading(3., 0), 100)),
            100,
            10,
            12,
        );
        engine.sync(
            GreetingStyle::Rude,
            &mut history,
            Some((reading(3., 0), 90000)),
            90000,
            11,
            12,
        );
        assert_eq!(engine.current.as_ref().unwrap().category, Category::Still);
        let changed = Reading {
            temperature_3h_ago: Some(3.),
            ..reading(13., 0)
        };
        engine.sync(
            GreetingStyle::Rude,
            &mut history,
            Some((changed, 90010)),
            90010,
            11,
            12,
        );
        assert_eq!(engine.current.as_ref().unwrap().category, Category::Change);
        assert!(!engine.current.as_ref().unwrap().subtitle.contains('{'));
    }
    #[test]
    fn no_weather_falls_back_to_classic() {
        let mut engine = Engine::default();
        engine.sync(GreetingStyle::Rude, &mut vec![], None, 10, 1, 12);
        assert!(engine.current.is_none());
    }
    #[test]
    fn every_style_has_lines_for_every_case() {
        use Category::*;
        for style in [
            GreetingStyle::Nice,
            GreetingStyle::Naughty,
            GreetingStyle::Rude,
        ] {
            let table = templates_for(style);
            for category in [
                ClearNice, Chilly, Cold, Frost, Hot, Cloudy, Rain, Thunder, Snow, Wind, Fog, Night,
                Still, Change,
            ] {
                assert!(
                    table.iter().any(|t| t.category == category),
                    "{style:?} has no {category:?} line"
                );
            }
            let still = |keyword: &str| {
                table
                    .iter()
                    .any(|t| t.category == Still && t.title.to_ascii_lowercase().contains(keyword))
            };
            for keyword in ["cold", "raining", "grey", "hot"] {
                assert!(still(keyword), "{style:?} has no Still line for {keyword}");
            }
            assert!(
                table
                    .iter()
                    .any(|t| t.category == Change && !t.title.contains("colder"))
            );
            for row in table {
                assert!(!row.title.is_empty() && !row.subtitle.is_empty());
            }
        }
    }
    #[test]
    fn edited_lines_replace_a_style_and_fill_in_the_name() {
        let category = weather_category(reading(20., 0), 12);
        let mut engine = Engine::default();
        engine.name = "Mia".into();
        engine.sync(GreetingStyle::Rude, &mut vec![], Some((reading(20., 0), 1)), 10, 1, 12);
        let mut custom = std::collections::HashMap::new();
        custom.insert(
            GreetingStyle::Rude,
            vec![Template {
                category,
                title: "Hey **{name}**".into(),
                subtitle: "*Own* line".into(),
                tags: vec![],
            }],
        );
        engine.set_custom(custom);
        engine.sync(GreetingStyle::Rude, &mut vec![], Some((reading(20., 0), 1)), 10, 1, 12);
        let phrase = engine.current.unwrap();
        assert_eq!(phrase.title, "Hey **Mia**");
        assert_eq!(phrase.subtitle, "*Own* line");
    }

    #[test]
    fn each_style_uses_its_own_lines_and_random_mixes_them() {
        let line = |style, now| {
            let mut engine = Engine::default();
            engine.sync(style, &mut vec![], Some((reading(20., 0), 1)), now, 1, 12);
            engine.current.unwrap().title
        };
        let has = |style, title: &str| templates_for(style).iter().any(|t| t.title == title);
        assert!(has(GreetingStyle::Nice, &line(GreetingStyle::Nice, 10)));
        assert!(has(
            GreetingStyle::Naughty,
            &line(GreetingStyle::Naughty, 10)
        ));
        assert!(has(GreetingStyle::Rude, &line(GreetingStyle::Rude, 10)));
        let mut seen = std::collections::HashSet::new();
        for bucket in 0..30 {
            let title = line(GreetingStyle::Random, bucket * 3 * 3600 + 10);
            for style in [
                GreetingStyle::Nice,
                GreetingStyle::Rude,
                GreetingStyle::Naughty,
            ] {
                if has(style, &title) {
                    seen.insert(style.label_key());
                }
            }
        }
        assert_eq!(seen.len(), 3);
        // Switching the style picks a new line at once.
        let mut engine = Engine::default();
        let mut history = vec![];
        engine.sync(
            GreetingStyle::Rude,
            &mut history,
            Some((reading(20., 0), 1)),
            10,
            1,
            12,
        );
        engine.sync(
            GreetingStyle::Nice,
            &mut history,
            Some((reading(20., 0), 1)),
            11,
            1,
            12,
        );
        assert!(has(GreetingStyle::Nice, &engine.current.unwrap().title));
    }
    #[test]
    fn highlights() {
        assert!(is_swear("fucking"));
        assert!(!is_swear("nice"));
        assert_eq!(accent_word("Freezing cold like a fridge."), Some("cold"));
        assert_eq!(accent_word("It's fucking cold."), None);
    }
}
