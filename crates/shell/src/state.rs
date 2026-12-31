//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Clock,
    Compact,
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// Every icon in the background, floating above the tray island.
    Tray,
    /// Which of them stay on the bar, in the same floating panel.
    TrayPins,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    Folder(String),
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Keyboard,
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Scroll,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Bar, Page::Scroll, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Program,
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    HideDelay,
    ShadowX,
    ShadowY,
    ShadowOpacity,
    CompactInset,
    Compact,
    Position(Island, BTreeMap<Island, u8>),
    Volume,
    Brightness(isize),
    App(String),
    Tint,
    Knob(smooth_core::knob::Knob),
    Wheel(smooth_core::scroll::Dial),
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    Program(Option<String>),
    Fold(usize),
    Folder(String),
    Extract(String),
    Ungroup(String),
    ChooseKeyboard(os::language::Key),
    ToggleInputMode,
    SelectIsland(Island),
    MoveIsland(isize),
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    EmptyRecycleBin,
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(crate::install::Startup),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// 托盘图标提醒每次切换闪烁状态的间隔。
pub const TRAY_BLINK_STEP: Duration = Duration::from_millis(450);

/// Something new from a program that keeps a tray icon: who it is, and since when.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayAlert {
    /// The process that told us, 0 when only the program is known.
    pub pid: u32,
    /// The program's path in small letters, empty when it could not be told.
    pub exe: String,
    /// When the latest news came.
    pub since: Instant,
}
impl TrayAlert {
    /// Does this alert speak for a program with that process or path?
    fn is(&self, pid: u32, exe: &str) -> bool {
        let exe = exe.trim();
        same_program(&self.exe, exe) || (self.pid != 0 && self.pid == pid && (self.exe.is_empty() || exe.is_empty()))
    }
    /// Does this alert speak for that tray icon?
    fn matches(&self, i: &os::tray::Icon) -> bool {
        same_program(&self.exe, &i.exe) || (self.pid != 0 && i.pid != 0 && self.pid == i.pid && (self.exe.is_empty() || i.exe.is_empty()))
    }
    /// 判断图标在当前时刻是否处于亮状态。
    pub fn lit(&self, now: Instant) -> bool {
        let age = now.saturating_duration_since(self.since);
        (age.as_millis() / TRAY_BLINK_STEP.as_millis()).is_multiple_of(2)
    }
}

