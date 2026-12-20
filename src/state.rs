use crate::i18n::Language;
use crate::model::{
    App, CUSTOM_TILE_PREFIX, CustomTile, HOME_GRID_CELLS, HOME_GRID_COLUMNS, HomeWidget,
    INPUT_NAME_LIMIT, InputMode, Inventory, Preferences, WidgetPosition, clean_input_name,
};
use crate::text_rendering::TextRendering;
use crate::weather::{self, Unit};
use serde::Serialize;
use std::time::{Duration, Instant};

/// The settings scroll bar stays for this long after a scroll, the last part fading out.
const SCROLL_BAR_SHOWN: Duration = Duration::from_millis(2000);
const SCROLL_BAR_HOLD: f32 = 1.4;
pub const WIDGETS_SECTION: usize = 2;
pub const SYSTEM_SECTION: usize = 3;
pub const APPS_SECTION: usize = 4;
/// Settings › Apps: tiles a row.
pub const MANAGE_APPS_COLUMNS: usize = 4;
pub const INPUTS_SECTION: usize = 5;
pub const APPEARANCE_SECTION: usize = 6;
pub const SECTION_COUNT: usize = 8;

/// The bottom edge of the settings menu's last row: the app drawer and the widget grid end here.
pub fn menu_bottom() -> f32 {
    164.8 + (SECTION_COUNT - 1) as f32 * 84. + 72.
}
/// Settings › Pictures: the gallery, the NAS and uploads from the phone.
pub const PICTURES_SECTION: usize = 7;
/// Appearance toggles: accent on focus rings, on focused buttons, on the greeting headline.
pub const ACCENT_FOCUS_ROW: usize = 30;
pub const ACCENT_NAV_ROW: usize = 31;
pub const ACCENT_HEADLINE_ROW: usize = 32;
/// Appearance rows: widget shadow style and strength, render resolution.
pub const WIDGET_SHADOW_ROW: usize = 33;
pub const SHADOW_STRENGTH_ROW: usize = 34;
pub const RESOLUTION_ROW: usize = 35;
/// How many NAS pictures are kept ready on the TV.
pub const NAS_POOL_ROW: usize = 36;
/// Colour style of the built-in background (also the fallback).
/// Slideshow rows: start after, interval, transition, clock, picture name.
pub const SLIDESHOW_ROW: usize = 50;
pub const SLIDE_INTERVAL_ROW: usize = 51;
pub const SLIDE_TRANSITION_ROW: usize = 52;
pub const SLIDE_CLOCK_ROW: usize = 53;
pub const SLIDE_NAME_ROW: usize = 54;
pub const SLIDE_MOTION_ROW: usize = 55;
pub const SLIDE_SPEED_ROW: usize = 56;
pub const SLIDE_TILT_ROW: usize = 57;
pub const SLIDE_FILL_ROW: usize = 58;
pub const SLIDE_PAN_ROW: usize = 63;
pub const SLIDE_NOTES_ROW: usize = 64;
/// Widgets › Notes.
pub const NOTES_WIDTH_ROW: usize = 65;
pub const NOTES_HEIGHT_ROW: usize = 66;
pub const NOTES_ALL_ROW: usize = 67;
pub const NOTES_TEXT_ROW: usize = 68;
pub const NOTES_LINK_ROW: usize = 69;
/// Widgets › Greeting and › Forecast: their size.
pub const GREETING_WIDTH_ROW: usize = 71;
pub const GREETING_HEIGHT_ROW: usize = 72;
pub const FORECAST_WIDTH_ROW: usize = 73;
pub const FORECAST_HEIGHT_ROW: usize = 74;
pub const FORECAST_WEATHER_ROW: usize = 75;
pub const CONNECT_WIDGETS_ROW: usize = 76;
pub const GLASS_FROST_ROW: usize = 77;
pub const SLIDE_FADE_ROW: usize = 78;
pub const COLOR_EMOJI_ROW: usize = 79;
pub const NOTES_ALIGN_ROW: usize = 80;
/// Settings › Pictures › Gallery: opens the picture grid.
pub const GALLERY_ROW: usize = 81;
/// Settings › Appearance › Widget look › Theme filter (themes only).
pub const THEME_FILTER_ROW: usize = 82;
/// Settings › Background › Background filters › Vignette and Colour tone.
pub const VIGNETTE_ROW: usize = 83;
pub const TONE_ROW: usize = 84;
/// Settings › Appearance › Display › Text size.
pub const TEXT_SIZE_ROW: usize = 85;
/// Settings › Appearance › Widget look › Themed app icons (themes only).
pub const THEMED_ICONS_ROW: usize = 86;
/// Settings › Background › Background filters › Effect.
pub const EFFECT_ROW: usize = 87;
/// How long the remote rests on a settings row before its tooltip shows.
pub const TIP_DELAY: Duration = Duration::from_millis(1500);
/// The text sizes to choose from, in percent.
pub const TEXT_SIZES: [u8; 15] = [80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 135, 140, 145, 150];
/// Appearance › Style.
pub const STYLE_ROW: usize = 59;

