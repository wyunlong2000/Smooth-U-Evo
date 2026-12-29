//! Alt+Tab 的最近使用顺序；窗口枚举只补充尚无使用历史的窗口。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub hwnd: isize,
    /// 窗口宿主进程；UWP 等应用的实际业务进程可能与宿主不同。
    pub pid: u32,
}

#[derive(Default)]
pub struct History {
    recent: Vec<Window>,
}

impl History {
    /// 移除已关闭或已被其他进程复用的窗口，新发现的窗口按枚举顺序补在末尾。
    pub fn sync(&mut self, live: &[Window]) {
        self.recent.retain(|w| live.contains(w));
        for w in live {
            if w.hwnd != 0 && w.pid != 0 && !self.recent.contains(w) {
                self.recent.push(*w);
            }
        }
    }

    /// 将实际激活的应用窗口移到最前，窗口句柄被复用时替换旧进程记录。
    pub fn activated(&mut self, window: Window) {
        if window.hwnd == 0 || window.pid == 0 {
            return;
        }
        self.recent.retain(|w| w.hwnd != window.hwnd);
        self.recent.insert(0, window);
    }

    /// 生成独立的本轮切换快照；前台在列表中时跳过它，否则从最近使用的窗口开始。
    pub fn start(&mut self, live: &[Window], foreground: Option<Window>, back: bool) -> (Vec<isize>, usize) {
        self.sync(live);
        let foreground = foreground.filter(|w| live.contains(w));
        if let Some(w) = foreground {
            self.activated(w);
        }
        let windows: Vec<_> = self.recent.iter().map(|w| w.hwnd).collect();
        let selected = if back { windows.len().saturating_sub(1) } else { usize::from(foreground.is_some() && windows.len() > 1) };
        (windows, selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造同一应用中的独立窗口身份。
    fn window(hwnd: isize) -> Window {
        Window { hwnd, pid: 7 }
    }

    /// 验证置顶窗口排在枚举首位时，首次切换仍选中上一个使用的窗口。
    #[test]
    fn recent_use_overrides_topmost_enumeration_order() {
        let live = [window(1), window(2), window(3)];
        let mut history = History::default();
        history.sync(&live);
        history.activated(window(3));
        history.activated(window(2));
        assert_eq!(history.start(&live, Some(window(2)), false), (vec![2, 3, 1], 1));
    }

    /// 验证最小化或恢复导致枚举顺序变化时，已有使用历史保持稳定。
    #[test]
    fn enumeration_changes_do_not_reorder_known_windows() {
        let mut history = History::default();
        history.sync(&[window(1), window(2), window(3)]);
        assert_eq!(history.start(&[window(3), window(2), window(1)], Some(window(1)), false), (vec![1, 2, 3], 1));
    }

    /// 验证后台新窗口不会抢占最近使用位置，真正激活后才移到最前。
    #[test]
    fn new_background_windows_follow_the_usage_history() {
        let mut history = History::default();
        history.sync(&[window(1), window(2)]);
        history.activated(window(2));
        let live = [window(3), window(1), window(2)];
        assert_eq!(history.start(&live, None, false), (vec![2, 1, 3], 0));
        history.activated(window(3));
        assert_eq!(history.start(&live, Some(window(3)), false), (vec![3, 2, 1], 1));
    }

    /// 验证关闭窗口及复用句柄的新进程不会继承旧窗口的位置。
    #[test]
    fn closed_and_recycled_windows_lose_their_old_position() {
        let mut history = History::default();
        history.sync(&[window(1), window(2), window(3)]);
        history.activated(window(2));
        let recycled = Window { pid: 8, ..window(2) };
        assert_eq!(history.start(&[recycled, window(3)], None, false), (vec![3, 2], 0));
        assert_eq!(history.recent, [window(3), recycled]);
    }

    /// 验证本轮快照不随激活事件变化，下一轮才按新的使用历史排列。
    #[test]
    fn a_cycle_keeps_its_snapshot_and_the_next_cycle_uses_the_chosen_window() {
        let live = [window(1), window(2), window(3)];
        let mut history = History::default();
        let (snapshot, selected) = history.start(&live, Some(window(1)), false);
        assert_eq!(selected, 1);
        history.activated(window(snapshot[selected]));
        assert_eq!(snapshot, [1, 2, 3]);
        assert_eq!(history.start(&live, Some(window(2)), false), (vec![2, 1, 3], 1));
    }

    /// 验证桌面或面板在前台时从最近窗口开始，反向切换则从末尾开始。
    #[test]
    fn missing_foreground_does_not_skip_the_most_recent_window() {
        let live = [window(1), window(2), window(3)];
        let mut history = History::default();
        assert_eq!(history.start(&live, None, false), (vec![1, 2, 3], 0));
        assert_eq!(history.start(&live, Some(window(9)), false), (vec![1, 2, 3], 0));
        assert_eq!(history.start(&live, Some(window(1)), true), (vec![1, 2, 3], 2));
        assert_eq!(history.start(&live, None, true), (vec![1, 2, 3], 2));
    }

    /// 验证空列表、单窗口和重复激活不会越界或产生重复记录。
    #[test]
    fn empty_single_and_repeated_activations_are_safe() {
        let mut history = History::default();
        history.activated(Window { hwnd: 0, pid: 7 });
        history.activated(Window { hwnd: 1, pid: 0 });
        assert!(history.recent.is_empty());
        assert_eq!(history.start(&[], None, false), (vec![], 0));
        history.activated(window(1));
        history.activated(window(1));
        assert_eq!(history.recent, [window(1)]);
        for back in [false, true] {
            assert_eq!(history.start(&[window(1)], Some(window(1)), back), (vec![1], 0));
        }
        assert_eq!(history.start(&[], None, true), (vec![], 0));
        assert!(history.recent.is_empty());
    }
}
