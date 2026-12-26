//! Vietnamese lunar calendar (âm lịch / lịch vạn niên).
//!
//! Astronomical algorithm from Hồ Ngọc Đức's *Âm lịch Việt Nam* (2004),
//! based on Jean Meeus, *Astronomical Algorithms*. New moons and solar
//! longitudes are evaluated in Vietnam's UTC+7, which is what makes the
//! Vietnamese calendar differ from the Chinese one in some years.

use std::f64::consts::PI;

/// Vietnam's standard time offset from UTC, in hours.
const TIME_ZONE: f64 = 7.0;
const SYNODIC_MONTH: f64 = 29.530588853;
/// Epoch used by the algorithm to index new moons.
const NEW_MOON_EPOCH: f64 = 2415021.076998695;
/// The new moon that starts lunar month 11 must fall before this solar arc
/// (measured in 30-degree steps from the March equinox).
const MONTH11_SUN_LONGITUDE: i64 = 9;

/// The ten heavenly stems, in order.
pub const CAN: [&str; 10] = [
    "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
];

/// The twelve earthly branches, in order.
pub const CHI: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];

/// A date in the Vietnamese lunar calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LunarDate {
    pub day: u32,
    pub month: u32,
    pub year: i32,
    /// Whether this is the intercalary (nhuận) occurrence of `month`.
    pub leap: bool,
}

fn floor(value: f64) -> f64 {
    value.floor()
}

/// Julian day number for a Gregorian (or Julian before 1582) civil date.
pub fn julian_day(day: u32, month: u32, year: i32) -> i64 {
    let dd = f64::from(day);
    let mm = f64::from(month);
    let yy = f64::from(year);
    let a = floor((14.0 - mm) / 12.0);
    let y = yy + 4800.0 - a;
    let m = mm + 12.0 * a - 3.0;
    let mut jd = dd
        + floor((153.0 * m + 2.0) / 5.0)
        + 365.0 * y
        + floor(y / 4.0)
        - floor(y / 100.0)
        + floor(y / 400.0)
        - 32045.0;
    if jd < 2299161.0 {
        jd = dd + floor((153.0 * m + 2.0) / 5.0) + 365.0 * y + floor(y / 4.0) - 32083.0;
    }
    jd as i64
}

/// Civil date for a Julian day number.
pub fn date_from_julian_day(jd: i64) -> (u32, u32, i32) {
    let value = jd as f64;
    let (b, c) = if value > 2299160.0 {
        let a = value + 32044.0;
        let b = floor((4.0 * a + 3.0) / 146097.0);
        let c = a - floor((b * 146097.0) / 4.0);
        (b, c)
    } else {
        (0.0, value + 32082.0)
    };
    let d = floor((4.0 * c + 3.0) / 1461.0);
    let e = c - floor((1461.0 * d) / 4.0);
    let m = floor((5.0 * e + 2.0) / 153.0);
    let day = e - floor((153.0 * m + 2.0) / 5.0) + 1.0;
    let month = m + 3.0 - 12.0 * floor(m / 10.0);
    let year = 100.0 * b + d - 4800.0 + floor(m / 10.0);
    (day as u32, month as u32, year as i32)
}

/// Time of the k-th new moon after the new moon of 1900-01-01 13:52 UTC,
/// as a Julian day in universal time.
fn new_moon(k: f64) -> f64 {
    let t = k / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let dr = PI / 180.0;
    let mut jd1 = 2415020.75933 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3;
    jd1 += 0.00033 * ((166.56 + 132.87 * t - 0.009173 * t2) * dr).sin();
    let m = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let mpr = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3;
    let mut c1 = (0.1734 - 0.000393 * t) * (m * dr).sin() + 0.0021 * (2.0 * dr * m).sin();
    c1 -= 0.4068 * (mpr * dr).sin() - 0.0161 * (dr * 2.0 * mpr).sin();
    c1 -= 0.0004 * (dr * 3.0 * mpr).sin();
    c1 += 0.0104 * (dr * 2.0 * f).sin() - 0.0051 * (dr * (m + mpr)).sin();
    c1 -= 0.0074 * (dr * (m - mpr)).sin();
    c1 += 0.0004 * (dr * (2.0 * f + m)).sin();
    c1 -= 0.0004 * (dr * (2.0 * f - m)).sin();
    c1 -= 0.0006 * (dr * (2.0 * f + mpr)).sin();
    c1 += 0.0010 * (dr * (2.0 * f - mpr)).sin();
    c1 += 0.0005 * (dr * (2.0 * mpr + m)).sin();
    let deltat = if t < -11.0 {
        0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3
    } else {
        -0.000278 + 0.000265 * t + 0.000262 * t2
    };
    jd1 + c1 - deltat
}

