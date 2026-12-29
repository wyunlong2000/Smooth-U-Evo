//! 托盘接管后的有限重注册请求；时间由已有托盘定时事件推进。

const LIMIT: usize = 128;
const ATTEMPTS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registration {
    pub window: isize,
    pub pid: u32,
    /// 启动时仅知道宿主窗口，收到任意图标即可完成恢复。
    pub uid: Option<u32>,
    pub guid: u128,
}

impl Registration {
    /// 在窗口和进程均相同的前提下匹配图标，避免窗口句柄复用导致误通知。
    pub fn matches(self, other: Self) -> bool {
        self.window == other.window
            && self.pid == other.pid
            && match self.uid {
                None => true,
                Some(uid) if self.guid == 0 => other.guid == 0 && other.uid == Some(uid),
                Some(_) => self.guid == other.guid,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    Present,
    Gone,
}

struct Pending {
    icon: Registration,
    wait: u8,
    attempts: u8,
}

#[derive(Default)]
pub struct Recovery {
    pending: Vec<Pending>,
}

impl Recovery {
    /// 记录缺失图标；重复更新不会重置预算，记录数量受固定上限约束。
    pub fn missing(&mut self, icon: Registration) {
        if icon.window == 0 || icon.pid == 0 {
            return;
        }
        self.pending.retain(|p| p.icon.window != icon.window || p.icon.pid == icon.pid);
        if self.pending.iter().any(|p| p.icon == icon) {
            return;
        }
        if self.pending.len() == LIMIT {
            let Some(at) = self.pending.iter().position(|p| p.attempts == ATTEMPTS) else { return };
            self.pending.remove(at);
        }
        self.pending.push(Pending { icon, wait: 1, attempts: 0 });
    }

    /// 图标已注册或主动删除时取消对应恢复，同时清除该宿主的启动请求。
    pub fn forget(&mut self, icon: Registration) {
        self.pending.retain(|p| !p.icon.matches(icon));
    }

    /// 每个现有托盘定时事件推进一次；通知两次后停止检查，失去接管权时暂停。
    pub fn tick(&mut self, in_front: bool, mut state: impl FnMut(Registration) -> State) -> Vec<Registration> {
        let mut ask = vec![];
        self.pending.retain_mut(|p| {
            if p.attempts == ATTEMPTS {
                return true;
            }
            if state(p.icon) != State::Missing {
                return false;
            }
            if !in_front {
                return true;
            }
            p.wait -= 1;
            if p.wait == 0 {
                p.attempts += 1;
                p.wait = 2;
                ask.push(p.icon);
            }
            true
        });
        ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造互不干扰的托盘图标身份。
    fn icon(uid: u32) -> Registration {
        Registration { window: 42, pid: 7, uid: Some(uid), guid: 0 }
    }

    /// 验证连续未知更新只触发两次定向通知，预算耗尽后不再轮询窗口。
    #[test]
    fn retries_are_bounded_and_repeated_updates_do_not_restart_them() {
        let mut recovery = Recovery::default();
        recovery.missing(icon(3));
        assert_eq!(recovery.tick(true, |_| State::Missing), [icon(3)]);
        recovery.missing(icon(3));
        assert!(recovery.tick(true, |_| State::Missing).is_empty());
        assert_eq!(recovery.tick(true, |_| State::Missing), [icon(3)]);
        for _ in 0..20 {
            recovery.missing(icon(3));
            assert!(recovery.tick(true, |_| panic!("预算耗尽后不应继续查询窗口")).is_empty());
        }
        recovery.forget(icon(3));
        recovery.missing(icon(3));
        assert_eq!(recovery.tick(true, |_| State::Missing), [icon(3)]);
    }

    /// 验证仅在宿主已接管任务栏时通知，图标恢复和进程退出会取消请求。
    #[test]
    fn waits_for_takeover_and_skips_present_or_dead_owners() {
        let mut recovery = Recovery::default();
        for uid in 1..=3 {
            recovery.missing(icon(uid));
        }
        assert!(recovery.tick(false, |_| State::Missing).is_empty());
        assert_eq!(
            recovery.tick(true, |i| match i.uid {
                Some(1) => State::Present,
                Some(2) => State::Gone,
                _ => State::Missing,
            }),
            [icon(3)]
        );
        assert_eq!(recovery.pending.len(), 1);
    }

    /// 验证一个窗口下多个图标独立恢复，启动请求会被任意已注册图标取消。
    #[test]
    fn registrations_are_distinct_and_cancel_the_startup_probe() {
        let mut recovery = Recovery::default();
        recovery.missing(Registration { uid: None, ..icon(1) });
        recovery.missing(icon(1));
        recovery.missing(icon(2));
        recovery.forget(icon(1));
        assert_eq!(recovery.tick(true, |_| State::Missing), [icon(2)]);
        let guid = Registration { guid: 123, ..icon(9) };
        assert!(guid.matches(Registration { uid: Some(10), ..guid }));
        assert!(!guid.matches(Registration { pid: 8, ..guid }));
        assert!(!icon(9).matches(guid));
    }

    /// 验证新进程复用旧窗口句柄时不会沿用旧进程的恢复预算。
    #[test]
    fn reused_windows_replace_the_previous_process() {
        let mut recovery = Recovery::default();
        recovery.missing(icon(3));
        let next = Registration { pid: 8, ..icon(3) };
        recovery.missing(next);
        assert_eq!(recovery.tick(true, |_| State::Missing), [next]);
    }

    /// 验证无效窗口和大量未知图标不会造成恢复记录无界增长。
    #[test]
    fn invalid_owners_and_excess_requests_are_ignored() {
        let mut recovery = Recovery::default();
        recovery.missing(Registration { window: 0, ..icon(3) });
        recovery.missing(Registration { pid: 0, ..icon(3) });
        assert!(recovery.pending.is_empty());
        for uid in 0..=LIMIT as u32 {
            recovery.missing(icon(uid));
        }
        assert_eq!(recovery.pending.len(), LIMIT);
        assert_eq!(recovery.tick(true, |_| State::Missing).len(), LIMIT);
        assert!(recovery.tick(true, |_| State::Missing).is_empty());
        assert_eq!(recovery.tick(true, |_| State::Missing).len(), LIMIT);
        recovery.missing(icon(LIMIT as u32));
        assert_eq!(recovery.pending.len(), LIMIT);
        assert_eq!(recovery.tick(true, |_| State::Missing), [icon(LIMIT as u32)]);
    }
}
