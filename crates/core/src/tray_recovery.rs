//! 托盘图标持久化快照，以及接管后的有限重注册请求；时间由已有托盘定时事件推进。
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const LIMIT: usize = 128;
const ATTEMPTS: u8 = 2;
const SNAPSHOT_LIMIT: usize = 64;
const SNAPSHOT_SIDE_MAX: u32 = 64;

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

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let group = ((part[0] as u32) << 16) | ((part.get(1).copied().unwrap_or(0) as u32) << 8) | part.get(2).copied().unwrap_or(0) as u32;
        out.push(TABLE[((group >> 18) & 63) as usize] as char);
        out.push(TABLE[((group >> 12) & 63) as usize] as char);
        out.push(if part.len() > 1 { TABLE[((group >> 6) & 63) as usize] as char } else { '=' });
        out.push(if part.len() > 2 { TABLE[(group & 63) as usize] as char } else { '=' });
    }
    out
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    fn value(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (i, part) in bytes.chunks(4).enumerate() {
        let last = i + 1 == bytes.len() / 4;
        let (third, fourth) = (part[2], part[3]);
        if (!last && (third == b'=' || fourth == b'=')) || (third == b'=' && fourth != b'=') {
            return None;
        }
        let group = (value(part[0])? << 18) | (value(part[1])? << 12) | (if third == b'=' { 0 } else { value(third)? << 6 }) | (if fourth == b'=' { 0 } else { value(fourth)? });
        out.push((group >> 16) as u8);
        if third != b'=' {
            out.push((group >> 8) as u8);
        }
        if fourth != b'=' {
            out.push(group as u8);
        }
    }
    Some(out)
}

mod image_bytes {
    use serde::{Deserialize, Deserializer, Serializer};

    /// 将像素数据编码为紧凑的 Base64 文本。
    pub fn serialize<S>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&super::encode_base64(bytes))
    }

    /// 将 Base64 文本还原为像素数据，格式错误时拒绝读取。
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        super::decode_base64(&text).ok_or_else(|| serde::de::Error::custom("图标像素编码无效"))
    }
}

/// 持久化的托盘图标图像，使用预乘 BGRA 像素。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedImage {
    pub width: u32,
    pub height: u32,
    #[serde(with = "image_bytes")]
    pub bgra: Vec<u8>,
}

impl SavedImage {
    /// 判断图像尺寸和像素长度是否有效。
    pub fn valid(&self) -> bool {
        self.width > 0 && self.height > 0 && self.width <= SNAPSHOT_SIDE_MAX && self.height <= SNAPSHOT_SIDE_MAX && self.bgra.len() == self.width as usize * self.height as usize * 4
    }

    /// 判断图像是否包含可见像素。
    pub fn visible(&self) -> bool {
        self.valid() && self.bgra.as_chunks::<4>().0.iter().any(|p| p[3] > 12)
    }
}

/// 一个可由 Smooth-U-Evo 代理恢复的托盘图标注册。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedIcon {
    pub pin_key: String,
    pub window: isize,
    pub uid: u32,
    pub guid_lo: u64,
    pub guid_hi: u64,
    pub callback: u32,
    pub version: u32,
    pub tip: String,
    pub pid: u32,
    pub started: u64,
    pub exe: String,
    pub window_class: String,
    pub image: SavedImage,
}

impl SavedIcon {
    /// 还原图标的 GUID。
    pub fn guid(&self) -> u128 {
        ((self.guid_hi as u128) << 64) | self.guid_lo as u128
    }

    /// 判断记录是否包含可安全代理恢复的完整身份和图像。
    pub fn valid(&self) -> bool {
        !self.pin_key.is_empty() && self.window != 0 && self.pid != 0 && self.started != 0 && !self.window_class.is_empty() && self.image.visible()
    }

    /// 判断窗口、进程、启动时间和窗口类是否仍与原注册一致。
    pub fn owner_matches(&self, window: isize, pid: u32, started: Option<u64>, window_class: &str) -> bool {
        self.window == window && self.pid == pid && started == Some(self.started) && self.window_class == window_class
    }

    /// 判断除提示文本和图像之外的关键字段是否一致。
    fn same_core(&self, other: &Self) -> bool {
        self.pin_key == other.pin_key
            && self.window == other.window
            && self.uid == other.uid
            && self.guid_lo == other.guid_lo
            && self.guid_hi == other.guid_hi
            && self.callback == other.callback
            && self.version == other.version
            && self.pid == other.pid
            && self.started == other.started
            && self.exe == other.exe
            && self.window_class == other.window_class
    }
}

/// 更新快照后的写入优先级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Unchanged,
    Deferred,
    Immediate,
}

/// 关闭或重启前保存的托盘图标注册集合。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub icons: Vec<SavedIcon>,
}

