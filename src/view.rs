//! Remote-first Liquid Glass surfaces in a logical 1920×1080 layout.
use crate::{
    i18n::Language,
    model::{
        App, HOME_GRID_CELLS, HOME_GRID_COLUMNS, HOME_GRID_ROWS, HomeWidget, Input, InputMode,
        WeatherIconStyle, WidgetPosition,
    },
    renderer::{Color, Draw, TextStyle, WHITE},
    state::{
        APPS_COLUMNS, APPS_SECTION, Control, DOCK_DIVIDER, DRAWER_NAME_HEIGHT, DRAWER_NAME_TOP,
        HOME_DOCK_PADDING, HOME_DOCK_SLOTS, HOME_TILE_PITCH, HOME_TILE_WIDTH, INPUTS_SECTION, KEYS,
        Group, Overlay, Page, Rect, SYSTEM_SECTION, State, Subpage, Target, TextField,
        TvInput, WIDGETS_SECTION,
    },
    weather::{self, Unit},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use time::OffsetDateTime;

const MAIN_TOP: f32 = 108.8;
const FACE_HEIGHT: f32 = 154.4;
const GRID_PITCH: f32 = 296.4;
const RECENTS_BACKDROP_OPACITY: f32 = 0.86;
const COMPANION_BACKGROUND: u32 = 0x1b2023;

fn input_icon_width(name: &str, size: f32) -> f32 {
    size * match name {
        "input-sony" => 5. / 3.,
        "input-apple-tv" | "input-dvd" | "input-blu-ray" => 4. / 3.,
        "input-playstation" => 7. / 6.,
        _ => 1.,
    }
}

#[path = "recents-view.rs"]
mod recents_view;

pub struct Assets {
    pub root: PathBuf,
    pub version: String,
    pub metrics: BTreeMap<String, crate::font_metrics::Advances>,
    pub artwork: crate::app_artwork::Service,
    /// The style's theme fonts, set for each scene: text is measured in them.
    pub font_theme: std::cell::Cell<Option<crate::model::FontTheme>>,
    /// The chosen text size as a factor (0 counts as 1).
    pub text_scale: std::cell::Cell<f32>,
}
/// The chosen colour style of the built-in background (a bundled one).
fn gradient_style(state: &State) -> &str {
    let style = state.preferences.gradient_style.as_str();
    if crate::model::GRADIENT_STYLES
        .iter()
        .any(|(id, _)| *id == style)
    {
        style
    } else {
        crate::model::DEFAULT_BACKGROUND
    }
}

/// The width of a character the measured fonts lack, in em: emoji are wide, their joiners
/// draw nothing.
fn default_advance(c: char) -> f32 {
    if crate::renderer::is_emoji_joiner(c) {
        -0.
    } else if c == ' ' {
        0.28
    } else if crate::renderer::is_emoji(c) {
        1.2
    } else {
        0.53
    }
}

impl Assets {
    pub fn load(root: PathBuf, webos: bool) -> Result<Self, String> {
        let load = |file: &str| {
            std::fs::read(root.join(file))
                .map_err(|e| format!("Native assets are missing: {e}. Run pnpm assets."))
        };
        // Generated artwork may outlive a binary rebuild; version the running app, not the assets.
        let version = env!("CARGO_PKG_VERSION").to_owned();
        let metrics =
            serde_json::from_slice(&load("font-metrics.json")?).map_err(|e| e.to_string())?;
        Ok(Self {
            root,
            version,
            metrics,
            artwork: crate::app_artwork::Service::new(webos),
            font_theme: std::cell::Cell::new(None),
            text_scale: std::cell::Cell::new(1.),
        })
    }
    fn path(&self, path: impl AsRef<Path>) -> String {
        self.root.join(path).to_string_lossy().into_owned()
    }

    /// The background picture: with the gradient unless it is off.
    pub(crate) fn background(&self, state: &State, id: &str) -> String {
        self.background_variant(state, id, state.preferences.wallpaper_gradient)
    }

    /// A background without the gradient, as the slideshow shows it.
    pub(crate) fn slide(&self, state: &State, id: &str) -> String {
        self.background_variant(state, id, false)
    }

    fn background_variant(&self, state: &State, id: &str, shaded: bool) -> String {
        if let Some(item) = state
            .wallpapers
            .iter()
            .chain(state.nas_wallpapers.iter())
            .find(|item| item.id == id)
        {
            return if !shaded {
                item.unshaded_image()
            } else if state.preferences.subtle_photo_gradient {
                item.subtle_image()
            } else {
                item.image()
            };
        }
        // The built-in background, and what shows when a picture is missing: the chosen style.
        let style = gradient_style(state);
        let suffix = if shaded { "" } else { "-plain" };
        self.path(format!("wallpapers/{style}{suffix}.jpg"))
    }

    /// The gallery thumbnail of a built-in background, in the chosen colour style.
    pub(crate) fn builtin_thumbnail(&self, state: &State) -> String {
        self.style_thumbnail(gradient_style(state))
    }

    /// A gradient style's small picture, for the default colour's dots.
    fn style_thumbnail(&self, style: &str) -> String {
        self.path(format!("thumbnails/{style}.jpg"))
    }

    fn width(&self, value: &str, style: TextStyle) -> f32 {
        let (key, scale) = self.measure_face(style);
        let advances = self.metrics.get(&key);
        let fallback = self.metrics.get(if style.weight >= 500 {
            "fallback-500"
        } else {
            "fallback-400"
        });
        value
            .chars()
            .map(|c| {
                (advances
                    .and_then(|a| a.get(&c))
                    .or_else(|| fallback.and_then(|a| a.get(&c)))
                    .copied()
                    .unwrap_or_else(|| default_advance(c))
                    + style.tracking)
                    * style.size
                    * scale
            })
            .sum()
    }

    /// The metrics a style is measured with, and how much the theme font scales it.
    fn measure_face(&self, style: TextStyle) -> (String, f32) {
        let scale = match self.text_scale.get() {
            k if k > 0. => k,
            _ => 1.,
        };
        match self.font_theme.get() {
            Some(theme) => {
                let (id, size) = theme.face(style.size);
                (format!("theme-{}", id - 5000), scale * size / style.size.max(0.001))
            }
            None => (
                format!("{}{}", if style.size >= 32. { "display-" } else { "" }, style.weight),
                scale,
            ),
        }
    }

    fn fit_text(&self, value: &str, mut style: TextStyle, width: f32) -> TextStyle {
        // Leave a pixel for floating-point differences from the renderer's
        // font advances. Re-measure if shrinking crosses the display-font
        // threshold at 32px, where a different optical font is selected.
        let available = width - 1.;
        for _ in 0..2 {
            let measured = self.width(value, style);
            if measured <= available {
                break;
            }
            style.size *= available / measured;
        }
        style
    }

    /// One line in `width`: shrink down to `min` px, then cut with an ellipsis.
    fn fit_line(&self, value: &str, style: TextStyle, width: f32, min: f32) -> (String, TextStyle) {
        let mut style = self.fit_text(value, style, width);
        if style.size >= min {
            return (value.into(), style);
        }
        style.size = min;
        let mut chars: Vec<char> = value.chars().collect();
        let mut line = value.to_owned();
        while !chars.is_empty() && self.width(&line, style) > width - 1. {
            chars.pop();
            line = format!("{}…", chars.iter().collect::<String>().trim_end());
        }
        (line, style)
    }

    fn lines(&self, value: &str, style: TextStyle, width: f32) -> usize {
        let (key, scale) = self.measure_face(style);
        let advances = self.metrics.get(&key);
        let fallback = self.metrics.get(if style.weight >= 500 {
            "fallback-500"
        } else {
            "fallback-400"
        });
        let advance = |c: char| {
            (advances
                .and_then(|a| a.get(&c))
                .or_else(|| fallback.and_then(|a| a.get(&c)))
                .copied()
                .unwrap_or_else(|| default_advance(c))
                + style.tracking)
                * style.size
                * scale
        };
        let mut lines = 1;
        let mut used = 0.;
        for word in value.split_inclusive(char::is_whitespace) {
            let w: f32 = word.chars().map(advance).sum();
            if used > 0. && used + w > width {
                lines += 1;
                used = 0.;
            }
            for c in word.chars() {
                if c == '\n' {
                    lines += 1;
                    used = 0.;
                    continue;
                }
                let w = advance(c);
                if used > 0. && used + w > width {
                    lines += 1;
                    used = 0.;
                }
                used += w;
            }
        }
        lines
    }
}

pub struct Scene {
    pub draw: Vec<Draw>,
    pub controls: Vec<Control>,
    pub modal: Option<Rect>,
    /// Appearance accent for focused pills and rows, and for focus rings.
    nav: Option<(u32, u32)>,
    focus_accent: Option<(u32, u32)>,
    style: crate::model::UiStyle,
    /// Whether a theme draws the main apps with its own icons.
    themed_icons: bool,
}
impl Scene {
    /// A panel: Luma's glass, or the flat surface of the chosen style.
    fn glass(&mut self, rect: Rect, radius: f32) {
        use crate::model::UiStyle;
        match self.style {
            UiStyle::Glass => self.draw.push(Draw::Glass(rect, radius, c(0x202020, 0.96))),
            UiStyle::Tonal => {
                let base = self.nav.map_or(0x8ab4f8, |(a, _)| a);
                let fill = mix(c(0x1d1f24, 0.94), c(base, 0.94), 0.22);
                self.shape(rect, tonal_radius(rect, radius), fill);
            }
            UiStyle::Tiles => self.shape(rect, radius.min(4.), c(0x1b1c1e, 0.92)),
            UiStyle::Minimal => {
                self.shape(rect, radius, c(0x000000, 0.18));
                self.border(rect, radius, 1.5, c(0xffffff, 0.34));
            }
            UiStyle::Contrast => {
                self.shape(rect, radius, c(0x000000, 0.94));
                self.border(rect, radius, 2., c(0xffffff, 0.9));
            }
            UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest | UiStyle::Neon | UiStyle::C64 => {
                self.theme_panels(&[rect], &[], false)
            }
        }
    }

    /// Whether the style is one of the themes with its own fonts, frames and art.
    fn is_theme(&self) -> bool {
        self.style.theme_fonts().is_some()
    }

    /// A corner radius, or square corners in a theme.
    fn corner(&self, radius: f32) -> f32 {
        if self.is_theme() { 0. } else { radius }
    }

    /// Theme panels: `pieces` that meet at `joints` (first, second, vertical) share one
    /// outline, as joined glass does. Nothing is drawn outside a pixel frame's steps.
    /// A theme's panel look: fill, frame colour, frame width and whether corners step.
    fn theme_look(&self, focused: bool) -> (Color, Color, f32, bool) {
        use crate::model::UiStyle;
        if let Some(p) = self.style.pixel_palette() {
            // Frames in the focus colour's family; the focused row filled and framed lighter.
            return (
                c(if focused { p.focus } else { p.panel }, if focused { 1. } else { 0.94 }),
                c(if focused { p.focus_frame } else { p.frame }, 1.),
                6.,
                true,
            );
        }
        match self.style {
            UiStyle::Neon => (c(0x07040f, 0.82), c(0x00d8e6, 1.), 2., false),
            _ => (c(0x40318d, 0.97), c(0x8a7fe6, 1.), 4., false),
        }
    }

    /// Only the frame of a theme panel, round a picture say.
    fn theme_frame(&mut self, rect: Rect) {
        let (_, frame, width, step) = self.theme_look(false);
        for strip in theme_outline(&[rect], &[], width, step).strips {
            self.shape(snap(&strip), 0., frame);
        }
    }

    fn theme_panels(&mut self, pieces: &[Rect], joints: &[(usize, usize, bool)], focused: bool) {
        use crate::model::UiStyle;
        let (fill, frame, width, step) = self.theme_look(focused);
        let outline = theme_outline(pieces, joints, width, step);
        if let Some(p) = self.style.pixel_palette() {
            for rect in &outline.fill {
                self.shape(Rect::new(rect.x + 8., rect.y + 8., rect.w, rect.h), 0., c(p.shadow, 0.85));
            }
        }
        for rect in &outline.fill {
            self.shape(*rect, 0., fill);
        }
        // Lines on whole pixels, opaque: a line between two pixels is smoothed into a thinner,
        // fainter one, so a frame looked heavier on one side than on the other.
        for rect in &outline.strips {
            self.shape(snap(rect), 0., frame);
        }
        if self.style == UiStyle::Neon {
            // A yellow tab on the top edge, as on a HUD panel.
            for piece in &outline.tabs {
                let tab = Rect::new(piece.x + 14., piece.y - 2., (piece.w * 0.18).min(64.), 4.);
                self.shape(tab, 0., c(0xfcee0a, 1.));
            }
        }
    }

    /// A pixel frame of `width` inside `rect`, with stepped corners.
    fn pixel_frame(&mut self, rect: Rect, width: f32, color: Color) {
        for strip in theme_outline(&[rect], &[], width, true).strips {
            self.shape(strip, 0., color);
        }
    }
    fn modal_surface(&mut self, rect: Rect, radius: f32) {
        if self.is_theme() {
            self.glass(rect, radius);
            return;
        }
        self.draw.push(Draw::RoundedGradient(
            rect,
            radius,
            c(0x34383b, 1.),
            c(0x24282d, 1.),
        ));
    }
    fn new() -> Self {
        Self {
            draw: Vec::new(),
            controls: Vec::new(),
            modal: None,
            nav: None,
            focus_accent: None,
            style: crate::model::UiStyle::Glass,
            themed_icons: false,
        }
    }
    fn with_accent(state: &State) -> Self {
        let mut scene = Self::new();
        scene.nav = state.preferences.accent.nav_colors();
        scene.focus_accent = state.preferences.accent.focus_colors();
        scene.style = state.preferences.ui_style;
        scene.themed_icons = state.preferences.themed_icons;
        scene
    }

    /// The theme's own drawn icon of `app`, when the theme has one and it is switched on.
    fn themed_icon(&self, assets: &Assets, app: &App) -> Option<String> {
        use crate::model::UiStyle;
        let prefix = match self.style {
            UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest => "pixel",
            UiStyle::Neon => "neon",
            UiStyle::C64 => "c64",
            _ => return None,
        };
        if !self.themed_icons {
            return None;
        }
        themed_icon_name(app).map(|name| assets.path(format!("theme-icons/{prefix}-{name}.png")))
    }
    /// The surface of a focused pill or row: Luma's bright glass, or the accent.
    fn focused_surface(&mut self, rect: Rect, radius: f32) {
        use crate::model::UiStyle;
        match self.style {
            UiStyle::Glass => {}
            UiStyle::Tonal => {
                // Filled with the accent and grown a little.
                let (a, b) = self.nav.unwrap_or((0xa8c7fa, 0xa8c7fa));
                let grown = rect.inset(-4.);
                self.draw.push(Draw::DiagonalShape(
                    grown,
                    tonal_radius(grown, radius + 4.),
                    0.,
                    c(a, 1.),
                    c(b, 1.),
                ));
                return;
            }
            UiStyle::Tiles => {
                self.shape(rect, radius.min(4.), c(0x2a2b2e, 0.96));
                self.border(rect.inset(-2.), radius.min(4.) + 2., 5., c(0xffffff, 1.));
                return;
            }
            UiStyle::Minimal => {
                self.shape(rect, radius, c(0xffffff, 0.1));
                self.border(rect, radius, 2.5, c(0xffffff, 0.95));
                return;
            }
            UiStyle::Contrast => {
                self.shape(rect, radius, c(0xffd600, 1.));
                return;
            }
            UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest => {
                self.theme_panels(&[rect], &[], true);
                return;
            }
            UiStyle::Neon => {
                self.draw.push(Draw::Shadow(rect, 2., 26., c(0xfcee0a, 0.45)));
                self.shape(rect, 2., c(0xfcee0a, 1.));
                return;
            }
            UiStyle::C64 => {
                // Reverse video: light blue box, dark blue letters.
                self.shape(rect, 0., c(0xa59cf0, 1.));
                return;
            }
        }
        if let Some((a, b)) = self.nav {
            self.draw
                .push(Draw::DiagonalShape(rect, radius, 0., c(a, 1.), c(b, 1.)));
        } else {
            self.draw.push(Draw::Glass(rect, radius, c(0xe5ebf0, 1.)));
            self.border(rect, radius, 1.5, c(0xffffff, 0.7));
        }
    }
    /// Text on a focused surface; `default` is Luma's dark grey for that element.
    fn focused_ink(&self, default: u32) -> Color {
        use crate::model::UiStyle;
        match self.style {
            UiStyle::Tiles | UiStyle::Minimal => return c(0xffffff, 1.),
            UiStyle::Contrast => return c(0x000000, 1.),
            UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest => {
                return c(self.style.pixel_palette().map_or(0x1b1038, |p| p.focus_ink), 1.)
            }
            UiStyle::Neon => return c(0x07040f, 1.),
            UiStyle::C64 => return c(0x40318d, 1.),
            UiStyle::Tonal if self.nav.is_none() => return c(0x0b1d3a, 1.),
            _ => {}
        }
        match self.nav {
            Some((a, b)) => {
                let ink = crate::appearance::ink_on(a, b);
                let alpha = if default == 0x2c2c2c { 1. } else { 0.78 };
                c(ink, alpha)
            }
            None => c(default, 1.),
        }
    }
    fn shape(&mut self, rect: Rect, radius: f32, fill: Color) {
        self.draw.push(Draw::Shape(rect, radius, 0., fill));
    }
    fn border(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.draw.push(Draw::Shape(rect, radius, width, color));
    }
    fn text(
        &mut self,
        text: impl Into<String>,
        rect: Rect,
        style: TextStyle,
        color: Color,
        center: bool,
    ) {
        self.draw
            .push(Draw::Text(text.into(), rect, style, color, center));
    }
    fn image(&mut self, path: String, rect: Rect, radius: f32, contain: bool) {
        self.draw.push(Draw::Image(path, rect, radius, contain));
    }
    fn icon(&mut self, assets: &Assets, name: &str, rect: Rect, color: Color) {
        // Wide device wordmarks need more room than square hardware symbols.
        // Contain preserves their proportions; trimmed meshes remove source padding.
        let width = input_icon_width(name, rect.w);
        let rect = Rect::new(rect.x + (rect.w - width) / 2., rect.y, width, rect.h);
        self.draw.push(Draw::TintedImage(
            assets.path(format!("ui-icons/{name}.lvec")),
            rect,
            0.,
            true,
            color,
        ));
    }
    fn control(&mut self, target: Target, rect: Rect, scrollable: bool) {
        self.controls.push(Control {
            target,
            rect,
            scrollable,
        });
    }
    fn ring(&mut self, rect: Rect, radius: f32) {
        use crate::model::UiStyle;
        match self.style {
            UiStyle::Glass => {}
            UiStyle::Tonal => {
                let (a, b) = self.nav.unwrap_or((0xa8c7fa, 0xa8c7fa));
                self.draw.push(Draw::DiagonalShape(
                    rect.inset(-6.),
                    radius + 6.,
                    5.,
                    c(a, 1.),
                    c(b, 1.),
                ));
                return;
            }
            UiStyle::Tiles => {
                self.border(rect.inset(-5.), radius.min(4.) + 5., 6., c(0xffffff, 1.));
                return;
            }
            UiStyle::Minimal => {
                self.border(rect.inset(-4.), radius + 4., 2.5, c(0xffffff, 0.95));
                return;
            }
            UiStyle::Contrast => {
                self.border(rect.inset(-5.), radius + 5., 5., c(0xffd600, 1.));
                return;
            }
            UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest => {
                let ring = self.style.pixel_palette().map_or(0xffffff, |p| p.focus_frame);
                self.pixel_frame(rect.inset(-10.), 6., c(ring, 1.));
                return;
            }
            UiStyle::Neon => {
                // A bright line and a faint second one outside it: a glow that never tints
                // what it frames.
                self.border(rect.inset(-4.), 2., 3., c(0xfcee0a, 1.));
                self.border(rect.inset(-9.), 4., 2., c(0xfcee0a, 0.35));
                return;
            }
            UiStyle::C64 => {
                self.border(rect.inset(-6.), 0., 6., c(0xa59cf0, 1.));
                return;
            }
        }
        if let Some((a, b)) = self.focus_accent {
            self.draw.push(Draw::DiagonalShape(
                rect.inset(-7.4),
                radius + 7.4,
                4.2,
                c(a, 0.28),
                c(b, 0.28),
            ));
            self.draw.push(Draw::DiagonalShape(
                rect.inset(-3.6),
                radius + 3.6,
                3.6,
                c(a, 1.),
                c(b, 1.),
            ));
            return;
        }
        self.border(rect.inset(-6.9), radius + 6.9, 3.7, c(0xffffff, 0.10));
        self.border(rect.inset(-3.2), radius + 3.2, 3.2, c(0xf0f0f0, 1.));
    }
    fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, y: f32, alpha: f32) {
        self.draw.push(Draw::Shadow(
            Rect::new(rect.x, rect.y + y, rect.w, rect.h),
            radius,
            blur,
            c(0, alpha),
        ));
    }
    fn pill(&mut self, rect: Rect, focused: bool, selected: bool) {
        self.shadow(rect, rect.h / 2., 18., 4., 0.06);
        if focused {
            self.focused_surface(rect, rect.h / 2.);
        } else {
            self.glass(rect, rect.h / 2.);
            if selected {
                use crate::model::UiStyle;
                match self.style {
                    UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest => {
                        let tint = self.style.pixel_palette().map_or(0xffd23f, |p| p.focus);
                        self.shape(rect.inset(6.), 0., c(tint, 0.22))
                    }
                    UiStyle::Neon => self.shape(rect, 2., c(0x00f0ff, 0.16)),
                    UiStyle::C64 => self.shape(rect.inset(4.), 0., c(0x8a7fe6, 0.45)),
                    _ => self.shape(rect, rect.h / 2., c(0xffffff, 0.08)),
                }
            }
        }
    }
    fn fade(&mut self, from: usize, alpha: f32, brightness: f32) {
        for draw in &mut self.draw[from..] {
            let apply = |color: &mut Color| {
                for channel in &mut color[..3] {
                    *channel *= brightness;
                }
                color[3] *= alpha;
            };
            match draw {
                Draw::Glass(_, _, color)
                | Draw::Shape(_, _, _, color)
                | Draw::Shadow(_, _, _, color)
                | Draw::GlassPart(_, _, _, color)
                | Draw::ShapePart(_, _, _, _, color)
                | Draw::Text(_, _, _, color, _)
                | Draw::TintedImage(_, _, _, _, color)
                | Draw::AppImage(_, _, _, color) => apply(color),
                Draw::RoundedGradient(_, _, a, b) | Draw::DiagonalShape(_, _, _, a, b) => {
                    apply(a);
                    apply(b);
                }
                Draw::Image(path, rect, radius, contain) => {
                    *draw = Draw::TintedImage(
                        std::mem::take(path),
                        *rect,
                        *radius,
                        *contain,
                        [brightness, brightness, brightness, alpha],
                    );
                }
                Draw::Clip(_) | Draw::EdgeFade(_) | Draw::Rotate(_) | Draw::Smooth(_) => {}
            }
        }
    }
}

/// The strings a companion dialog shows around its QR code, as message keys.
struct Companion {
    title: &'static str,
    keep_open: &'static str,
    private: &'static str,
    error: &'static str,
    starting: &'static str,
}

fn wallpaper_upload(out: &mut Scene, state: &State, assets: &Assets) {
    companion(
        out,
        state,
        assets,
        state.wallpaper_upload.as_ref(),
        Companion {
            title: "uploadWallpaper",
            keep_open: "wallpaperUploadKeepOpen",
            private: "wallpaperUploadPrivate",
            error: "wallpaperUploadError",
            starting: "wallpaperUploadStarting",
        },
    );
}

fn phone_setup(out: &mut Scene, state: &State, assets: &Assets) {
    companion(
        out,
        state,
        assets,
        state.phone_setup.as_ref(),
        Companion {
            title: "phoneSetupTitle",
            keep_open: "tileEditorKeepOpen",
            private: "phoneSetupPrivate",
            error: "tileEditorError",
            starting: "tileEditorStarting",
        },
    );
}

fn tile_editor(out: &mut Scene, state: &State, assets: &Assets) {
    companion(
        out,
        state,
        assets,
        state.tile_editor.as_ref(),
        Companion {
            title: "editTilesElsewhere",
            keep_open: "tileEditorKeepOpen",
            private: "tileEditorPrivate",
            error: "tileEditorError",
            starting: "tileEditorStarting",
        },
    );
}

/// A QR code and address for a page on the owner's phone or computer, with a Close button.
fn companion(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    session: Option<&Result<crate::companion::Session, String>>,
    strings: Companion,
) {
    let language = state.preferences.language;
    let panel = Rect::new(520., 144., 880., 816.);
    out.modal = Some(panel);
    out.shadow(panel, 24., 40., 12., 0.3);
    out.shape(panel, 24., c(COMPANION_BACKGROUND, 1.));
    out.text(
        language.t(strings.title),
        Rect::new(584., 198., 752., 48.),
        text(32., 550, -0.02),
        WHITE,
        true,
    );
    out.text(
        language.t("wallpaperUploadHint"),
        Rect::new(604., 264., 712., 32.),
        text(19., 400, 0.).leading(1.5),
        c(0xffffff, 0.65),
        true,
    );
    match session {
        Some(Ok(session)) => {
            let scale = (336. / (session.qr_size + 8) as f32).floor();
            let size = (session.qr_size + 8) as f32 * scale;
            let x = (1920. - size) / 2.;
            let y = 310.;
            // Invert the normal QR polarity to blend into the dark modal, while
            // retaining a high-contrast foreground and the full quiet zone.
            let background = c(COMPANION_BACKGROUND, 1.);
            let modules = c(0xf5f4ef, 1.);
            out.shape(Rect::new(x, y, size, size), 0., background);
            for row in 0..session.qr_size {
                // Merge contiguous modules so QR rendering stays a few hundred quads.
                let mut column = 0;
                while column < session.qr_size {
                    let mark_start = (session.qr_size - 11) / 2;
                    let in_mark = (mark_start..mark_start + 11).contains(&row)
                        && (mark_start..mark_start + 11).contains(&column);
                    if in_mark {
                        column += 1;
                        continue;
                    }
                    if !session.qr[(row * session.qr_size + column) as usize] {
                        column += 1;
                        continue;
                    }
                    let start = column;
                    while column < session.qr_size {
                        let in_mark = (mark_start..mark_start + 11).contains(&row)
                            && (mark_start..mark_start + 11).contains(&column);
                        if in_mark || !session.qr[(row * session.qr_size + column) as usize] {
                            break;
                        }
                        column += 1;
                    }
                    out.shape(
                        Rect::new(
                            x + (start + 4) as f32 * scale,
                            y + (row + 4) as f32 * scale,
                            (column - start) as f32 * scale,
                            scale,
                        ),
                        0.,
                        modules,
                    );
                }
            }
            let mark_start = (session.qr_size - 11) / 2;
            let mark_plate = Rect::new(
                x + (mark_start + 4) as f32 * scale,
                y + (mark_start + 4) as f32 * scale,
                11. * scale,
                11. * scale,
            );
            out.shape(mark_plate, 1.1 * scale, background);
            let mark = Rect::new(
                mark_plate.x + 1.25 * scale,
                mark_plate.y + 1.25 * scale,
                8.5 * scale,
                8.5 * scale,
            );
            out.icon(assets, "luma-mark", mark, WHITE);
            out.text(
                language.t("wallpaperUploadBrowser"),
                Rect::new(604., 670., 712., 32.),
                text(19., 400, 0.).leading(1.5),
                c(0xffffff, 0.65),
                true,
            );
            let display_url = session.url.trim_end_matches('/');
            out.text(
                display_url,
                Rect::new(568., 716., 784., 36.),
                assets.fit_text(display_url, text(26., 600, 0.), 784.),
                WHITE,
                true,
            );
            out.text(
                language.t(strings.keep_open),
                Rect::new(604., 766., 712., 52.),
                text(16., 400, 0.).leading(1.4),
                c(0xffffff, 0.75),
                true,
            );
            out.text(
                language.t(strings.private),
                Rect::new(604., 820., 712., 22.),
                text(15., 400, 0.),
                c(0xffffff, 0.5),
                true,
            );
        }
        result => {
            let key = if result.is_some() {
                strings.error
            } else {
                strings.starting
            };
            out.text(
                language.t(key),
                Rect::new(604., 470., 712., 90.),
                text(22., 450, 0.).leading(1.5),
                c(0xffffff, 0.75),
                true,
            );
        }
    }
    let close = Rect::new(812., 862., 296., 56.);
    out.pill(close, state.focus == Target::CloseDialog, false);
    out.text(
        language.t("close"),
        Rect::new(close.x, close.y + 15., close.w, 28.),
        text(20., 550, 0.),
        c(0x171c20, 1.),
        true,
    );
    out.control(Target::CloseDialog, close, false);
}

fn c(rgb: u32, alpha: f32) -> Color {
    [
        ((rgb >> 16) & 255) as f32 / 255.,
        ((rgb >> 8) & 255) as f32 / 255.,
        (rgb & 255) as f32 / 255.,
        alpha,
    ]
}
fn text(size: f32, weight: u16, tracking: f32) -> TextStyle {
    TextStyle::new(size).weight(weight).tracking(tracking)
}

/// Fully shown Recents is drawn instead of the page, which is then not part of the scene.
pub fn recents_replaces_page(state: &State) -> bool {
    state.recents_open() && state.recents.visibility == 1.
}

/// The chosen text size as a factor for the renderer and for measuring.
pub fn text_scale(preferences: &crate::model::Preferences) -> f32 {
    f32::from(preferences.text_size.clamp(80, 150)) / 100.
}

/// What the focused settings row does, where its title alone may not say it.
fn tip_key(state: &State) -> Option<&'static str> {
    use crate::state::{
        ACCENT_FOCUS_ROW, ACCENT_HEADLINE_ROW, ACCENT_NAV_ROW, SLIDE_CLOCK_ROW, SLIDE_INTERVAL_ROW,
        SLIDE_NAME_ROW, SLIDE_SPEED_ROW, SLIDE_TRANSITION_ROW, STYLE_ROW, TV_INPUT_ROW,
        WIDGET_SHADOW_ROW,
    };
    let group = match &state.subpage {
        Some(Subpage::Group(group)) => Some(*group),
        _ => None,
    };
    Some(match (&state.focus, group) {
        (Target::Group(Group::Accent), _) => "accentColourTip",
        (Target::Group(Group::WidgetLook), _) => "widgetLookTip",
        (Target::Group(Group::Slideshow), _) => "slideshowGroupTip",
        (Target::Setting(ACCENT_FOCUS_ROW), _) => "accentFocusTip",
        (Target::Setting(ACCENT_NAV_ROW), _) => "accentButtonsTip",
        (Target::Setting(ACCENT_HEADLINE_ROW), _) => "accentHeadlineTip",
        (Target::Setting(WIDGET_SHADOW_ROW), _) => "widgetShadowTip",
        (Target::Setting(STYLE_ROW), None) => "styleTip",
        (Target::Setting(crate::state::TEXT_SIZE_ROW), None) => "textSizeHint",
        (Target::Setting(crate::state::RESOLUTION_ROW), None) => "resolutionHint",
        (Target::Setting(7), Some(Group::Display)) => "textRenderingTip",
        (Target::Setting(9), Some(Group::Maintenance)) => "resetIconCacheTip",
        (Target::Setting(SLIDE_INTERVAL_ROW), _) => "slideIntervalTip",
        (Target::Setting(SLIDE_SPEED_ROW), _) => "slideSpeedTip",
        (Target::Setting(SLIDE_TRANSITION_ROW), _) => "slideTransitionTip",
        (Target::Setting(SLIDE_CLOCK_ROW), _) => "slideClockTip",
        (Target::Setting(SLIDE_NAME_ROW), _) => "slideNameTip",
        (Target::Setting(TV_INPUT_ROW), _) => "tvInputTip",
        (Target::WallpaperFit, _) => "pictureFitTip",
        (Target::NextWallpaper, _) => "nextPictureTip",
        (Target::BackgroundColour, _) => "gradientStyleTip",
        _ => return None,
    })
}

/// The C64 theme as a screen: a border round it, and a few lines of the computer's own
/// talk with a blinking cursor where the page leaves room.
fn c64_screen(out: &mut Scene, state: &State, assets: &Assets) {
    if state.preferences.ui_style != crate::model::UiStyle::C64
        || state.slideshow.is_some()
        || recents_replaces_page(state)
    {
        return;
    }
    let ink = c(0xa59cf0, 1.);
    let style = text(30., 500, 0.);
    let line = 34.;
    // Lines in the free space at `(x, y)`, unless the page draws something there already.
    let print = |out: &mut Scene, x: f32, y: f32, lines: &[String], cursor: bool| -> bool {
        let area = Rect::new(x, y, 760., line * (lines.len() as f32 + 1.));
        let overlaps = |rect: &Rect| {
            rect.w < 1900.
                && rect.x < area.x + area.w
                && area.x < rect.x + rect.w
                && rect.y < area.y + area.h
                && area.y < rect.y + rect.h
        };
        let busy = out.draw.iter().any(|draw| match draw {
            // Text by the room its words take, not its box.
            Draw::Text(words, rect, style, _, center) => {
                let width = assets.width(words, *style).min(rect.w);
                let x = if *center { rect.x + (rect.w - width) / 2. } else { rect.x };
                overlaps(&Rect::new(x, rect.y, width, rect.h))
            }
            Draw::Shape(rect, ..) | Draw::Image(_, rect, ..) => overlaps(rect),
            _ => false,
        });
        if busy {
            return false;
        }
        for (index, text) in lines.iter().enumerate() {
            out.text(text.clone(), Rect::new(x, y + index as f32 * line, 760., line), style, ink, false);
        }
        if cursor && state.cursor_on {
            out.shape(Rect::new(x, y + lines.len() as f32 * line + 6., 18., 20.), 0., ink);
        }
        true
    };
    let language = state.preferences.language;
    match state.page {
        Page::Home if state.overlay.is_none() => {
            let lines = [
                "**** LUMA 64 TV SYSTEM ****".to_owned(),
                format!("{} APPS READY TO RUN", state.inventory.apps.len()),
                "READY.".to_owned(),
            ];
            // The first free place: next to the clock, or low on the screen.
            for (x, y) in [(900., 56.), (900., 160.), (60., 900.), (1100., 900.)] {
                if print(out, x, y, &lines, true) {
                    break;
                }
            }
        }
        Page::Settings => {
            let key = [
                "interface",
                "background",
                "widgets",
                "system",
                "apps",
                "inputs",
                "appearance",
                "pictures",
            ]
            .get(state.section)
            .copied()
            .unwrap_or("interface");
            let lines = [
                format!("LOAD \"{}\",8,1", language.t(key).to_uppercase()),
                "READY.".to_owned(),
            ];
            print(out, 166., 52., &lines, true);
        }
        _ => {}
    }
    // The light border round the screen.
    let border = c(0x8a7fe6, 1.);
    out.shape(Rect::new(0., 0., 1920., 22.), 0., border);
    out.shape(Rect::new(0., 1058., 1920., 22.), 0., border);
    out.shape(Rect::new(0., 22., 30., 1036.), 0., border);
    out.shape(Rect::new(1890., 22., 30., 1036.), 0., border);
}

/// The tooltip under (or over) the focused settings row.
fn tooltip(out: &mut Scene, state: &State, assets: &Assets) {
    if !state.tip_shown || state.page != Page::Settings || state.overlay.is_some() {
        return;
    }
    let Some(key) = tip_key(state) else {
        return;
    };
    let Some(row) = out.controls.iter().find(|control| control.target == state.focus).map(|c| c.rect)
    else {
        return;
    };
    let message = state.preferences.language.t(key);
    let style = text(20., 500, 0.).leading(1.3);
    let width = 620.;
    let lines = assets.lines(message, style, width).clamp(1, 5) as f32;
    let height = lines * style.size * style.line_height + 36.;
    let x = (row.x + row.w - width - 48.).max(row.x + 24.);
    let below = row.y + row.h + 14.;
    let y = if below + height < 1040. { below } else { row.y - 14. - height };
    let bubble = Rect::new(x, y, width + 48., height);
    if out.is_theme() {
        out.glass(bubble, 18.);
    } else {
        out.shadow(bubble, 18., 30., 8., 0.35);
        out.shape(bubble, 18., c(0x15181d, 0.96));
        out.border(bubble, 18., 1.5, c(0xffffff, 0.22));
    }
    out.text(
        message.to_owned(),
        Rect::new(bubble.x + 24., bubble.y + 18., width, height - 36.),
        style,
        c(0xffffff, 0.92),
        false,
    );
}

