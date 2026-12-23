//! First-class axis `Scale` abstraction (`Category`, `Linear`, `Log`, `Time`),
//! controlled axis domains (`ScaleDomain`), `ReferenceLine`, and `ReferenceBand`.
//! Re-exports [`format_compact_number`], [`ValueFormatter`], [`format_timestamp_ms`],
//! [`parse_timestamp_ms`], and [`time_ticks`].

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::data::YAxisSide;
use crate::math::nice_ticks;

pub use super::format::{ValueFormatter, format_compact_number};
pub use super::time::{format_timestamp_ms, parse_timestamp_ms, time_ticks};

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
    #[must_use]
    pub const fn fixed(min: f64, max: f64) -> Self {
        Self {
            min: Some(min),
            max: Some(max),
        }
    }

    /// Sets an explicit lower bound while leaving the upper bound auto-fitted.
    #[must_use]
    pub const fn min(min: f64) -> Self {
        Self {
            min: Some(min),
            max: None,
        }
    }

    /// Sets an explicit upper bound while leaving the lower bound auto-fitted.
    #[must_use]
    pub const fn max(max: f64) -> Self {
        Self {
            min: None,
            max: Some(max),
        }
    }

    /// Returns `true` if either bound is explicitly specified.
    #[must_use]
    pub const fn is_constrained(&self) -> bool {
        self.min.is_some() || self.max.is_some()
    }

    /// Filters non-finite bounds to `None` and swaps `(min, max)` if both are finite and inverted.
    #[must_use]
    pub fn sanitize(self) -> Self {
        let mut min = self.min.filter(|v| v.is_finite());
        let mut max = self.max.filter(|v| v.is_finite());
        if let (Some(a), Some(b)) = (min, max)
            && a > b
        {
            min = Some(b);
            max = Some(a);
        }
        Self { min, max }
    }
}

/// X-axis scaling mode for Cartesian charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum XScaleKind {
    /// Evenly spaced categorical buckets (default).
    #[default]
    Category,
    /// Continuous numeric X-axis parsed from `DataPoint::label` (e.g. `"0"`, `"12.5"`).
    Linear,
    /// Continuous UTC timestamp X-axis parsed from `DataPoint::label` (Unix ms or ISO-8601).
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
    #[cfg_attr(feature = "serde", serde(default))]
    pub y_axis: YAxisSide,
}

