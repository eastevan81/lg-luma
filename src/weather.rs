//! Open-Meteo data and request scheduling. API/cache temperatures remain Celsius;
//! presentation units never change the request or invalidate a cached reading.
use crate::i18n::Language;
use crate::model::Preferences;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub const REFRESH_SECONDS: i64 = 15 * 60;
pub const MAX_CACHE_AGE: i64 = 6 * 60 * 60;
const RETRY_SECONDS: i64 = 5 * 60;
const INITIAL_RETRY_SECONDS: [i64; 5] = [10, 20, 30, 60, 120];

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Location {
    pub name: String,
    pub region: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}
impl Location {
    pub fn parse(value: &Value) -> Option<Self> {
        let latitude = value.get("latitude")?.as_f64()?;
        let longitude = value.get("longitude")?.as_f64()?;
        let name = label(value.get("name"));
        if name.is_empty()
            || !latitude.is_finite()
            || !longitude.is_finite()
            || latitude.abs() > 90.
            || longitude.abs() > 180.
        {
            return None;
        }
        Some(Self {
            name,
            region: label(value.get("region").or_else(|| value.get("admin1"))),
            country: label(value.get("country")),
            latitude,
            longitude,
        })
    }
    pub fn key(&self) -> String {
        format!(
            "{:.4},{:.4}",
            if self.latitude == 0. {
                0.
            } else {
                self.latitude
            },
            if self.longitude == 0. {
                0.
            } else {
                self.longitude
            }
        )
    }
    pub fn detail(&self) -> String {
        let mut parts = Vec::new();
        for part in [&self.region, &self.country] {
            if !part.is_empty() && part != &self.name && !parts.contains(&part.as_str()) {
                parts.push(part.as_str());
            }
        }
        parts.join(", ")
    }
}
fn label(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect()
}
pub fn deserialize_location<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Location>, D::Error> {
    Ok(Location::parse(&Value::deserialize(deserializer)?))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    #[default]
    Celsius,
    Fahrenheit,
}
impl Unit {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
        }
    }
}
pub fn deserialize_unit<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Unit, D::Error> {
    Ok(
        if Value::deserialize(deserializer)?.as_str() == Some("fahrenheit") {
            Unit::Fahrenheit
        } else {
            Unit::Celsius
        },
    )
}
pub fn deserialize_enabled<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(Value::deserialize(deserializer)? != Value::Bool(false))
}
pub fn format_temperature(celsius: f64, unit: Unit) -> String {
    let value = if unit == Unit::Fahrenheit {
        celsius * 9. / 5. + 32.
    } else {
        celsius
    };
    // Match JavaScript Math.round, including negative half-degree ties.
    format!("{}{}", (value + 0.5).floor() as i32, unit.symbol())
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Reading {
    pub temperature: f64,
    pub code: u8,
    pub is_day: bool,
    /// km/h at 10 m; older caches without it read as calm.
    #[serde(default)]
    pub wind_speed: f64,
    /// For the Rude greeting's "change" lines.
    #[serde(default)]
    pub temperature_3h_ago: Option<f64>,
}
impl Reading {
    pub fn valid(self) -> bool {
        self.temperature.is_finite()
            && (-100.0..=70.0).contains(&self.temperature)
            && self.code <= 99
    }
}
pub fn parse_reading(value: &Value) -> Result<Reading, String> {
    let current = &value["current"];
    let temperature = current["temperature_2m"].as_f64();
    let code = current["weather_code"]
        .as_f64()
        .filter(|n| n.fract() == 0. && (0.0..=99.0).contains(n));
    let day = current["is_day"].as_f64().filter(|n| *n == 0. || *n == 1.);
    if let (Some(temperature), Some(code), Some(day)) = (temperature, code, day) {
        let wind_speed = current["wind_speed_10m"]
            .as_f64()
            .filter(|n| n.is_finite() && (0.0..=500.0).contains(n))
            .unwrap_or(0.);
        // past_hours=3 puts the reading from three hours ago first.
        let temperature_3h_ago = value["hourly"]["temperature_2m"]
            .as_array()
            .filter(|hours| hours.len() >= 4)
            .and_then(|hours| hours[0].as_f64())
            .filter(|n| n.is_finite() && (-100.0..=70.0).contains(n));
        let reading = Reading {
            temperature,
            code: code as u8,
            is_day: day == 1.,
            wind_speed,
            temperature_3h_ago,
        };
        if reading.valid() {
            return Ok(reading);
        }
    }
    Err("The weather service returned an unreadable reading.".into())
}
pub fn parse_locations(value: &Value) -> Result<Vec<Location>, String> {
    if !value.is_object()
        || value["error"] == true
        || value.get("results").is_some_and(|v| !v.is_array())
    {
        return Err("The location service returned an unreadable response.".into());
    }
    let mut seen = HashSet::new();
    Ok(value
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(20)
        .filter_map(Location::parse)
        .filter(|place| seen.insert(place.key()))
        .take(6)
        .collect())
}

/// One day of the 5-day forecast (Open-Meteo daily values), today first.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Day {
    pub code: u8,
    pub max: f64,
    pub min: f64,
    /// Strongest wind of the day in km/h.
    pub wind: f64,
}