pub fn scene(state: &State, assets: &Assets, now: OffsetDateTime) -> Scene {
    assets.font_theme.set(state.preferences.ui_style.theme_fonts());
    assets.text_scale.set(text_scale(&state.preferences));
    let mut out = page_scene(state, assets, now);
    c64_screen(&mut out, state, assets);
    tooltip(&mut out, state, assets);
    if let Some(notes) = &state.patch_notes {
        patch_notes(&mut out, state, assets, notes);
    }
    if let Some((text, start)) = &state.alert {
        alert(&mut out, assets, text, start.elapsed().as_secs_f32());
    }
    out
}

/// After an update: what changed, until OK.
fn patch_notes(out: &mut Scene, state: &State, assets: &Assets, notes: &[(String, Vec<String>)]) {
    let language = state.preferences.language;
    let width = 1040.;
    let body = text(24., 450, 0.).leading(1.3);
    let mut items = Vec::new();
    for (version, lines) in notes.iter().take(3) {
        items.push((true, format!("Luma {version}")));
        items.extend(lines.iter().map(|line| (false, line.clone())));
    }
    let heights: Vec<f32> = items
        .iter()
        .map(|(heading, line)| {
            if *heading {
                44.
            } else {
                assets.lines(line, body, width - 40.).max(1) as f32 * body.size * body.line_height + 10.
            }
        })
        .collect();
    let list: f32 = heights.iter().sum::<f32>().min(720.);
    let card = Rect::new((1920. - width) / 2. - 56., (1080. - list - 220.) / 2., width + 112., list + 220.);
    out.shape(Rect::new(0., 0., 1920., 1080.), 0., c(0, 0.55));
    out.shadow(card, 36., 40., 8., 0.3);
    out.shape(card, 36., c(0x15181d, 1.));
    out.border(card, 36., 1.2, c(0xffffff, 0.14));
    let version_color = c(
        state.preferences.accent.colors().map_or(0x7fc8ff, |(first, _)| first),
        1.,
    );
    let left = card.x + 56.;
    out.text(
        language.t("patchNotesTitle").to_owned(),
        Rect::new(left, card.y + 44., width, 48.),
        text(38., 650, -0.02),
        c(0xffffff, 1.),
        false,
    );
    let mut y = card.y + 116.;
    let bottom = card.y + 116. + list;
    for ((heading, line), height) in items.iter().zip(&heights) {
        if y + height > bottom + 1. {
            break;
        }
        if *heading {
            out.text(line.clone(), Rect::new(left, y, width, 34.), text(22., 650, 0.04), version_color, false);
        } else {
            out.text("•".to_owned(), Rect::new(left, y, 30., 34.), body, c(0xffffff, 0.6), false);
            out.text(line.clone(), Rect::new(left + 34., y, width - 40., height - 10.), body, c(0xffffff, 0.9), false);
        }
        y += height;
    }
    let button = Rect::new(card.x + card.w / 2. - 90., card.y + card.h - 84., 180., 56.);
    out.shape(button, 28., c(0xffffff, 0.92));
    out.text(
        language.t("patchNotesOk").to_owned(),
        Rect::new(button.x, button.y + 12., button.w, 32.),
        text(24., 650, 0.),
        c(0x111111, 1.),
        true,
    );
}

/// A Home Assistant alert: large and centred for a moment, over whatever shows. It stays a
/// note afterwards.
fn alert(out: &mut Scene, assets: &Assets, message: &str, seconds: f32) {
    let total = crate::state::ALERT_TIME.as_secs_f32();
    let alpha = (seconds / 0.4).min((total - seconds) / 0.8).clamp(0., 1.);
    if alpha <= 0. {
        return;
    }
    let style = text(56., 650, -0.02).leading(1.15);
    let width = 1200.;
    let lines = assets.lines(message, style, width).clamp(1, 4) as f32;
    let height = lines * style.size * style.line_height;
    let card = Rect::new(
        (1920. - width) / 2. - 64.,
        (1080. - height) / 2. - 56.,
        width + 128.,
        height + 112.,
    );
    out.shape(Rect::new(0., 0., 1920., 1080.), 0., c(0, 0.35 * alpha));
    out.shadow(card, 36., 40., 8., 0.3 * alpha);
    out.shape(card, 36., c(0x15181d, 0.92 * alpha));
    out.border(card, 36., 2., c(0xff859d, 0.8 * alpha));
    out.text(
        message.to_owned(),
        Rect::new((1920. - width) / 2., card.y + 56., width, height),
        style,
        c(0xffffff, alpha),
        true,
    );
}

/// A rect on whole pixels: a line between two pixels is smoothed into a thinner, fainter one.
fn snap(rect: &Rect) -> Rect {
    let (x, y) = (rect.x.round(), rect.y.round());
    Rect::new(x, y, (rect.x + rect.w).round() - x, (rect.y + rect.h).round() - y)
}

/// The background without a picture: a theme's screen colour, else the default colour.
fn plain_background(out: &mut Scene, state: &State, assets: &Assets) {
    use crate::model::UiStyle;
    let screen = Rect::new(0., 0., 1920., 1080.);
    let colour = match state.preferences.ui_style {
        UiStyle::Pixel | UiStyle::PixelLight | UiStyle::Harvest => {
            state.preferences.ui_style.pixel_palette().map(|p| p.screen)
        }
        UiStyle::Neon => Some(0x07040f),
        UiStyle::C64 => Some(0x40318d),
        _ => None,
    };
    match colour {
        Some(colour) => out.shape(screen, 0., c(colour, 1.)),
        None => out.draw.push(Draw::Image(
            assets.path(format!("wallpapers/{}.jpg", state.preferences.gradient_style)),
            screen,
            0.,
            false,
        )),
    }
}

fn page_scene(state: &State, assets: &Assets, now: OffsetDateTime) -> Scene {
    if let Some(show) = &state.slideshow {
        return slideshow(state, assets, show, now);
    }
    let mut out = Scene::with_accent(state);
    // One background at `alpha`.
    let background = |out: &mut Scene, id: &str, alpha: f32| {
        let screen = Rect::new(0., 0., 1920., 1080.);
        out.draw.push(if alpha >= 1. {
            Draw::Image(assets.background(state, id), screen, 0., false)
        } else {
            Draw::TintedImage(
                assets.background(state, id),
                screen,
                0.,
                false,
                [1., 1., 1., alpha],
            )
        });
    };
    if state.preferences.wallpaper_source == crate::model::WallpaperSource::Colour {
        plain_background(&mut out, state, assets);
    } else if state.preferences.wallpaper_source == crate::model::WallpaperSource::Theme
        && !state.preferences.ui_style.theme_art().is_empty()
    {
        // An id that is no picture: the built-in background, which is the theme's art.
        background(&mut out, "", 1.);
    } else if let Some((previous, start)) = &state.previous_background {
        background(&mut out, previous, 1.);
        let alpha = (start.elapsed().as_secs_f32() / state.background_fade).min(1.);
        background(&mut out, &state.preferences.background, alpha);
    } else {
        background(&mut out, &state.preferences.background, 1.);
    }
    // Medium: the subtle gradient and a little more shade over the top and the bottom.
    if state.preferences.wallpaper_gradient
        && state.preferences.subtle_photo_gradient
        && state.preferences.gradient_medium
        && state.preferences.wallpaper_source != crate::model::WallpaperSource::Colour
    {
        out.draw.push(Draw::RoundedGradient(
            Rect::new(0., 0., 1920., 560.),
            0.,
            c(0x0d1013, 0.42),
            c(0x0d1013, 0.),
        ));
        out.draw.push(Draw::RoundedGradient(
            Rect::new(0., 640., 1920., 440.),
            0.,
            c(0x0d1013, 0.),
            c(0x0d1013, 0.5),
        ));
    }
    let content_start = out.draw.len();
    if recents_replaces_page(state) {
        out.shape(
            Rect::new(0., 0., 1920., 1080.),
            0.,
            c(0x080b12, RECENTS_BACKDROP_OPACITY),
        );
        recents_view::render(&mut out, state, assets);
        if let Some((notice, _)) = &state.notice {
            toast(&mut out, state, assets, notice);
        }
        return out;
    }
    let viewport = state.content_viewport();
    let main_bottom = viewport.y + viewport.h;
    if state.page == Page::Home {
        out.draw.push(Draw::Clip(Some(home_clip(state))));
    }
    match state.page {
        Page::Home => home(&mut out, state, assets, now),
        Page::Apps => library(&mut out, state, assets, now),
        Page::Settings => settings(&mut out, state, assets),
    }
    if let Some(error) = &state.error
        && !state.inventory.apps.is_empty()
        && !out
            .controls
            .iter()
            .any(|control| control.target == Target::Retry)
    {
        let rect = Rect::new(84., main_bottom - 66., 1752., 54.);
        out.shape(rect, 11.2, c(0xad7c3e, 0.07));
        out.border(rect, 11.2, 1., c(0xedc596, 0.19));
        out.icon(
            assets,
            "alert",
            Rect::new(104., rect.y + 18., 18., 18.),
            c(0xf3ddbd, 1.),
        );
        out.text(
            error,
            Rect::new(138., rect.y + 16., 1500., 35.),
            text(14.4, 400, 0.),
            c(0xf3ddbd, 1.),
            false,
        );
        let retry = Rect::new(1720., rect.y + 8., 96., 38.);
        out.text(
            state.preferences.language.t("retry"),
            Rect::new(retry.x, retry.y + 10., retry.w, 20.),
            text(14.4, 500, 0.),
            c(0xf3ddbd, 1.),
            true,
        );
        if state.focus == Target::Retry {
            out.border(retry, 6.4, 2., WHITE);
        }
        out.control(Target::Retry, retry, false);
    }
    out.draw.push(Draw::EdgeFade(None));
    out.draw.push(Draw::Clip(None));
    // Inside Luma's settings the clock (the way into them) is not needed.
    if state.page != Page::Settings {
        header(&mut out, state, assets, now);
    }
    if matches!(state.overlay, Some(Overlay::Inputs | Overlay::Settings)) {
        corner_menu(&mut out, state, assets);
    }
    if let Some(
        overlay @ (Overlay::Options { .. }
        | Overlay::UpdateConfirmation { .. }
        | Overlay::Delete { .. }
        | Overlay::BackgroundOptions { .. }
        | Overlay::BackgroundDelete { .. }
        | Overlay::WidgetOptions { .. }
        | Overlay::WidgetCatalog { .. }
        | Overlay::Keyboard
        | Overlay::WallpaperUpload
        | Overlay::TileEditor
        | Overlay::PhoneSetup
        | Overlay::PhoneLink
        | Overlay::ResetData),
    ) = &state.overlay
    {
        let anchor = match overlay {
            Overlay::BackgroundOptions { id, .. } => out.controls.iter()
                .find(|control| matches!(control.target, Target::Background(index) if state.background_id(index) == Some(id.as_str())))
                .map(|control| Rect::new(control.rect.x, control.rect.y, control.rect.w, 202.5)),
            Overlay::Options { id, .. } => out
                .controls
                .iter()
                .find(|control| control.target == Target::App(id.clone()) || control.target == Target::DockApp(id.clone()))
                .map(|control| control.rect),
            _ => None,
        };
        out.controls.clear();
        let start = out.draw.len();
        out.shape(Rect::new(0., 0., 1920., 1080.), 0., c(0x080b12, 0.70));
        if matches!(
            overlay,
            Overlay::Options { .. } | Overlay::BackgroundOptions { .. }
        ) && let Some(opened) = state.panel_started
        {
            // The lifted card stays opaque while the backdrop and popup fade.
            // Fading it over its dimmed parent copy causes a brightness dip.
            out.fade(start, (opened.elapsed().as_secs_f32() / 0.12).min(1.), 1.);
        }
        match overlay {
            Overlay::UpdateConfirmation { .. } => update_confirmation(&mut out, state, assets),
            Overlay::WidgetOptions { cell } => widget_menu(&mut out, state, assets, *cell, false),
            Overlay::WidgetCatalog { cell, .. } => {
                widget_menu(&mut out, state, assets, *cell, true)
            }
            Overlay::Options { id, .. } | Overlay::BackgroundOptions { id, .. } => {
                options(&mut out, state, assets, id, anchor)
            }
            Overlay::Delete { id, .. } | Overlay::BackgroundDelete { id, .. } => {
                delete_confirmation(&mut out, state, assets, id)
            }
            Overlay::Keyboard => keyboard(&mut out, state, assets),
            Overlay::WallpaperUpload => wallpaper_upload(&mut out, state, assets),
            Overlay::TileEditor => tile_editor(&mut out, state, assets),
            Overlay::PhoneSetup => phone_setup(&mut out, state, assets),
            Overlay::PhoneLink => companion(
                &mut out,
                state,
                assets,
                state.phone_link.as_ref(),
                Companion {
                    title: "phoneLinkTitle",
                    keep_open: "phoneLinkStays",
                    private: "phoneLinkPrivate",
                    error: "tileEditorError",
                    starting: "tileEditorStarting",
                },
            ),
            Overlay::ResetData => delete_confirmation(&mut out, state, assets, ""),
            Overlay::SystemKeyboard
            | Overlay::Recents { .. }
            | Overlay::Inputs
            | Overlay::Settings => {}
        }
        if !matches!(
            overlay,
            Overlay::Options { .. } | Overlay::BackgroundOptions { .. }
        ) && let Some(opened) = state.panel_started
        {
            out.fade(start, (opened.elapsed().as_secs_f32() / 0.12).min(1.), 1.);
        }
    }
    if state.recents_open() || state.recents.visibility > 0. {
        // Crossfade the actual parent interface as well as the dimmed stage.
        // Retain outgoing visuals after dismissal, while input immediately
        // belongs to the restored parent. No geometry or hit targets move.
        let parent_controls = std::mem::take(&mut out.controls);
        let parent_modal = out.modal;
        out.fade(content_start, 1. - state.recents.visibility, 1.);
        let start = out.draw.len();
        out.shape(
            Rect::new(0., 0., 1920., 1080.),
            0.,
            c(0x080b12, RECENTS_BACKDROP_OPACITY),
        );
        recents_view::render(&mut out, state, assets);
        out.fade(start, state.recents.visibility, 1.);
        // Dim the wallpaper beneath the outgoing interface rather than over it. While both
        // fade, the backdrop and Recents' full-screen gradient then lie directly on the
        // wallpaper, and the renderer folds them into it instead of two more full-screen
        // passes per frame of the crossfade.
        let fills = out.draw[start..]
            .iter()
            .take_while(|draw| full_screen_fill(draw))
            .count();
        let moved: Vec<_> = out.draw.drain(start..start + fills).collect();
        out.draw.splice(content_start..content_start, moved);
        if !state.recents_open() {
            out.controls = parent_controls;
            out.modal = parent_modal;
        }
    }
    if let Some((notice, _)) = &state.notice {
        toast(&mut out, state, assets, notice);
    }
    out
}

/// The full-screen slideshow: only the pictures, with an optional corner clock and name.
/// Where one slideshow picture sits `seconds` after it appeared, and its tilt in radians. Zoom,
/// pan and tilt each drift on their own: two slow waves with random timing (from the
/// slideshow's seed and the picture's number) that turn smoothly before any limit, at a speed
/// of their own whatever the interval. Zoomed in enough that the screen stays covered.
fn slide_frame(
    state: &State,
    show: &crate::state::Slideshow,
    count: u32,
    seconds: f32,
) -> (Rect, f32) {
    let preferences = &state.preferences;
    let screen = Rect::new(0., 0., 1920., 1080.);
    if !preferences.slideshow_moves() {
        return (screen, 0.);
    }
    let mut bits = show
        .seed
        .wrapping_add(u64::from(count).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        | 1;
    let mut random = || {
        bits ^= bits << 13;
        bits ^= bits >> 7;
        bits ^= bits << 17;
        (bits >> 40) as f32 / (1u64 << 24) as f32
    };
    // Fast: one full sway in about 50 seconds.
    let base = std::f32::consts::TAU / 50. * preferences.slideshow_speed.rate();
    // A value in -1..=1 that drifts smoothly and turns back before either end.
    let mut drift = || {
        let (w1, w2) = (base * (0.8 + 0.4 * random()), base * (1.4 + 0.6 * random()));
        let (p1, p2) = (
            random() * std::f32::consts::TAU,
            random() * std::f32::consts::TAU,
        );
        0.65 * (w1 * seconds + p1).sin() + 0.35 * (w2 * seconds + p2).sin()
    };
    let zoom_range = f32::from(preferences.slideshow_zoom) / 100.;
    let pan_share = f32::from(preferences.slideshow_pan) / 100.;
    // Pan needs room beyond the screen: up to 6 % more size, even with zoom off.
    let zoom = 1. + zoom_range * (0.55 + 0.45 * drift()) + 0.06 * pan_share;
    let (cx, cy) = (drift() * pan_share, drift() * pan_share);
    let tilt = f32::from(preferences.slideshow_tilt_tenths) / 10.;
    let angle = (drift() * tilt).to_radians();
    // The upright screen fits inside the turned picture at this extra zoom.
    let cover = angle.cos() + angle.abs().sin() * 1920. / 1080.;
    let (w, h) = (1920. * zoom * cover, 1080. * zoom * cover);
    let (room_x, room_y) = (1920. * (zoom - 1.) / 2., 1080. * (zoom - 1.) / 2.);
    (
        Rect::new(
            960. + cx * room_x - w / 2.,
            540. + cy * room_y - h / 2.,
            w,
            h,
        ),
        angle,
    )
}

fn slideshow(
    state: &State,
    assets: &Assets,
    show: &crate::state::Slideshow,
    now: OffsetDateTime,
) -> Scene {
    use crate::model::SlideTransition;
    let mut out = Scene::with_accent(state);
    let screen = Rect::new(0., 0., 1920., 1080.);
    out.shape(screen, 0., c(0, 1.));
    let interval = f32::from(state.preferences.slideshow_interval);
    let elapsed = show.changed.elapsed().as_secs_f32();
    let picture = |out: &mut Scene, id: &str, (rect, angle): (Rect, f32), alpha: f32| {
        if alpha <= 0. {
            return;
        }
        let path = assets.slide(state, id);
        out.draw.push(Draw::Smooth(true));
        if angle != 0. {
            out.draw.push(Draw::Rotate(angle));
        }
        out.draw.push(if alpha >= 1. {
            Draw::Image(path, rect, 0., false)
        } else {
            Draw::TintedImage(path, rect, 0., false, [1., 1., 1., alpha])
        });
        if angle != 0. {
            out.draw.push(Draw::Rotate(0.));
        }
        out.draw.push(Draw::Smooth(false));
    };
    let current = &state.preferences.background;
    let now_frame = slide_frame(state, show, show.count, elapsed);
    match &state.previous_background {
        Some((previous, start)) => {
            let t = (start.elapsed().as_secs_f32() / state.background_fade).clamp(0., 1.);
            let eased = t * t * (3. - 2. * t);
            let old = slide_frame(state, show, show.count.wrapping_sub(1), interval + elapsed);
            let still = state.preferences.reduced_motion;
            let moved = |(rect, angle): (Rect, f32), dx: f32| {
                let mut rect = rect;
                rect.x += dx;
                (rect, angle)
            };
            match show.transition {
                SlideTransition::Slide if !still => {
                    picture(&mut out, previous, moved(old, -1920. * eased), 1.);
                    picture(&mut out, current, moved(now_frame, 1920. * (1. - eased)), 1.);
                }
                SlideTransition::FadeBlack => {
                    picture(&mut out, previous, old, (1. - 2. * t).clamp(0., 1.));
                    picture(&mut out, current, now_frame, (2. * t - 1.).clamp(0., 1.));
                }
                SlideTransition::ZoomThrough if !still => {
                    picture(&mut out, current, now_frame, 1.);
                    let (rect, angle) = old;
                    let grow = 1. + 0.25 * eased;
                    let grown = Rect::new(
                        960. - (960. - rect.x) * grow,
                        540. - (540. - rect.y) * grow,
                        rect.w * grow,
                        rect.h * grow,
                    );
                    picture(&mut out, previous, (grown, angle), 1. - eased);
                }
                SlideTransition::Wipe if !still => {
                    picture(&mut out, previous, old, 1.);
                    // A soft edge: the new picture in full up to it, then fading strips.
                    let soft = 160.;
                    let edge = (1920. + soft) * eased;
                    out.draw
                        .push(Draw::Clip(Some(Rect::new(0., 0., (edge - soft).max(0.), 1080.))));
                    picture(&mut out, current, now_frame, 1.);
                    let strips = 8;
                    for strip in 0..strips {
                        let x = edge - soft + strip as f32 * soft / strips as f32;
                        if x >= 1920. || x + soft / strips as f32 <= 0. {
                            continue;
                        }
                        out.draw.push(Draw::Clip(Some(Rect::new(
                            x.max(0.),
                            0.,
                            soft / strips as f32,
                            1080.,
                        ))));
                        let alpha = 1. - (strip as f32 + 0.5) / strips as f32;
                        picture(&mut out, current, now_frame, alpha);
                    }
                    out.draw.push(Draw::Clip(None));
                }
                _ => {
                    picture(&mut out, previous, old, 1.);
                    picture(&mut out, current, now_frame, eased);
                }
            }
        }
        None => picture(&mut out, current, now_frame, 1.),
    }
    let language = state.preferences.language;
    let shadowed = |out: &mut Scene, label: String, rect: Rect, style: TextStyle, alpha: f32| {
        let mut shadow = rect;
        shadow.x += 2.;
        shadow.y += 2.;
        out.text(label.clone(), shadow, style, c(0, 0.55 * alpha), false);
        out.text(label, rect, style, c(0xffffff, alpha), false);
    };
    // Shifts a little every minute, gentler on OLED screens.
    let minute = u32::from(now.minute());
    let (dx, dy) = ((minute % 7) as f32 * 14., (minute % 5) as f32 * 10.);
    if state.preferences.slideshow_notes {
        // Up to three notes from the phone, right-aligned above the clock.
        let notes = state.phone.shown();
        let style = text(26., 550, -0.01);
        let bottom = if state.preferences.slideshow_clock {
            1080. - 190. - dy - 18.
        } else {
            1080. - 96. - dy
        };
        for (index, note) in notes.iter().take(3).enumerate() {
            let line = note.text.lines().next().unwrap_or_default();
            let (line, style) = assets.fit_line(line, style, 760., 18.);
            let width = assets.width(&line, style).ceil() + 4.;
            let y = bottom - (index + 1) as f32 * 40.;
            shadowed(
                &mut out,
                line,
                Rect::new(1920. - 96. - dx - width, y, width, 34.),
                style,
                if note.pinned { 0.95 } else { 0.85 },
            );
        }
    }
    if state.preferences.slideshow_clock {
        let time = language.clock(now, state.preferences.hour_24, false);
        let date = language.date(now);
        let time_style = text(64., 500, -0.02);
        let date_style = text(24., 500, 0.);
        let width = assets
            .width(&time, time_style)
            .max(assets.width(&date, date_style))
            .ceil()
            + 4.;
        let x = 1920. - 96. - width - dx;
        let y = 1080. - 190. - dy;
        shadowed(
            &mut out,
            time,
            Rect::new(x, y, width, 76.),
            time_style,
            0.92,
        );
        shadowed(
            &mut out,
            date,
            Rect::new(x, y + 80., width, 30.),
            date_style,
            0.8,
        );
    }
    if state.preferences.slideshow_name
        && let Some((_, _, name)) = &state.wallpaper_load
        && !name.is_empty()
    {
        shadowed(
            &mut out,
            crate::webdav::name(name).to_owned(),
            Rect::new(96., 1080. - 120., 1100., 30.),
            text(22., 500, 0.),
            0.75,
        );
    }
    out
}

fn header(out: &mut Scene, state: &State, assets: &Assets, now: OffsetDateTime) {
    let language = state.preferences.language;
    let clock = language.clock(
        now,
        state.preferences.hour_24,
        state.preferences.show_seconds,
    );
    // An exact-width box can wrap the last digit onto a hidden second line
    // after padding subtraction or tiny font-metric rounding differences.
    let clock_width = assets.width(&clock, text(24., 550, -0.02)).ceil() + 1. + 48.;
    // Inputs are tiles (in the Home dock and first in the app drawer), never header pills.
    let (target, rect, label) = (
        Target::SettingsMenu,
        Rect::new(1836. - clock_width, 48., clock_width, 64.),
        clock,
    );
    out.glass(rect, 32.);
    if state.focus == target {
        if out.is_theme() {
            out.ring(rect, 32.);
        } else {
            out.border(rect.inset(-4.), 36., 2., WHITE);
        }
    }
    out.text(
        label,
        Rect::new(
            rect.x + 24.,
            rect.y + (rect.h - 28.8) / 2.,
            rect.w - 48.,
            28.8,
        ),
        text(24., 550, -0.02),
        WHITE,
        true,
    );
    out.control(target, rect, false);
}

fn corner_menu(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    if matches!(state.overlay, Some(Overlay::Settings)) {
        // Independent floating controls, not nested glass inside a glass panel.
        let panel = Rect::new(1496., 132., 340., 240.);
        out.controls.clear();
        out.modal = Some(panel);
        for (index, (target, label, icon)) in [
            (
                Target::LumaSettings,
                language.t("launcherSettings"),
                "luma-mark",
            ),
            (Target::TvSettings, language.t("deviceSettings"), "settings"),
            (
                Target::NextBackground,
                language.t("nextBackground"),
                "refresh",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::new(panel.x, panel.y + index as f32 * 84., panel.w, 72.);
            let focused = state.focus == target;
            let foreground = if out.is_theme() {
                if focused {
                    out.focused_surface(rect, 28.);
                    out.focused_ink(0x242424)
                } else {
                    out.glass(rect, 28.);
                    WHITE
                }
            } else {
                out.shadow(rect, 28., 24., 8., 0.24);
                out.draw.push(Draw::Glass(
                    rect,
                    28.,
                    c(if focused { 0xe5ebf0 } else { 0x202020 }, 0.96),
                ));
                if focused { c(0x242424, 1.) } else { WHITE }
            };
            out.icon(
                assets,
                icon,
                Rect::new(rect.x + 20., rect.y + 22., 28., 28.),
                foreground,
            );
            let (label, style) = assets.fit_line(label, text(22., 550, -0.02), rect.w - 88., 18.);
            out.text(
                label,
                Rect::new(rect.x + 68., rect.y + 22., rect.w - 88., 32.),
                style,
                foreground,
                false,
            );
            out.control(target, rect, false);
        }
        return;
    }
    let entries: Vec<_> = state
        .inventory
        .inputs
        .iter()
        .filter(|input| state.preferences.input_visible(input))
        .map(|input| {
            (
                Target::Input(input.id.clone()),
                state.preferences.input_title(input).to_owned(),
                format!(
                    "input-{}",
                    state
                        .preferences
                        .input_icon(&input.id)
                        .unwrap_or_else(|| input_icon(input, state.preferences.input_name(input)))
                ),
                input_status_color(input),
            )
        })
        .collect();
    let panel = Rect::new(
        84.,
        128.,
        480.,
        (entries.len().max(1) as f32 * 76. + 24.).min(900.),
    );
    out.controls.clear();
    out.modal = Some(panel);
    out.shadow(panel, 28., 36., 14., 0.3);
    out.glass(panel, 28.);
    out.draw.push(Draw::Clip(Some(panel)));
    if entries.is_empty() {
        out.text(
            language.t("noInputs"),
            Rect::new(panel.x + 24., panel.y + 30., panel.w - 48., 36.),
            text(22., 500, 0.),
            WHITE,
            true,
        );
    }
    for (index, (target, label, icon, status_color)) in entries.into_iter().enumerate() {
        let rect = Rect::new(
            panel.x + 12.,
            panel.y + 12. + index as f32 * 76.,
            panel.w - 24.,
            68.,
        );
        if state.focus == target {
            out.shape(rect, 18., c(0xffffff, 0.20));
            out.border(rect, 18., 2., c(0xffffff, 0.7));
        }
        out.icon(
            assets,
            &icon,
            Rect::new(rect.x + 18., rect.y + 16., 36., 36.),
            WHITE,
        );
        let (label, style) = assets.fit_line(&label, text(23., 550, -0.02), rect.w - 112., 18.);
        out.text(
            label,
            Rect::new(rect.x + 72., rect.y + 20., rect.w - 112., 32.),
            style,
            WHITE,
            false,
        );
        out.shape(
            Rect::new(rect.x + rect.w - 28., rect.y + 29., 10., 10.),
            5.,
            c(status_color, 1.),
        );
        out.control(target, rect, false);
    }
    out.draw.push(Draw::Clip(None));
}

fn drawer_label(assets: &Assets, app: &App, rect: Rect) -> Draw {
    let (label, style) = assets.fit_line(&app.title, text(22., 550, -0.02), rect.w, 22.);
    Draw::Text(
        label,
        Rect::new(
            rect.x,
            rect.y + rect.h + DRAWER_NAME_TOP,
            rect.w,
            DRAWER_NAME_HEIGHT,
        ),
        style,
        WHITE,
        true,
    )
}

/// Names are only visible on focus. Prepare the first four rows without changing focus.
pub fn initial_drawer_labels(state: &State, assets: &Assets) -> Vec<Draw> {
    if !state.preferences.show_drawer_app_names {
        return Vec::new();
    }
    state
        .drawer_apps()
        .into_iter()
        .take(4 * APPS_COLUMNS)
        .map(|app| drawer_label(assets, app, Rect::new(0., 0., 270., FACE_HEIGHT)))
        .collect()
}

/// The app options menu's labels and icons, for idle preparation. Text runs are cached by
/// layout size, not position, so these serve the menu beside any card.
pub fn options_menu_draws(state: &State, assets: &Assets) -> Vec<Draw> {
    let language = state.preferences.language;
    let mut out = Scene::new();
    let label_style = text(20.8, 600, -0.02);
    let label_height = label_style.size * label_style.line_height;
    for key in [
        "open",
        "removeFavorite",
        "addFavorite",
        "showApp",
        "hideApp",
        "move",
        "deleteApp",
    ] {
        out.text(
            language.t(key),
            Rect::new(0., 0., 520. - 32. - 88., label_height),
            label_style,
            WHITE,
            false,
        );
    }
    for icon in [
        "arrow",
        "heart",
        "heart-filled",
        "eye",
        "eye-off",
        "left",
        "circle-minus",
    ] {
        out.icon(assets, icon, Rect::new(0., 0., 21.6, 21.6), WHITE);
    }
    out.draw
}

/// Returns whether the card is focused (see batch_cards).
fn tile(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    app: &App,
    rect: Rect,
    dock: Option<Rect>,
) -> bool {
    let target = if dock.is_some() && state.page == Page::Apps {
        Target::DockApp(app.id.clone())
    } else {
        Target::App(app.id.clone())
    };
    out.control(target.clone(), rect, true);
    let viewport = dock.unwrap_or_else(|| state.content_viewport());
    let top = if state.page == Page::Apps {
        0.
    } else {
        MAIN_TOP
    };
    if rect.y + rect.h < top
        || rect.y > viewport.y + viewport.h
        || rect.x + rect.w + 40. < viewport.x
        || rect.x - 40. > viewport.x + viewport.w
    {
        return false;
    }
    let start = out.draw.len();
    let focused = state.focus == target;
    let radius = out.corner(19.2);
    out.shadow(
        rect,
        radius,
        if focused { 34. } else { 22. },
        if focused { 14. } else { 9. },
        if focused { 0.4 } else { 0.165 },
    );
    let favorite_color = app_face(out, assets, app, rect, state.preferences.language, 19.2);
    if dock.is_none()
        && state
            .preferences
            .favorites(&state.inventory.apps)
            .contains(&app.id)
    {
        favorite_badge(out, assets, rect, favorite_color);
    }
    if state.moving.as_ref() == Some(&app.id) {
        let indicator = Rect::new(
            rect.x + rect.w / 2. - 37.6,
            rect.y + rect.h - 33.6,
            75.2,
            24.,
        );
        out.shape(indicator, 16., c(0x101318, 0.79));
        let arrow_size = 16.;
        let arrow_padding = 14.;
        out.icon(
            assets,
            "left",
            Rect::new(
                indicator.x + arrow_padding,
                indicator.y + (indicator.h - arrow_size) / 2.,
                arrow_size,
                arrow_size,
            ),
            c(0xededed, 1.),
        );
        out.icon(
            assets,
            "arrow",
            Rect::new(
                indicator.x + indicator.w - arrow_padding - arrow_size,
                indicator.y + (indicator.h - arrow_size) / 2.,
                arrow_size,
                arrow_size,
            ),
            c(0xededed, 1.),
        );
    }
    if focused {
        out.ring(rect, radius);
        if dock.is_none() && state.page == Page::Apps && state.preferences.show_drawer_app_names {
            out.draw.push(drawer_label(assets, app, rect));
        }
    }
    if state.pressed.as_ref() == Some(&target) {
        out.fade(start, 1., 0.85);
    }
    if state.moving.is_some() && state.moving.as_ref() != Some(&app.id) {
        out.fade(start, 0.48, 1.);
    }
    focused
}

/// Reorders consecutive cards' draws (start, end, focused) so equal draws become one GPU
/// batch: unfocused cards' shadows first, then everything else in order, then their 1-px
/// edge borders, then their logos and text (another GPU program; switching costs more
/// than drawing on TV drivers). Logos and text lie inside their own card. An unfocused shadow reaches 22 px past its card and the 1-px border stays
/// inside it, while cards are 26.4 px apart: neither touches another card, so only the
/// order of overlapping shadows in the gaps changes. A focused card stays as it is.
fn batch_cards(draw: &mut Vec<Draw>, cards: &[(usize, usize, bool)]) {
    let (Some(first), Some(last)) = (cards.first(), cards.last()) else {
        return;
    };
    let (begin, end) = (first.0, last.1);
    if cards.windows(2).any(|pair| pair[0].1 != pair[1].0) {
        return;
    }
    let mut items = draw.drain(begin..end);
    let mut shadows = Vec::new();
    let mut body = Vec::new();
    let mut borders = Vec::new();
    let mut overlays = Vec::new();
    for &(start, stop, focused) in cards {
        let mut border_taken = focused;
        for (offset, command) in items.by_ref().take(stop - start).enumerate() {
            match &command {
                Draw::Shadow(..) if !focused && offset == 0 => shadows.push(command),
                Draw::Shape(_, _, width, _) if !border_taken && *width == 1. => {
                    border_taken = true;
                    borders.push(command);
                }
                Draw::Image(path, ..) | Draw::TintedImage(path, ..)
                    if !focused && path.ends_with(".lvec") =>
                {
                    overlays.push(command);
                }
                Draw::Text(..) if !focused => overlays.push(command),
                _ => body.push(command),
            }
        }
    }
    drop(items);
    draw.splice(
        begin..begin,
        shadows
            .into_iter()
            .chain(body)
            .chain(borders)
            .chain(overlays),
    );
}

fn favorite_badge(out: &mut Scene, assets: &Assets, card: Rect, color: Color) {
    let icon = Rect::new(card.x + card.w - 27.2, card.y + 11.2, 16., 16.);
    out.icon(assets, "heart-filled", icon, color);
}

/// Shared card artwork for Home, Apps and Recents. Curated vectors always take
/// precedence over installed artwork, with the same relative logo proportions.
/// Which drawn icon (assets/theme-icons) an app gets in a theme: the main apps by their
/// brand, the rest by name.
fn themed_icon_name(app: &App) -> Option<&'static str> {
    let title = app.title.to_lowercase();
    Some(match app.brand.as_str() {
        "youtube" => "youtube",
        "netflix" => "netflix",
        "prime-video" => "prime",
        "disney-plus" => "disney",
        "apple-tv" => "appletv",
        _ if title.contains("kodi") => "kodi",
        _ if title.contains("home assistant") => "homeassistant",
        _ if title.contains("alexa") => "alexa",
        _ if title.contains("glasshouse") => "glasshouse",
        _ if title.contains("homebrew") => "homebrew",
        _ if app.id == "com.webos.app.discovery" || matches!(title.as_str(), "apps" | "lg apps") => {
            "lgapps"
        }
        _ => return None,
    })
}

fn app_face(
    out: &mut Scene,
    assets: &Assets,
    app: &App,
    rect: Rect,
    language: Language,
    radius: f32,
) -> Color {
    let radius = out.corner(radius);
    if let Some(path) = out.themed_icon(assets, app) {
        // The theme's panel with its drawn icon; Neon's icons carry room for their glow.
        out.theme_panels(&[rect], &[], false);
        let size = rect.h * 0.86 * if path.contains("/neon-") { 264. / 224. } else { 1. };
        out.image(
            path,
            Rect::new(rect.x + (rect.w - size) / 2., rect.y + (rect.h - size) / 2., size, size),
            0.,
            true,
        );
        return c(0xffffff, 1.);
    }
    let logo = crate::branding::for_key(&app.brand);
    let artwork = logo
        .is_none()
        .then(|| {
            app.icon
                .as_ref()
                .and_then(|source| assets.artwork.get(source))
        })
        .flatten();
    // The heart's centre is 19.2px below the top, outside the inset installed icon.
    // Bundled and generic surfaces are dark, so their badge remains white.
    let favorite_color = if artwork
        .as_ref()
        .is_some_and(|image| image.dark_badge(19.2 / rect.h))
    {
        c(0x000000, 1.)
    } else {
        c(0xffffff, 1.)
    };
    let installed = artwork.is_some();
    if let Some(image) = artwork {
        out.draw.push(Draw::AppImage(image, rect, radius, [1.; 4]));
    } else {
        out.image(
            assets.path(format!("surfaces/{}.png", app.brand)),
            rect,
            radius,
            false,
        );
    }
    out.border(rect, radius, 1., c(0xffffff, 0.063));
    if let Some(brand) = logo {
        let (ratio, height) = brand.artwork_size();
        let height = height * rect.h / FACE_HEIGHT;
        out.image(
            assets.path(format!("logos/{}.lvec", app.brand)),
            Rect::new(
                rect.x + rect.w * (1. - ratio) / 2.,
                rect.y + (rect.h - height) / 2.,
                rect.w * ratio,
                height,
            ),
            0.,
            true,
        );
    } else if !installed {
        brand_mark(out, assets, app, rect, language);
    }
    favorite_color
}

fn brand_mark(out: &mut Scene, assets: &Assets, app: &App, rect: Rect, language: Language) {
    let scale = rect.h / FACE_HEIGHT;
    let rect = Rect::new(
        rect.x / scale,
        rect.y / scale,
        rect.w / scale,
        rect.h / scale,
    );
    let start = out.draw.len();
    let (cx, cy) = rect.center();
    match app.brand.as_str() {
        "plex" => {
            out.text(
                "ple",
                Rect::new(cx - 63., cy - 35.2, 130., 70.4),
                text(70.4, 650, -0.08).leading(1.),
                WHITE,
                false,
            );
            out.text(
                "x",
                Rect::new(cx + 20., cy - 35.2, 60., 70.4),
                text(70.4, 800, -0.08).leading(1.),
                c(0xe6aa25, 1.),
                false,
            );
        }
        "spotify" => {
            out.icon(
                assets,
                "spotify",
                Rect::new(cx - 77., cy - 20., 40., 40.),
                c(0x5ae08c, 1.),
            );
            out.text(
                "Spotify",
                Rect::new(cx - 29., cy - 14.4, 120., 36.),
                text(28.8, 650, -0.04).leading(1.),
                c(0x5ae08c, 1.),
                false,
            );
        }
        "kodi" => {
            out.icon(
                assets,
                "kodi",
                Rect::new(cx - 76., cy - 22.5, 45., 45.),
                WHITE,
            );
            out.text(
                "kodi",
                Rect::new(cx - 18., cy - 24.8, 130., 60.),
                text(49.6, 350, -0.04).leading(1.),
                WHITE,
                false,
            );
        }
        brand => {
            let (icon, label) = match brand {
                "live-tv" => ("tv", language.t("liveTV")),
                "homebrew" => ("coffee", language.t("homebrew")),
                "browser" => ("globe", language.t("browser")),
                "moonlight" => ("moonlight", "Moonlight"),
                "gaming" => ("gaming", app.title.as_str()),
                "custom" => (app.mark, app.title.as_str()),
                _ => ("generic", app.title.as_str()),
            };
            let font = if brand == "generic" {
                text(18.4, 500, -0.035).leading(1.35)
            } else {
                text(24., 500, -0.035).leading(1.2)
            };
            let w = (assets.width(label, font) + 54.4).min(rect.w - 32.);
            let label_w = rect.w - 54.4 - 32.;
            let label_h =
                (assets.lines(label, font, label_w) as f32 * font.size * font.line_height)
                    .min(rect.h - 32.);
            out.icon(
                assets,
                icon,
                Rect::new(cx - w / 2., cy - 20.8, 41.6, 41.6),
                WHITE,
            );
            out.text(
                label,
                Rect::new(cx - w / 2. + 54.4, cy - label_h / 2., label_w, label_h),
                font,
                WHITE,
                false,
            );
        }
    }
    if scale != 1. {
        for draw in &mut out.draw[start..] {
            let rect = match draw {
                Draw::Text(_, rect, style, _, _) => {
                    style.size *= scale;
                    rect
                }
                Draw::TintedImage(_, rect, _, _, _) => rect,
                _ => continue,
            };
            *rect = Rect::new(
                rect.x * scale,
                rect.y * scale,
                rect.w * scale,
                rect.h * scale,
            );
        }
    }
}

fn home(out: &mut Scene, state: &State, assets: &Assets, now: OffsetDateTime) {
    home_widgets(out, state, assets, now);
    // No peek of the drawer's first row below the dock: it is drawn only while the drawer
    // opens or closes.
    let peek = state.preferences.app_drawer_style == crate::model::AppDrawerStyle::Tvos;
    if state.drawer_visibility > 0. {
        let controls = out.controls.len();
        let start = out.draw.len();
        library_grid(out, state, assets);
        if !peek {
            out.fade(start, state.drawer_content_alpha(), 1.);
        }
        // The Home peek is decorative, including while the drawer settles closed.
        out.controls.truncate(controls);
    }
    favorites_dock(out, state, assets);
}

/// Top of the Home widget grid: the first row starts level with the clock.
const HOME_GRID_TOP: f32 = 64.;

fn home_grid_cell_rect(position: WidgetPosition) -> Rect {
    let width = (1752. - (HOME_GRID_COLUMNS - 1) as f32 * 24.) / HOME_GRID_COLUMNS as f32;
    let height = (584. - (HOME_GRID_ROWS - 1) as f32 * 24.) / HOME_GRID_ROWS as f32;
    Rect::new(
        84. + f32::from(position.column) * (width + 24.),
        HOME_GRID_TOP + f32::from(position.row) * (height + 24.),
        width,
        height,
    )
}

fn home_widget_rect(widget: HomeWidget, position: WidgetPosition) -> Rect {
    let (width, height) = widget.span();
    let cell = home_grid_cell_rect(position);
    Rect::new(
        cell.x,
        cell.y,
        f32::from(width) * (cell.w + 24.) - 24.,
        f32::from(height) * (cell.h + 24.) - 24.,
    )
}

fn configured_widget_rect(state: &State, widget: HomeWidget, position: WidgetPosition) -> Rect {
    let (width, height) = state.preferences.widget_span(widget);
    let cell = home_grid_cell_rect(position);
    Rect::new(
        cell.x,
        cell.y,
        f32::from(width) * (cell.w + 24.) - 24.,
        f32::from(height) * (cell.h + 24.) - 24.,
    )
}

fn home_widgets(out: &mut Scene, state: &State, assets: &Assets, now: OffsetDateTime) {
    let start = out.draw.len();
    // The boxes of the widgets that drew something, for the Card look.
    let mut boxes = Vec::new();
    for widget in state.preferences.widgets() {
        let before = out.draw.len();
        home_widget(out, state, assets, now, widget);
        if out.draw.len() > before && state.preferences.has_widget(widget) {
            // The card hugs what the widget drew, not its whole grid box.
            // Words and pictures only: a focus ring must not change the card's size.
            let content: Vec<Draw> = out.draw[before..]
                .iter()
                .filter(|draw| {
                    matches!(
                        draw,
                        Draw::Text(..) | Draw::Image(..) | Draw::TintedImage(..) | Draw::AppImage(..)
                    )
                })
                .cloned()
                .collect();
            let ink = ink_groups(&content, assets);
            if let Some(first) = ink.first() {
                let bounds = ink.iter().skip(1).fold(*first, |a, b| {
                    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                    Rect::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y)
                });
                boxes.push(bounds);
            }
        }
    }
    if state.preferences.widget_shadow == crate::model::WidgetShadow::Card
        && state.preferences.ui_style.theme_fonts().is_some()
    {
        // A theme joins close widgets as glass does, under one frame.
        let (pieces, joints) = widget_pieces(&boxes, state.preferences.connect_widgets);
        let mut cards = Scene::new();
        cards.style = out.style;
        cards.theme_panels(&pieces, &joints, false);
        out.draw.splice(start..start, cards.draw);
    } else if state.preferences.widget_shadow == crate::model::WidgetShadow::Card {
        let cards = widget_cards(
            &boxes,
            state.preferences.connect_widgets,
            f32::from(state.preferences.glass_frost) / 100.,
        );
        out.draw.splice(start..start, cards);
    } else {
        widget_shadow(out, state, assets, start);
    }
    out.fade(start, 1. - state.drawer_progress(), 1.);
}

