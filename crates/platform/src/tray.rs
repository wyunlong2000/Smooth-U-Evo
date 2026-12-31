//! Notification-area icons. Programs send them to whatever window is called `Shell_TrayWnd`;
//! this one stands in front of Explorer's, keeps a copy, and passes every message on.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id, text};
use crate::Post;
use smooth_core::store;
use smooth_core::tray_recovery::{app_pin_matches, guid_value, pin_guid, Put, Recovery, Registration, SavedIcon, SavedImage, Snapshot, State as RegistrationState};
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub hwnd: isize,
    pub uid: u32,
    guid: u128,
    /// Window handles, list positions and tooltips can all change during a session.
    pub pin_key: String,
    pub tip: String,
    pub image: Option<std::sync::Arc<Pixels>>,
    pub hidden: bool,
    callback: u32,
    version: u32,
    /// The process whose window owns the icon, and the program's path in small letters when it can be told.
    pub pid: u32,
    pub exe: String,
    /// 原进程创建时间，用于防止进程号和窗口句柄复用。
    started: u64,
    /// 原托盘回调窗口的窗口类名。
    window_class: String,
    /// 是否由持久化快照恢复的代理图标。
    proxy: bool,
}

impl Icon {
    pub fn available(&self) -> bool {
        !self.hidden && !self.of_windows() && self.image.is_some()
    }

    /// Volume, network, battery and notifications, which Windows itself puts there.
    pub fn of_windows(&self) -> bool {
        (0x7820_AE73..=0x7820_AE76).contains(&(self.guid as u32))
    }

    fn matches(&self, guid: u128, hwnd: isize, uid: u32) -> bool {
        if guid != 0 {
            self.guid == guid
        } else {
            self.hwnd == hwnd && self.uid == uid
        }
    }

    /// 返回包含进程身份的图标标识，供定向重注册请求核对。
    fn registration(&self) -> Registration {
        Registration { window: self.hwnd, pid: self.pid, uid: Some(self.uid), guid: self.guid }
    }

    /// 从持久化快照建立代理图标。
    fn from_saved(saved: &SavedIcon) -> Self {
        Self {
            hwnd: saved.window,
            uid: saved.uid,
            guid: saved.guid(),
            pin_key: saved.pin_key.clone(),
            tip: saved.tip.clone(),
            image: Some(std::sync::Arc::new(Pixels { w: saved.image.width, h: saved.image.height, bgra: saved.image.bgra.clone() })),
            hidden: false,
            callback: saved.callback,
            version: saved.version,
            pid: saved.pid,
            exe: saved.exe.clone(),
            started: saved.started,
            window_class: saved.window_class.clone(),
            proxy: true,
        }
    }
}

fn pin_key(r: &Request, by_guid: bool) -> String {
    if by_guid {
        return format!("guid:{:032x}", r.guid);
    }
    let h = hwnd(r.hwnd);
    if let Some(path) = crate::util::process_path(crate::wins::pid(h)) {
        return format!("app:{}:{}", crate::util::file_stem(&path).to_lowercase(), r.uid);
    }
    // A higher-integrity process may not allow a query for its executable.
    let mut name = [0u16; 256];
    let len = unsafe { GetClassNameW(h, &mut name) };
    format!("class:{}:{}", String::from_utf16_lossy(&name[..len as usize]), r.uid)
}

/// The process behind the window that owns an icon, and its program's path in small letters.
fn owner(h: isize) -> (u32, String) {
    if h == 0 {
        return (0, String::new());
    }
    let pid = crate::wins::pid(hwnd(h));
    let exe = (pid != 0).then(|| crate::util::process_path(pid)).flatten().map(|p| p.to_lowercase()).unwrap_or_default();
    (pid, exe)
}

/// 读取窗口类名，无法获取时返回空字符串。
fn window_class(h: isize) -> String {
    if h == 0 {
        return String::new();
    }
    let mut name = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd(h), &mut name) };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&name[..len as usize])
    }
}

/// 判断原窗口、进程、启动时间和窗口类是否仍然匹配。
fn owner_window_alive(window: isize, pid: u32, started: u64, class: &str, exe: &str) -> bool {
    if window == 0 || pid == 0 || started == 0 || class.is_empty() || !unsafe { IsWindow(Some(hwnd(window))).as_bool() } {
        return false;
    }
    let current = window_pid(window);
    current == pid
        && crate::util::process_started(current) == Some(started)
        && window_class(window) == class
        && (exe.is_empty() || crate::util::process_path(current).is_some_and(|path| path.to_lowercase() == exe))
}

/// 判断保存记录的原窗口和原进程仍然存在且身份一致。
fn saved_owner_alive(saved: &SavedIcon) -> bool {
    owner_window_alive(saved.window, saved.pid, saved.started, &saved.window_class, &saved.exe)
}

/// 判断代理图标的原窗口、进程、启动时间和窗口类是否仍然匹配。
fn proxy_owner_alive(icon: &Icon) -> bool {
    owner_window_alive(icon.hwnd, icon.pid, icon.started, &icon.window_class, &icon.exe)
}

/// 判断托盘图标对应的窗口是否仍然有效；代理图标还需核验完整进程身份。
fn icon_alive(icon: &Icon) -> bool {
    let exists = icon.hwnd != 0 && unsafe { IsWindow(Some(hwnd(icon.hwnd))).as_bool() };
    exists && (!icon.proxy || proxy_owner_alive(icon))
}

/// 托盘图标快照文件路径。
fn snapshot_path() -> PathBuf {
    crate::util::data_dir().join("tray-icons.json")
}

/// 读取并校验上次运行保存的托盘图标快照。
fn load_snapshot() -> Snapshot {
    let mut snapshot: Snapshot = store::load(&snapshot_path());
    snapshot.normalize();
    snapshot
}

/// 将当前可见的第三方图标转换为可持久化记录，并限制图像尺寸。
fn saved_from_icon(icon: &Icon) -> Option<SavedIcon> {
    if !icon.available() || icon.of_windows() || icon.hwnd == 0 || icon.pid == 0 || icon.pid == std::process::id() || icon.started == 0 || icon.window_class.is_empty() {
        return None;
    }
    let pixels = icon.image.as_ref()?.capped(32);
    Some(SavedIcon {
        pin_key: icon.pin_key.clone(),
        window: icon.hwnd,
        uid: icon.uid,
        guid_lo: icon.guid as u64,
        guid_hi: (icon.guid >> 64) as u64,
        callback: icon.callback,
        version: icon.version,
        tip: icon.tip.clone(),
        pid: icon.pid,
        started: icon.started,
        exe: icon.exe.clone(),
        window_class: icon.window_class.clone(),
        image: SavedImage { width: pixels.w, height: pixels.h, bgra: pixels.bgra },
    })
}

/// Windows 通知区域设置中保存的历史图标记录。
struct HistoryIcon {
    guid: Option<u128>,
    uid: Option<u32>,
    stem: String,
    exe: String,
    tip: String,
    image: Vec<u8>,
}