/// Apparent solar longitude at `jdn`, in radians between 0 and 2π.
fn sun_longitude(jdn: f64) -> f64 {
    let t = (jdn - 2451545.0) / 36525.0;
    let t2 = t * t;
    let dr = PI / 180.0;
    let m = 357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let l0 = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let mut dl = (1.914600 - 0.004817 * t - 0.000014 * t2) * (dr * m).sin();
    dl += (0.019993 - 0.000101 * t) * (dr * 2.0 * m).sin() + 0.000290 * (dr * 3.0 * m).sin();
    let mut l = (l0 + dl) * dr;
    l -= PI * 2.0 * floor(l / (PI * 2.0));
    l
}

/// Solar arc index (0..11) at local midnight of `day_number`.
fn sun_arc(day_number: i64, time_zone: f64) -> i64 {
    floor(sun_longitude(day_number as f64 - 0.5 - time_zone / 24.0) / PI * 6.0) as i64
}

/// Julian day number (local civil day) of the k-th new moon.
fn new_moon_day(k: f64, time_zone: f64) -> i64 {
    floor(new_moon(k) + 0.5 + time_zone / 24.0) as i64
}

/// First day of lunar month 11 of the given solar year.
fn lunar_month_11(year: i32, time_zone: f64) -> i64 {
    let off = julian_day(31, 12, year) - 2415021;
    let k = floor(off as f64 / SYNODIC_MONTH);
    let mut nm = new_moon_day(k, time_zone);
    if sun_arc(nm, time_zone) >= MONTH11_SUN_LONGITUDE {
        nm = new_moon_day(k - 1.0, time_zone);
    }
    nm
}

/// Offset of the leap month (counted from month 11) in the lunar year
/// starting on `a11`, or `13` when there is none.
fn leap_month_offset(a11: i64, time_zone: f64) -> i64 {
    let k = floor((a11 as f64 - NEW_MOON_EPOCH) / SYNODIC_MONTH + 0.5);
    let mut i = 1_i64;
    let mut arc = sun_arc(new_moon_day(k + i as f64, time_zone), time_zone);
    let mut last = arc;
    loop {
        i += 1;
        arc = sun_arc(new_moon_day(k + i as f64, time_zone), time_zone);
        if arc == last || i >= 14 {
            break;
        }
        last = arc;
    }
    i - 1
}

/// Converts a Gregorian solar date into the Vietnamese lunar calendar.
pub fn solar_to_lunar(day: u32, month: u32, year: i32) -> LunarDate {
    let time_zone = TIME_ZONE;
    let day_number = julian_day(day, month, year);
    let k = floor((day_number as f64 - NEW_MOON_EPOCH) / SYNODIC_MONTH);
    let mut month_start = new_moon_day(k + 1.0, time_zone);
    if month_start > day_number {
        month_start = new_moon_day(k, time_zone);
    }
    let mut a11 = lunar_month_11(year, time_zone);
    let mut b11 = a11;
    let mut lunar_year;
    if a11 >= month_start {
        lunar_year = year;
        a11 = lunar_month_11(year - 1, time_zone);
    } else {
        lunar_year = year + 1;
        b11 = lunar_month_11(year + 1, time_zone);
    }
    let lunar_day = (day_number - month_start + 1) as u32;
    let diff = floor((month_start - a11) as f64 / 29.0) as i64;
    let mut leap = false;
    let mut lunar_month = diff + 11;
    if b11 - a11 > 365 {
        let leap_diff = leap_month_offset(a11, time_zone);
        if diff >= leap_diff {
            lunar_month = diff + 10;
            if diff == leap_diff {
                leap = true;
            }
        }
    }
    if lunar_month > 12 {
        lunar_month -= 12;
    }
    if lunar_month >= 11 && diff < 4 {
        lunar_year -= 1;
    }
    LunarDate {
        day: lunar_day,
        month: lunar_month as u32,
        year: lunar_year,
        leap,
    }
}

/// Converts a Vietnamese lunar date into a Gregorian solar date.
///
/// Returns `None` for an out-of-range day/month or for a leap month that did
/// not occur in that lunar year.
pub fn lunar_to_solar(day: u32, month: u32, year: i32, leap: bool) -> Option<(u32, u32, i32)> {
    if !(1..=30).contains(&day) || !(1..=12).contains(&month) {
        return None;
    }
    let time_zone = TIME_ZONE;
    let (a11, b11) = if month < 11 {
        (
            lunar_month_11(year - 1, time_zone),
            lunar_month_11(year, time_zone),
        )
    } else {
        (
            lunar_month_11(year, time_zone),
            lunar_month_11(year + 1, time_zone),
        )
    };
    let k = floor(0.5 + (a11 as f64 - NEW_MOON_EPOCH) / SYNODIC_MONTH);
    let mut off = i64::from(month) - 11;
    if off < 0 {
        off += 12;
    }
    if b11 - a11 > 365 {
        let leap_off = leap_month_offset(a11, time_zone);
        let mut leap_month = leap_off - 2;
        if leap_month < 0 {
            leap_month += 12;
        }
        if leap && i64::from(month) != leap_month {
            return None;
        }
        if leap || off >= leap_off {
            off += 1;
        }
    } else if leap {
        return None;
    }
    let month_start = new_moon_day(k + off as f64, time_zone);
    let (solar_day, solar_month, solar_year) =
        date_from_julian_day(month_start + i64::from(day) - 1);
    // A month has 29 or 30 days: reject the 30th of a short month, and any
    // leap combination the year did not actually have.
    let check = solar_to_lunar(solar_day, solar_month, solar_year);
    let expected = LunarDate {
        day,
        month,
        year,
        leap,
    };
    (check == expected).then_some((solar_day, solar_month, solar_year))
}