fn home_widget(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    now: OffsetDateTime,
    widget: HomeWidget,
) {
    let language = state.preferences.language;
    let cell = configured_widget_rect(state, widget, state.preferences.widget_position(widget));
    if !state.preferences.has_widget(widget) {
        return;
    }
    if widget.kind() == HomeWidget::Weather {
        let config = state.preferences.weather_settings(widget);
        if config.small
            || (config.style == crate::model::WeatherStyle::OneLine
                && config
                    .location
                    .as_ref()
                    .and_then(|place| state.widget_weather(widget).reading(place))
                    .is_none())
        {
            small_weather(out, state, assets, cell, widget);
            return;
        }
        let mut summary = weather_summary_layout(state, assets, widget);
        if state.preferences.weather_settings(widget).style == crate::model::WeatherStyle::OneLine
            && state
                .preferences
                .weather_settings(widget)
                .location
                .as_ref()
                .and_then(|place| state.widget_weather(widget).reading(place))
                .is_some()
        {
            summary.icon_rect.x += cell.x - 84.;
            for (_, _, _, rect) in &mut summary.parts {
                rect.x += cell.x - 84.;
            }
            weather_summary(out, state, assets, summary, cell.y, widget);
            return;
        }
        // Reflow rather than shrinking the entire widget: text remains legible
        // even when a translated condition or location name is unusually long.
        // Keep the original temperature size unless width fitting requires
        // shrinking it; the row offsets are based on that original size.
        summary.width = cell.w;
        let origin_x = summary.icon_rect.x;
        summary.icon_rect.x = cell.x;
        for (_, _, _, rect) in &mut summary.parts {
            let inset = if rect.x > origin_x {
                (rect.x - origin_x).min(168.)
            } else {
                0.
            };
            rect.x = cell.x + inset;
            rect.w = cell.w - inset;
        }
        for (label, style, _, rect) in &mut summary.parts {
            if state
                .preferences
                .weather_settings(widget)
                .location
                .is_none()
                && label == language.t("setWeatherLocation")
            {
                // Setup is an action, not expendable metadata: keep its full
                // translated label readable within the fixed widget width.
                style.size = style.size.min(28.);
                rect.h =
                    assets.lines(label, *style, rect.w) as f32 * style.size * style.line_height;
                summary.height = summary.height.max(rect.y + rect.h);
            } else {
                (*label, *style) = assets.fit_line(label, *style, rect.w, 24.);
            }
        }
        let controls = out.controls.len();
        weather_summary(out, state, assets, summary, cell.y, widget);
        if let Some(control) = out.controls.get_mut(controls) {
            control.rect.x = cell.x;
        }
        return;
    }
    if widget == HomeWidget::Forecast {
        forecast_widget(out, state, assets, now, cell);
        return;
    }
    if widget == HomeWidget::Notes {
        notes_widget(out, state, assets, cell);
        return;
    }
    if let Some(phrase) = state
        .greetings
        .current
        .as_ref()
        .filter(|_| state.preferences.greeting_style.headlines())
    {
        rude_greeting(out, state, assets, phrase, cell, now);
        return;
    }
    // Keep the original typography within the wider 4×1 footprint,
    // fitting long translations rather than clipping the widget.
    let label = language.greeting(now.hour(), &state.preferences.greeting_name);
    let style = assets.fit_text(&label, text(90.4, 500, -0.065).leading(1.05), cell.w);
    let height = style.size * style.line_height;
    let date_band = if state.preferences.show_date {
        32.8
    } else {
        0.
    };
    let top = cell.y + (cell.h - date_band - height) / 2.;
    if state.preferences.show_date {
        let date = state.preferences.date_format.format(language, now);
        let (date, date_style) = assets.fit_line(&date, text(18.4, 600, 0.12), cell.w, 14.);
        out.text(
            date,
            Rect::new(cell.x, top, cell.w, 24.),
            date_style,
            c(0xf5f5f5, 0.72),
            false,
        );
    }
    out.text(
        label,
        Rect::new(cell.x, top + date_band, cell.w, height),
        style,
        WHITE,
        false,
    );
}

/// Tonal style: rows and pills become fully round, larger panels keep soft corners.
fn tonal_radius(rect: Rect, radius: f32) -> f32 {
    if rect.h <= 100. {
        rect.h / 2.
    } else {
        radius.max(28.)
    }
}

/// Interpolate two colours.
fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Words left to right; highlighted ones take the accent, letter by letter for a gradient.
#[allow(clippy::too_many_arguments)]
fn highlighted_line(
    out: &mut Scene,
    assets: &Assets,
    line: &str,
    origin: (f32, f32),
    height: f32,
    style: TextStyle,
    plain: Color,
    accent: (Color, Color),
    highlight: impl Fn(&str) -> bool,
) {
    let (mut x, y) = origin;
    let words: Vec<&str> = line.split(' ').collect();
    // Own lines may mark **bold** and *accent* words; a mark can span several words.
    let (mut bold, mut marked) = (false, false);
    for (index, raw) in words.iter().enumerate() {
        let mut word = *raw;
        let (mut bold_here, mut marked_here) = (bold, marked);
        if let Some(rest) = word.strip_prefix("**") {
            word = rest;
            bold_here = true;
            bold = true;
        } else if let Some(rest) = word.strip_prefix('*') {
            word = rest;
            marked_here = true;
            marked = true;
        }
        let trailing = word.len() - word.trim_end_matches(|ch: char| ch.is_ascii_punctuation() && ch != '*').len();
        let (core, tail) = word.split_at(word.len() - trailing);
        let core = if let Some(rest) = core.strip_suffix("**") {
            bold = false;
            rest
        } else if let Some(rest) = core.strip_suffix('*') {
            marked = false;
            rest
        } else {
            core
        };
        let word = format!("{core}{tail}");
        let word = word.as_str();
        let style = if bold_here {
            TextStyle {
                weight: (style.weight + 200).min(900),
                ..style
            }
        } else {
            style
        };
        let piece = if index + 1 == words.len() {
            word.to_owned()
        } else {
            format!("{word} ")
        };
        let width = assets.width(&piece, style);
        if marked_here || highlight(word) {
            if accent.0 == accent.1 {
                out.text(
                    piece,
                    Rect::new(x, y, width + 8., height),
                    style,
                    accent.0,
                    false,
                );
            } else {
                let letters = word.chars().count().max(2) as f32 - 1.;
                let mut cx = x;
                for (i, ch) in piece.chars().enumerate() {
                    let glyph = ch.to_string();
                    let w = assets.width(&glyph, style);
                    if !ch.is_whitespace() {
                        let t = (i as f32 / letters).min(1.);
                        out.text(
                            glyph,
                            Rect::new(cx, y, w + 30., height),
                            style,
                            mix(accent.0, accent.1, t),
                            false,
                        );
                    }
                    cx += w;
                }
            }
        } else {
            out.text(
                piece,
                Rect::new(x, y, width + 8., height),
                style,
                plain,
                false,
            );
        }
        x += width;
    }
}

/// The Rude style: a weather headline with a subtitle, in the 4×1 greeting footprint.
/// Widgets › Forecast: its size, and the weather settings it follows.
fn forecast_settings(out: &mut Scene, state: &State, assets: &Assets) {
    use crate::state::{FORECAST_HEIGHT_ROW, FORECAST_WEATHER_ROW, FORECAST_WIDTH_ROW};
    let language = state.preferences.language;
    let preferences = &state.preferences;
    let rows = [
        (
            Target::Setting(FORECAST_WIDTH_ROW),
            "notesWidth",
            Some(preferences.forecast_width.to_string()),
            None,
            false,
        ),
        (
            Target::Setting(FORECAST_HEIGHT_ROW),
            "notesHeight",
            Some(preferences.forecast_height.to_string()),
            Some(language.t("notesSizeHint")),
            false,
        ),
        (
            Target::Setting(FORECAST_WEATHER_ROW),
            "forecastWeather",
            None,
            Some(language.t("forecastWeatherHint")),
            true,
        ),
    ];
    let mut y = 164.8 - state.scroll;
    for (target, title, value, description, chevron) in rows {
        let height = if description.is_some() { 90.7 } else { 72. };
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(640., y, 1120., height),
                title: language.t(title),
                icon: None,
                value: value.as_deref(),
                description,
                selected: false,
                chevron,
            },
        );
        y += height + 12.;
    }
}

/// Widgets › Notes: size, how many notes, text size, the notes (OK deletes) and the link.
fn notes_settings(out: &mut Scene, state: &State, assets: &Assets) {
    use crate::state::{
        NOTES_ALL_ROW, NOTES_HEIGHT_ROW, NOTES_LINK_ROW, NOTES_TEXT_ROW, NOTES_WIDTH_ROW,
    };
    let language = state.preferences.language;
    let preferences = &state.preferences;
    let text_size = ["notesTextAuto", "textSmall", "textMedium", "textLarge"]
        [usize::from(preferences.notes_text.min(3))];
    let rows: Vec<(Target, &str, Option<String>, Option<&str>, bool)> = vec![
        (
            Target::Setting(NOTES_WIDTH_ROW),
            "notesWidth",
            Some(preferences.notes_width.to_string()),
            None,
            false,
        ),
        (
            Target::Setting(NOTES_HEIGHT_ROW),
            "notesHeight",
            Some(preferences.notes_height.to_string()),
            Some(language.t("notesSizeHint")),
            false,
        ),
        (
            Target::Setting(NOTES_ALL_ROW),
            "notesShow",
            Some(
                language
                    .t(if preferences.notes_all { "notesAll" } else { "notesNewest" })
                    .to_owned(),
            ),
            None,
            false,
        ),
        (
            Target::Setting(NOTES_TEXT_ROW),
            "notesText",
            Some(language.t(text_size).to_owned()),
            None,
            false,
        ),
        (
            Target::Setting(crate::state::NOTES_ALIGN_ROW),
            "notesAlign",
            Some(language.t(if preferences.notes_right { "alignRight" } else { "alignLeft" }).to_owned()),
            None,
            false,
        ),
        (
            Target::Setting(crate::state::COLOR_EMOJI_ROW),
            "colorEmoji",
            Some(language.t(if preferences.color_emoji { "stateOn" } else { "stateOff" }).to_owned()),
            Some(language.t("colorEmojiHint")),
            false,
        ),
        (
            Target::Setting(NOTES_LINK_ROW),
            "phoneLink",
            Some(language.t(if preferences.phone_link { "stateOn" } else { "stateOff" }).to_owned()),
            Some(language.t("notesLinkHint")),
            true,
        ),
    ];
    let mut y = 164.8 - state.scroll;
    for (target, title, value, description, chevron) in rows {
        let height = if description.is_some() { 90.7 } else { 72. };
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(640., y, 1120., height),
                title: language.t(title),
                icon: None,
                value: value.as_deref(),
                description,
                selected: false,
                chevron,
            },
        );
        y += height + 12.;
    }
    y += 28.;
    out.text(
        language.t(if state.phone.notes.is_empty() { "notesNone" } else { "notes" }),
        Rect::new(652., y, 1000., 30.),
        text(22., 650, -0.01),
        c(0xf5f5f5, 0.8),
        false,
    );
    y += 44.;
    for (index, note) in state.phone.shown().into_iter().enumerate() {
        let title = shorten(note.text.lines().next().unwrap_or_default());
        row(
            out,
            state,
            assets,
            Row {
                target: Target::Note(index),
                rect: Rect::new(640., y, 1120., 90.7),
                title: &title,
                icon: note.from_home_assistant().then_some("alert"),
                value: None,
                description: Some(language.t(if note.pinned {
                    "notePinnedHint"
                } else {
                    "noteHint"
                })),
                selected: false,
                chevron: false,
            },
        );
        y += 90.7 + 12.;
    }
}

/// Notes from the phone: kept-on-screen ones first, then the newest. All that fit, or the newest
/// only; the rest is counted.
fn notes_widget(out: &mut Scene, state: &State, assets: &Assets, cell: Rect) {
    let notes = state.phone.shown();
    if notes.is_empty() {
        return;
    }
    let language = state.preferences.language;
    // No box or icon of its own: just the text, emoji included, framed by the widget style.
    let width = cell.w;
    let fixed = match state.preferences.notes_text {
        1 => Some(22.),
        2 => Some(30.),
        3 => Some(40.),
        _ => None,
    };
    let shown = if state.preferences.notes_all { notes.len() } else { 1 };
    // Against the left side of the box, or the right (Widgets › Notes › Alignment).
    let right = state.preferences.notes_right;
    let mut y = cell.y;
    let mut drawn = 0;
    for note in notes.iter().take(shown) {
        let room = cell.y + cell.h - y - if notes.len() > drawn + 1 { 28. } else { 0. };
        let mut style = text(fixed.unwrap_or(30.), 550, -0.02).leading(1.2);
        if right {
            style = style.right();
        }
        let lines = |style: TextStyle| assets.lines(&note.text, style, width) as f32;
        if fixed.is_none() {
            while lines(style) * style.size * style.line_height > room && style.size > 18. {
                style.size -= 2.;
            }
        }
        let height = (lines(style) * style.size * style.line_height).min(room);
        if height < style.size * style.line_height {
            break;
        }
        // One line: only as wide as the text, so a card around it fits the note.
        let text_width = if lines(style) <= 1. {
            (assets.width(&note.text, style) + 8.).min(width)
        } else {
            width
        };
        let x = if right { cell.x + width - text_width } else { cell.x };
        out.text(
            note.text.clone(),
            Rect::new(x, y, text_width, height),
            style,
            WHITE,
            false,
        );
        y += height + 14.;
        drawn += 1;
    }
    let more = notes.len() - drawn;
    if more > 0 {
        let style = if right { text(17., 500, 0.).right() } else { text(17., 500, 0.) };
        out.text(
            language.t("notesMore").replace("{count}", &more.to_string()),
            Rect::new(
                if right { cell.x + cell.w - 400. } else { cell.x },
                (y - 8.).min(cell.y + cell.h - 22.),
                400.,
                22.,
            ),
            style,
            c(0xf5f5f5, 0.6),
            false,
        );
    }
}

/// Five days for the main weather location: weekday, sky, highest and lowest temperature and
/// the strongest wind in m/s.
fn forecast_widget(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    now: OffsetDateTime,
    cell: Rect,
) {
    let language = state.preferences.language;
    let config = state.preferences.weather_settings(HomeWidget::Weather);
    let days = config
        .location
        .as_ref()
        .and_then(|place| {
            state
                .weather
                .cache
                .as_ref()
                .filter(|cache| cache.key == place.key())
        })
        .map(|cache| cache.days.as_slice())
        .unwrap_or_default();
    if days.is_empty() {
        let key = if config.location.is_none() {
            "setWeatherLocation"
        } else {
            "loadingWeather"
        };
        let (label, style) = assets.fit_line(language.t(key), text(24., 500, 0.), cell.w, 16.);
        out.text(
            label,
            Rect::new(cell.x, cell.y + (cell.h - 30.) / 2., cell.w, 30.),
            style,
            c(0xf5f5f5, 0.72),
            false,
        );
        return;
    }
    const NAMES: [&str; 7] = [
        "weekdayMon",
        "weekdayTue",
        "weekdayWed",
        "weekdayThu",
        "weekdayFri",
        "weekdaySat",
        "weekdaySun",
    ];
    let today = now.weekday().number_days_from_monday() as usize;
    // As many days as fit the widget's width (a day needs about 180 px), up to five.
    let count = ((cell.w / 180.) as usize).clamp(1, 5).min(days.len());
    let width = cell.w / count as f32;
    // Taller widgets keep the row in their middle.
    let cell = Rect::new(cell.x, cell.y + ((cell.h - 110.) / 2.).max(0.), cell.w, 110.);
    for (index, day) in days.iter().take(count).enumerate() {
        let x = cell.x + index as f32 * width;
        let name = if index == 0 {
            language.t("today")
        } else {
            language.t(NAMES[(today + index) % 7])
        };
        out.text(
            name,
            Rect::new(x, cell.y + 6., width - 12., 26.),
            text(20., 600, 0.04),
            c(0xf5f5f5, 0.72),
            false,
        );
        let reading = weather::Reading {
            temperature: day.max,
            code: day.code,
            is_day: true,
            wind_speed: day.wind,
            temperature_3h_ago: None,
        };
        paint_weather_icon(
            out,
            assets,
            config.visible_icon_style(),
            weather::condition(reading).icon,
            Rect::new(x, cell.y + 42., 48., 48.),
        );
        let high = weather::format_temperature(day.max, config.unit);
        let high_style = text(28., 600, -0.02);
        let high_width = assets.width(&high, high_style);
        out.text(
            high,
            Rect::new(x + 58., cell.y + 38., high_width + 4., 34.),
            high_style,
            WHITE,
            false,
        );
        out.text(
            weather::format_temperature(day.min, config.unit),
            Rect::new(x + 66. + high_width, cell.y + 44., 80., 28.),
            text(22., 500, 0.),
            c(0xf5f5f5, 0.6),
            false,
        );
        out.text(
            format!("{:.0} m/s", day.wind / 3.6),
            Rect::new(x + 58., cell.y + 78., width - 70., 26.),
            text(18., 500, 0.),
            c(0xf5f5f5, 0.6),
            false,
        );
    }
}

fn rude_greeting(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    phrase: &crate::greetings::Phrase,
    cell: Rect,
    now: OffsetDateTime,
) {
    let language = state.preferences.language;
    let fade = state
        .greetings
        .changed_at
        .map_or(1., |at| (at.elapsed().as_secs_f32() / 0.4).min(1.));
    let fade = if state.preferences.reduced_motion {
        1.
    } else {
        fade
    };
    let (a, b) = state
        .preferences
        .accent
        .headline_colors()
        .unwrap_or((phrase.category.accent(), phrase.category.accent()));
    let accent = (c(a, fade), c(b, fade));
    let title_style = assets.fit_text(&phrase.title.replace('*', ""), text(66., 600, -0.045).leading(1.05), cell.w);
    let title_h = title_style.size * title_style.line_height;
    let (subtitle, subtitle_style) = assets.fit_line(
        &phrase.subtitle,
        text(24., 500, -0.01).leading(1.3),
        cell.w,
        16.,
    );
    let subtitle_h = subtitle_style.size * subtitle_style.line_height;
    let date_band = if state.preferences.show_date {
        32.8
    } else {
        0.
    };
    // Show weather: the temperature and sky in one quiet line under the greeting.
    let weather_line = state
        .preferences
        .greeting_weather
        .then(|| {
            let place = state.preferences.weather_location.as_ref()?;
            let cache = state.weather.cache.as_ref().filter(|cache| cache.key == place.key())?;
            let unit = state.preferences.weather_settings(HomeWidget::Weather).unit;
            Some(format!(
                "{} · {}",
                crate::weather::format_temperature(cache.reading.temperature, unit),
                language.t(crate::weather::condition(cache.reading).key)
            ))
        })
        .flatten();
    let weather_band = if weather_line.is_some() { 36. } else { 0. };
    let total = date_band + title_h + subtitle_h + weather_band;
    let top = cell.y + (cell.h - total) / 2.;
    if state.preferences.show_date {
        let date = state.preferences.date_format.format(language, now);
        let (date, date_style) = assets.fit_line(&date, text(18.4, 600, 0.12), cell.w, 14.);
        out.text(
            date,
            Rect::new(cell.x, top, cell.w, 24.),
            date_style,
            c(0xf5f5f5, 0.72),
            false,
        );
    }
    let accent_word = crate::greetings::accent_word(&phrase.title);
    highlighted_line(
        out,
        assets,
        &phrase.title,
        (cell.x, top + date_band),
        title_h,
        title_style,
        c(0xffffff, fade),
        accent,
        |word| crate::greetings::is_swear(word) || accent_word == Some(word),
    );
    highlighted_line(
        out,
        assets,
        &subtitle,
        (cell.x, top + date_band + title_h),
        subtitle_h,
        subtitle_style,
        c(0xf5f5f8, 0.85 * fade),
        accent,
        crate::greetings::is_swear,
    );
    if let Some(line) = weather_line {
        let (line, style) = assets.fit_line(&line, text(20., 500, 0.), cell.w, 14.);
        out.text(
            line,
            Rect::new(cell.x, top + date_band + title_h + subtitle_h + 8., cell.w, 26.),
            style,
            c(0xf5f5f5, 0.72 * fade),
            false,
        );
    }
}

fn favorites_dock(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let dock_y = state.dock_y();
    let dock_height = FACE_HEIGHT;
    let apps = state.dock_apps();
    // While the first app list loads, one placeholder per saved favourite, where it will sit.
    let placeholders = if state.loading && state.inventory.apps.is_empty() {
        state.preferences.favorites.as_ref().map_or(6, |favorites| {
            favorites
                .iter()
                .filter(|id| !state.preferences.hidden.contains(id))
                .count()
                .max(1)
        })
    } else {
        0
    };
    let card = state.dock_viewport_for(apps.len().max(placeholders));
    let left = card.x + HOME_DOCK_PADDING;
    let scroll = if apps.len() > HOME_DOCK_SLOTS {
        state.home_scroll
    } else {
        0.
    };
    let inputs = state.dock_inputs();
    let extra = state.dock_inputs_width();
    let dock = Rect::new(card.x, dock_y - 24., card.w + extra, dock_height + 48.);
    // The card extends beyond the content viewport; clip only its scrolling contents.
    out.draw.push(Draw::Clip(None));
    out.shadow(dock, 40., 38., 12., 0.22);
    out.glass(dock, 40.);
    if placeholders > 0 {
        out.draw.push(Draw::Clip(Some(card)));
        for index in 0..placeholders {
            out.shape(
                Rect::new(
                    left + index as f32 * HOME_TILE_PITCH,
                    dock_y,
                    HOME_TILE_WIDTH,
                    FACE_HEIGHT,
                ),
                19.2,
                c(0xffffff, 0.06),
            );
        }
        out.draw.push(Draw::Clip(None));
    } else if apps.is_empty() {
        let error = state.error.is_some() && state.inventory.apps.is_empty();
        let favorite_hint = format!("Luma {} → {}", language.t("settings"), language.t("apps"));
        empty(
            out,
            state,
            assets,
            EmptyState {
                // Beside the inputs, not under them.
                rect: Rect::new(84., dock_y - 70., (card.x + card.w - 84.).min(1752.), 258.7),
                icon: if error { "alert" } else { "heart" },
                title: if error {
                    language.t("aLittleHelp")
                } else {
                    language.t("makeFavorites")
                },
                hint: if error {
                    state.error.as_deref().unwrap_or("")
                } else {
                    &favorite_hint
                },
                action: error.then_some(Target::Retry),
            },
        );
    }
    // The favourites scroll inside their glass card and slide under its edges.
    out.draw.push(Draw::Clip(Some(card)));
    let mut cards = Vec::new();
    for (index, app) in apps.iter().enumerate() {
        let start = out.draw.len();
        let focused = tile(
            out,
            state,
            assets,
            app,
            Rect::new(
                left + index as f32 * HOME_TILE_PITCH - scroll,
                dock_y,
                HOME_TILE_WIDTH,
                FACE_HEIGHT,
            ),
            Some(card),
        );
        cards.push((start, out.draw.len(), focused));
    }
    batch_cards(&mut out.draw, &cards);
    out.draw.push(Draw::Clip(None));
    if !inputs.is_empty() {
        // The divider sits midway between the last favorite and the first input tile.
        let x = card.x + card.w - HOME_DOCK_PADDING
            + (DOCK_DIVIDER + HOME_TILE_PITCH - HOME_TILE_WIDTH) / 2.;
        out.shape(
            Rect::new(x - 1., dock_y + 24., 2., FACE_HEIGHT - 48.),
            1.,
            c(0xffffff, 0.22),
        );
        for (index, input) in inputs.iter().enumerate() {
            let rect = Rect::new(
                x + DOCK_DIVIDER + index as f32 * HOME_TILE_PITCH,
                dock_y,
                HOME_TILE_WIDTH,
                FACE_HEIGHT,
            );
            input_tile(out, state, assets, input, rect);
        }
    }
    out.draw.push(Draw::Clip(Some(home_clip(state))));
}

/// Home's drawing area: the full width from the top of the screen down to the content's end,
/// so the greeting level with the clock and its shadow are never cut off.
fn home_clip(state: &State) -> Rect {
    let viewport = state.content_viewport();
    Rect::new(0., 0., 1920., viewport.y + viewport.h)
}

/// A switched-on input in the dock: its icon, its name and a green dot with the port.
fn input_tile(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    input: &crate::model::Input,
    rect: Rect,
) {
    let target = Target::Input(input.id.clone());
    let focused = state.focus == target;
    let theme = out.is_theme();
    if theme {
        out.theme_panels(&[rect], &[], focused);
    } else {
        out.shape(
            rect,
            19.2,
            c(
                if focused { 0xf3f3f3 } else { 0x1b2028 },
                if focused { 1. } else { 0.92 },
            ),
        );
        out.border(rect, 19.2, 1., c(0xffffff, 0.14));
    }
    if focused {
        out.ring(rect, out.corner(19.2));
    }
    let ink = if focused { out.focused_ink(0x242424) } else { WHITE };
    let icon = format!(
        "input-{}",
        state
            .preferences
            .input_icon(&input.id)
            .unwrap_or_else(|| input_icon(input, state.preferences.input_name(input)))
    );
    let icon_width = input_icon_width(&icon, 44.);
    out.icon(
        assets,
        &icon,
        Rect::new(
            rect.x + (rect.w - icon_width) / 2.,
            rect.y + 26.,
            icon_width,
            44.,
        ),
        ink,
    );
    let title = state.preferences.input_title(input);
    let (title, style) = assets.fit_line(title, text(24., 600, -0.02), rect.w - 32., 16.);
    let title_width = assets.width(&title, style);
    out.text(
        title,
        Rect::new(
            rect.x + (rect.w - title_width) / 2.,
            rect.y + 80.,
            title_width + 4.,
            30.,
        ),
        style,
        ink,
        false,
    );
    let port_style = text(16., 500, 0.);
    let port_width = assets.width(&input.port, port_style) + 16.;
    let port_x = rect.x + (rect.w - port_width) / 2.;
    out.shape(
        Rect::new(port_x, rect.y + 120., 8., 8.),
        4.,
        c(0x60e6a0, 1.),
    );
    out.text(
        input.port.clone(),
        Rect::new(port_x + 16., rect.y + 112., port_width, 22.),
        port_style,
        {
            let mut port = ink;
            port[3] = 0.7;
            port
        },
        false,
    );
    out.control(target, rect, false);
}