/// 读取 Windows 保存的托盘图标历史记录，供固定图标缺少快照时兜底恢复。
fn history_icons() -> Vec<HistoryIcon> {
    const ROOT: &str = r"Control Panel\NotifyIconSettings";
    let mut out = vec![];
    for key in crate::util::reg_keys(HKEY_CURRENT_USER, ROOT) {
        let path = format!(r"{ROOT}\{key}");
        let Some(exe) = crate::util::reg_text(HKEY_CURRENT_USER, &path, "ExecutablePath") else { continue };
        let Some(image) = crate::util::reg_bytes(HKEY_CURRENT_USER, &path, "IconSnapshot") else { continue };
        if exe.trim().is_empty() || image.is_empty() {
            continue;
        }
        let guid = crate::util::reg_text(HKEY_CURRENT_USER, &path, "IconGuid").and_then(|text| guid_value(&text));
        let uid = crate::util::reg_u32(HKEY_CURRENT_USER, &path, "UID");
        let tip = crate::util::reg_text(HKEY_CURRENT_USER, &path, "InitialTooltip").unwrap_or_default();
        let stem = crate::util::file_stem(&exe).to_lowercase();
        out.push(HistoryIcon { guid, uid, stem, exe, tip, image });
    }
    out
}

/// 查找注册表路径对应的运行中程序，优先选择拥有主窗口的进程。
fn matching_process(registry_exe: &str) -> Option<(u32, String)> {
    let want = registry_exe.trim().to_lowercase();
    let suffix = want.find('}').map(|at| want[at + 1..].to_string()).filter(|tail| tail.contains('\\'));
    let mut fallback = None;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let pid = entry.th32ProcessID;
            if pid != 0 && pid != std::process::id() {
                if let Some(path) = crate::util::process_path(pid) {
                    let lower = path.to_lowercase();
                    let hit = match &suffix {
                        Some(tail) => lower.ends_with(tail),
                        None => lower == want,
                    };
                    if hit {
                        if main_window(pid).is_some() {
                            let _ = CloseHandle(snapshot);
                            return Some((pid, lower));
                        }
                        if fallback.is_none() {
                            fallback = Some((pid, lower));
                        }
                    }
                }
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    fallback
}

/// 找到指定进程最适合作为代理入口的主窗口。
fn main_window(pid: u32) -> Option<(isize, String, String)> {
    struct Best {
        hwnd: isize,
        class: String,
        title: String,
        score: i64,
    }

    /// 枚举顶层窗口并按可见性、标题和面积评分。
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        let (want, best) = unsafe { &mut *(l.0 as *mut (u32, Option<Best>)) };
        let window = id(h);
        if window_pid(window) != *want {
            return true.into();
        }
        let ex = WINDOW_EX_STYLE(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32);
        if ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) {
            return true.into();
        }
        if !ex.contains(WS_EX_APPWINDOW) && unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid()) {
            return true.into();
        }
        let mut rect = RECT::default();
        let _ = unsafe { GetWindowRect(h, &mut rect) };
        let area = (rect.right - rect.left).max(0) as i64 * (rect.bottom - rect.top).max(0) as i64;
        let title = crate::wins::title(window);
        let visible = unsafe { IsWindowVisible(h).as_bool() };
        let score = if visible { 2_000_000_000 } else { 0 } + if title.is_empty() { 0 } else { 1_000_000_000 } + area.clamp(0, 999_999_999);
        if best.as_ref().is_none_or(|current| score > current.score) {
            *best = Some(Best { hwnd: window, class: window_class(window), title, score });
        }
        true.into()
    }

    let mut state = (pid, None::<Best>);
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&mut state as *mut _ as isize)) };
    state.1.map(|best| (best.hwnd, best.class, best.title))
}

/// 用 Windows 历史记录建立可点击恢复的固定图标代理。
fn history_icon(pin: &str, icons: &[HistoryIcon], live: Option<&Icon>) -> Option<Icon> {
    let want_guid = pin_guid(pin);
    for item in icons {
        if !history_matches(pin, item) {
            continue;
        }
        let usable_live = live.filter(|icon| icon.callback != 0 && owner_window_alive(icon.hwnd, icon.pid, icon.started, &icon.window_class, &icon.exe));
        if let Some(live) = usable_live {
            let pixels = match live.image.as_ref().filter(|image| image.has_visible_pixels()).cloned() {
                Some(pixels) => pixels,
                None => {
                    let Ok(decoded) = image::decode(&item.image, 32) else { continue };
                    if !decoded.has_visible_pixels() {
                        continue;
                    }
                    std::sync::Arc::new(decoded)
                }
            };
            let tip = if !live.tip.trim().is_empty() {
                live.tip.trim().to_string()
            } else if !item.tip.trim().is_empty() {
                item.tip.trim().to_string()
            } else {
                let title = crate::wins::title(live.hwnd);
                if title.trim().is_empty() {
                    crate::wins::describe(&live.exe)
                } else {
                    title.trim().to_string()
                }
            };
            return Some(Icon {
                hwnd: live.hwnd,
                uid: live.uid,
                guid: live.guid,
                pin_key: live.pin_key.clone(),
                tip,
                image: Some(pixels),
                hidden: false,
                callback: live.callback,
                version: live.version,
                pid: live.pid,
                exe: live.exe.clone(),
                started: live.started,
                window_class: live.window_class.clone(),
                proxy: true,
            });
        }
        let Some((pid, exe)) = matching_process(&item.exe) else { continue };
        let Some(started) = crate::util::process_started(pid) else { continue };
        let Some((hwnd, class, title)) = main_window(pid) else { continue };
        let Ok(pixels) = image::decode(&item.image, 32) else { continue };
        if !pixels.has_visible_pixels() {
            continue;
        }
        let tip = if !item.tip.trim().is_empty() {
            item.tip.trim().to_string()
        } else if !title.trim().is_empty() {
            title.trim().to_string()
        } else {
            crate::wins::describe(&exe)
        };
        return Some(Icon {
            hwnd,
            uid: item.uid.unwrap_or(0),
            guid: want_guid.unwrap_or(0),
            pin_key: pin.to_string(),
            tip,
            image: Some(std::sync::Arc::new(pixels)),
            hidden: false,
            callback: 0,
            version: 0,
            pid,
            exe,
            started,
            window_class: class,
            proxy: true,
        });
    }
    None
}

