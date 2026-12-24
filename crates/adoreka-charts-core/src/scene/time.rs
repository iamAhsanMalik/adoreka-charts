//! Pure-Rust UTC timestamp parsing, civil calendar formatting, and time-axis tick generation.
//! Zero external dependencies; guards UTF-8 input safely with strict ASCII slicing and validation.

#[inline]
const fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[inline]
const fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[inline]
fn parse_ascii_digits(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut acc: u32 = 0;
    for &b in bytes {
        acc = acc.checked_mul(10)?.checked_add((b - b'0') as u32)?;
    }
    Some(acc)
}

/// Computes clean UTC timestamp ticks in milliseconds covering `[min_ms, max_ms]`.
/// Supports sub-second spans down to `1 ms` and multi-decade/century spans up to `100 years`.
pub fn time_ticks(min_ms: f64, max_ms: f64, target_count: usize) -> Vec<f64> {
    if !min_ms.is_finite() || !max_ms.is_finite() {
        return Vec::new();
    }
    if max_ms <= min_ms {
        return vec![min_ms];
    }
    const YEAR_MS: f64 = 31_536_000_000.0;
    const STEPS_MS: &[f64] = &[
        1.0,
        5.0,
        10.0,
        50.0,
        100.0,
        250.0,
        500.0,
        1_000.0,
        5_000.0,
        15_000.0,
        60_000.0,
        300_000.0,
        900_000.0,
        3_600_000.0,
        21_600_000.0,
        86_400_000.0,
        604_800_000.0,
        2_592_000_000.0,
        YEAR_MS,
        YEAR_MS * 2.0,
        YEAR_MS * 5.0,
        YEAR_MS * 10.0,
        YEAR_MS * 25.0,
        YEAR_MS * 50.0,
        YEAR_MS * 100.0,
    ];
    let count = target_count.max(2);
    let ideal = (max_ms / count as f64) - (min_ms / count as f64);
    let step = STEPS_MS
        .iter()
        .copied()
        .find(|&s| s >= ideal)
        .unwrap_or_else(|| {
            let years = (ideal / YEAR_MS).ceil().max(100.0);
            years * YEAR_MS
        });
    let start = (min_ms / step).ceil() * step;
    let mut out = Vec::new();
    let mut cur = start;
    while cur <= max_ms + 0.5 && out.len() < 64 {
        out.push(cur);
        let next = cur + step;
        if !next.is_finite() || next <= cur {
            break;
        }
        cur = next;
    }
    if out.is_empty() {
        out.push(min_ms);
        out.push(max_ms);
    }
    out
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn ymd_hms_to_unix_ms(
    year: i64,
    month: u32,
    day: u32,
    hour: i64,
    min: i64,
    sec: i64,
    frac_ms: f64,
    tz_offset_secs: i64,
) -> f64 {
    // Howard Hinnant days-from-civil algorithm
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let total_secs = days * 86_400 + hour * 3_600 + min * 60 + sec - tz_offset_secs;
    (total_secs as f64) * 1000.0 + frac_ms
}

/// Parses a UTC timestamp label into Unix milliseconds.
///
/// Accepts ASCII ISO-8601 strings:
/// - Year: `"YYYY"` (`1000..=9999` → `YYYY-01-01T00:00:00Z`)
/// - Year-month: `"YYYY-MM"` (`YYYY-MM-01T00:00:00Z`)
/// - Compact date: `"YYYYMMDD"` (`YYYY-MM-DDT00:00:00Z`)
/// - Full date/datetime: `"YYYY-MM-DD"`, `"YYYY-MM-DD HH:MM"`, `"YYYY-MM-DDTHH:MM:SSZ"`,
///   optional fractional seconds (1–9 digits), and optional timezone offsets (`±HH:MM` / `±HHMM`)
/// - Unambiguous numeric Unix milliseconds (`|ms| >= 1e11`, e.g. `"1768435200000"`) so bare
///   years (`"2024"`), compact dates (`"20260101"`), or small integers (`"42"`) are never
///   misinterpreted as 1970 milliseconds.
///
/// Rejects non-ASCII input safely (never panics on UTF-8 boundaries), impossible calendar dates,
/// out-of-range clock/offset fields, and trailing garbage.
pub fn parse_timestamp_ms(label: &str) -> Option<f64> {
    let trimmed = label.trim();
    if !trimmed.is_ascii() || trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();

    // Check compact ISO calendar forms before numeric fallback so "2024" and "20260101"
    // are never misread as 1970 milliseconds.
    if bytes.len() == 4
        && let Some(year) = parse_ascii_digits(bytes)
        && (1000..=9999).contains(&year)
    {
        return Some(ymd_hms_to_unix_ms(year as i64, 1, 1, 0, 0, 0, 0.0, 0));
    }
    if bytes.len() == 7
        && bytes[4] == b'-'
        && let Some(year) = parse_ascii_digits(&bytes[0..4])
        && let Some(month) = parse_ascii_digits(&bytes[5..7])
        && (1000..=9999).contains(&year)
        && (1..=12).contains(&month)
    {
        return Some(ymd_hms_to_unix_ms(year as i64, month, 1, 0, 0, 0, 0.0, 0));
    }
    if bytes.len() == 8
        && bytes.iter().all(|b| b.is_ascii_digit())
        && let Some(year) = parse_ascii_digits(&bytes[0..4])
        && let Some(month) = parse_ascii_digits(&bytes[4..6])
        && let Some(day) = parse_ascii_digits(&bytes[6..8])
        && (1000..=9999).contains(&year)
    {
        let max_day = days_in_month(year as i64, month);
        if max_day > 0 && day >= 1 && day <= max_day {
            return Some(ymd_hms_to_unix_ms(year as i64, month, day, 0, 0, 0, 0.0, 0));
        }
        return None;
    }

    if trimmed.len() >= 10 && bytes[4] == b'-' && bytes[7] == b'-' {
        // Parse full ISO-8601 date/datetime below.
    } else if let Ok(num) = trimmed.parse::<f64>()
        && num.is_finite()
        && num.abs() >= 1e11
        && num.abs() <= 8.64e15
    {
        return Some(num);
    } else {
        return None;
    }

    let year = parse_ascii_digits(&bytes[0..4])? as i64;
    let month = parse_ascii_digits(&bytes[5..7])?;
    let day = parse_ascii_digits(&bytes[8..10])?;
    let max_day = days_in_month(year, month);
    if max_day == 0 || day < 1 || day > max_day {
        return None;
    }

    let mut pos = 10;
    let mut hour: i64 = 0;
    let mut min: i64 = 0;
    let mut sec: i64 = 0;
    let mut frac_ms: f64 = 0.0;
    let mut tz_offset_secs: i64 = 0;

    if pos < bytes.len() {
        if bytes[pos] != b'T' && bytes[pos] != b't' && bytes[pos] != b' ' {
            return None;
        }
        pos += 1;
        if pos + 5 > bytes.len() || bytes[pos + 2] != b':' {
            return None;
        }
        hour = parse_ascii_digits(&bytes[pos..pos + 2])? as i64;
        min = parse_ascii_digits(&bytes[pos + 3..pos + 5])? as i64;
        pos += 5;

        if pos < bytes.len() && bytes[pos] == b':' {
            pos += 1;
            if pos + 2 > bytes.len() {
                return None;
            }
            sec = parse_ascii_digits(&bytes[pos..pos + 2])? as i64;
            pos += 2;
        }

        if hour > 23 || min > 59 || sec > 59 {
            return None;
        }

        if pos < bytes.len() && bytes[pos] == b'.' {
            pos += 1;
            let frac_start = pos;
            while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                pos += 1;
            }
            let frac_len = pos - frac_start;
            if frac_len == 0 || frac_len > 9 {
                return None;
            }
            let mut nanos = parse_ascii_digits(&bytes[frac_start..pos])? as u64;
            for _ in frac_len..9 {
                nanos *= 10;
            }
            frac_ms = (nanos as f64) / 1_000_000.0;
        }

        if pos < bytes.len() {
            match bytes[pos] {
                b'Z' | b'z' => {
                    pos += 1;
                }
                b'+' | b'-' => {
                    let sign: i64 = if bytes[pos] == b'+' { 1 } else { -1 };
                    pos += 1;
                    let (tz_h, tz_m) = if pos + 5 <= bytes.len() && bytes[pos + 2] == b':' {
                        let h = parse_ascii_digits(&bytes[pos..pos + 2])? as i64;
                        let m = parse_ascii_digits(&bytes[pos + 3..pos + 5])? as i64;
                        pos += 5;
                        (h, m)
                    } else if pos + 4 <= bytes.len() {
                        let h = parse_ascii_digits(&bytes[pos..pos + 2])? as i64;
                        let m = parse_ascii_digits(&bytes[pos + 2..pos + 4])? as i64;
                        pos += 4;
                        (h, m)
                    } else {
                        return None;
                    };
                    if tz_h > 23 || tz_m > 59 {
                        return None;
                    }
                    tz_offset_secs = sign * (tz_h * 3_600 + tz_m * 60);
                }
                _ => return None,
            }
        }
    }

    if pos != bytes.len() {
        return None;
    }

    Some(ymd_hms_to_unix_ms(
        year,
        month,
        day,
        hour,
        min,
        sec,
        frac_ms,
        tz_offset_secs,
    ))
}