fn small_weather(out: &mut Scene, state: &State, assets: &Assets, cell: Rect, widget: HomeWidget) {
    let config = state.preferences.weather_settings(widget);
    if config.style == crate::model::WeatherStyle::OneLine
        && config
            .location
            .as_ref()
            .and_then(|place| state.widget_weather(widget).reading(place))
            .is_some()
    {
        let mut summary = weather_summary_layout(state, assets, widget);
        summary.icon_rect.x += cell.x - 84.;
        for (_, _, _, rect) in &mut summary.parts {
            rect.x += cell.x - 84.;
        }
        weather_summary(out, state, assets, summary, cell.y, widget);
        return;
    }
    let language = state.preferences.language;
    let config = state.preferences.weather_settings(widget);
    let weather = state.widget_weather(widget);
    let place = config.location.as_ref();
    let reading = place.and_then(|place| weather.reading(place));
    let label = reading.map_or_else(
        || {
            language
                .t(if place.is_none() {
                    "setWeatherLocation"
                } else if weather.loading {
                    "loadingWeather"
                } else {
                    "weatherUnavailable"
                })
                .to_owned()
        },
        |reading| weather::format_temperature(reading.temperature, config.unit),
    );
    let icon = reading.map_or("partly-cloudy", |reading| weather::condition(reading).icon);
    paint_weather_icon(
        out,
        assets,
        config.visible_icon_style(),
        icon,
        Rect::new(cell.x, cell.y, 48., 48.),
    );
    let inset = if config.visible_icon_style() == WeatherIconStyle::None {
        0.
    } else {
        60.
    };
    let (label, style) = if reading.is_some() {
        assets.fit_line(&label, text(48., 500, -0.025), cell.w - inset, 16.)
    } else {
        // Keep the complete setup/loading/error action, wrapping within its cell.
        let mut style = text(if config.small { 20. } else { 24. }, 500, -0.025).leading(1.2);
        while assets.lines(&label, style, cell.w - inset) > 2 && style.size > 14. {
            style.size -= 1.;
        }
        (label, style)
    };
    out.text(
        label,
        Rect::new(cell.x + inset, cell.y, cell.w - inset, 58.),
        style,
        WHITE,
        false,
    );
    let detail = if let Some(reading) = reading {
        let condition = language.t(weather::condition(reading).key);
        if config.show_location {
            place.map_or_else(
                || condition.to_owned(),
                |place| format!("{} · {condition}", place.name),
            )
        } else {
            condition.to_owned()
        }
    } else if config.show_location {
        place
            .map_or(language.t("weather"), |place| place.name.as_str())
            .to_owned()
    } else {
        language.t("weather").to_owned()
    };
    let (detail, style) = assets.fit_line(&detail, text(18., 450, 0.), cell.w, 14.);
    out.text(
        detail,
        Rect::new(cell.x, cell.y + 66., cell.w, 26.),
        style,
        c(0xf5f5f5, 0.78),
        false,
    );
    if weather.failed && reading.is_some() {
        let (label, style) =
            assets.fit_line(language.t("lastReading"), text(16., 400, 0.), cell.w, 14.);
        out.text(
            label,
            Rect::new(cell.x, cell.y + 96., cell.w, 24.),
            style,
            c(0xf5f5f5, 0.65),
            false,
        );
    }
    if place.is_none() {
        let target = if widget == HomeWidget::Weather {
            Target::WeatherConfigure
        } else {
            Target::ConfigureWidget(widget)
        };
        if state.focus == target && !state.pointer {
            out.border(cell.inset(-5.), 8.6, 2., WHITE);
        }
        out.control(target, cell, true);
    }
}

struct WeatherSummary {
    height: f32,
    width: f32,
    icon: String,
    icon_style: WeatherIconStyle,
    icon_rect: Rect,
    show_icon: bool,
    parts: Vec<(String, TextStyle, Color, Rect)>,
}
fn weather_summary_layout(state: &State, assets: &Assets, widget: HomeWidget) -> WeatherSummary {
    weather_summary_layout_for(
        state,
        assets,
        state.preferences.weather_settings(widget).style,
        false,
        widget,
    )
}

fn weather_summary_layout_for(
    state: &State,
    assets: &Assets,
    style: crate::model::WeatherStyle,
    preview: bool,
    widget: HomeWidget,
) -> WeatherSummary {
    use crate::model::WeatherStyle;
    let language = state.preferences.language;
    let config = state.preferences.weather_settings(widget);
    let weather = state.widget_weather(widget);
    // Settings previews are deliberately offline samples, even before a location is configured.
    let sample = weather::Location {
        name: "Vienna".into(),
        region: String::new(),
        country: String::new(),
        latitude: 48.2085,
        longitude: 16.3721,
    };
    let place = if preview {
        Some(&sample)
    } else {
        config.location.as_ref()
    };
    let reading = if preview {
        Some(weather::Reading {
            temperature: 14.2,
            code: 2,
            is_day: true,
            wind_speed: 0.,
            temperature_3h_ago: None,
        })
    } else {
        place.and_then(|place| weather.reading(place))
    };
    let mut parts = Vec::new();
    let mut add = |label: String, style: TextStyle, x: f32, y: f32, width: f32, opacity: f32| {
        let (label, style) = assets.fit_line(&label, style, width, 24.);
        let rect = Rect::new(
            x,
            y,
            assets.width(&label, style) + 2.,
            style.size * style.line_height,
        );
        parts.push((label, style, c(0xf5f5f5, opacity), rect));
    };
    let mut icon = "partly-cloudy".to_owned();
    if let Some(place) = place {
        add(
            place.name.clone(),
            text(30., 550, -0.02),
            84.,
            0.,
            860.,
            0.85,
        );
        if let Some(reading) = reading {
            let condition = weather::condition(reading);
            icon = condition.icon.to_owned();
            add(
                weather::format_temperature(reading.temperature, config.unit),
                text(112., 500, -0.055),
                252.,
                46.,
                680.,
                0.96,
            );
            add(
                if config.show_location {
                    format!("{} · {}", place.name, language.t(condition.key))
                } else {
                    language.t(condition.key).into()
                },
                text(28., 450, -0.02),
                252.,
                180.,
                760.,
                0.78,
            );
            if weather.failed && !preview {
                add(
                    language.t("lastReading").into(),
                    text(24., 400, 0.),
                    252.,
                    226.,
                    760.,
                    0.65,
                );
            }
        } else {
            add(
                if weather.loading {
                    language.t("loadingWeather")
                } else {
                    language.t("weatherUnavailable")
                }
                .into(),
                text(40., 500, -0.025),
                252.,
                86.,
                760.,
                0.85,
            );
        }
    } else {
        add(
            language.t("weather").into(),
            text(30., 550, -0.02),
            84.,
            0.,
            860.,
            0.85,
        );
        add(
            language.t("setWeatherLocation").into(),
            text(40., 500, -0.025),
            252.,
            86.,
            760.,
            0.92,
        );
    }
    let mut icon_rect = Rect::new(84., 64., 144., 144.);
    let mut height = 268.;
    if style == WeatherStyle::NoIcon
        || (style == WeatherStyle::Standard
            && config.visible_icon_style() == WeatherIconStyle::None)
    {
        for (_, _, _, rect) in parts.iter_mut().skip(1) {
            rect.x = 84.;
        }
    } else if style == WeatherStyle::Compact {
        icon_rect = Rect::new(84., 116., 32., 32.);
        if reading.is_some() {
            parts.remove(0);
            let temperature = &mut parts[0];
            temperature.1 = text(88., 500, -0.055);
            temperature.3 = Rect::new(
                84.,
                0.,
                assets.width(&temperature.0, temperature.1) + 2.,
                106.,
            );
            let condition = &mut parts[1];
            let (label, font) = assets.fit_line(&condition.0, text(26., 450, -0.02), 800., 24.);
            condition.0 = label;
            condition.1 = font;
            condition.3 = Rect::new(
                if config.visible_icon_style() == WeatherIconStyle::None {
                    84.
                } else {
                    128.
                },
                116.,
                assets.width(&condition.0, font) + 2.,
                36.,
            );
            if let Some((_, _, _, rect)) = parts.get_mut(2) {
                rect.x = 84.;
                rect.y = 168.;
            }
            height = if parts.len() > 2 { 212. } else { 164. };
        } else {
            icon_rect.y = 90.;
            if let Some((_, _, _, rect)) = parts.get_mut(1) {
                rect.x = 128.;
            }
            height = 168.;
        }
    }
    // Readings share one city/condition line in every style. Without a reading,
    // keep the city header only when location names are enabled.
    if (reading.is_some() || !config.show_location)
        && place.is_some()
        && !(style == WeatherStyle::Compact && reading.is_some())
    {
        parts.remove(0);
        let offset = if reading.is_some() { 46. } else { 64. };
        for (_, _, _, rect) in &mut parts {
            rect.y -= offset;
        }
        icon_rect.y -= offset;
        height -= offset;
    }
    if style == WeatherStyle::OneLine && reading.is_some() {
        let width = if preview {
            1000.
        } else {
            configured_widget_rect(state, widget, state.preferences.widget_position(widget)).w
        };
        let small = !preview && config.small;
        let icon_size = if small { 24. } else { 32. };
        let temperature_x = if config.visible_icon_style() == WeatherIconStyle::None {
            84.
        } else {
            84. + icon_size + 12.
        };
        icon_rect = Rect::new(84., 0., icon_size, icon_size);
        let gap = if small { 8. } else { 12. };
        let mut font = text(if small { 18. } else { 26. }, 450, -0.02);
        let available = width - (temperature_x - 84.) - gap;
        while font.size > 14.
            && assets.width(&parts[0].0, font) + assets.width(&parts[1].0, font) + 4. > available
        {
            font.size -= 1.;
        }
        let temperature = &mut parts[0];
        temperature.1 = font;
        temperature.2 = c(0xf5f5f5, 0.78);
        temperature.3 = Rect::new(
            temperature_x,
            0.,
            assets.width(&temperature.0, font) + 2.,
            36.,
        );
        let detail_x = temperature.3.x + temperature.3.w + gap;
        let condition = &mut parts[1];
        let (label, font) = assets.fit_line(
            &condition.0,
            font,
            (width - (detail_x - 84.)).max(24.),
            font.size,
        );
        condition.0 = label;
        condition.1 = font;
        condition.3 = Rect::new(detail_x, 0., assets.width(&condition.0, font) + 2., 36.);
        if let Some((label, font, _, rect)) = parts.get_mut(2) {
            (*label, *font) = assets.fit_line(label, *font, width - (temperature_x - 84.), 14.);
            rect.x = temperature_x;
            rect.y = 48.;
            rect.w = assets.width(label, *font) + 2.;
        }
        height = if parts.len() > 2 { 84. } else { 36. };
    }
    let right = parts
        .iter()
        .map(|(_, _, _, rect)| rect.x + rect.w)
        .fold(228., f32::max);
    WeatherSummary {
        height,
        width: right - 84.,
        icon,
        icon_style: config.visible_icon_style(),
        icon_rect,
        show_icon: style != WeatherStyle::NoIcon
            && config.visible_icon_style() != WeatherIconStyle::None,
        parts,
    }
}

fn paint_weather_icon(
    out: &mut Scene,
    assets: &Assets,
    style: WeatherIconStyle,
    condition: &str,
    rect: Rect,
) {
    if style == WeatherIconStyle::None {
        return;
    }
    let path = assets.path(style.asset(condition));
    if style.monochrome() {
        out.draw
            .push(Draw::TintedImage(path, rect, 0., true, WHITE));
    } else {
        out.image(path, rect, 0., true);
    }
}

fn paint_weather_summary(
    out: &mut Scene,
    assets: &Assets,
    summary: &WeatherSummary,
    x: f32,
    y: f32,
    scale: f32,
) {
    let transform = |rect: Rect| {
        Rect::new(
            x + rect.x * scale,
            y + rect.y * scale,
            rect.w * scale,
            rect.h * scale,
        )
    };
    if summary.show_icon {
        paint_weather_icon(
            out,
            assets,
            summary.icon_style,
            &summary.icon,
            transform(summary.icon_rect),
        );
    }
    for (label, style, color, rect) in &summary.parts {
        let mut style = *style;
        style.size *= scale;
        out.text(label.clone(), transform(*rect), style, *color, false);
    }
}
fn weather_summary(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    summary: WeatherSummary,
    y: f32,
    widget: HomeWidget,
) {
    let label_focus = summary.parts.last().map(|(_, style, _, rect)| {
        // The label's layout line box includes leading above and below the
        // text. Keep the focus ring snug to the label rather than the whole
        // weather row, which also contains the location icon.
        let leading = style.size * (style.line_height - 1.).max(0.);
        Rect::new(
            rect.x,
            y + rect.y + leading / 2.,
            rect.w,
            (rect.h - leading).max(style.size),
        )
    });
    paint_weather_summary(out, assets, &summary, 0., y, 1.);
    if state
        .preferences
        .weather_settings(widget)
        .location
        .is_none()
    {
        let rect = Rect::new(84., y, summary.width, summary.height);
        let target = if widget == HomeWidget::Weather {
            Target::WeatherConfigure
        } else {
            Target::ConfigureWidget(widget)
        };
        if state.focus == target
            && !state.pointer
            && let Some(label) = label_focus
        {
            out.border(label.inset(-5.), 8.6, 2., c(0xf0f0f0, 0.95));
        }
        out.control(target, rect, true);
    }
}

fn library(out: &mut Scene, state: &State, assets: &Assets, now: OffsetDateTime) {
    if state.drawer_visibility < 1. {
        let controls = out.controls.len();
        home_widgets(out, state, assets, now);
        out.controls.truncate(controls);
    }
    let start = out.draw.len();
    library_grid(out, state, assets);
    if state.preferences.app_drawer_style == crate::model::AppDrawerStyle::Minimal {
        out.fade(start, state.drawer_content_alpha(), 1.);
    }
    // The scrolling grid continues underneath the floating glass and pinned cards.
    favorites_dock(out, state, assets);
}

fn library_grid(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let s = state.scroll;
    let apps = state.drawer_apps();
    if apps.is_empty() && state.dock_apps().is_empty() {
        let title = if state.loading {
            language.t("findingApps")
        } else {
            language.t("roomForNew")
        };
        let hint = state.error.clone().unwrap_or_default();
        empty(
            out,
            state,
            assets,
            EmptyState {
                rect: Rect::new(84., state.drawer_grid_top() + 8. - s, 1752., 304.),
                icon: "grid",
                title,
                hint: &hint,
                action: state.error.as_ref().map(|_| Target::Retry),
            },
        );
    }
    out.draw.push(Draw::Clip(Some(state.apps_viewport())));
    if state.page == Page::Apps {
        // The last visible row fades out at the edge: a sign that more apps follow below.
        let view = state.apps_viewport();
        let bottom = view.y + view.h;
        out.draw.push(Draw::EdgeFade(Some([view.y - 2., view.y - 1., bottom - 90., bottom])));
    }
    // Show just 24px of the next row on tvOS Home. Ease the extra inset away
    // with the dock lift so the fully opened grid keeps its existing geometry.
    let peek_offset = if state.preferences.app_drawer_style == crate::model::AppDrawerStyle::Tvos {
        9.6 * (1. - state.drawer_progress())
    } else {
        0.
    };
    let offset = state.dock_y() - 164.8 + peek_offset;
    let mut y = state.drawer_grid_top();
    // A settled Home only needs the first preview row, not offscreen app artwork.
    let rows = if state.page == Page::Home && state.drawer_visibility == 0. {
        1
    } else {
        usize::MAX
    };
    // Connected inputs come first in the grid, then the apps.
    let inputs = state.drawer_inputs();
    let mut items: Vec<Result<&crate::model::Input, &crate::model::App>> =
        inputs.into_iter().map(Ok).collect();
    items.extend(apps.iter().copied().map(Err));
    let mut cards = Vec::new();
    let mut input_tiles = Vec::new();
    for row in items.chunks(APPS_COLUMNS).take(rows) {
        let row_height = FACE_HEIGHT;
        for (column, item) in row.iter().enumerate() {
            let app = match item {
                Ok(input) => {
                    let rect = Rect::new(
                        84. + column as f32 * GRID_PITCH,
                        y - s + offset,
                        270.,
                        FACE_HEIGHT,
                    );
                    input_tiles.push((*input, rect, y - s));
                    continue;
                }
                Err(app) => *app,
            };
            let start = out.draw.len();
            let focused = tile(
                out,
                state,
                assets,
                app,
                Rect::new(
                    84. + column as f32 * GRID_PITCH,
                    y - s + offset,
                    270.,
                    FACE_HEIGHT,
                ),
                None,
            );
            cards.push((start, out.draw.len(), focused));
            // Reveal/scroll against the final layout, not the moving presentation.
            if let Some(control) = out.controls.last_mut() {
                control.rect.y = y - s;
            }
        }
        y += row_height
            + if state.preferences.show_drawer_app_names {
                64.
            } else {
                38.4
            };
    }
    batch_cards(&mut out.draw, &cards);
    for (input, rect, layout_y) in input_tiles {
        input_tile(out, state, assets, input, rect);
        if let Some(control) = out.controls.last_mut() {
            control.rect.y = layout_y;
        }
    }
    out.draw.push(Draw::EdgeFade(None));
    out.draw.push(Draw::Clip(None));
    if state.page == Page::Apps && state.drawer_visibility >= 1. {
        drawer_scroll_bar(out, state);
    }
}

/// The app drawer's scroll bar: always shown while there are more apps above or below.
fn drawer_scroll_bar(out: &mut Scene, state: &State) {
    let (_, _, max) = state.scroll_range(&out.controls);
    if max < 1. {
        return;
    }
    let view = state.apps_viewport();
    let top = state.drawer_grid_top();
    let height = view.y + view.h - top;
    if height <= 0. {
        return;
    }
    let thumb = (height * height / (height + max)).max(64.);
    let y = top + (height - thumb) * (state.scroll / max).clamp(0., 1.);
    let x = 1920. - 30.;
    out.draw.push(Draw::Shape(Rect::new(x, top, 6., height), 3., 0., c(0xffffff, 0.12)));
    out.draw.push(Draw::Shape(Rect::new(x, y, 6., thumb), 3., 0., c(0xffffff, 0.6)));
}

/// The existing System status card owns the only update action.
fn update_value(state: &State) -> String {
    use crate::update::{InstallStatus, Status};
    let language = state.preferences.language;
    match &state.update {
        InstallStatus::Idle => {
            if let Some(version) = &state.available_update {
                language.format("installUpdate", &[("version", version)])
            } else {
                language
                    .t(if state.update_status == Status::Checking {
                        "checkingUpdates"
                    } else {
                        "checkAgain"
                    })
                    .to_owned()
            }
        }
        InstallStatus::Downloading(percent) => {
            language.format("updateDownloading", &[("percent", &percent.to_string())])
        }
        InstallStatus::Installing(_) => language.t("updateInstalling").to_owned(),
        InstallStatus::Failed(_) => language.t("updateFailed").to_owned(),
    }
}

struct Row<'a> {
    target: Target,
    rect: Rect,
    title: &'a str,
    icon: Option<&'a str>,
    value: Option<&'a str>,
    description: Option<&'a str>,
    selected: bool,
    chevron: bool,
}
/// The gradient: on, subtle (uploaded photos only) or off.
fn gradient_value(preferences: &crate::model::Preferences) -> &'static str {
    match (
        preferences.wallpaper_gradient,
        preferences.subtle_photo_gradient,
    ) {
        (false, _) => "stateOff",
        (true, true) if preferences.gradient_medium => "gradientMedium",
        (true, true) => "gradientSubtle",
        (true, false) => "gradientStrong",
    }
}

fn source_value_width(assets: &Assets, language: Language) -> f32 {
    crate::model::WallpaperSource::ALL
        .into_iter()
        .map(|source| assets.width(language.t(source.label_key()), text(18.4, 450, 0.)))
        .fold(0., f32::max)
        .ceil()
}

fn rotation_key(preferences: &crate::model::Preferences) -> &'static str {
    match (
        preferences.wallpaper_random_start,
        preferences.wallpaper_cycle,
    ) {
        (_, true) => "rotationQuarter",
        (true, false) => "rotationStart",
        (false, false) => "stateOff",
    }
}

fn megabytes(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / f64::from(1u32 << 30))
    } else {
        format!(
            "{:.0} MB",
            (bytes as f64 / f64::from(1u32 << 20)).max(if bytes > 0 { 1. } else { 0. })
        )
    }
}

/// Above the gallery, on glass: storage, how the current background arrived, and the NAS
/// state. Returns the panel's height.
fn background_info(out: &mut Scene, state: &State, y: f32) -> f32 {
    let language = state.preferences.language;
    let mut lines = Vec::new();
    if let Some((used, free)) = state.wallpaper_storage {
        let used = language.format(
            "storageUsed",
            &[
                ("size", &megabytes(used)),
                ("count", &state.wallpapers.len().to_string()),
            ],
        );
        lines.push(match free {
            Some(free) => format!(
                "{used} · {}",
                language.format("storageFree", &[("size", &megabytes(free))])
            ),
            None => used,
        });
    }
    if let Some((source, ms, name)) = &state.wallpaper_load {
        let time = if *ms >= 1000 {
            format!("{:.1} s", *ms as f64 / 1000.)
        } else {
            format!("{ms} ms")
        };
        let source = language.t(if *source == "NAS" {
            "sourceNas"
        } else {
            "sourceTv"
        });
        let detail = if name.is_empty() {
            format!("{source} · {time}")
        } else {
            format!("{source} · {name} · {time}")
        };
        lines.push(language.format("lastBackground", &[("detail", &detail)]));
    } else if state.nas_busy {
        lines.push(language.t("nasLoading").to_owned());
    }
    if state.nas_refreshing {
        lines.push(language.t("nasRefreshing").to_owned());
    } else {
        lines.extend(nas_status_lines(state));
    }
    if state.preferences.webdav.configured() && !state.nas_kept.is_empty() {
        lines.push(language.format("nasKept", &[("count", &state.nas_kept.len().to_string())]));
    }
    if let Some(error) = &state.nas_error {
        lines.push(format!("{}: {error}", language.t("sourceNas")));
    }
    if lines.is_empty() {
        return 0.;
    }
    let height = 40. + lines.len() as f32 * 30. - 4.;
    settings_surface(out, Rect::new(640., y, 1120., height), 20.);
    for (index, line) in lines.into_iter().enumerate() {
        out.text(
            line,
            Rect::new(664.2, y + 20. + index as f32 * 30., 1072., 26.),
            text(17., 450, 0.),
            c(0xf5f5f5, 0.78),
            false,
        );
    }
    height
}

/// What the NAS folder holds and what rotation uses from it.
fn nas_status_lines(state: &State) -> Vec<String> {
    let language = state.preferences.language;
    if !state.preferences.webdav.configured() {
        return vec![language.t("nasNotSetUp").to_owned()];
    }
    match &state.nas_catalog {
        None => vec![language.t("nasChecking").to_owned()],
        Some(Err(error)) => vec![format!("{}: {error}", language.t("sourceNas"))],
        Some(Ok(catalog)) => {
            let mut summary = language.format(
                "nasSummary",
                &[
                    ("count", &catalog.pictures.len().to_string()),
                    ("others", &catalog.others.to_string()),
                    ("folders", &(catalog.folders.len() + 1).to_string()),
                ],
            );
            if catalog.partial {
                summary = format!("{summary} · {}", language.t("nasPartial"));
            }
            let selection = &state.preferences.nas_selection;
            let chosen = if selection.is_empty() {
                language.t("nasAllChosen").to_owned()
            } else {
                language.format(
                    "nasChosen",
                    &[("count", &catalog.chosen(selection).len().to_string())],
                )
            };
            vec![summary, chosen]
        }
    }
}

/// Settings › Backgrounds › NAS pictures: buttons, where you are, and a grid of folders and
/// pictures with previews. Only rows near the viewport are drawn.
fn nas_browser(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let s = state.scroll;
    let folder = state.nas_folder().unwrap_or_default();
    let all = state.preferences.nas_all_pictures;
    let selection = &state.preferences.nas_selection;
    let label = text(20.8, 550, -0.02);
    let view_label = language.t("nasView");
    let view_width =
        (assets.width(view_label, label) + nas_view_value_width(assets, language) + 111.6)
            .ceil()
            .min(420.);
    row(
        out,
        state,
        assets,
        Row {
            target: Target::NasView,
            rect: Rect::new(640., 164.8 - s, view_width, 64.),
            title: view_label,
            icon: Some("grid"),
            value: Some(language.t(if all { "nasViewAll" } else { "nasViewFolders" })),
            description: None,
            selected: false,
            chevron: false,
        },
    );
    let use_key = if all || folder.is_empty() {
        if selection.is_empty() {
            "nasAllUsed"
        } else {
            "nasUseAll"
        }
    } else if state.nas_chosen(folder) {
        "nasFolderUsed"
    } else {
        "nasUseFolder"
    };
    let use_label = language.t(use_key);
    let use_width = (assets.width(use_label, label) + 88.).ceil().min(420.);
    row(
        out,
        state,
        assets,
        Row {
            target: Target::NasUseFolder,
            rect: Rect::new(660. + view_width, 164.8 - s, use_width, 64.),
            title: use_label,
            icon: Some("check"),
            value: None,
            description: None,
            selected: false,
            chevron: false,
        },
    );
    let clear_label = language.t("nasClear");
    let clear_width = (assets.width(clear_label, label) + 88.).ceil().min(320.);
    row(
        out,
        state,
        assets,
        Row {
            target: Target::NasClear,
            rect: Rect::new(680. + view_width + use_width, 164.8 - s, clear_width, 64.),
            title: clear_label,
            icon: Some("circle-minus"),
            value: None,
            description: None,
            selected: false,
            chevron: false,
        },
    );
    // Where you are, then what rotation uses.
    let place = if all {
        language.t("nasViewAll").to_owned()
    } else {
        std::iter::once("NAS")
            .chain(folder.split('/').filter(|part| !part.is_empty()))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    let mut lines = vec![place];
    lines.extend(nas_status_lines(state));
    lines.push(language.t("nasBrowseHint").to_owned());
    for (index, line) in lines.iter().enumerate() {
        out.text(
            line.as_str(),
            Rect::new(644., 252.8 + index as f32 * 28. - s, 1110., 26.),
            text(17., 450, 0.),
            c(0xf5f5f5, if index == 0 { 0.86 } else { 0.62 }),
            false,
        );
    }
    let top = 252.8 + lines.len() as f32 * 28. + 20.;
    let items = state.nas_items();
    if items.is_empty() {
        if matches!(state.nas_catalog, Some(Ok(_))) {
            out.text(
                language.t("nasEmptyFolder"),
                Rect::new(644., top - s, 1110., 26.),
                text(17., 450, 0.),
                c(0xf5f5f5, 0.62),
                false,
            );
        }
        return;
    }
    let pitch = 226.5;
    let first = ((s - top - 300.) / pitch).floor().max(0.) as usize * 3;
    let last = (((s + 1080. - top) / pitch).ceil().max(0.) as usize + 2) * 3;
    for (index, (path, is_folder)) in items.iter().enumerate().take(last).skip(first) {
        let rect = Rect::new(
            640. + (index % 3) as f32 * 380.,
            top + (index / 3) as f32 * pitch - s,
            360.,
            202.5,
        );
        out.shadow(rect, 16., 15., 3., 0.13);
        let preview = (!is_folder).then(|| state.nas_previews.get(path)).flatten();
        if let Some(file) = preview {
            out.image(file.clone(), rect, 16., false);
        } else {
            out.shape(rect, 16., c(0x2a3034, 1.));
            out.icon(
                assets,
                if *is_folder { "folder" } else { "image" },
                Rect::new(rect.x + 156., rect.y + 52., 48., 48.),
                c(0xe4e4e4, if *is_folder { 0.8 } else { 0.4 }),
            );
        }
        // The name on a dark band at the bottom.
        let band = Rect::new(rect.x, rect.y + rect.h - 44., rect.w, 44.);
        out.shape(band, 0., c(0x0c0f12, 0.55));
        let shown = if all {
            path.as_str()
        } else {
            crate::webdav::name(path)
        };
        out.text(
            shown,
            Rect::new(band.x + 14., band.y + 10., band.w - 56., 24.),
            text(16., 500, 0.),
            c(0xffffff, 0.9),
            false,
        );
        out.border(rect, 16., 1., c(0xffffff, 0.086));
        if state.nas_chosen(path) {
            out.border(rect.inset(-2.), 18., 2., c(0xdedede, 1.));
            let check = Rect::new(rect.x + rect.w - 32., rect.y + 10., 21.6, 21.6);
            out.shape(check, 10.8, c(0xf3f3f3, 1.));
            out.icon(assets, "check", check.inset(3.6), c(0x333333, 1.));
        }
        if state.focus == Target::NasItem(index) {
            out.ring(rect, 16.);
        }
        out.control(Target::NasItem(index), rect, true);
    }
}

fn nas_view_value_width(assets: &Assets, language: Language) -> f32 {
    ["nasViewFolders", "nasViewAll"]
        .into_iter()
        .map(|key| assets.width(language.t(key), text(18.4, 450, 0.)))
        .fold(0., f32::max)
        .ceil()
}

fn gradient_value_width(assets: &Assets, language: Language) -> f32 {
    ["stateOn", "gradientSubtle", "stateOff"]
        .into_iter()
        .map(|key| assets.width(language.t(key), text(18.4, 450, 0.)))
        .fold(0., f32::max)
        .ceil()
}

fn fit_value_width(assets: &Assets, language: Language) -> f32 {
    crate::model::WallpaperFit::ALL
        .into_iter()
        .map(|fit| assets.width(language.t(fit.label_key()), text(18.4, 450, 0.)))
        .fold(0., f32::max)
        .ceil()
}

fn rotation_value_width(assets: &Assets, language: Language) -> f32 {
    ["stateOff", "rotationStart", "rotationQuarter"]
        .into_iter()
        .map(|key| assets.width(language.t(key), text(18.4, 450, 0.)))
        .fold(0., f32::max)
        .ceil()
}

fn row(out: &mut Scene, state: &State, assets: &Assets, row: Row<'_>) {
    let focused = state.focus == row.target;
    let radius = if row.description.is_some() { 20. } else { 48. };
    if focused {
        out.focused_surface(row.rect, radius);
    } else {
        settings_surface(out, row.rect, radius);
    }
    let color = if focused {
        out.focused_ink(0x2c2c2c)
    } else {
        c(0xeeeeee, 0.73)
    };
    let mut x = row.rect.x + 24.2;
    if let Some(icon) = row.icon {
        out.icon(
            assets,
            icon,
            Rect::new(x, row.rect.y + (row.rect.h - 23.2) / 2., 23.2, 23.2),
            if focused {
                out.focused_ink(0x444444)
            } else {
                c(0xe4e4e4, 0.61)
            },
        );
        x += 39.2;
    }
    let title_y = row.rect.y
        + if row.description.is_some() {
            17.
        } else {
            (row.rect.h - 29.12) / 2.
        };
    let compact_value_width = match row.target {
        Target::WallpaperCycle => Some(rotation_value_width(assets, state.preferences.language)),
        Target::WallpaperGradient => Some(gradient_value_width(assets, state.preferences.language)),
        Target::WallpaperSource => Some(source_value_width(assets, state.preferences.language)),
        Target::NasView => Some(nas_view_value_width(assets, state.preferences.language)),
        Target::WallpaperFit => Some(fit_value_width(assets, state.preferences.language)),
        _ => None,
    };
    let right_inset = if let Some(width) = compact_value_width {
        width + 24.2 + 24.
    } else if row.value.is_some() {
        210.
    } else if matches!(
        row.target,
        Target::UploadWallpaper
            | Target::WallpaperCycle
            | Target::NasUseFolder
            | Target::NasClear
            | Target::WidgetAdd
            | Target::WidgetReset
            | Target::Widget(2)
    ) {
        24.2
    } else {
        64.
    };
    let title_width = row.rect.w - (x - row.rect.x) - right_inset;
    let title_height = if row.description.is_some() {
        assets.lines(row.title, text(20.8, 550, -0.02), title_width) as f32 * 29.12
    } else {
        29.12
    };
    out.text(
        row.title,
        Rect::new(x, title_y, title_width, title_height),
        text(20.8, 550, -0.02).leading(1.4),
        color,
        false,
    );
    if let Some(description) = row.description {
        out.text(
            description,
            Rect::new(
                x,
                title_y + title_height + 4.8,
                row.rect.w - 100.,
                (row.rect.h - 34. - title_height - 4.8).max(22.8),
            ),
            text(15.2, 400, 0.).leading(1.5),
            if focused {
                out.focused_ink(0x555555)
            } else {
                c(0xf5f5f5, 0.56)
            },
            false,
        );
    }
    if let Some(value) = row.value {
        let value_width = compact_value_width.unwrap_or(170.);
        out.text(
            value,
            Rect::new(
                row.rect.x + row.rect.w - value_width - 24.2 - if row.chevron { 34.4 } else { 0. },
                row.rect.y + (row.rect.h - 23.) / 2.,
                value_width,
                24.,
            ),
            text(18.4, 450, 0.).right(),
            if focused {
                out.focused_ink(0x444444)
            } else {
                c(0xeeeeee, 0.73)
            },
            false,
        );
    }
    if row.chevron || row.selected {
        out.icon(
            assets,
            if row.selected { "check" } else { "right" },
            Rect::new(
                row.rect.x + row.rect.w - 42.6,
                row.rect.y + (row.rect.h - 18.4) / 2.,
                18.4,
                18.4,
            ),
            if focused {
                out.focused_ink(0x444444)
            } else {
                c(0xe4e4e4, 0.61)
            },
        );
    }
    let scrollable = !matches!(
        row.target,
        Target::WidgetAdd | Target::WidgetReset | Target::Widget(2)
    );
    out.control(row.target, row.rect, scrollable);
}

fn weather_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let config = state.preferences.weather_settings(state.active_weather);
    let language = state.preferences.language;
    let s = state.scroll;
    let city = config.location.as_ref().map(|place| place.name.as_str());
    let style = text(18.4, 450, 0.).leading(1.4);
    let city_lines = city.map_or(1, |city| assets.lines(city, style, 450.));
    let height = (34. + city_lines as f32 * 25.76).max(72.);
    let rect = Rect::new(640., 164.8 - s, 1120., height);
    row(
        out,
        state,
        assets,
        Row {
            target: Target::WeatherLocation,
            rect,
            title: language.t("location"),
            icon: Some("location"),
            value: None,
            description: None,
            selected: false,
            chevron: true,
        },
    );
    if let Some(city) = city {
        out.text(
            city,
            Rect::new(
                rect.x + rect.w - 508.6,
                rect.y + (height - city_lines as f32 * 25.76) / 2.,
                450.,
                city_lines as f32 * 25.76,
            ),
            style.right(),
            if state.focus == Target::WeatherLocation {
                c(0x444444, 1.)
            } else {
                c(0xeeeeee, 0.73)
            },
            false,
        );
    }
    let y = rect.y + height + 12.;
    row(
        out,
        state,
        assets,
        Row {
            target: Target::WeatherTemperature,
            rect: Rect::new(640., y, 1120., 72.),
            title: language.t("temperature"),
            icon: Some("thermometer"),
            value: Some(config.unit.symbol()),
            description: None,
            selected: false,
            chevron: true,
        },
    );
    row(
        out,
        state,
        assets,
        Row {
            target: Target::WeatherStyle,
            rect: Rect::new(640., y + 84., 1120., 72.),
            title: language.t("weatherStyle"),
            icon: Some("grid"),
            value: Some(language.t(config.style.label_key())),
            description: None,
            selected: false,
            chevron: true,
        },
    );
    row(
        out,
        state,
        assets,
        Row {
            target: Target::WeatherSize,
            rect: Rect::new(640., y + 168., 1120., 72.),
            title: language.t("widgetSize"),
            icon: Some("grid"),
            value: Some(if config.small { "1 × 1" } else { "2 × 2" }),
            description: None,
            selected: false,
            chevron: false,
        },
    );
}

fn weather_preview_checkmark(out: &mut Scene, assets: &Assets, row: Rect) {
    // The preview is inset 20px; keep the check 24px from its top/right edges.
    let badge = Rect::new(row.x + row.w - 80., row.y + 36., 44., 44.);
    out.shape(badge, 22., c(0xffffff, 0.10));
    out.border(badge, 22., 1., c(0xffffff, 0.18));
    out.icon(assets, "check", badge.inset(8.), WHITE);
}

fn weather_icon_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let config = state.preferences.weather_settings(state.active_weather);
    for (index, style) in WeatherIconStyle::ALL.into_iter().enumerate() {
        let rect = Rect::new(
            640.,
            164.8 + index as f32 * 216. - state.scroll,
            1120.,
            200.,
        );
        row(
            out,
            state,
            assets,
            Row {
                target: Target::Choice(index),
                rect,
                title: if style == WeatherIconStyle::None {
                    state.preferences.language.t("weatherStyleNoIcon")
                } else {
                    style.label()
                },
                icon: None,
                value: None,
                description: None,
                selected: false,
                chevron: false,
            },
        );
        out.shape(
            Rect::new(1040., rect.y + 20., 700., rect.h - 40.),
            28.,
            c(0x192129, 1.),
        );
        for (position, condition) in ["sun", "partly-cloudy", "rain", "snow", "moon"]
            .into_iter()
            .enumerate()
        {
            paint_weather_icon(
                out,
                assets,
                style,
                condition,
                Rect::new(1084. + position as f32 * 128., rect.y + 68., 64., 64.),
            );
        }
        if style == config.icons {
            weather_preview_checkmark(out, assets, rect);
        }
    }
}

