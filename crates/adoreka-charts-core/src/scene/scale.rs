//! First-class axis `Scale` abstraction (`Category`, `Linear`, `Log`, `Time`),
//! controlled axis domains (`ScaleDomain`), custom `ValueFormatter` callbacks,
//! unified `format_compact_number` (`k`/`M`/`B`/`T`), `ReferenceLine`, and `ReferenceBand`.

use std::fmt;
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::data::format_number;
use crate::math::nice_ticks;

/// Compact human-readable number formatter with `k`, `M`, `B`, `T` suffixes, rounding-boundary
/// promotion (`999_999 -> "1.0M"`), `-0.0` normalization, and small-decimal preservation
/// (`0.001 -> "0.001"`). Delegates sub-million values to [`format_number`] as a single source
/// of truth.
pub fn format_compact_number(val: f64) -> String {
    if !val.is_finite() {
        return "0".to_string();
    }
    let abs = val.abs();
    if abs >= 999_950_000_000.0 {
        format!("{:.1}T", val / 1e12)
    } else if abs >= 999_950_000.0 {
        format!("{:.1}B", val / 1e9)
    } else if abs >= 999_950.0 {
        format!("{:.1}M", val / 1e6)
    } else {
        format_number(val)
    }
}

/// Optional explicit domain bounds for an axis (`min` and/or `max`).
/// Leave either bound `None` to auto-fit from the dataset.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ScaleDomain {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl ScaleDomain {
    /// Auto-fit both minimum and maximum from the data.
    pub const fn auto() -> Self {
        Self {
            min: None,
            max: None,
        }
    }

    /// Explicit `[min, max]` domain bounds (enforced exactly without tick expansion,
    /// with plot-box clipping enabled for controlled zoom).
    pub const fn fixed(min: f64, max: f64) -> Self {
        Self {
            min: Some(min),
            max: Some(max),
        }
    }

    /// Returns `true` if either bound is explicitly specified.
    pub const fn is_constrained(&self) -> bool {
        self.min.is_some() || self.max.is_some()
    }
}

/// X-axis scaling mode for Cartesian charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum XScaleKind {
    /// Evenly spaced categorical buckets (default).
    #[default]
    Category,
    /// Continuous numeric X-axis parsed from `DataPoint::label` (e.g. `"0"`, `"12.5"`).
    Linear,
    /// Continuous UTC timestamp X-axis parsed from `DataPoint::label` (Unix ms or ISO-8601
    /// `"YYYY-MM-DD"` / `"YYYY-MM-DDTHH:MM:SSZ"`).
    Time,
}

/// Y-axis scaling mode for Cartesian charts.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum YScaleKind {
    #[default]
    Linear,
    /// Base-N logarithmic scale (e.g. `base = 10.0`). Non-positive values are safely clamped.
    Log { base: f64 },
}

impl YScaleKind {
    /// Convenience constructor for a base-10 logarithmic scale.
    pub const fn log10() -> Self {
        Self::Log { base: 10.0 }
    }
}

/// Horizontal threshold / target reference line drawn across the Cartesian plot area.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ReferenceLine {
    pub value: f64,
    pub label: Option<String>,
    pub color: Option<String>,
    pub dashed: bool,
}

impl ReferenceLine {
    pub fn new(value: f64) -> Self {
        Self {
            value,
            label: None,
            color: None,
            dashed: true,
        }
    }

    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    #[must_use]
    pub fn solid(mut self) -> Self {
        self.dashed = false;
        self
    }
}

/// Shaded horizontal target zone drawn between `from` and `to` on the Y-axis.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ReferenceBand {
    pub from: f64,
    pub to: f64,
    pub label: Option<String>,
    pub color: Option<String>,
    pub opacity: f64,
}

impl ReferenceBand {
    pub fn new(from: f64, to: f64) -> Self {
        Self {
            from,
            to,
            label: None,
            color: None,
            opacity: 0.14,
        }
    }

    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    #[must_use]
    pub fn with_opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity.clamp(0.02, 0.85);
        self
    }
}

/// Custom value formatter callback (`Fn(f64) -> String`) for locale-aware numbers, currencies,
/// units, or percentages. Uses `Arc` pointer equality so `SceneConfig` and Dioxus `ReadSignal`
/// remain `Clone + PartialEq`.
#[derive(Clone)]
pub struct ValueFormatter(Arc<dyn Fn(f64) -> String + Send + Sync>);

