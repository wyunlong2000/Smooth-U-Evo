//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which icons grow while the pointer is over the apps: only the one under it, or those near it too.
    MagnifyMode { Single, Nearby }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid, Liquid });
choice!(GlassResolution { Balanced, Original, Fast, Economy });
impl GlassResolution {
    pub fn divisor(self) -> u32 {
        match self {
            Self::Original => 3,
            Self::Balanced => 4,
            Self::Fast => 5,
            Self::Economy => 6,
        }
    }
}
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(DateStyle { Weekday, DayMonth, MonthDay, YearMonthDay });
choice!(Reach { Listed, Others });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    #[serde(rename = "desktop", alias = "show-desktop")]
    ShowDesktop,
    Charge,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::Charge,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub compact: Compact,
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub scroll: Scroll,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub date: DateStyle,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    pub glass_resolution: GlassResolution,
    /// 0 (nothing) – 0.95 (nearly solid).
    pub tint: f32,
    pub blur: f32,
    pub bend: f32,
    pub fringe: f32,
    pub flex: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub shadow: BarShadow,
    pub input_language: bool,
    /// Percentage of the row's unused space to put before each island.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub positions: BTreeMap<Island, u8>,
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    pub hide_delay_ms: u16,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// Fill the reserved band with one full-width dock; the islands keep only their outline.
    pub dock: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub magnify_mode: MagnifyMode,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    pub start_folders: Vec<Vec<String>>,
    pub collapsed: [bool; 3],
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub online_covers: bool,
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub calendar_titles: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub low_charge: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feel {
    pub step: f64,
    pub step_sideways: f64,
    pub friction: f64,
    pub boost: f64,
    pub soften_ms: f64,
    pub shift_sideways: bool,
    pub reverse: bool,
    pub reverse_sideways: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scroll {
    pub on: bool,
    pub reach: Reach,
    pub apps: Vec<String>,
    pub except: Vec<String>,
    pub boost_window_ms: f64,
    pub boost_curve: f64,
    pub max_speed: f64,
    pub stop_speed: f64,
    pub at_once: f64,
    pub feel: Feel,
    pub own: BTreeMap<String, Feel>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            date: DateStyle::Weekday,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Look {
    pub const THICKEST: f32 = 0.95;
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            glass_resolution: GlassResolution::default(),
            tint: 0.62,
            blur: 1.,
            bend: 1.,
            fringe: 1.,
            flex: 1.,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compact {
    pub inset: u8,
    pub enabled: bool,
    pub edge: Edge,
    pub position: u8,
    pub time: bool,
    pub date: bool,
    pub battery: bool,
    pub language: bool,
    pub status: bool,
}
impl Default for Compact {
    fn default() -> Self {
        Self { inset: 0, enabled: false, edge: Edge::Bottom, position: 100, time: true, date: true, battery: true, language: true, status: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarShadow {
    pub x: i16,
    pub y: i16,
    pub opacity: u8,
}
impl BarShadow {
    pub const RANGE: i16 = 24;
}
impl Default for BarShadow {
    fn default() -> Self {
        Self { x: 0, y: 6, opacity: 100 }
    }
}

impl Bar {
    pub fn position(&self, island: Island) -> u8 {
        if island == Island::ShowDesktop && self.positions.is_empty() && self.order.last() == Some(&island) {
            return 100;
        }
        self.positions.get(&island).copied().unwrap_or(50).min(100)
    }

    /// There is always room for the islands in order, even on a smaller screen.
    pub fn position_island(&mut self, island: Island, value: u8) {
        let Some(at) = self.order.iter().position(|i| *i == island) else { return };
        // Read automatic positions before inserting the first custom value.
        let mut positions = BTreeMap::new();
        for (n, &i) in self.order.iter().enumerate() {
            let old = self.position(i);
            let v = if n < at {
                old.min(value)
            } else if n > at {
                old.max(value)
            } else {
                value
            };
            positions.insert(i, v.min(100));
        }
        self.positions = positions;
    }

    fn repair_positions(&mut self) {
        if self.positions.is_empty() {
            return;
        }
        // On reorder, the new occupants inherit their slots' spacing.
        let mut v: Vec<_> = self.order.iter().map(|i| self.position(*i)).collect();
        v.sort_unstable();
        // An explicit 50% keeps the desktop button in the row. Dropping it
        // would restore automatic corner placement when every slot is at 50%.
        self.positions = self.order.iter().copied().zip(v).filter(|(i, x)| *x != 50 || *i == Island::ShowDesktop).collect();
    }
}

impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai, ShowDesktop],
            input_language: true,
            shadow: BarShadow::default(),
            positions: BTreeMap::new(),
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            hide_delay_ms: 400,
            reserve_space: true,
            dock: false,
            icon_size: 26.0,
            magnify: true,
            magnify_mode: MagnifyMode::Single,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            start_folders: vec![],
            collapsed: [false; 3],
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { online_covers: false, media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, calendar_titles: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { low_charge: false, do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Default for Feel {
    fn default() -> Self {
        Self { step: 1.25, step_sideways: 1.15, friction: 7.2, boost: 2.0, soften_ms: 20.0, shift_sideways: true, reverse: false, reverse_sideways: false }
    }
}
impl Default for Scroll {
    fn default() -> Self {
        Self {
            on: false,
            reach: Reach::Listed,
            apps: ["chrome.exe", "msedge.exe", "brave.exe", "firefox.exe"].map(String::from).to_vec(),
            except: vec![],
            boost_window_ms: 115.0,
            boost_curve: 1.6,
            max_speed: 4000.0,
            stop_speed: 23.0,
            at_once: 0.35,
            feel: Feel::default(),
            own: BTreeMap::new(),
        }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            compact: section(&t, "compact"),
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            scroll: section(&t, "scroll"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if self.general.language == "zh" {
            self.general.language = "zh-cn".into();
        }
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.repair_positions();
        self.scroll.repair();
        crate::knob::Knob::ALL.iter().for_each(|k| k.repair(&mut self.look));
        self.bar.hide_delay_ms = self.bar.hide_delay_ms.min(3000);
        let shadow = &mut self.bar.shadow;
        shadow.opacity = shadow.opacity.min(100);
        shadow.x = shadow.x.clamp(-BarShadow::RANGE, BarShadow::RANGE);
        shadow.y = shadow.y.clamp(-BarShadow::RANGE, BarShadow::RANGE);
        self.compact.position = self.compact.position.min(100);
        self.compact.inset = self.compact.inset.min(50);
        let pins = self.bar.start_pins.as_deref().unwrap_or_default();
        let mut assigned = std::collections::HashSet::new();
        self.bar.start_folders.retain_mut(|f| {
            f.retain(|id| pins.contains(id) && assigned.insert(id.clone()));
            f.len() >= 2
        });
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0., Look::THICKEST) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shadow_defaults_bounds_and_persistence() {
        assert_eq!(Config::parse("[bar]").bar.shadow, BarShadow::default());
        let cfg = Config::parse("[bar.shadow]\nx=-100\ny=99\nopacity=128");
        assert_eq!(cfg.bar.shadow, BarShadow { x: -24, y: 24, opacity: 100 });
        let custom = Config::parse("[bar.shadow]\nx=8\ny=-15\nopacity=0");
        assert_eq!(Config::parse(&toml::to_string_pretty(&custom).unwrap()).bar.shadow, BarShadow { x: 8, y: -15, opacity: 0 });
    }
    #[test]
    fn compact_and_start_preferences_roundtrip() {
        let mut cfg = Config::default();
        cfg.compact.enabled = true;
        cfg.compact.inset = 20;
        cfg.compact.position = 14;
        cfg.compact.time = false;
        cfg.bar.start_pins = Some(vec!["a".into(), "b".into(), "c".into()]);
        cfg.bar.start_folders = vec![vec!["a".into(), "b".into()]];
        cfg.bar.collapsed = [true, false, true];
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
        cfg.bar.start_pins.as_mut().unwrap().remove(0);
        cfg.repair();
        assert!(cfg.bar.start_folders.is_empty());
        assert_eq!(cfg.bar.start_pins.unwrap(), ["b", "c"]);
    }

    #[test]
    fn desktop_position_survives_save_and_reset() {
        use Island::ShowDesktop;
        let mut cfg = Config::default();
        assert_eq!(cfg.bar.position(ShowDesktop), 100);
        cfg.bar.position_island(Island::Status, 25);
        cfg.repair();
        assert_eq!(cfg.bar.position(ShowDesktop), 100);
        cfg.bar.positions.clear();
        for value in [75, 50, 49, 50, 100, 50] {
            cfg.bar.position_island(ShowDesktop, value);
            cfg.repair();
            cfg = Config::parse(&toml::to_string_pretty(&cfg).unwrap());
            assert_eq!(cfg.bar.position(ShowDesktop), value);
        }
        cfg.bar.positions.clear();
        assert_eq!(cfg.bar.position(ShowDesktop), 100);
        cfg.bar.order.rotate_right(1);
        assert_eq!(cfg.bar.position(ShowDesktop), 50);
    }

    #[test]
    fn position_roundtrip_and_reorder() {
        use Island::*;
        let mut c = Config::parse("[bar]\norder = ['status','pill','apps']");
        assert!(c.bar.input_language);
        c.bar.input_language = false;
        c.bar.position_island(Status, 0);
        c.bar.position_island(Apps, 100);
        c.repair();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.order.reverse();
        c.repair();
        assert_eq!([Apps, Pill, Status].map(|i| c.bar.position(i)), [0, 50, 100]);
        c.bar.position_island(Apps, 77);
        assert_eq!([Apps, Pill, Status].map(|i| c.bar.position(i)), [77, 77, 100]);
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn magnify_grows_only_the_pointed_icon_by_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = true");
        assert_eq!(c.bar.magnify_mode, MagnifyMode::Single);
        c.bar.magnify_mode = MagnifyMode::Nearby;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.magnify);
        assert_eq!(saved.bar.magnify_mode, MagnifyMode::Nearby);
        assert_eq!(Config::parse("[bar]\nmagnify_mode = \"single\"").bar.magnify_mode, MagnifyMode::Single);
    }

    #[test]
    fn dock_is_off_by_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\ndock = true");
        assert!(c.bar.dock);
        assert!(!Config::default().bar.dock);
        c.bar.dock = false;
        assert!(!Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.dock);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.general.language = "zh-cn".into();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(c.bar.order.contains(&Island::ShowDesktop));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn old_smooth_u_settings_survive_upgrade() {
        let cfg = Config::parse(
            r#"
            [general]
            language = "zh"
            [bar]
            order = ["desktop", "pill", "apps", "status", "show-desktop"]
            input_language = false
        "#,
        );
        assert_eq!(cfg.general.language, "zh-cn");
        assert_eq!(cfg.bar.order[0], Island::ShowDesktop);
        assert_eq!(cfg.bar.order.iter().filter(|&&i| i == Island::ShowDesktop).count(), 1);
        assert!(!cfg.bar.input_language);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