impl Snapshot {
    /// 清理无效记录、按图标标识去重并限制记录数量。
    pub fn normalize(&mut self) {
        let mut seen = HashSet::new();
        let mut kept = Vec::with_capacity(self.icons.len());
        for icon in self.icons.drain(..).rev() {
            if icon.valid() && seen.insert(icon.pin_key.clone()) {
                kept.push(icon);
            }
        }
        kept.reverse();
        self.icons = kept;
        if self.icons.len() > SNAPSHOT_LIMIT {
            let excess = self.icons.len() - SNAPSHOT_LIMIT;
            self.icons.drain(..excess);
        }
    }

    /// 新增或更新图标；空白动画帧不会覆盖已有的可见图像。
    pub fn put(&mut self, mut icon: SavedIcon) -> Put {
        let at = self.icons.iter().position(|saved| saved.pin_key == icon.pin_key);
        if !icon.image.visible() {
            let Some(saved) = at.map(|i| &self.icons[i]) else { return Put::Unchanged };
            if !saved.image.visible() {
                return Put::Unchanged;
            }
            icon.image = saved.image.clone();
        }
        if !icon.valid() {
            return Put::Unchanged;
        }
        let Some(i) = at else {
            if self.icons.len() == SNAPSHOT_LIMIT {
                self.icons.remove(0);
            }
            self.icons.push(icon);
            return Put::Immediate;
        };
        if self.icons[i] == icon {
            return Put::Unchanged;
        }
        let result = if self.icons[i].same_core(&icon) { Put::Deferred } else { Put::Immediate };
        self.icons[i] = icon;
        result
    }

    /// 删除指定图标的快照。
    pub fn remove(&mut self, pin_key: &str) -> bool {
        let before = self.icons.len();
        self.icons.retain(|icon| icon.pin_key != pin_key);
        self.icons.len() != before
    }
}

/// 将 Windows 通知区域设置中的标准 GUID 文本转换为内部使用的 u128 数值。
pub fn guid_value(text: &str) -> Option<u128> {
    let clean = text.trim().trim_start_matches('{').trim_end_matches('}').replace('-', "");
    if clean.len() != 32 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (i, pair) in clean.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        bytes[i] = std::str::from_utf8(pair).ok().and_then(|s| u8::from_str_radix(s, 16).ok())?;
    }
    let mut memory = [0u8; 16];
    memory[0..4].copy_from_slice(&[bytes[3], bytes[2], bytes[1], bytes[0]]);
    memory[4..6].copy_from_slice(&[bytes[5], bytes[4]]);
    memory[6..8].copy_from_slice(&[bytes[7], bytes[6]]);
    memory[8..16].copy_from_slice(&bytes[8..16]);
    Some(u128::from_le_bytes(memory))
}

/// 将 Windows 通知区域设置中的标准 GUID 文本转换为托盘固定标识。
pub fn guid_pin_key(text: &str) -> Option<String> {
    guid_value(text).map(|guid| format!("guid:{guid:032x}"))
}

/// 从 `guid:` 固定标识中解析内部 GUID 数值。
pub fn pin_guid(pin_key: &str) -> Option<u128> {
    let hex = pin_key.strip_prefix("guid:")?;
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(hex, 16).ok()
}