/// The full-screen slideshow after a while without remote input.
#[derive(Clone, Debug)]
pub struct Slideshow {
    /// When the current picture appeared.
    pub changed: Instant,
    /// This picture's transition (Random is resolved per picture).
    pub transition: crate::model::SlideTransition,
    /// Pictures shown so far, so zoom and pan vary their direction.
    pub count: u32,
    /// Varies the motion paths from one slideshow to the next.
    pub seed: u64,
}
/// The choices for the kept-ready NAS pictures.
pub const NAS_POOL_SIZES: [u8; 4] = [0, 5, 10, 20];
/// System rows: phone setup (Home Assistant, NAS) and delete all data.
pub const PHONE_SETUP_ROW: usize = 40;
/// System › Phone & web settings.
pub const PHONE_LINK_ROW: usize = 60;
pub const PHONE_LINK_SHOW_ROW: usize = 61;
pub const PHONE_LINK_NEW_ROW: usize = 62;
/// System › Phone & web: a key for Home Assistant notes.
pub const HOME_ASSISTANT_ROW: usize = 70;
/// How long a Home Assistant alert shows large.
pub const ALERT_TIME: Duration = Duration::from_secs(15);
pub const RESET_ROW: usize = 41;
pub const SETTINGS_ORDER: [usize; SECTION_COUNT] = [
    0,
    APPS_SECTION,
    INPUTS_SECTION,
    1,
    PICTURES_SECTION,
    WIDGETS_SECTION,
    SYSTEM_SECTION,
    APPEARANCE_SECTION,
];
pub const SETTINGS_BOTTOM_PADDING: f32 = 64.;
/// Tiles per row on the Default colour page.
pub const COLOUR_COLUMNS: usize = 4;
pub const SETTINGS_LIST_BOTTOM_PADDING: f32 = 48.;
/// System row registering Luma as a TV input (luma-helper tv-input). Rows up to 16 are taken
/// (14 drawer app names, 15 drawer style, 16 attributions); 17 is reserved for web access.
pub const TV_INPUT_ROW: usize = 18;
/// App drawer row: the grid turns opaque before the motion ends (smooth_drawer_fade).
pub const SMOOTH_DRAWER_FADE_SETTING: usize = 19;
/// System row: open Luma at power-on when an HDMI input shows no picture (tv/power-on.sh).
pub const POWER_ON_ROW: usize = 20;
pub const APPS_COLUMNS: usize = 6;
pub const DRAWER_PADDING: f32 = 24.;
pub const DRAWER_NAME_TOP: f32 = 12.;
pub const DRAWER_NAME_HEIGHT: f32 = 28.;
/// Automatic inventory retries before the error shows: with the 6.5 s Luna timeout about 50 s.
pub const INVENTORY_RETRIES: u32 = 5;
pub const INVENTORY_RETRY_DELAY: Duration = Duration::from_secs(2);
pub const HOME_STRIP_LEFT: f32 = 84.;
// Six favourites in full inside the glass card, which keeps 24 px around them.
pub const HOME_STRIP_RIGHT: f32 = 1836.;
pub const HOME_TILE_WIDTH: f32 = 270.;
pub const HOME_TILE_PITCH: f32 = 296.4;
pub const HOME_DOCK_SLOTS: usize = 6;
pub const HOME_DOCK_PADDING: f32 = 24.;
/// Space for the line between the favorites and the input tiles in the dock.
pub const DOCK_DIVIDER: f32 = 26.4;
pub const BACKGROUND_FADE: f32 = 0.4;
pub const CYCLE_FADE: f32 = 1.6;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Whether LG lists Luma as a TV input. Read once when the System section first shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TvInput {
    #[default]
    Unknown,
    /// A status read or a change is running on the platform worker.
    Busy,
    Known(bool),
    /// The status read failed (e.g. no Homebrew root); selecting the row still tries to add it.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Page {
    Home,
    Apps,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Target {
    /// A row in System or Appearance that opens one of its grouped pages.
    Group(Group),
    /// A tile on the Default colour page: an index into GRADIENT_STYLES.
    Colour(usize),
    Nav(usize),
    InputsMenu,
    SettingsMenu,
    LumaSettings,
    TvSettings,
    /// Clock menu: a new background now.
    NextBackground,
    InstallUpdate,
    ConfirmUpdate,
    CheckUpdates,
    Recent(String),
    RecentEmpty,
    RecentRetry,
    App(String),
    DockApp(String),
    Input(String),
    Filter(usize),
    Search,
    Sidebar(usize),
    Setting(usize),
    Widget(usize),
    WidgetCell(usize),
    WidgetAdd,
    WidgetReset,
    AddWidget(HomeWidget),
    ConfigureWidget(HomeWidget),
    RemoveWidget(HomeWidget),
    MoveWidget(HomeWidget),
    DateToggle,
    GreetingWeather,
    GreetingName,
    GreetingNameReset,
    GreetingStyle,
    DateFormat,
    ClockFormat,
    ClockTimeFormat,
    Background(usize),
    UploadWallpaper,
    WallpaperCycle,
    WallpaperGradient,
    UseBackground,
    DeleteBackground,
    InputMode(String),
    InputRename,
    InputIcon,
    InputNameReset,
    Choice(usize),
    CloseDialog,
    Retry,
    DismissNotice,
    Option(usize),
    OpenApp,
    MoveApp,
    ConfirmDelete,
    CancelDelete,
    Key(usize),
    WeatherConfigure,
    WeatherLocation,
    WeatherTemperature,
    WeatherStyle,
    WeatherSize,
    WeatherShowLocation,
    WeatherShowIcon,
    WeatherIcons,
    Attributions,
    /// A note from the phone, in the order Home shows them; OK deletes it.
    Note(usize),
    AttributionText,
    WeatherQuery,
    WeatherSearch,
    WeatherClear,
    WeatherResult(usize),
    Tile(String),
    TileTest(String),
    TileRemove(String),
    TileEditor,
    WallpaperSource,
    /// Backgrounds › Select pictures: opens the NAS folder browser.
    NasBrowse,
    /// Backgrounds › Refresh NAS: read the NAS again now.
    NasRefresh,
    /// Backgrounds › Next background picture: a new random one from the chosen source now.
    NextWallpaper,
    /// Backgrounds › Picture fit: Fill, Fit or Stretch for NAS pictures that are not 16:9.
    WallpaperFit,
    /// Backgrounds › Default colour: left and right choose the gradient style.
    BackgroundColour,
    /// Backgrounds gallery: a NAS picture kept on the TV (the one on screen first).
    Cached(usize),
    /// NAS browser: Folders or All pictures.
    NasView,
    /// NAS browser: use the open folder (or, at the start, every picture).
    NasUseFolder,
    /// NAS browser: forget every chosen folder and picture.
    NasClear,
    /// NAS browser: a folder or picture in the grid.
    NasItem(usize),
    /// Appearance swatch: 0 is off, then solids, then gradients.
    Accent(usize),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn center(self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
    pub fn inset(self, n: f32) -> Self {
        Self::new(self.x + n, self.y + n, self.w - 2. * n, self.h - 2. * n)
    }
}

#[derive(Clone, Debug)]
pub struct Control {
    pub target: Target,
    pub rect: Rect,
    pub scrollable: bool,
}

#[derive(Clone, Debug)]
pub enum Overlay {
    UpdateConfirmation {
        version: String,
    },
    Inputs,
    Settings,
    Options {
        id: String,
        restore: Target,
    },
    Delete {
        id: String,
        restore: Target,
    },
    Recents {
        restore: Target,
    },
    Keyboard,
    SystemKeyboard,
    WallpaperUpload,
    TileEditor,
    PhoneSetup,
    /// The saved phone link as a QR code.
    PhoneLink,
    /// Confirmation before Settings › System › Delete all data.
    ResetData,
    BackgroundOptions {
        id: String,
        restore: Target,
    },
    BackgroundDelete {
        id: String,
        restore: Target,
    },
    WidgetOptions {
        cell: usize,
    },
    WidgetCatalog {
        cell: usize,
        restore: Target,
    },
}

/// The grouped pages of Settings › System and Settings › Appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Group {
    TvIntegration,
    Maintenance,
    About,
    Accent,
    WidgetLook,
    Slideshow,
    Display,
    Phone,
    /// Settings › Background › Background filters.
    BackgroundFilters,
}

impl Group {
    pub const SYSTEM: [Self; 4] = [Self::TvIntegration, Self::Phone, Self::Maintenance, Self::About];
    pub const APPEARANCE: [Self; 4] = [Self::Accent, Self::WidgetLook, Self::Slideshow, Self::Display];

    pub fn key(self) -> &'static str {
        match self {
            Self::TvIntegration => "tvIntegration",
            Self::Maintenance => "maintenance",
            Self::About => "about",
            Self::Accent => "accentColour",
            Self::WidgetLook => "widgetLook",
            Self::Slideshow => "slideshowGroup",
            Self::Display => "display",
            Self::Phone => "phoneWeb",
            Self::BackgroundFilters => "backgroundFilters",
        }
    }

    pub fn section(self) -> usize {
        if Self::SYSTEM.contains(&self) {
            SYSTEM_SECTION
        } else if self == Self::BackgroundFilters {
            1
        } else {
            APPEARANCE_SECTION
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Subpage {
    /// One grouped page of System or Appearance.
    Group(Group),
    /// Backgrounds › Default colour. Holds the colour to restore when left with Back.
    Colour(String),
    /// Appearance › Slideshow › Transitions: several can be chosen.
    Transitions,
    /// Widgets › Notes: size, how many, text size and the notes themselves.
    Notes,
    /// Widgets › Forecast: its size and the way to the weather settings it follows.
    Forecast,
    /// Appearance › Style, previewed while moving. Holds the style to restore with Back.
    Style(crate::model::UiStyle),
    WidgetPosition(HomeWidget),
    Greeting,
    GreetingStyle,
    DateFormat,
    Weather,
    Shortcuts,
    Clock,
    ClockFormat,
    TimeFormat,
    Input(String),
    InputIcons(String),
    /// Settings › Backgrounds › NAS pictures, showing this folder ("" is the start folder).
    Nas(String),
    /// Settings › Pictures › Gallery: every picture to choose from.
    Gallery,
    WeatherLocation,
    Temperature,
    WeatherStyle,
    Language,
    AppSorting,
    AppDrawerStyle,
    AppDrawer,
    RecentApps,
    TextRendering,
    WeatherIcons,
    Attributions,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum TextField {
    GreetingName,
    Apps,
    Location,
    InputName,
}

#[derive(Clone, Copy)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, PartialEq)]
pub enum Effect {
    Save,
    /// Read the app inventory again, keeping decoded icons of unchanged apps.
    Refresh,
    /// Refresh apps: read the inventory and every app icon again.
    Reload,
    Launch(String),
    Uninstall(String),
    DeleteWallpaper(String),
    /// Download a random NAS picture as the background.
    NasPick,
    /// Show this kept NAS picture (its folder name in the cache) as the background.
    NasShow(String),
    /// Read the NAS folder again.
    NasCheck,
    /// Remove every preference, upload and cache of this launcher.
    DeleteAllData,
    /// Phone setup saved new connection details: check them.
    ConnectionsChanged,
    /// Uploads from before the subtle gradient get their variant in the background.
    PrepareSubtleWallpapers,
    Recent {
        generation: u64,
        command: crate::recents::Command,
    },
    /// Fire-and-forget HTTP request for a custom tile, off the SDL thread.
    FireWebhook(CustomTile),
    Quit,
    /// Hold back the TV's screen saver (while the slideshow runs) or let it start.
    ScreenSaver(bool),
    Weather(weather::Command),
    /// Read (`None`) or change Luma's TV input registration.
    TvInput(Option<bool>),
    /// Read (`None`) or switch the power-on check (tv/power-on.sh).
    PowerOn(Option<bool>),
    UpdateDownload(String),
}

pub const KEYS: [&str; 40] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "Space",
    "Delete", "Clear", "Done",
];

pub struct State {
    pub widget_position_cell: usize,
    pub active_weather: HomeWidget,
    pub extra_weather: Vec<weather::Weather>,
    pub page: Page,
    pub focus: Target,
    pub inventory: Inventory,
    pub preferences: Preferences,
    pub query: String,
    pub filter: usize,
    pub section: usize,
    pub subpage: Option<Subpage>,
    pub scroll: f32,
    pub home_scroll: f32,
    pub drawer_visibility: f32,
    drawer_updated: Instant,
    /// The page and scroll the scroll bar last saw, and when it last changed.
    scroll_seen: (f32, usize, Option<Subpage>),
    scroll_shown: Option<Instant>,
    /// The settings row the remote rests on, and since when: its tooltip shows after a while.
    tip_focus: Option<(Target, Instant)>,
    pub tip_shown: bool,
    /// The C64 theme's blinking cursor: whether it shows right now.
    pub cursor_on: bool,
    cursor_started: Instant,
    input_status_visibility: std::collections::BTreeMap<String, f32>,
    pub overlay: Option<Overlay>,
    pub moving: Option<String>,
    pub loading: bool,
    /// Set by Refresh apps: the next inventory also reloads every app icon.
    pub reload_artwork: bool,
    /// System action consumed by the SDL loop, with disk work delegated to artwork's worker.
    pub reset_icon_cache: bool,
    pub launching: bool,
    pub uninstalling: Option<String>,
    pub notice: Option<(String, Instant)>,
    pub error: Option<String>,
    pub available_update: Option<String>,
    pub update_status: crate::update::Status,
    pub update_check_requested: bool,
    /// Inventory loads that failed in a row while no apps were shown yet.
    pub inventory_failures: u32,
    pub dirty: bool,
    pub pointer: bool,
    /// The control under the pointer right now; unlike focus, cleared when it leaves.
    pub hover: Option<Target>,
    pub pressed: Option<Target>,
    pub previous_background: Option<(String, Instant)>,
    pub background_fade: f32,
    pub wallpapers: Vec<crate::wallpapers::Wallpaper>,
    pub deleting_wallpaper: Option<String>,
    pub wallpaper_upload: Option<Result<crate::wallpapers::Session, String>>,
    pub tile_editor: Option<Result<crate::companion::Session, String>>,
    /// Luma update (Settings → System), driven by the update worker.
    pub update: crate::update::InstallStatus,
    pub panel_started: Option<Instant>,
    pub weather: weather::Weather,
    pub greetings: crate::greetings::Engine,
    /// Uploaded backgrounds' size and the volume's free space.
    pub wallpaper_storage: Option<(u64, Option<u64>)>,
    /// How the current background arrived: source, milliseconds until drawn, name.
    pub wallpaper_load: Option<(&'static str, u64, String)>,
    /// A background change waiting for its first draw: started, source, name.
    pub wallpaper_pending: Option<(Instant, &'static str, String)>,
    /// Prepared NAS pictures (current and the one it may fade from).
    pub nas_wallpapers: Vec<crate::wallpapers::Wallpaper>,
    /// Last NAS check or pick: picture count, or what went wrong.
    /// What the NAS folder holds, or why it could not be read.
    pub nas_catalog: Option<Result<crate::webdav::Catalog, String>>,
    /// Why the last NAS picture could not be shown.
    pub nas_error: Option<String>,
    /// NAS pictures whose preview is in the cache, with the preview's file.
    pub nas_previews: std::collections::HashMap<String, String>,
    pub nas_busy: bool,
    /// NAS pictures kept ready on the TV, oldest first, with their NAS paths.
    pub nas_kept: Vec<(crate::wallpapers::Wallpaper, String)>,
    /// Refresh NAS was chosen and the new listing has not arrived yet.
    pub nas_refreshing: bool,
    /// The full-screen slideshow, while it runs.
    pub slideshow: Option<Slideshow>,
    /// The last remote, pointer or keyboard input.
    pub idle_since: Instant,
    pub phone_setup: Option<Result<crate::companion::Session, String>>,
    /// Notes and own lines from the phone link.
    pub phone: crate::phone_link::PhoneData,
    /// The phone link's address while it is on.
    pub phone_link: Option<Result<crate::companion::Session, String>>,
    /// Notes changed here: save and show them to the page.
    pub phone_changed: bool,
    /// New link was chosen: make a new token.
    pub phone_new_link: bool,
    /// Home Assistant on or off was chosen: the main loop makes or removes its key.
    pub home_assistant_toggle: bool,
    /// A Home Assistant alert, shown large for a moment (also over the slideshow).
    pub alert: Option<(String, Instant)>,
    /// What changed since the version last seen: (version, lines), newest first. OK closes.
    pub patch_notes: Option<Vec<(String, Vec<String>)>>,
    /// The phone's greeting lines changed: the greeting engine reads them again.
    pub greetings_edited: bool,
    /// Effects for workers the generic effect handler does not own (NAS, reset).
    pub deferred: Vec<Effect>,
    pub keyboard_field: TextField,
    pub input_name: String,
    pub recents: crate::recents::Recents,
    pub tv_input: TvInput,
    /// The power-on check's switch; the same read-once states as the TV input row.
    pub power_on: TvInput,
}

impl State {
    pub fn widget_weather(&self, widget: HomeWidget) -> &weather::Weather {
        match widget {
            HomeWidget::ExtraWeather(i) => &self.extra_weather[usize::from(i)],
            _ => &self.weather,
        }
    }
    pub fn widget_weather_mut(&mut self, widget: HomeWidget) -> &mut weather::Weather {
        match widget {
            HomeWidget::ExtraWeather(i) => &mut self.extra_weather[usize::from(i)],
            _ => &mut self.weather,
        }
    }
    pub fn new(preferences: Preferences) -> Self {
        Self {
            page: Page::Home,
            focus: Target::Nav(0),
            inventory: Inventory::default(),
            preferences,
            query: String::new(),
            filter: 0,
            section: 0,
            subpage: None,
            scroll: 0.,
            home_scroll: 0.,
            drawer_visibility: 0.,
            drawer_updated: Instant::now(),
            scroll_seen: (0., 0, None),
            scroll_shown: None,
            tip_focus: None,
            tip_shown: false,
            cursor_on: true,
            cursor_started: Instant::now(),
            input_status_visibility: std::collections::BTreeMap::new(),
            overlay: None,
            moving: None,
            loading: false,
            reload_artwork: false,
            reset_icon_cache: false,
            launching: false,
            uninstalling: None,
            notice: None,
            error: None,
            available_update: None,
            update_status: crate::update::Status::Unchecked,
            update_check_requested: false,
            inventory_failures: 0,
            dirty: true,
            pointer: false,
            hover: None,
            pressed: None,
            previous_background: None,
            background_fade: BACKGROUND_FADE,
            wallpapers: vec![],
            deleting_wallpaper: None,
            wallpaper_upload: None,
            tile_editor: None,
            update: crate::update::InstallStatus::default(),
            panel_started: None,
            weather: weather::Weather::default(),
            greetings: crate::greetings::Engine::default(),
            wallpaper_storage: None,
            wallpaper_load: None,
            wallpaper_pending: None,
            nas_wallpapers: vec![],
            nas_catalog: None,
            nas_error: None,
            nas_previews: std::collections::HashMap::new(),
            nas_busy: false,
            nas_kept: vec![],
            nas_refreshing: false,
            slideshow: None,
            idle_since: Instant::now(),
            phone_setup: None,
            phone: Default::default(),
            phone_link: None,
            phone_changed: false,
            phone_new_link: false,
            home_assistant_toggle: false,
            alert: None,
            patch_notes: None,
            greetings_edited: true,
            deferred: vec![],
            active_weather: HomeWidget::Weather,
            widget_position_cell: 0,
            extra_weather: (0..HOME_GRID_CELLS)
                .map(|_| weather::Weather::default())
                .collect(),
            keyboard_field: TextField::Apps,
            input_name: String::new(),
            recents: crate::recents::Recents::default(),
            tv_input: TvInput::Unknown,
            power_on: TvInput::Unknown,
        }
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
        self.dirty = true;
    }

    pub fn update_response(&mut self, result: Result<Option<String>, String>) {
        match result {
            Ok(latest) => {
                let announce = latest.is_some() && latest != self.available_update;
                self.available_update = latest;
                self.update_status = crate::update::Status::Checked;
                if announce {
                    self.notify(self.preferences.language.t("updateAvailable"));
                }
            }
            Err(error) => {
                eprintln!("Luma update check: {error}");
                self.update_status = crate::update::Status::Failed;
            }
        }
        if matches!(self.focus, Target::CheckUpdates | Target::InstallUpdate) {
            let target = if self.available_update.is_some() {
                Target::InstallUpdate
            } else {
                Target::CheckUpdates
            };
            if self.focus != target {
                self.focus = target;
                self.pressed = None;
            }
        }
        self.dirty = true;
    }

    pub fn update_busy(&self) -> bool {
        self.update_status == crate::update::Status::Checking
            || matches!(
                self.update,
                crate::update::InstallStatus::Downloading(_)
                    | crate::update::InstallStatus::Installing(_)
            )
    }

    pub fn install_response(&mut self, response: crate::update::Response) {
        use crate::update::{InstallStatus, Response};
        match response {
            Response::Progress(percent) => self.update = InstallStatus::Downloading(percent),
            Response::Installing(version) => {
                self.update = InstallStatus::Installing(version);
                self.notify(self.preferences.language.t("updateRestart"));
            }
            Response::Finished(result) => {
                self.available_update = None;
                match result {
                    Ok(()) => {
                        self.update = InstallStatus::Idle;
                        // This process may still run the old executable. Recheck rather
                        // than claim that its in-memory version was replaced.
                        self.update_status = crate::update::Status::Unchecked;
                    }
                    Err(error) => {
                        eprintln!("Luma update: {error}");
                        self.update = InstallStatus::Failed(error);
                        self.update_status = crate::update::Status::Failed;
                        self.notify(self.preferences.language.t("updateError"));
                    }
                }
                if self.focus == Target::InstallUpdate {
                    self.focus = Target::CheckUpdates;
                    self.pressed = None;
                }
            }
        }
        self.dirty = true;
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        let goal = if self.page == Page::Apps { 1. } else { 0. };
        let dt = now
            .duration_since(self.drawer_updated)
            .as_secs_f32()
            .min(0.05);
        self.drawer_updated = now;
        self.animate_input_status(dt);
        if self.page == Page::Settings {
            let seen = (self.scroll, self.section, self.subpage.clone());
            if seen != self.scroll_seen {
                self.scroll_seen = seen;
                self.scroll_shown = Some(now);
                self.dirty = true;
            }
        }
        // The C64 theme's cursor blinks, as on the real screen; steady with reduced motion.
        if self.preferences.ui_style == crate::model::UiStyle::C64 && self.slideshow.is_none() {
            let on = self.preferences.reduced_motion
                || (now.duration_since(self.cursor_started).as_millis() / 530) % 2 == 0;
            if on != self.cursor_on {
                self.cursor_on = on;
                self.dirty = true;
            }
        }
        // A tooltip once the remote rests on a settings row.
        if self.page == Page::Settings && self.overlay.is_none() && !self.pointer {
            if self.tip_focus.as_ref().is_none_or(|(target, _)| *target != self.focus) {
                if self.tip_shown {
                    self.dirty = true;
                }
                self.tip_focus = Some((self.focus.clone(), now));
                self.tip_shown = false;
            } else if !self.tip_shown
                && self.tip_focus.as_ref().is_some_and(|(_, since)| now.duration_since(*since) >= TIP_DELAY)
            {
                self.tip_shown = true;
                self.dirty = true;
            }
        } else if self.tip_focus.take().is_some() && self.tip_shown {
            self.tip_shown = false;
            self.dirty = true;
        }
        if let Some(shown) = self.scroll_shown {
            self.dirty = true;
            if now.duration_since(shown) >= SCROLL_BAR_SHOWN {
                self.scroll_shown = None;
            }
        }
        if self.drawer_visibility != goal {
            self.drawer_visibility = if self.preferences.reduced_motion {
                goal
            } else {
                let step = dt / 0.3;
                if goal > self.drawer_visibility {
                    (self.drawer_visibility + step).min(goal)
                } else {
                    (self.drawer_visibility - step).max(goal)
                }
            };
            self.dirty = true;
        }
        let recents_open = self.recents_open();
        if recents_open || self.recents.visibility > 0. {
            self.dirty |= self.recents.animate(
                recents_open,
                self.preferences.reduced_motion,
                self.pointer,
                Instant::now(),
            );
        }
        if let Some(start) = self.panel_started {
            self.dirty = true;
            let duration = if self.overlay.is_some() { 120 } else { 150 };
            if self.preferences.reduced_motion || start.elapsed() >= Duration::from_millis(duration)
            {
                self.panel_started = None;
            }
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, start)| start.elapsed() < Duration::from_millis(120))
            && !self.preferences.reduced_motion
        {
            self.dirty = true;
        }
        // Slideshow zoom, pan and tilt move on every frame, not only during the transition.
        if self.slideshow.is_some() && self.preferences.slideshow_moves() {
            self.dirty = true;
        }
        if let Some((_, start)) = &self.previous_background {
            self.dirty = true;
            if self.preferences.reduced_motion
                || start.elapsed().as_secs_f32() >= self.background_fade
            {
                self.previous_background = None;
            }
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, start)| start.elapsed() > Duration::from_secs(5))
        {
            self.notice = None;
            self.dirty = true;
        }
        if let Some((_, start)) = &self.alert {
            // Fades in and out: redraw while it shows.
            self.dirty = true;
            if start.elapsed() > ALERT_TIME {
                self.alert = None;
            }
        }
    }

    /// After an update, what changed since the version last seen. A fresh install, with no
    /// earlier preferences, starts without them.
    pub fn check_patch_notes(&mut self, fresh_install: bool) {
        let current = env!("CARGO_PKG_VERSION");
        if self.preferences.seen_version == current {
            return;
        }
        let notes = if fresh_install {
            Vec::new()
        } else {
            patch_notes_since(&self.preferences.seen_version, current, self.preferences.language.code())
        };
        if notes.is_empty() {
            self.preferences.seen_version = current.to_owned();
        } else {
            self.patch_notes = Some(notes);
            self.dirty = true;
        }
    }

    fn close_patch_notes(&mut self) -> Vec<Effect> {
        self.patch_notes = None;
        self.preferences.seen_version = env!("CARGO_PKG_VERSION").to_owned();
        self.dirty = true;
        vec![Effect::Save]
    }

    pub fn input_status_active(&self, id: &str) -> bool {
        let target = Target::Input(id.into());
        (!self.pointer && self.focus == target)
            || (self.pointer && self.hover.as_ref() == Some(&target))
            || self.pressed.as_ref() == Some(&target)
    }

    #[cfg(test)]
    pub fn input_status_progress(&self, id: &str) -> f32 {
        let goal = if self.input_status_active(id) { 1. } else { 0. };
        let t = if self.preferences.reduced_motion {
            goal
        } else {
            self.input_status_visibility
                .get(id)
                .copied()
                .unwrap_or(goal)
        };
        t * t * (3. - 2. * t)
    }

    pub(crate) fn animate_input_status(&mut self, dt: f32) {
        self.input_status_visibility
            .retain(|id, _| self.inventory.inputs.iter().any(|input| &input.id == id));
        for input in &self.inventory.inputs {
            let goal = if self.input_status_active(&input.id) {
                1.
            } else {
                0.
            };
            let value = self
                .input_status_visibility
                .entry(input.id.clone())
                .or_insert(goal);
            if *value != goal {
                *value = if self.preferences.reduced_motion {
                    goal
                } else if goal > *value {
                    (*value + dt / 0.16).min(goal)
                } else {
                    (*value - dt / 0.16).max(goal)
                };
                self.dirty = true;
            }
        }
    }

    pub fn page_index(&self) -> usize {
        match self.page {
            Page::Home => 0,
            Page::Apps => 1,
            Page::Settings => 2,
        }
    }

    pub fn animating(&self) -> bool {
        (self.drawer_visibility != if self.page == Page::Apps { 1. } else { 0. })
            || (!self.preferences.reduced_motion
                && self.input_status_visibility.iter().any(|(id, value)| {
                    *value != if self.input_status_active(id) { 1. } else { 0. }
                }))
            || ((self.recents_open() || self.recents.visibility > 0.)
                && (self.recents.visibility != if self.recents_open() { 1. } else { 0. }
                    || self.recents.cards_animating(self.pointer)))
            || self.previous_background.is_some()
            || self.panel_started.is_some()
            || self.scroll_shown.is_some()
            || (self.slideshow.is_some() && self.preferences.slideshow_moves())
            || (!self.preferences.reduced_motion
                && self
                    .notice
                    .as_ref()
                    .is_some_and(|(_, start)| start.elapsed() < Duration::from_millis(120)))
    }

    /// Home's lifecycle relaunch returns directly to Home, even from an overlay.
    /// A phone companion page (QR code) is open; it closes when Luma loses focus.
    pub fn companion_open(&self) -> bool {
        matches!(
            self.overlay,
            Some(
                Overlay::WallpaperUpload
                    | Overlay::TileEditor
                    | Overlay::PhoneSetup
                    | Overlay::PhoneLink
            )
        )
    }

    pub fn return_home(&mut self) -> Vec<Effect> {
        // Commit keyboard drafts before open() clears their settings subpage.
        let pending = self.finish_text_input();
        self.recents.pending = None;
        self.recents.visibility = 0.;
        self.recents.closing_focus = None;
        self.wallpaper_upload = None;
        self.pointer = false;
        self.hover = None;
        self.pressed = None;
        self.open(0);
        // A system relaunch reveals Home directly, not the previous app's drawer
        // closing over it. Ordinary navigation keeps its open/close animation.
        self.drawer_visibility = 0.;
        pending
    }

    pub fn open(&mut self, index: usize) {
        self.weather.cancel_search();
        self.page = match index {
            1 => Page::Apps,
            2 => Page::Settings,
            _ => Page::Home,
        };
        self.focus = Target::Nav(self.page_index());
        self.scroll = 0.;
        if self.page == Page::Home {
            self.home_scroll = 0.;
        }
        self.query.clear();
        self.filter = 0;
        self.overlay = None;
        self.moving = None;
        self.subpage = None;
        self.panel_started = None;
        if self.page == Page::Home {
            self.focus = self.first_content();
        } else if self.page == Page::Settings {
            self.section = 0;
            self.focus = Target::Sidebar(0);
        }
        self.drawer_updated = Instant::now();
        if self.preferences.reduced_motion {
            self.drawer_visibility = if self.page == Page::Apps { 1. } else { 0. };
        }
        self.dirty = true;
    }

    pub fn managing_apps(&self) -> bool {
        self.page == Page::Settings && self.section == APPS_SECTION && self.subpage.is_none()
    }

    pub fn drawer_progress(&self) -> f32 {
        let t = self.drawer_visibility;
        t * t * (3. - 2. * t)
    }

    /// The fading grid's opacity. With smooth_drawer_fade it is opaque from 70% of the motion
    /// on: translucent cards cost the GPU their whole backdrop and shadow, so a shorter fade
    /// keeps the motion's last frames on the opaque path.
    pub fn drawer_content_alpha(&self) -> f32 {
        if self.preferences.smooth_drawer_fade {
            (self.drawer_progress() / 0.7).min(1.)
        } else {
            self.drawer_progress()
        }
    }

    pub fn dock_y(&self) -> f32 {
        // Leave 35 px below the glass (its 24 px card padding included); the drawer's
        // first row stays below the screen edge until the drawer opens.
        let home_y = 1080. - 35. - 24. - 154.4;
        home_y - (home_y - 164.8) * self.drawer_progress()
    }

    pub fn apps(&self) -> Vec<&App> {
        if self.page == Page::Home {
            return self.dock_apps();
        }
        self.app_list(self.page == Page::Apps)
    }

    pub fn drawer_apps(&self) -> Vec<&App> {
        self.app_list(true)
    }

    /// Count successful app launches only, never inputs, system actions or preview cards.
    pub fn record_app_launch(&mut self, id: &str) -> Vec<Effect> {
        if !self.inventory.apps.iter().any(|app| app.id == id)
            || crate::scroll_preview::is_placeholder(id)
            || self.preferences.custom_tile(id).is_some()
        {
            return vec![];
        }
        let count = self
            .preferences
            .app_launch_counts
            .entry(id.into())
            .or_default();
        *count = count.saturating_add(1);
        self.dirty = true;
        vec![Effect::Save]
    }

    fn app_list(&self, drawer: bool) -> Vec<&App> {
        let ids = self.preferences.favorites(&self.inventory.apps);
        let dock = if drawer { self.dock_apps() } else { vec![] };
        let mut apps: Vec<_> = self
            .inventory
            .apps
            .iter()
            .filter(|app| {
                (self.managing_apps() || !self.preferences.hidden.contains(&app.id))
                    && (!drawer || !dock.iter().any(|pinned| pinned.id == app.id))
            })
            .collect();
        apps.sort_by_cached_key(|app| {
            let rank = ids
                .iter()
                .position(|id| id == &app.id)
                .unwrap_or(usize::MAX);
            (rank, self.preferences.app_sort_key(app))
        });
        apps
    }

    pub fn favorite_apps(&self) -> Vec<&App> {
        self.preferences
            .favorites(&self.inventory.apps)
            .iter()
            .filter(|id| !self.preferences.hidden.contains(id))
            .filter_map(|id| self.inventory.apps.iter().find(|app| &app.id == id))
            .collect()
    }

    /// The favorites in the dock: only the chosen ones, the dock shrinks to fit them.
    pub fn dock_apps(&self) -> Vec<&App> {
        self.favorite_apps()
    }

    /// Inputs shown as tiles after the favorites on Home: switched on, not hidden from Home.
    pub fn dock_inputs(&self) -> Vec<&crate::model::Input> {
        if self.page != Page::Home {
            return vec![];
        }
        self.inventory
            .inputs
            .iter()
            .filter(|input| self.preferences.input_on_home(input))
            .collect()
    }

    /// Width the input tiles add to the dock: a divider, then one tile per input.
    pub fn dock_inputs_width(&self) -> f32 {
        let count = self.dock_inputs().len();
        if count == 0 {
            0.
        } else {
            DOCK_DIVIDER + count as f32 * HOME_TILE_PITCH
        }
    }

    pub fn content_viewport(&self) -> Rect {
        // The app drawer ends level with the settings menu's last row, so it lines up with
        // the other pages; a section added to the menu moves it down with it.
        let bottom = if self.page == Page::Apps { menu_bottom() } else { 1080. };
        Rect::new(64., 108.8, 1792., bottom - 108.8)
    }

    /// How visible the settings scroll bar is: shown after a scroll or a page change, then
    /// fading out.
    pub fn scroll_bar_alpha(&self) -> f32 {
        let Some(shown) = self.scroll_shown else {
            return 0.;
        };
        let elapsed = shown.elapsed().as_secs_f32();
        let fade = SCROLL_BAR_SHOWN.as_secs_f32() - SCROLL_BAR_HOLD;
        (1. - (elapsed - SCROLL_BAR_HOLD).max(0.) / fade).clamp(0., 1.)
    }

    /// The settings page's scroll range: its top, its visible height and how far it scrolls.
    pub fn scroll_range(&self, controls: &[Control]) -> (f32, f32, f32) {
        let backgrounds = self.backgrounds_page();
        let bottom = self.scroll_bottom();
        let max = controls
            .iter()
            .filter(|c| c.scrollable)
            .map(|c| c.rect.y + c.rect.h + self.scroll - bottom)
            .fold(0., f32::max);
        let top = if backgrounds {
            self.backgrounds_viewport().y
        } else {
            120.8
        };
        (top, bottom - top, max.max(0.))
    }

    fn scroll_bottom(&self) -> f32 {
        let viewport = self.content_viewport();
        viewport.y + viewport.h
            - if self.page == Page::Settings {
                if self.subpage == Some(Subpage::Language)
                    || self.subpage == Some(Subpage::Gallery)
                    || ((self.section == 1 || self.section == APPS_SECTION)
                        && self.subpage.is_none())
                {
                    SETTINGS_LIST_BOTTOM_PADDING
                } else {
                    SETTINGS_BOTTOM_PADDING
                }
            } else if self.page == Page::Apps {
                // Scroll card-only hit regions far enough to reveal their names too.
                DRAWER_PADDING
                    + if self.preferences.show_drawer_app_names {
                        DRAWER_NAME_TOP + DRAWER_NAME_HEIGHT
                    } else {
                        0.
                    }
            } else {
                12.
            }
    }

    /// The favourites' glass card: their tiles scroll, draw and take pointer input only inside it.
    pub fn favorites_viewport(&self) -> Rect {
        // dock_apps backfills from all visible apps. For pointer/wheel events we
        // only need the number of occupied slots, not their sorted order.
        self.dock_viewport_for(self.dock_apps().len().min(HOME_DOCK_SLOTS))
    }

    /// Left and right edge of the favorites' tiles inside the dock card.
    pub fn home_strip(&self) -> (f32, f32) {
        let card = self.dock_viewport_for(HOME_DOCK_SLOTS);
        (
            card.x + HOME_DOCK_PADDING,
            card.x + card.w - HOME_DOCK_PADDING,
        )
    }

    pub fn dock_viewport_for(&self, count: usize) -> Rect {
        let content = self.content_viewport();
        let tiles = if (1..HOME_DOCK_SLOTS).contains(&count) {
            HOME_TILE_WIDTH + (count - 1) as f32 * HOME_TILE_PITCH
        } else {
            // Retain the six-slot viewport for overflow and the loading/empty UI.
            HOME_STRIP_RIGHT - HOME_STRIP_LEFT
        };
        // Input tiles follow the favorites; the whole card stays centred. With inputs, the
        // favorites keep as many whole tiles as fit in the six-slot width and scroll the rest.
        let extra = self.dock_inputs_width();
        let room = HOME_STRIP_RIGHT - HOME_STRIP_LEFT - extra;
        let fitting = ((room + HOME_TILE_PITCH - HOME_TILE_WIDTH) / HOME_TILE_PITCH)
            .floor()
            .max(1.);
        let tiles = tiles.min(HOME_TILE_WIDTH + (fitting - 1.) * HOME_TILE_PITCH);
        let width = tiles + 2. * HOME_DOCK_PADDING;
        Rect::new((1920. - width - extra) / 2., content.y, width, content.h)
    }

    pub fn apps_viewport(&self) -> Rect {
        let content = self.content_viewport();
        // Let scrolling cards continue behind the floating dock, up to its card edge.
        let top = 164.8;
        Rect::new(content.x, top, content.w, content.y + content.h - top)
    }

    pub fn drawer_grid_top(&self) -> f32 {
        // Pinned artwork height, glass inset, then the matching outer list padding.
        164.8 + 154.4 + 24. + DRAWER_PADDING
    }

    pub fn app_settings_viewport(&self) -> Rect {
        Rect::new(620., 148.8, 1160., 1080. - 148.8)
    }

    /// The Backgrounds page scrolls as a whole, below the header.
    pub fn backgrounds_viewport(&self) -> Rect {
        self.app_settings_viewport()
    }

    /// The Background page, and the Gallery: both scroll as a whole inside their clip.
    fn backgrounds_page(&self) -> bool {
        self.page == Page::Settings
            && ((self.section == 1 && self.subpage.is_none())
                || self.subpage == Some(Subpage::Gallery))
    }

    pub fn attributions_viewport(&self) -> Rect {
        Rect::new(640., 164.8, 1120., 1080. - 164.8 - SETTINGS_BOTTOM_PADDING)
    }

    fn scroll_attributions(&mut self, controls: &[Control], delta: f32) {
        let viewport = self.attributions_viewport();
        let height = controls
            .iter()
            .find(|control| control.target == Target::AttributionText)
            .map_or(viewport.h, |control| control.rect.h);
        self.scroll = (self.scroll + delta).clamp(0., (height - viewport.h).max(0.));
        self.dirty = true;
    }

    pub fn hit_test(&self, controls: &[Control], x: f32, y: f32) -> Option<Target> {
        controls
            .iter()
            .rev()
            .find(|control| {
                // Moving presentations are not pointer targets until they reach their layout.
                if matches!(
                    control.target,
                    Target::App(_) | Target::DockApp(_) | Target::Input(_)
                ) && ((self.page == Page::Apps && self.drawer_visibility < 1.)
                    || (self.page == Page::Home && self.drawer_visibility > 0.))
                {
                    return false;
                }
                let viewport = if control.target == Target::AttributionText {
                    self.attributions_viewport()
                } else if (self.page == Page::Home && matches!(control.target, Target::App(_)))
                    || matches!(control.target, Target::DockApp(_))
                {
                    self.favorites_viewport()
                } else if self.backgrounds_page() && control.scrollable {
                    self.backgrounds_viewport()
                } else if self.managing_apps() && matches!(control.target, Target::App(_)) {
                    self.app_settings_viewport()
                } else if self.page == Page::Apps {
                    self.apps_viewport()
                } else {
                    self.content_viewport()
                };
                control.rect.contains(x, y) && (!control.scrollable || viewport.contains(x, y))
            })
            .map(|control| control.target.clone())
    }

    /// Returns whether this wheel event scrolled favorites, so a pending card press is cancelled.
    pub fn wheel_scroll(
        &mut self,
        controls: &[Control],
        position: Option<(f32, f32)>,
        x: i32,
        y: i32,
    ) -> bool {
        if self.page == Page::Settings
            && self.subpage == Some(Subpage::Attributions)
            && self.overlay.is_none()
        {
            if position.is_none_or(|(x, y)| self.attributions_viewport().contains(x, y)) {
                self.scroll_attributions(controls, -y as f32 * 90.);
                self.pointer = true;
            }
            return false;
        }
        let backgrounds = self.backgrounds_page();
        if self.managing_apps()
            && position.is_some_and(|(x, y)| !self.app_settings_viewport().contains(x, y))
        {
            return false;
        }
        if backgrounds && position.is_some_and(|(x, y)| !self.backgrounds_viewport().contains(x, y))
        {
            return false;
        }
        let over_favorites = (self.page == Page::Home || self.page == Page::Apps)
            && position.is_some_and(|(x, y)| {
                self.favorites_viewport().contains(x, y)
                    && controls.iter().any(|control| {
                        (self.page == Page::Home && matches!(control.target, Target::App(_))
                            || matches!(control.target, Target::DockApp(_)))
                            && control.rect.contains(x, y)
                    })
            });
        let favorites =
            (self.page == Page::Home || self.page == Page::Apps) && (x != 0 || over_favorites);
        if favorites {
            self.scroll_favorites((if x != 0 { x } else { -y }) as f32 * HOME_TILE_PITCH);
        } else {
            let (_, _, max) = self.scroll_range(controls);
            self.scroll = (self.scroll - y as f32 * 90.).clamp(0., max);
        }
        self.pointer = true;
        self.dirty = true;
        favorites
    }

    pub fn scroll_favorites(&mut self, delta: f32) {
        let count = self.dock_apps().len();
        let content = if count == 0 {
            0.
        } else {
            (count - 1) as f32 * HOME_TILE_PITCH + HOME_TILE_WIDTH
        };
        let (left, right) = self.home_strip();
        let max = (content - (right - left)).max(0.);
        let next = (self.home_scroll + delta).clamp(0., max);
        if next != self.home_scroll {
            self.home_scroll = next;
            self.dirty = true;
        }
    }

    /// The saved app list from the last run, shown until the TV's own list arrives.
    /// Loading stays on, so nothing treats the list as final.
    pub fn show_cached_apps(&mut self, apps: Vec<App>) {
        if apps.is_empty() || !self.inventory.apps.is_empty() {
            return;
        }
        self.inventory.apps = apps;
        self.sync_custom_tiles();
        self.dirty = true;
    }

    pub fn set_inventory(&mut self, next: Inventory, warning: Option<String>) {
        self.inventory.apps = next.apps;
        self.sync_custom_tiles();
        if let Some(warning) = warning {
            self.notify(warning);
        } else {
            self.inventory.inputs = next.inputs;
        }
        self.loading = false;
        self.error = None;
        self.inventory_failures = 0;
        self.dirty = true;
        self.reconcile_focus();
    }

    /// Replace only input status; leave installed apps, artwork and saved preferences alone.
    pub fn set_inputs(&mut self, inputs: Vec<crate::model::Input>) {
        if self.inventory.inputs == inputs {
            return;
        }
        self.inventory.inputs = inputs;
        self.dirty = true;
        self.reconcile_focus();
        let missing = |id: &str| !self.inventory.inputs.iter().any(|input| input.id == id);
        if self.page == Page::Settings
            && (matches!(&self.subpage, Some(Subpage::Input(id) | Subpage::InputIcons(id)) if missing(id))
                || matches!(&self.focus, Target::InputMode(id) if missing(id)))
        {
            self.section = INPUTS_SECTION;
            self.subpage = None;
            self.scroll = 0.;
            self.focus = self
                .inventory
                .inputs
                .first()
                .map_or(Target::Sidebar(INPUTS_SECTION), |input| {
                    Target::InputMode(input.id.clone())
                });
        }
    }

    /// A failed inventory load. Right after a cold boot, or when the TV is short of memory, the
    /// Homebrew service that reads the inventory can take longer than one request allows. While
    /// no apps are shown yet, the screen keeps loading and the caller retries after the returned
    /// delay; the error and its Retry button only appear once those retries are used up.
    /// Custom tiles come from preferences, not the TV, so they don't count as loaded apps.
    pub fn inventory_failed(&mut self, error: String) -> Option<Duration> {
        self.dirty = true;
        let no_tv_apps = self
            .inventory
            .apps
            .iter()
            .all(|app| app.id.starts_with(CUSTOM_TILE_PREFIX));
        if no_tv_apps && self.inventory_failures < INVENTORY_RETRIES {
            self.inventory_failures += 1;
            return Some(INVENTORY_RETRY_DELAY);
        }
        self.inventory_failures = 0;
        self.loading = false;
        self.error = Some(error);
        None
    }

    /// Custom webhook tiles are never read from the TV. They are merged into
    /// the inventory on every refresh and edit, so favoriting, hiding and
    /// search treat them like any other app.
    pub fn sync_custom_tiles(&mut self) {
        self.inventory
            .apps
            .retain(|app| !app.id.starts_with(CUSTOM_TILE_PREFIX));
        self.inventory.apps.extend(self.preferences.custom_apps());
        self.dirty = true;
    }

    pub fn reconcile_focus(&mut self) {
        if self.page == Page::Home {
            self.scroll_favorites(0.);
        }
        if let Target::App(id) = &self.focus
            && !self.apps().iter().any(|app| &app.id == id)
        {
            self.focus = self.first_content();
        }
        if let Target::DockApp(id) = &self.focus
            && !self.dock_apps().iter().any(|app| &app.id == id)
        {
            self.focus = self.first_content();
        }
        if let Target::Input(id) = &self.focus
            && !self.inventory.inputs.iter().any(|input| {
                &input.id == id
                    && if self.page == Page::Home && self.overlay.is_none() {
                        self.preferences.input_on_home(input)
                    } else {
                        self.preferences.input_visible(input)
                    }
            })
        {
            self.focus = self.first_input_target();
        }
        if matches!(self.overlay, Some(Overlay::Inputs))
            && self.focus == Target::InputsMenu
            && let Some(input) = self
                .inventory
                .inputs
                .iter()
                .find(|input| self.preferences.input_visible(input))
        {
            self.focus = Target::Input(input.id.clone());
        }
    }

    pub fn first_content(&self) -> Target {
        match self.page {
            Page::Home => self
                .apps()
                .get(((self.home_scroll - 0.01).max(0.) / HOME_TILE_PITCH).ceil() as usize)
                .map(|app| Target::App(app.id.clone()))
                .unwrap_or(if self.error.is_some() {
                    Target::Retry
                } else if self.preferences.weather_visible()
                    && self.preferences.weather_location.is_none()
                {
                    Target::WeatherConfigure
                } else {
                    Target::SettingsMenu
                }),
            // The drawer grid starts with the connected inputs.
            Page::Apps => self
                .drawer_targets()
                .into_iter()
                .next()
                .or_else(|| {
                    self.dock_apps()
                        .first()
                        .map(|app| Target::DockApp(app.id.clone()))
                })
                .unwrap_or(Target::SettingsMenu),
            Page::Settings => Target::Sidebar(0),
        }
    }

    /// The header's first control: inputs are tiles now, so it is the clock and settings.
    pub fn first_input_target(&self) -> Target {
        Target::SettingsMenu
    }

    /// Connected inputs, the first tiles of the app drawer (also those kept off Home).
    pub fn drawer_inputs(&self) -> Vec<&crate::model::Input> {
        self.inventory
            .inputs
            .iter()
            .filter(|input| self.preferences.input_visible(input))
            .collect()
    }

    /// The app drawer's grid in order: connected inputs, then the apps.
    pub fn drawer_targets(&self) -> Vec<Target> {
        self.drawer_inputs()
            .into_iter()
            .map(|input| Target::Input(input.id.clone()))
            .chain(
                self.drawer_apps()
                    .into_iter()
                    .map(|app| Target::App(app.id.clone())),
            )
            .collect()
    }

    pub fn focus(&mut self, target: Target, controls: &[Control]) {
        if matches!(self.subpage, Some(Subpage::WidgetPosition(_)))
            && let Target::Choice(cell) = target
        {
            self.widget_position_cell = cell;
        }
        self.pointer = false;
        self.focus = target;
        self.reveal_focus(controls);
        if let Target::Sidebar(section) = self.focus {
            if self.subpage == Some(Subpage::WeatherLocation) {
                self.weather.cancel_search();
            }
            self.section = section;
            self.subpage = None;
        }
        self.dirty = true;
    }

    /// Remote focus is revealed after layout changes, including hide/reorder.
    /// Pointer paths deliberately do not call this method.
    pub fn reveal_focus(&mut self, controls: &[Control]) -> bool {
        let previous = self.scroll;
        let previous_home = self.home_scroll;
        if let Some(control) = controls.iter().find(|c| c.target == self.focus) {
            if (self.page == Page::Home && matches!(self.focus, Target::App(_)))
                || matches!(self.focus, Target::DockApp(_))
            {
                let (left, right) = self.home_strip();
                if control.rect.x < left {
                    self.home_scroll += control.rect.x - left;
                } else if control.rect.x + control.rect.w > right {
                    self.home_scroll += control.rect.x + control.rect.w - right;
                }
            }
            if matches!(
                self.focus,
                Target::Nav(_)
                    | Target::InputsMenu
                    | Target::Input(_)
                    | Target::SettingsMenu
                    | Target::LumaSettings
                    | Target::Filter(_)
                    | Target::Search
                    | Target::Sidebar(_)
            ) {
                self.scroll = 0.;
            } else if control.scrollable
                && !matches!(self.focus, Target::DockApp(_) | Target::AttributionText)
                && self.page != Page::Home
            {
                let top = if self.managing_apps() {
                    self.app_settings_viewport().y + 16.
                } else if self.backgrounds_page() {
                    self.backgrounds_viewport().y + 16.
                } else if self.page == Page::Apps {
                    // Remote focus stays below the dock even though cards can draw behind it.
                    self.drawer_grid_top() - 8.
                } else {
                    120.8
                };
                if control.rect.y < top {
                    self.scroll = (self.scroll + control.rect.y - top).max(0.);
                }
                let bottom = self.scroll_bottom();
                if control.rect.y + control.rect.h > bottom {
                    self.scroll += control.rect.y + control.rect.h - bottom;
                }
            }
        }
        if self.page == Page::Home || self.page == Page::Apps {
            self.scroll_favorites(0.);
        }
        if self.scroll != previous || self.home_scroll != previous_home {
            self.dirty = true;
        }
        self.scroll != previous || self.home_scroll != previous_home
    }

    /// Hover and pointer-down must not move the control before pointer-up.
    pub fn pointer_focus(&mut self, target: Target) {
        if matches!(self.subpage, Some(Subpage::WidgetPosition(_)))
            && let Target::Choice(cell) = target
        {
            self.widget_position_cell = cell;
        }
        if !self.pointer {
            self.dirty = true;
        }
        self.pointer = true;
        if self.focus == target {
            return;
        }
        if let Target::Sidebar(section) = target {
            if self.subpage == Some(Subpage::WeatherLocation) {
                self.weather.cancel_search();
            }
            if self.section != section || self.subpage.is_some() {
                self.scroll = 0.;
            }
            self.section = section;
            self.subpage = None;
        }
        self.focus = target;
        self.dirty = true;
    }

    pub fn hidden_count(&self) -> usize {
        self.inventory
            .apps
            .iter()
            .filter(|app| self.preferences.hidden.contains(&app.id))
            .count()
    }

    pub fn background_count(&self) -> usize {
        self.background_ids().count()
    }

    pub fn cycle_wallpaper(&mut self, now: u64) -> bool {
        let ids: Vec<_> = self
            .background_ids()
            .filter(|id| self.deleting_wallpaper.as_deref() != Some(*id))
            .map(str::to_owned)
            .collect();
        let current = self.preferences.background.clone();
        let next = crate::wallpaper_cycle::shuffle(
            &ids,
            &mut self.preferences.shown_backgrounds,
            &current,
        );
        self.preferences.wallpaper_changed = now;
        let Some(id) = next else {
            return false;
        };
        self.wallpaper_pending = Some((Instant::now(), "TV", String::new()));
        if self.preferences.reduced_motion {
            self.previous_background = None;
        } else {
            self.previous_background = Some((self.preferences.background.clone(), Instant::now()));
            self.background_fade = CYCLE_FADE;
        }
        self.preferences.background = id;
        self.slide_changed();
        self.dirty = true;
        true
    }

    /// A new random background from the chosen source. TV pictures change at once; a NAS
    /// picture is requested from the NAS worker (the returned effect).
    pub fn pick_wallpaper(&mut self, now: u64) -> Vec<Effect> {
        use crate::model::WallpaperSource;
        if self.preferences.wallpaper_source == WallpaperSource::Colour {
            return vec![];
        }
        // Theme art: the theme's next own picture.
        let art = self.preferences.ui_style.theme_art();
        if self.preferences.wallpaper_source == WallpaperSource::Theme && !art.is_empty() {
            let at = art.iter().position(|id| *id == self.preferences.gradient_style);
            let next = art[at.map_or(0, |at| (at + 1) % art.len())];
            self.preferences.gradient_style = next.to_owned();
            self.preferences.wallpaper_changed = now;
            self.dirty = true;
            return vec![Effect::Save];
        }
        let nas = self.preferences.webdav.configured()
            && !self.nas_busy
            && match self.preferences.wallpaper_source {
                WallpaperSource::Tv | WallpaperSource::Theme | WallpaperSource::Colour => false,
                WallpaperSource::Nas => true,
                WallpaperSource::Mixed => {
                    self.wallpapers.is_empty() || crate::wallpaper_cycle::coin()
                }
            };
        if nas {
            self.preferences.wallpaper_changed = now;
            self.nas_busy = true;
            self.wallpaper_pending = Some((Instant::now(), "NAS", String::new()));
            return vec![Effect::NasPick];
        }
        if self.cycle_wallpaper(now) {
            vec![Effect::Save]
        } else {
            vec![]
        }
    }

    /// Whether the slideshow should start: long enough without input, nothing open.
    pub fn slideshow_due(&self) -> bool {
        let after = self.preferences.slideshow_after;
        after > 0
            && self.slideshow.is_none()
            && self.overlay.is_none()
            && self.moving.is_none()
            && !self.text_input_active()
            && self.idle_since.elapsed() >= Duration::from_secs(u64::from(after) * 60)
    }

    /// Starts the full-screen slideshow with the picture on screen.
    pub fn start_slideshow(&mut self) -> Vec<Effect> {
        self.slideshow = Some(Slideshow {
            changed: Instant::now(),
            transition: self.slide_transition(),
            count: 0,
            seed: crate::wallpaper_cycle::random_u64(),
        });
        self.pressed = None;
        self.dirty = true;
        vec![Effect::ScreenSaver(true)]
    }

    /// Any input ends the slideshow; Luma is as it was before.
    pub fn end_slideshow(&mut self) -> Vec<Effect> {
        self.idle_since = Instant::now();
        if self.slideshow.take().is_none() {
            return vec![];
        }
        self.previous_background = None;
        self.dirty = true;
        vec![Effect::ScreenSaver(false)]
    }

    /// Whether the slideshow should show its next picture now.
    pub fn slide_due(&self) -> bool {
        self.slideshow.as_ref().is_some_and(|show| {
            show.changed.elapsed()
                >= Duration::from_secs(u64::from(self.preferences.slideshow_interval))
        }) && !self.nas_busy
            && self.previous_background.is_none()
    }

    /// One of the chosen transitions, at random.
    fn slide_transition(&self) -> crate::model::SlideTransition {
        let chosen = &self.preferences.slideshow_transitions;
        if chosen.is_empty() {
            return crate::model::SlideTransition::Crossfade;
        }
        chosen[(crate::wallpaper_cycle::random_u64() % chosen.len() as u64) as usize]
    }

    /// The fit for NAS pictures: Fill while the slideshow runs with Fill screen on.
    pub fn picture_fit(&self) -> crate::model::WallpaperFit {
        if self.slideshow.is_some() && self.preferences.slideshow_fill {
            crate::model::WallpaperFit::Fill
        } else {
            self.preferences.wallpaper_fit
        }
    }

    /// A new picture is on screen: the slideshow times the next one from here.
    fn slide_changed(&mut self) {
        let transition = self.slide_transition();
        if let Some(show) = &mut self.slideshow {
            show.changed = Instant::now();
            show.count += 1;
            show.transition = transition;
            self.background_fade = self.preferences.slide_fade();
        }
    }

    /// A NAS picture is ready: show it.
    pub fn nas_ready(&mut self, item: crate::wallpapers::Wallpaper, name: String) {
        self.nas_busy = false;
        let id = item.id.clone();
        self.nas_wallpapers
            .retain(|known| known.directory.exists() && known.id != id);
        self.nas_wallpapers.push(item);
        while self.nas_wallpapers.len() > 2 {
            self.nas_wallpapers.remove(0);
        }
        if self.preferences.reduced_motion {
            self.previous_background = None;
        } else {
            self.previous_background = Some((self.preferences.background.clone(), Instant::now()));
            self.background_fade = CYCLE_FADE;
        }
        self.preferences.background = id;
        if let Some((started, source, _)) = self.wallpaper_pending.take() {
            self.wallpaper_pending = Some((started, source, name));
        } else {
            self.wallpaper_pending = Some((Instant::now(), "NAS", name));
        }
        self.slide_changed();
        self.dirty = true;
    }

    /// The folder the NAS browser shows, while it is open.
    pub fn nas_folder(&self) -> Option<&str> {
        match &self.subpage {
            Some(Subpage::Nas(folder)) => Some(folder),
            _ => None,
        }
    }

    /// The NAS browser's grid, as (path, is a folder): folders first, then pictures; or
    /// every picture in the All pictures view.
    pub fn nas_items(&self) -> Vec<(String, bool)> {
        let (Some(folder), Some(Ok(catalog))) = (self.nas_folder(), &self.nas_catalog) else {
            return vec![];
        };
        if self.preferences.nas_all_pictures {
            return catalog
                .pictures
                .iter()
                .map(|path| (path.clone(), false))
                .collect();
        }
        let (folders, pictures) = catalog.children(folder);
        folders
            .into_iter()
            .map(|path| (path.to_owned(), true))
            .chain(pictures.into_iter().map(|path| (path.to_owned(), false)))
            .collect()
    }

    /// After a new listing, keeps the NAS browser's folder and focus valid.
    pub fn nas_browse_clamp(&mut self) {
        let Some(folder) = self.nas_folder().map(str::to_owned) else {
            return;
        };
        if let Some(Ok(catalog)) = &self.nas_catalog
            && !folder.is_empty()
            && !catalog.folders.contains(&folder)
        {
            self.subpage = Some(Subpage::Nas(String::new()));
        }
        if let Target::NasItem(index) = self.focus {
            let count = self.nas_items().len();
            self.focus = if count == 0 {
                Target::NasView
            } else {
                Target::NasItem(index.min(count - 1))
            };
        }
    }

    /// Whether rotation uses this NAS folder or picture (itself or through a folder).
    pub fn nas_chosen(&self, path: &str) -> bool {
        crate::webdav::included(path, &self.preferences.nas_selection)
    }

    /// Ticks or unticks a NAS folder or picture for rotation; "" means every picture.
    pub fn nas_toggle(&mut self, path: &str) -> Vec<Effect> {
        let selection = &mut self.preferences.nas_selection;
        if path.is_empty() {
            selection.clear();
        } else if let Some(position) = selection.iter().position(|chosen| chosen == path) {
            selection.remove(position);
        } else if crate::webdav::included(path, selection) {
            // Inside a chosen folder: untick the folder instead.
            return vec![];
        } else {
            if path.ends_with('/') {
                selection.retain(|chosen| !chosen.starts_with(path));
            }
            selection.push(path.to_owned());
        }
        self.dirty = true;
        vec![Effect::Save]
    }

    fn open_nas_browser(&mut self) -> Vec<Effect> {
        self.subpage = Some(Subpage::Nas(String::new()));
        self.scroll = 0.;
        self.focus = Target::NasView;
        self.pressed = None;
        if !self.preferences.reduced_motion {
            self.panel_started = Some(Instant::now());
        }
        self.dirty = true;
        if matches!(self.nas_catalog, Some(Ok(_))) {
            vec![]
        } else {
            vec![Effect::NasCheck]
        }
    }

    /// Remote navigation inside the NAS browser: three buttons above a three-column grid.
    fn nas_direction(&self, direction: Direction) -> Option<Target> {
        let count = self.nas_items().len();
        let buttons = [Target::NasView, Target::NasUseFolder, Target::NasClear];
        if let Some(column) = buttons.iter().position(|target| *target == self.focus) {
            return Some(match direction {
                Direction::Left if column == 0 => Target::Sidebar(self.section),
                Direction::Left => buttons[column - 1].clone(),
                Direction::Right => buttons[(column + 1).min(2)].clone(),
                Direction::Up => Target::SettingsMenu,
                Direction::Down if count > 0 => Target::NasItem(column.min(count - 1)),
                Direction::Down => self.focus.clone(),
            });
        }
        let Target::NasItem(index) = self.focus else {
            return None;
        };
        Some(match direction {
            Direction::Left if index % 3 == 0 => Target::Sidebar(self.section),
            Direction::Left => Target::NasItem(index - 1),
            Direction::Right if index % 3 < 2 && index + 1 < count => Target::NasItem(index + 1),
            Direction::Up if index < 3 => buttons[index % 3].clone(),
            Direction::Up => Target::NasItem(index - 3),
            Direction::Down if (index / 3 + 1) * 3 < count => {
                Target::NasItem((index + 3).min(count - 1))
            }
            _ => self.focus.clone(),
        })
    }

    /// Back in a NAS subfolder goes to its parent folder.
    fn nas_up(&mut self) -> bool {
        let Some(folder) = self.nas_folder().map(str::to_owned) else {
            return false;
        };
        if folder.is_empty() || self.preferences.nas_all_pictures {
            return false;
        }
        self.subpage = Some(Subpage::Nas(crate::webdav::parent(&folder).to_owned()));
        self.scroll = 0.;
        self.focus = self
            .nas_items()
            .iter()
            .position(|(path, _)| *path == folder)
            .map_or(Target::NasView, Target::NasItem);
        self.dirty = true;
        true
    }

    pub fn background_id(&self, index: usize) -> Option<&str> {
        self.background_ids().nth(index)
    }

    /// Uploaded pictures. The built-in colour is no gallery tile: it is the default colour.
    fn background_ids(&self) -> impl Iterator<Item = &str> {
        self.wallpapers.iter().map(|item| item.id.as_str())
    }

    /// NAS pictures on the TV for the gallery: the one on screen, then the kept ones.
    pub fn cached_pictures(&self) -> Vec<&crate::wallpapers::Wallpaper> {
        self.nas_wallpapers
            .iter()
            .filter(|item| item.id == self.preferences.background)
            .chain(self.nas_kept.iter().map(|(item, _)| item))
            .collect()
    }

    /// The gallery in order: uploaded pictures, then NAS pictures on the TV.
    pub fn gallery_targets(&self) -> Vec<Target> {
        (0..self.background_count())
            .map(Target::Background)
            .chain((0..self.cached_pictures().len()).map(Target::Cached))
            .collect()
    }

    /// A theme brings its own built-in background; leaving themes returns to Midnight.
    fn apply_theme_art(&mut self) {
        let art = self.preferences.ui_style.theme_art();
        let current = self.preferences.gradient_style.as_str();
        let themed = crate::model::UiStyle::ALL
            .iter()
            .any(|style| style.theme_art().contains(&current));
        if let Some(first) = art.first() {
            if !art.contains(&current) {
                self.preferences.gradient_style = (*first).to_owned();
            }
        } else if themed {
            self.preferences.gradient_style = "midnight".to_owned();
        }
    }

    /// The Background page's rows, top to bottom: what Home shows.
    pub fn background_rows() -> [Target; 6] {
        [
            Target::WallpaperSource,
            Target::WallpaperFit,
            Target::WallpaperCycle,
            Target::NextWallpaper,
            Target::Group(Group::BackgroundFilters),
            Target::BackgroundColour,
        ]
    }

    /// The Pictures page's rows, top to bottom: where pictures come from.
    pub fn pictures_rows() -> [Target; 5] {
        [
            Target::Setting(GALLERY_ROW),
            Target::NasBrowse,
            Target::NasRefresh,
            Target::Setting(NAS_POOL_ROW),
            Target::UploadWallpaper,
        ]
    }

    fn pictures_page(&self) -> bool {
        self.page == Page::Settings && self.section == PICTURES_SECTION && self.subpage.is_none()
    }

    fn gallery_page(&self) -> bool {
        self.page == Page::Settings && self.subpage == Some(Subpage::Gallery)
    }

    /// The default colour's place among the gradient styles.
    pub fn colour_index(&self) -> usize {
        crate::model::GRADIENT_STYLES
            .iter()
            .position(|(id, _)| *id == self.preferences.gradient_style)
            .unwrap_or(0)
    }

    /// Moves the default colour one style on (or back), without wrapping.
    /// A new NAS listing. A full scan also forgets chosen folders and pictures that are gone;
    /// after Refresh NAS a new picture is shown, which also refills the kept ones.
    pub fn nas_listed(&mut self, result: Result<crate::webdav::Catalog, String>) {
        let refreshing = std::mem::take(&mut self.nas_refreshing);
        if let Ok(catalog) = &result
            && !catalog.partial
        {
            let before = self.preferences.nas_selection.len();
            self.preferences.nas_selection.retain(|chosen| {
                chosen.is_empty()
                    || catalog.folders.contains(chosen)
                    || catalog.pictures.contains(chosen)
            });
            if self.preferences.nas_selection.len() != before {
                eprintln!("Luma NAS: chosen folders or pictures that are gone were removed");
                self.deferred.push(Effect::Save);
            }
        }
        let ok = result.is_ok();
        self.nas_catalog = Some(result);
        self.nas_browse_clamp();
        if refreshing
            && ok
            && matches!(
                self.preferences.wallpaper_source,
                crate::model::WallpaperSource::Nas | crate::model::WallpaperSource::Mixed
            )
        {
            let effects = self.pick_wallpaper(unix_now());
            self.deferred.extend(effects);
        }
        self.dirty = true;
    }

    /// The NAS worker's kept pictures changed.
    pub fn nas_kept_changed(&mut self, items: Vec<(crate::wallpapers::Wallpaper, String)>) {
        let same = items.len() == self.nas_kept.len()
            && items
                .iter()
                .zip(&self.nas_kept)
                .all(|((a, _), (b, _))| a.id == b.id);
        if same {
            return;
        }
        self.nas_kept = items;
        self.clamp_gallery_focus();
        self.dirty = true;
    }

    /// Keeps focus on the gallery when a tile went away, or on the last row when it is empty.
    fn clamp_gallery_focus(&mut self) {
        let gone = match self.focus {
            Target::Cached(index) => index >= self.cached_pictures().len(),
            Target::Background(index) => index >= self.background_count(),
            _ => false,
        };
        if gone {
            let gallery = self.gallery_targets();
            // Nothing left to show: back to the Pictures page.
            if gallery.is_empty() && self.subpage == Some(Subpage::Gallery) {
                self.subpage = None;
                self.scroll = 0.;
                self.focus = Target::Setting(GALLERY_ROW);
                return;
            }
            self.focus = match self.focus {
                Target::Background(_) => gallery.first().cloned(),
                _ => gallery.last().cloned(),
            }
            .unwrap_or(Target::Setting(GALLERY_ROW));
        }
    }

    pub fn can_delete_background(&self, id: &str) -> bool {
        id != self.preferences.background && self.background_ids().any(|known| known == id)
    }

    fn background_target(&self, id: &str) -> Target {
        Target::Background(
            self.background_ids()
                .position(|known| known == id)
                .unwrap_or(0),
        )
    }

    pub fn wallpaper_deleted(&mut self, id: String, result: Result<(), String>) {
        if self.deleting_wallpaper.as_deref() != Some(&id) {
            return;
        }
        self.deleting_wallpaper = None;
        if let Err(error) = result {
            eprintln!("Luma background deletion: {error}");
            self.notify(self.preferences.language.t("deleteBackgroundError"));
            return;
        }
        self.finish_background_delete(&id);
    }

    fn finish_background_delete(&mut self, id: &str) {
        let index = self
            .background_ids()
            .position(|known| known == id)
            .unwrap_or(0);
        let focused = match self.focus {
            Target::Background(index) => self.background_id(index).map(str::to_owned),
            _ => None,
        };
        self.wallpapers.retain(|item| item.id != id);
        if matches!(&self.overlay, Some(Overlay::BackgroundOptions { id: current, .. } | Overlay::BackgroundDelete { id: current, .. }) if current == id)
        {
            self.overlay = None;
            self.panel_started = None;
            self.focus = Target::Background(index.min(self.background_count().saturating_sub(1)));
            self.pointer = false;
        } else if let Some(focused) = focused {
            self.focus = self.background_target(&focused);
        }
        self.pressed = None;
        if self.overlay.is_none() {
            self.clamp_gallery_focus();
        }
        self.notify(self.preferences.language.t("backgroundDeleted"));
    }

    pub fn set_wallpapers(&mut self, wallpapers: Vec<crate::wallpapers::Wallpaper>) {
        // A newly uploaded ID can sort before existing entries. Keep the focused
        // image, rather than moving the pointer's target to a different photograph.
        let focused_id = if let Target::Background(index) = self.focus {
            self.background_id(index).map(str::to_owned)
        } else {
            None
        };
        self.wallpapers = wallpapers;
        if let Some(
            Overlay::BackgroundOptions { id, restore } | Overlay::BackgroundDelete { id, restore },
        ) = &self.overlay
            && !self.background_ids().any(|known| known == id)
        {
            let index = if let Target::Background(index) = restore {
                *index
            } else {
                0
            };
            self.focus = Target::Background(index.min(self.background_count().saturating_sub(1)));
            self.overlay = None;
            self.panel_started = None;
            self.pressed = None;
            self.pointer = false;
        }
        if let Some(id) = focused_id {
            let index = (0..self.background_count())
                .find(|&i| self.background_id(i) == Some(id.as_str()))
                .unwrap_or(0);
            self.focus = Target::Background(index);
        }
        if self.overlay.is_none() {
            self.clamp_gallery_focus();
        }
        self.dirty = true;
    }

    fn open_widget_catalog(&mut self, cell: usize) {
        self.overlay = Some(Overlay::WidgetCatalog {
            cell,
            restore: self.focus.clone(),
        });
        self.focus = HomeWidget::ALL
            .into_iter()
            .find_map(|kind| self.preferences.available_widget(kind))
            .map_or(Target::CloseDialog, Target::AddWidget);
        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
    }

    fn section_entry(&self) -> Target {
        match self.section {
            1 => Target::WallpaperSource,
            PICTURES_SECTION => Target::Setting(GALLERY_ROW),
            WIDGETS_SECTION => Target::WidgetAdd,
            INPUTS_SECTION => self
                .inventory
                .inputs
                .first()
                .map_or(Target::Setting(3), |input| {
                    Target::InputMode(input.id.clone())
                }),
            APPS_SECTION => self
                .apps()
                .first()
                .map_or(Target::Sidebar(APPS_SECTION), |app| {
                    Target::App(app.id.clone())
                }),
            APPEARANCE_SECTION => Target::Setting(STYLE_ROW),
            SYSTEM_SECTION if self.available_update.is_some() => Target::InstallUpdate,
            SYSTEM_SECTION => Target::CheckUpdates,
            _ => Target::Setting(1),
        }
    }

    fn close_subpage(&mut self) {
        if self.subpage == Some(Subpage::WeatherLocation) {
            self.weather.cancel_search();
        }
        self.panel_started = None;
        self.pointer = false;
        self.focus = match self.subpage.take() {
            Some(Subpage::Group(group)) => Target::Group(group),
            Some(Subpage::Colour(original)) => {
                if self.preferences.gradient_style != original {
                    self.preferences.gradient_style = original;
                }
                Target::BackgroundColour
            }
            Some(Subpage::WidgetPosition(widget)) => {
                Target::WidgetCell(self.preferences.widget_position(widget).cell())
            }
            Some(Subpage::Greeting) => {
                Target::WidgetCell(self.preferences.greeting_position.cell())
            }
            Some(Subpage::Notes) => Target::WidgetCell(self.preferences.notes_position.cell()),
            Some(Subpage::Forecast) => {
                Target::WidgetCell(self.preferences.forecast_position.cell())
            }
            Some(Subpage::DateFormat) => {
                self.subpage = Some(Subpage::Greeting);
                Target::DateFormat
            }
            Some(Subpage::GreetingStyle) => {
                self.subpage = Some(Subpage::Greeting);
                Target::GreetingStyle
            }
            Some(Subpage::Weather) => {
                Target::WidgetCell(self.preferences.widget_position(self.active_weather).cell())
            }
            Some(Subpage::Shortcuts) => Target::Widget(2),
            Some(Subpage::Clock) => Target::Setting(1),
            Some(Subpage::ClockFormat) => {
                self.subpage = Some(Subpage::Clock);
                Target::ClockFormat
            }
            Some(Subpage::TimeFormat) => {
                self.subpage = Some(Subpage::Clock);
                Target::ClockTimeFormat
            }
            Some(Subpage::InputIcons(id)) => {
                self.subpage = Some(Subpage::Input(id));
                Target::InputIcon
            }
            Some(Subpage::Input(id)) => {
                self.section = INPUTS_SECTION;
                Target::InputMode(id)
            }
            Some(Subpage::WeatherLocation) => {
                self.subpage = Some(Subpage::Weather);
                Target::WeatherLocation
            }
            Some(Subpage::Temperature) => {
                self.subpage = Some(Subpage::Weather);
                Target::WeatherTemperature
            }
            Some(Subpage::WeatherStyle) => {
                self.subpage = Some(Subpage::Weather);
                Target::WeatherStyle
            }
            Some(Subpage::WeatherIcons) => {
                self.subpage = Some(Subpage::WeatherStyle);
                Target::WeatherIcons
            }
            Some(Subpage::Attributions) => {
                self.subpage = Some(Subpage::Group(Group::About));
                Target::Attributions
            }
            Some(Subpage::Language) => Target::Setting(4),
            Some(Subpage::TextRendering) => {
                self.subpage = Some(Subpage::Group(Group::Display));
                Target::Setting(7)
            }
            Some(Subpage::Transitions) => {
                self.subpage = Some(Subpage::Group(Group::Slideshow));
                Target::Setting(SLIDE_TRANSITION_ROW)
            }
            Some(Subpage::Style(original)) => {
                self.preferences.ui_style = original;
                Target::Setting(STYLE_ROW)
            }
            Some(Subpage::AppSorting) => {
                self.subpage = Some(Subpage::AppDrawer);
                Target::Setting(10)
            }
            Some(Subpage::AppDrawerStyle) => {
                self.subpage = Some(Subpage::AppDrawer);
                Target::Setting(15)
            }
            Some(Subpage::AppDrawer) => Target::Setting(13),
            Some(Subpage::RecentApps) => Target::Setting(12),
            Some(Subpage::Nas(_)) => Target::NasBrowse,
            Some(Subpage::Gallery) => Target::Setting(GALLERY_ROW),
            None => Target::Sidebar(self.section),
        };
        self.scroll = 0.;
        self.dirty = true;
    }

    /// Remote navigation. Inside Settings the header clock is hidden, so no move may land on it:
    /// a move that would stays where it was.
    pub fn direction(&mut self, direction: Direction, controls: &[Control]) -> Vec<Effect> {
        if self.patch_notes.is_some() {
            return vec![];
        }
        let before = (self.focus.clone(), self.section, self.subpage.clone(), self.scroll);
        let effects = self.direction_inner(direction, controls);
        // The Style page previews the focused style.
        if let (Some(Subpage::Style(_)), Target::Choice(index)) = (&self.subpage, &self.focus)
            && let Some(style) = crate::model::UiStyle::ALL.get(*index)
            && self.preferences.ui_style != *style
        {
            self.preferences.ui_style = *style;
            self.dirty = true;
        }
        // The Default colour page previews the focused colour on the background.
        if let (Some(Subpage::Colour(_)), Target::Colour(index)) = (&self.subpage, &self.focus)
            && let Some((id, _)) = crate::model::GRADIENT_STYLES.get(*index)
            && self.preferences.gradient_style != *id
        {
            self.preferences.gradient_style = (*id).to_owned();
            self.dirty = true;
        }
        if self.page == Page::Settings
            && self.overlay.is_none()
            && self.focus == Target::SettingsMenu
        {
            (self.focus, self.section, self.subpage, self.scroll) = before;
        }
        effects
    }

    fn direction_inner(&mut self, direction: Direction, controls: &[Control]) -> Vec<Effect> {
        self.pointer = false;
        self.dirty = true;
        if self.recents_open() {
            return self.recent_direction(direction);
        }
        if self.overlay.is_none()
            && self.page == Page::Settings
            && self.subpage == Some(Subpage::Attributions)
            && self.focus == Target::AttributionText
        {
            match direction {
                Direction::Up => self.scroll_attributions(controls, -180.),
                Direction::Down => self.scroll_attributions(controls, 180.),
                Direction::Left => self.close_subpage(),
                Direction::Right => {}
            }
            return vec![];
        }
        if self.overlay.is_none()
            && self.page == Page::Settings
            && self.section == WIDGETS_SECTION
            && self.subpage.is_none()
            && let Target::WidgetCell(index) = self.focus
        {
            let target = match direction {
                Direction::Left if index % HOME_GRID_COLUMNS == 0 => {
                    Target::Sidebar(WIDGETS_SECTION)
                }
                Direction::Left => Target::WidgetCell(index - 1),
                Direction::Right if index % HOME_GRID_COLUMNS + 1 < HOME_GRID_COLUMNS => {
                    Target::WidgetCell(index + 1)
                }
                Direction::Up if index >= HOME_GRID_COLUMNS => {
                    Target::WidgetCell(index - HOME_GRID_COLUMNS)
                }
                Direction::Up => {
                    if index % HOME_GRID_COLUMNS == 0 {
                        Target::Widget(2)
                    } else if index % HOME_GRID_COLUMNS == 1 {
                        Target::WidgetReset
                    } else {
                        Target::WidgetAdd
                    }
                }
                Direction::Down if index + HOME_GRID_COLUMNS < HOME_GRID_CELLS => {
                    Target::WidgetCell(index + HOME_GRID_COLUMNS)
                }
                _ => self.focus.clone(),
            };
            self.focus(target, controls);
            return vec![];
        }
        if self.overlay.is_none()
            && self.page == Page::Settings
            && self.section == WIDGETS_SECTION
            && self.subpage.is_none()
            && matches!(
                self.focus,
                Target::WidgetAdd | Target::WidgetReset | Target::Widget(2)
            )
        {
            let target = match direction {
                Direction::Left if self.focus == Target::WidgetAdd => Target::WidgetReset,
                Direction::Left if self.focus == Target::WidgetReset => Target::Widget(2),
                Direction::Left => Target::Sidebar(WIDGETS_SECTION),
                Direction::Right if self.focus == Target::Widget(2) => Target::WidgetReset,
                Direction::Right => Target::WidgetAdd,
                Direction::Up => Target::SettingsMenu,
                Direction::Down => Target::WidgetCell(0),
            };
            self.focus(target, controls);
            return vec![];
        }
        if self.overlay.is_none()
            && matches!(self.subpage, Some(Subpage::WidgetPosition(_)))
            && let Target::Choice(index) = self.focus
        {
            let next = match direction {
                Direction::Left if index % HOME_GRID_COLUMNS > 0 => index - 1,
                Direction::Right if index % HOME_GRID_COLUMNS + 1 < HOME_GRID_COLUMNS => index + 1,
                Direction::Up if index >= HOME_GRID_COLUMNS => index - HOME_GRID_COLUMNS,
                Direction::Down if index + HOME_GRID_COLUMNS < HOME_GRID_CELLS => {
                    index + HOME_GRID_COLUMNS
                }
                _ => index,
            };
            self.focus(Target::Choice(next), controls);
            self.widget_position_cell = next;
            return vec![];
        }
        if matches!(self.overlay, Some(Overlay::Inputs | Overlay::Settings)) {
            let targets: Vec<_> = if matches!(self.overlay, Some(Overlay::Inputs)) {
                self.inventory
                    .inputs
                    .iter()
                    .filter(|input| self.preferences.input_visible(input))
                    .map(|input| Target::Input(input.id.clone()))
                    .collect()
            } else {
                vec![
                    Target::LumaSettings,
                    Target::TvSettings,
                    Target::NextBackground,
                ]
            };
            if let Some(index) = targets.iter().position(|target| *target == self.focus) {
                let next = match direction {
                    Direction::Up => index.saturating_sub(1),
                    Direction::Down => (index + 1).min(targets.len() - 1),
                    _ => index,
                };
                self.focus = targets[next].clone();
            }
            return vec![];
        }
        if matches!(self.overlay, Some(Overlay::SystemKeyboard)) {
            // The TV keyboard owns its arrows until Done/Back dismisses it.
            return vec![];
        }
        if self.companion_open() {
            return vec![];
        }
        if let Some(id) = self.moving.clone() {
            let mut ids = self.preferences.favorites(&self.inventory.apps);
            let slots: Vec<_> = ids
                .iter()
                .enumerate()
                .filter_map(|(index, id)| {
                    (!self.preferences.hidden.contains(id)
                        && self.inventory.apps.iter().any(|app| &app.id == id))
                    .then_some(index)
                })
                .collect();
            if let Some(index) = slots.iter().position(|slot| ids[*slot] == id) {
                let next = match direction {
                    Direction::Left => index.saturating_sub(1),
                    Direction::Right => (index + 1).min(slots.len() - 1),
                    _ => index,
                };
                if next != index {
                    ids.swap(slots[index], slots[next]);
                    self.preferences.favorites = Some(ids);
                    self.dirty = true;
                    return vec![Effect::Save];
                }
            }
            return vec![];
        }
        if self.overlay.is_none() {
            if self.page == Page::Apps
                && let Target::DockApp(id) = &self.focus
            {
                let apps = self.dock_apps();
                if let Some(index) = apps.iter().position(|app| &app.id == id) {
                    let target = match direction {
                        Direction::Up => {
                            if index < 3 {
                                self.first_input_target()
                            } else {
                                Target::SettingsMenu
                            }
                        }
                        Direction::Down => {
                            let grid = self.drawer_targets();
                            grid.get(index.min(grid.len().saturating_sub(1)))
                                .cloned()
                                .unwrap_or_else(|| self.focus.clone())
                        }
                        Direction::Left => {
                            Target::DockApp(apps[(index + apps.len() - 1) % apps.len()].id.clone())
                        }
                        Direction::Right => {
                            Target::DockApp(apps[(index + 1) % apps.len()].id.clone())
                        }
                    };
                    if matches!(direction, Direction::Up) {
                        self.open(0);
                    }
                    self.focus(target, controls);
                    return vec![];
                }
            }
            // The header holds only the clock: inputs are tiles in the dock and the drawer.
            if matches!(self.focus, Target::InputsMenu | Target::SettingsMenu) {
                let targets = [Target::SettingsMenu];
                let index = targets
                    .iter()
                    .position(|target| *target == self.focus)
                    .unwrap_or(0);
                match direction {
                    Direction::Left => {
                        self.focus(targets[index.saturating_sub(1)].clone(), controls)
                    }
                    Direction::Right => self.focus(
                        targets[(index + 1).min(targets.len() - 1)].clone(),
                        controls,
                    ),
                    Direction::Down if self.page == Page::Home && self.dock_apps().is_empty() => {
                        self.open(1);
                        self.focus = self.first_content();
                    }
                    Direction::Down => self.focus(
                        if self.page == Page::Home
                            && self.preferences.weather_visible()
                            && self.preferences.weather_location.is_none()
                        {
                            Target::WeatherConfigure
                        } else {
                            self.first_content()
                        },
                        controls,
                    ),
                    Direction::Up => {}
                }
                return vec![];
            }
            if self.managing_apps()
                && let Target::App(id) = &self.focus
            {
                let apps = self.apps();
                if let Some(index) = apps.iter().position(|app| &app.id == id) {
                    let target = match direction {
                        Direction::Left if index % MANAGE_APPS_COLUMNS == 0 => {
                            Target::Sidebar(APPS_SECTION)
                        }
                        Direction::Left => Target::App(apps[index - 1].id.clone()),
                        Direction::Up if index < MANAGE_APPS_COLUMNS => Target::SettingsMenu,
                        Direction::Up => Target::App(apps[index - MANAGE_APPS_COLUMNS].id.clone()),
                        Direction::Down
                            if (index / MANAGE_APPS_COLUMNS + 1) * MANAGE_APPS_COLUMNS
                                < apps.len() =>
                        {
                            Target::App(
                                apps[(index + MANAGE_APPS_COLUMNS).min(apps.len() - 1)].id.clone(),
                            )
                        }
                        Direction::Right => {
                            Target::App(apps[(index + 1).min(apps.len() - 1)].id.clone())
                        }
                        _ => return vec![],
                    };
                    self.focus(target, controls);
                    return vec![];
                }
            }
            if self.page == Page::Home && self.focus == Target::WeatherConfigure {
                match direction {
                    Direction::Down
                        if self.focus == Target::WeatherConfigure
                            && !self.dock_apps().is_empty() =>
                    {
                        self.focus(self.first_content(), controls)
                    }
                    Direction::Down => {
                        self.open(1);
                        self.focus = self.first_content();
                    }
                    Direction::Up => self.focus(self.first_input_target(), controls),
                    _ => {}
                }
                return vec![];
            }
            // An input tile in the dock: Left/Right through the inputs, then back to the apps.
            if self.page == Page::Home
                && self.overlay.is_none()
                && let Target::Input(id) = &self.focus
                && let Some(index) = self.dock_inputs().iter().position(|input| &input.id == id)
            {
                let inputs: Vec<_> = self.dock_inputs().iter().map(|i| i.id.clone()).collect();
                let apps: Vec<_> = self.apps().iter().map(|a| a.id.clone()).collect();
                match direction {
                    Direction::Left if index > 0 => {
                        self.focus(Target::Input(inputs[index - 1].clone()), controls)
                    }
                    Direction::Left => match apps.last() {
                        Some(id) => self.focus(Target::App(id.clone()), controls),
                        None => {
                            self.focus(Target::Input(inputs[inputs.len() - 1].clone()), controls)
                        }
                    },
                    Direction::Right if index + 1 < inputs.len() => {
                        self.focus(Target::Input(inputs[index + 1].clone()), controls)
                    }
                    Direction::Right => match apps.first() {
                        Some(id) => self.focus(Target::App(id.clone()), controls),
                        None => self.focus(Target::Input(inputs[0].clone()), controls),
                    },
                    Direction::Up => self.focus(Target::SettingsMenu, controls),
                    Direction::Down if self.drawer_apps().is_empty() => {}
                    Direction::Down => {
                        self.open(1);
                        self.focus = self.first_content();
                    }
                }
                return vec![];
            }
            if self.page == Page::Home
                && let Target::App(id) = &self.focus
            {
                let apps = self.apps();
                if let Some(index) = apps.iter().position(|app| &app.id == id) {
                    match direction {
                        Direction::Right
                            if index + 1 == apps.len() && !self.dock_inputs().is_empty() =>
                        {
                            let id = self.dock_inputs()[0].id.clone();
                            self.focus(Target::Input(id), controls);
                        }
                        Direction::Left if index == 0 && !self.dock_inputs().is_empty() => {
                            let id = self.dock_inputs().last().unwrap().id.clone();
                            self.focus(Target::Input(id), controls);
                        }
                        Direction::Left | Direction::Right => {
                            let next = if matches!(direction, Direction::Left) {
                                (index + apps.len() - 1) % apps.len()
                            } else {
                                (index + 1) % apps.len()
                            };
                            let id = apps[next].id.clone();
                            self.focus(Target::App(id), controls);
                        }
                        Direction::Up => self.focus(
                            if index < 3 {
                                self.first_input_target()
                            } else {
                                Target::SettingsMenu
                            },
                            controls,
                        ),
                        Direction::Down if self.drawer_apps().is_empty() => {}
                        Direction::Down => {
                            self.open(1);
                            self.focus = self.first_content();
                        }
                    }
                    return vec![];
                }
            }
            let setting_rows: Option<&[Target]> = match self.subpage {
                Some(Subpage::Greeting) => Some(&[
                    Target::Setting(GREETING_WIDTH_ROW),
                    Target::Setting(GREETING_HEIGHT_ROW),
                    Target::GreetingStyle,
                    Target::GreetingWeather,
                    Target::DateToggle,
                    Target::DateFormat,
                    Target::GreetingName,
                    Target::GreetingNameReset,
                ]),
                Some(Subpage::Weather) => Some(&[
                    Target::WeatherLocation,
                    Target::WeatherTemperature,
                    Target::WeatherStyle,
                    Target::WeatherSize,
                ]),
                Some(Subpage::WeatherStyle) => Some(&[
                    Target::WeatherShowLocation,
                    Target::WeatherShowIcon,
                    Target::WeatherIcons,
                    Target::Choice(0),
                    Target::Choice(1),
                    Target::Choice(2),
                ]),
                Some(Subpage::Clock) => Some(&[Target::ClockFormat, Target::ClockTimeFormat]),
                _ => None,
            };
            if let Some(rows) = setting_rows
                && let Some(index) = rows.iter().position(|target| *target == self.focus)
            {
                match direction {
                    Direction::Left => self.close_subpage(),
                    Direction::Up => self.focus(
                        if index == 0 {
                            Target::SettingsMenu
                        } else {
                            rows[index - 1].clone()
                        },
                        controls,
                    ),
                    Direction::Down if index + 1 < rows.len() => {
                        self.focus(rows[index + 1].clone(), controls)
                    }
                    Direction::Right
                        if matches!(
                            self.focus,
                            Target::ClockFormat
                                | Target::ClockTimeFormat
                                | Target::DateFormat
                                | Target::GreetingStyle
                                | Target::GreetingName
                                | Target::WeatherLocation
                                | Target::WeatherTemperature
                                | Target::WeatherStyle
                                | Target::WeatherIcons
                                | Target::MoveWidget(_)
                        ) =>
                    {
                        return self.activate();
                    }
                    _ => {}
                }
                return vec![];
            }
            if let Target::Choice(index) = self.focus {
                let count = match self.subpage {
                    Some(
                        Subpage::ClockFormat
                        | Subpage::TimeFormat
                        | Subpage::Temperature
                        | Subpage::TextRendering
                        | Subpage::AppSorting
                        | Subpage::AppDrawerStyle,
                    ) => 2,
                    Some(Subpage::RecentApps) => crate::model::RecentAppsBehavior::ALL.len(),
                    Some(Subpage::WeatherIcons) => crate::model::WeatherIconStyle::ALL.len(),
                    Some(Subpage::InputIcons(_)) => crate::model::INPUT_ICONS.len() + 1,
                    Some(Subpage::Language) => Language::ALL.len(),
                    Some(Subpage::DateFormat) => crate::model::DateFormat::ALL.len(),
                    Some(Subpage::GreetingStyle) => crate::greetings::GreetingStyle::ALL.len(),
                    Some(Subpage::Transitions) => crate::model::SlideTransition::ALL.len(),
                    Some(Subpage::Style(_)) => crate::model::UiStyle::ALL.len(),
                    Some(Subpage::Input(_)) => 4,
                    _ => 3,
                };
                match direction {
                    Direction::Left => self.close_subpage(),
                    Direction::Up => self.focus(
                        if index == 0 {
                            Target::SettingsMenu
                        } else {
                            Target::Choice(index - 1)
                        },
                        controls,
                    ),
                    Direction::Down
                        if index + 1 == count
                            && matches!(self.subpage, Some(Subpage::Input(_))) =>
                    {
                        self.focus(Target::InputRename, controls)
                    }
                    Direction::Down => self.focus(Target::Choice((index + 1) % count), controls),
                    Direction::Right => {}
                }
                return vec![];
            }
            if matches!(
                self.focus,
                Target::InputRename | Target::InputNameReset | Target::InputIcon
            ) {
                let mut rows = vec![Target::InputRename];
                if controls.iter().any(|c| c.target == Target::InputNameReset) {
                    rows.push(Target::InputNameReset);
                }
                rows.push(Target::InputIcon);
                let index = rows
                    .iter()
                    .position(|target| *target == self.focus)
                    .unwrap();
                match direction {
                    Direction::Left => self.close_subpage(),
                    Direction::Up => self.focus(
                        if index == 0 {
                            Target::Choice(2)
                        } else {
                            rows[index - 1].clone()
                        },
                        controls,
                    ),
                    Direction::Down if index + 1 < rows.len() => {
                        self.focus(rows[index + 1].clone(), controls)
                    }
                    Direction::Right if self.focus == Target::InputIcon => return self.activate(),
                    _ => {}
                }
                return vec![];
            }
            if let Target::Sidebar(index) = self.focus {
                let position = SETTINGS_ORDER
                    .iter()
                    .position(|section| *section == index)
                    .unwrap_or(0);
                match direction {
                    Direction::Right => {
                        let entry = self.section_entry();
                        self.focus(entry, controls);
                    }
                    Direction::Up => self.focus(
                        Target::Sidebar(
                            SETTINGS_ORDER[(position + SECTION_COUNT - 1) % SECTION_COUNT],
                        ),
                        controls,
                    ),
                    Direction::Down => self.focus(
                        Target::Sidebar(SETTINGS_ORDER[(position + 1) % SECTION_COUNT]),
                        controls,
                    ),
                    Direction::Left => {}
                }
                return vec![];
            }
            if (matches!(
                self.focus,
                Target::TileEditor
                    | Target::Tile(_)
                    | Target::InputMode(_)
                    | Target::WeatherLocation
                    | Target::WeatherTemperature
                    | Target::WeatherStyle
                    | Target::Widget(_)
                    | Target::MoveWidget(_)
            ) || (self.focus == Target::Setting(3)
                && self.section == INPUTS_SECTION
                && self.subpage.is_none()))
                && matches!(direction, Direction::Left)
            {
                self.close_subpage();
                return vec![];
            }
            if matches!(
                self.focus,
                Target::Setting(0 | 1 | 4 | 7 | 10 | 13 | 15)
                    | Target::Group(_)
                    | Target::Widget(_)
                    | Target::MoveWidget(_)
                    | Target::InputMode(_)
                    | Target::WeatherLocation
                    | Target::WeatherTemperature
                    | Target::WeatherStyle
                    | Target::Attributions
            ) && matches!(direction, Direction::Right)
            {
                return self.activate();
            }
            if let (Some(Subpage::Colour(_)), Target::Colour(index)) = (&self.subpage, &self.focus)
                && matches!(direction, Direction::Left)
                && index % COLOUR_COLUMNS == 0
            {
                self.close_subpage();
                return vec![];
            }
            if let Some(Subpage::Group(_)) = self.subpage
                && matches!(direction, Direction::Left)
                && !matches!(self.focus, Target::Sidebar(_))
                && !matches!(self.focus, Target::Accent(index)
                    if index != 0 && index != crate::appearance::SOLIDS.len() + 1)
            {
                self.close_subpage();
                return vec![];
            }
            if self.subpage == Some(Subpage::AppDrawer)
                && matches!(self.focus, Target::Setting(_))
                && matches!(direction, Direction::Left)
            {
                self.close_subpage();
                return vec![];
            }
            if matches!(self.focus, Target::Setting(_)) && matches!(direction, Direction::Right) {
                return vec![];
            }
            if let Target::InputMode(id) = &self.focus
                && matches!(direction, Direction::Up)
                && self
                    .inventory
                    .inputs
                    .first()
                    .is_some_and(|input| &input.id == id)
            {
                self.focus(Target::SettingsMenu, controls);
                return vec![];
            }
            if self.focus == Target::Setting(1) && matches!(direction, Direction::Up) {
                self.focus(Target::SettingsMenu, controls);
                return vec![];
            }
            if matches!(
                self.focus,
                Target::WeatherQuery | Target::WeatherSearch | Target::WeatherClear
            ) {
                match direction {
                    Direction::Left => {
                        self.close_subpage();
                        return vec![];
                    }
                    Direction::Up => {
                        self.focus(
                            if self
                                .preferences
                                .weather_settings(self.active_weather)
                                .location
                                .is_some()
                                && self.focus != Target::WeatherClear
                            {
                                Target::WeatherClear
                            } else {
                                Target::SettingsMenu
                            },
                            controls,
                        );
                        return vec![];
                    }
                    Direction::Down => {
                        let target = if self.focus == Target::WeatherClear {
                            Some(Target::WeatherQuery)
                        } else if !self.weather.results.is_empty() {
                            Some(Target::WeatherResult(0))
                        } else if self.focus == Target::WeatherQuery {
                            Some(Target::WeatherSearch)
                        } else {
                            None
                        };
                        if let Some(target) = target {
                            self.focus(target, controls);
                        }
                        return vec![];
                    }
                    _ => {}
                }
            }
            if let Target::WeatherResult(index) = self.focus {
                match direction {
                    Direction::Left => self.close_subpage(),
                    Direction::Up => self.focus(
                        if index == 0 {
                            Target::WeatherQuery
                        } else {
                            Target::WeatherResult(index - 1)
                        },
                        controls,
                    ),
                    Direction::Down if index + 1 < self.weather.results.len() => {
                        self.focus(Target::WeatherResult(index + 1), controls)
                    }
                    _ => {}
                }
                return vec![];
            }
            if self.focus == Target::Search {
                match direction {
                    Direction::Left => {
                        self.focus(Target::Filter(4), controls);
                        return vec![];
                    }
                    Direction::Up => {
                        let target = self
                            .dock_apps()
                            .last()
                            .map_or(Target::SettingsMenu, |app| Target::DockApp(app.id.clone()));
                        self.focus(target, controls);
                        return vec![];
                    }
                    _ => {}
                }
            }
            if let Target::Filter(index) = self.focus {
                let target = match direction {
                    Direction::Left if index > 1 => Target::Filter(index - 1),
                    Direction::Left => Target::InputsMenu,
                    Direction::Right if index < 4 => Target::Filter(index + 1),
                    Direction::Right => Target::Search,
                    Direction::Down => self.first_content(),
                    Direction::Up => self
                        .dock_apps()
                        .first()
                        .map_or(Target::InputsMenu, |app| Target::DockApp(app.id.clone())),
                };
                self.focus(target, controls);
                return vec![];
            }
            if self.page == Page::Apps
                && !self.managing_apps()
                && matches!(self.focus, Target::App(_) | Target::Input(_))
            {
                let apps = self.drawer_targets();
                if let Some(index) = apps.iter().position(|target| *target == self.focus) {
                    // A preceding row may be above the visible scroll region.
                    // Its grid index still defines the route; reveal_focus then
                    // scrolls it into view, without letting the fixed nav steal Up.
                    let next = match direction {
                        Direction::Left => {
                            Some(apps[(index + apps.len() - 1) % apps.len()].clone())
                        }
                        Direction::Right => Some(apps[(index + 1) % apps.len()].clone()),
                        Direction::Up if index < APPS_COLUMNS => {
                            let target = self
                                .dock_apps()
                                .get(index.min(self.dock_apps().len().saturating_sub(1)))
                                .map_or(
                                    if index < 3 {
                                        self.first_input_target()
                                    } else {
                                        Target::SettingsMenu
                                    },
                                    |app| Target::App(app.id.clone()),
                                );
                            // Reaching the favorites row returns to Home immediately,
                            // preserving the selected column instead of requiring another Up.
                            self.open(0);
                            Some(target)
                        }
                        Direction::Up => Some(apps[index - APPS_COLUMNS].clone()),
                        Direction::Down
                            if (index / APPS_COLUMNS + 1) * APPS_COLUMNS < apps.len() =>
                        {
                            Some(apps[(index + APPS_COLUMNS).min(apps.len() - 1)].clone())
                        }
                        _ => None,
                    };
                    if let Some(next) = next {
                        self.focus(next, controls);
                    }
                    return vec![];
                }
            }
            if self.overlay.is_none()
                && self.nas_folder().is_some()
                && let Some(next) = self.nas_direction(direction)
            {
                if next != self.focus {
                    self.focus(next, controls);
                }
                return vec![];
            }
            let page_rows: Option<(Vec<Target>, usize)> = if self.overlay.is_some() {
                None
            } else if self.backgrounds_page() {
                Some((Self::background_rows().to_vec(), 1))
            } else if self.pictures_page() {
                Some((Self::pictures_rows().to_vec(), PICTURES_SECTION))
            } else {
                None
            };
            if let Some((rows, section)) = page_rows
                && let Some(index) = rows.iter().position(|row| *row == self.focus)
            {
                match direction {
                    Direction::Up if index == 0 => self.focus(Target::SettingsMenu, controls),
                    Direction::Up => self.focus(rows[index - 1].clone(), controls),
                    Direction::Down if index + 1 < rows.len() => {
                        self.focus(rows[index + 1].clone(), controls)
                    }
                    Direction::Down => {}
                    Direction::Right
                        if matches!(
                            self.focus,
                            Target::BackgroundColour
                                | Target::Group(_)
                                | Target::NasBrowse
                                | Target::Setting(GALLERY_ROW)
                        ) =>
                    {
                        return self.activate();
                    }
                    Direction::Left => self.focus(Target::Sidebar(section), controls),
                    Direction::Right => {}
                }
                return vec![];
            }
            if self.gallery_page() && self.overlay.is_none() {
                let gallery = self.gallery_targets();
                if let Some(index) = gallery.iter().position(|target| *target == self.focus) {
                    let next = match direction {
                        Direction::Left if index % 3 == 0 => None,
                        Direction::Left => Some(gallery[index - 1].clone()),
                        Direction::Right if index + 1 < gallery.len() => {
                            Some(gallery[index + 1].clone())
                        }
                        Direction::Up if index < 3 => None,
                        Direction::Up => Some(gallery[index - 3].clone()),
                        Direction::Down if (index / 3 + 1) * 3 < gallery.len() => {
                            Some(gallery[(index + 3).min(gallery.len() - 1)].clone())
                        }
                        _ => None,
                    };
                    if let Some(next) = next {
                        self.focus(next, controls);
                    }
                    return vec![];
                }
            }
            if matches!(self.focus, Target::Nav(_)) && matches!(direction, Direction::Down) {
                if self.page == Page::Settings {
                    self.subpage = None;
                    self.section = 0;
                }
                self.focus(self.first_content(), controls);
                return vec![];
            }
            if self.page == Page::Settings
                && matches!(direction, Direction::Left)
                && !matches!(
                    self.focus,
                    Target::Nav(_) | Target::Sidebar(_) | Target::TvSettings
                )
                // Inside a grid of colours, Left moves along the row until its first one.
                && !matches!(self.focus, Target::Accent(index)
                    if index != 0 && index != crate::appearance::SOLIDS.len() + 1)
                && !matches!(self.focus, Target::Colour(index) if index % COLOUR_COLUMNS != 0)
            {
                if let Target::Background(index) = self.focus {
                    if index % 3 != 0 { /* left follows gallery order */
                    } else {
                        self.focus(Target::Sidebar(self.section), controls);
                        return vec![];
                    }
                } else {
                    self.focus(Target::Sidebar(self.section), controls);
                    return vec![];
                }
            }
        }
        let Some(current) = controls.iter().find(|c| c.target == self.focus) else {
            self.focus(self.first_content(), controls);
            return vec![];
        };
        let (x, y) = current.rect.center();
        let (strip_left, strip_right) = self.home_strip();
        let next = controls
            .iter()
            .filter(|candidate| candidate.target != self.focus)
            .filter(|candidate| {
                self.page != Page::Home
                    || !matches!(candidate.target, Target::App(_))
                    || (candidate.rect.x >= strip_left - 0.1
                        && candidate.rect.x + candidate.rect.w <= strip_right + 0.1)
            })
            .filter_map(|candidate| {
                // Header controls never steal an Up route from the active tab.
                if self.overlay.is_none()
                    && matches!(direction, Direction::Up)
                    && candidate.rect.y < 150.
                    && candidate.target != Target::Nav(self.page_index())
                {
                    return None;
                }
                let (cx, cy) = candidate.rect.center();
                let (primary, cross, overlap) = match direction {
                    Direction::Up => (
                        y - cy,
                        (x - cx).abs(),
                        (current.rect.w + candidate.rect.w) / 2.,
                    ),
                    Direction::Down => (
                        cy - y,
                        (x - cx).abs(),
                        (current.rect.w + candidate.rect.w) / 2.,
                    ),
                    Direction::Left => (
                        x - cx,
                        (y - cy).abs(),
                        (current.rect.h + candidate.rect.h) / 2.,
                    ),
                    Direction::Right => (
                        cx - x,
                        (y - cy).abs(),
                        (current.rect.h + candidate.rect.h) / 2.,
                    ),
                };
                (primary > 1.).then_some((
                    candidate.target.clone(),
                    primary + cross * 2. + if cross >= overlap { 10000. } else { 0. },
                ))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(target, _)| target);
        if let Some(next) = next {
            self.focus(next, controls);
        }
        vec![]
    }

    pub fn options(&mut self) {
        if self.overlay.is_some() || self.moving.is_some() {
            return;
        }
        if let Target::NasItem(index) = self.focus {
            // Hold OK on a folder: tick or untick the whole folder.
            if let Some((path, true)) = self.nas_items().get(index).cloned() {
                let effects = self.nas_toggle(&path);
                self.deferred.extend(effects);
            }
            return;
        }
        if let Target::Background(index) = self.focus {
            if let Some(id) = self.background_id(index).map(str::to_owned) {
                self.overlay = Some(Overlay::BackgroundOptions {
                    id,
                    restore: self.focus.clone(),
                });
                self.focus = Target::UseBackground;
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
                self.dirty = true;
            }
        } else if let Target::Tile(id) = &self.focus {
            if self.preferences.custom_tile(id).is_none() {
                return;
            }
            self.overlay = Some(Overlay::Options {
                id: id.clone(),
                restore: self.focus.clone(),
            });
            self.focus = Target::TileTest(id.clone());
            self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
            self.dirty = true;
        } else if let Target::App(id) | Target::DockApp(id) = &self.focus {
            self.overlay = Some(Overlay::Options {
                id: id.clone(),
                restore: self.focus.clone(),
            });
            self.focus = Target::OpenApp;
            if !self.preferences.reduced_motion {
                self.panel_started = Some(Instant::now());
            }
            self.dirty = true;
        }
    }

    /// The first time the System section shows, read whether LG lists Luma as an input.
    pub fn tv_input_due(&mut self) -> Option<Effect> {
        if self.page != Page::Settings
            || self.section != SYSTEM_SECTION
            || self.tv_input != TvInput::Unknown
        {
            return None;
        }
        self.tv_input = TvInput::Busy;
        self.dirty = true;
        Some(Effect::TvInput(None))
    }

    /// The first time the System section shows, read whether the power-on check is on.
    pub fn power_on_due(&mut self) -> Option<Effect> {
        if self.page != Page::Settings
            || self.section != SYSTEM_SECTION
            || self.power_on != TvInput::Unknown
        {
            return None;
        }
        self.power_on = TvInput::Busy;
        self.dirty = true;
        Some(Effect::PowerOn(None))
    }

    pub fn power_on_response(
        &mut self,
        request: Option<bool>,
        result: Result<bool, String>,
    ) -> Vec<Effect> {
        self.dirty = true;
        match result {
            Ok(enabled) => {
                self.power_on = TvInput::Known(enabled);
                vec![]
            }
            Err(error) => {
                eprintln!("Luma power-on check: {error}");
                self.power_on = TvInput::Unavailable;
                if request.is_none() {
                    return vec![];
                }
                self.notify(self.preferences.language.t("powerOnError"));
                self.power_on = TvInput::Busy;
                vec![Effect::PowerOn(None)]
            }
        }
    }

    pub fn tv_input_response(
        &mut self,
        request: Option<bool>,
        result: Result<bool, String>,
    ) -> Vec<Effect> {
        self.dirty = true;
        match result {
            Ok(registered) => {
                self.tv_input = TvInput::Known(registered);
                vec![]
            }
            Err(error) => {
                eprintln!("Luma TV input: {error}");
                self.tv_input = TvInput::Unavailable;
                if request.is_none() {
                    return vec![];
                }
                self.notify(self.preferences.language.t("tvInputError"));
                // The helper rolls back a failed add; read what the TV actually lists now.
                self.tv_input = TvInput::Busy;
                vec![Effect::TvInput(None)]
            }
        }
    }

    pub fn uninstall_response(&mut self, id: String, result: Result<(), String>) -> Vec<Effect> {
        if self.uninstalling.as_ref() != Some(&id) {
            return vec![];
        }
        self.uninstalling = None;
        self.dirty = true;
        if let Err(error) = result {
            eprintln!("Luma uninstall: {error}");
            self.notify(self.preferences.language.t("deleteAppError"));
            if matches!(&self.overlay, Some(Overlay::Delete { id: current, .. } | Overlay::Options { id: current, .. }) if current == &id)
            {
                if let Some(Overlay::Delete { restore, .. } | Overlay::Options { restore, .. }) =
                    self.overlay.take()
                {
                    self.focus = restore;
                }
                self.panel_started = None;
                self.pressed = None;
                self.reconcile_focus();
            }
            // Even an uncertain/failed mutation may have changed TV inventory.
            // Refresh is read-only, and also clears a stale card after late removal.
            return vec![Effect::Refresh];
        }
        let old_ids: Vec<_> = self.apps().iter().map(|app| app.id.clone()).collect();
        let index = old_ids.iter().position(|item| item == &id).unwrap_or(0);
        let mut favorites = self.preferences.favorites(&self.inventory.apps);
        favorites.retain(|item| item != &id);
        self.preferences.favorites = Some(favorites);
        self.preferences.hidden.retain(|item| item != &id);
        self.inventory.apps.retain(|app| app.id != id);
        if self.filter == 5 && self.hidden_count() == 0 {
            self.filter = 0;
        }
        if matches!(&self.overlay, Some(Overlay::Delete { id: current, .. } | Overlay::Options { id: current, .. }) if current == &id)
        {
            self.overlay = None;
            self.panel_started = None;
            self.focus = Target::App(id.clone());
        }
        if self.focus == Target::App(id) {
            self.focus = self
                .apps()
                .get(index.min(self.apps().len().saturating_sub(1)))
                .map(|app| Target::App(app.id.clone()))
                .unwrap_or_else(|| self.first_content());
        }
        self.reconcile_focus();
        self.notify(self.preferences.language.t("appDeleted"));
        vec![Effect::Save, Effect::Refresh]
    }

    pub fn hold(&mut self) {
        if self.page == Page::Home && self.overlay.is_none() {
            if let Target::App(id) = &self.focus
                && self
                    .preferences
                    .favorites(&self.inventory.apps)
                    .contains(id)
            {
                self.moving = Some(id.clone());
                self.notice = None;
                self.dirty = true;
            }
        } else {
            self.options();
        }
    }

    pub fn text(&mut self, text: &str) {
        if self.text_input_active() {
            if self.keyboard_field == TextField::Location {
                let mut query = self.weather.query.clone();
                query.extend(
                    text.chars()
                        .filter(|c| !c.is_control())
                        .take(120usize.saturating_sub(query.chars().count())),
                );
                self.weather.edit(query);
                self.dirty = true;
                return;
            }
            if matches!(
                self.keyboard_field,
                TextField::InputName | TextField::GreetingName
            ) {
                let length = self.input_name.chars().count();
                self.input_name.extend(
                    text.chars()
                        .filter(|c| !c.is_control())
                        .take(INPUT_NAME_LIMIT.saturating_sub(length)),
                );
                self.dirty = true;
                return;
            }
            self.query.extend(
                text.chars()
                    .filter(|c| !c.is_control())
                    .take(120usize.saturating_sub(self.query.chars().count())),
            );
            self.scroll = 0.;
            self.dirty = true;
        }
    }

    pub fn delete(&mut self) {
        if self.text_input_active() {
            if self.keyboard_field == TextField::Location {
                let mut query = self.weather.query.clone();
                query.pop();
                self.weather.edit(query);
            } else if matches!(
                self.keyboard_field,
                TextField::InputName | TextField::GreetingName
            ) {
                self.input_name.pop();
            } else {
                self.query.pop();
            }
            self.dirty = true;
        }
    }

    pub fn text_input_active(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::Keyboard | Overlay::SystemKeyboard)
        )
    }

    pub fn finish_text_input(&mut self) -> Vec<Effect> {
        if self.text_input_active() {
            self.overlay = None;
            self.panel_started = None;
            self.focus = self.keyboard_return();
            self.pointer = false;
            self.dirty = true;
            return self.commit_text_input();
        }
        vec![]
    }

    fn commit_text_input(&mut self) -> Vec<Effect> {
        if self.keyboard_field == TextField::GreetingName {
            let name = clean_input_name(&std::mem::take(&mut self.input_name));
            if !name.is_empty() && self.preferences.greeting_name != name {
                self.preferences.greeting_name = name;
                return vec![Effect::Save];
            }
            return vec![];
        }
        self.commit_input_name()
    }

    /// Closing the keyboard by any route keeps a typed input name. An empty
    /// field leaves the saved name unchanged; Clear name removes it explicitly.
    fn commit_input_name(&mut self) -> Vec<Effect> {
        let name = std::mem::take(&mut self.input_name);
        if self.keyboard_field != TextField::InputName || clean_input_name(&name).is_empty() {
            return vec![];
        }
        let Some(Subpage::Input(id)) = self.subpage.clone() else {
            return vec![];
        };
        if self.preferences.set_input_name(&id, &name) {
            vec![Effect::Save]
        } else {
            vec![]
        }
    }

    /// Applies the tile list edited on a phone or computer. New tiles join
    /// the end of the Home favorites and removed ones leave favorites and hidden apps.
    pub fn replace_tiles(&mut self, tiles: Vec<CustomTile>) -> Vec<Effect> {
        let removed: Vec<_> = self
            .preferences
            .custom_tiles
            .iter()
            .filter(|old| !tiles.iter().any(|tile| tile.id == old.id))
            .map(|old| old.id.clone())
            .collect();
        for id in &removed {
            self.preferences.remove_tile(id);
        }
        let added: Vec<_> = tiles
            .iter()
            .filter(|tile| self.preferences.custom_tile(&tile.id).is_none())
            .map(|tile| tile.id.clone())
            .collect();
        self.preferences.custom_tiles = tiles;
        self.preferences.sanitize();
        self.sync_custom_tiles();
        if let Target::Tile(id) | Target::TileRemove(id) | Target::TileTest(id) = &self.focus
            && self.preferences.custom_tile(id).is_none()
        {
            if matches!(
                &self.overlay,
                Some(Overlay::Options {
                    restore: Target::Tile(_),
                    ..
                })
            ) {
                self.overlay = None;
                self.panel_started = None;
            }
            self.focus = Target::TileEditor;
        }
        if !added.is_empty() {
            let mut favorites = self.preferences.favorites(&self.inventory.apps);
            for id in added {
                if self.preferences.custom_tile(&id).is_some() && !favorites.contains(&id) {
                    favorites.push(id);
                }
            }
            self.preferences.favorites = Some(favorites);
        }
        vec![Effect::Save]
    }

    fn send_tile(&mut self, tile: CustomTile) -> Vec<Effect> {
        self.notify(
            self.preferences
                .language
                .format("tileSending", &[("tile", &tile.title)]),
        );
        vec![Effect::FireWebhook(tile)]
    }

    pub fn delete_surrounding_text(&mut self, offset: i32, length: i32) {
        if !self.text_input_active() || length <= 0 {
            return;
        }
        // SDL-webOS forwards the native text model's UTF-8 byte offsets,
        // relative to the insertion cursor (at the end of our query).
        let mut query = self.editing_text().to_owned();
        let mut start =
            (query.len() as i64 + i64::from(offset)).clamp(0, query.len() as i64) as usize;
        let mut end = start.saturating_add(length as usize).min(query.len());
        while !query.is_char_boundary(start) {
            start -= 1;
        }
        while !query.is_char_boundary(end) {
            end += 1;
        }
        query.replace_range(start..end, "");
        if self.keyboard_field == TextField::Location {
            self.weather.edit(query);
        } else if matches!(
            self.keyboard_field,
            TextField::InputName | TextField::GreetingName
        ) {
            self.input_name = query;
        } else {
            self.query = query;
            self.scroll = 0.;
        }
        self.dirty = true;
    }

    pub fn editing_text(&self) -> &str {
        match self.keyboard_field {
            TextField::Location => &self.weather.query,
            TextField::InputName => &self.input_name,
            TextField::GreetingName => &self.input_name,
            TextField::Apps => &self.query,
        }
    }
    pub fn open_keyboard(&mut self, field: TextField) {
        self.keyboard_field = field;
        if matches!(
            field,
            TextField::InputName | TextField::GreetingName
        ) {
            // The TV keyboard starts empty, so a new name replaces the old one.
            self.input_name.clear();
        }
        if cfg!(all(
            feature = "webos",
            target_os = "linux",
            target_arch = "arm"
        )) {
            self.overlay = Some(Overlay::SystemKeyboard);
            self.focus = match field {
                TextField::Location => Target::WeatherQuery,
                TextField::InputName => Target::InputRename,
                TextField::GreetingName => Target::GreetingName,
                TextField::Apps => Target::Search,
            };
            self.panel_started = None;
            self.dirty = true;
            return;
        }
        self.overlay = Some(Overlay::Keyboard);
        self.focus = Target::Key(0);
        if !self.preferences.reduced_motion {
            self.panel_started = Some(Instant::now());
        }
        self.dirty = true;
    }
    fn open_location(&mut self) {
        self.weather.edit(String::new());
        self.subpage = Some(Subpage::WeatherLocation);
        self.focus = Target::WeatherQuery;
        self.scroll = 0.;
        if !self.preferences.reduced_motion {
            self.panel_started = Some(Instant::now());
        }
        self.dirty = true;
    }
    fn keyboard_return(&self) -> Target {
        match self.keyboard_field {
            TextField::Location => Target::WeatherSearch,
            TextField::InputName => Target::InputRename,
            TextField::GreetingName => Target::GreetingName,
            TextField::Apps => Target::Search,
        }
    }

    pub fn activate(&mut self) -> Vec<Effect> {
        if self.patch_notes.is_some() {
            return self.close_patch_notes();
        }
        if self.recents_open() {
            use crate::recents::Command;
            return match self.focus.clone() {
                Target::Recent(id) => self.recent_request(Command::Launch(id)),
                Target::RecentRetry => self.recent_request(Command::List),
                _ => vec![],
            };
        }
        if self.moving.take().is_some() {
            // Order was saved at every move. A fresh OK release finishes the
            // mode and keeps the selected favorite, rather than launching it.
            self.dirty = true;
            return vec![];
        }
        self.dirty = true;
        if !self.managing_apps()
            && let Target::App(id) | Target::DockApp(id) = &self.focus
            && let Some(tile) = self.preferences.custom_tile(id).cloned()
        {
            return self.send_tile(tile);
        }
        match self.focus.clone() {
            Target::Nav(index) => self.open(if index == 2 { 0 } else { index }),
            Target::InputsMenu => {
                self.overlay = Some(Overlay::Inputs);
                self.focus = self
                    .inventory
                    .inputs
                    .iter()
                    .find(|input| self.preferences.input_visible(input))
                    .map_or(Target::InputsMenu, |input| Target::Input(input.id.clone()));
            }
            Target::SettingsMenu => {
                self.overlay = Some(Overlay::Settings);
                self.focus = Target::LumaSettings;
            }
            Target::LumaSettings => {
                self.open(2);
                self.section = 0;
                self.focus = Target::Sidebar(0);
            }
            Target::Retry => return vec![Effect::Reload],
            Target::DismissNotice => self.notice = None,
            Target::CloseDialog => return self.back(),
            Target::UploadWallpaper => {
                self.wallpaper_upload = None;
                self.overlay = Some(Overlay::WallpaperUpload);
                self.focus = Target::CloseDialog;
                self.pressed = None;
            }
            Target::TileEditor => {
                self.tile_editor = None;
                self.overlay = Some(Overlay::TileEditor);
                self.focus = Target::CloseDialog;
                self.pressed = None;
            }
            Target::WallpaperSource => {
                use crate::model::WallpaperSource;
                let all = WallpaperSource::ALL;
                let next = all[(all
                    .iter()
                    .position(|s| *s == self.preferences.wallpaper_source)
                    .unwrap_or(0)
                    + 1)
                    % all.len()];
                self.preferences.wallpaper_source = next;
                return vec![Effect::Save, Effect::ConnectionsChanged];
            }
            Target::NasBrowse => return self.open_nas_browser(),
            Target::NextWallpaper => {
                if self.nas_busy {
                    return vec![];
                }
                return self.pick_wallpaper(unix_now());
            }
            Target::NasRefresh => {
                if !self.preferences.webdav.configured() {
                    self.notify(self.preferences.language.t("nasNotSetUp"));
                    return vec![];
                }
                self.nas_refreshing = true;
                self.nas_error = None;
                self.dirty = true;
                return vec![Effect::NasCheck];
            }
            Target::BackgroundColour => {
                self.subpage = Some(Subpage::Colour(self.preferences.gradient_style.clone()));
                self.focus = Target::Colour(self.colour_index());
                self.scroll = 0.;
                self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                return vec![];
            }
            Target::Colour(index) => {
                let Some((id, _)) = crate::model::GRADIENT_STYLES.get(index) else {
                    return vec![];
                };
                // Keep it: closing restores the colour the page holds, now this one.
                self.preferences.gradient_style = (*id).to_owned();
                self.subpage = Some(Subpage::Colour((*id).to_owned()));
                self.close_subpage();
                return vec![Effect::Save];
            }
            Target::Cached(index) => {
                let Some(item) = self
                    .cached_pictures()
                    .get(index)
                    .map(|item| item.id.clone())
                else {
                    return vec![];
                };
                if item == self.preferences.background || self.nas_busy {
                    return vec![];
                }
                self.nas_busy = true;
                self.wallpaper_pending = Some((Instant::now(), "NAS", String::new()));
                return vec![Effect::NasShow(item)];
            }
            Target::WallpaperFit => {
                self.preferences.wallpaper_fit = self.preferences.wallpaper_fit.next();
                self.dirty = true;
                let mut effects = vec![Effect::Save];
                // Show the new fit on the NAS picture at once.
                if self.preferences.background.starts_with("nas-") && !self.nas_busy {
                    effects.extend(self.pick_wallpaper(unix_now()));
                }
                return effects;
            }
            Target::NasView => {
                self.preferences.nas_all_pictures = !self.preferences.nas_all_pictures;
                self.subpage = Some(Subpage::Nas(String::new()));
                self.scroll = 0.;
                self.dirty = true;
                return vec![Effect::Save];
            }
            Target::NasUseFolder => {
                let folder = if self.preferences.nas_all_pictures {
                    String::new()
                } else {
                    self.nas_folder().unwrap_or_default().to_owned()
                };
                return self.nas_toggle(&folder);
            }
            Target::NasClear => {
                self.preferences.nas_selection.clear();
                self.dirty = true;
                return vec![Effect::Save];
            }
            Target::NasItem(index) => {
                let Some((path, folder)) = self.nas_items().get(index).cloned() else {
                    return vec![];
                };
                if !folder {
                    return self.nas_toggle(&path);
                }
                self.subpage = Some(Subpage::Nas(path));
                self.scroll = 0.;
                self.focus = if self.nas_items().is_empty() {
                    Target::NasView
                } else {
                    Target::NasItem(0)
                };
                self.dirty = true;
                return vec![];
            }
            Target::TvSettings => {
                if matches!(self.overlay, Some(Overlay::Settings)) {
                    self.back();
                }
                return vec![Effect::Launch("com.palm.app.settings".into())];
            }
            Target::NextBackground => {
                if matches!(self.overlay, Some(Overlay::Settings)) {
                    self.back();
                }
                if self.nas_busy {
                    return vec![];
                }
                return self.pick_wallpaper(unix_now());
            }
            Target::App(_) if self.managing_apps() && !self.launching => self.options(),
            Target::App(id) | Target::DockApp(id) | Target::Input(id) if !self.launching => {
                if matches!(self.overlay, Some(Overlay::Inputs)) {
                    self.back();
                }
                return vec![Effect::Launch(id)];
            }
            Target::OpenApp if !self.launching => {
                if let Some(Overlay::Options { id, .. }) = &self.overlay
                    && self.inventory.apps.iter().any(|app| &app.id == id)
                {
                    let id = id.clone();
                    self.back();
                    if let Some(tile) = self.preferences.custom_tile(&id).cloned() {
                        return self.send_tile(tile);
                    }
                    return vec![Effect::Launch(id)];
                }
            }
            Target::Filter(index) => {
                self.filter = if self.filter == index { 0 } else { index };
                self.scroll = 0.;
            }
            Target::Search => {
                self.open_keyboard(TextField::Apps);
            }
            Target::WeatherConfigure => {
                self.active_weather = HomeWidget::Weather;
                self.open(2);
                self.section = WIDGETS_SECTION;
                self.open_location();
                self.open_keyboard(TextField::Location);
            }
            Target::WeatherLocation => self.open_location(),
            Target::WeatherTemperature => {
                self.subpage = Some(Subpage::Temperature);
                self.focus = Target::Choice(usize::from(
                    self.preferences.weather_settings(self.active_weather).unit == Unit::Fahrenheit,
                ));
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
            }
            Target::WeatherSize => {
                if let Some(Overlay::WidgetOptions { cell }) = self.overlay
                    && let Some(widget) =
                        WidgetPosition::from_cell(cell).and_then(|p| self.preferences.widget_at(p))
                {
                    self.active_weather = widget;
                }
                self.preferences
                    .toggle_weather_widget_size(self.active_weather);
                if matches!(self.overlay, Some(Overlay::WidgetOptions { .. })) {
                    // A non-anchor cell may disappear on shrink, and expanding
                    // at an edge may relocate Weather. Keep its popup attached.
                    self.overlay = Some(Overlay::WidgetOptions {
                        cell: self.preferences.widget_position(self.active_weather).cell(),
                    });
                }
                return vec![Effect::Save];
            }
            Target::WeatherStyle => {
                self.subpage = Some(Subpage::WeatherStyle);
                self.focus = Target::Choice(
                    self.preferences
                        .weather_settings(self.active_weather)
                        .style
                        .index(),
                );
                self.scroll = 0.;
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
            }
            Target::WeatherShowLocation => {
                self.preferences
                    .edit_weather(self.active_weather, |config| {
                        config.show_location = !config.show_location;
                    });
                return vec![Effect::Save];
            }
            Target::WeatherShowIcon => {
                self.preferences
                    .edit_weather(self.active_weather, |config| {
                        config.show_icon = !config.show_icon;
                    });
                return vec![Effect::Save];
            }
            Target::WeatherIcons => {
                self.subpage = Some(Subpage::WeatherIcons);
                self.focus = Target::Choice(
                    self.preferences
                        .weather_settings(self.active_weather)
                        .icons
                        .index(),
                );
                self.scroll = 0.;
                self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
            }
            Target::Group(group) => {
                self.section = group.section();
                self.subpage = Some(Subpage::Group(group));
                self.focus = match group {
                    Group::TvIntegration => Target::Setting(TV_INPUT_ROW),
                    Group::Maintenance => Target::Setting(3),
                    Group::About => Target::Attributions,
                    Group::Accent => Target::Accent(self.preferences.accent.swatch()),
                    Group::WidgetLook => Target::Setting(WIDGET_SHADOW_ROW),
                    Group::Slideshow => Target::Setting(SLIDESHOW_ROW),
                    Group::Display => Target::Setting(RESOLUTION_ROW),
                    Group::Phone => Target::Setting(PHONE_LINK_ROW),
                    Group::BackgroundFilters => Target::WallpaperGradient,
                };
                self.scroll = 0.;
                self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                return vec![];
            }
            Target::Note(index) => {
                let id = self.phone.shown().get(index).map(|note| note.id);
                if let Some(id) = id {
                    self.phone.notes.retain(|note| note.id != id);
                    self.phone_changed = true;
                    let left = self.phone.notes.len();
                    self.focus = if left == 0 {
                        Target::Setting(NOTES_LINK_ROW)
                    } else {
                        Target::Note(index.min(left - 1))
                    };
                    self.notify(self.preferences.language.t("noteDeleted"));
                }
                return vec![];
            }
            Target::Attributions => {
                self.subpage = Some(Subpage::Attributions);
                self.focus = Target::AttributionText;
                self.scroll = 0.;
                self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
            }
            Target::AttributionText => {}
            Target::WeatherQuery => self.open_keyboard(TextField::Location),
            Target::GreetingWeather => {
                self.preferences.greeting_weather = !self.preferences.greeting_weather;
                return vec![Effect::Save];
            }
            Target::DateToggle => {
                self.preferences.show_date = !self.preferences.show_date;
                return vec![Effect::Save];
            }
            Target::GreetingStyle => {
                self.subpage = Some(Subpage::GreetingStyle);
                self.focus = Target::Choice(self.preferences.greeting_style.index());
                self.scroll = 0.;
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
            }
            Target::DateFormat => {
                self.subpage = Some(Subpage::DateFormat);
                self.focus = Target::Choice(self.preferences.date_format.index());
                self.scroll = 0.;
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
            }
            Target::ClockFormat | Target::ClockTimeFormat => {
                let format = self.focus == Target::ClockFormat;
                self.subpage = Some(if format {
                    Subpage::ClockFormat
                } else {
                    Subpage::TimeFormat
                });
                self.focus = Target::Choice(usize::from(if format {
                    self.preferences.hour_24
                } else {
                    self.preferences.show_seconds
                }));
                self.scroll = 0.;
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
            }
            Target::InputIcon => {
                if let Some(Subpage::Input(id)) = self.subpage.clone() {
                    let selected = self
                        .preferences
                        .input_icon(&id)
                        .and_then(|saved| {
                            crate::model::INPUT_ICONS
                                .iter()
                                .position(|(icon, _)| *icon == saved)
                        })
                        .map_or(0, |index| index + 1);
                    self.subpage = Some(Subpage::InputIcons(id));
                    self.focus = Target::Choice(selected);
                    self.scroll = 0.;
                    if !self.preferences.reduced_motion {
                        self.panel_started = Some(Instant::now());
                    }
                }
            }
            Target::InputRename => self.open_keyboard(TextField::InputName),
            Target::GreetingName => self.open_keyboard(TextField::GreetingName),
            Target::GreetingNameReset => {
                self.focus = Target::GreetingName;
                if !self.preferences.greeting_name.is_empty() {
                    self.preferences.greeting_name.clear();
                    return vec![Effect::Save];
                }
            }
            Target::WidgetCell(cell) if cell < HOME_GRID_CELLS => {
                if let Some(widget) = WidgetPosition::from_cell(cell)
                    .and_then(|position| self.preferences.widget_at(position))
                {
                    self.overlay = Some(Overlay::WidgetOptions { cell });
                    self.focus = Target::ConfigureWidget(widget);
                } else {
                    self.open_widget_catalog(cell);
                }
                self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
            }
            Target::WidgetAdd => {
                self.open_widget_catalog(0);
            }
            Target::WidgetReset => {
                if self.preferences.reset_widgets() {
                    return vec![Effect::Save];
                }
            }
            Target::AddWidget(widget) => {
                if self.preferences.has_widget(widget) {
                    return vec![];
                }
                if let Some(Overlay::WidgetCatalog { cell, .. }) = self.overlay.take() {
                    self.preferences.prepare_widget(widget);
                    self.subpage = Some(Subpage::WidgetPosition(widget));
                    let cell = WidgetPosition::from_cell(cell)
                        .filter(|position| self.preferences.can_place_widget(widget, *position))
                        .or_else(|| {
                            (0..HOME_GRID_CELLS)
                                .filter_map(WidgetPosition::from_cell)
                                .find(|position| {
                                    self.preferences.can_place_widget(widget, *position)
                                })
                        })
                        .map_or(cell, WidgetPosition::cell);
                    self.focus = Target::Choice(cell);
                    self.widget_position_cell = cell;
                    self.panel_started = None;
                    self.scroll = 0.;
                }
            }
            Target::RemoveWidget(widget) => {
                if let Some(Overlay::WidgetOptions { cell }) = self.overlay.take() {
                    self.preferences.set_widget_present(widget, false);
                    if widget.kind() == HomeWidget::Weather {
                        self.widget_weather_mut(widget).invalidate_forecast();
                    }
                    self.focus = Target::WidgetCell(cell);
                    self.panel_started = None;
                    return vec![Effect::Save];
                }
            }
            Target::ConfigureWidget(widget) => {
                if self.page != Page::Settings {
                    self.open(2);
                }
                self.section = WIDGETS_SECTION;
                self.overlay = None;
                if widget.kind() == HomeWidget::Weather {
                    self.active_weather = widget;
                }
                if widget == HomeWidget::Forecast {
                    // The forecast follows the main weather widget's location and unit.
                    self.active_weather = HomeWidget::Weather;
                }
                if matches!(widget, HomeWidget::Notes | HomeWidget::Forecast) {
                    (self.subpage, self.focus) = if widget == HomeWidget::Notes {
                        (Some(Subpage::Notes), Target::Setting(NOTES_WIDTH_ROW))
                    } else {
                        (Some(Subpage::Forecast), Target::Setting(FORECAST_WIDTH_ROW))
                    };
                    self.scroll = 0.;
                    self.panel_started = None;
                    return vec![];
                }
                self.subpage = Some(match widget.kind() {
                    HomeWidget::Greeting => Subpage::Greeting,
                    HomeWidget::Weather | HomeWidget::Forecast => Subpage::Weather,
                    _ => unreachable!(),
                });
                self.focus = match widget.kind() {
                    HomeWidget::Greeting => Target::Setting(GREETING_WIDTH_ROW),
                    HomeWidget::Weather | HomeWidget::Forecast => Target::WeatherLocation,
                    _ => unreachable!(),
                };
                self.scroll = 0.;
                self.panel_started = None;
            }
            Target::Widget(index) => {
                self.active_weather = HomeWidget::Weather;
                let (subpage, focus) = match index {
                    0 => (Subpage::Greeting, Target::DateToggle),
                    1 => (Subpage::Weather, Target::WeatherLocation),
                    2 => (Subpage::Shortcuts, Target::TileEditor),
                    _ => return vec![],
                };
                self.section = WIDGETS_SECTION;
                self.subpage = Some(subpage);
                self.focus = focus;
                self.scroll = 0.;
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
            }
            Target::MoveWidget(widget) => {
                self.overlay = None;
                let position = self.preferences.widget_position(widget);
                self.subpage = Some(Subpage::WidgetPosition(widget));
                self.focus = Target::Choice(position.cell());
                self.widget_position_cell = position.cell();
                self.scroll = 0.;
                self.panel_started = None;
            }
            Target::InstallUpdate => {
                if !self.update_busy()
                    && let Some(version) = &self.available_update
                {
                    let version = version.clone();
                    if crate::update::requires_home_chooser_confirmation(
                        env!("CARGO_PKG_VERSION"),
                        &version,
                    ) {
                        self.overlay = Some(Overlay::UpdateConfirmation { version });
                        self.focus = Target::CloseDialog;
                        self.pressed = None;
                        self.panel_started = None;
                        return vec![];
                    }
                    self.update = crate::update::InstallStatus::Downloading(0);
                    return vec![Effect::UpdateDownload(version)];
                }
            }
            Target::ConfirmUpdate => {
                if !self.update_busy()
                    && let Some(Overlay::UpdateConfirmation { version }) = &self.overlay
                    && self.available_update.as_ref() == Some(version)
                {
                    let version = version.clone();
                    self.overlay = None;
                    self.focus = Target::InstallUpdate;
                    self.pressed = None;
                    self.update = crate::update::InstallStatus::Downloading(0);
                    return vec![Effect::UpdateDownload(version)];
                }
            }
            Target::CheckUpdates => {
                if !self.update_busy() {
                    self.update = crate::update::InstallStatus::Idle;
                    self.update_status = crate::update::Status::Checking;
                    self.update_check_requested = true;
                    self.dirty = true;
                }
            }
            Target::Tile(_) => self.options(),
            Target::TileTest(id) => {
                if matches!(&self.overlay, Some(Overlay::Options { id: current, restore: Target::Tile(_), .. }) if current == &id)
                    && let Some(tile) = self.preferences.custom_tile(&id).cloned()
                {
                    return self.send_tile(tile);
                }
            }
            Target::TileRemove(id) => {
                if matches!(&self.overlay, Some(Overlay::Options { id: current, restore: Target::Tile(_), .. }) if current == &id)
                    && let Some(tile) = self.preferences.remove_tile(&id)
                {
                    self.overlay = None;
                    self.notify(
                        self.preferences
                            .language
                            .format("tileRemoved", &[("tile", &tile.title)]),
                    );
                    self.subpage = Some(Subpage::Shortcuts);
                    self.panel_started = None;
                    self.scroll = 0.;
                    self.sync_custom_tiles();
                    self.focus = Target::TileEditor;
                    return vec![Effect::Save];
                }
            }
            Target::InputNameReset => {
                if let Some(Subpage::Input(id)) = &self.subpage
                    && self.preferences.input_names.remove(id).is_some()
                {
                    self.focus = Target::InputRename;
                    return vec![Effect::Save];
                }
            }
            Target::WeatherSearch => {
                return self
                    .weather
                    .search(self.preferences.language)
                    .map(|command| vec![Effect::Weather(command)])
                    .unwrap_or_default();
            }
            Target::WeatherClear => {
                self.preferences
                    .edit_weather(self.active_weather, |config| config.location = None);
                self.widget_weather_mut(self.active_weather)
                    .remove_location();
                self.weather.cancel_search();
                self.focus = Target::WeatherSearch;
                return vec![
                    Effect::Save,
                    Effect::Weather(match self.active_weather {
                        HomeWidget::ExtraWeather(index) => {
                            weather::Command::ClearWidgetCache(index)
                        }
                        _ => weather::Command::ClearCache,
                    }),
                ];
            }
            Target::WeatherResult(index) => {
                if let Some(place) = self.weather.results.get(index).cloned() {
                    self.preferences
                        .edit_weather(self.active_weather, |config| config.location = Some(place));
                    self.widget_weather_mut(self.active_weather)
                        .invalidate_forecast();
                    self.weather.cancel_search();
                    self.focus = Target::WeatherSearch;
                    return vec![Effect::Save];
                }
            }
            Target::Sidebar(index) => {
                self.section = index;
                self.scroll = 0.;
                self.subpage = None;
                self.focus = self.section_entry();
            }
            Target::Accent(index) => {
                if self.preferences.accent.swatch() == index {
                    return vec![];
                }
                self.preferences.accent.choose(index);
                return vec![Effect::Save];
            }
            Target::Setting(index) => {
                match index {
                    PHONE_LINK_ROW => {
                        self.preferences.phone_link = !self.preferences.phone_link;
                        return vec![Effect::Save];
                    }
                    PHONE_LINK_SHOW_ROW => {
                        self.overlay = Some(Overlay::PhoneLink);
                        self.focus = Target::CloseDialog;
                        self.pressed = None;
                        if !self.preferences.phone_link {
                            self.preferences.phone_link = true;
                            return vec![Effect::Save];
                        }
                        return vec![];
                    }
                    HOME_ASSISTANT_ROW => {
                        self.home_assistant_toggle = true;
                        if self.phone.home_assistant_key().is_empty() && !self.preferences.phone_link {
                            self.preferences.phone_link = true;
                            return vec![Effect::Save];
                        }
                        return vec![];
                    }
                    PHONE_LINK_NEW_ROW => {
                        self.phone_new_link = true;
                        self.preferences.phone_link = true;
                        return vec![Effect::Save];
                    }
                    PHONE_SETUP_ROW => {
                        self.phone_setup = None;
                        self.overlay = Some(Overlay::PhoneSetup);
                        self.focus = Target::CloseDialog;
                        self.pressed = None;
                        return vec![];
                    }
                    RESET_ROW => {
                        self.overlay = Some(Overlay::ResetData);
                        self.focus = Target::CancelDelete;
                        self.pressed = None;
                        self.pointer = false;
                        return vec![];
                    }
                    ACCENT_FOCUS_ROW => {
                        self.preferences.accent.use_focus = !self.preferences.accent.use_focus
                    }
                    ACCENT_NAV_ROW => {
                        self.preferences.accent.use_nav = !self.preferences.accent.use_nav
                    }
                    ACCENT_HEADLINE_ROW => {
                        self.preferences.accent.use_headline = !self.preferences.accent.use_headline
                    }
                    WIDGET_SHADOW_ROW => {
                        self.preferences.widget_shadow = self.preferences.widget_shadow.next()
                    }
                    THEME_FILTER_ROW => {
                        self.preferences.theme_filter = !self.preferences.theme_filter
                    }
                    THEMED_ICONS_ROW => {
                        self.preferences.themed_icons = !self.preferences.themed_icons
                    }
                    VIGNETTE_ROW => {
                        self.preferences.wallpaper_vignette = self.preferences.wallpaper_vignette.next()
                    }
                    TONE_ROW => {
                        self.preferences.wallpaper_tone = self.preferences.wallpaper_tone.next()
                    }
                    EFFECT_ROW => {
                        self.preferences.wallpaper_effect = self.preferences.wallpaper_effect.next()
                    }
                    CONNECT_WIDGETS_ROW => {
                        self.preferences.connect_widgets = !self.preferences.connect_widgets
                    }
                    GLASS_FROST_ROW => {
                        self.preferences.glass_frost = crate::model::next_choice(
                            &crate::model::GLASS_FROSTS,
                            self.preferences.glass_frost,
                        )
                    }
                    SHADOW_STRENGTH_ROW => {
                        if !self.preferences.widget_shadow.has_strength() {
                            return vec![];
                        }
                        self.preferences.widget_shadow_strength =
                            self.preferences.widget_shadow_strength.next()
                    }
                    RESOLUTION_ROW => {
                        self.preferences.resolution_4k = !self.preferences.resolution_4k
                    }
                    TEXT_SIZE_ROW => {
                        let index = TEXT_SIZES
                            .iter()
                            .position(|size| *size == self.preferences.text_size)
                            .map_or(4, |index| (index + 1) % TEXT_SIZES.len());
                        self.preferences.text_size = TEXT_SIZES[index];
                    }
                    SLIDESHOW_ROW => {
                        let all = crate::model::SLIDESHOW_AFTER;
                        let index = all
                            .iter()
                            .position(|value| *value == self.preferences.slideshow_after)
                            .map_or(0, |index| (index + 1) % all.len());
                        self.preferences.slideshow_after = all[index];
                    }
                    SLIDE_INTERVAL_ROW => {
                        let all = crate::model::SLIDESHOW_INTERVALS;
                        let index = all
                            .iter()
                            .position(|value| *value == self.preferences.slideshow_interval)
                            .map_or(0, |index| (index + 1) % all.len());
                        self.preferences.slideshow_interval = all[index];
                    }
                    SLIDE_TRANSITION_ROW => {
                        self.subpage = Some(Subpage::Transitions);
                        self.focus = Target::Choice(0);
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    STYLE_ROW => {
                        let current = self.preferences.ui_style;
                        self.subpage = Some(Subpage::Style(current));
                        self.focus = Target::Choice(
                            crate::model::UiStyle::ALL
                                .iter()
                                .position(|style| *style == current)
                                .unwrap_or(0),
                        );
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    SLIDE_MOTION_ROW => {
                        self.preferences.slideshow_zoom = crate::model::next_choice(
                            &crate::model::SLIDE_ZOOMS,
                            self.preferences.slideshow_zoom,
                        )
                    }
                    SLIDE_PAN_ROW => {
                        self.preferences.slideshow_pan = crate::model::next_choice(
                            &crate::model::SLIDE_PANS,
                            self.preferences.slideshow_pan,
                        )
                    }
                    SLIDE_SPEED_ROW => {
                        if !self.preferences.slideshow_moves() {
                            return vec![];
                        }
                        self.preferences.slideshow_speed = self.preferences.slideshow_speed.next()
                    }
                    SLIDE_TILT_ROW => {
                        self.preferences.slideshow_tilt_tenths = crate::model::next_choice(
                            &crate::model::SLIDE_TILTS,
                            self.preferences.slideshow_tilt_tenths,
                        )
                    }
                    NOTES_WIDTH_ROW | NOTES_HEIGHT_ROW | GREETING_WIDTH_ROW | GREETING_HEIGHT_ROW
                    | FORECAST_WIDTH_ROW | FORECAST_HEIGHT_ROW => {
                        let widget = match index {
                            NOTES_WIDTH_ROW | NOTES_HEIGHT_ROW => HomeWidget::Notes,
                            GREETING_WIDTH_ROW | GREETING_HEIGHT_ROW => HomeWidget::Greeting,
                            _ => HomeWidget::Forecast,
                        };
                        let width =
                            matches!(index, NOTES_WIDTH_ROW | GREETING_WIDTH_ROW | FORECAST_WIDTH_ROW);
                        if !self.preferences.step_widget_size(widget, width) {
                            self.notify(self.preferences.language.t("notesNoSize"));
                            return vec![];
                        }
                    }
                    FORECAST_WEATHER_ROW => {
                        self.active_weather = HomeWidget::Weather;
                        self.subpage = Some(Subpage::Weather);
                        self.focus = Target::WeatherLocation;
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    NOTES_ALL_ROW => self.preferences.notes_all = !self.preferences.notes_all,
                    GALLERY_ROW => {
                        self.subpage = Some(Subpage::Gallery);
                        self.scroll = 0.;
                        self.pointer = false;
                        self.focus = self
                            .gallery_targets()
                            .into_iter()
                            .find(|target| match target {
                                Target::Background(index) => {
                                    self.background_id(*index)
                                        == Some(self.preferences.background.as_str())
                                }
                                _ => false,
                            })
                            .or_else(|| self.gallery_targets().first().cloned())
                            .unwrap_or(Target::Setting(GALLERY_ROW));
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    NOTES_ALIGN_ROW => {
                        self.preferences.notes_right = !self.preferences.notes_right
                    }
                    NOTES_TEXT_ROW => {
                        self.preferences.notes_text = (self.preferences.notes_text + 1) % 4
                    }
                    NOTES_LINK_ROW => {
                        self.section = SYSTEM_SECTION;
                        self.subpage = Some(Subpage::Group(Group::Phone));
                        self.focus = Target::Setting(PHONE_LINK_ROW);
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    COLOR_EMOJI_ROW => {
                        self.preferences.color_emoji = !self.preferences.color_emoji
                    }
                    SLIDE_FADE_ROW => {
                        self.preferences.slideshow_fade = crate::model::next_choice(
                            &crate::model::SLIDE_FADES,
                            self.preferences.slideshow_fade,
                        )
                    }
                    SLIDE_NOTES_ROW => {
                        self.preferences.slideshow_notes = !self.preferences.slideshow_notes
                    }
                    SLIDE_FILL_ROW => {
                        self.preferences.slideshow_fill = !self.preferences.slideshow_fill
                    }
                    SLIDE_CLOCK_ROW => {
                        self.preferences.slideshow_clock = !self.preferences.slideshow_clock
                    }
                    SLIDE_NAME_ROW => {
                        self.preferences.slideshow_name = !self.preferences.slideshow_name
                    }
                    NAS_POOL_ROW => {
                        let sizes = NAS_POOL_SIZES;
                        let index = sizes
                            .iter()
                            .position(|size| *size == self.preferences.nas_pool)
                            .map_or(2, |index| (index + 1) % sizes.len());
                        self.preferences.nas_pool = sizes[index];
                    }
                    14 => {
                        self.preferences.show_drawer_app_names =
                            !self.preferences.show_drawer_app_names
                    }
                    SMOOTH_DRAWER_FADE_SETTING => {
                        self.preferences.smooth_drawer_fade = !self.preferences.smooth_drawer_fade
                    }
                    13 => {
                        self.subpage = Some(Subpage::AppDrawer);
                        self.focus = Target::Setting(15);
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    15 => {
                        self.subpage = Some(Subpage::AppDrawerStyle);
                        self.focus = Target::Choice(usize::from(
                            self.preferences.app_drawer_style
                                == crate::model::AppDrawerStyle::Minimal,
                        ));
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    10 => {
                        self.subpage = Some(Subpage::AppSorting);
                        self.focus = Target::Choice(usize::from(
                            self.preferences.app_sorting == crate::model::AppSorting::Usage,
                        ));
                        self.scroll = 0.;
                        if !self.preferences.reduced_motion {
                            self.panel_started = Some(Instant::now());
                        }
                        return vec![];
                    }
                    1 => {
                        self.subpage = Some(Subpage::Clock);
                        self.scroll = 0.;
                        if !self.preferences.reduced_motion {
                            self.panel_started = Some(Instant::now());
                        }
                        self.focus = Target::ClockFormat;
                        return vec![];
                    }
                    2 => self.preferences.reduced_motion = !self.preferences.reduced_motion,
                    11 => self.preferences.ui_sounds = !self.preferences.ui_sounds,
                    12 => {
                        self.subpage = Some(Subpage::RecentApps);
                        self.focus = Target::Choice(
                            crate::model::RecentAppsBehavior::ALL
                                .iter()
                                .position(|mode| *mode == self.preferences.recent_apps_behavior)
                                .unwrap_or(1),
                        );
                        self.scroll = 0.;
                        self.panel_started = (!self.preferences.reduced_motion).then(Instant::now);
                        return vec![];
                    }
                    4 => {
                        self.subpage = Some(Subpage::Language);
                        self.focus = Target::Choice(self.preferences.language.index());
                        if !self.preferences.reduced_motion {
                            self.panel_started = Some(Instant::now());
                        }
                        return vec![];
                    }
                    5 => return vec![Effect::Quit],
                    TV_INPUT_ROW => {
                        let enable = match self.tv_input {
                            TvInput::Busy => return vec![],
                            TvInput::Known(registered) => !registered,
                            TvInput::Unknown | TvInput::Unavailable => true,
                        };
                        self.tv_input = TvInput::Busy;
                        self.dirty = true;
                        return vec![Effect::TvInput(Some(enable))];
                    }
                    POWER_ON_ROW => {
                        let enable = match self.power_on {
                            TvInput::Busy => return vec![],
                            TvInput::Known(enabled) => !enabled,
                            TvInput::Unknown | TvInput::Unavailable => true,
                        };
                        self.power_on = TvInput::Busy;
                        self.dirty = true;
                        return vec![Effect::PowerOn(Some(enable))];
                    }
                    9 => {
                        self.reset_icon_cache = true;
                        return vec![];
                    }
                    7 => {
                        self.subpage = Some(Subpage::TextRendering);
                        self.focus = Target::Choice(self.preferences.text_rendering.index());
                        self.scroll = 0.;
                        if !self.preferences.reduced_motion {
                            self.panel_started = Some(Instant::now());
                        }
                        return vec![];
                    }
                    _ => return vec![Effect::Reload],
                }
                return vec![Effect::Save];
            }
            Target::Background(_) => {
                self.options();
            }
            Target::WallpaperCycle => {
                // Off → at start → at start and every 15 minutes → off.
                let p = &mut self.preferences;
                (p.wallpaper_random_start, p.wallpaper_cycle) =
                    match (p.wallpaper_random_start, p.wallpaper_cycle) {
                        (false, false) => (true, false),
                        (true, false) => (true, true),
                        _ => (false, false),
                    };
                p.wallpaper_changed = unix_now();
                return vec![Effect::Save];
            }
            Target::WallpaperGradient => {
                // Off, subtle, medium, strong, off again.
                let preferences = &mut self.preferences;
                match (
                    preferences.wallpaper_gradient,
                    preferences.subtle_photo_gradient,
                ) {
                    (false, _) => {
                        preferences.wallpaper_gradient = true;
                        preferences.subtle_photo_gradient = true;
                        preferences.gradient_medium = false;
                        return vec![Effect::Save, Effect::PrepareSubtleWallpapers];
                    }
                    (true, true) if !preferences.gradient_medium => {
                        preferences.gradient_medium = true;
                    }
                    (true, true) => {
                        preferences.subtle_photo_gradient = false;
                        preferences.gradient_medium = false;
                    }
                    (true, false) => preferences.wallpaper_gradient = false,
                }
                return vec![Effect::Save];
            }
            Target::UseBackground => {
                let Some(Overlay::BackgroundOptions { id, .. }) = self.overlay.clone() else {
                    return vec![];
                };
                if self.deleting_wallpaper.as_deref() == Some(&id) {
                    return vec![];
                }
                if !self.background_ids().any(|known| known == id) {
                    return self.back();
                }
                if !self.preferences.reduced_motion && self.preferences.background != id {
                    self.previous_background =
                        Some((self.preferences.background.clone(), Instant::now()));
                    self.background_fade = BACKGROUND_FADE;
                }
                self.preferences.background = id;
                self.preferences.wallpaper_changed = unix_now();
                self.back();
                return vec![Effect::Save];
            }
            Target::DeleteBackground => {
                if let Some(Overlay::BackgroundOptions { id, restore }) = self.overlay.clone()
                    && self.can_delete_background(&id)
                    && self.deleting_wallpaper.is_none()
                {
                    self.overlay = Some(Overlay::BackgroundDelete { id, restore });
                    self.focus = Target::CancelDelete;
                    self.pointer = false;
                    self.pressed = None;
                    self.panel_started = None;
                }
            }
            Target::InputMode(id) => {
                let mode = self
                    .preferences
                    .input_modes
                    .get(&id)
                    .copied()
                    .unwrap_or_default();
                self.subpage = Some(Subpage::Input(id));
                if !self.preferences.reduced_motion {
                    self.panel_started = Some(Instant::now());
                }
                self.focus = Target::Choice(match mode {
                    InputMode::On => 0,
                    InputMode::Off => 1,
                    InputMode::Auto => 2,
                    InputMode::NotHome => 3,
                });
            }
            Target::Choice(index) => {
                match self.subpage.clone() {
                    Some(Subpage::WidgetPosition(widget)) => {
                        let Some(position) = WidgetPosition::from_cell(index) else {
                            return vec![];
                        };
                        if !self.preferences.can_place_widget(widget, position) {
                            return vec![];
                        }
                        let added = !self.preferences.has_widget(widget);
                        let changed = self.preferences.place_widget(widget, position);
                        self.preferences.set_widget_present(widget, true);
                        if added && widget.kind() == HomeWidget::Weather {
                            self.widget_weather_mut(widget).invalidate_forecast();
                        }
                        self.close_subpage();
                        return if changed || added {
                            vec![Effect::Save]
                        } else {
                            vec![]
                        };
                    }
                    Some(Subpage::WeatherStyle) => {
                        self.preferences.set_weather_widget_style(
                            self.active_weather,
                            crate::model::WeatherStyle::ALL
                                [index.min(crate::model::WeatherStyle::ALL.len() - 1)],
                        );
                    }
                    Some(Subpage::WeatherIcons) => {
                        let Some(style) = crate::model::WeatherIconStyle::ALL.get(index) else {
                            return vec![];
                        };
                        self.preferences
                            .edit_weather(self.active_weather, |config| config.icons = *style);
                    }
                    Some(Subpage::AppDrawerStyle) => {
                        self.preferences.app_drawer_style =
                            crate::model::AppDrawerStyle::ALL[index.min(1)];
                    }
                    Some(Subpage::AppSorting) => {
                        self.preferences.app_sorting = crate::model::AppSorting::ALL[index.min(1)];
                    }
                    Some(Subpage::RecentApps) => {
                        self.preferences.recent_apps_behavior =
                            crate::model::RecentAppsBehavior::ALL[index.min(2)];
                    }
                    Some(Subpage::ClockFormat) => self.preferences.hour_24 = index == 1,
                    Some(Subpage::TimeFormat) => self.preferences.show_seconds = index == 1,
                    Some(Subpage::DateFormat) => {
                        self.preferences.date_format = crate::model::DateFormat::ALL[index.min(3)];
                    }
                    Some(Subpage::Style(_)) => {
                        let style = crate::model::UiStyle::ALL
                            [index.min(crate::model::UiStyle::ALL.len() - 1)];
                        self.preferences.ui_style = style;
                        self.apply_theme_art();
                        // Closing restores the style the page holds: now this one.
                        self.subpage = Some(Subpage::Style(style));
                    }
                    Some(Subpage::Transitions) => {
                        // Several can be on; the last one stays.
                        let Some(transition) = crate::model::SlideTransition::ALL.get(index) else {
                            return vec![];
                        };
                        let chosen = &mut self.preferences.slideshow_transitions;
                        if let Some(position) = chosen.iter().position(|t| t == transition) {
                            if chosen.len() == 1 {
                                return vec![];
                            }
                            chosen.remove(position);
                        } else {
                            chosen.push(*transition);
                        }
                        self.dirty = true;
                        return vec![Effect::Save];
                    }
                    Some(Subpage::GreetingStyle) => {
                        self.preferences.greeting_style = crate::greetings::GreetingStyle::ALL
                            [index.min(crate::greetings::GreetingStyle::ALL.len() - 1)];
                    }
                    Some(Subpage::InputIcons(id)) => {
                        let icon = if index == 0 {
                            ""
                        } else if let Some((icon, _)) = crate::model::INPUT_ICONS.get(index - 1) {
                            *icon
                        } else {
                            return vec![];
                        };
                        let changed = self.preferences.set_input_icon(&id, icon);
                        self.close_subpage();
                        return if changed { vec![Effect::Save] } else { vec![] };
                    }
                    Some(Subpage::Input(id)) => {
                        self.preferences.input_modes.insert(
                            id,
                            [
                                InputMode::On,
                                InputMode::Off,
                                InputMode::Auto,
                                InputMode::NotHome,
                            ][index.min(3)],
                        );
                    }
                    Some(Subpage::Temperature) => {
                        self.preferences
                            .edit_weather(self.active_weather, |config| {
                                config.unit = if index == 1 {
                                    Unit::Fahrenheit
                                } else {
                                    Unit::Celsius
                                }
                            });
                    }
                    Some(Subpage::Language) => {
                        self.preferences.language =
                            Language::ALL[index.min(Language::ALL.len() - 1)];
                        self.weather.cancel_search();
                    }
                    Some(Subpage::TextRendering) => {
                        let mode = TextRendering::ALL[index.min(TextRendering::ALL.len() - 1)];
                        if mode != self.preferences.text_rendering {
                            self.preferences.text_rendering = mode;
                            self.notify(self.preferences.language.t("textRenderingRestart"));
                        }
                    }
                    Some(
                        Subpage::WeatherLocation
                        | Subpage::Greeting
                        | Subpage::Notes
                        | Subpage::Forecast
                        | Subpage::Clock
                        | Subpage::AppDrawer
                        | Subpage::Group(_)
                        | Subpage::Colour(_)
                        | Subpage::Weather
                        | Subpage::Shortcuts
                        | Subpage::Attributions
                        | Subpage::Nas(_)
                        | Subpage::Gallery,
                    ) => {
                        return vec![];
                    }
                    None => return vec![],
                }
                self.close_subpage();
                return vec![Effect::Save];
            }
            Target::MoveApp => {
                if let Some(Overlay::Options { id, .. }) = &self.overlay
                    && self.managing_apps()
                    && self.favorite_apps().iter().any(|app| &app.id == id)
                {
                    let id = id.clone();
                    self.open(0);
                    self.focus = Target::App(id.clone());
                    if let Some(index) = self.dock_apps().iter().position(|app| app.id == id) {
                        self.scroll_favorites(index as f32 * HOME_TILE_PITCH);
                    }
                    self.moving = Some(id);
                    self.notice = None;
                    self.pointer = false;
                    self.pressed = None;
                }
                return vec![];
            }
            Target::Option(index) => {
                if index == 2 {
                    if let Some(Overlay::Options { id, restore }) = &self.overlay
                        && crate::platform::can_uninstall(id)
                        && self.uninstalling.is_none()
                        && self.inventory.apps.iter().any(|app| &app.id == id)
                    {
                        self.overlay = Some(Overlay::Delete {
                            id: id.clone(),
                            restore: restore.clone(),
                        });
                        self.focus = Target::CancelDelete;
                        self.pointer = false;
                        self.pressed = None;
                        self.panel_started = None;
                    }
                    return vec![];
                }
                let Some(Overlay::Options { id, restore }) = self.overlay.take() else {
                    return vec![];
                };
                self.panel_started = None;
                let old_ids: Vec<_> = self.apps().iter().map(|a| a.id.clone()).collect();
                let old_index = old_ids.iter().position(|item| item == &id).unwrap_or(0);
                let mut favorites = self.preferences.favorites(&self.inventory.apps);
                let title = self
                    .inventory
                    .apps
                    .iter()
                    .find(|app| app.id == id)
                    .map_or(id.clone(), |app| app.title.clone());
                if index == 0 {
                    if favorites.contains(&id) {
                        favorites.retain(|item| item != &id);
                        self.notify(
                            self.preferences
                                .language
                                .format("favoriteRemoved", &[("app", &title)]),
                        );
                    } else {
                        favorites.push(id.clone());
                        self.notify(
                            self.preferences
                                .language
                                .format("favoriteAdded", &[("app", &title)]),
                        );
                    }
                    self.preferences.hidden.retain(|item| item != &id);
                    self.preferences.favorites = Some(favorites);
                } else if index == 1 {
                    if self.preferences.hidden.contains(&id) {
                        self.preferences.hidden.retain(|item| item != &id);
                        self.notify(
                            self.preferences
                                .language
                                .format("appRestored", &[("app", &title)]),
                        );
                    } else {
                        self.preferences.hidden.push(id.clone());
                        self.notify(
                            self.preferences
                                .language
                                .format("appHidden", &[("app", &title)]),
                        );
                    }
                }
                if self.filter == 5 && self.hidden_count() == 0 {
                    self.filter = 0;
                }
                self.focus = restore;
                self.pointer = false;
                if let Target::App(id) = &self.focus {
                    let apps = self.apps();
                    if !apps.iter().any(|app| &app.id == id) {
                        self.focus = apps
                            .get(old_index.min(apps.len().saturating_sub(1)))
                            .map(|app| Target::App(app.id.clone()))
                            .unwrap_or_else(|| self.first_content());
                    }
                }
                self.reconcile_focus();
                return if index < 2 {
                    vec![Effect::Save]
                } else {
                    vec![]
                };
            }
            Target::CancelDelete => return self.back(),
            Target::ConfirmDelete => {
                if matches!(self.overlay, Some(Overlay::ResetData)) {
                    self.overlay = None;
                    self.focus = Target::Setting(RESET_ROW);
                    return vec![Effect::DeleteAllData];
                }
                if let Some(Overlay::BackgroundDelete { id, .. }) = self.overlay.clone() {
                    if self.can_delete_background(&id) && self.deleting_wallpaper.is_none() {
                        if crate::wallpapers::valid_id(&id) {
                            self.deleting_wallpaper = Some(id.clone());
                            self.focus = Target::CancelDelete;
                            return vec![Effect::DeleteWallpaper(id)];
                        }
                        // Packaged assets remain intact; persist removal from the gallery.
                        self.finish_background_delete(&id);
                        return vec![Effect::Save];
                    }
                    return vec![];
                }
                if let Some(Overlay::Delete { id, .. }) = &self.overlay
                    && self.uninstalling.is_none()
                    && crate::platform::can_uninstall(id)
                    && self.inventory.apps.iter().any(|app| &app.id == id)
                {
                    self.uninstalling = Some(id.clone());
                    self.focus = Target::CancelDelete;
                    return vec![Effect::Uninstall(id.clone())];
                }
            }
            Target::Key(index) => match KEYS[index] {
                "Space" => self.text(" "),
                "Delete" => self.delete(),
                "Clear" => match self.keyboard_field {
                    TextField::Location => self.weather.edit(String::new()),
                    TextField::InputName => self.input_name.clear(),
                    TextField::GreetingName => self.input_name.clear(),
                    TextField::Apps => self.query.clear(),
                },
                "Done" => {
                    self.overlay = None;
                    self.panel_started = None;
                    self.focus = self.keyboard_return();
                    return self.commit_text_input();
                }
                key => self.text(key),
            },
            _ => {}
        }
        vec![]
    }

    pub fn back(&mut self) -> Vec<Effect> {
        self.pointer = false;
        self.dirty = true;
        if self.patch_notes.is_some() {
            return self.close_patch_notes();
        }
        if self.moving.take().is_some() {
            return vec![];
        }
        if let Some(overlay) = self.overlay.take() {
            self.panel_started = None;
            if matches!(overlay, Overlay::UpdateConfirmation { .. }) {
                self.focus = Target::InstallUpdate;
                self.pressed = None;
                self.reconcile_focus();
                return vec![];
            }
            if let Overlay::WidgetCatalog { restore, .. } = overlay {
                self.focus = restore;
                self.pressed = None;
                return vec![];
            }
            if let Overlay::WidgetOptions { cell } = overlay {
                self.focus = Target::WidgetCell(cell);
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::Inputs | Overlay::Settings) {
                self.focus = if matches!(overlay, Overlay::Inputs) {
                    Target::InputsMenu
                } else {
                    Target::SettingsMenu
                };
                self.pressed = None;
                return vec![];
            }
            if let Overlay::BackgroundDelete { id, restore } = overlay {
                self.overlay = Some(Overlay::BackgroundOptions { id, restore });
                self.focus = Target::DeleteBackground;
                self.pressed = None;
                return vec![];
            }
            if let Overlay::BackgroundOptions { id, .. } = overlay {
                self.focus = self.background_target(&id);
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::WallpaperUpload) {
                self.wallpaper_upload = None;
                self.focus = Target::UploadWallpaper;
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::TileEditor) {
                self.tile_editor = None;
                self.focus = Target::TileEditor;
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::PhoneLink) {
                self.focus = Target::Setting(PHONE_LINK_SHOW_ROW);
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::PhoneSetup) {
                self.phone_setup = None;
                self.focus = Target::Setting(PHONE_SETUP_ROW);
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::ResetData) {
                self.focus = Target::Setting(RESET_ROW);
                self.pressed = None;
                return vec![];
            }
            if let Overlay::Delete { id, restore } = overlay {
                self.overlay = Some(Overlay::Options { id, restore });
                self.focus = Target::Option(2);
                self.pressed = None;
                return vec![];
            }
            if matches!(overlay, Overlay::Recents { .. }) {
                self.recents.closing_focus = Some(self.focus.clone());
                self.recents.updated = Instant::now();
                self.pressed = None;
                if self.preferences.reduced_motion {
                    self.recents.visibility = 0.;
                    self.recents.closing_focus = None;
                }
            }
            if let Overlay::Options { restore, .. } | Overlay::Recents { restore } = overlay {
                self.focus = restore;
                self.recents.pending = None;
                self.reconcile_focus();
                return vec![];
            }
            self.focus = self.keyboard_return();
            return self.commit_text_input();
        }
        if self.page == Page::Settings && matches!(self.focus, Target::Sidebar(_)) {
            self.open(0);
            return vec![];
        }
        if self.page == Page::Settings && self.nas_up() {
            return vec![];
        }
        if self.page == Page::Settings && self.subpage.is_some() {
            self.close_subpage();
            return vec![];
        }
        if self.page == Page::Settings && !matches!(self.focus, Target::Nav(_)) {
            self.focus = Target::Sidebar(self.section);
            self.scroll = 0.;
            return vec![];
        }
        if self.page != Page::Home {
            self.open(0);
            self.focus = self.first_content();
        }
        vec![]
    }
}

/// Patch notes (assets/patch-notes.json) newer than `seen` up to `current`, newest first, in
/// `language` (English when it has none). An empty `seen` shows only the current version.
pub fn patch_notes_since(seen: &str, current: &str, language: &str) -> Vec<(String, Vec<String>)> {
    let parse = |version: &str| -> Vec<u32> {
        version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    let all: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../assets/patch-notes.json")).unwrap_or_default();
    let (seen_v, current_v) = (parse(seen), parse(current));
    all.iter()
        .filter_map(|entry| {
            let version = entry.get("version")?.as_str()?;
            let v = parse(version);
            let newer = if seen.is_empty() { v == current_v } else { v > seen_v };
            if !newer || v > current_v {
                return None;
            }
            let lines = entry
                .get(language)
                .or_else(|| entry.get("en"))?
                .as_array()?
                .iter()
                .filter_map(|line| line.as_str().map(str::to_owned))
                .collect::<Vec<_>>();
            (!lines.is_empty()).then(|| (version.to_owned(), lines))
        })
        .collect()
}