fn weather_style_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let config = state.preferences.weather_settings(state.active_weather);
    for (index, (target, title, icon, value, chevron)) in [
        (
            Target::WeatherShowLocation,
            "weatherShowLocation",
            "location",
            language.t(if config.show_location {
                "stateOn"
            } else {
                "stateOff"
            }),
            false,
        ),
        (
            Target::WeatherShowIcon,
            "weatherShowIcon",
            "grid",
            language.t(if config.show_icon {
                "stateOn"
            } else {
                "stateOff"
            }),
            false,
        ),
        (
            Target::WeatherIcons,
            "weatherIconStyle",
            "grid",
            if config.icons == WeatherIconStyle::None {
                language.t("weatherStyleNoIcon")
            } else {
                config.icons.label()
            },
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(640., 164.8 + index as f32 * 84. - state.scroll, 1120., 72.),
                title: language.t(title),
                icon: Some(icon),
                value: Some(value),
                description: None,
                selected: false,
                chevron,
            },
        );
    }
    for (index, style) in crate::model::WeatherStyle::ALL.into_iter().enumerate() {
        let rect = Rect::new(
            640.,
            432.8 + index as f32 * 216. - state.scroll,
            1120.,
            200.,
        );
        row(
            out,
            state,
            assets,
            Row {
                target: Target::Choice(index),
                rect,
                title: language.t(style.label_key()),
                icon: None,
                value: None,
                description: None,
                selected: false,
                chevron: false,
            },
        );
        // A dark inset keeps the weather preview separate from the row's focus treatment.
        // Match the outer 48px corners with a 20px inset: 48 - 20 = 28.
        let preview = Rect::new(1040., rect.y + 20., 700., rect.h - 40.);
        out.shape(preview, 28., c(0x192129, 1.));
        let summary = weather_summary_layout_for(state, assets, style, true, state.active_weather);
        let scale = 0.5_f32.min((preview.w - 64.) / summary.width);
        paint_weather_summary(
            out,
            assets,
            &summary,
            preview.x + 32. - 84. * scale,
            preview.y + (preview.h - summary.height * scale) / 2.,
            scale,
        );
        if style
            == state
                .preferences
                .weather_settings(state.active_weather)
                .style
        {
            weather_preview_checkmark(out, assets, rect);
        }
    }
}

fn location_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let config = state.preferences.weather_settings(state.active_weather);
    let language = state.preferences.language;
    let mut y = 164.8 - state.scroll;
    if let Some(place) = &config.location {
        let rect = Rect::new(640., y, 1120., 76.2);
        out.glass(rect, 20.);
        out.border(rect, 20., 1., c(0xffffff, 0.04));
        out.icon(
            assets,
            "location",
            Rect::new(664.2, y + 29.1, 18., 18.),
            c(0xcccccc, 1.),
        );
        out.text(
            &place.name,
            Rect::new(698.2, y + 17., 920., 25.),
            text(18.4, 500, 0.),
            WHITE,
            false,
        );
        out.text(
            place.detail(),
            Rect::new(698.2, y + 42.3, 920., 22.),
            text(14.4, 400, 0.),
            c(0xf5f5f5, 0.56),
            false,
        );
        let clear = Rect::new(1695.8, y + 18.1, 40., 40.);
        out.shape(clear, 20., c(0x23282c, 0.5));
        out.border(clear, 20., 1., c(0xffffff, 0.07));
        out.icon(assets, "close", clear.inset(12.), WHITE);
        if state.focus == Target::WeatherClear {
            out.border(clear.inset(-2.), 22., 2., c(0xf0f0f0, 0.95));
        }
        out.control(Target::WeatherClear, clear, true);
        y += 96.2;
    }
    let query = Rect::new(640., y, 1044., 64.);
    let focused = state.focus == Target::WeatherQuery;
    out.glass(query, 48.);
    out.border(
        query,
        48.,
        1.,
        c(0xffffff, if focused { 0.70 } else { 0.07 }),
    );
    if focused {
        out.border(query.inset(-3.), 51., 3., c(0xffffff, 0.063));
    }
    out.icon(
        assets,
        "search",
        Rect::new(664.2, y + 21.2, 21.6, 21.6),
        c(0xeeeeee, 0.73),
    );
    out.text(
        if state.weather.query.is_empty() {
            language.t("cityPostcode")
        } else {
            &state.weather.query
        },
        Rect::new(699.4, y + 20.9, 950., 24.),
        text(18.4, 400, -0.02),
        c(0xeeeeee, 0.73),
        false,
    );
    out.control(Target::WeatherQuery, query, true);
    let search = Rect::new(1696., y, 64., 64.);
    out.glass(search, 32.);
    out.border(search, 32., 1., c(0xffffff, 0.07));
    out.icon(
        assets,
        if state.weather.searching {
            "refresh"
        } else {
            "search"
        },
        search.inset(20.8),
        WHITE,
    );
    if state.focus == Target::WeatherSearch {
        out.border(search.inset(-7.), 39., 2., c(0xf0f0f0, 0.95));
    }
    out.control(Target::WeatherSearch, search, true);
    y += 84.;
    if state.weather.searching || state.weather.message.is_some() {
        out.text(
            if state.weather.searching {
                language.t("searching")
            } else {
                language.t(state.weather.message.as_deref().unwrap_or(""))
            },
            Rect::new(664.2, y, 1071.6, 58.),
            text(16., 400, 0.).leading(1.5),
            c(0xe0e0e0, 0.68),
            false,
        );
    }
    for (index, place) in state.weather.results.iter().enumerate() {
        let detail = place.detail();
        let height = (34.
            + assets.lines(&place.name, text(20.8, 550, -0.02), 992.6) as f32 * 29.12
            + 4.8
            + assets.lines(&detail, text(15.2, 400, 0.), 1020.) as f32 * 22.8)
            .max(90.7);
        let rect = Rect::new(640., y, 1120., height);
        row(
            out,
            state,
            assets,
            Row {
                target: Target::WeatherResult(index),
                rect,
                title: &place.name,
                icon: Some("location"),
                value: None,
                description: Some(&detail),
                selected: false,
                chevron: false,
            },
        );
        if state
            .preferences
            .weather_location
            .as_ref()
            .is_some_and(|saved| saved.key() == place.key())
        {
            out.icon(
                assets,
                "check",
                Rect::new(1717.4, y + (height - 18.4) / 2., 18.4, 18.4),
                if state.focus == Target::WeatherResult(index) {
                    c(0x444444, 1.)
                } else {
                    c(0xe4e4e4, 0.61)
                },
            );
        }
        y += height + 12.;
    }
}

fn attributions(out: &mut Scene, state: &State, assets: &Assets) {
    let field = state.attributions_viewport();
    out.shape(field, 16., c(0x192129, 1.));
    out.border(
        field,
        16.,
        if state.focus == Target::AttributionText && !state.pointer {
            2.
        } else {
            1.
        },
        c(0xffffff, 0.3),
    );
    let viewport = Rect::new(field.x + 28., field.y + 24., field.w - 72., field.h - 48.);
    out.draw.push(Draw::Clip(Some(viewport)));
    let style = text(22., 400, 0.).leading(1.4);
    let mut offset = 24.;
    for line in include_str!("../assets/attributions.txt").lines() {
        let height =
            assets.lines(line, style, viewport.w).max(1) as f32 * style.size * style.line_height;
        let rect = Rect::new(
            viewport.x,
            field.y + offset - state.scroll,
            viewport.w,
            height,
        );
        if !line.is_empty() && rect.y + rect.h > viewport.y && rect.y < viewport.y + viewport.h {
            out.text(line, rect, style, c(0xf5f5f5, 0.9), false);
        }
        offset += height;
    }
    out.draw.push(Draw::Clip(None));
    let height = offset + 24.;
    out.control(
        Target::AttributionText,
        Rect::new(field.x, field.y - state.scroll, field.w, height),
        true,
    );
    if height > field.h {
        let track = Rect::new(field.x + field.w - 16., viewport.y, 4., viewport.h);
        out.shape(track, 2., c(0xffffff, 0.1));
        let thumb = (viewport.h * field.h / height).max(24.);
        let progress = (state.scroll / (height - field.h)).clamp(0., 1.);
        out.shape(
            Rect::new(
                track.x,
                track.y + progress * (track.h - thumb),
                track.w,
                thumb,
            ),
            2.,
            c(0xffffff, 0.65),
        );
    }
}

fn settings(out: &mut Scene, state: &State, assets: &Assets) {
    settings_content(out, state, assets);
    scroll_bar(out, state);
    settings_sidebar(out, state, assets);
}

/// A thin bar at the right edge of a long settings page; it fades out when scrolling stops.
fn scroll_bar(out: &mut Scene, state: &State) {
    let alpha = state.scroll_bar_alpha();
    if alpha <= 0.
        || state.overlay.is_some()
        || state.subpage == Some(crate::state::Subpage::Attributions)
    {
        return;
    }
    let (top, height, max) = state.scroll_range(&out.controls);
    if max < 1. || height <= 0. {
        return;
    }
    let thumb = (height * height / (height + max)).max(64.);
    let y = top + (height - thumb) * (state.scroll / max).clamp(0., 1.);
    let x = 1920. - 30.;
    out.draw.push(Draw::Shape(
        Rect::new(x, top, 6., height),
        3.,
        0.,
        c(0xffffff, 0.08 * alpha),
    ));
    out.draw.push(Draw::Shape(
        Rect::new(x, y, 6., thumb),
        3.,
        0.,
        c(0xffffff, 0.55 * alpha),
    ));
}

fn settings_sidebar(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    for (position, index) in crate::state::SETTINGS_ORDER.into_iter().enumerate() {
        let key = [
            "interface",
            "background",
            "widgets",
            "system",
            "apps",
            "inputs",
            "appearance",
            "pictures",
        ][index];
        let label = language.t(key);
        let rect = Rect::new(160., 164.8 + position as f32 * 84., 403.2, 72.);
        let focused = state.focus == Target::Sidebar(index);
        out.pill(rect, focused, state.section == index);
        let color = if focused {
            out.focused_ink(0x2c2c2c)
        } else if state.section == index {
            WHITE
        } else {
            c(0xeeeeee, 0.73)
        };
        if state.section == index && state.subpage.is_some() {
            let nested_path = match &state.subpage {
                Some(Subpage::AppDrawerStyle | Subpage::AppSorting) => Some(vec![
                    language.t("appDrawer"),
                    language.t(if state.subpage == Some(Subpage::AppDrawerStyle) {
                        "style"
                    } else {
                        "sorting"
                    }),
                ]),
                Some(Subpage::DateFormat) => {
                    Some(vec![language.t("greeting"), language.t("dateFormat")])
                }
                Some(Subpage::TextRendering) => {
                    Some(vec![language.t("display"), language.t("textRendering")])
                }
                Some(Subpage::Transitions) => {
                    Some(vec![language.t("slideshowGroup"), language.t("slideTransition")])
                }
                Some(Subpage::Attributions) => {
                    Some(vec![language.t("about"), language.t("attributions")])
                }
                Some(Subpage::GreetingStyle) => {
                    Some(vec![language.t("greeting"), language.t("style")])
                }
                Some(Subpage::ClockFormat) => {
                    Some(vec![language.t("clock"), language.t("clockFormat")])
                }
                Some(Subpage::TimeFormat) => {
                    Some(vec![language.t("clock"), language.t("timeFormat")])
                }
                Some(Subpage::WeatherLocation | Subpage::Temperature | Subpage::WeatherStyle) => {
                    Some(vec![
                        language.t("weather"),
                        language.t(if state.subpage == Some(Subpage::WeatherLocation) {
                            "location"
                        } else if state.subpage == Some(Subpage::Temperature) {
                            "temperature"
                        } else {
                            "weatherStyle"
                        }),
                    ])
                }
                Some(Subpage::WeatherIcons) => Some(vec![
                    language.t("weather"),
                    language.t("weatherStyle"),
                    language.t("weatherIconStyle"),
                ]),
                Some(Subpage::InputIcons(id)) => Some(vec![
                    state
                        .inventory
                        .inputs
                        .iter()
                        .find(|input| &input.id == id)
                        .map_or(language.t("inputs"), |input| {
                            state.preferences.input_title(input)
                        }),
                    language.t("inputIcon"),
                ]),
                Some(Subpage::WidgetPosition(widget)) => {
                    Some(vec![language.t(widget.key()), language.t("widgetPosition")])
                }
                Some(Subpage::Nas(folder)) => Some(
                    std::iter::once(language.t("nasBrowse"))
                        .chain(folder.split('/').filter(|part| !part.is_empty()))
                        .collect(),
                ),
                Some(Subpage::Input(id)) => Some(vec![
                    state
                        .inventory
                        .inputs
                        .iter()
                        .find(|input| &input.id == id)
                        .map_or(language.t("inputs"), |input| {
                            state.preferences.input_title(input)
                        }),
                ]),
                _ => None,
            };
            let sub = match &state.subpage {
                Some(Subpage::Group(group)) => language.t(group.key()),
                Some(Subpage::Colour(_)) => language.t("gradientStyle"),
                Some(Subpage::Style(_)) => language.t("style"),
                Some(Subpage::Greeting) => language.t("greeting"),
                Some(Subpage::Notes) => language.t("notes"),
                Some(Subpage::Forecast) => language.t("forecast"),
                Some(Subpage::Gallery) => language.t("bgGallery"),
                Some(Subpage::Weather) => language.t("weather"),
                Some(Subpage::Shortcuts) => language.t("shortcuts"),
                Some(Subpage::Clock) => language.t("clock"),
                Some(Subpage::Language) => language.t("language"),
                Some(Subpage::AppSorting) => language.t("sorting"),
                Some(Subpage::AppDrawerStyle) => language.t("style"),
                Some(Subpage::AppDrawer) => language.t("appDrawer"),
                Some(Subpage::RecentApps) => language.t("recentApps"),
                Some(Subpage::TextRendering) => language.t("textRendering"),
                Some(Subpage::Attributions) => language.t("attributions"),
                _ => "",
            };
            let mut path = vec![label];
            path.extend(nested_path.unwrap_or_else(|| vec![sub]));
            // Preserve the current page and its nearest parents instead of
            // shrinking an arbitrarily deep breadcrumb into the sidebar pill.
            let path = &path[path.len().saturating_sub(3)..];
            let gap = 6.;
            let chevron_size = 17.;
            let separators_width = (path.len() - 1) as f32 * (gap * 2. + chevron_size);
            let mut style = text(20.8, 550, -0.02);
            let text_width: f32 = path.iter().map(|part| assets.width(part, style)).sum();
            style.size *= ((rect.w - 48.4 - separators_width) / text_width).min(1.);
            let muted = if focused {
                c(0x2c2c2c, 0.7)
            } else {
                c(0xeeeeee, 0.73)
            };
            let mut x = rect.x + 24.2;
            for (position, &part) in path.iter().enumerate() {
                if position > 0 {
                    out.icon(
                        assets,
                        "right",
                        Rect::new(x + gap, rect.y + 27., chevron_size, chevron_size),
                        muted,
                    );
                    x += gap * 2. + chevron_size;
                }
                let width = assets.width(part, style);
                out.text(
                    part,
                    Rect::new(x, rect.y + 23.5, width + 2., 25.),
                    style,
                    if position == path.len() - 1 {
                        color
                    } else {
                        muted
                    },
                    false,
                );
                x += width;
            }
        } else {
            out.text(
                label,
                Rect::new(rect.x + 24.2, rect.y + 23.5, 330., 25.),
                text(20.8, 550, -0.02),
                color,
                false,
            );
            if state.section == index {
                out.icon(
                    assets,
                    "right",
                    Rect::new(rect.x + rect.w - 42.6, rect.y + 26.8, 18.4, 18.4),
                    if focused {
                        c(0x2c2c2c, 0.6)
                    } else {
                        c(0xeeeeee, 0.5)
                    },
                );
            }
        }
        out.control(Target::Sidebar(index), rect, false);
    }
}

fn settings_content(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let s = state.scroll;
    if let Some(subpage) = &state.subpage {
        let start = out.draw.len();
        if matches!(
            subpage,
            Subpage::WeatherLocation
                | Subpage::Weather
                | Subpage::WeatherStyle
                | Subpage::WeatherIcons
                | Subpage::Attributions
                | Subpage::Shortcuts
                | Subpage::Greeting
                | Subpage::Notes
                | Subpage::Forecast
                | Subpage::Clock
                | Subpage::AppDrawer
                | Subpage::Group(_)
                | Subpage::WidgetPosition(_)
        ) {
            match subpage {
                Subpage::Group(group) => group_settings(out, state, assets, *group),
                Subpage::WeatherLocation => location_settings(out, state, assets),
                Subpage::Weather => weather_settings(out, state, assets),
                Subpage::WeatherStyle => weather_style_settings(out, state, assets),
                Subpage::WeatherIcons => weather_icon_settings(out, state, assets),
                Subpage::Attributions => attributions(out, state, assets),
                Subpage::Shortcuts => shortcut_settings(out, state, assets),
                Subpage::Greeting => greeting_settings(out, state, assets),
                Subpage::Notes => notes_settings(out, state, assets),
                Subpage::Forecast => forecast_settings(out, state, assets),
                Subpage::Clock => clock_settings(out, state, assets),
                Subpage::AppDrawer => {
                    for (position, (index, key, icon, value, chevron)) in [
                        (
                            15,
                            "style",
                            "panels-top-left",
                            language.t(state.preferences.app_drawer_style.label_key()),
                            true,
                        ),
                        (
                            10,
                            "sorting",
                            "arrow-up-down",
                            language.t(state.preferences.app_sorting.label_key()),
                            true,
                        ),
                        (
                            14,
                            "showAppNames",
                            "text-cursor-input",
                            language.t(if state.preferences.show_drawer_app_names {
                                "stateOn"
                            } else {
                                "stateOff"
                            }),
                            false,
                        ),
                        (
                            crate::state::SMOOTH_DRAWER_FADE_SETTING,
                            "smoothDrawerFade",
                            "motion",
                            language.t(if state.preferences.smooth_drawer_fade {
                                "stateOn"
                            } else {
                                "stateOff"
                            }),
                            false,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        row(
                            out,
                            state,
                            assets,
                            Row {
                                target: Target::Setting(index),
                                rect: Rect::new(
                                    640.,
                                    164.8 + position as f32 * 84. - s,
                                    1120.,
                                    72.,
                                ),
                                title: language.t(key),
                                icon: Some(icon),
                                value: Some(value),
                                description: None,
                                selected: false,
                                chevron,
                            },
                        );
                    }
                }
                Subpage::WidgetPosition(widget) => {
                    widget_position_settings(out, state, assets, *widget)
                }
                _ => unreachable!(),
            }
            if let Some(opened) = state.panel_started {
                out.fade(start, (opened.elapsed().as_secs_f32() / 0.15).min(1.), 1.);
            }
            return;
        }
        if let Subpage::Colour(_) = subpage {
            colour_settings(out, state, assets);
            if let Some(opened) = state.panel_started {
                out.fade(start, (opened.elapsed().as_secs_f32() / 0.15).min(1.), 1.);
            }
            return;
        }
        if let Subpage::Gallery = subpage {
            gallery_settings(out, state, assets);
            if let Some(opened) = state.panel_started {
                out.fade(start, (opened.elapsed().as_secs_f32() / 0.15).min(1.), 1.);
            }
            return;
        }
        if let Subpage::Nas(_) = subpage {
            nas_browser(out, state, assets);
            if let Some(opened) = state.panel_started {
                out.fade(start, (opened.elapsed().as_secs_f32() / 0.15).min(1.), 1.);
            }
            return;
        }
        let options: Vec<(&str, Option<&str>, bool)> = match subpage {
            Subpage::Style(_) => crate::model::UiStyle::ALL
                .into_iter()
                .map(|style| {
                    (
                        language.t(style.label_key()),
                        Some(language.t(style.hint_key())),
                        style == state.preferences.ui_style,
                    )
                })
                .collect(),
            Subpage::Transitions => crate::model::SlideTransition::ALL
                .into_iter()
                .map(|transition| {
                    (
                        language.t(transition.label_key()),
                        None,
                        state.preferences.slideshow_transitions.contains(&transition),
                    )
                })
                .collect(),
            Subpage::GreetingStyle => crate::greetings::GreetingStyle::ALL
                .into_iter()
                .map(|style| {
                    (
                        language.t(style.label_key()),
                        Some(language.t(style.hint_key())),
                        style == state.preferences.greeting_style,
                    )
                })
                .collect(),
            Subpage::DateFormat => crate::model::DateFormat::ALL
                .iter()
                .map(|format| {
                    (
                        format.label(language),
                        None,
                        *format == state.preferences.date_format,
                    )
                })
                .collect(),
            Subpage::ClockFormat => vec![
                (language.t("hour12"), None, !state.preferences.hour_24),
                (language.t("hour24"), None, state.preferences.hour_24),
            ],
            Subpage::TimeFormat => vec![
                ("HH:MM", None, !state.preferences.show_seconds),
                ("HH:MM:SS", None, state.preferences.show_seconds),
            ],
            Subpage::InputIcons(id) => {
                let current = state.preferences.input_icon(id);
                std::iter::once((language.t("inputIconAutomatic"), None, current.is_none()))
                    .chain(
                        crate::model::INPUT_ICONS
                            .iter()
                            .map(|(icon, key)| (language.t(key), None, current == Some(*icon))),
                    )
                    .collect()
            }
            Subpage::Input(id) => {
                let current = state
                    .preferences
                    .input_modes
                    .get(id)
                    .copied()
                    .unwrap_or_default();
                vec![
                    (
                        language.t("stateOn"),
                        Some(language.t("inputAlways")),
                        current == InputMode::On,
                    ),
                    (
                        language.t("stateOff"),
                        Some(language.t("inputNever")),
                        current == InputMode::Off,
                    ),
                    (
                        language.t("stateAuto"),
                        Some(language.t("inputWhenConnected")),
                        current == InputMode::Auto,
                    ),
                    (
                        language.t("inputNotHome"),
                        Some(language.t("inputNotHomeHint")),
                        current == InputMode::NotHome,
                    ),
                ]
            }
            Subpage::Temperature => vec![
                (
                    language.t("celsius"),
                    None,
                    state
                        .preferences
                        .weather_settings(state.active_weather)
                        .unit
                        == Unit::Celsius,
                ),
                (
                    language.t("fahrenheit"),
                    None,
                    state
                        .preferences
                        .weather_settings(state.active_weather)
                        .unit
                        == Unit::Fahrenheit,
                ),
            ],
            Subpage::WeatherLocation
            | Subpage::Weather
            | Subpage::WeatherStyle
            | Subpage::WeatherIcons
            | Subpage::Attributions
            | Subpage::Shortcuts
            | Subpage::Greeting
            | Subpage::Notes
            | Subpage::Forecast
            | Subpage::Clock
            | Subpage::AppDrawer
            | Subpage::Group(_) => {
                unreachable!()
            }
            Subpage::WidgetPosition(_)
            | Subpage::Nas(_)
            | Subpage::Colour(_)
            | Subpage::Gallery => unreachable!(),
            Subpage::Language => Language::ALL
                .into_iter()
                .map(|option| (option.name(), None, option == language))
                .collect(),
            Subpage::AppDrawerStyle => crate::model::AppDrawerStyle::ALL
                .into_iter()
                .map(|style| {
                    (
                        language.t(style.label_key()),
                        None,
                        style == state.preferences.app_drawer_style,
                    )
                })
                .collect(),
            Subpage::AppSorting => crate::model::AppSorting::ALL
                .into_iter()
                .map(|mode| {
                    (
                        language.t(mode.label_key()),
                        None,
                        mode == state.preferences.app_sorting,
                    )
                })
                .collect(),
            Subpage::RecentApps => crate::model::RecentAppsBehavior::ALL
                .into_iter()
                .map(|mode| {
                    (
                        language.t(mode.label_key()),
                        None,
                        mode == state.preferences.recent_apps_behavior,
                    )
                })
                .collect(),
            Subpage::TextRendering => crate::text_rendering::TextRendering::ALL
                .into_iter()
                .map(|mode| {
                    (
                        language.t(mode.label_key()),
                        Some(language.t("textRenderingRestart")),
                        mode == state.preferences.text_rendering,
                    )
                })
                .collect(),
        };
        for (index, (title, description, selected)) in options.into_iter().enumerate() {
            let h = if description.is_some() { 90.7 } else { 72. };
            let icon = if matches!(subpage, Subpage::InputIcons(_)) && index > 0 {
                Some(format!("input-{}", crate::model::INPUT_ICONS[index - 1].0))
            } else {
                None
            };
            row(
                out,
                state,
                assets,
                Row {
                    target: Target::Choice(index),
                    rect: Rect::new(640., 164.8 + index as f32 * (h + 12.) - s, 1120., h),
                    title,
                    icon: icon.as_deref(),
                    value: None,
                    description,
                    selected,
                    chevron: false,
                },
            );
        }
        if let Subpage::Input(id) = subpage {
            input_name_rows(out, state, assets, id, 164.8 + 3. * 102.7 + 16. - s);
        }
        if let Some(opened) = state.panel_started {
            out.fade(start, (opened.elapsed().as_secs_f32() / 0.15).min(1.), 1.);
        }
        return;
    }
    match state.section {
        APPS_SECTION => {
            out.draw
                .push(Draw::Clip(Some(state.app_settings_viewport())));
            let apps = state.apps();
            let mut y = 164.8;
            let mut cards = Vec::new();
            // Four smaller tiles a row, each with its name below, as in the app drawer.
            let mut names = Vec::new();
            for row in apps.chunks(crate::state::MANAGE_APPS_COLUMNS) {
                for (column, app) in row.iter().enumerate() {
                    let rect = Rect::new(640. + column as f32 * 285., y - s, 265., 149.);
                    let start = out.draw.len();
                    let focused = tile(out, state, assets, app, rect, None);
                    names.push(drawer_label(assets, app, rect));
                    if state.preferences.hidden.contains(&app.id) {
                        let badge = Rect::new(rect.x + 12., rect.y + 12., 30., 30.);
                        out.shape(badge, 15., c(0x202020, 0.85));
                        out.icon(assets, "eye-off", badge.inset(6.), WHITE);
                    }
                    cards.push((start, out.draw.len(), focused));
                }
                y += 149. + DRAWER_NAME_TOP + DRAWER_NAME_HEIGHT + 18.;
            }
            // As in the drawer: shadows, faces, borders, then logos, in fewer program switches.
            batch_cards(&mut out.draw, &cards);
            out.draw.extend(names);
            out.draw.push(Draw::Clip(None));
        }
        0 => {
            for (position, (index, key, icon, value, chevron)) in [
                (1, "clock", "clock", None, true),
                (4, "language", "language", Some(language.name()), true),
                (
                    11,
                    "uiSounds",
                    "volume",
                    Some(language.t(if state.preferences.ui_sounds {
                        "stateOn"
                    } else {
                        "stateOff"
                    })),
                    false,
                ),
                (13, "appDrawer", "grid", None, true),
                (
                    12,
                    "recentApps",
                    "clock",
                    Some(language.t(state.preferences.recent_apps_behavior.label_key())),
                    true,
                ),
                (
                    2,
                    "reducedMotion",
                    "motion",
                    Some(if state.preferences.reduced_motion {
                        language.t("stateOn")
                    } else {
                        language.t("stateOff")
                    }),
                    false,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                row(
                    out,
                    state,
                    assets,
                    Row {
                        target: Target::Setting(index),
                        rect: Rect::new(640., 164.8 + position as f32 * 84. - s, 1120., 72.),
                        title: language.t(key),
                        icon: Some(icon),
                        value,
                        description: None,
                        selected: false,
                        chevron,
                    },
                );
            }
        }
        1 => backgrounds_settings(out, state, assets),
        crate::state::PICTURES_SECTION => pictures_settings(out, state, assets),
        INPUTS_SECTION => inputs_settings(out, state, assets),
        crate::state::APPEARANCE_SECTION => appearance_settings(out, state, assets),
        WIDGETS_SECTION => {
            widget_grid(out, state, assets, None);
            let shortcuts_width = (assets.width(language.t("shortcuts"), text(20.8, 550, -0.02))
                + 88.)
                .ceil()
                .min(320.);
            row(
                out,
                state,
                assets,
                Row {
                    target: Target::Widget(2),
                    rect: Rect::new(640., 164.8, shortcuts_width, 64.),
                    title: language.t("shortcuts"),
                    icon: Some("sparkles"),
                    value: None,
                    description: None,
                    selected: false,
                    chevron: false,
                },
            );
            let actions = [
                (Target::WidgetReset, "resetWidgets", "refresh"),
                (Target::WidgetAdd, "addWidget", "grid"),
            ]
            .map(|(target, key, icon)| {
                let width = (assets.width(language.t(key), text(20.8, 550, -0.02)) + 88.)
                    .ceil()
                    .min(500.);
                (target, key, icon, width)
            });
            let mut x = 1760. - actions.iter().map(|(_, _, _, width)| width).sum::<f32>() - 20.;
            for (target, key, icon, width) in actions {
                row(
                    out,
                    state,
                    assets,
                    Row {
                        target,
                        rect: Rect::new(x, 164.8, width, 64.),
                        title: language.t(key),
                        icon: Some(icon),
                        value: None,
                        description: None,
                        selected: false,
                        chevron: false,
                    },
                );
                x += width + 20.;
            }
        }
        SYSTEM_SECTION => {
            let start = out.draw.len();
            let rect = Rect::new(640., 164.8 - s, 1120., 220.);
            let title = if matches!(state.update, crate::update::InstallStatus::Failed(_)) {
                "updateError"
            } else if state.available_update.is_some() {
                "updateAvailable"
            } else {
                match state.update_status {
                    crate::update::Status::Unchecked => "checkForUpdates",
                    crate::update::Status::Checking => "checkingUpdates",
                    crate::update::Status::Checked => "latestVersionInstalled",
                    crate::update::Status::Failed => "updateCheckFailed",
                }
            };
            settings_surface(out, rect, 20.);
            out.text(
                language.t(title),
                Rect::new(rect.x + 24.2, rect.y + 24., rect.w - 48.4, 34.),
                text(24., 550, -0.02).leading(1.4),
                WHITE,
                false,
            );
            out.text(
                if let Some(latest) = &state.available_update {
                    language.format(
                        "updateVersions",
                        &[("current", assets.version.trim()), ("latest", latest)],
                    )
                } else {
                    language.format("currentVersion", &[("current", assets.version.trim())])
                },
                Rect::new(rect.x + 24.2, rect.y + 74., rect.w - 48.4, 32.),
                text(20.8, 450, -0.02).leading(1.4),
                c(0xeeeeee, 0.73),
                false,
            );
            row(
                out,
                state,
                assets,
                Row {
                    target: if state.available_update.is_some() {
                        Target::InstallUpdate
                    } else {
                        Target::CheckUpdates
                    },
                    rect: Rect::new(rect.x + 24., rect.y + 132., rect.w - 48., 64.),
                    title: &update_value(state),
                    icon: Some(if state.available_update.is_some() {
                        "arrow"
                    } else {
                        "refresh"
                    }),
                    value: None,
                    description: None,
                    selected: false,
                    chevron: false,
                },
            );
            let rows = [
                (
                    Target::Group(Group::TvIntegration),
                    "tvIntegration",
                    "tv",
                    true,
                ),
                (Target::Group(Group::Phone), "phoneWeb", "globe", true),
                (
                    Target::Group(Group::Maintenance),
                    "maintenance",
                    "refresh",
                    true,
                ),
                (Target::Group(Group::About), "about", "copyright", true),
                (Target::Setting(5), "quitApp", "power", false),
            ];
            for (position, (target, title, icon, chevron)) in rows.into_iter().enumerate() {
                row(
                    out,
                    state,
                    assets,
                    Row {
                        target,
                        rect: Rect::new(
                            640.,
                            408.8 + position as f32 * 84. + if position > 3 { 16. } else { 0. } - s,
                            1120.,
                            72.,
                        ),
                        title: language.t(title),
                        icon: Some(icon),
                        value: None,
                        description: None,
                        selected: false,
                        chevron,
                    },
                );
            }
            group_row_surfaces(&mut out.draw[start..]);
        }
        _ => {}
    }
}

/// System rows are painted top to bottom. If every glass surface is below all
/// preceding labels and decorations, all glass can share a draw before the labels.
fn group_row_surfaces(commands: &mut [Draw]) {
    let mut bottom: f32 = f32::NEG_INFINITY;
    for command in commands.iter() {
        let Some(bounds) = crate::damage::bounds(command) else {
            return;
        };
        if matches!(command, Draw::Glass(..)) {
            if bounds.y < bottom + 4. {
                return;
            }
        } else {
            bottom = bottom.max(bounds.y + bounds.h);
        }
    }
    commands.sort_by_key(|command| !matches!(command, Draw::Glass(..)));
}

fn inputs_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let s = state.scroll;
    for (index, input) in state.inventory.inputs.iter().enumerate() {
        let mode = state
            .preferences
            .input_modes
            .get(&input.id)
            .copied()
            .unwrap_or_default();
        row(
            out,
            state,
            assets,
            Row {
                target: Target::InputMode(input.id.clone()),
                rect: Rect::new(640., 164.8 + index as f32 * 102.7 - s, 1120., 90.7),
                title: state.preferences.input_title(input),
                icon: Some(&format!(
                    "input-{}",
                    state
                        .preferences
                        .input_icon(&input.id)
                        .unwrap_or_else(|| input_icon(input, state.preferences.input_name(input)))
                )),
                value: Some(language.t(match mode {
                    InputMode::On => "stateOn",
                    InputMode::Off => "stateOff",
                    InputMode::Auto => "stateAuto",
                    InputMode::NotHome => "inputNotHome",
                })),
                description: Some(&input_status(
                    input,
                    state.preferences.input_name(input).is_some(),
                    language,
                )),
                selected: false,
                chevron: true,
            },
        );
    }
    let mut y = 164.8 + state.inventory.inputs.len() as f32 * 102.7 + 16. - s;
    if state.inventory.inputs.is_empty() {
        out.text(
            language.t("noInputs"),
            Rect::new(664., 165. - s, 1000., 26.),
            text(16.8, 400, 0.).leading(1.5),
            c(0xf5f5f5, 0.72),
            false,
        );
        y += 36.;
    }
    row(
        out,
        state,
        assets,
        Row {
            target: Target::Setting(3),
            rect: Rect::new(640., y, 1120., 72.),
            title: if state.loading {
                language.t("refreshNotice")
            } else {
                language.t("refreshInputs")
            },
            icon: Some("refresh"),
            value: None,
            description: None,
            selected: false,
            chevron: false,
        },
    );
}

fn widget_position_settings(out: &mut Scene, state: &State, assets: &Assets, widget: HomeWidget) {
    widget_grid(out, state, assets, Some(widget));
    let language = state.preferences.language;
    let style = text(20.8, 500, -0.02);
    let mut x = 640.;
    for (key, action) in [("← ↑ → ↓", "move"), ("OK", "confirm"), ("", "cancel")] {
        let key_width = if key.is_empty() {
            out.icon(assets, "backspace", Rect::new(x, 184., 28., 28.), WHITE);
            28.
        } else {
            let width = assets.width(key, style);
            out.text(key, Rect::new(x, 184., width, 28.), style, WHITE, false);
            width
        };
        let label = format!("— {}", language.t(action));
        let width = assets.width(&label, style);
        out.text(
            &label,
            Rect::new(x + key_width + 10., 184., width, 28.),
            style,
            c(0xf5f5f5, 0.72),
            false,
        );
        x += key_width + 10. + width + 40.;
    }
}

fn widget_preview_top(_state: &State) -> f32 {
    252.8
}

fn widget_label(state: &State, widget: HomeWidget) -> String {
    let detail = match widget.kind() {
        HomeWidget::Weather => state
            .preferences
            .weather_settings(widget)
            .location
            .map(|place| place.name),
        _ => None,
    };
    detail.unwrap_or_else(|| state.preferences.language.t(widget.key()).to_owned())
}

fn widget_grid(out: &mut Scene, state: &State, assets: &Assets, moving: Option<HomeWidget>) {
    // A scaled Home canvas: cell anchors remain separate hit targets even when
    // the preview widget spans multiple cells. Browsing never changes saved positions.
    // A 16:9 copy of Home that ends level with the settings menu's last row.
    let height = crate::state::menu_bottom() - widget_preview_top(state);
    let width = (height * 16. / 9.).min(1120.);
    let preview = Rect::new(
        640. + (1120. - width) / 2.,
        widget_preview_top(state) - state.scroll,
        width,
        height.min(630.),
    );
    let background = state
        .wallpapers
        .iter()
        .find(|item| item.id == state.preferences.background)
        .map_or_else(
            || assets.path(format!("wallpapers/{}.jpg", state.preferences.background)),
            |item| item.image(),
        );
    // With Theme art, the preview shows the theme picture Home shows.
    let background = if state.preferences.wallpaper_source == crate::model::WallpaperSource::Theme
        && !state.preferences.ui_style.theme_art().is_empty()
    {
        assets.background(state, "")
    } else {
        background
    };
    let theme = out.is_theme();
    if state.preferences.wallpaper_source == crate::model::WallpaperSource::Colour {
        let mut plain = Scene::with_accent(state);
        plain_background(&mut plain, state, assets);
        for draw in plain.draw {
            out.draw.push(match draw {
                Draw::Shape(_, _, _, color) => Draw::Shape(preview, 0., 0., color),
                Draw::Image(path, ..) => Draw::Image(path, preview, out.corner(20.), false),
                other => other,
            });
        }
    } else {
        out.image(background, preview, out.corner(20.), false);
    }
    out.shape(preview, out.corner(20.), c(0x111519, 0.35));
    if theme {
        out.theme_frame(preview);
    }
    let cell_radius = out.corner(8.);
    let scale = preview.w / 1920.;
    let map = |rect: Rect| {
        Rect::new(
            preview.x + rect.x * scale,
            preview.y + rect.y * scale,
            rect.w * scale,
            rect.h * scale,
        )
    };
    for cell in 0..HOME_GRID_CELLS {
        let position = WidgetPosition::from_cell(cell).unwrap();
        let rect = map(home_grid_cell_rect(position));
        out.border(rect, cell_radius, 1., c(0xffffff, 0.24));
        out.control(
            if moving.is_some() {
                Target::Choice(cell)
            } else {
                Target::WidgetCell(cell)
            },
            rect,
            false,
        );
    }
    for other in state
        .preferences
        .widgets()
        .into_iter()
        .filter(|other| Some(*other) != moving && state.preferences.has_widget(*other))
    {
        let rect = map(configured_widget_rect(
            state,
            other,
            state.preferences.widget_position(other),
        ));
        if theme {
            out.theme_panels(&[rect], &[], false);
        } else {
            out.shape(rect, 8., c(0x69737c, 0.65));
        }
        let (label, style) = assets.fit_line(
            &widget_label(state, other),
            text(22., 500, 0.),
            rect.w - 24.,
            16.,
        );
        out.text(label, rect.inset(12.), style, WHITE, true);
    }
    let Some(widget) = moving else {
        if let Target::WidgetCell(cell) = state.focus
            && let Some(position) = WidgetPosition::from_cell(cell)
        {
            let rect = state.preferences.widget_at(position).map_or_else(
                || map(home_grid_cell_rect(position)),
                |widget| {
                    map(configured_widget_rect(
                        state,
                        widget,
                        state.preferences.widget_position(widget),
                    ))
                },
            );
            out.ring(rect, cell_radius);
            if state.preferences.widget_at(position).is_none()
                && HomeWidget::ALL
                    .into_iter()
                    .any(|widget| state.preferences.available_widget(widget).is_some())
            {
                out.text(
                    "+",
                    Rect::new(rect.x, rect.y + (rect.h - 32.) / 2., rect.w, 32.),
                    text(28., 500, 0.),
                    WHITE,
                    true,
                );
            }
        }
        return;
    };
    let saved = state.preferences.widget_position(widget);
    if state.preferences.has_widget(widget) {
        out.border(
            map(configured_widget_rect(state, widget, saved)),
            cell_radius,
            2.,
            c(0xffffff, 0.4),
        );
    }
    let cell = if let Target::Choice(cell) = state.focus {
        cell
    } else {
        state.widget_position_cell
    };
    if let Some(position) = WidgetPosition::from_cell(cell) {
        let valid = state.preferences.can_place_widget(widget, position);
        let rect = if state.preferences.widget_fits(widget, position) {
            map(configured_widget_rect(state, widget, position))
        } else {
            map(home_grid_cell_rect(position))
        };
        out.shape(
            rect,
            cell_radius,
            if valid {
                c(0xdef1ff, 0.25)
            } else {
                c(0xcf5555, 0.45)
            },
        );
        out.border(rect, cell_radius, 3., if valid { WHITE } else { c(0xffa3a3, 1.) });
        let (w, h) = state.preferences.widget_span(widget);
        let (label, style) = assets.fit_line(
            &format!("{}  {w} × {h}", widget_label(state, widget)),
            text(24., 550, 0.),
            rect.w - 24.,
            16.,
        );
        out.text(label, rect.inset(12.), style, WHITE, true);
    }
}

/// Settings › Backgrounds: one row per option, the info on glass, then every picture on the TV.
fn backgrounds_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let preferences = &state.preferences;
    // The filters that are on, by name.
    let theme = preferences.ui_style.theme_fonts().is_some();
    let names: Vec<&str> = [
        (preferences.wallpaper_gradient, "wallpaperGradient"),
        (preferences.wallpaper_vignette != crate::model::Vignette::Off, "vignette"),
        (
            preferences.wallpaper_tone != crate::model::PictureTone::Natural,
            preferences.wallpaper_tone.label_key(),
        ),
        (
            preferences.wallpaper_effect != crate::model::PictureEffect::None,
            preferences.wallpaper_effect.label_key(),
        ),
        (theme && preferences.theme_filter, "themeFilter"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, key)| language.t(key))
    .collect();
    let filters_on = names.len();
    let filters_value = if names.is_empty() {
        language.t("stateOff").to_owned()
    } else if names.len() > 2 {
        format!("{}, {} +{}", names[0], names[1], names.len() - 2)
    } else {
        names.join(", ")
    };
    // What Home shows: one screen, no scrolling. Where pictures come from is under Pictures.
    let rows: [(Target, &str, &str, Option<&str>, Option<&str>, bool); 6] = [
        (
            Target::WallpaperSource,
            "wallpaperSource",
            "tv",
            Some(language.t(preferences.wallpaper_source.label_key())),
            Some(language.t("wallpaperSourceHint")),
            false,
        ),
        (
            Target::WallpaperFit,
            "pictureFit",
            "image",
            Some(language.t(preferences.wallpaper_fit.label_key())),
            None,
            false,
        ),
        (
            Target::WallpaperCycle,
            "wallpaperCycle",
            if preferences.wallpaper_cycle || preferences.wallpaper_random_start {
                "refresh"
            } else {
                "refresh-off"
            },
            Some(language.t(rotation_key(preferences))),
            Some(language.t("wallpaperCycleHint")),
            false,
        ),
        (Target::NextWallpaper, "nextPicture", "arrow", None, None, false),
        (
            Target::Group(Group::BackgroundFilters),
            "backgroundFilters",
            if filters_on == 0 { "eye-off" } else { "eye" },
            Some(filters_value.as_str()),
            Some(language.t("backgroundFiltersHint")),
            true,
        ),
        (
            Target::BackgroundColour,
            "gradientStyle",
            "sparkles",
            Some(crate::model::GRADIENT_STYLES[state.colour_index()].1),
            None,
            true,
        ),
    ];
    settings_rows(out, state, assets, &rows);
}

