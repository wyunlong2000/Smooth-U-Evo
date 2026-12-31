//! Windows input profiles. Only the worker talks to TSF and to the focused IME.
//! A layout (HKL) alone cannot distinguish two text services for one language.
use crate::{util, Post};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{Interface, GUID};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::UI::Input::{Ime::ImmGetDefaultIMEWnd, KeyboardAndMouse::*};
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub language: u16,
    layout: isize,
    service: GUID,
    profile: GUID,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keyboard {
    pub key: Key,
    pub label: String,
    pub badge: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub active: Keyboard,
    pub mode: Option<&'static str>,
    pub choices: Vec<Keyboard>,
}

pub enum Cmd {
    Watch(bool),
    Menu(Option<isize>),
    Choose(isize, Key),
    Toggle(isize),
}

pub enum Event {
    Changed(Status),
    Failed,
}

fn locale(language: u16, field: u32) -> String {
    let mut buf = [0; 128];
    unsafe { GetLocaleInfoW(language as _, field, Some(&mut buf)) };
    util::text(&buf)
}

/// 为简体中文输入法生成状态栏短标识，第三方输入法优先使用自身名称首字。
fn simplified_badge(description: &str) -> String {
    let lower = description.to_lowercase();
    let microsoft = description.contains("微软") || lower.contains("microsoft");
    if microsoft && (description.contains("拼音") || lower.contains("pinyin")) {
        return "拼".into();
    }
    if microsoft && (description.contains("五笔") || lower.contains("wubi")) {
        return "五".into();
    }
    description.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "简".into())
}

fn keyboard(key: Key, description: String) -> Keyboard {
    let id = key.language;
    let badge = match id {
        0x0804 | 0x1004 => simplified_badge(&description),
        0x0404 | 0x0c04 | 0x1404 => "繁".into(),
        0x0411 => "日".into(),
        0x0412 => "한".into(),
        0x0409 => "ENG".into(),
        _ => locale(id, LOCALE_SABBREVLANGNAME),
    };
    let mut label = locale(id, LOCALE_SLOCALIZEDDISPLAYNAME);
    if label.is_empty() {
        label = format!("{id:04X}");
    }
    if !description.is_empty() && description != label {
        label.push_str("  ·  ");
        label.push_str(&description);
    }
    Keyboard { key, label, badge }
}

fn layouts() -> Vec<isize> {
    unsafe {
        let mut v = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        if v.is_empty() {
            return vec![];
        }
        let n = GetKeyboardLayoutList(Some(&mut v));
        v.into_iter().take(n.max(0) as usize).map(|l| l.0 as isize).collect()
    }
}

fn plain(hkl: isize) -> Keyboard {
    let id = hkl as u16;
    let variant = (hkl as u32 >> 16) as u16;
    let klid = if variant == id {
        id as u32
    } else if variant >= 0xe000 {
        hkl as u32
    } else {
        variant as u32
    };
    let path = format!(r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts\{klid:08X}");
    let name = util::reg_text(HKEY_LOCAL_MACHINE, &path, "Layout Text").unwrap_or_else(|| format!("{:08X}", hkl as u32));
    keyboard(Key { language: id, layout: hkl, ..Default::default() }, name)
}

fn list(manager: Option<&ITfInputProcessorProfileMgr>) -> Vec<Keyboard> {
    let loaded = layouts();
    let mut out = vec![];
    if let Some(m) = manager {
        unsafe {
            let profiles = m.cast::<ITfInputProcessorProfiles>().ok();
            if let Ok(items) = m.EnumProfiles(0) {
                let mut batch = [TF_INPUTPROCESSORPROFILE::default(); 16];
                let mut n = 0;
                while items.Next(&mut batch, &mut n).is_ok() && n != 0 {
                    for p in &batch[..n as usize] {
                        if p.catid != GUID_TFCAT_TIP_KEYBOARD || p.dwFlags & (TF_IPP_FLAG_ENABLED | TF_IPP_FLAG_SUBSTITUTEDBYINPUTPROCESSOR) != TF_IPP_FLAG_ENABLED {
                            continue;
                        }
                        if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                            let name = profiles.as_ref().and_then(|s| s.GetLanguageProfileDescription(&p.clsid, p.langid, &p.guidProfile).ok()).map(|s| s.to_string()).unwrap_or_default();
                            let layout = loaded.iter().copied().find(|h| *h as u16 == p.langid).unwrap_or_default();
                            let key = Key { language: p.langid, layout, service: p.clsid, profile: p.guidProfile };
                            out.push(keyboard(key, name));
                        } else if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                            out.push(plain(p.hkl.0 as isize));
                        }
                    }
                }
            }
        }
    }
    for h in loaded {
        if !out.iter().any(|k| k.key.layout == h) {
            out.push(plain(h));
        }
    }
    out
}

fn selected(choices: &[Keyboard], layout: isize, profile: GUID) -> Option<&Keyboard> {
    let lang = layout as u16;
    choices
        .iter()
        .find(|k| k.key.language == lang && k.key.profile == profile && (profile != GUID::zeroed() || k.key.layout == layout))
        .or_else(|| choices.iter().find(|k| k.key.layout == layout))
        .or_else(|| choices.iter().find(|k| k.key.language == lang))
}