impl ValueFormatter {
    /// Creates a new custom numeric formatter callback.
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(f64) -> String + Send + Sync + 'static,
    {
        Self(Arc::new(f))
    }

    /// Formats a numeric value using the wrapped callback.
    #[inline]
    pub fn format(&self, value: f64) -> String {
        (self.0)(value)
    }
}

impl fmt::Debug for ValueFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ValueFormatter(<fn>)")
    }
}

impl PartialEq for ValueFormatter {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Pure-Rust continuous or categorical axis scale mapping domain values to pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Scale {
    Category {
        count: usize,
        range_start: f64,
        range_end: f64,
        padded: bool,
    },
    Linear {
        domain_min: f64,
        domain_max: f64,
        range_start: f64,
        range_end: f64,
    },
    Log {
        base: f64,
        domain_min: f64,
        domain_max: f64,
        range_start: f64,
        range_end: f64,
    },
    Time {
        domain_min_ms: f64,
        domain_max_ms: f64,
        range_start: f64,
        range_end: f64,
    },
}

impl Scale {
    /// Maps a domain value (or category index) into pixel range coordinates.
    pub fn map(&self, value: f64) -> f64 {
        match *self {
            Self::Category {
                count,
                range_start,
                range_end,
                padded,
            } => {
                if count == 0 {
                    return range_start;
                }
                let span = range_end - range_start;
                if padded {
                    let step = span / count as f64;
                    range_start + (value + 0.5) * step
                } else if count == 1 {
                    range_start + span * 0.5
                } else {
                    range_start + (value / (count - 1) as f64) * span
                }
            }
            Self::Linear {
                domain_min,
                domain_max,
                range_start,
                range_end,
            } => {
                let d_span = (domain_max - domain_min).max(1e-12);
                let t = (value - domain_min) / d_span;
                range_start + t * (range_end - range_start)
            }
            Self::Log {
                base,
                domain_min,
                domain_max,
                range_start,
                range_end,
            } => {
                let b = if base.is_finite() && base > 1.0 {
                    base
                } else {
                    10.0
                };
                let lo = domain_min.max(1e-9);
                let hi = domain_max.max(lo * b);
                let safe_v = value.max(lo);
                let log_lo = lo.log(b);
                let log_hi = hi.log(b);
                let denom = (log_hi - log_lo).max(1e-12);
                let t = (safe_v.log(b) - log_lo) / denom;
                range_start + t * (range_end - range_start)
            }
            Self::Time {
                domain_min_ms,
                domain_max_ms,
                range_start,
                range_end,
            } => {
                let d_span = (domain_max_ms - domain_min_ms).max(1.0);
                let t = (value - domain_min_ms) / d_span;
                range_start + t * (range_end - range_start)
            }
        }
    }

    /// Inverse mapping from pixel coordinate back to domain space.
    pub fn invert(&self, px: f64) -> f64 {
        match *self {
            Self::Category {
                count,
                range_start,
                range_end,
                padded,
            } => {
                if count == 0 {
                    return 0.0;
                }
                let span = range_end - range_start;
                if span.abs() <= 1e-12 {
                    return 0.0;
                }
                let t = (px - range_start) / span;
                if padded {
                    (t * count as f64 - 0.5).clamp(0.0, (count - 1) as f64)
                } else if count == 1 {
                    0.0
                } else {
                    (t * (count - 1) as f64).clamp(0.0, (count - 1) as f64)
                }
            }
            Self::Linear {
                domain_min,
                domain_max,
                range_start,
                range_end,
            } => {
                let r_span = range_end - range_start;
                if r_span.abs() <= 1e-12 {
                    return domain_min;
                }
                let t = (px - range_start) / r_span;
                domain_min + t * (domain_max - domain_min)
            }
            Self::Log {
                base,
                domain_min,
                domain_max,
                range_start,
                range_end,
            } => {
                let b = if base.is_finite() && base > 1.0 {
                    base
                } else {
                    10.0
                };
                let lo = domain_min.max(1e-9);
                let hi = domain_max.max(lo * b);
                let r_span = range_end - range_start;
                if r_span.abs() <= 1e-12 {
                    return lo;
                }
                let t = (px - range_start) / r_span;
                let log_lo = lo.log(b);
                let log_hi = hi.log(b);
                b.powf(log_lo + t * (log_hi - log_lo))
            }
            Self::Time {
                domain_min_ms,
                domain_max_ms,
                range_start,
                range_end,
            } => {
                let r_span = range_end - range_start;
                if r_span.abs() <= 1e-12 {
                    return domain_min_ms;
                }
                let t = (px - range_start) / r_span;
                domain_min_ms + t * (domain_max_ms - domain_min_ms)
            }
        }
    }