/// 判断 `app:名称:UID` 固定标识是否与注册表记录对应。
pub fn app_pin_matches(pin_key: &str, stem: &str, uid: u32) -> bool {
    let Some(rest) = pin_key.strip_prefix("app:") else { return false };
    let Some((name, number)) = rest.rsplit_once(':') else { return false };
    number.parse::<u32>().ok() == Some(uid) && name == stem.to_lowercase()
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

    fn saved(key: &str, started: u64) -> SavedIcon {
        SavedIcon {
            pin_key: key.into(),
            window: 42,
            uid: 1,
            guid_lo: u64::MAX - 3,
            guid_hi: u64::MAX - 7,
            callback: 1200,
            version: 4,
            tip: "聊天".into(),
            pid: 7,
            started,
            exe: r"c:\apps\chat.exe".into(),
            window_class: "TrayWindow".into(),
            image: SavedImage { width: 1, height: 1, bgra: vec![0, 0, 0, 255] },
        }
    }

    /// 验证快照可完整序列化，并拒绝空白、损坏及重复的记录。
    #[test]
    fn snapshots_roundtrip_and_drop_invalid_or_duplicate_icons() {
        let mut snapshot = Snapshot { icons: vec![saved("app:chat:1", 100)] };
        let text = serde_json::to_string(&snapshot).unwrap();
        let restored: Snapshot = serde_json::from_str(&text).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(restored.icons[0].guid(), u128::from_le_bytes([0xfc, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xf8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]));

        let mut blank = saved("app:blank:1", 100);
        blank.image.bgra[3] = 0;
        let mut broken = saved("app:broken:1", 100);
        broken.image.bgra.pop();
        let mut newer = saved("app:chat:1", 200);
        newer.tip = "新提示".into();
        snapshot.icons.extend([blank, broken, saved("app:chat:1", 150), newer]);
        snapshot.normalize();
        assert_eq!(snapshot.icons.len(), 1);
        assert_eq!((snapshot.icons[0].started, snapshot.icons[0].tip.as_str()), (200, "新提示"));

        assert_eq!(decode_base64("AA=="), Some(vec![0]));
        assert_eq!(decode_base64("AQID"), Some(vec![1, 2, 3]));
        assert!(decode_base64("AQ=A").is_none());
        assert!(decode_base64("AQ").is_none());
    }

    /// 验证空白动画帧保留原图像，且不同变化使用对应的写入优先级。
    #[test]
    fn snapshots_keep_visible_images_and_classify_changes() {
        let mut snapshot = Snapshot::default();
        assert_eq!(snapshot.put(saved("app:chat:1", 100)), Put::Immediate);
        assert_eq!(snapshot.put(saved("app:chat:1", 100)), Put::Unchanged);

        let mut blank = saved("app:chat:1", 100);
        blank.image.bgra[3] = 0;
        assert_eq!(snapshot.put(blank), Put::Unchanged);
        assert_eq!(snapshot.icons[0].image.bgra, [0, 0, 0, 255]);

        let mut softer = saved("app:chat:1", 100);
        softer.tip = "未读消息".into();
        assert_eq!(snapshot.put(softer), Put::Deferred);
        assert_eq!(snapshot.icons[0].tip, "未读消息");

        let mut moved = saved("app:chat:1", 100);
        moved.callback = 1300;
        assert_eq!(snapshot.put(moved), Put::Immediate);
        assert!(snapshot.remove("app:chat:1"));
        assert!(!snapshot.remove("app:chat:1"));
    }

    /// 验证进程号复用、启动时间变化和窗口类变化都不能通过代理身份校验。
    #[test]
    fn saved_icon_owner_must_match_completely() {
        let icon = saved("app:chat:1", 100);
        assert!(icon.owner_matches(42, 7, Some(100), "TrayWindow"));
        assert!(!icon.owner_matches(43, 7, Some(100), "TrayWindow"));
        assert!(!icon.owner_matches(42, 8, Some(100), "TrayWindow"));
        assert!(!icon.owner_matches(42, 7, Some(101), "TrayWindow"));
        assert!(!icon.owner_matches(42, 7, None, "TrayWindow"));
        assert!(!icon.owner_matches(42, 7, Some(100), "OtherWindow"));
    }

    /// 验证快照数量有固定上限并保留最近记录。
    #[test]
    fn snapshot_size_is_bounded() {
        let mut snapshot = Snapshot::default();
        for i in 0..=(SNAPSHOT_LIMIT as u32) {
            snapshot.put(saved(&format!("app:chat:{i}"), 100));
        }
        assert_eq!(snapshot.icons.len(), SNAPSHOT_LIMIT);
        assert_eq!(snapshot.icons.first().unwrap().pin_key, "app:chat:1");
        assert_eq!(snapshot.icons.last().unwrap().pin_key, format!("app:chat:{SNAPSHOT_LIMIT}"));
    }

    /// 验证 Windows 注册表 GUID 与托盘固定标识可以双向匹配。
    #[test]
    fn registry_guid_and_app_keys_match_tray_identity() {
        let wecom = guid_pin_key("{9FC129FB-4B04-DDBE-1C44-160EE0ECBAAD}").unwrap();
        assert_eq!(wecom, format!("guid:{:032x}", 0xADBAECE00E16441CDDBE4B049FC129FBu128));
        assert_eq!(pin_guid(&wecom), Some(0xADBAECE00E16441CDDBE4B049FC129FB));
        let workbuddy = guid_pin_key("d34d21f2-6aa9-5b20-bbcc-f79cc7b7e174").unwrap();
        assert_eq!(workbuddy, format!("guid:{:032x}", 0x74e1b7c79cf7ccbb5b206aa9d34d21f2u128));
        assert_eq!(pin_guid("guid:bad"), None);
        assert!(guid_pin_key("{not-a-guid}").is_none());
        assert!(app_pin_matches("app:docker desktop:3", "Docker Desktop", 3));
        assert!(!app_pin_matches("app:docker desktop:3", "Docker Desktop", 4));
        assert!(!app_pin_matches("app:docker desktop:3", "Other", 3));
        assert!(!app_pin_matches("guid:adbae...", "Docker Desktop", 3));
    }
}