/// 判断 Windows 历史图标记录是否对应指定固定标识。
fn history_matches(pin: &str, item: &HistoryIcon) -> bool {
    match pin_guid(pin) {
        Some(guid) => item.guid == Some(guid),
        None => item.uid.is_some_and(|uid| app_pin_matches(pin, &item.stem, uid)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Icons(Vec<Icon>),
    /// An old-style balloon: icon owner, title, text.
    Balloon {
        hwnd: isize,
        title: String,
        body: String,
    },
}

/// One request to add, change or remove an icon, as it travels between processes.
#[derive(Debug, PartialEq)]
struct Request {
    what: u32,
    hwnd: isize,
    uid: u32,
    flags: u32,
    callback: u32,
    hicon: isize,
    tip: String,
    state: u32,
    mask: u32,
    info: String,
    version: u32,
    title: String,
    guid: u128,
}
fn parse(b: &[u8]) -> Option<Request> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let s = |at: usize, n: usize| b.get(at..at + n * 2).map(|x| text(&x.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())).unwrap_or_default();
    if u(0)? != 0x3475_3423 {
        return None;
    }
    const N: usize = 8;
    Some(Request {
        what: u(4)?,
        // Handles travel as 32 bits and are sign-extended.
        hwnd: u(N + 4)? as i32 as isize,
        uid: u(N + 8)?,
        flags: u(N + 12)?,
        callback: u(N + 16)?,
        hicon: u(N + 20)? as i32 as isize,
        tip: s(N + 24, 128),
        state: u(N + 280).unwrap_or(0),
        mask: u(N + 284).unwrap_or(0),
        info: s(N + 288, 256),
        version: u(N + 800).unwrap_or(0),
        title: s(N + 804, 64),
        guid: b.get(N + 936..N + 952).map_or(0, |x| u128::from_le_bytes(x.try_into().unwrap())),
    })
}

/// The icon clicked last and its place on screen.
struct Clicked {
    hwnd: isize,
    uid: u32,
    guid: u128,
    place: RECT,
}
static CLICKED: Mutex<Option<Clicked>> = Mutex::new(None);

/// A program asks where its icon is (`Shell_NotifyIconGetRect`), often to put a menu there. It asks
/// twice, for the corner and for the size. Explorer would name a place on its hidden taskbar.
/// Only the icon clicked last is known. Questions about others still go to Explorer.
fn whereabouts(b: &[u8], clicked: &Clicked) -> Option<isize> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if u(0)? != 0x3475_3423 {
        return None;
    }
    let guid = u128::from_le_bytes(b.get(24..40)?.try_into().unwrap());
    let same = if guid != 0 { guid == clicked.guid } else { (u(16)? as i32 as isize, u(20)?) == (clicked.hwnd, clicked.uid) };
    let (x, y) = match u(4)? {
        1 => (clicked.place.left, clicked.place.top),
        2 => (clicked.place.right - clicked.place.left, clicked.place.bottom - clicked.place.top),
        _ => return None,
    };
    same.then_some(((y as i16 as i32) << 16 | x as u16 as i32) as isize)
}

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SETVERSION: u32 = 4;

/// Apply a request. Returns whether the list changed, or `None` if there was no such icon.
fn apply(list: &mut Vec<Icon>, r: &Request, image: impl Fn(isize) -> Option<Pixels>, removed: impl FnOnce(Icon)) -> Option<bool> {
    let by_guid = r.flags & NIF_GUID.0 != 0 && r.guid != 0;
    let guid = if by_guid { r.guid } else { 0 };
    let at = list.iter().position(|i| i.matches(guid, r.hwnd, r.uid));
    match r.what {
        DELETE => at.map(|i| {
            removed(list.remove(i));
            true
        }),
        SETVERSION => at.map(|i| {
            list[i].version = r.version;
            list[i].proxy = false;
            false
        }),
        ADD | MODIFY => {
            if r.what == MODIFY && at.is_none() {
                return None;
            }
            let i = at.unwrap_or_else(|| {
                list.push(Icon { hwnd: r.hwnd, uid: r.uid, guid, pin_key: pin_key(r, by_guid), ..Default::default() });
                list.len() - 1
            });
            let before = list[i].clone();
            let o = &mut list[i];
            // A program that names its icon by GUID may leave its window out of later requests.
            // Keep the one we know, or the icon is taken for dead and removed.
            if r.hwnd != 0 {
                let moved = o.hwnd != r.hwnd;
                let (pid, exe) = owner(r.hwnd);
                if pid != 0 && (moved || o.pid != pid || o.pid == 0) {
                    (o.pid, o.exe) = (pid, exe);
                    o.started = crate::util::process_started(pid).unwrap_or(0);
                    o.window_class = window_class(r.hwnd);
                } else if pid != 0 && (o.started == 0 || o.window_class.is_empty()) {
                    o.started = crate::util::process_started(pid).unwrap_or(0);
                    o.window_class = window_class(r.hwnd);
                } else if moved {
                    (o.pid, o.exe, o.started, o.window_class) = (0, String::new(), 0, String::new());
                }
                (o.hwnd, o.uid) = (r.hwnd, r.uid);
            }
            o.proxy = false;
            if r.flags & NIF_MESSAGE.0 != 0 {
                o.callback = r.callback;
            }
            if r.flags & NIF_TIP.0 != 0 {
                o.tip = r.tip.clone();
            }
            if r.flags & NIF_ICON.0 != 0 {
                if let Some(p) = image(r.hicon) {
                    if o.image.as_deref() != Some(&p) {
                        o.image = Some(p.into());
                    }
                }
            }
            if r.flags & NIF_STATE.0 != 0 && r.mask & NIS_HIDDEN.0 != 0 {
                o.hidden = r.state & NIS_HIDDEN.0 != 0;
            }
            Some(before != list[i] || at.is_none())
        }
        _ => Some(false),
    }
}

/// On TaskbarCreated some programs (e.g. Proton VPN) delete their icon before adding it
/// again. The delete can come to us and the add go to Explorer's new window.
#[derive(Default)]
struct Restart {
    bar: isize,
    wait: u8,
    removed: Vec<Removed>,
}
struct Removed {
    guid: u128,
    hwnd: isize,
    uid: u32,
    pid: u32,
}
impl Restart {
    fn remember(&mut self, i: &Icon, owner: impl Fn(isize) -> u32) {
        // A delete can precede the first tick of a restart. Ignore ordinary deletes
        // while the taskbar from the last tick is still alive.
        if !i.available() || (self.wait == 0 && owner(self.bar) != 0) {
            return;
        }
        let pid = owner(i.hwnd);
        if pid != 0 && pid != std::process::id() {
            self.removed.push(Removed { guid: i.guid, hwnd: i.hwnd, uid: i.uid, pid });
        }
    }

    /// Once the new taskbar has settled, ask only owners whose icons never came back.
    fn tick(&mut self, bar: isize, in_front: bool, icons: &[Icon], pid: impl Fn(isize) -> u32) -> Vec<isize> {
        if bar != self.bar {
            self.bar = bar;
            self.wait = 2;
            return vec![];
        }
        if self.wait == 0 {
            self.removed.clear();
            return vec![];
        }
        self.wait -= 1;
        if self.wait > 0 {
            return vec![];
        }
        let mut ask = vec![];
        for r in self.removed.drain(..) {
            if bar == 0 || !in_front || icons.iter().any(|i| i.matches(r.guid, r.hwnd, r.uid)) {
                continue;
            }
            if !ask.contains(&r.hwnd) && pid(r.hwnd) == r.pid {
                ask.push(r.hwnd);
            }
        }
        ask
    }
}

struct Host {
    icons: Vec<Icon>,
    post: Post<Event>,
    restart: Restart,
    recovery: Recovery,
    snapshot: Snapshot,
    pins: Vec<String>,
    restore_wait: u8,
    snapshot_dirty: bool,
    snapshot_immediate: bool,
    snapshot_saved: Instant,
}

impl Host {
    /// 标记快照需要写入磁盘，并区分需要尽快保存的身份变化。
    fn mark_snapshot(&mut self, put: Put) {
        match put {
            Put::Unchanged => {}
            Put::Deferred => self.snapshot_dirty = true,
            Put::Immediate => {
                self.snapshot_dirty = true;
                self.snapshot_immediate = true;
            }
        }
    }

    /// 从快照中移除不再需要恢复的图标。
    fn remove_snapshot(&mut self, pin_key: &str) {
        if self.snapshot.remove(pin_key) {
            self.snapshot_dirty = true;
            self.snapshot_immediate = true;
        }
    }

    /// 判断该图标是否已有可见的代理副本。
    fn has_visible_proxy(&self, pin_key: &str) -> bool {
        self.icons.iter().any(|icon| icon.proxy && icon.available() && icon.pin_key == pin_key)
    }

