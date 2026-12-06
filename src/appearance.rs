//! Settings › Appearance: one accent, either a solid colour or a two-colour gradient, applied to
//! focus highlights, the selected settings pill and the greeting headline. The palette is ported
//! from funnymataleao/luma-webos-launcher 2.2.160 (MIT, © Luma contributors).
use serde::{Deserialize, Serialize};

pub const SOLIDS: [(&str, u32); 8] = [
    ("Blue", 0x4D9DF7),
    ("Indigo", 0x7F7DE8),
    ("Purple", 0xC77FEA),
    ("Pink", 0xF2677F),
    ("Orange", 0xF5B04A),
    ("Green", 0x5CCB79),
    ("Teal", 0x7FCDEB),
    ("White", 0xF2F2F5),
];

pub const GRADIENTS: [(&str, u32, u32); 8] = [
    ("Aurora", 0xA978FF, 0x3FA2FF),
    ("Sunset", 0xF95B7D, 0xFAB942),
    ("Mint", 0x46E5AF, 0x42ADF1),
    ("Flamingo", 0xF760A8, 0xFCBB97),
    ("Citrus", 0xFFE94A, 0x3FD3FF),
    ("Ruby", 0xEC447B, 0x8E54DC),
    ("Gold", 0xFAD750, 0xF79445),
    ("Silver", 0xF7F8FA, 0x9EABBA),
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Accent {
    /// "none" keeps Luma's original white focus; "solid" or "gradient" uses `id`.
    pub kind: String,
    pub id: String,
    pub use_focus: bool,
    pub use_nav: bool,
    pub use_headline: bool,
}

impl Default for Accent {
    fn default() -> Self {
        Self {
            kind: "none".into(),
            id: String::new(),
            use_focus: true,
            use_nav: true,
            use_headline: true,
        }
    }
}

impl Accent {
    pub fn sanitize(&mut self) {
        let valid = match self.kind.as_str() {
            "gradient" => GRADIENTS.iter().any(|(id, _, _)| *id == self.id),
            "solid" => SOLIDS.iter().any(|(id, _)| *id == self.id),
            _ => false,
        };
        if !valid {
            self.kind = "none".into();
            self.id.clear();
        }
    }
    /// Start and end colour; equal for a solid.
    pub fn colors(&self) -> Option<(u32, u32)> {
        match self.kind.as_str() {
            "gradient" => GRADIENTS
                .iter()
                .find(|(id, _, _)| *id == self.id)
                .map(|(_, a, b)| (*a, *b)),
            "solid" => SOLIDS
                .iter()
                .find(|(id, _)| *id == self.id)
                .map(|(_, n)| (*n, *n)),
            _ => None,
        }
    }
    pub fn focus_colors(&self) -> Option<(u32, u32)> {
        self.colors().filter(|_| self.use_focus)
    }
    pub fn nav_colors(&self) -> Option<(u32, u32)> {
        self.colors().filter(|_| self.use_nav)
    }
    pub fn headline_colors(&self) -> Option<(u32, u32)> {
        self.colors().filter(|_| self.use_headline)
    }
    pub fn swatch(&self) -> usize {
        match self.kind.as_str() {
            "solid" => SOLIDS
                .iter()
                .position(|(id, _)| *id == self.id)
                .map_or(0, |i| 1 + i),
            "gradient" => GRADIENTS
                .iter()
                .position(|(id, _, _)| *id == self.id)
                .map_or(0, |i| 1 + SOLIDS.len() + i),
            _ => 0,
        }
    }
    pub fn choose(&mut self, index: usize) {
        if index == 0 {
            self.kind = "none".into();
            self.id.clear();
        } else if let Some((name, _)) = SOLIDS.get(index - 1) {
            self.kind = "solid".into();
            self.id = (*name).into();
        } else if let Some((name, _, _)) = GRADIENTS.get(index - 1 - SOLIDS.len()) {
            self.kind = "gradient".into();
            self.id = (*name).into();
        }
    }
}

/// Swatch colours for drawing; None is the "Off" swatch.
pub fn swatch_colors(index: usize) -> Option<(u32, u32)> {
    if index == 0 {
        None
    } else if let Some((_, n)) = SOLIDS.get(index - 1) {
        Some((*n, *n))
    } else {
        GRADIENTS
            .get(index - 1 - SOLIDS.len())
            .map(|(_, a, b)| (*a, *b))
    }
}

pub fn swatch_name(index: usize) -> &'static str {
    if index == 0 {
        ""
    } else if let Some((name, _)) = SOLIDS.get(index - 1) {
        name
    } else {
        GRADIENTS
            .get(index - 1 - SOLIDS.len())
            .map_or("", |(name, _, _)| name)
    }
}

/// Dark or light text on an accent fill, by relative luminance of its brighter end.
pub fn ink_on(a: u32, b: u32) -> u32 {
    let luminance = |n: u32| {
        let channel = |shift: u32| {
            let v = ((n >> shift) & 0xff) as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    };
    if (luminance(a) + luminance(b)) / 2. > 0.32 {
        0x1c1c1e
    } else {
        0xffffff
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choosing_and_reading_back_every_swatch() {
        let mut accent = Accent::default();
        assert_eq!(accent.colors(), None);
        for index in 0..1 + SOLIDS.len() + GRADIENTS.len() {
            accent.choose(index);
            assert_eq!(accent.swatch(), index);
            assert_eq!(accent.colors(), swatch_colors(index));
        }
    }
    #[test]
    fn unknown_values_fall_back_to_off() {
        let mut accent = Accent {
            kind: "gradient".into(),
            id: "Nope".into(),
            ..Default::default()
        };
        accent.sanitize();
        assert_eq!(accent.colors(), None);
    }
    #[test]
    fn readable_ink() {
        assert_eq!(ink_on(0xF2F2F5, 0xF2F2F5), 0x1c1c1e);
        assert_eq!(ink_on(0x7F7DE8, 0x7F7DE8), 0xffffff);
    }
}