fn modulo(value: i64, modulus: i64) -> usize {
    value.rem_euclid(modulus) as usize
}

fn can_chi(stem: usize, branch: usize) -> String {
    format!("{} {}", CAN[stem], CHI[branch])
}

/// Can Chi (sexagenary cycle) name of a lunar year.
pub fn can_chi_year(year: i32) -> String {
    let offset = i64::from(year) - 4;
    can_chi(modulo(offset, 10), modulo(offset, 12))
}

/// Can Chi name of a lunar month in a lunar year.
pub fn can_chi_month(year: i32, month: u32) -> String {
    let year_stem = modulo(i64::from(year) - 4, 10) as i64;
    let stem = modulo(year_stem * 2 + i64::from(month) + 1, 10);
    let branch = modulo(i64::from(month) + 1, 12);
    can_chi(stem, branch)
}

/// Can Chi name of a solar day.
pub fn can_chi_day(day: u32, month: u32, year: i32) -> String {
    let jd = julian_day(day, month, year);
    can_chi(modulo(jd + 9, 10), modulo(jd + 1, 12))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days_in_month(year: i32, month: u32) -> u32 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
            _ => 28,
        }
    }

    #[test]
    fn converts_tet_dates() {
        for (day, month, year) in [
            (10, 2, 2024),
            (22, 1, 2023),
            (29, 1, 2025),
            (17, 2, 2026),
        ] {
            assert_eq!(
                solar_to_lunar(day, month, year),
                LunarDate {
                    day: 1,
                    month: 1,
                    year,
                    leap: false,
                },
                "Tết {year}"
            );
        }
    }

    #[test]
    fn converts_today_sample() {
        assert_eq!(
            solar_to_lunar(26, 12, 2026),
            LunarDate {
                day: 18,
                month: 11,
                year: 2026,
                leap: false,
            }
        );
        assert_eq!(
            solar_to_lunar(10, 2, 2024),
            LunarDate {
                day: 1,
                month: 1,
                year: 2024,
                leap: false,
            }
        );
    }

    #[test]
    fn handles_leap_months() {
        // 2023 had an intercalary second lunar month.
        assert_eq!(
            solar_to_lunar(22, 3, 2023),
            LunarDate {
                day: 1,
                month: 2,
                year: 2023,
                leap: true,
            }
        );
        assert_eq!(lunar_to_solar(1, 2, 2023, true), Some((22, 3, 2023)));
        assert_eq!(lunar_to_solar(1, 2, 2023, false), Some((20, 2, 2023)));
        assert_eq!(lunar_to_solar(1, 3, 2023, true), None);
        assert_eq!(lunar_to_solar(1, 2, 2024, true), None);
    }

    #[test]
    fn round_trips_solar_dates() {
        for year in 2020..=2027 {
            for month in 1..=12 {
                for day in 1..=days_in_month(year, month) {
                    let lunar = solar_to_lunar(day, month, year);
                    assert!(
                        lunar.day >= 1 && lunar.day <= 30,
                        "{day}/{month}/{year} -> {lunar:?}"
                    );
                    assert_eq!(
                        lunar_to_solar(lunar.day, lunar.month, lunar.year, lunar.leap),
                        Some((day, month, year)),
                        "{day}/{month}/{year} -> {lunar:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn names_can_chi() {
        assert_eq!(can_chi_year(2024), "Giáp Thìn");
        assert_eq!(can_chi_year(2026), "Bính Ngọ");
        assert_eq!(can_chi_month(2024, 1), "Bính Dần");
        assert_eq!(can_chi_month(2026, 11), "Canh Tý");
        assert_eq!(can_chi_day(10, 2, 2024), "Giáp Thìn");
        assert_eq!(can_chi_day(26, 12, 2026), "Giáp Tuất");
    }

    #[test]
    fn rejects_invalid_lunar_dates() {
        assert_eq!(lunar_to_solar(0, 1, 2024, false), None);
        assert_eq!(lunar_to_solar(31, 1, 2024, false), None);
        assert_eq!(lunar_to_solar(1, 13, 2024, false), None);
        // Lunar month 1 of 2024 started on 10 February and had 29 days.
        assert_eq!(lunar_to_solar(29, 1, 2024, false), Some((9, 3, 2024)));
        assert_eq!(lunar_to_solar(30, 1, 2024, false), None);
    }
}