fn layout(h: HWND) -> isize {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(h, None)).0 as isize }
}

// WM_IME_CONTROL values from the IMM interface. Ask the focused control, not
// Smooth's own input context. Timeouts keep a busy program from blocking the bar.
const GET_CONVERSION: usize = 1;
const SET_CONVERSION: usize = 2;
const GET_OPEN: usize = 5;
const SET_OPEN: usize = 6;

fn control(ime: HWND, op: usize, value: usize) -> Option<usize> {
    if ime.is_invalid() {
        return None;
    }
    let mut result = 0;
    let ok = unsafe { SendMessageTimeoutW(ime, WM_IME_CONTROL, WPARAM(op), LPARAM(value as isize), SMTO_ABORTIFHUNG | SMTO_BLOCK, 45, Some(&mut result)) };
    (ok.0 != 0).then_some(result)
}

fn conversion(family: u16, flags: usize, native: bool) -> usize {
    // Microsoft Pinyin immediately goes back to Chinese if the Chinese
    // punctuation bit (IME_CMODE_SYMBOL) is left on in Latin mode.
    if !native {
        flags | 1
    } else if family == 4 {
        0
    } else {
        flags & !1
    }
}

/// What a keyboard says about its input mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The keyboard has this mode, or none to show.
    Known(Option<&'static str>),
    /// The program did not answer in time, or has no IME window to ask now.
    Unknown,
}

/// What the bar shows after a read. A short run of failed reads keeps the last
/// mode, so a busy program does not make it blink; a longer one clears it.
fn settled(last: Option<&'static str>, read: Mode, misses: &mut u32) -> Option<&'static str> {
    match read {
        Mode::Known(mode) => {
            *misses = 0;
            mode
        }
        Mode::Unknown => {
            *misses += 1;
            if *misses >= 4 {
                None
            } else {
                last
            }
        }
    }
}

fn ime_mode(h: HWND, lang: u16, toggle: bool) -> Mode {
    let family = lang & 0x3ff;
    if !matches!(family, 4 | 17 | 18) {
        return Mode::Known(None);
    }
    let ime = unsafe {
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let _ = GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut info);
        ImmGetDefaultIMEWnd(if info.hwndFocus.is_invalid() { h } else { info.hwndFocus })
    };
    if ime.is_invalid() {
        return Mode::Unknown;
    }
    let Some(open) = control(ime, GET_OPEN, 0) else { return Mode::Unknown };
    let open = open != 0;
    if family == 17 {
        if toggle && control(ime, SET_OPEN, (!open) as usize).is_none() {
            return Mode::Unknown;
        }
        return Mode::Known(Some(if open { "あ" } else { "A" }));
    }
    let Some(flags) = control(ime, GET_CONVERSION, 0) else { return Mode::Unknown };
    let native = open && flags & 1 != 0;
    if toggle {
        if !open && control(ime, SET_OPEN, 1).is_none() {
            return Mode::Unknown;
        }
        if control(ime, SET_CONVERSION, conversion(family, flags, native)).is_none() {
            return Mode::Unknown;
        }
    }
    Mode::Known(Some(match (family, native) {
        (4, true) => "中",
        (4, false) => "英",
        (_, true) => "가",
        (_, false) => "A",
    }))
}

/// 在新的单线程公寓中读取当前激活的 TSF 输入法配置。
///
/// TSF 的活动配置与线程绑定，长期运行的线程会保留启动时的旧配置；
/// 每次读取使用短生命周期线程，才能跟随前台窗口的输入法切换。
fn active_profile() -> GUID {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("input profile".into()).stack_size(512 * 1024).spawn(move || {
        let profile = unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let profile = {
                let manager = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).ok();
                let mut p = TF_INPUTPROCESSORPROFILE::default();
                if let Some(m) = manager.as_ref() {
                    let _ = m.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p);
                }
                p.guidProfile
            };
            if initialized {
                CoUninitialize();
            }
            profile
        };
        let _ = tx.send(profile);
    });
    if spawned.is_err() {
        return GUID::zeroed();
    }
    rx.recv_timeout(Duration::from_millis(500)).unwrap_or_else(|_| GUID::zeroed())
}