/// Settings › Pictures: the gallery, the NAS and uploads from the phone.
fn pictures_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let preferences = &state.preferences;
    let pool = if preferences.nas_pool == 0 {
        language.t("stateOff").to_owned()
    } else {
        preferences.nas_pool.to_string()
    };
    let count = (state.wallpapers.len() + state.cached_pictures().len()).to_string();
    let rows: [(Target, &str, &str, Option<&str>, Option<&str>, bool); 5] = [
        (
            Target::Setting(crate::state::GALLERY_ROW),
            "bgGallery",
            "grid",
            Some(count.as_str()),
            Some(language.t("galleryHint")),
            true,
        ),
        (
            Target::NasBrowse,
            "nasBrowse",
            "folder",
            None,
            Some(language.t("nasFoldersHint")),
            true,
        ),
        (
            Target::NasRefresh,
            "nasRefresh",
            "refresh",
            Some(language.t(if state.nas_refreshing { "nasReading" } else { "nasRefreshValue" })),
            None,
            false,
        ),
        (
            Target::Setting(crate::state::NAS_POOL_ROW),
            "nasPool",
            "image",
            Some(pool.as_str()),
            None,
            false,
        ),
        (
            Target::UploadWallpaper,
            "uploadWallpaper",
            "upload",
            None,
            Some(language.t("uploadWallpaperHint")),
            false,
        ),
    ];
    settings_rows(out, state, assets, &rows);
}

/// A plain list of setting rows from the top of the page; rows with a hint are taller.
fn settings_rows(
    out: &mut Scene,
    state: &State,
    assets: &Assets,
    rows: &[(Target, &str, &str, Option<&str>, Option<&str>, bool)],
) {
    let language = state.preferences.language;
    let mut y = 164.8 - state.scroll;
    for (target, title, icon, value, description, chevron) in rows {
        let height = if description.is_some() { 90.7 } else { 72. };
        row(
            out,
            state,
            assets,
            Row {
                target: target.clone(),
                rect: Rect::new(640., y, 1120., height),
                title: language.t(title),
                icon: Some(icon),
                value: *value,
                description: *description,
                selected: false,
                chevron: *chevron,
            },
        );
        y += height + 12.;
    }
}

/// Settings › Pictures › Gallery: every picture to choose from, OK for its options.
fn gallery_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let preferences = &state.preferences;
    out.draw
        .push(Draw::Clip(Some(state.backgrounds_viewport())));
    let mut y = 164.8 - state.scroll;
    let info = background_info(out, state, y);
    if info > 0. {
        y += info + 24.;
    }
    let mut index = 0;
    let mut tile = |out: &mut Scene, target: Target, path: String, current: bool| {
        let rect = Rect::new(
            640. + (index % 3) as f32 * 380.,
            y + (index / 3) as f32 * 226.5,
            360.,
            202.5,
        );
        index += 1;
        out.shadow(rect, 16., 15., 3., 0.13);
        out.image(path, rect, 16., false);
        out.border(rect, 16., 1., c(0xffffff, 0.086));
        if current {
            out.border(rect.inset(-2.), 18., 2., c(0xdedede, 1.));
            out.border(rect.inset(-7.), 23., 3., c(0xdedede, 0.10));
            let check = Rect::new(rect.x + rect.w - 28., rect.y + rect.h - 28., 21.6, 21.6);
            out.shape(check, 10.8, c(0xf3f3f3, 1.));
            out.icon(assets, "check", check.inset(3.6), c(0x333333, 1.));
        }
        if state.focus == target {
            out.ring(rect, 16.);
        }
        out.control(target, rect, true);
    };
    for (position, item) in state.wallpapers.iter().enumerate() {
        tile(
            out,
            Target::Background(position),
            item.thumbnail(),
            preferences.background == item.id,
        );
    }
    for (position, item) in state.cached_pictures().into_iter().enumerate() {
        tile(
            out,
            Target::Cached(position),
            item.thumbnail(),
            preferences.background == item.id,
        );
    }
    if index == 0 {
        out.text(
            language.t("galleryEmpty"),
            Rect::new(644., y, 1110., 26.),
            text(17., 450, 0.),
            c(0xf5f5f5, 0.62),
            false,
        );
    }
    out.draw.push(Draw::Clip(None));
}

/// Backgrounds › Default colour: a large named tile per colour. Moving previews it on the
/// background, OK keeps it, Back restores the old one.
fn colour_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let columns = crate::state::COLOUR_COLUMNS;
    let top = 164.8 - state.scroll;
    out.text(
        language.t("colourHint"),
        Rect::new(644., top, 1110., 28.),
        text(18., 450, 0.),
        c(0xf5f5f5, 0.72),
        false,
    );
    let gap = 24.;
    let width = (1120. - gap * (columns - 1) as f32) / columns as f32;
    let height = width * 9. / 16.;
    let chosen = state.colour_index();
    for (index, (id, name)) in crate::model::GRADIENT_STYLES.iter().enumerate() {
        let rect = Rect::new(
            640. + (index % columns) as f32 * (width + gap),
            top + 52. + (index / columns) as f32 * (height + 56.),
            width,
            height,
        );
        let radius = out.corner(16.);
        out.shadow(rect, radius, 15., 3., 0.13);
        out.image(assets.style_thumbnail(id), rect, radius, false);
        out.border(rect, radius, 1., c(0xffffff, 0.12));
        if index == chosen {
            let check = Rect::new(rect.x + rect.w - 32., rect.y + rect.h - 32., 24., 24.);
            out.shape(check, out.corner(12.), c(0xf3f3f3, 1.));
            out.icon(assets, "check", check.inset(4.), c(0x333333, 1.));
        }
        let focused = state.focus == Target::Colour(index);
        if focused {
            out.ring(rect, radius);
        }
        out.text(
            *name,
            Rect::new(rect.x, rect.y + rect.h + 12., rect.w, 26.),
            text(19., if focused { 600 } else { 500 }, 0.),
            c(0xffffff, if focused { 0.95 } else { 0.7 }),
            true,
        );
        out.control(Target::Colour(index), rect, true);
    }
}

/// Settings › Appearance: one row per group, each with its current value.
fn appearance_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let preferences = &state.preferences;
    let accent = accent_name(state);
    let slideshow = slideshow_after(state);
    row(
        out,
        state,
        assets,
        Row {
            target: Target::Setting(crate::state::STYLE_ROW),
            rect: Rect::new(640., 164.8 - state.scroll, 1120., 72.),
            title: language.t("style"),
            icon: Some("panels-top-left"),
            value: Some(language.t(preferences.ui_style.label_key())),
            description: None,
            selected: false,
            chevron: true,
        },
    );
    let rows = [
        (Group::Accent, "sparkles", accent.as_str()),
        (
            Group::WidgetLook,
            "grid",
            language.t(preferences.widget_shadow.label_key()),
        ),
        (Group::Slideshow, "image", slideshow.as_str()),
    ];
    // Text size and resolution sit right here; the Display page (and its text rendering) is
    // kept in the code, but no longer shown.
    let text_size = format!("{} %", preferences.text_size);
    let resolution = if preferences.resolution_4k { "4K" } else { "1080p" };
    let rows = rows
        .into_iter()
        .map(|(group, icon, value)| (Target::Group(group), language.t(group.key()), icon, value, true))
        .chain([
            (
                Target::Setting(crate::state::TEXT_SIZE_ROW),
                language.t("textSize"),
                "type",
                text_size.as_str(),
                false,
            ),
            (Target::Setting(crate::state::RESOLUTION_ROW), language.t("resolution"), "tv", resolution, false),
        ]);
    for (position, (target, title, icon, value, chevron)) in rows.enumerate() {
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(
                    640.,
                    164.8 + (position + 1) as f32 * 84. + 16. - state.scroll,
                    1120.,
                    72.,
                ),
                title,
                icon: Some(icon),
                value: Some(value),
                description: None,
                selected: false,
                chevron,
            },
        );
    }
}

fn accent_name(state: &State) -> String {
    let index = state.preferences.accent.swatch();
    if index == 0 {
        state.preferences.language.t("accentOff").to_owned()
    } else {
        crate::appearance::swatch_name(index).to_owned()
    }
}

fn slideshow_after(state: &State) -> String {
    if state.preferences.slideshow_after == 0 {
        state.preferences.language.t("stateOff").to_owned()
    } else {
        format!("{} min", state.preferences.slideshow_after)
    }
}

/// One grouped page of System or Appearance: a list of rows (Accent adds its swatches on top).
fn group_settings(out: &mut Scene, state: &State, assets: &Assets, group: Group) {
    use crate::state::{
        ACCENT_FOCUS_ROW, ACCENT_HEADLINE_ROW, ACCENT_NAV_ROW, PHONE_LINK_NEW_ROW, PHONE_LINK_ROW,
        HOME_ASSISTANT_ROW, PHONE_LINK_SHOW_ROW, PHONE_SETUP_ROW, POWER_ON_ROW, RESET_ROW,
        CONNECT_WIDGETS_ROW, GLASS_FROST_ROW, RESOLUTION_ROW, SHADOW_STRENGTH_ROW, SLIDE_CLOCK_ROW, SLIDE_INTERVAL_ROW, SLIDE_NAME_ROW,
        SLIDE_FILL_ROW, SLIDE_MOTION_ROW, SLIDE_NOTES_ROW, SLIDE_PAN_ROW, SLIDE_SPEED_ROW, SLIDE_TILT_ROW,
        SLIDE_FADE_ROW, SLIDE_TRANSITION_ROW,
        SLIDESHOW_ROW, TV_INPUT_ROW, WIDGET_SHADOW_ROW,
    };
    let language = state.preferences.language;
    let preferences = &state.preferences;
    let on_off = |on: bool| language.t(if on { "stateOn" } else { "stateOff" }).to_owned();
    let switch = |value: TvInput| match value {
        TvInput::Known(on) => Some(on_off(on)),
        TvInput::Unknown | TvInput::Busy => Some("…".to_owned()),
        TvInput::Unavailable => None,
    };
    // (target, title, icon, value, description, chevron)
    type Item<'a> = (Target, &'a str, Option<&'a str>, Option<String>, Option<&'a str>, bool);
    let mut top = 164.8;
    let home_assistant;
    let items: Vec<Item> = match group {
        Group::TvIntegration => vec![
            (
                Target::Setting(TV_INPUT_ROW),
                "tvInput",
                Some("tv"),
                switch(state.tv_input),
                None,
                false,
            ),
            (
                Target::Setting(POWER_ON_ROW),
                "powerOnLuma",
                Some("power"),
                switch(state.power_on),
                None,
                false,
            ),
        ],
        Group::Maintenance => vec![
            (
                Target::Setting(3),
                if state.loading {
                    "refreshNotice"
                } else {
                    "refreshApps"
                },
                Some("refresh"),
                None,
                None,
                false,
            ),
            (
                Target::Setting(9),
                "resetIconCache",
                Some("refresh"),
                None,
                None,
                false,
            ),
            (
                Target::Setting(RESET_ROW),
                "deleteAllData",
                Some("circle-minus"),
                None,
                None,
                false,
            ),
        ],
        Group::About => {
            let rect = Rect::new(640., top - state.scroll, 1120., 72.);
            settings_surface(out, rect, 20.);
            out.text(
                language.t("version"),
                Rect::new(rect.x + 24.2, rect.y + 23., 600., 26.),
                text(20.8, 550, -0.02),
                WHITE,
                false,
            );
            let version = assets.version.trim();
            let style = text(20.8, 450, -0.02);
            let width = assets.width(version, style);
            out.text(
                version,
                Rect::new(rect.x + rect.w - 24.2 - width, rect.y + 23., width + 2., 26.),
                style,
                c(0xeeeeee, 0.73),
                false,
            );
            top += 84.;
            vec![(
                Target::Attributions,
                "attributions",
                Some("copyright"),
                None,
                None,
                false,
            )]
        }
        Group::Accent => {
            top = accent_swatches(out, state, assets);
            let accent = &preferences.accent;
            vec![
                (
                    Target::Setting(ACCENT_FOCUS_ROW),
                    "accentFocus",
                    None,
                    Some(on_off(accent.use_focus)),
                    None,
                    false,
                ),
                (
                    Target::Setting(ACCENT_NAV_ROW),
                    "accentButtons",
                    None,
                    Some(on_off(accent.use_nav)),
                    None,
                    false,
                ),
                (
                    Target::Setting(ACCENT_HEADLINE_ROW),
                    "accentHeadline",
                    None,
                    Some(on_off(accent.use_headline)),
                    None,
                    false,
                ),
            ]
        }
        Group::WidgetLook if preferences.widget_shadow == crate::model::WidgetShadow::Card => vec![
            (
                Target::Setting(WIDGET_SHADOW_ROW),
                "widgetShadow",
                None,
                Some(language.t(preferences.widget_shadow.label_key()).to_owned()),
                None,
                false,
            ),
            (
                Target::Setting(GLASS_FROST_ROW),
                "glassFrost",
                None,
                Some(format!("{} %", preferences.glass_frost)),
                Some(language.t("glassFrostHint")),
                false,
            ),
            (
                Target::Setting(CONNECT_WIDGETS_ROW),
                "connectWidgets",
                None,
                Some(on_off(preferences.connect_widgets)),
                Some(language.t("connectWidgetsHint")),
                false,
            ),
        ],
        Group::WidgetLook => vec![
            (
                Target::Setting(WIDGET_SHADOW_ROW),
                "widgetShadow",
                None,
                Some(language.t(preferences.widget_shadow.label_key()).to_owned()),
                None,
                false,
            ),
            (
                Target::Setting(SHADOW_STRENGTH_ROW),
                "shadowStrength",
                None,
                Some(if preferences.widget_shadow.has_strength() {
                    language.t(preferences.widget_shadow_strength.label_key()).to_owned()
                } else {
                    "–".to_owned()
                }),
                Some(language.t("shadowStrengthHint")),
                false,
            ),
        ],
        Group::Slideshow => vec![
            (
                Target::Setting(SLIDESHOW_ROW),
                "slideshow",
                None,
                Some(slideshow_after(state)),
                Some(language.t("slideshowHint")),
                false,
            ),
            (
                Target::Setting(SLIDE_INTERVAL_ROW),
                "slideInterval",
                None,
                Some(if preferences.slideshow_interval >= 60 {
                    format!("{} min", preferences.slideshow_interval / 60)
                } else {
                    format!("{} s", preferences.slideshow_interval)
                }),
                None,
                false,
            ),
            (
                Target::Setting(SLIDE_MOTION_ROW),
                "slideZoom",
                None,
                Some(if preferences.slideshow_zoom == 0 {
                    language.t("stateOff").to_owned()
                } else {
                    format!("{} %", preferences.slideshow_zoom)
                }),
                Some(language.t("slideZoomHint")),
                false,
            ),
            (
                Target::Setting(SLIDE_PAN_ROW),
                "slidePan",
                None,
                Some(
                    language
                        .t(match preferences.slideshow_pan {
                            0 => "stateOff",
                            30 => "panSmall",
                            60 => "panMedium",
                            _ => "panLarge",
                        })
                        .to_owned(),
                ),
                Some(language.t("slidePanHint")),
                false,
            ),
            (
                Target::Setting(SLIDE_TILT_ROW),
                "slideTilt",
                None,
                Some(if preferences.slideshow_tilt_tenths == 0 {
                    language.t("stateOff").to_owned()
                } else {
                    format!(
                        "± {}°",
                        (f32::from(preferences.slideshow_tilt_tenths) / 10.)
                            .to_string()
                            .replace('.', if language == Language::De { "," } else { "." })
                    )
                }),
                Some(language.t("slideTiltHint")),
                false,
            ),
            (
                Target::Setting(SLIDE_SPEED_ROW),
                "slideSpeed",
                None,
                Some(
                    if preferences.slideshow_moves() {
                        language.t(preferences.slideshow_speed.label_key())
                    } else {
                        "–"
                    }
                    .to_owned(),
                ),
                None,
                false,
            ),
            (
                Target::Setting(SLIDE_FILL_ROW),
                "slideFill",
                None,
                Some(on_off(preferences.slideshow_fill)),
                Some(language.t("slideFillHint")),
                false,
            ),
            (
                Target::Setting(SLIDE_TRANSITION_ROW),
                "slideTransition",
                None,
                Some(preferences.slideshow_transitions.len().to_string()),
                None,
                true,
            ),
            (
                Target::Setting(SLIDE_FADE_ROW),
                "slideFade",
                None,
                Some(format!("{} s", preferences.slideshow_fade)),
                Some(language.t("slideFadeHint")),
                false,
            ),
            (
                Target::Setting(SLIDE_CLOCK_ROW),
                "slideClock",
                None,
                Some(on_off(preferences.slideshow_clock)),
                None,
                false,
            ),
            (
                Target::Setting(SLIDE_NAME_ROW),
                "slideName",
                None,
                Some(on_off(preferences.slideshow_name)),
                None,
                false,
            ),
            (
                Target::Setting(SLIDE_NOTES_ROW),
                "slideNotes",
                None,
                Some(on_off(preferences.slideshow_notes)),
                Some(language.t("slideNotesHint")),
                false,
            ),
        ],
        Group::Phone => {
            let url = match &state.phone_link {
                Some(Ok(session)) if preferences.phone_link => Some(session.url.as_str()),
                _ => None,
            };
            home_assistant = if state.phone.home_assistant_key().is_empty() {
                language.t("homeAssistantHint").to_owned()
            } else if let Some(url) = url {
                // http://<tv>:8737/<key>/notify
                let base: Vec<&str> = url.splitn(4, '/').take(3).collect();
                format!("{}/{}/notify", base.join("/"), state.phone.home_assistant)
            } else {
                language.t("homeAssistantNeedsLink").to_owned()
            };
            vec![
                (
                    Target::Setting(PHONE_LINK_ROW),
                    "phoneLink",
                    Some("globe"),
                    Some(on_off(preferences.phone_link)),
                    Some(language.t("phoneLinkHint")),
                    false,
                ),
                (
                    Target::Setting(PHONE_LINK_SHOW_ROW),
                    "phoneLinkShow",
                    Some("grid"),
                    None,
                    url,
                    true,
                ),
                (
                    Target::Setting(PHONE_LINK_NEW_ROW),
                    "phoneLinkNew",
                    Some("refresh"),
                    None,
                    Some(language.t("phoneLinkNewHint")),
                    false,
                ),
                (
                    Target::Setting(HOME_ASSISTANT_ROW),
                    "homeAssistant",
                    Some("alert"),
                    Some(on_off(!state.phone.home_assistant_key().is_empty())),
                    Some(home_assistant.as_str()),
                    false,
                ),
                (
                    Target::Setting(PHONE_SETUP_ROW),
                    "phoneSetup",
                    Some("folder"),
                    None,
                    None,
                    true,
                ),
            ]
        }
        Group::BackgroundFilters => vec![
            (
                Target::WallpaperGradient,
                "wallpaperGradient",
                Some(if preferences.wallpaper_gradient { "eye" } else { "eye-off" }),
                Some(language.t(gradient_value(preferences)).to_owned()),
                Some(language.t("wallpaperGradientHint")),
                false,
            ),
            (
                Target::Setting(crate::state::VIGNETTE_ROW),
                "vignette",
                Some("image"),
                Some(language.t(preferences.wallpaper_vignette.label_key()).to_owned()),
                Some(language.t("vignetteHint")),
                false,
            ),
            (
                Target::Setting(crate::state::TONE_ROW),
                "colourTone",
                Some("sparkles"),
                Some(language.t(preferences.wallpaper_tone.label_key()).to_owned()),
                Some(language.t("colourToneHint")),
                false,
            ),
            (
                Target::Setting(crate::state::EFFECT_ROW),
                "pictureEffect",
                Some("sparkles"),
                Some(language.t(preferences.wallpaper_effect.label_key()).to_owned()),
                Some(language.t("pictureEffectHint")),
                false,
            ),
        ],
        Group::Display => vec![
            (
                Target::Setting(crate::state::TEXT_SIZE_ROW),
                "textSize",
                None,
                Some(format!("{} %", preferences.text_size)),
                Some(language.t("textSizeHint")),
                false,
            ),
            (
                Target::Setting(RESOLUTION_ROW),
                "resolution",
                None,
                Some(if preferences.resolution_4k { "4K" } else { "1080p" }.to_owned()),
                Some(language.t("resolutionHint")),
                false,
            ),
            (
                Target::Setting(7),
                "textRendering",
                None,
                Some(language.t(preferences.text_rendering.label_key()).to_owned()),
                None,
                true,
            ),
        ],
    };
    let mut items = items;
    if group == Group::WidgetLook && preferences.ui_style.theme_fonts().is_some() {
        items.push((
            Target::Setting(crate::state::THEMED_ICONS_ROW),
            "themedIcons",
            Some("grid"),
            Some(on_off(preferences.themed_icons)),
            Some(language.t("themedIconsHint")),
            false,
        ));
    }
    if group == Group::BackgroundFilters && preferences.ui_style.theme_fonts().is_some() {
        items.push((
            Target::Setting(crate::state::THEME_FILTER_ROW),
            "themeFilter",
            Some("grid"),
            Some(on_off(preferences.theme_filter)),
            Some(language.t("themeFilterHint")),
            false,
        ));
    }
    let mut y = top - state.scroll;
    for (target, title, icon, value, description, chevron) in items {
        let height = if description.is_some() { 90.7 } else { 72. };
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(640., y, 1120., height),
                title: language.t(title),
                icon,
                value: value.as_deref(),
                description,
                selected: false,
                chevron,
            },
        );
        y += height + 12.;
    }
}

/// Settings › Appearance › Accent colour: solid colours and gradients on a glass panel.
/// Returns where the rows below it start.
fn accent_swatches(out: &mut Scene, state: &State, assets: &Assets) -> f32 {
    use crate::appearance::{GRADIENTS, SOLIDS, swatch_colors, swatch_name};
    let language = state.preferences.language;
    let s = state.scroll;
    let current = state.preferences.accent.swatch();
    settings_surface(out, Rect::new(640., 164.8 - s, 1120., 392.), 20.);
    let label = |out: &mut Scene, key: &str, y: f32| {
        out.text(
            language.t(key),
            Rect::new(668., y - s, 600., 26.),
            text(16., 600, 0.1),
            c(0xf5f5f5, 0.6),
            false,
        );
    };
    label(out, "accentColors", 184.);
    label(out, "accentGradients", 364.);
    let size = 92.;
    let pitch = 122.;
    let rows = [
        (0..=SOLIDS.len()).collect::<Vec<_>>(),
        (1 + SOLIDS.len()..1 + SOLIDS.len() + GRADIENTS.len()).collect(),
    ];
    for (row_index, swatches) in rows.iter().enumerate() {
        let y = 222. + row_index as f32 * 180. - s;
        for (column, index) in swatches.iter().copied().enumerate() {
            let rect = Rect::new(668. + column as f32 * pitch, y, size, size);
            let theme = out.is_theme();
            // Round swatches on glass; square tiles in a theme, the colour inside its frame.
            let round = out.corner(size / 2.);
            if !theme {
                out.shadow(rect, round, 14., 3., 0.18);
            }
            match swatch_colors(index) {
                Some((a, b)) if theme => {
                    out.glass(rect, 0.);
                    out.draw.push(Draw::DiagonalShape(rect.inset(12.), 0., 0., c(a, 1.), c(b, 1.)))
                }
                Some((a, b)) => {
                    // A glass rim like the other settings controls, so dark colours still read.
                    let rim = rect.inset(-5.);
                    out.glass(rim, size / 2. + 5.);
                    out.border(rim, size / 2. + 5., 1.5, c(0xffffff, 0.22));
                    out.draw
                        .push(Draw::DiagonalShape(rect, size / 2., 0., c(a, 1.), c(b, 1.)))
                }
                None => {
                    out.glass(rect, round);
                    if !theme {
                        out.border(rect, size / 2., 1.5, c(0xffffff, 0.22));
                    }
                    out.text(
                        language.t("stateOff"),
                        Rect::new(rect.x, rect.y + size / 2. - 12., size, 24.),
                        text(17., 600, 0.),
                        c(0xeeeeee, 0.8),
                        true,
                    );
                }
            }
            if index == current {
                let inset = if theme { 16. } else { 2. };
                let check = Rect::new(rect.x + size - 24. - inset, rect.y + size - 24. - inset, 24., 24.);
                out.shape(check, out.corner(12.), c(0xf3f3f3, 1.));
                out.icon(assets, "check", check.inset(4.), c(0x333333, 1.));
            }
            let focused = state.focus == Target::Accent(index);
            if focused {
                if theme {
                    out.ring(rect, 0.);
                } else {
                    out.border(rect.inset(-6.), size / 2. + 6., 3.2, c(0xf0f0f0, 1.));
                }
            }
            if focused || index == current {
                let name = if index == 0 {
                    language.t("accentOff")
                } else {
                    swatch_name(index)
                };
                out.text(
                    name,
                    Rect::new(rect.x - 20., rect.y + size + 12., size + 40., 22.),
                    text(15., 500, 0.),
                    c(0xffffff, if focused { 0.95 } else { 0.6 }),
                    true,
                );
            }
            out.control(Target::Accent(index), rect.inset(-8.), true);
        }
    }
    164.8 + 392. + 24.
}

fn greeting_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let editing = state.text_input_active() && state.keyboard_field == TextField::GreetingName;
    let value = if editing {
        format!("{}|", state.editing_text())
    } else {
        state.preferences.greeting_name.clone()
    };
    let (name, _) = assets.fit_line(&value, text(18.4, 450, 0.), 170., 18.4);
    let (width, height) = (
        state.preferences.greeting_width.to_string(),
        state.preferences.greeting_height.to_string(),
    );
    for (index, (target, title, value, chevron)) in [
        (
            Target::Setting(crate::state::GREETING_WIDTH_ROW),
            "notesWidth",
            width.as_str(),
            false,
        ),
        (
            Target::Setting(crate::state::GREETING_HEIGHT_ROW),
            "notesHeight",
            height.as_str(),
            false,
        ),
        (
            Target::GreetingStyle,
            "style",
            language.t(state.preferences.greeting_style.label_key()),
            true,
        ),
        (
            Target::GreetingWeather,
            "greetingWeather",
            language.t(if state.preferences.greeting_weather {
                "stateOn"
            } else {
                "stateOff"
            }),
            false,
        ),
        (
            Target::DateToggle,
            "date",
            language.t(if state.preferences.show_date {
                "stateOn"
            } else {
                "stateOff"
            }),
            false,
        ),
        (
            Target::DateFormat,
            "dateFormat",
            state.preferences.date_format.label(language),
            true,
        ),
        (Target::GreetingName, "name", name.as_str(), true),
        (Target::GreetingNameReset, "clearName", "", false),
    ]
    .into_iter()
    .enumerate()
    {
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(640., 164.8 + index as f32 * 84. - state.scroll, 1120., 72.),
                title: language.t(title),
                icon: None,
                value: Some(value),
                description: None,
                selected: false,
                chevron,
            },
        );
    }
}