    /// 将仍在运行的第三方托盘图标同步到持久化快照。
    fn remember_snapshot(&mut self, icon: &Icon) {
        if !icon.available() || icon.of_windows() || icon.pid == std::process::id() {
            if !self.has_visible_proxy(&icon.pin_key) {
                self.remove_snapshot(&icon.pin_key);
            }
            return;
        }
        let Some(saved) = saved_from_icon(icon) else {
            if !self.has_visible_proxy(&icon.pin_key) {
                self.remove_snapshot(&icon.pin_key);
            }
            return;
        };
        let put = self.snapshot.put(saved);
        self.mark_snapshot(put);
    }

    /// 按需写入快照；图像变化延迟合并，结构变化和退出时立即落盘。
    fn flush_snapshot(&mut self, force: bool) {
        if !self.snapshot_dirty || (!force && !self.snapshot_immediate && self.snapshot_saved.elapsed() < std::time::Duration::from_secs(30)) {
            return;
        }
        if store::save(&snapshot_path(), &self.snapshot).is_ok() {
            self.snapshot_dirty = false;
            self.snapshot_immediate = false;
            self.snapshot_saved = Instant::now();
        }
    }

    /// 启动等待结束后，只为身份仍匹配且尚未重新注册的图标建立代理。
    fn restore_saved(&mut self, alive: impl Fn(&SavedIcon) -> bool) -> bool {
        let saved = self.snapshot.icons.clone();
        let mut changed = false;
        for icon in saved {
            if self.icons.iter().any(|live| live.available() && live.pin_key == icon.pin_key) {
                continue;
            }
            if alive(&icon) {
                self.icons.push(Icon::from_saved(&icon));
                changed = true;
            } else {
                self.remove_snapshot(&icon.pin_key);
            }
        }
        changed
    }

    /// 判断固定栏里是否仍有未出现的图标需要从历史记录补齐。
    fn needs_history(&self) -> bool {
        self.pins.iter().any(|pin| !self.icons.iter().any(|icon| icon.available() && icon.pin_key == *pin))
    }

    /// 从 Windows 通知区域历史记录恢复仍缺少注册的固定图标。
    fn restore_history(&mut self, history: &[HistoryIcon]) -> bool {
        let pins = self.pins.clone();
        let mut changed = false;
        for pin in pins {
            if self.icons.iter().any(|icon| icon.available() && icon.pin_key == pin) {
                continue;
            }
            let live = self.icons.iter().find(|icon| icon.pin_key == pin && !icon.available()).cloned();
            let Some(icon) = history_icon(&pin, history, live.as_ref()) else { continue };
            self.icons.push(icon.clone());
            self.remember_snapshot(&icon);
            changed = true;
        }
        changed
    }

    /// 应用原有图标协议，缺少首次注册时安排有限补发；不把不完整更新当作新图标。
    fn apply(&mut self, r: &Request, image: impl Fn(isize) -> Option<Pixels>, pid: impl Fn(isize) -> u32) -> Option<bool> {
        let guid = if r.flags & NIF_GUID.0 != 0 { r.guid } else { 0 };
        let target = self.icons.iter().position(|i| i.matches(guid, r.hwnd, r.uid));
        let removed = (r.what == DELETE).then(|| target.map(|i| self.icons[i].registration())).flatten();
        let removed_key = (r.what == DELETE).then(|| target.map(|i| self.icons[i].pin_key.clone()).or_else(|| (r.hwnd != 0 || guid != 0).then(|| pin_key(r, guid != 0)))).flatten();
        let result = apply(&mut self.icons, r, image, |i| self.restart.remember(&i, &pid));
        if r.what == DELETE {
            self.recovery.forget(removed.unwrap_or_else(|| Registration { window: r.hwnd, pid: pid(r.hwnd), uid: Some(r.uid), guid }));
            if let Some(key) = removed_key {
                if !self.has_visible_proxy(&key) {
                    self.remove_snapshot(&key);
                }
            }
        } else if let Some(at) = self.icons.iter().position(|i| i.matches(guid, r.hwnd, r.uid)) {
            let icon = self.icons[at].clone();
            if icon.image.is_some() {
                self.recovery.forget(icon.registration());
            }
            let mut changed = result;
            if icon.available() && !icon.proxy {
                let before = self.icons.len();
                self.icons.retain(|i| !(i.proxy && i.pin_key == icon.pin_key));
                if self.icons.len() != before {
                    changed = Some(true);
                }
            }
            if result.is_some() {
                self.remember_snapshot(&icon);
            }
            return changed;
        } else if result.is_none() && matches!(r.what, MODIFY | SETVERSION) {
            let process = pid(r.hwnd);
            if process != std::process::id() {
                self.recovery.missing(Registration { window: r.hwnd, pid: process, uid: Some(r.uid), guid });
            }
        }
        result
    }

    /// 仅为仍属于原进程且尚未恢复的图标生成异步通知，宿主关闭后取消。
    fn recover(&mut self, in_front: bool, pid: impl Fn(isize) -> u32) -> Vec<Registration> {
        let icons = &self.icons;
        self.recovery.tick(in_front, |r| {
            if pid(r.window) != r.pid {
                RegistrationState::Gone
            } else if icons.iter().any(|i| i.image.is_some() && r.matches(i.registration())) {
                RegistrationState::Present
            } else {
                RegistrationState::Missing
            }
        })
    }
}

/// 启动时枚举现存 Electron 托盘宿主，为广播未能恢复的图标安排定向补发。
fn recover_existing_hosts(recovery: &mut Recovery) {
    /// 只记录托盘宿主，不向普通应用窗口发送重建通知。
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        let mut class = [0u16; 64];
        let len = unsafe { GetClassNameW(h, &mut class) };
        if "Electron_NotifyIconHostWindow".encode_utf16().eq(class[..len.max(0) as usize].iter().copied()) {
            let pid = window_pid(id(h));
            if pid != std::process::id() {
                unsafe { &mut *(l.0 as *mut Recovery) }.missing(Registration { window: id(h), pid, uid: None, guid: 0 });
            }
        }
        true.into()
    }
    let _ = unsafe { EnumWindows(Some(add), LPARAM(recovery as *mut _ as isize)) };
}