fn choose(m: Option<&ITfInputProcessorProfileMgr>, h: HWND, key: Key, choices: &[Keyboard]) -> bool {
    if !choices.iter().any(|k| k.key == key) {
        return false;
    }
    // A window can have its own layout. Let Windows handle the ordinary
    // per-window request before using TSF for services sharing the same HKL.
    if key.layout != 0 && layout(h) != key.layout {
        unsafe {
            let _ = SendMessageTimeoutW(h, WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(key.layout), SMTO_ABORTIFHUNG, 160, None);
        }
    }
    if key.service != GUID::zeroed() && unsafe { GetForegroundWindow() } == h && (layout(h) as u16 != key.language || active_profile() != key.profile) {
        if let Some(m) = m {
            let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
            let _ = unsafe { m.ActivateProfile(TF_PROFILETYPE_INPUTPROCESSOR, key.language, &key.service, &key.profile, HKL::default(), flags) };
        }
    }
    std::thread::sleep(Duration::from_millis(80));
    selected(choices, layout(h), active_profile()).is_some_and(|k| k.key == key)
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("input language", move || {
        let manager = unsafe { CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }.ok();
        let m = manager.as_ref();
        let mut watching = false;
        let mut target = None;
        let mut last = Status::default();
        let mut choices = vec![];
        let mut refresh = Instant::now();
        let mut misses = 0;
        loop {
            let cmd = if watching { rx.recv_timeout(Duration::from_millis(260)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match cmd {
                Err(RecvTimeoutError::Disconnected) => break,
                Ok(Cmd::Watch(on)) => {
                    watching = on;
                    refresh = Instant::now();
                }
                Ok(Cmd::Menu(window)) => {
                    target = window;
                    refresh = Instant::now();
                }
                Ok(Cmd::Choose(window, key)) => {
                    let h = util::hwnd(window);
                    if unsafe { GetForegroundWindow() } != h || !choose(m, h, key, &choices) {
                        post(Event::Failed);
                    }
                }
                Ok(Cmd::Toggle(window)) => {
                    let h = util::hwnd(window);
                    let lang = layout(h) as u16;
                    let before = if unsafe { GetForegroundWindow() } == h {
                        match ime_mode(h, lang, true) {
                            Mode::Known(mode) => mode,
                            Mode::Unknown => None,
                        }
                    } else {
                        None
                    };
                    let changed = before.is_some()
                        && (0..4).any(|_| {
                            std::thread::sleep(Duration::from_millis(45));
                            matches!(ime_mode(h, lang, false), Mode::Known(now) if now != before)
                        });
                    if !changed {
                        post(Event::Failed);
                    }
                }
                _ => {}
            }
            if !watching {
                continue;
            }
            let h = target.filter(|w| crate::wins::exists(*w)).map_or_else(|| unsafe { GetForegroundWindow() }, util::hwnd);
            if h.is_invalid() {
                continue;
            }
            let current = layout(h);
            if current == 0 {
                continue;
            }
            if Instant::now() >= refresh || current != last.active.key.layout {
                choices = list(m);
                refresh = Instant::now() + Duration::from_secs(15);
            }
            let active = selected(&choices, current, active_profile()).cloned().unwrap_or_else(|| plain(current));
            let mode = settled(last.mode, ime_mode(h, current as u16, false), &mut misses);
            if last.active != active || last.mode != mode || last.choices != choices {
                last = Status { active, mode, choices: choices.clone() };
                post(Event::Changed(last.clone()));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinyin_drops_chinese_punctuation_when_switching_to_english() {
        assert_eq!(conversion(4, 0x401, true), 0);
        assert_eq!(conversion(4, 0, false), 1);
        assert_eq!(conversion(18, 0x401, true), 0x400);
    }

    #[test]
    fn a_failed_read_keeps_the_mode_for_a_moment() {
        let mut misses = 0;
        assert_eq!(settled(Some("中"), Mode::Unknown, &mut misses), Some("中"));
        assert_eq!(settled(Some("中"), Mode::Unknown, &mut misses), Some("中"));
        assert_eq!(settled(Some("中"), Mode::Unknown, &mut misses), Some("中"));
        assert_eq!(settled(Some("中"), Mode::Unknown, &mut misses), None);
        assert_eq!(settled(Some("中"), Mode::Known(Some("英")), &mut misses), Some("英"));
        assert_eq!(misses, 0);
        assert_eq!(settled(Some("中"), Mode::Known(None), &mut misses), None);
    }

    #[test]
    fn same_language_profiles_and_foreground_layout() {
        let mode = |profile| Keyboard { key: Key { language: 0x804, layout: 0x8040804, profile: GUID::from_u128(profile), ..Default::default() }, ..Default::default() };
        let en = Keyboard { key: Key { language: 0x409, layout: 0x04090409, ..Default::default() }, ..Default::default() };
        let choices = [mode(1), mode(2), en];
        assert_eq!(selected(&choices, 0x8040804, GUID::from_u128(2)), Some(&choices[1]));
        assert_eq!(selected(&choices, 0x04090409, GUID::from_u128(2)), Some(&choices[2]));
        assert!(selected(&choices, 0x04110411, GUID::zeroed()).is_none());
    }

    #[test]
    fn chinese_badges_distinguish_input_methods() {
        let key = Key { language: 0x0804, ..Default::default() };
        for (description, badge) in [("微软拼音", "拼"), ("Microsoft Pinyin", "拼"), ("微软五笔", "五"), ("豆包输入法", "豆"), ("搜狗拼音输入法", "搜"), ("QQ输入法", "Q"), ("", "简")]
        {
            assert_eq!(keyboard(key, description.into()).badge, badge);
        }
    }
}