fn clock_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    for (index, (target, key, value)) in [
        (
            Target::ClockFormat,
            "clockFormat",
            language.t(if state.preferences.hour_24 {
                "hour24"
            } else {
                "hour12"
            }),
        ),
        (
            Target::ClockTimeFormat,
            "timeFormat",
            if state.preferences.show_seconds {
                "HH:MM:SS"
            } else {
                "HH:MM"
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        row(
            out,
            state,
            assets,
            Row {
                target,
                rect: Rect::new(640., 164.8 + index as f32 * 84. - state.scroll, 1120., 72.),
                title: language.t(key),
                icon: None,
                value: Some(value),
                description: None,
                selected: false,
                chevron: true,
            },
        );
    }
}

fn input_name_rows(out: &mut Scene, state: &State, assets: &Assets, id: &str, y: f32) {
    let language = state.preferences.language;
    let custom = state.preferences.input_names.get(id);
    let editing = state.text_input_active() && state.keyboard_field == TextField::InputName;
    let description = if editing {
        format!("{}|", state.input_name)
    } else {
        custom
            .cloned()
            .unwrap_or_else(|| language.t("inputNameHint").into())
    };
    row(
        out,
        state,
        assets,
        Row {
            target: Target::InputRename,
            rect: Rect::new(640., y, 1120., 90.7),
            title: language.t("renameInput"),
            icon: Some("type"),
            value: None,
            description: Some(&description),
            selected: false,
            chevron: false,
        },
    );
    if custom.is_some() {
        row(
            out,
            state,
            assets,
            Row {
                target: Target::InputNameReset,
                rect: Rect::new(640., y + 102.7, 1120., 72.),
                title: language.t("clearName"),
                icon: Some("refresh"),
                value: None,
                description: None,
                selected: false,
                chevron: false,
            },
        );
    }
    let icon = state.preferences.input_icon(id);
    let label = icon
        .and_then(|icon| {
            crate::model::INPUT_ICONS
                .iter()
                .find(|(known, _)| *known == icon)
        })
        .map_or("inputIconAutomatic", |(_, key)| *key);
    let preview = icon
        .or_else(|| {
            state
                .inventory
                .inputs
                .iter()
                .find(|input| input.id == id)
                .map(|input| input_icon(input, state.preferences.input_name(input)))
        })
        .unwrap_or("hdmi");
    row(
        out,
        state,
        assets,
        Row {
            target: Target::InputIcon,
            rect: Rect::new(
                640.,
                y + if custom.is_some() { 186.7 } else { 102.7 },
                1120.,
                72.,
            ),
            title: language.t("inputIcon"),
            icon: Some(&format!("input-{preview}")),
            value: Some(language.t(label)),
            description: None,
            selected: false,
            chevron: true,
        },
    );
}

fn settings_surface(out: &mut Scene, rect: Rect, radius: f32) {
    out.glass(rect, radius);
}

fn shortcut_settings(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let tiles = &state.preferences.custom_tiles;
    for (index, tile) in tiles.iter().enumerate() {
        let description = format!("{} · {}", tile.method.label(), shorten(&tile.url));
        let y = 248.8 + index as f32 * 102.7 - state.scroll;
        row(
            out,
            state,
            assets,
            Row {
                target: Target::Tile(tile.id.clone()),
                rect: Rect::new(640., y, 1120., 90.7),
                title: &tile.title,
                icon: Some(tile.icon()),
                value: None,
                description: Some(&description),
                selected: false,
                chevron: false,
            },
        );
    }
    if tiles.is_empty() {
        let rect = Rect::new(640., 248.8 - state.scroll, 1120., 220.);
        settings_surface(out, rect, 20.);
        out.icon(
            assets,
            "sparkles",
            Rect::new(rect.x + (rect.w - 32.) / 2., rect.y + 28., 32., 32.),
            c(0xeeeeee, 0.73),
        );
        out.text(
            language.t("noTiles"),
            Rect::new(rect.x + 32., rect.y + 80., rect.w - 64., 34.),
            text(24., 550, -0.02).leading(1.4),
            WHITE,
            true,
        );
        out.text(
            language.t("addFirstShortcutHint"),
            Rect::new(rect.x + 80., rect.y + 130., rect.w - 160., 56.),
            text(18.4, 400, 0.).leading(1.5),
            c(0xf5f5f5, 0.73),
            true,
        );
    }
    row(
        out,
        state,
        assets,
        Row {
            target: Target::TileEditor,
            rect: Rect::new(640., 164.8 - state.scroll, 1120., 72.),
            title: language.t("configure"),
            icon: Some("settings"),
            value: None,
            description: None,
            selected: false,
            chevron: false,
        },
    );
}

/// URLs have no break opportunities, so long ones are cut to a single line.
fn shorten(text: &str) -> String {
    const MAX: usize = 96;
    let count = text.chars().count();
    if count <= MAX {
        text.into()
    } else {
        format!("{}…", text.chars().take(MAX - 1).collect::<String>())
    }
}

/// A custom name such as "PS5" can choose the icon; otherwise the TV's label.
fn input_icon(input: &Input, custom: Option<&str>) -> &'static str {
    if input.is_usb_storage() {
        return "usb";
    }
    custom
        .map(device_icon)
        .filter(|icon| *icon != "hdmi")
        .unwrap_or_else(|| device_icon(&input.title))
}

fn device_icon(name: &str) -> &'static str {
    // TV labels can append a device category, e.g. "PS5 Game Console".
    // Match short aliases as words so unrelated names do not acquire branding.
    let playstation_alias = name.split(|ch: char| !ch.is_alphanumeric()).any(|word| {
        ["ps1", "ps2", "ps3", "ps4", "ps5"]
            .iter()
            .any(|alias| word.eq_ignore_ascii_case(alias))
    });
    let steam_alias = name
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("steam"));
    let name = name.to_lowercase().replace(' ', "");
    if playstation_alias
        || name.contains("playstation")
        || ["ps1", "ps2", "ps3", "ps4", "ps5"].contains(&name.as_str())
    {
        "playstation"
    } else if steam_alias {
        "steam"
    } else if name.contains("appletv") {
        "apple-tv"
    } else if name.contains("usb") {
        "usb"
    } else if name.contains("switch2") {
        "switch2"
    } else if name.contains("switch") {
        "switch"
    } else if name.contains("shield") {
        "shield"
    } else if name.contains("xbox") {
        "xbox"
    } else if name.contains("blu-ray") || name.contains("bluray") {
        "blu-ray"
    } else if name.contains("dvd") {
        "dvd"
    } else if name.contains("disk") || name.contains("disc") || name.contains("cdplayer") {
        "disk"
    } else if name.contains("sony") {
        "sony"
    } else if name.contains("console") {
        "console"
    } else if ["pc", "computer", "laptop"]
        .iter()
        .any(|part| name.contains(part))
    {
        "computer"
    } else if ["stream", "fire", "roku"]
        .iter()
        .any(|part| name.contains(part))
    {
        "streamer"
    } else {
        "hdmi"
    }
}
fn input_status_color(input: &Input) -> u32 {
    match (input.connected, input.signal) {
        (Some(true), Some(false)) => 0xf5b84b,
        (Some(true), _) => 0x60e6a0,
        _ => 0x8c949c,
    }
}

/// Detail under an input title: the TV's own label (when connected and not just
/// the port), the port when a custom name replaces it, then the status.
pub fn input_status(input: &Input, renamed: bool, language: Language) -> String {
    let mut parts = vec![];
    if input.connected == Some(true)
        && input.title != input.port
        && (!input.is_usb_storage() || renamed)
    {
        parts.push(input.title.as_str());
    }
    if renamed {
        parts.push(input.port.as_str());
    }
    parts.push(match input.connected {
        Some(false) => language.t("noDevice"),
        None => language.t("externalInput"),
        Some(true) if input.signal == Some(false) => language.t("noSignal"),
        Some(true) => language.t("connected"),
    });
    parts.join(" · ")
}

struct EmptyState<'a> {
    rect: Rect,
    icon: &'a str,
    title: &'a str,
    hint: &'a str,
    action: Option<Target>,
}
fn empty(out: &mut Scene, state: &State, assets: &Assets, content: EmptyState<'_>) {
    let EmptyState {
        rect,
        icon,
        title,
        hint,
        action,
    } = content;
    // A theme frames the dock already: no faint rounded card round its hint.
    if !out.is_theme() {
        out.shape(rect, 17.6, c(0xffffff, 0.02));
        out.border(rect, 17.6, 1., c(0xffffff, 0.05));
    }
    let center = rect.x + rect.w / 2.;
    let top = rect.y
        + if action.is_some() {
            33.
        } else {
            (rect.h - 123.2) / 2.
        };
    out.icon(
        assets,
        icon,
        Rect::new(center - 17.6, top, 35.2, 35.2),
        c(0xd8d8d8, 0.60),
    );
    // Large text sizes shrink the line to fit rather than run under the inputs beside it.
    let (title, title_style) = assets.fit_line(title, text(24., 550, -0.035), rect.w - 64., 14.);
    out.text(
        title,
        Rect::new(rect.x + 32., top + 52., rect.w - 64., 31.),
        title_style,
        WHITE,
        true,
    );
    out.text(
        hint,
        Rect::new(center - 352., top + 97.6, 704., 64.),
        text(16., 400, 0.).leading(1.6),
        c(0xf5f5f5, 0.72),
        true,
    );
    if let Some(target) = action {
        let label = state.preferences.language.t(if target == Target::Retry {
            "retry"
        } else {
            "exploreApps"
        });
        let width = assets.width(label, text(15.2, 600, 0.)) + 72.;
        let button = Rect::new(center - width / 2., top + 144.8, width, 46.8);
        out.shape(button, 11.2, c(0xededed, 1.));
        if state.focus == target {
            out.border(button.inset(-7.), 18.2, 2., WHITE);
        }
        out.text(
            label,
            Rect::new(button.x + 20.8, button.y + 14.4, button.w - 72., 18.4),
            text(15.2, 600, 0.),
            c(0x242424, 1.),
            false,
        );
        out.icon(
            assets,
            "arrow",
            Rect::new(button.x + button.w - 38.4, button.y + 14.6, 17.6, 17.6),
            c(0x242424, 1.),
        );
        out.control(target, button, true);
    }
}

fn widget_menu(out: &mut Scene, state: &State, assets: &Assets, cell: usize, catalog: bool) {
    let language = state.preferences.language;
    let widget =
        WidgetPosition::from_cell(cell).and_then(|position| state.preferences.widget_at(position));
    let mut actions = Vec::new();
    if catalog {
        for widget in HomeWidget::ALL
            .into_iter()
            .filter_map(|widget| state.preferences.available_widget(widget))
        {
            actions.push((Target::AddWidget(widget), widget.key(), "grid"));
        }
    } else if let Some(widget) = widget {
        actions.extend([
            (Target::ConfigureWidget(widget), "configure", "settings"),
            (Target::MoveWidget(widget), "move", "left"),
        ]);
        if widget.kind() == HomeWidget::Weather {
            actions.push((Target::WeatherSize, "widgetSize", "grid"));
        }
        actions.push((Target::RemoveWidget(widget), "removeWidget", "circle-minus"));
    }
    let empty = actions.is_empty();
    if empty {
        actions.push((Target::CloseDialog, "close", "left"));
    }
    let position = WidgetPosition::from_cell(cell).unwrap_or_default();
    let logical = widget.map_or_else(
        || home_grid_cell_rect(position),
        |widget| configured_widget_rect(state, widget, state.preferences.widget_position(widget)),
    );
    let scale = 1120. / 1920.;
    let card = Rect::new(
        640. + logical.x * scale,
        widget_preview_top(state) - state.scroll + logical.y * scale,
        logical.w * scale,
        logical.h * scale,
    );
    if !catalog {
        out.shape(card, 8., c(0x69737c, 1.));
        out.border(card, 8., 2., WHITE);
        if let Some(widget) = widget {
            out.text(
                widget_label(state, widget),
                card.inset(12.),
                text(22., 500, 0.),
                WHITE,
                true,
            );
        }
    }
    let height = 92. + actions.len() as f32 * 76.8;
    let x = if card.x + card.w + 552. <= 1836. {
        card.x + card.w + 32.
    } else {
        (card.x - 552.).max(84.)
    };
    let panel = Rect::new(x, card.y.clamp(164., 974. - height), 520., height);
    out.modal = Some(panel);
    out.shadow(panel, 27.2, 120., 25., 0.47);
    out.modal_surface(panel, 27.2);
    out.border(panel, 27.2, 1., c(0xffffff, 0.12));
    let title = language.t(if empty {
        "allWidgetsAdded"
    } else if catalog {
        "addWidget"
    } else {
        widget.map_or("widgets", HomeWidget::key)
    });
    let (title, title_style) = assets.fit_line(title, text(24., 600, -0.02), panel.w - 48., 16.);
    out.text(
        title,
        Rect::new(panel.x + 24., panel.y + 24., panel.w - 48., 32.),
        title_style,
        WHITE,
        false,
    );
    for (index, (target, key, icon)) in actions.into_iter().enumerate() {
        let rect = Rect::new(
            panel.x + 16.,
            panel.y + 76. + index as f32 * 76.8,
            panel.w - 32.,
            67.2,
        );
        let focused = state.focus == target;
        let destructive = matches!(target, Target::RemoveWidget(_));
        let color = if focused && !destructive {
            c(0x242424, 1.)
        } else {
            WHITE
        };
        out.shape(
            rect,
            12.,
            if destructive {
                c(0xd63b35, if focused { 1. } else { 0.25 })
            } else {
                c(0xffffff, if focused { 0.96 } else { 0.10 })
            },
        );
        let label = if target == Target::WeatherSize {
            format!(
                "{} · {}",
                language.t(key),
                if state.preferences.weather_settings(widget.unwrap()).small {
                    "1 × 1"
                } else {
                    "2 × 2"
                }
            )
        } else {
            language.t(key).to_owned()
        };
        let (label, style) = assets.fit_line(&label, text(20.8, 600, -0.02), rect.w - 88., 16.);
        out.text(
            label,
            Rect::new(rect.x + 24., rect.y + 20., rect.w - 88., 28.),
            style,
            color,
            false,
        );
        out.icon(
            assets,
            icon,
            Rect::new(rect.x + rect.w - 45.6, rect.y + 22.8, 21.6, 21.6),
            color,
        );
        out.control(target, rect, false);
    }
}

fn options(out: &mut Scene, state: &State, assets: &Assets, id: &str, anchor: Option<Rect>) {
    let language = state.preferences.language;
    let shortcut = matches!(
        &state.overlay,
        Some(Overlay::Options {
            restore: Target::Tile(_),
            ..
        })
    );
    let background = matches!(state.overlay, Some(Overlay::BackgroundOptions { .. }));
    let app = state.inventory.apps.iter().find(|app| app.id == id);
    let favorite = state
        .preferences
        .favorites(&state.inventory.apps)
        .iter()
        .any(|item| item == id);
    let deletable = if background {
        state.can_delete_background(id) && state.deleting_wallpaper.is_none()
    } else {
        crate::platform::can_uninstall(id)
    };
    let movable = !shortcut
        && !background
        && state.managing_apps()
        && favorite
        && !state.preferences.hidden.iter().any(|item| item == id);
    let height = if shortcut {
        176.
    } else if background {
        if deletable { 176. } else { 99.2 }
    } else if deletable {
        329.6
    } else {
        252.8
    } + if movable { 76.8 } else { 0. };
    let card = anchor.unwrap_or(Rect::new(460., 380., 256., 153.6));
    let x = if card.x + card.w + 32. + 520. <= 1836. {
        card.x + card.w + 32.
    } else {
        (card.x - 552.).max(84.)
    };
    let panel = Rect::new(x, card.y.clamp(164., 974. - height), 520., height);
    // Lift the selected card out of the dimmed grid without moving its hit region.
    if background {
        let path = state
            .wallpapers
            .iter()
            .find(|item| item.id == id)
            .map_or_else(|| assets.builtin_thumbnail(state), |item| item.thumbnail());
        out.image(path, card, 16., false);
        out.border(card, 16., 1., c(0xffffff, 0.086));
    } else if let Some(app) = app.filter(|_| !shortcut) {
        let favorite_color = app_face(out, assets, app, card, language, 19.2);
        if favorite {
            favorite_badge(out, assets, card, favorite_color);
        }
    }
    let panel_start = out.draw.len();
    out.modal = Some(panel);
    out.shadow(panel, 27.2, 120., 25., 0.47);
    out.modal_surface(panel, 27.2);
    out.border(panel, 27.2, 1., c(0xffffff, 0.12));
    let hidden = state.preferences.hidden.iter().any(|item| item == id);
    let actions = if shortcut {
        vec![
            (Target::TileTest(id.into()), language.t("testShortcut")),
            (Target::TileRemove(id.into()), language.t("removeTile")),
        ]
    } else if background {
        let mut actions = vec![(Target::UseBackground, language.t("useBackground"))];
        if deletable {
            actions.push((Target::DeleteBackground, language.t("deleteBackground")));
        }
        actions
    } else {
        let mut actions: Vec<_> = vec![
            (Target::OpenApp, language.t("open")),
            (
                Target::Option(0),
                if favorite {
                    language.t("removeFavorite")
                } else {
                    language.t("addFavorite")
                },
            ),
            (
                Target::Option(1),
                language.t(if hidden { "showApp" } else { "hideApp" }),
            ),
            (Target::Option(2), language.t("deleteApp")),
        ]
        .into_iter()
        .take(if deletable { 4 } else { 3 })
        .collect();
        if movable {
            actions.insert(2, (Target::MoveApp, language.t("move")));
        }
        actions
    };
    for (row, (target, label)) in actions.into_iter().enumerate() {
        let rect = Rect::new(
            panel.x + 16.,
            panel.y + 16. + row as f32 * 76.8,
            panel.w - 32.,
            67.2,
        );
        let focused = state.focus == target;
        let destructive = matches!(
            target,
            Target::Option(2) | Target::DeleteBackground | Target::TileRemove(_)
        );
        let label_style = text(20.8, 600, -0.02);
        let label_height = label_style.size * label_style.line_height;
        let label_color = if destructive || !focused {
            WHITE
        } else {
            c(0x242424, 1.)
        };
        out.shape(
            rect,
            12.,
            if destructive {
                c(0xd63b35, if focused { 1. } else { 0.25 })
            } else {
                c(0xffffff, if focused { 0.96 } else { 0.10 })
            },
        );
        out.text(
            label,
            Rect::new(
                rect.x + 24.,
                rect.y + (rect.h - label_height) / 2.,
                rect.w - 88.,
                label_height,
            ),
            label_style,
            label_color,
            false,
        );
        out.icon(
            assets,
            match &target {
                Target::OpenApp | Target::TileTest(_) => "arrow",
                Target::UseBackground => "check",
                Target::MoveApp => "left",
                Target::Option(0) => {
                    if favorite {
                        "heart-filled"
                    } else {
                        "heart"
                    }
                }
                Target::Option(1) => {
                    if hidden {
                        "eye"
                    } else {
                        "eye-off"
                    }
                }
                _ => "circle-minus",
            },
            Rect::new(rect.x + rect.w - 45.6, rect.y + 22.8, 21.6, 21.6),
            label_color,
        );
        out.control(target, rect, false);
    }
    if let Some(opened) = state.panel_started {
        out.fade(
            panel_start,
            (opened.elapsed().as_secs_f32() / 0.12).min(1.),
            1.,
        );
    }
}