    /// Generates human-readable tick positions in domain space.
    pub fn ticks(&self, target_count: usize) -> Vec<f64> {
        let count = target_count.max(2);
        match *self {
            Self::Category { count: n, .. } => {
                if n == 0 {
                    return Vec::new();
                }
                let step = if n > count { n.div_ceil(count) } else { 1 };
                (0..n).step_by(step).map(|i| i as f64).collect()
            }
            Self::Linear {
                domain_min,
                domain_max,
                ..
            } => nice_ticks(domain_min, domain_max, count),
            Self::Log {
                base,
                domain_min,
                domain_max,
                ..
            } => log_ticks(domain_min, domain_max, base),
            Self::Time {
                domain_min_ms,
                domain_max_ms,
                ..
            } => time_ticks(domain_min_ms, domain_max_ms, count),
        }
    }

    /// Generates ticks filtered strictly within `[domain_min, domain_max]` (for fixed domains).
    pub fn ticks_in_domain(&self, target_count: usize) -> Vec<f64> {
        let raw = self.ticks(target_count);
        match *self {
            Self::Linear {
                domain_min,
                domain_max,
                ..
            }
            | Self::Log {
                domain_min,
                domain_max,
                ..
            } => {
                let eps = (domain_max - domain_min).abs() * 1e-6 + 1e-9;
                let mut filtered: Vec<f64> = raw
                    .into_iter()
                    .filter(|&v| v >= domain_min - eps && v <= domain_max + eps)
                    .collect();
                if filtered.len() < 2 {
                    filtered = vec![domain_min, domain_max];
                }
                filtered
            }
            Self::Time {
                domain_min_ms,
                domain_max_ms,
                ..
            } => {
                let mut filtered: Vec<f64> = raw
                    .into_iter()
                    .filter(|&v| v >= domain_min_ms - 1.0 && v <= domain_max_ms + 1.0)
                    .collect();
                if filtered.len() < 2 {
                    filtered = vec![domain_min_ms, domain_max_ms];
                }
                filtered
            }
            Self::Category { .. } => raw,
        }
    }
}

/// Computes clean logarithmic ticks (`base^k`) spanning `[min, max]`.
pub fn log_ticks(min: f64, max: f64, base: f64) -> Vec<f64> {
    let b = if base.is_finite() && base > 1.0 {
        base
    } else {
        10.0
    };
    let lo = if min.is_finite() && min > 0.0 {
        min
    } else {
        1.0
    };
    let hi = if max.is_finite() && max > lo {
        max
    } else {
        lo * b
    };
    let exp_lo = lo.log(b).floor() as i32;
    let exp_hi = hi.log(b).ceil() as i32;
    let mut out = Vec::new();
    let max_steps = 24;
    let span = (exp_hi - exp_lo).max(1);
    let step = if span > max_steps {
        (span + max_steps - 1) / max_steps
    } else {
        1
    };
    let mut e = exp_lo;
    while e <= exp_hi {
        let v = b.powi(e);
        if v.is_finite() {
            out.push(v);
        }
        e += step;
    }
    if out.len() < 2 {
        out.push(b.powi(exp_lo + 1));
    }
    out
}

/// Computes clean UTC timestamp ticks in milliseconds covering `[min_ms, max_ms]`.
pub fn time_ticks(min_ms: f64, max_ms: f64, target_count: usize) -> Vec<f64> {
    if !min_ms.is_finite() || !max_ms.is_finite() || max_ms <= min_ms {
        return vec![min_ms];
    }
    const STEPS_MS: &[f64] = &[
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
        31_536_000_000.0,
    ];
    let ideal = (max_ms - min_ms) / target_count.max(2) as f64;
    let step = STEPS_MS
        .iter()
        .copied()
        .find(|&s| s >= ideal)
        .unwrap_or(31_536_000_000.0);
    let start = (min_ms / step).ceil() * step;
    let mut out = Vec::new();
    let mut cur = start;
    while cur <= max_ms + 1.0 && out.len() < 64 {
        out.push(cur);
        cur += step;
    }
    if out.is_empty() {
        out.push(min_ms);
        out.push(max_ms);
    }
    out
}

/// Parses a UTC timestamp label into Unix milliseconds.
/// Accepts numeric Unix ms (`"1768435200000"`) or ISO-8601 UTC strings (`"2026-01-15"`,
/// `"2026-01-15T14:30:00Z"`, `"2026-01-15 14:30"`).
pub fn parse_timestamp_ms(label: &str) -> Option<f64> {
    let trimmed = label.trim();
    if let Ok(num) = trimmed.parse::<f64>()
        && num.is_finite()
    {
        return Some(num);
    }
    // Parse YYYY-MM-DD[T| ]HH:MM[:SS]
    if trimmed.len() < 10 {
        return None;
    }
    let bytes = trimmed.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = trimmed[0..4].parse().ok()?;
    let month: u32 = trimmed[5..7].parse().ok()?;
    let day: u32 = trimmed[8..10].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut hour: i64 = 0;
    let mut min: i64 = 0;
    let mut sec: i64 = 0;
    if trimmed.len() >= 16 && (bytes[10] == b'T' || bytes[10] == b' ') && bytes[13] == b':' {
        hour = trimmed[11..13].parse().ok()?;
        min = trimmed[14..16].parse().ok()?;
        if trimmed.len() >= 19 && bytes[16] == b':' {
            sec = trimmed[17..19].parse().ok()?;
        }
    }
    // Howard Hinnant days-from-civil algorithm
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let total_secs = days * 86_400 + hour * 3_600 + min * 60 + sec;
    Some((total_secs as f64) * 1000.0)
}

/// Formats a UTC Unix timestamp in milliseconds concisely based on the visible time span.
/// Pure-Rust civil calendar conversion (zero external dependencies).
pub fn format_timestamp_ms(ms: f64, span_ms: f64) -> String {
    if !ms.is_finite() {
        return "—".to_string();
    }
    let total_secs = (ms / 1000.0).floor() as i64;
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

    if span_ms < 3_600_000.0 {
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
    fn compact_number_handles_boundaries_small_decimals_b_and_t() {
        assert_eq!(format_compact_number(0.0), "0");
        assert_eq!(format_compact_number(-0.0), "0");
        assert_eq!(format_compact_number(0.001), "0.001");
        assert_eq!(format_compact_number(1_500.0), "1500");
        assert_eq!(format_compact_number(15_000.0), "15.0k");
        assert_eq!(format_compact_number(999_999.0), "1.0M");
        assert_eq!(format_compact_number(2_500_000.0), "2.5M");
        assert_eq!(format_compact_number(999_950_000.0), "1.0B");
        assert_eq!(format_compact_number(1_000_000_000.0), "1.0B");
        assert_eq!(format_compact_number(3_400_000_000_000.0), "3.4T");
    }

    #[test]
    fn linear_and_log_scales_round_trip() {
        let lin = Scale::Linear {
            domain_min: 0.0,
            domain_max: 100.0,
            range_start: 200.0,
            range_end: 0.0,
        };
        assert!((lin.map(50.0) - 100.0).abs() < 1e-6);
        assert!((lin.invert(100.0) - 50.0).abs() < 1e-6);

        let log = Scale::Log {
            base: 10.0,
            domain_min: 1.0,
            domain_max: 1000.0,
            range_start: 300.0,
            range_end: 0.0,
        };
        assert!((log.map(10.0) - 200.0).abs() < 1e-6);
        assert!((log.map(100.0) - 100.0).abs() < 1e-6);
        assert!((log.invert(100.0) - 100.0).abs() < 1e-4);
        assert_eq!(log.ticks(4), vec![1.0, 10.0, 100.0, 1000.0]);
    }

    #[test]
    fn time_scale_iso_parsing_and_utc_formatter() {
        let jan15 = parse_timestamp_ms("2026-01-15").unwrap();
        assert_eq!(jan15, 1_768_435_200_000.0);
        let jan15_time = parse_timestamp_ms("2026-01-15T14:30:00Z").unwrap();
        assert_eq!(jan15_time, jan15 + (14.0 * 3600.0 + 30.0 * 60.0) * 1000.0);
        assert_eq!(format_timestamp_ms(jan15, 86_400_000.0 * 30.0), "Jan 15");
        assert_eq!(format_timestamp_ms(jan15, 86_400_000.0 * 400.0), "Jan 2026");
        let ticks = time_ticks(jan15, jan15 + 86_400_000.0 * 7.0, 4);
        assert!(ticks.len() >= 2);
    }
}
