//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes, Date};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
/// 月视图最多可跨六周，按该高度预留面板空间。
const MAX_WEEKS: usize = 6;
const PLAYER_HEIGHT: f32 = 120.0;
/// 日期格高度：上方放日期数字，下方放事件标题。
const DAY_ROW: f32 = 54.0;
/// 日期格紧凑高度：隐藏事件标题时使用。
const DAY_ROW_COMPACT: f32 = 40.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}
/// 返回当前设置下的日期格高度。
fn day_row(st: &State) -> f32 {
    if st.cfg.home.calendar_titles {
        DAY_ROW
    } else {
        DAY_ROW_COMPACT
    }
}

/// 按当前月/周视图把日期移动 `n` 个视图。
pub fn shift_day(st: &State, n: i64) -> Date {
    if st.month {
        st.day.add_months(n as i32)
    } else {
        st.day.add(n * 7)
    }
}

/// 月视图不足最大周数时，把剩余高度交给上方列表。
fn month_list_height(st: &State) -> f32 {
    let extra = if st.month && st.cfg.home.calendar { MAX_WEEKS.saturating_sub(weeks(st)) as f32 * day_row(st) } else { 0.0 };
    LIST + extra
}

/// 按给定列表高度计算首页内容总高度。
fn layout_height(st: &State, list: f32) -> f32 {
    let h = &st.cfg.home;
    let has_list = tab(st).is_some();
    let mut y = PAD + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        y += PLAYER_HEIGHT + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if has_list {
        y += 36.0 + 10.0 + list + 10.0;
    }
    if h.calendar {
        // 没有列表吸收多余高度时，在日历内部为最大周数预留空间。
        let rows = if st.month && !has_list { MAX_WEEKS } else { weeks(st) };
        y += 34.0 + 22.0 + rows as f32 * day_row(st) + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}

/// 屏幕高度受限时先压缩列表，避免日历底部被裁掉。
fn list_height(st: &State, ctx: Ctx) -> f32 {
    let wanted = month_list_height(st);
    let fit = ctx.h - 24.0;
    let need = layout_height(st, wanted);
    if need <= fit {
        wanted
    } else {
        (wanted - (need - fit)).max(0.0)
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W, layout_height(st, month_list_height(st)).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(PLAYER_HEIGHT));
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.tabs(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(list_height(st, ui.ctx));
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        ui.out.wheel.push((list, WheelZone::Scroll));
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Todo { 0.0 } else { 34.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if h.calendar {
        ui.out.wheel.push((a, WheelZone::Calendar));
        calendar(ui, a);
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    use smooth_platform::media::{Cmd, Mode};
    let mut keys = a.cut_bottom(36.);
    let mut extra = keys.cut_right(216.);
    a.cut_bottom(8.);
    let cover = a.cut_left(52.0);
    if let Some(session) = st.sound.player_session(&t.app, &st.wins) {
        let (v, muted) = (session.volume, session.muted);
        ui.icon_button(extra.cut_left(32.).center(32., 32.), super::bar::level_glyph(v, muted), if muted { tr("Unmute") } else { tr("Mute") }, Act::MuteApp(session.exe.clone(), !muted));
        ui.right(&format!("{:.0}%", v * 100.), extra.cut_right(44.), 11.5, 400, c.dim);
        extra.cut_left(4.);
        volume_rail(ui, extra.center(extra.w - 10., 28.), v, session.exe.clone());
    } else {
        ui.right(tr("Player volume unavailable"), extra, 12., 400, c.dim);
    }
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, cover.w / 2.0, 1.0),
        None => {
            ui.p.fill(cover, cover.w / 2., c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.center(a.w, 42.);
    if let Some(mode) = t.details.mode {
        let (glyph, label) = match mode {
            Mode::Order => ('\u{E8FD}', tr("In order")),
            Mode::List => ('\u{E8EE}', tr("Repeat all")),
            Mode::One => ('\u{E8ED}', tr("Repeat one")),
            Mode::Shuffle => ('\u{E8B1}', tr("Shuffle")),
            Mode::Smart => ('\u{EB51}', tr("Heartbeat mode")),
        };
        let b = top.cut_right(36.).center(32., 32.);
        ui.p.fill(b, 16., c.track);
        ui.icon_button(b, glyph, label, Act::Media(t.desktop_target.map_or(Cmd::Mode, Cmd::DesktopMode))).tip = Some(label.into());
    }
    if let Some(active) = t.details.shuffle {
        let b = top.cut_right(36.).center(32., 32.);
        if active {
            ui.p.fill(b, 16., c.accent.alpha(0.3));
        }
        ui.icon_button(b, '\u{E8B1}', tr("Shuffle"), Act::Media(Cmd::Shuffle)).tip = Some(tr("Shuffle").into());
    }
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(b.center(28., 28.), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }

    if t.desktop.is_some() && t.desktop_target.is_none() {
        let action = st.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(&t.app)).map_or_else(|| Act::Launch(t.app.clone()), |w| Act::Window(w.hwnd));
        ui.button(keys.cut_left(132.).center(128., 32.), None, tr("Open"), Kind::Normal, action);
        return;
    }
    let [prev, toggle, next] = t.buttons();
    transport_keys(ui, keys.cut_left(132.), t.playing, prev, toggle, next);
}

fn volume_rail(ui: &mut Ui, line: Rect, v: f32, exe: String) {
    let c = ui.c;
    let v = v.clamp(0., 1.);
    let tint = music_color(ui.st);
    let bar = rect(line.x, line.cy() - 2., line.w, 4.);
    ui.p.fill(bar, 2., c.track);
    if v > 0. {
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.), 4.), 2., tint);
    }
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5., tint.mix(c.text, 0.35));
    let spot = ui.spot(line, tr("Volume"), 0., Act::Slide(Slide::App(exe)));
    spot.role = Role::Slider;
    spot.value = v;
    spot.glow = None;
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    let label = if smooth_core::i18n::chinese() { format!("{} {m} 分钟", tr("Focus")) } else { format!("{} {m}", tr("Focus")) };
    ui.button(focus, Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(shift_day(st, n));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Forward"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    head.cut_left(6.0);
    let titles = st.cfg.home.calendar_titles;
    let toggle = head.cut_left(28.0).center(28.0, 28.0);
    if titles {
        ui.p.fill(toggle, 14.0, c.accent.alpha(0.18));
    }
    ui.p.icon(g::TEXT, toggle, 14.0, if titles { c.accent } else { c.dim });
    let spot = ui.spot(toggle, tr("Show event titles"), 14.0, Act::Set(Rc::new(|c| c.home.calendar_titles ^= true)));
    spot.role = Role::Toggle(titles);
    spot.tip = Some(tr("Show event titles").into());

    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(day_row(st)).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = if titles { rect(r.cx() - 18.0, r.y, 36.0, 36.0) } else { r.center(36.0, 36.0) };
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            let events = st.agenda(d);
            let lunar = if titles { lunar_label(d) } else { None };
            ui.center(&d.d.to_string(), if titles { rect(q.x, q.y - 1.0, q.w, q.h - 4.0) } else { q }, 13.5, 600, col);
            let mut dots = events.len();
            if titles {
                let mut shown_event = false;
                if let Some((start, end, title, _, own)) = events.first() {
                    let all_day = is_all_day(*start, *end, *own);
                    let label = fit_title(ui, if all_day { short_title(title) } else { title }, r.w, 10.0, 500);
                    if !label.is_empty() {
                        let color = if all_day { c.accent } else { c.dim };
                        ui.center(&label, rect(r.x, q.bottom() + 1.0, r.w, 14.0), 10.0, 500, color);
                        dots = dots.saturating_sub(1);
                        shown_event = true;
                    }
                }
                if !shown_event {
                    if let Some(label) = &lunar {
                        let color = if st.month && d.m != st.day.m { c.faint } else { c.dim };
                        ui.center(label, rect(r.x, q.bottom() + 1.0, r.w, 14.0), 10.0, 400, color);
                    }
                }
            }
            let n = dots.min(3) as f32;
            for k in 0..n as usize {
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            let spot = ui.spot(r, &long_date(d), 12.0, Act::Day(d));
            spot.role = Role::Radio(on);
            let mut detail = events.first().map(|e| e.2.clone()).unwrap_or_default();
            if detail.is_empty() {
                if let Some(label) = &lunar {
                    detail = label.clone();
                }
            }
            spot.detail = detail;
        }
    }
    if st.month && tab(st).is_none() {
        a.cut_top(MAX_WEEKS.saturating_sub(weeks(st)) as f32 * day_row(st));
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let all_day = is_all_day(*start, *end, *own);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let shown = if all_day { short_title(title) } else { title.as_str() };
        let w = ui.p.measure(shown, 13.0, 400).min(r.w);
        ui.text(shown, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

/// 返回日期格中显示的农历短标签，仅在中文界面启用。
fn lunar_label(d: Date) -> Option<String> {
    if smooth_core::i18n::chinese() {
        smooth_core::lunar::short_label(d)
    } else {
        None
    }
}

/// 判断日程是否为全天事件，与底部日程列表保持一致。
fn is_all_day(start: i64, end: i64, own: Option<usize>) -> bool {
    end - start >= 86400 || minutes(start) == 0 && (own.is_some() || end > start && minutes(end) == 0)
}

/// 将节假日订阅中的补班标题显示为“调休”。
fn short_title(title: &str) -> &str {
    let title = title.trim();
    if title.starts_with("上班(补") || title.starts_with("上班（补") {
        "调休"
    } else {
        title
    }
}

/// 将事件标题压缩到日期格宽度内，超长时使用省略号。
fn fit_title(ui: &Ui, title: &str, width: f32, size: f32, weight: u16) -> String {
    let text = title.replace(['\r', '\n'], " ");
    let text = text.trim();
    if text.is_empty() || width <= 0.0 {
        return String::new();
    }
    if ui.p.measure(text, size, weight) <= width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate = format!("{}…", chars[..mid].iter().collect::<String>());
        if ui.p.measure(&candidate, size, weight) <= width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo > 0 {
        format!("{}…", chars[..lo].iter().collect::<String>())
    } else if ui.p.measure("…", size, weight) <= width {
        "…".into()
    } else {
        String::new()
    }
}