impl ReferenceLine {
    pub fn new(value: f64) -> Self {
        Self {
            value,
            label: None,
            color: None,
            dashed: true,
            y_axis: YAxisSide::Left,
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

    /// Assigns this reference line to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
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
    #[cfg_attr(feature = "serde", serde(default))]
    pub y_axis: YAxisSide,
}

impl ReferenceBand {
    pub fn new(from: f64, to: f64) -> Self {
        Self {
            from,
            to,
            label: None,
            color: None,
            opacity: 0.14,
            y_axis: YAxisSide::Left,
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
        self.opacity = if opacity.is_finite() {
            opacity.clamp(0.02, 0.85)
        } else {
            0.14
        };
        self
    }

    /// Assigns this reference band to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }
}

/// Pure-Rust continuous or categorical axis scale mapping domain values to pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
    /// Returns the `(min, max)` numeric domain span of this scale (`(0.0, count - 1)` for `Category`).
    #[must_use]
    pub const fn domain(&self) -> (f64, f64) {
        match *self {
            Self::Category { count, .. } => (0.0, count.saturating_sub(1) as f64),
            Self::Linear {
                domain_min,
                domain_max,
                ..
            }
            | Self::Log {
                domain_min,
                domain_max,
                ..
            } => (domain_min, domain_max),
            Self::Time {
                domain_min_ms,
                domain_max_ms,
                ..
            } => (domain_min_ms, domain_max_ms),
        }
    }

    /// Returns the `(start, end)` pixel output range of this scale.
    #[must_use]
    pub const fn range(&self) -> (f64, f64) {
        match *self {
            Self::Category {
                range_start,
                range_end,
                ..
            }
            | Self::Linear {
                range_start,
                range_end,
                ..
            }
            | Self::Log {
                range_start,
                range_end,
                ..
            }
            | Self::Time {
                range_start,
                range_end,
                ..
            } => (range_start, range_end),
        }
    }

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
                let d_span = domain_max - domain_min;
                if d_span == 0.0 {
                    return range_start;
                }
                let t = if d_span.is_finite() {
                    (value - domain_min) / d_span
                } else {
                    let hd = domain_max * 0.5 - domain_min * 0.5;
                    if hd == 0.0 || !hd.is_finite() {
                        return range_start;
                    }
                    (value * 0.5 - domain_min * 0.5) / hd
                };
                range_start + t * (range_end - range_start)
            }
            Self::Log {
                base,
                domain_min,
                domain_max,
                range_start,
                range_end,
            } => {
                if value.is_nan() {
                    return f64::NAN;
                }
                let b = if base.is_finite() && base > 1.0 {
                    base
                } else {
                    10.0
                };
                let lo = if domain_min.is_finite() && domain_min > 0.0 {
                    domain_min
                } else {
                    1e-9
                };
                let hi = if domain_max.is_finite() && domain_max > lo {
                    domain_max
                } else {
                    lo * b
                };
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
                let lo = if domain_min.is_finite() && domain_min > 0.0 {
                    domain_min
                } else {
                    1e-9
                };
                let hi = if domain_max.is_finite() && domain_max > lo {
                    domain_max
                } else {
                    lo * b
                };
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
                let eps = (domain_max - domain_min).abs() * 1e-6;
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

/// Computes clean logarithmic ticks (`base^k`) spanning `[min, max]` using overflow-safe `i64`
/// exponent arithmetic clamped to `i32` before `powi`.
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
    let raw_lo = lo.log(b).floor();
    let raw_hi = hi.log(b).ceil();
    let exp_lo = (if raw_lo.is_finite() { raw_lo } else { 0.0 })
        .clamp(i32::MIN as f64, i32::MAX as f64) as i64;
    let exp_hi = (if raw_hi.is_finite() {
        raw_hi
    } else {
        (exp_lo.saturating_add(1)) as f64
    })
    .clamp(i32::MIN as f64, i32::MAX as f64) as i64;

    let mut out = Vec::new();
    let max_steps: i64 = 24;
    let span = exp_hi.saturating_sub(exp_lo).max(1);
    let step = if span > max_steps {
        span.saturating_add(max_steps - 1) / max_steps
    } else {
        1
    };
    let mut e = exp_lo;
    while e <= exp_hi && out.len() <= max_steps as usize + 2 {
        let clamped_e = e.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let v = b.powi(clamped_e);
        if v.is_finite() {
            out.push(v);
        }
        match e.checked_add(step) {
            Some(next) if next > e => e = next,
            _ => break,
        }
    }
    if out.len() < 2 {
        let next_e = exp_lo
            .saturating_add(1)
            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let v = b.powi(next_e);
        if v.is_finite() {
            out.push(v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_domain_sanitize_filters_non_finite_and_swaps_inverted() {
        assert_eq!(
            ScaleDomain::fixed(100.0, 20.0).sanitize(),
            ScaleDomain::fixed(20.0, 100.0)
        );
        assert_eq!(
            ScaleDomain::fixed(f64::NAN, 50.0).sanitize(),
            ScaleDomain {
                min: None,
                max: Some(50.0)
            }
        );
    }

    #[test]
    fn linear_and_log_scales_round_trip_and_sub_decade_log() {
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

        // Sub-decade log domain must preserve exact domain_max instead of expanding to lo * base.
        let sub_log = Scale::Log {
            base: 10.0,
            domain_min: 2.0,
            domain_max: 8.0,
            range_start: 100.0,
            range_end: 0.0,
        };
        assert!((sub_log.map(8.0) - 0.0).abs() < 1e-6);
        assert!((sub_log.invert(0.0) - 8.0).abs() < 1e-6);
    }

    #[test]
    fn reference_line_and_band_support_y_axis() {
        let rl = ReferenceLine::new(50.0).with_y_axis(YAxisSide::Right);
        let rb = ReferenceBand::new(10.0, 40.0).with_y_axis(YAxisSide::Right);
        assert_eq!(rl.y_axis, YAxisSide::Right);
        assert_eq!(rb.y_axis, YAxisSide::Right);
    }
}