fn update_confirmation(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let width = 880.;
    let style = text(24., 500, -0.02).leading(1.5);
    let keys = [
        "homeChooserUpgradeDefault",
        "homeChooserUpgradeDisable",
        "homeChooserUpgradeInstall",
        "homeChooserUpgradeSelect",
    ];
    let heights =
        keys.map(|key| assets.lines(language.t(key), style, width - 80.).max(1) as f32 * 36.);
    let height = 240. + heights.iter().sum::<f32>() + 60.;
    let panel = Rect::new((1920. - width) / 2., (1080. - height) / 2., width, height);
    out.modal = Some(panel);
    out.shadow(panel, 28., 100., 24., 0.47);
    out.modal_surface(panel, 28.);
    out.border(panel, 28., 1., c(0xffffff, 0.12));
    out.text(
        language.t("homeChooserUpgradeTitle"),
        Rect::new(panel.x + 40., panel.y + 32., width - 80., 48.),
        text(34., 600, -0.03),
        WHITE,
        true,
    );
    let mut y = panel.y + 100.;
    for (key, height) in keys.into_iter().zip(heights) {
        out.text(
            language.t(key),
            Rect::new(panel.x + 40., y, width - 80., height),
            style,
            c(0xf5f5f5, 0.85),
            true,
        );
        y += height + 20.;
    }
    for (index, (target, key)) in [
        (Target::CloseDialog, "close"),
        (Target::ConfirmUpdate, "homeChooserUpgradeConfirm"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::new(
            panel.x + 32. + index as f32 * (width / 2. - 24.),
            panel.y + panel.h - 96.,
            width / 2. - 40.,
            64.,
        );
        let focused = state.focus == target;
        out.pill(rect, focused, false);
        let label_style = text(21., 600, -0.02);
        let label_height = label_style.size * label_style.line_height;
        out.text(
            language.t(key),
            Rect::new(
                rect.x + 16.,
                rect.y + (rect.h - label_height) / 2.,
                rect.w - 32.,
                label_height,
            ),
            label_style,
            if focused { c(0x242424, 1.) } else { WHITE },
            true,
        );
        out.control(target, rect, false);
    }
}

fn delete_confirmation(out: &mut Scene, state: &State, assets: &Assets, id: &str) {
    let language = state.preferences.language;
    let background = matches!(state.overlay, Some(Overlay::BackgroundDelete { .. }));
    let reset = matches!(state.overlay, Some(Overlay::ResetData));
    let deleting = if reset {
        false
    } else if background {
        state.deleting_wallpaper.as_deref() == Some(id)
    } else {
        state.uninstalling.as_deref() == Some(id)
    };
    let warning_key = if reset {
        "deleteAllWarning"
    } else if background {
        "deleteBackgroundWarning"
    } else {
        "deleteAppWarning"
    };
    let deleting_key = if background {
        "deletingBackground"
    } else {
        "deletingApp"
    };
    let delete_key = if reset {
        "deleteAllData"
    } else if background {
        "deleteBackground"
    } else {
        "deleteApp"
    };
    let title = state
        .inventory
        .apps
        .iter()
        .find(|app| app.id == id)
        .map_or(id, |app| app.title.as_str());
    let body_style = text(20.8, 600, -0.02).leading(1.5);
    let body = language.format(
        if deleting { deleting_key } else { warning_key },
        &[("app", title)],
    );
    // Status changes must not move the confirmation buttons under the pointer.
    let warning = language.format(warning_key, &[("app", title)]);
    let body_height = assets
        .lines(&warning, body_style, 568.)
        .max(assets.lines(language.t(deleting_key), body_style, 568.))
        .max(1) as f32
        * 31.2;
    let height = 244. + body_height;
    let panel = Rect::new(640., (1080. - height) / 2., 640., height);
    out.modal = Some(panel);
    out.shadow(panel, 28., 100., 24., 0.47);
    out.modal_surface(panel, 28.);
    out.border(panel, 28., 1., c(0xffffff, 0.12));
    out.text(
        body,
        Rect::new(panel.x + 36., panel.y + 36., 568., body_height),
        body_style,
        c(0xf5f5f5, 0.75),
        true,
    );
    for (index, (target, label)) in [
        (Target::ConfirmDelete, delete_key),
        (Target::CancelDelete, "cancel"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::new(
            panel.x + 28.,
            panel.y + panel.h - 184. + index as f32 * 80.,
            panel.w - 56.,
            68.,
        );
        let focused = state.focus == target;
        let disabled = target == Target::ConfirmDelete && deleting;
        let label_style = text(20.8, 600, -0.02);
        let label_height = label_style.size * label_style.line_height;
        out.shape(
            rect,
            14.,
            if index == 0 {
                c(
                    0xd63b35,
                    if disabled {
                        0.15
                    } else if focused {
                        1.
                    } else {
                        0.25
                    },
                )
            } else {
                c(0xffffff, if focused { 0.96 } else { 0.10 })
            },
        );
        out.text(
            language.t(label),
            Rect::new(
                rect.x + 20.,
                rect.y + (rect.h - label_height) / 2.,
                rect.w - 40.,
                label_height,
            ),
            label_style,
            if index == 1 && focused {
                c(0x242424, 1.)
            } else {
                WHITE
            },
            true,
        );
        if !disabled {
            out.control(target, rect, false);
        }
    }
}

fn keyboard(out: &mut Scene, state: &State, assets: &Assets) {
    let language = state.preferences.language;
    let panel = Rect::new(350., 290., 1220., 530.);
    out.modal = Some(panel);
    out.shadow(panel, 27.2, 90., 20., 0.45);
    out.modal_surface(panel, 27.2);
    out.border(panel, 27.2, 1., c(0xffffff, 0.12));
    out.text(
        match state.keyboard_field {
            TextField::Location => language.t("cityPostcode"),
            TextField::InputName => language.t("inputName"),
            TextField::GreetingName => language.t("name"),
            TextField::Apps => language.t("findApp"),
        },
        Rect::new(389., 324., 1000., 44.),
        text(37.6, 500, -0.055).leading(1.1),
        WHITE,
        false,
    );
    let close = Rect::new(1497., 328., 33.6, 33.6);
    out.icon(assets, "close", close.inset(7.6), WHITE);
    out.control(Target::CloseDialog, close, false);
    if state.focus == Target::CloseDialog {
        out.border(close, 16.8, 2., WHITE);
    }
    out.glass(Rect::new(389., 390., 1142., 56.), 28.);
    out.icon(
        assets,
        "search",
        Rect::new(409., 408., 20., 20.),
        c(0xeeeeee, 0.73),
    );
    out.text(
        format!("{}|", state.editing_text()),
        Rect::new(446., 406., 1058., 25.),
        text(20.8, 400, -0.02),
        WHITE,
        false,
    );
    for (index, key) in KEYS.iter().enumerate() {
        let label = match *key {
            "Space" => language.t("space"),
            "Delete" => language.t("delete"),
            "Clear" => language.t("clear"),
            "Done" => language.t("done"),
            _ => key,
        };
        let rect = Rect::new(
            389. + (index % 10) as f32 * 115.6,
            474. + (index / 10) as f32 * 74.,
            101.6,
            60.,
        );
        let focused = state.focus == Target::Key(index);
        out.pill(rect, focused, false);
        let mut style = text(18.4, 550, -0.02);
        let width = assets.width(label, style);
        if width > rect.w - 12. {
            style.size *= (rect.w - 12.) / width;
        }
        out.text(
            label,
            Rect::new(rect.x, rect.y + 18., rect.w, 25.),
            style,
            if focused { c(0x2c2c2c, 1.) } else { WHITE },
            true,
        );
        out.control(Target::Key(index), rect, false);
    }
}

fn toast(out: &mut Scene, state: &State, assets: &Assets, notice: &str) {
    let start = out.draw.len();
    let notice = notice.trim_end_matches(['.', '。']);
    let style = text(20.8, 550, -0.02);
    let width = (assets.width(notice, style).ceil() + 42.).clamp(42., 1856.);
    let text_height =
        assets.lines(notice, style, width - 40.) as f32 * style.size * style.line_height;
    let height = 20. + text_height;
    let rect = Rect::new(960. - width / 2., 1080. - 51.2 - height, width, height);
    out.shadow(rect, 16., 18., 4., 0.06);
    out.glass(rect, 16.);
    out.text(
        notice,
        Rect::new(rect.x + 20., rect.y + 10., width - 40., text_height),
        style,
        WHITE,
        true,
    );
    if state.focus == Target::DismissNotice {
        out.border(rect, 16., 2., WHITE);
    }
    if state.overlay.is_none() {
        out.control(Target::DismissNotice, rect, false);
    }
    if !state.preferences.reduced_motion
        && let Some((_, opened)) = &state.notice
    {
        out.fade(start, (opened.elapsed().as_secs_f32() / 0.12).min(1.), 1.);
    }
}

/// A corner-less, borderless fill of the whole logical screen.
fn full_screen_fill(draw: &Draw) -> bool {
    let whole = |r: &Rect| r.x <= 0. && r.y <= 0. && r.x + r.w >= 1920. && r.y + r.h >= 1080.;
    match draw {
        Draw::Shape(rect, radius, border, _) => whole(rect) && *radius <= 0. && *border <= 0.,
        Draw::RoundedGradient(rect, radius, ..) => whole(rect) && *radius <= 0.,
        _ => false,
    }
}

/// Where the widgets actually draw (text as wide as its words, not its layout box), merged
/// into groups: items closer than a card's padding share one card or glow.
fn ink_groups(draws: &[Draw], assets: &Assets) -> Vec<Rect> {
    let mut groups: Vec<Rect> = Vec::new();
    for draw in draws {
        let rect = match draw {
            Draw::Text(label, rect, style, color, centered) if color[3] > 0. => {
                let width = assets.width(label, *style).min(rect.w);
                let x = if style.align_right {
                    rect.x + rect.w - width
                } else if *centered {
                    rect.x + (rect.w - width) / 2.
                } else {
                    rect.x
                };
                Rect::new(x, rect.y, width, rect.h)
            }
            Draw::Image(_, rect, ..)
            | Draw::TintedImage(_, rect, ..)
            | Draw::AppImage(_, rect, ..)
            | Draw::Shape(rect, ..)
            | Draw::Glass(rect, ..) => *rect,
            _ => continue,
        };
        if rect.w <= 0. || rect.h <= 0. {
            continue;
        }
        groups.push(rect);
        // Merge until no two groups lie within a card's padding of each other.
        let mut merged = true;
        while merged {
            merged = false;
            'outer: for a in 0..groups.len() {
                for b in a + 1..groups.len() {
                    let (x, y) = (groups[a].inset(-24.), groups[b].inset(-24.));
                    if x.x < y.x + y.w && y.x < x.x + x.w && x.y < y.y + y.h && y.y < x.y + x.h {
                        let (p, q) = (groups[a], groups[b]);
                        let left = p.x.min(q.x);
                        let top = p.y.min(q.y);
                        groups[a] = Rect::new(
                            left,
                            top,
                            (p.x + p.w).max(q.x + q.w) - left,
                            (p.y + p.h).max(q.y + q.h) - top,
                        );
                        groups.remove(b);
                        merged = true;
                        break 'outer;
                    }
                }
            }
        }
    }
    groups
}

/// One glass card per widget, hugging what it drew. With `connect`, widgets close to each other
/// share one card that follows each widget's own width, with rounded inner corners: a wide
/// greeting over a narrow forecast over wide notes gives a card wide, then narrow, then wide.
/// What a theme draws for joined panels: fill rects, frame strips, and the pieces whose
/// top-left corner is a real corner of the outline.
struct ThemeOutline {
    fill: Vec<Rect>,
    strips: Vec<Rect>,
    tabs: Vec<Rect>,
}

/// `rect` without `hole`, as up to four rects.
fn rect_minus(rect: Rect, hole: Rect) -> Vec<Rect> {
    let (x0, y0) = (rect.x.max(hole.x), rect.y.max(hole.y));
    let (x1, y1) = ((rect.x + rect.w).min(hole.x + hole.w), (rect.y + rect.h).min(hole.y + hole.h));
    if x1 <= x0 || y1 <= y0 {
        return vec![rect];
    }
    [
        Rect::new(rect.x, rect.y, rect.w, y0 - rect.y),
        Rect::new(rect.x, y1, rect.w, rect.y + rect.h - y1),
        Rect::new(rect.x, y0, x0 - rect.x, y1 - y0),
        Rect::new(x1, y0, rect.x + rect.w - x1, y1 - y0),
    ]
    .into_iter()
    .filter(|piece| piece.w > 0.01 && piece.h > 0.01)
    .collect()
}

/// One outline of `width` around pieces that meet at `joints`; with `step`, convex corners
/// step in by one block twice, as in pixel art.
fn theme_outline(pieces: &[Rect], joints: &[(usize, usize, bool)], width: f32, step: bool) -> ThemeOutline {
    let w = width;
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let inside = |rect: &Rect, (x, y): (f32, f32)| {
        x >= rect.x - 0.01 && x <= rect.x + rect.w + 0.01 && y >= rect.y - 0.01 && y <= rect.y + rect.h + 0.01
    };
    let mut out = ThemeOutline { fill: Vec::new(), strips: Vec::new(), tabs: Vec::new() };
    for (index, p) in pieces.iter().enumerate() {
        let (r, b) = (p.x + p.w, p.y + p.h);
        // A corner is convex when no other piece touches it.
        let convex = |pt: (f32, f32)| {
            !pieces.iter().enumerate().any(|(other, q)| other != index && inside(q, pt))
        };
        let corners = [convex((p.x, p.y)), convex((r, p.y)), convex((r, b)), convex((p.x, b))];
        // Each side's spans, without what a joined piece covers (less the frame, so inner
        // corners stay closed).
        let mut sides: [Vec<(f32, f32)>; 4] = [
            vec![(p.x, r)],
            vec![(p.y, b)],
            vec![(p.x, r)],
            vec![(p.y, b)],
        ];
        for &(first, second, vertical) in joints {
            let (side, other) = match (index == first, index == second, vertical) {
                (true, _, true) => (2, second),
                (_, true, true) => (0, first),
                (true, _, false) => (1, second),
                (_, true, false) => (3, first),
                _ => continue,
            };
            let q = pieces[other];
            let cut = if vertical { (q.x + w, q.x + q.w - w) } else { (q.y + w, q.y + q.h - w) };
            sides[side] = sides[side]
                .iter()
                .flat_map(|&(a, z)| {
                    if cut.1 <= a || cut.0 >= z {
                        vec![(a, z)]
                    } else {
                        [(a, cut.0.max(a)), (cut.1.min(z), z)]
                            .into_iter()
                            .filter(|(s, e)| e - s > 0.01)
                            .collect()
                    }
                })
                .collect();
        }
        // Where a side ends at a convex corner: the step (or the crossing side) takes it.
        let trim = if step { 2. * w } else { 0. };
        for (side, spans) in sides.iter().enumerate() {
            let (start_corner, end_corner) = match side {
                0 => (corners[0], corners[1]),
                1 => (corners[1], corners[2]),
                2 => (corners[3], corners[2]),
                _ => (corners[0], corners[3]),
            };
            let (lo, hi) = if side % 2 == 0 { (p.x, r) } else { (p.y, b) };
            // Vertical sides give way to the horizontal ones at convex corners.
            let cut = if side % 2 == 1 && !step { w } else { trim };
            for &(mut a, mut z) in spans {
                if start_corner && near(a, lo) {
                    a += cut;
                }
                if end_corner && near(z, hi) {
                    z -= cut;
                }
                if z - a <= 0.01 {
                    continue;
                }
                out.strips.push(match side {
                    0 => Rect::new(a, p.y, z - a, w),
                    1 => Rect::new(r - w, a, w, z - a),
                    2 => Rect::new(a, b - w, z - a, w),
                    _ => Rect::new(p.x, a, w, z - a),
                });
            }
        }
        let mut fill = vec![*p];
        for (corner, (cx, cy, sx, sy)) in
            [(p.x, p.y, 1., 1.), (r, p.y, -1., 1.), (r, b, -1., -1.), (p.x, b, 1., -1.)].into_iter().enumerate()
        {
            if !corners[corner] {
                continue;
            }
            if corner == 0 && sides[0].first().is_some_and(|&(a, _)| near(a, p.x)) {
                out.tabs.push(*p);
            }
            if !step {
                continue;
            }
            // The block one step in, and the two blocks of the notch outside it.
            let block = |dx: f32, dy: f32| {
                let x = if sx > 0. { cx + dx * w } else { cx - (dx + 1.) * w };
                let y = if sy > 0. { cy + dy * w } else { cy - (dy + 1.) * w };
                Rect::new(x, y, w, w)
            };
            out.strips.push(block(1., 1.));
            for hole in [block(0., 0.), block(1., 0.), block(0., 1.)] {
                fill = fill.into_iter().flat_map(|rect| rect_minus(rect, hole)).collect();
            }
        }
        out.fill.extend(fill);
    }
    if step {
        // Inner corners, where two pieces of different width meet, step too: the elbow
        // moves one block out into the empty corner, as the outer corners step in.
        for &(first, second, vertical) in joints {
            let (a, b) = (pieces[first], pieces[second]);
            // The seam, and each piece's extent along it: `a` before the seam, `b` after.
            let (seam, a_lo, a_hi, b_lo, b_hi) = if vertical {
                (a.y + a.h, a.x, a.x + a.w, b.x, b.x + b.w)
            } else {
                (a.x + a.w, a.y, a.y + a.h, b.y, b.y + b.h)
            };
            let mut corners = Vec::new();
            // (position along the seam, direction to the empty side along it, toward `b`?)
            if a_lo < b_lo - 0.01 {
                corners.push((b_lo, -1., 1.));
            } else if b_lo < a_lo - 0.01 {
                corners.push((a_lo, -1., -1.));
            }
            if a_hi > b_hi + 0.01 {
                corners.push((b_hi, 1., 1.));
            } else if b_hi > a_hi + 0.01 {
                corners.push((a_hi, 1., -1.));
            }
            for (along, e_along, e_across) in corners {
                // Corner point and the direction of the empty quadrant, as (x, y).
                let (cx, cy, ex, ey) = if vertical {
                    (along, seam, e_along, e_across)
                } else {
                    (seam, along, e_across, e_along)
                };
                let cell = |x: f32, y: f32| Rect::new(x, y, w, w);
                let x0 = if ex > 0. { cx - w } else { cx };
                let y0 = if ey > 0. { cy - w } else { cy };
                for hole in [cell(x0, y0), cell(x0 + ex * w, y0), cell(x0, y0 + ey * w)] {
                    out.strips = out.strips.iter().flat_map(|strip| rect_minus(*strip, hole)).collect();
                }
                out.strips.push(cell(x0 + ex * w, y0 + ey * w));
            }
        }
    }
    out
}

/// Widget cards: each box padded, and boxes close together joined into one card.
/// Returns the pieces (meeting exactly at their joints) and the joints.
fn widget_pieces(boxes: &[Rect], connect: bool) -> (Vec<Rect>, Vec<(usize, usize, bool)>) {
    const PAD: f32 = 24.;
    const RADIUS: f32 = 28.;
    const JOIN: f32 = 72.;
    let gap_y = |a: &Rect, b: &Rect| (b.y - (a.y + a.h)).max(a.y - (b.y + b.h));
    let gap_x = |a: &Rect, b: &Rect| (b.x - (a.x + a.w)).max(a.x - (b.x + b.w));
    let mut pieces: Vec<Rect> = boxes.iter().map(|rect| rect.inset(-PAD)).collect();
    let mut joints = Vec::new();
    if connect {
        for a in 0..boxes.len() {
            for b in a + 1..boxes.len() {
                let (ba, bb) = (&boxes[a], &boxes[b]);
                if ba.x < bb.x + bb.w && bb.x < ba.x + ba.w && gap_y(ba, bb) <= JOIN {
                    joints.push(if ba.y < bb.y { (a, b, true) } else { (b, a, true) });
                } else if ba.y < bb.y + bb.h && bb.y < ba.y + ba.h && gap_x(ba, bb) <= JOIN {
                    joints.push(if ba.x < bb.x { (a, b, false) } else { (b, a, false) });
                }
            }
        }
    }
    for &(f, s, vertical) in &joints {
        let (mut p, mut q) = (pieces[f], pieces[s]);
        if vertical {
            let split = ((boxes[f].y + boxes[f].h) + boxes[s].y) / 2.;
            p.h = split - p.y;
            q.h = q.y + q.h - split;
            q.y = split;
            if (p.x - q.x).abs() < 2. * RADIUS {
                let x = p.x.min(q.x);
                p.w += p.x - x;
                q.w += q.x - x;
                p.x = x;
                q.x = x;
            }
            let right = (p.x + p.w).max(q.x + q.w);
            if (p.x + p.w - (q.x + q.w)).abs() < 2. * RADIUS {
                p.w = right - p.x;
                q.w = right - q.x;
            }
        } else {
            let split = ((boxes[f].x + boxes[f].w) + boxes[s].x) / 2.;
            p.w = split - p.x;
            q.w = q.x + q.w - split;
            q.x = split;
            if (p.y - q.y).abs() < 2. * RADIUS {
                let y = p.y.min(q.y);
                p.h += p.y - y;
                q.h += q.y - y;
                p.y = y;
                q.y = y;
            }
            let bottom = (p.y + p.h).max(q.y + q.h);
            if (p.y + p.h - (q.y + q.h)).abs() < 2. * RADIUS {
                p.h = bottom - p.y;
                q.h = bottom - q.y;
            }
        }
        pieces[f] = p;
        pieces[s] = q;
    }
    (pieces, joints)
}

fn widget_cards(boxes: &[Rect], connect: bool, frost: f32) -> Vec<Draw> {
    const RADIUS: f32 = 28.;
    // Far enough that an edge moved out by it never shows.
    const FAR: f32 = 4000.;
    // How far a rounded inner corner reaches into the pieces, over their rims.
    const REACH: f32 = 14.;
    let glass_tint = c(0x202020, 0.96);
    let shade = c(0, frost.clamp(0., 0.9));
    let line = c(0xffffff, 0.14);
    let (pieces, joints) = widget_pieces(boxes, connect);
    let mut out = Vec::new();
    for piece in &pieces {
        out.push(Draw::Shadow(*piece, RADIUS, 24., c(0, 0.18)));
    }
    for piece in &pieces {
        out.extend([
            Draw::Glass(*piece, RADIUS, glass_tint),
            Draw::Shape(*piece, RADIUS, 0., shade),
            Draw::Shape(*piece, RADIUS, 1.2, line),
        ]);
    }
    // Each piece's outline with the sides that meet another piece moved far away: drawn
    // across a joint it has no rim, shade edge or border there.
    let joined = |index: usize| {
        let mut shape = pieces[index];
        for &(f, s, vertical) in &joints {
            match (index == f, index == s, vertical) {
                (true, _, true) => shape.h += FAR,
                (_, true, true) => {
                    shape.y -= FAR;
                    shape.h += FAR;
                }
                (true, _, false) => shape.w += FAR,
                (_, true, false) => {
                    shape.x -= FAR;
                    shape.w += FAR;
                }
                _ => {}
            }
        }
        shape
    };
    // A negative radius draws the outside of the shape: the glass of a rounded inner corner.
    let mut patch = |shape: Rect, area: Rect, radius: f32| {
        if area.w <= 0. || area.h <= 0. {
            return;
        }
        out.extend([
            Draw::GlassPart(shape, area, radius, glass_tint),
            Draw::ShapePart(shape, area, radius, 0., shade),
            Draw::ShapePart(shape, area, radius, 1.2, line),
        ]);
    };
    // The rounded inner corner at `corner`, reaching out towards (sx, sy), with `room` free.
    let fillet = |corner: (f32, f32), sx: f32, sy: f32, room: f32| {
        let r = RADIUS.min(room - RADIUS);
        if r < 4. {
            return None;
        }
        let centre = (corner.0 + sx * r, corner.1 + sy * r);
        let circle = Rect::new(centre.0 - r, centre.1 - r, 2. * r, 2. * r);
        let (x0, x1) = (corner.0 - sx * REACH, corner.0 + sx * r);
        let (y0, y1) = (corner.1 - sy * REACH, corner.1 + sy * r);
        let area = Rect::new(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs());
        Some((circle, area, r))
    };
    let mut fillets = Vec::new();
    for &(f, s, vertical) in &joints {
        let (p, q) = (pieces[f], pieces[s]);
        if vertical {
            let split = q.y;
            let (x0, x1) = (p.x.max(q.x), (p.x + p.w).min(q.x + q.w));
            patch(joined(f), Rect::new(x0, split - RADIUS, x1 - x0, RADIUS), RADIUS);
            patch(joined(s), Rect::new(x0, split, x1 - x0, RADIUS), RADIUS);
            let (pr, qr) = (p.x + p.w, q.x + q.w);
            if pr > qr {
                fillets.push(fillet((qr, split), 1., 1., pr - qr));
            } else if qr > pr {
                fillets.push(fillet((pr, split), 1., -1., qr - pr));
            }
            if p.x < q.x {
                fillets.push(fillet((q.x, split), -1., 1., q.x - p.x));
            } else if q.x < p.x {
                fillets.push(fillet((p.x, split), -1., -1., p.x - q.x));
            }
        } else {
            let split = q.x;
            let (y0, y1) = (p.y.max(q.y), (p.y + p.h).min(q.y + q.h));
            patch(joined(f), Rect::new(split - RADIUS, y0, RADIUS, y1 - y0), RADIUS);
            patch(joined(s), Rect::new(split, y0, RADIUS, y1 - y0), RADIUS);
            let (pb, qb) = (p.y + p.h, q.y + q.h);
            if p.y < q.y {
                fillets.push(fillet((split, q.y), 1., -1., q.y - p.y));
            } else if q.y < p.y {
                fillets.push(fillet((split, p.y), -1., -1., p.y - q.y));
            }
            if pb > qb {
                fillets.push(fillet((split, qb), 1., 1., pb - qb));
            } else if qb > pb {
                fillets.push(fillet((split, pb), -1., 1., qb - pb));
            }
        }
    }
    for (circle, area, r) in fillets.into_iter().flatten() {
        patch(circle, area, -r);
    }
    out
}

/// Helps a Home widget stand out from a bright background (Settings › Appearance).
fn widget_shadow(out: &mut Scene, state: &State, assets: &Assets, begin: usize) {
    use crate::model::WidgetShadow;
    let style = state.preferences.widget_shadow;
    if style == WidgetShadow::Off || begin >= out.draw.len() {
        return;
    }
    let strength = state.preferences.widget_shadow_strength.alpha();
    match style {
        WidgetShadow::Off => {}
        WidgetShadow::Glow => {
            let glows: Vec<_> = ink_groups(&out.draw[begin..], assets)
                .into_iter()
                .map(|group| Draw::Shadow(group.inset(-28.), 40., 70., c(0, 0.55 * strength)))
                .collect();
            out.draw.splice(begin..begin, glows);
        }
        WidgetShadow::Card => {
            let cards: Vec<_> = ink_groups(&out.draw[begin..], assets)
                .into_iter()
                .flat_map(|group| {
                    let rect = group.inset(-24.);
                    [
                        Draw::Shadow(rect, 28., 24., c(0, 0.18)),
                        Draw::Glass(rect, 28., c(0x202020, 0.96)),
                        Draw::Shape(rect, 28., 0., c(0, 0.16)),
                        Draw::Shape(rect, 28., 1.2, c(0xffffff, 0.14)),
                    ]
                })
                .collect();
            out.draw.splice(begin..begin, cards);
        }
        WidgetShadow::Soft | WidgetShadow::Outline => {
            let offsets: &[(f32, f32, f32)] = if style == WidgetShadow::Soft {
                &[
                    (0., 3., 0.35),
                    (0., 2., 0.45),
                    (1., 2., 0.3),
                    (-1., 2., 0.3),
                ]
            } else {
                &[
                    (-1.5, 0., 0.8),
                    (1.5, 0., 0.8),
                    (0., -1.5, 0.8),
                    (0., 1.5, 0.8),
                    (-1., -1., 0.6),
                    (1., -1., 0.6),
                    (-1., 1., 0.6),
                    (1., 1., 0.6),
                ]
            };
            let alpha = if style == WidgetShadow::Soft {
                strength
            } else {
                0.85
            };
            let mut index = begin;
            while index < out.draw.len() {
                let copies: Vec<Draw> = offsets
                    .iter()
                    .filter_map(|&(dx, dy, a)| {
                        let shift = |r: &Rect| Rect::new(r.x + dx, r.y + dy, r.w, r.h);
                        match &out.draw[index] {
                            Draw::Text(label, rect, text_style, color, centered) => {
                                Some(Draw::Text(
                                    label.clone(),
                                    shift(rect),
                                    *text_style,
                                    c(0, a * alpha * color[3]),
                                    *centered,
                                ))
                            }
                            Draw::Image(path, rect, radius, contain) => Some(Draw::TintedImage(
                                path.clone(),
                                shift(rect),
                                *radius,
                                *contain,
                                [0., 0., 0., a * alpha],
                            )),
                            Draw::TintedImage(path, rect, radius, contain, color) => {
                                Some(Draw::TintedImage(
                                    path.clone(),
                                    shift(rect),
                                    *radius,
                                    *contain,
                                    [0., 0., 0., a * alpha * color[3]],
                                ))
                            }
                            _ => None,
                        }
                    })
                    .collect();
                let count = copies.len();
                out.draw.splice(index..index, copies);
                index += count + 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_outline_joins_pieces_and_keeps_pixel_corners_clear() {
        // Two pieces stacked, the lower one narrower: one outline, no line between them.
        let pieces = [Rect::new(0., 0., 400., 100.), Rect::new(0., 100., 200., 100.)];
        let outline = theme_outline(&pieces, &[(0, 1, true)], 6., true);
        let crosses = |y: f32, x: f32| {
            outline.strips.iter().any(|r| r.y <= y && y < r.y + r.h && r.x <= x && x < r.x + r.w)
        };
        assert!(!crosses(98., 100.), "no frame where the pieces meet");
        assert!(crosses(97., 300.), "the frame under the wider piece");
        // Nothing is filled in the outer step of a pixel corner.
        let filled = |x: f32, y: f32| {
            outline.fill.iter().any(|r| r.x <= x && x < r.x + r.w && r.y <= y && y < r.y + r.h)
        };
        assert!(!filled(1., 1.) && !filled(8., 1.) && !filled(1., 8.));
        assert!(filled(200., 50.));
    }
    use crate::model::{Input, InputMode, Preferences, demo_inventory};

    #[test]
    fn move_arrows_are_centered_in_the_badge_and_app_card() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        state.set_inventory(demo_inventory(), None);
        let app = &state.inventory.apps[0];
        state.moving = Some(app.id.clone());
        for page in [Page::Home, Page::Apps] {
            state.page = page;
            for rect in [
                Rect::new(84., 700., 240., 140.),
                Rect::new(827.4, 400., 280., 160.),
            ] {
                let mut scene = Scene::new();
                tile(&mut scene, &state, &assets, app, rect, Some(rect));
                let indicator = scene
                    .draw
                    .iter()
                    .find_map(|draw| match draw {
                        Draw::Shape(rect, _, _, color) if *color == c(0x101318, 0.79) => {
                            Some(*rect)
                        }
                        _ => None,
                    })
                    .unwrap();
                let arrow = |name: &str| {
                    scene
                        .draw
                        .iter()
                        .find_map(|draw| match draw {
                            Draw::TintedImage(path, rect, ..)
                                if path == &assets.path(format!("ui-icons/{name}.lvec")) =>
                            {
                                Some(*rect)
                            }
                            _ => None,
                        })
                        .unwrap()
                };
                let left = arrow("left");
                let right = arrow("arrow");
                let center = (left.x + right.x + right.w) / 2.;
                assert!((center - indicator.x - indicator.w / 2.).abs() < 0.001);
                assert!((center - rect.x - rect.w / 2.).abs() < 0.001);
                assert!((left.x - indicator.x - 14.).abs() < 0.001);
                assert!(left.x + left.w < right.x);
                for arrow in [left, right] {
                    assert!(
                        (arrow.y + arrow.h / 2. - indicator.y - indicator.h / 2.).abs() < 0.001
                    );
                }
            }
        }
    }

    #[test]
    fn hungarian_home_renders_localized_date_and_honors_date_toggle() {
        let assets = assets();
        let mut state = State::new(Preferences {
            language: Language::Hu,
            ..Default::default()
        });
        state.set_inventory(demo_inventory(), None);
        let now = OffsetDateTime::parse(
            "2026-10-21T20:41:00+02:00",
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap();
        assert!(state.preferences.show_date);
        for visible in [true, false] {
            state.preferences.show_date = visible;
            let rendered = scene(&state, &assets, now);
            assert_eq!(
                rendered.draw.iter().any(|draw| matches!(draw,
                    Draw::Text(label, ..) if label == "2026. OKTÓBER 21., SZERDA"
                )),
                visible
            );
        }
    }

    #[test]
    fn header_clock_keeps_every_digit_on_one_line() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        for language in Language::ALL {
            state.preferences.language = language;
            for hour_24 in [false, true] {
                state.preferences.hour_24 = hour_24;
                for seconds in [false, true] {
                    state.preferences.show_seconds = seconds;
                    for (hour, minute, second) in [
                        (0, 0, 0),
                        (1, 11, 1),
                        (11, 31, 0),
                        (12, 0, 0),
                        (20, 41, 38),
                        (23, 59, 59),
                    ] {
                        let now = OffsetDateTime::UNIX_EPOCH
                            .replace_time(time::Time::from_hms(hour, minute, second).unwrap());
                        let expected = language.clock(now, hour_24, seconds);
                        let mut scene = Scene::new();
                        header(&mut scene, &state, &assets, now);
                        let (rect, style) = scene
                            .draw
                            .iter()
                            .find_map(|draw| match draw {
                                Draw::Text(label, rect, style, ..) if label == &expected => {
                                    Some((*rect, *style))
                                }
                                _ => None,
                            })
                            .unwrap();
                        let measured = assets.width(&expected, style);
                        assert!(
                            rect.w >= measured,
                            "{language:?}: {expected} wraps at {}px (needs {measured}px)",
                            rect.w
                        );
                        assert_eq!(style.size, 24.);
                        let button = scene.controls.last().unwrap().rect;
                        assert_eq!(button.x + button.w, 1836.);
                        assert_eq!(button.h, 64.);
                    }
                }
            }
        }
    }

    #[test]
    fn input_dropdown_rows_and_names_fit_every_language() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        let mut inventory = demo_inventory();
        // The longest status per card: renamed, no signal, no device, unknown cable.
        inventory.inputs[0].signal = Some(false);
        inventory.inputs.push(Input {
            id: "com.webos.app.hdmi4".into(),
            title: "HDMI 4".into(),
            port: "HDMI 4".into(),
            connected: None,
            signal: None,
        });
        state.set_inventory(inventory, None);
        state
            .preferences
            .set_input_name("com.webos.app.hdmi1", "PS5");
        // The widest custom name allowed (W is the widest test glyph) must ellipsize.
        let widest = "W".repeat(crate::model::INPUT_NAME_LIMIT);
        state
            .preferences
            .set_input_name("com.webos.app.hdmi2", &widest);
        for id in ["com.webos.app.hdmi3", "com.webos.app.hdmi4"] {
            state
                .preferences
                .input_modes
                .insert(id.into(), InputMode::On);
        }
        for language in Language::ALL {
            state.preferences.language = language;
            let mut scene = Scene::new();
            state.overlay = Some(Overlay::Inputs);
            corner_menu(&mut scene, &state, &assets);
            let cards: Vec<_> = scene
                .controls
                .iter()
                .filter(|control| matches!(control.target, Target::Input(_)))
                .map(|control| control.rect)
                .collect();
            assert_eq!(cards.len(), 4);
            assert!(cards.iter().all(|card| card.x == cards[0].x));
            assert!(
                cards
                    .windows(2)
                    .all(|pair| pair[0].y + pair[0].h < pair[1].y)
            );
            assert!(scene.draw.iter().any(|draw| matches!(
                draw,
                Draw::Text(value, _, style, ..) if value.starts_with('W') && value.ends_with('…')
                    && style.size == 18.
            )));
            for draw in &scene.draw {
                let Draw::Text(value, rect, style, ..) = draw else {
                    continue;
                };
                if !cards.iter().any(|card| {
                    rect.x >= card.x
                        && rect.x + rect.w <= card.x + card.w
                        && rect.y > card.y
                        && rect.y < card.y + card.h
                }) {
                    continue;
                }
                // One line, still readable from the couch.
                assert!(
                    assets.width(value, *style) <= rect.w,
                    "{language:?}: {value}"
                );
                assert!(
                    style.size >= 14.,
                    "{language:?}: {value} at {}px",
                    style.size
                );
            }
        }
    }

    #[test]
    fn playstation_input_aliases_allow_device_categories() {
        for label in [
            "PS5 Game Console",
            "ps4 game console",
            "Sony PS5 (Game Console)",
            "PS3 - Console",
            "PS2",
            "PS1",
            "PS 5",
            "PlayStation 5 Game Console",
        ] {
            assert_eq!(device_icon(label), "playstation", "{label}");
        }
        assert_eq!(device_icon("Game Console"), "console");
        assert_eq!(device_icon("PS50 Game Console"), "console");
        assert_eq!(device_icon("UPS5"), "hdmi");

        let mut input = demo_inventory().inputs.remove(0);
        input.title = "PS5 Game Console".into();
        assert_eq!(input_icon(&input, None), "playstation");
        assert_eq!(input_icon(&input, Some("Living room")), "playstation");
        input.title = "Game Console".into();
        assert_eq!(input_icon(&input, Some("PS5 Game Console")), "playstation");
        assert_eq!(input_icon(&input, Some("Xbox")), "xbox");
    }

    fn assets() -> Assets {
        Assets {
            font_theme: Default::default(),
            text_scale: Default::default(),
            root: PathBuf::new(),
            version: "test".into(),
            metrics: BTreeMap::from([
                (
                    "display-500".into(),
                    crate::font_metrics::Advances::Individual(BTreeMap::from([('W', 1.)])),
                ),
                (
                    "500".into(),
                    crate::font_metrics::Advances::Individual(BTreeMap::from([('W', 1.2)])),
                ),
                (
                    "fallback-500".into(),
                    crate::font_metrics::Advances::Individual(BTreeMap::from([
                        ('界', 1.),
                        ('한', 1.),
                    ])),
                ),
            ]),
            artwork: crate::app_artwork::Service::new(false),
        }
    }

    #[test]
    fn settings_breadcrumbs_use_equal_gaps_and_only_highlight_the_leaf() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        state.open(2);
        state.section = 2;
        state.subpage = Some(Subpage::DateFormat);
        for language in Language::ALL {
            state.preferences.language = language;
            for focused in [false, true] {
                state.focus = if focused {
                    Target::Sidebar(2)
                } else {
                    Target::Setting(1)
                };
                let mut scene = Scene::new();
                settings_sidebar(&mut scene, &state, &assets);
                let parts: Vec<_> = scene
                    .draw
                    .iter()
                    .filter_map(|draw| match draw {
                        Draw::Text(label, rect, style, color, _)
                            if (rect.y - 608.3).abs() < 0.001 =>
                        {
                            Some((label, rect, style, color))
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(parts.len(), 3);
                assert_eq!(parts[0].0, language.t("widgets"));
                assert_eq!(parts[1].0, language.t("greeting"));
                assert_eq!(parts[2].0, language.t("dateFormat"));
                assert_eq!(parts[0].3, parts[1].3);
                assert!(parts[2].3[3] > parts[1].3[3]);
                let chevrons: Vec<_> = scene
                    .draw
                    .iter()
                    .filter_map(|draw| match draw {
                        Draw::TintedImage(_, rect, _, _, color)
                            if (rect.y - 611.8).abs() < 0.001 =>
                        {
                            assert_eq!(color, parts[0].3);
                            Some(rect)
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(chevrons.len(), 2);
                for (index, chevron) in chevrons.iter().enumerate() {
                    let (label, rect, style, _) = parts[index];
                    let left_gap = chevron.x - rect.x - assets.width(label, *style);
                    let right_gap = parts[index + 1].1.x - chevron.x - chevron.w;
                    assert!((left_gap - 6.).abs() < 0.001);
                    assert!((right_gap - 6.).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn background_info_lines_sit_on_glass_and_the_colour_page_shows_every_style() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        state.open(2);
        state.section = crate::state::PICTURES_SECTION;
        state.subpage = Some(Subpage::Gallery);
        let mut scene = Scene::new();
        settings(&mut scene, &state, &assets);
        let line = state.preferences.language.t("nasNotSetUp");
        let rect = scene
            .draw
            .iter()
            .find_map(|draw| match draw {
                Draw::Text(value, rect, ..) if value == line => Some(*rect),
                _ => None,
            })
            .unwrap();
        let (x, y) = rect.center();
        assert!(
            scene
                .draw
                .iter()
                .any(|draw| matches!(draw, Draw::Glass(area, ..) if area.contains(x, y)))
        );
        // The row names the colour; its page shows every style as a large tile.
        state.section = 1;
        state.subpage = None;
        let mut scene = Scene::new();
        settings(&mut scene, &state, &assets);
        assert!(scene.draw.iter().any(|draw| matches!(draw,
            Draw::Text(value, ..) if value == crate::model::GRADIENT_STYLES[0].1)));
        state.subpage = Some(crate::state::Subpage::Colour("midnight".into()));
        let mut colours = Scene::new();
        settings(&mut colours, &state, &assets);
        let tiles = colours
            .draw
            .iter()
            .filter(|draw| {
                matches!(draw, Draw::Image(path, rect, ..)
                    if path.contains("thumbnails/") && rect.w > 200.)
            })
            .count();
        assert_eq!(tiles, crate::model::GRADIENT_STYLES.len());
    }
    #[test]
    fn slideshow_motion_and_tilt_always_cover_the_screen() {
        use crate::model::{MotionSpeed, SlideTransition};
        let mut state = State::new(Preferences::default());
        for (zoom, pan, tilt, speed) in [
            (6, 60, 0, MotionSpeed::Medium),
            (12, 100, 20, MotionSpeed::Fast),
            (0, 0, 20, MotionSpeed::Slow),
            (0, 100, 5, MotionSpeed::Medium),
        ] {
            state.preferences.slideshow_zoom = zoom;
            state.preferences.slideshow_pan = pan;
            state.preferences.slideshow_tilt_tenths = tilt;
            state.preferences.slideshow_speed = speed;
            for seed in [1u64, 7, 0xDEAD_BEEF, u64::MAX] {
                let show = crate::state::Slideshow {
                    changed: std::time::Instant::now(),
                    transition: SlideTransition::Crossfade,
                    count: 0,
                    seed,
                };
                let mut paths = std::collections::HashSet::new();
                for count in 0..12 {
                    for seconds in [0., 5., 12., 30., 400.] {
                        let (rect, angle) = slide_frame(&state, &show, count, seconds);
                        assert!(angle.abs() <= 2.01_f32.to_radians());
                        let (cx, cy) = (rect.x + rect.w / 2., rect.y + rect.h / 2.);
                        let (sin, cos) = (-angle).sin_cos();
                        for (x, y) in [(0., 0.), (1920., 0.), (0., 1080.), (1920., 1080.)] {
                            // The screen corner in the picture's own (upright) frame.
                            let (dx, dy) = (x - cx, y - cy);
                            let (u, v) = (dx * cos - dy * sin, dx * sin + dy * cos);
                            assert!(
                                u.abs() <= rect.w / 2. + 0.5 && v.abs() <= rect.h / 2. + 0.5,
                                "{zoom} {pan} {tilt} seed {seed} picture {count} at {seconds}"
                            );
                        }
                    }
                    paths.insert(format!("{:?}", slide_frame(&state, &show, count, 30.)));
                }
                if zoom > 0 || pan > 0 || tilt > 0 {
                    assert!(paths.len() > 6, "pictures share their paths");
                }
            }
        }
        state.preferences.reduced_motion = true;
        let show = crate::state::Slideshow {
            changed: std::time::Instant::now(),
            transition: SlideTransition::Crossfade,
            count: 0,
            seed: 3,
        };
        let (rect, angle) = slide_frame(&state, &show, 4, 10.);
        assert_eq!((rect.x, rect.y, rect.w, rect.h, angle), (0., 0., 1920., 1080., 0.));
    }
    #[test]
    fn greeting_widget_restores_legacy_names_on_home() {
        let assets = assets();
        for name in ["", "Ana"] {
            let preferences = serde_json::from_value(
                serde_json::json!({"greeting_name":name,"show_weather":false}),
            )
            .unwrap();
            let state = State::new(preferences);
            let mut scene = Scene::new();
            home(&mut scene, &state, &assets, OffsetDateTime::UNIX_EPOCH);
            let greeting = state.preferences.language.greeting(0, name);
            assert!(
                scene
                    .draw
                    .iter()
                    .any(|draw| matches!(draw, Draw::Text(value, ..) if value == &greeting))
            );
        }
    }

    #[test]
    fn long_localized_greetings_fit_on_one_line_without_changing_the_name() {
        let assets = assets();
        let base = text(90.4, 500, -0.065).leading(1.05);
        for language in Language::ALL {
            for hour in [2, 9, 15, 20] {
                for name in [
                    "W".repeat(40),
                    "界".repeat(40),
                    "한".repeat(40),
                    "Alexandra Catherine Elizabeth Montgomery".into(),
                ] {
                    let greeting = language.greeting(hour, &name);
                    let fitted = assets.fit_text(&greeting, base, 1500.);
                    assert!(fitted.size > 0. && fitted.size < base.size);
                    assert!(assets.width(&greeting, fitted) < 1500.);
                    assert_eq!(assets.lines(&greeting, fitted, 1500.), 1);
                    assert!(greeting.contains(&name));
                }
            }
        }
    }

    #[test]
    fn fitting_remeasures_when_shrinking_changes_the_optical_font() {
        let assets = assets();
        let greeting = "W".repeat(100);
        let fitted = assets.fit_text(&greeting, text(90.4, 500, -0.065), 1500.);
        assert!(fitted.size < 32.);
        assert!(assets.width(&greeting, fitted) < 1500.);
        assert_eq!(assets.lines(&greeting, fitted, 1500.), 1);
    }

    #[test]
    fn time_based_greeting_changes_preserve_weather_favorites_and_control_positions() {
        let assets = assets();
        for show_weather in [false, true] {
            let mut state = State::new(Preferences {
                show_weather,
                ..Preferences::default()
            });
            state.set_inventory(demo_inventory(), None);
            let mut original = Scene::new();
            home(&mut original, &state, &assets, OffsetDateTime::UNIX_EPOCH);
            let mut fitted = Scene::new();
            home(
                &mut fitted,
                &state,
                &assets,
                OffsetDateTime::UNIX_EPOCH + time::Duration::hours(15),
            );
            for (before, after) in original.draw.iter().zip(&fitted.draw) {
                if let (
                    Draw::Text(old, rect, old_style, ..),
                    Draw::Text(new, fitted_rect, style, ..),
                ) = (before, after)
                {
                    if old == new {
                        assert_eq!(
                            (rect.x, rect.y, rect.w, rect.h),
                            (fitted_rect.x, fitted_rect.y, fitted_rect.w, fitted_rect.h)
                        );
                        assert_eq!(old_style.size, style.size);
                    } else {
                        assert_eq!(new, &state.preferences.language.greeting(15, ""));
                        assert!(
                            (rect.y + rect.h / 2. - fitted_rect.y - fitted_rect.h / 2.).abs()
                                < 0.001
                        );
                        assert!(style.size * style.line_height <= fitted_rect.h);
                    }
                }
            }
            assert_eq!(original.controls.len(), fitted.controls.len());
            for (before, after) in original.controls.iter().zip(&fitted.controls) {
                assert_eq!(before.target, after.target);
                assert_eq!(
                    (before.rect.x, before.rect.y, before.rect.w, before.rect.h),
                    (after.rect.x, after.rect.y, after.rect.w, after.rect.h)
                );
            }
        }
    }

    #[test]
    fn legacy_widget_preferences_cannot_move_weather_or_favorites() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        state.set_inventory(demo_inventory(), None);
        let mut original = Scene::new();
        home(&mut original, &state, &assets, OffsetDateTime::UNIX_EPOCH);
        let weather_y = |scene: &Scene| {
            scene
                .controls
                .iter()
                .find(|control| control.target == Target::WeatherConfigure)
                .unwrap()
                .rect
                .y
        };
        let original_y = weather_y(&original);
        for show_date in [false, true] {
            for show_greeting in [false, true] {
                state.preferences.show_date = show_date;
                state.preferences.show_greeting = show_greeting;
                let mut rendered = Scene::new();
                home(&mut rendered, &state, &assets, OffsetDateTime::UNIX_EPOCH);
                assert_eq!(weather_y(&rendered), original_y);
                for control in original
                    .controls
                    .iter()
                    .filter(|control| matches!(control.target, Target::App(_) | Target::Input(_)))
                {
                    let other = rendered
                        .controls
                        .iter()
                        .find(|other| other.target == control.target)
                        .unwrap();
                    assert_eq!(
                        (control.rect.x, control.rect.y),
                        (other.rect.x, other.rect.y)
                    );
                }
                assert_eq!(rendered.draw.iter().any(|draw| matches!(draw, Draw::Text(label, ..) if label == &state.preferences.language.date(OffsetDateTime::UNIX_EPOCH))), show_date && show_greeting);
            }
        }
    }

    #[test]
    fn original_greeting_and_date_typography_fit_inside_four_column_footprint_in_every_language() {
        let assets = assets();
        for language in Language::ALL {
            for hour in [0, 9, 15, 20] {
                let state = State::new(Preferences {
                    language,
                    show_weather: false,
                    ..Preferences::default()
                });
                let now = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(hour);
                let mut rendered = Scene::new();
                home_widgets(&mut rendered, &state, &assets, now);
                for is_date in [true, false] {
                    let label = if is_date {
                        language.date(now)
                    } else {
                        language.greeting(now.hour(), "")
                    };
                    let (rect, style) = rendered
                        .draw
                        .iter()
                        .find_map(|draw| match draw {
                            Draw::Text(text, rect, style, ..) if text == &label => {
                                Some((*rect, *style))
                            }
                            _ => None,
                        })
                        .expect("The full localized widget label should fit without truncation");
                    let cell =
                        home_widget_rect(HomeWidget::Greeting, state.preferences.greeting_position);
                    assert!(rect.x >= cell.x && rect.y >= cell.y);
                    assert!(
                        rect.x + rect.w <= cell.x + cell.w && rect.y + rect.h <= cell.y + cell.h
                    );
                    assert_eq!(assets.lines(&label, style, rect.w), 1);
                    assert!(rect.h + 0.001 >= style.size * style.line_height);
                    if is_date {
                        assert_eq!(style.size, 18.4);
                        assert_eq!(style.weight, 600);
                        assert_eq!(style.tracking, 0.12);
                    } else {
                        assert_eq!(style.weight, 500);
                        assert_eq!(style.tracking, -0.065);
                        assert_eq!(style.line_height, 1.05);
                        if language == Language::En {
                            assert_eq!(style.size, 90.4);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn fixed_widget_spans_fit_above_dock_in_every_legal_position() {
        for widget in HomeWidget::ALL {
            for cell in 0..HOME_GRID_CELLS {
                let position = WidgetPosition::from_cell(cell).unwrap();
                if !position.fits(widget) {
                    continue;
                }
                let rect = home_widget_rect(widget, position);
                assert!(rect.x >= 84. && rect.x + rect.w <= 1836.);
                assert!(rect.y >= HOME_GRID_TOP && rect.y + rect.h <= 796.);
                assert_eq!(
                    rect.w,
                    match widget {
                        HomeWidget::Greeting | HomeWidget::Forecast | HomeWidget::Notes => 1160.,
                        HomeWidget::Weather => 568.,
                        _ => 272.,
                    }
                );
            }
        }
    }

    #[test]
    fn widget_previews_do_not_draw_a_placeholder_dock() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        state.open(2);
        state.section = WIDGETS_SECTION;
        for moving in [None, Some(HomeWidget::Greeting), Some(HomeWidget::Weather)] {
            state.subpage = moving.map(Subpage::WidgetPosition);
            state.focus = moving.map_or(Target::WidgetAdd, |widget| {
                Target::Choice(widget.default_position().cell())
            });
            let mut scene = Scene::new();
            widget_grid(&mut scene, &state, &assets, moving);
            let dock_top = widget_preview_top(&state) + 860. * 1120. / 1920.;
            assert!(
                !scene
                    .draw
                    .iter()
                    .any(|draw| matches!(draw, Draw::Shape(rect, ..) if rect.y >= dock_top))
            );
            assert!(
                !scene
                    .controls
                    .iter()
                    .any(|control| matches!(control.target, Target::App(_) | Target::DockApp(_)))
            );
        }
    }

    #[test]
    fn translated_weather_setup_actions_fit_without_truncation_in_every_style() {
        let assets = assets();
        for language in Language::ALL {
            for weather_style in crate::model::WeatherStyle::ALL {
                let state = State::new(Preferences {
                    language,
                    weather_style,
                    ..Preferences::default()
                });
                let mut scene = Scene::new();
                home_widgets(&mut scene, &state, &assets, OffsetDateTime::UNIX_EPOCH);
                let label = language.t("setWeatherLocation");
                let (rect, style) = scene
                    .draw
                    .iter()
                    .find_map(|draw| match draw {
                        Draw::Text(text, rect, style, ..) if text == label => Some((rect, style)),
                        _ => None,
                    })
                    .expect("The full localized setup action must remain visible");
                let cell =
                    home_widget_rect(HomeWidget::Weather, state.preferences.weather_position);
                assert!(rect.x >= cell.x && rect.y >= cell.y);
                assert!(rect.x + rect.w <= cell.x + cell.w && rect.y + rect.h <= cell.y + cell.h);
                assert!(style.size >= 24.);
                assert!(
                    rect.h
                        >= assets.lines(label, *style, rect.w) as f32
                            * style.size
                            * style.line_height
                );
                assert!(
                    scene
                        .controls
                        .iter()
                        .any(|control| control.target == Target::WeatherConfigure)
                );
            }
        }
    }

    #[test]
    fn widget_layouts_preserve_dock_and_weather_hit_targets() {
        let assets = assets();
        let mut state = State::new(Preferences::default());
        state.set_inventory(demo_inventory(), None);
        for style in crate::model::WeatherStyle::ALL {
            state.preferences.weather_style = style;
            for slot in 0..HOME_GRID_CELLS {
                let position = WidgetPosition::from_cell(slot).unwrap();
                if !position.fits(HomeWidget::Weather) {
                    continue;
                }
                state.preferences.weather_position = position;
                let mut rendered = Scene::new();
                home(&mut rendered, &state, &assets, OffsetDateTime::UNIX_EPOCH);
                let cell = home_widget_rect(HomeWidget::Weather, position);
                let control = rendered
                    .controls
                    .iter()
                    .find(|control| control.target == Target::WeatherConfigure)
                    .unwrap();
                assert_eq!(control.rect.x, cell.x);
                assert_eq!(control.rect.y, cell.y);
                assert!(
                    control.rect.y >= cell.y && control.rect.y + control.rect.h <= cell.y + cell.h
                );
                assert_eq!(control.rect.w, cell.w);
                assert!(
                    rendered
                        .controls
                        .iter()
                        .filter(|control| matches!(control.target, Target::App(_)))
                        .all(|control| control.rect.y == state.dock_y())
                );
            }
        }
    }
}