/// Formats a UTC Unix timestamp in milliseconds concisely based on the visible time span.
/// Pure-Rust civil calendar conversion (zero external dependencies).
pub fn format_timestamp_ms(ms: f64, span_ms: f64) -> String {
    // Guard non-finite timestamps and extreme finite magnitudes outside proleptic calendar bounds.
    if !ms.is_finite() || ms.abs() > 8.64e15 {
        return "—".to_string();
    }
    let span_ms = if span_ms.is_finite() {
        span_ms.max(0.0)
    } else {
        86_400_000.0 * 365.0
    };
    let mut total_secs = (ms / 1000.0).floor() as i64;
    let mut ms_part = ms.rem_euclid(1000.0).floor() as i64;
    if ms_part >= 1000 {
        ms_part -= 1000;
        total_secs = total_secs.saturating_add(1);
    } else if ms_part < 0 {
        ms_part += 1000;
        total_secs = total_secs.saturating_sub(1);
    }
    let days = total_secs.div_euclid(86_400);
    let sod = total_secs.rem_euclid(86_400);
    let hour = sod / 3_600;
    let min = (sod % 3_600) / 60;
    let sec = sod % 60;

    // Howard Hinnant civil-from-days algorithm (UTC proleptic Gregorian)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mon = MONTHS[(m as usize).saturating_sub(1).min(11)];

    if span_ms < 5_000.0 {
        format!("{hour:02}:{min:02}:{sec:02}.{ms_part:03}")
    } else if span_ms < 3_600_000.0 {
        format!("{hour:02}:{min:02}:{sec:02}")
    } else if span_ms < 86_400_000.0 * 2.0 {
        format!("{hour:02}:{min:02}")
    } else if span_ms < 86_400_000.0 * 365.0 {
        format!("{mon} {d:02}")
    } else {
        format!("{mon} {y}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_parsing_valid_dates_fractions_and_timezones() {
        let jan15 = parse_timestamp_ms("2026-01-15").unwrap();
        assert_eq!(jan15, 1_768_435_200_000.0);
        let jan15_time = parse_timestamp_ms("2026-01-15T14:30:00Z").unwrap();
        assert_eq!(jan15_time, jan15 + (14.0 * 3600.0 + 30.0 * 60.0) * 1000.0);

        let with_frac = parse_timestamp_ms("2026-01-15T14:30:00.25Z").unwrap();
        assert_eq!(with_frac, jan15_time + 250.0);

        let with_millis = parse_timestamp_ms("2026-01-15T14:30:00.007Z").unwrap();
        assert_eq!(with_millis, jan15_time + 7.0);

        let plus_offset = parse_timestamp_ms("2026-01-15T20:00:00+05:30").unwrap();
        assert_eq!(plus_offset, jan15_time);

        let minus_compact = parse_timestamp_ms("2026-01-15T10:30:00-0400").unwrap();
        assert_eq!(minus_compact, jan15_time);

        // Valid leap day.
        assert!(parse_timestamp_ms("2024-02-29").is_some());
        assert!(parse_timestamp_ms("2000-02-29").is_some());

        // Year, year-month, compact YYYYMMDD, and unambiguous Unix ms.
        assert_eq!(
            parse_timestamp_ms("2024"),
            parse_timestamp_ms("2024-01-01T00:00:00Z")
        );
        assert_eq!(
            parse_timestamp_ms("2024-03"),
            parse_timestamp_ms("2024-03-01T00:00:00Z")
        );
        assert_eq!(
            parse_timestamp_ms("20260101"),
            parse_timestamp_ms("2026-01-01T00:00:00Z")
        );
        assert_eq!(
            parse_timestamp_ms("1768435200000"),
            Some(1_768_435_200_000.0)
        );
        // Reject impossible compact date and ambiguous small integers / Unix seconds.
        assert_eq!(parse_timestamp_ms("20260231"), None);
        assert_eq!(parse_timestamp_ms("42"), None);
        assert_eq!(parse_timestamp_ms("1768435200"), None);
    }

    #[test]
    fn iso_parsing_rejects_utf8_impossible_dates_and_garbage() {
        // Must never panic on multi-byte UTF-8 input.
        assert_eq!(parse_timestamp_ms("éééé-01-01"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15🚀"), None);
        assert_eq!(parse_timestamp_ms("日本語のラベルです"), None);

        // Impossible dates & times.
        assert_eq!(parse_timestamp_ms("2026-02-31"), None);
        assert_eq!(parse_timestamp_ms("2026-02-29"), None);
        assert_eq!(parse_timestamp_ms("1900-02-29"), None);
        assert_eq!(parse_timestamp_ms("2026-04-31"), None);
        assert_eq!(parse_timestamp_ms("2026-13-01"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T25:00:00Z"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T12:60:00Z"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T12:00:60Z"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T12:00:00+24:00"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T12:00:00+05:60"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T12:00:00Zgarbage"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15garbage"), None);
        assert_eq!(parse_timestamp_ms("2026-01-15T12:00:00."), None);
    }

    #[test]
    fn time_ticks_and_formatting_cover_subsecond_and_century_spans() {
        let jan15 = parse_timestamp_ms("2026-01-15").unwrap();
        assert_eq!(format_timestamp_ms(jan15, 86_400_000.0 * 30.0), "Jan 15");
        assert_eq!(format_timestamp_ms(jan15, 86_400_000.0 * 400.0), "Jan 2026");
        assert_eq!(format_timestamp_ms(jan15 + 123.0, 2_000.0), "00:00:00.123");

        let sub_ticks = time_ticks(0.0, 800.0, 4);
        assert!(sub_ticks.len() >= 3 && sub_ticks.len() <= 10);

        let year_ms = 31_536_000_000.0;
        let century_ticks = time_ticks(0.0, year_ms * 100.0, 5);
        assert!(century_ticks.len() >= 3 && century_ticks.len() <= 10);
    }
}