/// Up to five days from the forecast's `daily` block; days that do not read well are left out.
pub fn parse_days(value: &Value) -> Vec<Day> {
    let daily = &value["daily"];
    let column = |name: &str| daily[name].as_array().cloned().unwrap_or_default();
    let (codes, maxima, minima, winds) = (
        column("weather_code"),
        column("temperature_2m_max"),
        column("temperature_2m_min"),
        column("wind_speed_10m_max"),
    );
    let mut days = Vec::new();
    for index in 0..codes.len().min(5) {
        let code = codes[index].as_f64().filter(|n| n.fract() == 0. && (0.0..=99.0).contains(n));
        let max = maxima.get(index).and_then(Value::as_f64);
        let min = minima.get(index).and_then(Value::as_f64);
        let wind = winds.get(index).and_then(Value::as_f64).unwrap_or(0.);
        let (Some(code), Some(max), Some(min)) = (code, max, min) else {
            break;
        };
        if !(-100.0..=70.0).contains(&max) || !(-100.0..=70.0).contains(&min) {
            break;
        }
        days.push(Day {
            code: code as u8,
            max,
            min,
            wind: if wind.is_finite() { wind.clamp(0., 500.) } else { 0. },
        });
    }
    days
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Cache {
    pub key: String,
    pub updated_at: i64,
    pub reading: Reading,
    /// The 5-day forecast; empty in caches from before it.
    #[serde(default)]
    pub days: Vec<Day>,
}
impl Cache {
    pub fn age(&self, now: i64) -> Option<i64> {
        now.checked_sub(self.updated_at)
            .filter(|age| (0..=MAX_CACHE_AGE).contains(age) && self.reading.valid())
    }
}

pub struct Condition {
    pub key: &'static str,
    pub icon: &'static str,
}
pub fn condition(reading: Reading) -> Condition {
    let (key, icon) = match reading.code {
        0 if reading.is_day => ("clearSkies", "sun"),
        0 => ("clearNight", "moon"),
        1 if !reading.is_day => ("mostlyClear", "partly-cloudy-night"),
        1 => ("mostlyClear", "partly-cloudy"),
        2 if !reading.is_day => ("partlyCloudy", "partly-cloudy-night"),
        2 => ("partlyCloudy", "partly-cloudy"),
        3 => ("overcast", "cloud"),
        45 | 48 => ("fog", "fog"),
        51 | 53 | 55 | 56 | 57 => ("drizzle", "drizzle"),
        61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => ("rain", "rain"),
        71 | 73 | 75 | 77 | 85 | 86 => ("snow", "snow"),
        95 | 96 | 99 => ("thunderstorms", "storm"),
        _ => ("currentWeather", "cloud"),
    };
    Condition { key, icon }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Search {
        id: u64,
        query: String,
        language: Language,
    },
    Forecast {
        id: u64,
        location: Location,
    },
    Persist(Cache),
    ClearCache,
    ClearWidgetCache(u8),
}

#[derive(Default, Serialize)]
pub struct Weather {
    pub query: String,
    pub results: Vec<Location>,
    pub searching: bool,
    pub message: Option<String>,
    pub cache: Option<Cache>,
    pub failed: bool,
    pub loading: bool,
    #[serde(skip)]
    search_id: u64,
    #[serde(skip)]
    forecast_id: u64,
    /// The 5-day forecast widget is on.
    wants_days: bool,
    #[serde(skip)]
    active_key: Option<String>,
    #[serde(skip)]
    pending: Option<(u64, String)>,
    #[serde(skip)]
    next_fetch: i64,
    #[serde(skip)]
    initial_failures: usize,
    #[serde(skip)]
    active_home: bool,
}
impl Weather {
    pub fn generations(&self) -> (u64, u64) {
        (self.search_id, self.forecast_id)
    }
    pub fn fetching(&self) -> bool {
        self.pending.is_some()
    }
    pub fn edit(&mut self, query: String) {
        self.query = query
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        self.cancel_search();
    }
    pub fn cancel_search(&mut self) {
        self.search_id += 1;
        self.results.clear();
        self.searching = false;
        self.message = None;
    }
    pub fn search(&mut self, language: Language) -> Option<Command> {
        if self.searching {
            return None;
        }
        self.cancel_search();
        let query = self.query.trim().to_owned();
        if query.chars().count() < 2 {
            self.message = Some("enterCity".into());
            return None;
        }
        self.searching = true;
        Some(Command::Search {
            id: self.search_id,
            query,
            language,
        })
    }
    pub fn accept_search(&mut self, id: u64, result: Result<Vec<Location>, String>) -> bool {
        if id != self.search_id || !self.searching {
            return false;
        }
        self.searching = false;
        match result {
            Ok(places) => {
                self.results = places;
                if self.results.is_empty() {
                    self.message = Some("noLocations".into());
                }
            }
            Err(_) => self.message = Some("searchUnavailable".into()),
        }
        true
    }
    pub fn invalidate_forecast(&mut self) {
        self.forecast_id += 1;
        self.pending = None;
        self.active_key = None;
        self.next_fetch = 0;
        self.initial_failures = 0;
        self.loading = false;
        self.failed = false;
    }
    pub fn remove_location(&mut self) {
        self.cancel_search();
        self.invalidate_forecast();
        self.cache = None;
    }
    pub fn reading(&self, location: &Location) -> Option<Reading> {
        self.cache
            .as_ref()
            .filter(|cache| cache.key == location.key())
            .map(|cache| cache.reading)
    }
    pub fn sync(
        &mut self,
        preferences: &Preferences,
        home_visible: bool,
        now: i64,
    ) -> (Option<Command>, bool) {
        // The 5-day forecast uses the main location: fetch for it too when the widget is off.
        let mut config = preferences.weather_settings(crate::model::HomeWidget::Weather);
        config.enabled |= preferences.show_forecast;
        self.wants_days = preferences.show_forecast;
        self.sync_widget(&config, home_visible, now)
    }

    pub fn sync_widget(
        &mut self,
        config: &crate::model::WeatherWidgetSettings,
        home_visible: bool,
        now: i64,
    ) -> (Option<Command>, bool) {
        let before = (
            self.loading,
            self.failed,
            self.cache.as_ref().map(|c| (c.updated_at, c.reading)),
        );
        if self
            .cache
            .as_ref()
            .is_some_and(|cache| cache.age(now).is_none())
        {
            self.cache = None;
        }
        let key = config.location.as_ref().map(Location::key);
        if self.active_key != key {
            self.invalidate_forecast();
            self.active_key = key.clone();
        }
        let active = config.enabled && home_visible && key.is_some();
        if active && !self.active_home {
            self.next_fetch = 0;
        }
        self.active_home = active;
        let mut command = None;
        if !config.enabled || !home_visible || key.is_none() {
            if self.pending.take().is_some() {
                self.forecast_id += 1;
            }
            self.loading = false;
        } else if let Some(cache) = self.cache.as_ref().filter(|c| {
            Some(&c.key) == key.as_ref()
                && c.age(now).is_some_and(|age| age < REFRESH_SECONDS)
                // A cache from before the forecast has no days: fetch once more for them.
                && (!self.wants_days || !c.days.is_empty() || now < self.next_fetch)
        }) {
            self.loading = false;
            self.failed = false;
            self.next_fetch = cache.updated_at + REFRESH_SECONDS;
        } else if self.pending.is_none() && now >= self.next_fetch {
            self.forecast_id += 1;
            self.pending = key.clone().map(|key| (self.forecast_id, key));
            self.loading = self
                .cache
                .as_ref()
                .is_none_or(|cache| Some(&cache.key) != key.as_ref());
            command = config.location.clone().map(|location| Command::Forecast {
                id: self.forecast_id,
                location,
            });
        }
        if active && self.pending.is_some() {
            self.loading = self
                .cache
                .as_ref()
                .is_none_or(|cache| Some(&cache.key) != key.as_ref());
        }
        let changed = before
            != (
                self.loading,
                self.failed,
                self.cache.as_ref().map(|c| (c.updated_at, c.reading)),
            );
        (command, changed)
    }
    pub fn accept_forecast(
        &mut self,
        id: u64,
        key: &str,
        result: Result<(Reading, Vec<Day>), String>,
        now: i64,
    ) -> (bool, Option<Command>) {
        if self
            .pending
            .as_ref()
            .is_none_or(|(pending, location)| *pending != id || location != key)
        {
            return (false, None);
        }
        self.pending = None;
        self.loading = false;
        match result {
            Ok((reading, days)) if reading.valid() => {
                let cache = Cache {
                    key: key.into(),
                    updated_at: now,
                    reading,
                    days,
                };
                self.cache = Some(cache.clone());
                self.failed = false;
                self.initial_failures = 0;
                self.next_fetch = now + REFRESH_SECONDS;
                (true, Some(Command::Persist(cache)))
            }
            _ => {
                self.failed = true;
                if self
                    .cache
                    .as_ref()
                    .is_some_and(|cache| cache.age(now).is_none())
                {
                    self.cache = None;
                }
                let usable_cache = self.cache.as_ref().is_some_and(|cache| cache.key == key);
                let delay = if usable_cache {
                    RETRY_SECONDS
                } else {
                    let delay = INITIAL_RETRY_SECONDS
                        .get(self.initial_failures)
                        .copied()
                        .unwrap_or(RETRY_SECONDS);
                    self.initial_failures =
                        (self.initial_failures + 1).min(INITIAL_RETRY_SECONDS.len());
                    delay
                };
                self.next_fetch = now.saturating_add(delay);
                (true, None)
            }
        }
    }
}

#[cfg(test)]
#[path = "weather-tests.rs"]
mod tests;