thread_local!(static HOST: RefCell<Option<Host>> = const { RefCell::new(None) });
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn explorer() -> Option<HWND> {
    crate::taskbar::explorer_bars().into_iter().next()
}
/// Explorer sends this to whichever window is called `Shell_TrayWnd` while it starts its taskbar.
/// Forwarded with `SendMessage`, Explorer runs the startup inside our synchronous send and
/// aborts; posted, Explorer handles it in its own loop, as it expects.
const START_TASKBAR: u32 = 0x574;
fn forward(m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(h) = explorer() else { return LRESULT(0) };
    if m == START_TASKBAR {
        let _ = unsafe { PostMessageW(Some(h), m, w, l) };
        return LRESULT(0);
    }
    let mut out = 0usize;
    unsafe {
        SendMessageTimeoutW(h, m, w, l, SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out));
    }
    LRESULT(out as isize)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarDataV2 {
    size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rect: RECT,
    param: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsg {
    data: AppBarDataV2,
    message: u32,
    _pad0: u32,
    shared: i64,
    source_pid: u32,
    _pad1: u32,
}

type FarProc = unsafe extern "system" fn() -> isize;
type ShAllocSharedFn = unsafe extern "system" fn(*const c_void, u32, u32) -> *mut c_void;
type ShLockSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> *mut c_void;
type ShUnlockSharedFn = unsafe extern "system" fn(*mut c_void) -> BOOL;
type ShFreeSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> BOOL;

struct ShShared {
    alloc: ShAllocSharedFn,
    lock: ShLockSharedFn,
    unlock: ShUnlockSharedFn,
    free: ShFreeSharedFn,
}

fn sh_shared() -> Option<&'static ShShared> {
    static API: OnceLock<Option<ShShared>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("shlwapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let alloc = std::mem::transmute::<FarProc, ShAllocSharedFn>(GetProcAddress(m, s!("SHAllocShared"))?);
        let lock = std::mem::transmute::<FarProc, ShLockSharedFn>(GetProcAddress(m, s!("SHLockShared"))?);
        let unlock = std::mem::transmute::<FarProc, ShUnlockSharedFn>(GetProcAddress(m, s!("SHUnlockShared"))?);
        let free = std::mem::transmute::<FarProc, ShFreeSharedFn>(GetProcAddress(m, s!("SHFreeShared"))?);
        Some(ShShared { alloc, lock, unlock, free })
    })
    .as_ref()
}

fn appbar_needs_remarshal(cb_data: u32, msg: &AppBarMsg) -> bool {
    cb_data as usize == size_of::<AppBarMsg>() && msg.data.size as usize == size_of::<AppBarDataV2>() && msg.shared != 0 && msg.source_pid != 0
}

/// `SHAppBarMessage` allocates its shared `APPBARDATA` block for whichever process owns the
/// topmost `Shell_TrayWnd` (us). Re-allocate it for Explorer's process before forwarding so
/// in-process, elevated, and third-party AppBar calls (`ABM_QUERYPOS`, `ABM_SETPOS`, etc.) all
/// succeed and receive Explorer's updated rectangle back.
unsafe fn forward_appbar(w: WPARAM, c: &COPYDATASTRUCT) -> LRESULT {
    let raw = || forward(WM_COPYDATA, w, LPARAM(c as *const _ as isize));
    if c.lpData.is_null() || c.cbData as usize != size_of::<AppBarMsg>() {
        return raw();
    }
    let mut msg = unsafe { std::ptr::read_unaligned(c.lpData as *const AppBarMsg) };
    if !appbar_needs_remarshal(c.cbData, &msg) {
        return raw();
    }
    let (Some(eh), Some(sh)) = (explorer(), sh_shared()) else {
        return raw();
    };
    let mut explorer_pid = 0u32;
    unsafe { GetWindowThreadProcessId(eh, Some(&mut explorer_pid)) };
    if explorer_pid == 0 {
        return raw();
    }
    let old = unsafe { (sh.lock)(msg.shared as *mut c_void, msg.source_pid) };
    if old.is_null() {
        return raw();
    }
    let new_h = unsafe { (sh.alloc)(old, size_of::<AppBarDataV2>() as u32, explorer_pid) };
    if new_h.is_null() {
        unsafe {
            let _ = (sh.unlock)(old);
        }
        return raw();
    }
    msg.shared = new_h as isize as i64;
    msg.source_pid = explorer_pid;
    let fwd = COPYDATASTRUCT { dwData: c.dwData, cbData: size_of::<AppBarMsg>() as u32, lpData: &mut msg as *mut _ as *mut c_void };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(eh, WM_COPYDATA, w, LPARAM(&fwd as *const _ as isize), SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out)) };
    if sent.0 != 0 {
        let back = unsafe { (sh.lock)(new_h, explorer_pid) };
        if !back.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(back as *const u8, old as *mut u8, size_of::<AppBarDataV2>());
                let _ = (sh.unlock)(back);
            }
        }
    }
    unsafe {
        let _ = (sh.free)(new_h, explorer_pid);
        let _ = (sh.unlock)(old);
    }
    LRESULT(out as isize)
}

/// Programs look on the first taskbar for the window that keeps the list of tasks. Without it `ITaskbarList` refuses to
/// work at all, which some programs do not survive. Explorer still has one, and a new one whenever it starts again.
unsafe fn lend_tasks(h: HWND) -> isize {
    const NAME: PCWSTR = w!("TaskbandHWND");
    unsafe {
        let bar = explorer();
        let real = bar.map(|e| GetPropW(e, NAME)).unwrap_or_default();
        if real != GetPropW(h, NAME) {
            let _ = if real.is_invalid() { RemovePropW(h, NAME).map(|_| ()) } else { SetPropW(h, NAME, Some(real)) };
        }
        bar.map_or(0, id)
    }
}

const RAISE: usize = 1;