/// Whether two paths name the same program: the same file, or the same name in different places.
pub(crate) fn same_program(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_lowercase(), b.trim().to_lowercase());
    !a.is_empty() && !b.is_empty() && (a == b || a.rsplit(['\\', '/']).next() == b.rsplit(['\\', '/']).next())
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub folder: Option<String>,
    pub pin_drag: Option<crate::pins::Drag>,
    pub input: os::language::Status,
    pub preview: crate::arrange::Preview,
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    pub other: Option<Palette>,
    pub charges: Vec<smooth_core::charge::Charge>,
    pub program: Option<String>,
    pub wheel_taken: bool,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,
    /// Tray icons of programs that have something new for the user.
    pub tray_alerts: Vec<TrayAlert>,
    /// 托盘图标最近一张可见图像，按图标标识缓存。
    pub tray_pictures: HashMap<String, Rc<Bitmap>>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: crate::install::Startup,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            folder: None,
            pin_drag: None,
            input: Default::default(),
            preview: Default::default(),
            other: None,
            charges: vec![],
            program: None,
            wheel_taken: false,
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            tray_alerts: vec![],
            tray_pictures: HashMap::new(),
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: crate::install::Startup::Off,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn solid(&self) -> bool {
        use smooth_core::config::Glass;
        self.cfg.look.glass == Glass::Solid
    }
    /// A disabled or unsupported host brush still allows a blurred wallpaper.
    pub fn needs_wall(&self, host_blur: bool) -> bool {
        use smooth_core::config::Glass;
        match self.cfg.look.glass {
            Glass::Wallpaper | Glass::Liquid => true,
            Glass::Live => !self.look.transparency || !host_blur,
            Glass::Solid => false,
        }
    }
    pub fn date(&self, day: Date, style: smooth_core::config::DateStyle) -> String {
        use smooth_core::config::DateStyle;
        match style {
            DateStyle::Weekday => smooth_core::i18n::short_date(day),
            DateStyle::DayMonth => day.day_first(),
            DateStyle::MonthDay => day.month_first(),
            DateStyle::YearMonthDay => day.year_first(),
        }
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// The program a notification comes from, as a path in small letters where it can be told.
    pub fn note_exe(&self, n: &os::notify::Note) -> String {
        let id = self.sender(n);
        if let Some(a) = self.app(&id) {
            if !a.target.is_empty() {
                return a.target.to_lowercase();
            }
        }
        let raw = n.aumid.trim().to_lowercase();
        if raw.ends_with(".exe") || raw.contains('\\') {
            raw
        } else {
            String::new()
        }
    }
    /// The alert on a tray icon at that place in the list, if its program has something new.
    pub fn tray_alert(&self, i: usize) -> Option<&TrayAlert> {
        let icon = self.tray.get(i)?;
        self.tray_alerts.iter().find(|a| a.matches(icon))
    }
    /// 缓存托盘图标的最近一张可见图像；空白动画帧不会覆盖已有图像。
    pub fn remember_tray_picture(&mut self, icon: &os::tray::Icon, image: &Rc<Bitmap>) {
        if icon.image.as_ref().is_some_and(|p| p.has_visible_pixels()) {
            self.tray_pictures.insert(icon.pin_key.clone(), image.clone());
        }
    }
    /// 返回托盘图标在提醒期间应显示的缓存图像。
    pub fn alert_tray_image(&self, i: usize) -> Option<Rc<Bitmap>> {
        let icon = self.tray.get(i)?;
        self.tray_alert(i)?;
        self.tray_pictures.get(&icon.pin_key).cloned()
    }
    /// Mark the tray icons of a program as having something new. True if there was one to mark.
    pub fn alert_tray(&mut self, pid: u32, exe: &str, now: Instant) -> bool {
        let exe = exe.trim().to_lowercase();
        if (pid == 0 && exe.is_empty()) || !self.tray.iter().any(|i| (pid != 0 && i.pid == pid) || same_program(&exe, &i.exe)) {
            return false;
        }
        if let Some(a) = self.tray_alerts.iter_mut().find(|a| a.is(pid, &exe)) {
            a.since = now;
            return true;
        }
        self.tray_alerts.push(TrayAlert { pid, exe, since: now });
        true
    }
    /// Forget the marks of a program. True if any went.
    pub fn quiet_tray(&mut self, pid: u32, exe: &str) -> bool {
        let before = self.tray_alerts.len();
        let exe = exe.trim().to_lowercase();
        self.tray_alerts.retain(|a| !a.is(pid, &exe));
        self.tray_alerts.len() != before
    }
    /// 返回托盘图标下一次切换闪烁状态需要等待的时间；`all_tray` 为真时包含全部托盘图标。
    pub fn tray_alerts_next(&self, now: Instant, all_tray: bool) -> Option<Duration> {
        let step = TRAY_BLINK_STEP.as_millis() as u64;
        self.tray_alerts
            .iter()
            .filter(|a| self.tray.iter().any(|i| i.available() && a.matches(i) && (all_tray || self.cfg.bar.tray_pins.contains(&i.pin_key))))
            .map(|a| {
                let age = now.saturating_duration_since(a.since);
                let left = step - age.as_millis() as u64 % step;
                Duration::from_millis(left.max(1))
            })
            .min()
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_falls_back_per_screen_without_disabling_hover() {
        use smooth_core::config::Glass;
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: false, transparency: false, animations: false, h24: true, language: "en", accent: None });
        st.cfg.look.glass = Glass::Live;
        assert!(!st.solid() && st.needs_wall(true) && st.cfg.bar.magnify);
        st.look.transparency = true;
        assert!(!st.needs_wall(true) && st.needs_wall(false));
        for mode in [Glass::Wallpaper, Glass::Liquid] {
            st.cfg.look.glass = mode;
            assert!(!st.solid() && st.needs_wall(true));
        }
        st.cfg.look.glass = Glass::Solid;
        assert!(st.solid() && !st.needs_wall(false));
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
    fn tray_state() -> State {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let icon = |pid: u32, exe: &str| -> os::tray::Icon {
            let mut i = os::tray::Icon::default();
            i.pid = pid;
            i.exe = exe.into();
            i.pin_key = format!("app:{exe}:1");
            i.image = Some(Pixels { w: 1, h: 1, bgra: vec![0, 0, 255, 255] }.into());
            i
        };
        st.tray = vec![icon(10, r"c:\apps\chat.exe"), icon(20, r"c:\apps\mail.exe")];
        st
    }
    #[test]
    fn a_tray_icon_tells_when_its_program_has_something_new() {
        let mut st = tray_state();
        let t0 = Instant::now();
        assert!(!st.alert_tray(30, r"c:\apps\other.exe", t0), "no icon of that program");
        assert!(!st.alert_tray(0, "", t0));
        assert!(st.alert_tray(10, r"c:\apps\chat.exe", t0));
        assert!(st.tray_alert(0).is_some() && st.tray_alert(1).is_none());
        // The same program is found by its path, or by its name in another place.
        assert!(st.alert_tray(0, r"d:\somewhere\Chat.exe", t0 + Duration::from_millis(500)));
        assert!(st.tray_alert(0).is_some() && st.tray_alert(1).is_none());
        assert_eq!(st.tray_alerts.len(), 1);
        assert!(st.alert_tray(0, r"c:\apps\mail.exe", t0));
        assert!(st.tray_alert(1).is_some());
        // The user has seen it: the mark goes, by process or by program.
        assert!(st.quiet_tray(10, ""));
        assert!(st.tray_alert(0).is_none() && st.tray_alert(1).is_some());
        assert!(st.quiet_tray(0, r"c:\apps\mail.exe"));
        assert!(st.tray_alert(1).is_none());
        assert!(!st.quiet_tray(20, r"c:\apps\mail.exe"));
    }
    #[test]
    fn a_tray_alert_blinks_until_the_program_is_seen() {
        let mut st = tray_state();
        let t0 = Instant::now();
        assert!(st.alert_tray(10, r"c:\apps\chat.exe", t0));
        let a = st.tray_alert(0).unwrap();
        assert!(a.lit(t0) && !a.lit(t0 + Duration::from_millis(450)) && a.lit(t0 + Duration::from_millis(900)));
        assert!(a.lit(t0 + Duration::from_millis(12_000)) && !a.lit(t0 + Duration::from_millis(12_450)));
        assert_eq!(st.tray_alerts_next(t0, false), None);
        assert_eq!(st.tray_alerts_next(t0, true), Some(Duration::from_millis(450)));
        st.cfg.bar.tray_pins.push(st.tray[0].pin_key.clone());
        assert_eq!(st.tray_alerts_next(t0, false), Some(Duration::from_millis(450)));
        assert_eq!(st.tray_alerts_next(t0 + Duration::from_millis(400), false), Some(Duration::from_millis(50)));
        let long = t0 + Duration::from_secs(31 * 60);
        let step = TRAY_BLINK_STEP.as_millis() as u64;
        let left = step - long.duration_since(t0).as_millis() as u64 % step;
        assert_eq!(st.tray_alerts_next(long, false), Some(Duration::from_millis(left)));
        assert!(st.tray_alert(0).is_some());
        // 打开同程序的另一个窗口进程时，固定图标也应停止闪烁。
        assert!(st.quiet_tray(99, r"d:\other\Chat.exe"));
        assert!(st.tray_alert(0).is_none());
        assert_eq!(st.tray_alerts_next(long, false), None);
        // 托盘图标不可见时不再安排闪烁刷新，避免空转。
        assert!(st.alert_tray(10, r"c:\apps\chat.exe", t0));
        st.tray[0].image = None;
        assert_eq!(st.tray_alerts_next(t0, true), None);
    }
    #[test]
    fn tray_alert_ignores_blank_icon_frames() {
        let mut st = tray_state();
        let mut icon = st.tray[0].clone();
        let key = icon.pin_key.clone();
        let shown = Rc::new(Bitmap::new(1, 1, vec![0, 0, 255, 255]));
        st.remember_tray_picture(&icon, &shown);
        icon.image = Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into());
        st.tray[0] = icon.clone();
        let blank = Rc::new(Bitmap::new(1, 1, vec![0; 4]));
        st.remember_tray_picture(&icon, &blank);
        assert!(Rc::ptr_eq(st.tray_pictures.get(&key).unwrap(), &shown));
        let t0 = Instant::now();
        assert!(st.alert_tray(10, r"c:\apps\chat.exe", t0));
        assert!(Rc::ptr_eq(&st.alert_tray_image(0).unwrap(), &shown));
        assert!(st.quiet_tray(10, ""));
        assert!(st.alert_tray_image(0).is_none());
        let next = Rc::new(Bitmap::new(1, 1, vec![0, 0, 0, 255]));
        icon.image = Some(Pixels { w: 1, h: 1, bgra: vec![0, 0, 0, 255] }.into());
        st.remember_tray_picture(&icon, &next);
        assert!(Rc::ptr_eq(st.tray_pictures.get(&key).unwrap(), &next));
    }
    #[test]
    fn notifications_lead_to_the_program_that_sends_them() {
        let mut st = tray_state();
        st.apps = vec![os::apps::App { id: "WeChat".into(), name: "WeChat".into(), target: r"C:\Program Files\Tencent\Weixin\Weixin.exe".into(), ..Default::default() }];
        let note = |aumid: &str| os::notify::Note { id: 1, app: String::new(), aumid: aumid.into(), title: String::new(), body: String::new(), at: 0, face: None, link: None };
        assert_eq!(st.note_exe(&note("WeChat")), r"c:\program files\tencent\weixin\weixin.exe");
        assert_eq!(st.note_exe(&note(r"C:\Apps\Foo.exe")), r"c:\apps\foo.exe");
        assert_eq!(st.note_exe(&note("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")), "");
        assert!(same_program(r"c:\apps\Chat.exe", r"C:\APPS\CHAT.EXE"));
        assert!(same_program(r"c:\apps\chat.exe", r"d:\other\chat.exe"));
        assert!(!same_program(r"c:\apps\chat.exe", r"c:\apps\mail.exe"));
        assert!(!same_program("", "") && !same_program("", r"c:\apps\chat.exe"));
    }
}
