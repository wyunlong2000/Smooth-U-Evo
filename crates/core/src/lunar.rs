//! 中国农历换算：支持 1901–2100 年。

use crate::date::Date;

/// 农历年份起始。
const START_YEAR: i32 = 1901;

/// 每年农历数据：低 4 位为闰月月份（0 表示无闰月），
/// 第 4–15 位表示十二个常规月是否为大月（30 天），
/// 第 16 位表示闰月是否为大月。
const YEARS: [u32; 200] = [
    0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2, 0x04ae0, // 1901-1910
    0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977, 0x04970, // 1911-1920
    0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970, 0x06566, // 1921-1930
    0x0d4a0, 0x0ea50, 0x16a95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950, 0x0d4a0, // 1931-1940
    0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557, 0x06ca0, // 1941-1950
    0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0, 0x0aea6, // 1951-1960
    0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0, 0x096d0, // 1961-1970
    0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6, 0x095b0, // 1971-1980
    0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570, 0x04af5, // 1981-1990
    0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x05ac0, 0x0ab60, 0x096d5, 0x092e0, 0x0c960, // 1991-2000
    0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5, 0x0a950, // 2001-2010
    0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930, 0x07954, // 2011-2020
    0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530, 0x05aa0, // 2021-2030
    0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45, 0x0b5a0, // 2031-2040
    0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0, 0x14b63, // 2041-2050
    0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0, 0x092e0, // 2051-2060
    0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4, 0x052d0, // 2061-2070
    0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0, 0x0b273, // 2071-2080
    0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d260, 0x0e968, // 2081-2090
    0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a4d0, 0x0d150, 0x0f252, 0x0d520, // 2091-2100
];

/// 农历月份名称。
const MONTHS: [&str; 12] = ["正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月"];

/// 农历日期名称。
const DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四",
    "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];

/// 公历日期对应的农历日期。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunar {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub leap: bool,
}

/// 返回某年某常规月的天数。
fn month_days(info: u32, month: u8) -> i64 {
    if info & (1u32 << (16 - month as u32)) != 0 {
        30
    } else {
        29
    }
}

/// 返回某年闰月的天数。
fn leap_days(info: u32) -> i64 {
    if info & 0x1_0000 != 0 {
        30
    } else {
        29
    }
}

/// 返回某农历年的总天数。
fn year_days(info: u32) -> i64 {
    let mut days = 0;
    for month in 1..=12 {
        days += month_days(info, month);
    }
    if info & 0xF != 0 {
        days += leap_days(info);
    }
    days
}

/// 将公历日期换算为农历日期；超出 1901–2100 年范围时返回 None。
pub fn of(date: Date) -> Option<Lunar> {
    let epoch = Date::new(1901, 2, 19);
    let mut offset = date.days() - epoch.days();
    if offset < 0 {
        return None;
    }
    for (i, &info) in YEARS.iter().enumerate() {
        let days = year_days(info);
        if offset >= days {
            offset -= days;
            continue;
        }
        let year = START_YEAR + i as i32;
        let leap_month = (info & 0xF) as u8;
        for month in 1..=12 {
            let days = month_days(info, month);
            if offset < days {
                return Some(Lunar { year, month, day: (offset + 1) as u8, leap: false });
            }
            offset -= days;
            if leap_month == month {
                let days = leap_days(info);
                if offset < days {
                    return Some(Lunar { year, month, day: (offset + 1) as u8, leap: true });
                }
                offset -= days;
            }
        }
        return None;
    }
    None
}

/// 返回日期格中显示的农历短标签：初一显示月份名，闰月加“闰”，其余显示农历日名。
pub fn short_label(date: Date) -> Option<String> {
    let lunar = of(date)?;
    if lunar.day == 1 {
        let month = MONTHS[(lunar.month - 1) as usize];
        Some(if lunar.leap { format!("闰{month}") } else { month.to_string() })
    } else {
        Some(DAYS[(lunar.day - 1) as usize].to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        let label = |y, m, d| short_label(Date::new(y, m, d));
        assert_eq!(label(1901, 2, 19).as_deref(), Some("正月"));
        assert_eq!(label(1901, 2, 20).as_deref(), Some("初二"));
        assert_eq!(label(2024, 2, 10).as_deref(), Some("正月"));
        assert_eq!(label(2025, 7, 25).as_deref(), Some("闰六月"));
        assert_eq!(label(2025, 8, 23).as_deref(), Some("七月"));
        assert_eq!(label(2026, 2, 17).as_deref(), Some("正月"));
        assert_eq!(label(2026, 12, 24).as_deref(), Some("十六"));
        assert_eq!(label(2026, 12, 30).as_deref(), Some("廿二"));
        assert_eq!(label(2033, 12, 22).as_deref(), Some("闰冬月"));
        assert_eq!(label(2101, 1, 28).as_deref(), Some("廿九"));
    }

    #[test]
    fn outside_range_has_no_label() {
        assert_eq!(short_label(Date::new(1901, 1, 1)), None);
        assert_eq!(short_label(Date::new(2101, 1, 29)), None);
    }
}