/// 转发托盘协议，并在现有定时事件中异步补齐接管期间丢失的注册。
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 3 && !c.lpData.is_null() {
                    let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    if let Some(at) = CLICKED.lock().unwrap().as_ref().and_then(|i| whereabouts(bytes, i)) {
                        return LRESULT(at);
                    }
                }
                let through = if c.dwData == 0 { forward_appbar(w, c) } else { forward(m, w, l) };
                if c.dwData != 1 || c.lpData.is_null() {
                    return through;
                }
                let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                let Some(r) = parse(bytes) else { return through };
                let mut ok = through;
                let mut events = vec![];
                HOST.with_borrow_mut(|host| {
                    let Some(host) = host else { return };
                    if let Some(changed) = host.apply(&r, |i| image::from_hicon(HICON(i as _)), window_pid) {
                        ok = LRESULT(1);
                        if changed {
                            events.push((host.post.clone(), Event::Icons(host.icons.clone())));
                        }
                    }
                    if r.what <= MODIFY && r.flags & NIF_INFO.0 != 0 && !r.info.is_empty() {
                        events.push((host.post.clone(), Event::Balloon { hwnd: r.hwnd, title: r.title.clone(), body: r.info.clone() }));
                    }
                });
                for (p, e) in events {
                    p(e);
                }
                ok
            }
            WM_TIMER => {
                let bar = lend_tasks(h);
                // Explorer raises its own window now and then; whoever is in front gets the icons.
                let mut first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                if first.is_some_and(|f| f != h) {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                }
                let in_front = first == Some(h);
                let mut ask = vec![];
                let mut recover = vec![];
                let dead = HOST.with_borrow_mut(|host| {
                    let host = host.as_mut()?;
                    let before = host.icons.len();
                    let removed: Vec<Icon> = host.icons.iter().filter(|i| !icon_alive(i)).cloned().collect();
                    let mut changed = !removed.is_empty();
                    if changed {
                        host.icons.retain(icon_alive);
                        for icon in removed {
                            host.remove_snapshot(&icon.pin_key);
                        }
                    }
                    if in_front && host.restore_wait > 0 {
                        host.restore_wait -= 1;
                        if host.restore_wait == 0 {
                            if host.restore_saved(saved_owner_alive) {
                                changed = true;
                            }
                            if host.needs_history() {
                                let history = history_icons();
                                if host.restore_history(&history) {
                                    changed = true;
                                }
                            }
                        }
                    }
                    ask = host.restart.tick(bar, in_front, &host.icons, window_pid);
                    recover = host.recover(in_front, window_pid);
                    host.flush_snapshot(false);
                    (changed || host.icons.len() != before).then(|| (host.post.clone(), host.icons.clone()))
                });
                if let Some((p, i)) = dead {
                    p(Event::Icons(i));
                }
                for r in recover {
                    if window_pid(r.window) == r.pid && !ask.contains(&r.window) {
                        ask.push(r.window);
                    }
                }
                for owner in ask {
                    let _ = PostMessageW(Some(hwnd(owner)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                HOST.with_borrow_mut(|host| {
                    if let Some(host) = host {
                        host.flush_snapshot(true);
                    }
                });
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = RemovePropW(h, w!("TaskbandHWND"));
                PostQuitMessage(0);
                LRESULT(0)
            }
            // Everything else that programs ask of the taskbar goes to the real one.
            _ if m >= WM_USER => forward(m, w, l),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// 接管托盘并请求应用重注册，对现存 Electron 托盘宿主安排有限次数的定向恢复。
pub fn start(post: Post<Event>, pins: Vec<String>) {
    if WINDOW.load(Relaxed) != 0 {
        return;
    }
    crate::util::thread("tray", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&wc);
        let snapshot = load_snapshot();
        HOST.set(Some(Host {
            icons: vec![],
            post,
            restart: Restart::default(),
            recovery: Recovery::default(),
            snapshot,
            pins,
            restore_wait: 1,
            snapshot_dirty: false,
            snapshot_immediate: false,
            snapshot_saved: Instant::now(),
        }));
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        // Programs look for the notification area inside.
        let _ = CreateWindowExW(Default::default(), w!("Static"), None, WS_CHILD, 0, 0, 0, 0, Some(h), None, Some(hi.into()), None);
        // Programs running as administrator are allowed to talk to us, and so are the ones below.
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        let bar = lend_tasks(h);
        HOST.with_borrow_mut(|host| {
            if let Some(host) = host {
                host.restart.bar = bar;
                recover_existing_hosts(&mut host.recovery);
            }
        });
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        WINDOW.store(id(h), Relaxed);
        SetTimer(Some(h), RAISE, 2000, None);
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        WINDOW.store(0, Relaxed);
        let _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(hi.into()));
    });
}
pub fn stop() {
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        for _ in 0..100 {
            if WINDOW.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    Left,
    /// The second click; the first was already sent.
    Double,
    Right,
    Middle,
}

mod popup;

/// 显示并激活没有原托盘回调时对应的程序主窗口。
fn show_owner(icon: &Icon) {
    unsafe {
        let w = hwnd(icon.hwnd);
        if !IsWindowVisible(w).as_bool() {
            let _ = ShowWindow(w, SW_RESTORE);
        }
        crate::wins::activate(icon.hwnd);
    }
}

/// Tell the icon's owner it was clicked at a point on screen. `place`: where the icon itself is.
pub fn click(i: &Icon, c: Click, x: i32, y: i32, place: RECT) {
    unsafe {
        if i.hwnd == 0 || !IsWindow(Some(hwnd(i.hwnd))).as_bool() || (i.proxy && !proxy_owner_alive(i)) {
            return;
        }
        if i.pid != 0 && window_pid(i.hwnd) != i.pid {
            return;
        }
        if i.callback == 0 {
            if i.proxy && matches!(c, Click::Left | Click::Double) {
                show_owner(i);
            }
            return;
        }
        *CLICKED.lock().unwrap() = Some(Clicked { hwnd: i.hwnd, uid: i.uid, guid: i.guid, place });
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd(i.hwnd), Some(&mut pid));
        if c == Click::Right && pid != 0 {
            popup::watch(pid, x, y);
        }
        let _ = AllowSetForegroundWindow(pid);
        let modern = i.version >= 4;
        let send = |msg: u32| {
            let (w, l) = if modern { (((y as u16 as usize) << 16) | x as u16 as usize, ((i.uid << 16) | msg) as isize) } else { (i.uid as usize, msg as isize) };
            let _ = SendNotifyMessageW(hwnd(i.hwnd), i.callback, WPARAM(w), LPARAM(l));
        };
        send(WM_MOUSEMOVE);
        match c {
            Click::Left => {
                send(WM_LBUTTONDOWN);
                send(WM_LBUTTONUP);
                if i.version >= 3 {
                    send(NIN_SELECT);
                }
            }
            Click::Double => {
                send(WM_LBUTTONDBLCLK);
                send(WM_LBUTTONUP);
            }
            Click::Right => {
                send(WM_RBUTTONDOWN);
                send(WM_RBUTTONUP);
                if i.version >= 3 {
                    send(WM_CONTEXTMENU);
                }
            }
            Click::Middle => {
                send(WM_MBUTTONDOWN);
                send(WM_MBUTTONUP);
            }
        }
    }
}
fn window_pid(w: isize) -> u32 {
    crate::wins::pid(hwnd(w))
}
pub fn owner_pid(i: &Icon) -> u32 {
    window_pid(i.hwnd)
}
pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 创建不向外部应用发送事件的托盘宿主，用于验证注册恢复。
    fn recovery_host() -> Host {
        Host {
            icons: vec![],
            post: std::sync::Arc::new(|_| {}),
            restart: Restart::default(),
            recovery: Recovery::default(),
            snapshot: Snapshot::default(),
            pins: vec![],
            restore_wait: 1,
            snapshot_dirty: false,
            snapshot_immediate: false,
            snapshot_saved: Instant::now(),
        }
    }

    /// 创建用于测试快照恢复的图标记录。
    fn saved_icon(key: &str, window: isize, uid: u32, started: u64) -> SavedIcon {
        SavedIcon {
            pin_key: key.into(),
            window,
            uid,
            guid_lo: 0,
            guid_hi: 0,
            callback: 1234,
            version: 4,
            tip: "企业微信".into(),
            pid: 7,
            started,
            exe: r"d:\apps\wxwork.exe".into(),
            window_class: "WeWorkNewTipsWindow".into(),
            image: SavedImage { width: 1, height: 1, bgra: vec![0, 0, 255, 255] },
        }
    }

    fn wire(what: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x3475_3423);
        put(4, what);
        put(8 + 4, 0xFFFF_FF00);
        put(8 + 8, uid);
        put(8 + 12, flags);
        put(8 + 16, 1234);
        for (i, u) in tip.encode_utf16().enumerate() {
            b[8 + 24 + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }
    #[test]
    fn life_of_an_icon() {
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop);
        assert_eq!(go(&mut l, wire(MODIFY, 7, 5, "x")), None, "changing an unknown icon fails");
        assert_eq!(go(&mut l, wire(ADD, 7, 5, "Zażółć")), Some(true));
        assert_eq!((l[0].tip.as_str(), l[0].hwnd, l[0].callback), ("Zażółć", -256, 1234));
        assert_eq!(go(&mut l, wire(MODIFY, 7, 4, "Zażółć")), Some(false), "same tip, nothing to redraw");
        assert_eq!(go(&mut l, wire(DELETE, 7, 0, "")), Some(true));
        assert!(l.is_empty());
    }

    /// 验证首次注册丢失时先请求补发，随后保留真实注册的回调、版本和图像。
    #[test]
    fn missing_registration_recovers_without_inventing_a_callback() {
        let mut host = recovery_host();
        let request = parse(&wire(MODIFY, 3, NIF_TIP.0, "QQ")).unwrap();
        assert_eq!(host.apply(&request, |_| None, |_| 7), None);
        assert!(host.icons.is_empty());
        assert_eq!(host.recover(true, |_| 7), [Registration { window: -256, pid: 7, uid: Some(3), guid: 0 }]);
        host.icons.push(Icon { hwnd: -256, pid: 7, uid: 3, callback: 1234, version: 4, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() });
        assert_eq!(host.apply(&request, |_| None, |_| 7), Some(true));
        assert_eq!((host.icons[0].callback, host.icons[0].version, host.icons[0].tip.as_str()), (1234, 4, "QQ"));
        assert!(host.recover(true, |_| panic!("已恢复的图标不应继续查询窗口")).is_empty());
    }

    /// 验证主动删除会取消补发，进程身份变化后不会误通知复用的窗口。
    #[test]
    fn deleted_and_reused_owners_are_not_recovered() {
        let mut host = recovery_host();
        let request = parse(&wire(MODIFY, 3, NIF_TIP.0, "QQ")).unwrap();
        host.apply(&request, |_| None, |_| 7);
        let delete = parse(&wire(DELETE, 3, 0, "")).unwrap();
        assert_eq!(host.apply(&delete, |_| None, |_| 7), None);
        assert!(host.recover(true, |_| panic!("主动删除后不应恢复图标")).is_empty());
        host.apply(&request, |_| None, |_| 7);
        assert!(host.recover(true, |_| 8).is_empty());
    }

    /// 验证按 GUID 删除且省略窗口句柄时，仍能取消原宿主的恢复请求。
    #[test]
    fn deleting_by_guid_cancels_the_original_owner() {
        let mut host = recovery_host();
        let icon = Icon { hwnd: 42, pid: 7, uid: 3, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        host.recovery.missing(icon.registration());
        host.icons.push(icon);
        let mut request = parse(&wire(DELETE, 0, NIF_GUID.0, "")).unwrap();
        request.hwnd = 0;
        request.guid = 123;
        assert_eq!(host.apply(&request, |_| None, |h| if h == 42 { 7 } else { 0 }), Some(true));
        assert!(host.icons.is_empty());
        assert!(host.recover(true, |_| panic!("按 GUID 删除后不应恢复图标")).is_empty());
    }

    /// 验证同一宿主的其他图标不能掩盖当前图标丢失，版本请求也会触发恢复。
    #[test]
    fn another_icon_does_not_hide_a_missing_registration() {
        let mut host = recovery_host();
        host.icons.push(Icon { hwnd: -256, pid: 7, uid: 9, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() });
        let request = parse(&wire(SETVERSION, 3, 0, "")).unwrap();
        assert_eq!(host.apply(&request, |_| None, |_| 7), None);
        assert_eq!(host.recover(true, |_| 7), [Registration { window: -256, pid: 7, uid: Some(3), guid: 0 }]);
    }

    /// 验证启动后只为身份仍有效的缺失图标建立代理，并丢弃已失效记录。
    #[test]
    fn snapshot_restores_only_still_valid_owners_as_proxies() {
        let mut host = recovery_host();
        host.snapshot.icons = vec![saved_icon("app:wxwork:1", -256, 1, 100), saved_icon("app:dead:2", -512, 2, 100)];
        assert!(host.restore_saved(|saved| saved.pin_key == "app:wxwork:1"));
        assert_eq!(host.icons.len(), 1);
        assert!(host.icons[0].proxy && host.icons[0].available());
        assert_eq!((host.icons[0].pin_key.as_str(), host.icons[0].callback, host.icons[0].version), ("app:wxwork:1", 1234, 4));
        assert_eq!(host.snapshot.icons.len(), 1);
        assert!(host.snapshot_dirty && host.snapshot_immediate);
    }

    /// 验证已有同标识实时图标时不会再叠加代理图标。
    #[test]
    fn live_registration_suppresses_a_matching_snapshot() {
        let mut host = recovery_host();
        host.snapshot.icons = vec![saved_icon("app:chat:1", -256, 1, 100)];
        host.icons.push(Icon {
            hwnd: -256,
            uid: 1,
            pin_key: "app:chat:1".into(),
            image: Some(Pixels { w: 1, h: 1, bgra: vec![0, 0, 255, 255] }.into()),
            pid: 7,
            started: 100,
            window_class: "TrayWindow".into(),
            ..Default::default()
        });
        assert!(!host.restore_saved(|_| panic!("已有实时图标时不应检查代理")));
        assert_eq!(host.icons.len(), 1);
    }

    /// 验证程序删除代理图标后，其快照也会被清理，避免下次误恢复。
    #[test]
    fn deleting_a_restored_icon_removes_its_snapshot() {
        let mut host = recovery_host();
        host.snapshot.icons = vec![saved_icon("app:wxwork:1", -256, 1, 100)];
        assert!(host.restore_saved(|_| true));
        let delete = parse(&wire(DELETE, 1, 0, "")).unwrap();
        assert_eq!(host.apply(&delete, |_| None, |_| 7), Some(true));
        assert!(host.icons.is_empty());
        assert!(host.snapshot.icons.is_empty());
    }

    /// 验证图标尚未恢复时收到删除请求，也会按标识清理对应快照。
    #[test]
    fn delete_before_restore_removes_the_matching_snapshot() {
        let mut host = recovery_host();
        host.snapshot.icons = vec![saved_icon("class::3", -256, 3, 100)];
        let delete = parse(&wire(DELETE, 3, 0, "")).unwrap();
        assert_eq!(host.apply(&delete, |_| None, |_| 7), None);
        assert!(host.snapshot.icons.is_empty());
    }

    /// 验证快照保留完整进程身份，并缩小过大的图标图像。
    #[test]
    fn snapshots_keep_owner_identity_and_limit_image_size() {
        let icon = Icon {
            hwnd: 123,
            uid: 4,
            pin_key: "app:wxwork:4".into(),
            tip: "企业微信".into(),
            image: Some(Pixels { w: 64, h: 32, bgra: vec![255; 64 * 32 * 4] }.into()),
            callback: 99,
            version: 4,
            pid: 7,
            exe: r"d:\wxwork.exe".into(),
            started: 55,
            window_class: "WeWorkNewTipsWindow".into(),
            ..Default::default()
        };
        let saved = saved_from_icon(&icon).unwrap();
        assert_eq!((saved.window, saved.uid, saved.pid, saved.started, saved.window_class.as_str()), (123, 4, 7, 55, "WeWorkNewTipsWindow"));
        assert_eq!((saved.image.width, saved.image.height), (32, 16));
        assert!(saved.image.visible());
    }

    /// 验证 Windows 历史图标记录可以匹配 GUID 固定项和应用图标固定项。
    #[test]
    fn registry_history_matches_guid_and_app_pins() {
        let guid_pin = smooth_core::tray_recovery::guid_pin_key("{9FC129FB-4B04-DDBE-1C44-160EE0ECBAAD}").unwrap();
        let history =
            HistoryIcon { guid: Some(0xADBAECE00E16441CDDBE4B049FC129FB), uid: None, stem: "wxwork".into(), exe: r"d:\software\wxwork\wxwork.exe".into(), tip: String::new(), image: vec![1] };
        assert!(history_matches(&guid_pin, &history));
        assert!(!history_matches("guid:00000000000000000000000000000000", &history));
        let app = HistoryIcon { guid: None, uid: Some(0), stem: "weixin".into(), ..history };
        assert!(history_matches("app:weixin:0", &app));
        assert!(!history_matches("app:weixin:1", &app));
    }

    /// 验证隐藏或缺少图像的实时图标不会挡住固定栏的可见代理恢复。
    #[test]
    fn hidden_live_icon_does_not_block_visible_proxy_restore() {
        let mut host = recovery_host();
        host.pins = vec!["app:wxwork:1".into()];
        host.snapshot.icons = vec![saved_icon("app:wxwork:1", -256, 1, 100)];
        let hidden = Icon {
            hwnd: -256,
            uid: 1,
            pin_key: "app:wxwork:1".into(),
            tip: "企业微信".into(),
            hidden: true,
            callback: 3026,
            pid: 7,
            exe: r"d:\apps\wxwork.exe".into(),
            started: 100,
            window_class: "WeWorkNewTipsWindow".into(),
            ..Default::default()
        };
        host.icons.push(hidden.clone());
        assert!(host.needs_history());
        assert!(host.restore_saved(|_| true));
        assert_eq!(host.icons.len(), 2);
        assert_eq!(host.icons.iter().filter(|icon| icon.available()).count(), 1);
        assert!(host.icons.iter().any(|icon| icon.proxy && icon.available() && icon.callback == 1234));

        host.remember_snapshot(&hidden);
        assert_eq!(host.snapshot.icons.len(), 1);
        let delete = parse(&wire(DELETE, 1, 0, "")).unwrap();
        assert_eq!(host.apply(&delete, |_| None, |_| 7), Some(true));
        assert_eq!(host.icons.len(), 1);
        assert!(host.icons[0].proxy && host.icons[0].available());
        assert_eq!(host.snapshot.icons.len(), 1);
    }
    /// As Proton VPN does it: the window comes with the icon and is left out afterwards.
    #[test]
    fn an_icon_named_by_guid_keeps_its_window() {
        let named = |what: u32, window: u32, state: u32| {
            let mut b = wire(what, 0, NIF_GUID.0 | NIF_STATE.0, "");
            let mut put = |at: usize, v: u32| b[8 + at..][..4].copy_from_slice(&v.to_le_bytes());
            put(4, window);
            put(280, state);
            put(284, NIS_HIDDEN.0);
            put(936, 0x5048_7227);
            b
        };
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop);
        assert_eq!(go(&mut l, named(ADD, 67296, NIS_HIDDEN.0)), Some(true));
        let key = l[0].pin_key.clone();
        assert_eq!(go(&mut l, named(MODIFY, 0, 0)), Some(true), "it comes out of hiding");
        assert_eq!((l.len(), l[0].hwnd, l[0].hidden), (1, 67296, false));
        go(&mut l, named(DELETE, 67296, 0));
        go(&mut l, named(ADD, 72951, 0));
        assert_eq!(l[0].pin_key, key);
    }
    #[test]
    fn ask_once_for_an_icon_that_went_to_explorer() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let owner = |h| if h == 42 { 7 } else { 0 };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        let mut list = vec![icon.clone()];
        let mut delete = parse(&wire(DELETE, 0, NIF_GUID.0, "")).unwrap();
        delete.hwnd = 0;
        delete.guid = 123;
        // The old bar is gone, but we haven't had a timer tick yet.
        assert_eq!(apply(&mut list, &delete, |_| None, |i| restart.remember(&i, owner)), Some(true));
        assert!(list.is_empty());
        assert_eq!(restart.removed.len(), 1);
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(11, false, &list, owner).is_empty());
        restart.remember(&Icon { guid: 456, ..icon }, owner);
        assert!(restart.tick(12, false, &list, owner).is_empty());
        assert!(restart.tick(12, true, &list, owner).is_empty());
        assert_eq!(restart.tick(12, true, &list, owner), [42], "one message even for two icons");
        assert!(restart.tick(12, true, &list, owner).is_empty());
    }
    #[test]
    fn skip_normal_deletes_returned_icons_and_reused_windows() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        restart.remember(&icon, |_| 7);
        assert!(restart.removed.is_empty(), "old taskbar still alive");
        let owner = |h| if h == 10 { 0 } else { 7 };
        restart.remember(&icon, owner);
        restart.remember(&Icon { hwnd: 43, guid: 0, ..icon.clone() }, owner);
        assert_eq!(restart.removed.len(), 2);
        let list = [Icon { hwnd: 44, ..icon }];
        for _ in 0..3 {
            assert!(restart.tick(11, true, &list, |h| if h == 43 { 8 } else { 7 }).is_empty());
        }
        assert!(restart.removed.is_empty());
    }
    #[test]
    fn a_program_learns_where_its_icon_was_clicked() {
        let ask = |what: u32, window: u32, uid: u32, guid: u128| {
            let mut b: Vec<u8> = [0x3475_3423, what, 40, 0, window, uid].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
            b.extend(guid.to_le_bytes());
            b
        };
        // On a screen to the left of the main one.
        let mut i = Clicked { hwnd: -256, uid: 7, guid: 0, place: RECT { left: -300, top: 1030, right: -268, bottom: 1062 } };
        let pair = |v: Option<isize>| v.map(|v| (v as i16, (v >> 16) as i16));
        assert_eq!(pair(whereabouts(&ask(1, 0xFFFF_FF00, 7, 0), &i)), Some((-300, 1030)));
        assert_eq!(pair(whereabouts(&ask(2, 0xFFFF_FF00, 7, 0), &i)), Some((32, 32)), "the size and not the other corner");
        assert_eq!(whereabouts(&ask(1, 0xFFFF_FF00, 8, 0), &i), None, "another icon");
        assert_eq!(whereabouts(&ask(1, 0, 0, 5), &i), None);
        i.guid = 5;
        assert_eq!(pair(whereabouts(&ask(1, 0, 0, 5), &i)), Some((-300, 1030)));
        assert_eq!(whereabouts(&ask(1, 0, 0, 5)[..30], &i), None);
        assert_eq!(whereabouts(&[], &i), None);
    }
    #[test]
    fn rubbish_is_refused() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[1; 40]), None);
        assert!(parse(&wire(ADD, 1, 0, "a")[..40]).is_some_and(|r| r.tip.is_empty()));
    }
    #[test]
    fn appbar_wire_layout_matches_windows() {
        assert_eq!(size_of::<AppBarDataV2>(), 40);
        assert_eq!(size_of::<AppBarMsg>(), 64);
        assert_eq!(std::mem::offset_of!(AppBarDataV2, rect), 16);
        assert_eq!(std::mem::offset_of!(AppBarMsg, message), 40);
        assert_eq!(std::mem::offset_of!(AppBarMsg, shared), 48);
        assert_eq!(std::mem::offset_of!(AppBarMsg, source_pid), 56);
        let mut msg =
            AppBarMsg { data: AppBarDataV2 { size: 40, hwnd: 1, callback: 0, edge: 3, rect: RECT::default(), param: 0 }, message: ABM_SETPOS, _pad0: 0, shared: 0x1234, source_pid: 42, _pad1: 0 };
        assert!(appbar_needs_remarshal(64, &msg));
        assert!(!appbar_needs_remarshal(32, &msg));
        msg.shared = 0;
        assert!(!appbar_needs_remarshal(64, &msg));
        msg.shared = 0x1234;
        msg.data.size = 48;
        assert!(!appbar_needs_remarshal(64, &msg));
    }
}
