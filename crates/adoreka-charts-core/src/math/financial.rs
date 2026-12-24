//! Pure-Rust financial series transforms and technical indicator helpers.
//!
//! All functions follow the crate's invalid-input contract: non-finite values (`NaN`,
//! `±Infinity`), `period == 0`, and extreme finite magnitudes (e.g. `±1e308`) never panic
//! or overflow intermediate sums.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::data::{Candle, ChartSeries, DataPoint};

/// Upper, middle (SMA), and lower Bollinger Band values aligned 1:1 with the input slice.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BollingerBands {
    /// Upper band (`middle + std_dev_mult * std_dev`), `NaN` during warmup or non-finite windows.
    pub upper: Vec<f64>,
    /// Middle band (simple moving average), `NaN` during warmup or non-finite windows.
    pub middle: Vec<f64>,
    /// Lower band (`middle - std_dev_mult * std_dev`), `NaN` during warmup or non-finite windows.
    pub lower: Vec<f64>,
}

/// Computes an overflow-safe arithmetic mean over `window`, returning `None` if any element
/// is non-finite or `window` is empty.
#[inline]
fn window_mean_safe(window: &[f64]) -> Option<f64> {
    let n = window.len();
    if n == 0 {
        return None;
    }
    let inv = 1.0 / (n as f64);
    let mut acc = 0.0_f64;
    for &v in window {
        if !v.is_finite() {
            return None;
        }
        acc += v * inv;
    }
    acc.is_finite().then_some(acc)
}

/// Computes an overflow-safe population standard deviation around `mean` for a finite `window`.
///
/// Scales deviations by `max_abs` before squaring so extreme finite inputs (e.g. `±1e308`)
/// never overflow to `Infinity`.
#[inline]
fn window_std_dev_safe(window: &[f64], mean: f64) -> f64 {
    let n = window.len();
    if n <= 1 {
        return 0.0;
    }
    let mut max_abs = mean.abs();
    for &v in window {
        let a = v.abs();
        if a > max_abs {
            max_abs = a;
        }
    }
    if max_abs == 0.0 || !max_abs.is_finite() {
        return 0.0;
    }
    // Divide both operands by 2 before subtracting so `v * 0.5 - mean * 0.5` cannot overflow
    // even when `v == f64::MAX` and `mean == -f64::MAX`.
    let half_mean = mean * 0.5;
    let inv_scale = 1.0 / max_abs;
    let inv_n = 1.0 / (n as f64);
    let mut var_scaled = 0.0_f64;
    for &v in window {
        let d = (v * 0.5 - half_mean) * inv_scale;
        var_scaled += (d * d) * inv_n;
    }
    // `d` was halved, so `sqrt(var_scaled)` equals `0.5 * std_dev / max_abs`.
    let half_std = var_scaled.sqrt() * max_abs;
    let full = half_std * 2.0;
    if full.is_finite() { full } else { half_std }
}

/// Transforms standard OHLC [`Candle`] bars into smoothed Heikin-Ashi candles.
///
/// - `ha_close = (open + high + low + close) / 4`
/// - First valid candle: `ha_open = (open + close) / 2`
/// - Subsequent candles: `ha_open = (prev_ha_open + prev_ha_close) / 2`
/// - `ha_high = max(high, ha_open, ha_close)`
/// - `ha_low = min(low, ha_open, ha_close)`
///
/// Non-finite candles are preserved as `NaN` bars without poisoning subsequent valid candles.
#[must_use]
pub fn heikin_ashi(candles: &[Candle]) -> Vec<Candle> {
    let mut out = Vec::with_capacity(candles.len());
    let mut prev: Option<(f64, f64)> = None;

    for c in candles {
        if !(c.open.is_finite() && c.high.is_finite() && c.low.is_finite() && c.close.is_finite()) {
            out.push(Candle {
                label: c.label.clone(),
                open: f64::NAN,
                high: f64::NAN,
                low: f64::NAN,
                close: f64::NAN,
            });
            continue;
        }
        let ha_close = c.open * 0.25 + c.high * 0.25 + c.low * 0.25 + c.close * 0.25;
        let ha_open = match prev {
            Some((po, pc)) => po * 0.5 + pc * 0.5,
            None => c.open * 0.5 + c.close * 0.5,
        };
        let ha_high = c.high.max(ha_open).max(ha_close);
        let ha_low = c.low.min(ha_open).min(ha_close);
        prev = Some((ha_open, ha_close));
        out.push(Candle {
            label: c.label.clone(),
            open: ha_open,
            high: ha_high,
            low: ha_low,
            close: ha_close,
        });
    }
    out
}

/// Simple Moving Average (SMA) aligned 1:1 with `values`.
///
/// Indices `0..period - 1` (and any window containing a non-finite value) yield `f64::NAN`.
/// Returns all `f64::NAN` when `period == 0`.
#[must_use]
pub fn sma(values: &[f64], period: usize) -> Vec<f64> {
    let n = values.len();
    let mut out = vec![f64::NAN; n];
    if period == 0 || period > n {
        return out;
    }
    for i in (period - 1)..n {
        let start = i + 1 - period;
        if let Some(m) = window_mean_safe(&values[start..=i]) {
            out[i] = m;
        }
    }
    out
}

/// Exponential Moving Average (EMA) aligned 1:1 with `values`.
///
/// Uses smoothing factor `alpha = 2 / (period + 1)` seeded with the first contiguous
/// finite `period`-bar SMA. Non-finite inputs after seeding emit `f64::NAN` while preserving
/// the prior finite EMA state so single missing bars do not wipe out the rest of the series.
/// Returns all `f64::NAN` when `period == 0`.
#[must_use]
pub fn ema(values: &[f64], period: usize) -> Vec<f64> {
    let n = values.len();
    let mut out = vec![f64::NAN; n];
    if period == 0 || period > n {
        return out;
    }
    let alpha = 2.0 / (period as f64 + 1.0);
    let one_minus_alpha = 1.0 - alpha;

    let mut state: Option<f64> = None;
    let mut finite_run = 0usize;

    for i in 0..n {
        let v = values[i];
        if !v.is_finite() {
            finite_run = 0;
            continue;
        }
        match state {
            Some(prev) => {
                // Convex combination of two finite values cannot overflow.
                let next = prev * one_minus_alpha + v * alpha;
                state = Some(next);
                out[i] = next;
            }
            None => {
                finite_run += 1;
                if finite_run >= period {
                    let start = i + 1 - period;
                    if let Some(seed) = window_mean_safe(&values[start..=i]) {
                        state = Some(seed);
                        out[i] = seed;
                    }
                }
            }
        }
    }
    out
}

/// Bollinger Bands (middle SMA ± `std_dev_mult` × population standard deviation) aligned 1:1
/// with `values`.
///
/// Returns all `f64::NAN` when `period == 0`, `std_dev_mult` is non-finite, or `std_dev_mult < 0.0`.
#[must_use]
pub fn bollinger_bands(values: &[f64], period: usize, std_dev_mult: f64) -> BollingerBands {
    let n = values.len();
    let mut upper = vec![f64::NAN; n];
    let mut middle = vec![f64::NAN; n];
    let mut lower = vec![f64::NAN; n];

    if period == 0 || period > n || !std_dev_mult.is_finite() || std_dev_mult < 0.0 {
        return BollingerBands {
            upper,
            middle,
            lower,
        };
    }

    for i in (period - 1)..n {
        let start = i + 1 - period;
        let window = &values[start..=i];
        if let Some(mean) = window_mean_safe(window) {
            let sd = window_std_dev_safe(window, mean);
            let offset = sd * std_dev_mult;
            let hi = mean + offset;
            let lo = mean - offset;
            middle[i] = mean;
            upper[i] = if hi.is_finite() {
                hi
            } else if offset > 0.0 {
                f64::MAX
            } else {
                mean
            };
            lower[i] = if lo.is_finite() {
                lo
            } else if offset > 0.0 {
                f64::MIN
            } else {
                mean
            };
        }
    }

    BollingerBands {
        upper,
        middle,
        lower,
    }
}

/// Builds a [`ChartSeries`] overlay computing the `period`-bar SMA of candle `close` prices.
#[must_use]
pub fn candle_sma(candles: &[Candle], period: usize) -> ChartSeries {
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let vals = sma(&closes, period);
    let points = candles
        .iter()
        .zip(vals)
        .map(|(c, v)| DataPoint::new(c.label.clone(), v))
        .collect();
    ChartSeries::new(format!("SMA({period})"), points)
}

/// Builds a [`ChartSeries`] overlay computing the `period`-bar EMA of candle `close` prices.
#[must_use]
pub fn candle_ema(candles: &[Candle], period: usize) -> ChartSeries {
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let vals = ema(&closes, period);
    let points = candles
        .iter()
        .zip(vals)
        .map(|(c, v)| DataPoint::new(c.label.clone(), v))
        .collect();
    ChartSeries::new(format!("EMA({period})"), points)
}

/// Builds three [`ChartSeries`] overlays (`[upper, middle, lower]`) for Bollinger Bands
/// computed over candle `close` prices.
#[must_use]
pub fn candle_bollinger_bands(
    candles: &[Candle],
    period: usize,
    std_dev_mult: f64,
) -> [ChartSeries; 3] {
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let bands = bollinger_bands(&closes, period, std_dev_mult);
    let mk = |name: String, vals: Vec<f64>| {
        let points = candles
            .iter()
            .zip(vals)
            .map(|(c, v)| DataPoint::new(c.label.clone(), v))
            .collect();
        ChartSeries::new(name, points)
    };
    [
        mk(format!("BB Upper({period})"), bands.upper),
        mk(format!("BB Mid({period})"), bands.middle),
        mk(format!("BB Lower({period})"), bands.lower),
    ]
}

/// Semantic classification of a single bar in a [`ChartKind::Waterfall`](crate::data::ChartKind::Waterfall) chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum WaterfallStepKind {
    /// Positive delta stepping upward from `start` to `end`.
    Increase,
    /// Negative delta stepping downward from `start` to `end`.
    Decrease,
    /// Subtotal or final total bar anchored at `0.0` up/down to the running cumulative total.
    Total,
}

/// Computed geometry interval for one Waterfall bar.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct WaterfallStep {
    /// Baseline value where the bar begins (`0.0` for [`WaterfallStepKind::Total`]).
    pub start: f64,
    /// Ending cumulative value after this bar (`NaN` if the input delta was non-finite and not a total).
    pub end: f64,
    /// Signed delta contributed by this step (equals `end` for [`WaterfallStepKind::Total`]).
    pub delta: f64,
    /// Classification used for semantic coloring and tooltips.
    pub kind: WaterfallStepKind,
}

/// Computes cumulative [`WaterfallStep`] intervals from a sequence of signed deltas and optional
/// subtotal/total indices.
///
/// - Normal indices step from `running` to `running + v` (skipping non-finite deltas without
///   corrupting `running`).
/// - Indices present in `total_indices` render anchored from `0.0` to the current cumulative
///   `running` total without altering `running`, supporting both intermediate subtotals and
///   final totals (e.g. Gross Profit and Net Result in a P&L bridge).
#[must_use]
pub fn compute_waterfall_steps(
    values: &[f64],
    total_indices: &std::collections::BTreeSet<usize>,
) -> Vec<WaterfallStep> {
    let mut steps = Vec::with_capacity(values.len());
    let mut running = 0.0_f64;

    for (i, &v) in values.iter().enumerate() {
        if total_indices.contains(&i) {
            steps.push(WaterfallStep {
                start: 0.0,
                end: running,
                delta: running,
                kind: WaterfallStepKind::Total,
            });
            continue;
        }
        if !v.is_finite() {
            steps.push(WaterfallStep {
                start: running,
                end: f64::NAN,
                delta: f64::NAN,
                kind: WaterfallStepKind::Increase,
            });
            continue;
        }
        let start = running;
        let next = running + v;
        let end = if next.is_finite() { next } else { running };
        running = end;
        steps.push(WaterfallStep {
            start,
            end,
            delta: v,
            kind: if v >= 0.0 {
                WaterfallStepKind::Increase
            } else {
                WaterfallStepKind::Decrease
            },
        });
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) {
        assert!(
            (a - b).abs() <= eps,
            "expected {a} ≈ {b} within {eps} (diff = {})",
            (a - b).abs()
        );
    }

    #[test]
    fn heikin_ashi_matches_reference_formula_and_survives_nan() {
        let candles = vec![
            Candle::new("D1", 100.0, 110.0, 95.0, 105.0),
            Candle::new("D2", 105.0, 115.0, 102.0, 112.0),
            Candle::new("D3", f64::NAN, 115.0, 102.0, 112.0),
            Candle::new("D4", 112.0, 120.0, 108.0, 118.0),
        ];
        let ha = heikin_ashi(&candles);
        assert_eq!(ha.len(), 4);
        // D1: ha_close = (100+110+95+105)/4 = 102.5, ha_open = (100+105)/2 = 102.5
        approx(ha[0].close, 102.5, 1e-12);
        approx(ha[0].open, 102.5, 1e-12);
        approx(ha[0].high, 110.0, 1e-12);
        approx(ha[0].low, 95.0, 1e-12);
        // D2: ha_close = (105+115+102+112)/4 = 108.5, ha_open = (102.5+102.5)/2 = 102.5
        approx(ha[1].close, 108.5, 1e-12);
        approx(ha[1].open, 102.5, 1e-12);
        approx(ha[1].high, 115.0, 1e-12);
        approx(ha[1].low, 102.0, 1e-12);
        // D3: NaN preserved
        assert!(ha[2].close.is_nan());
        // D4: resumes cleanly from D2's (102.5, 108.5) -> ha_open = 105.5
        approx(ha[3].open, 105.5, 1e-12);
        approx(ha[3].close, 114.5, 1e-12);
    }

    #[test]
    fn sma_ema_and_bollinger_exact_and_edge_cases() {
        let vals = [10.0, 12.0, 14.0, 16.0, 18.0];
        let s = sma(&vals, 3);
        assert!(s[0].is_nan() && s[1].is_nan());
        approx(s[2], 12.0, 1e-12);
        approx(s[3], 14.0, 1e-12);
        approx(s[4], 16.0, 1e-12);

        let e = ema(&vals, 3);
        assert!(e[0].is_nan() && e[1].is_nan());
        // Seed = 12.0, alpha = 0.5 -> e[3] = 12*0.5 + 16*0.5 = 14.0, e[4] = 14*0.5 + 18*0.5 = 16.0
        approx(e[2], 12.0, 1e-12);
        approx(e[3], 14.0, 1e-12);
        approx(e[4], 16.0, 1e-12);

        let bb = bollinger_bands(&vals, 3, 2.0);
        // Window [10, 12, 14]: mean = 12, pop variance = (4+0+4)/3 = 8/3, sd = sqrt(8/3)
        let sd = (8.0_f64 / 3.0).sqrt();
        approx(bb.middle[2], 12.0, 1e-12);
        approx(bb.upper[2], 12.0 + 2.0 * sd, 1e-12);
        approx(bb.lower[2], 12.0 - 2.0 * sd, 1e-12);

        // Edge cases: period == 0, period > len, negative mult, empty
        assert!(sma(&vals, 0).iter().all(|v| v.is_nan()));
        assert!(ema(&vals, 0).iter().all(|v| v.is_nan()));
        assert!(
            bollinger_bands(&vals, 0, 2.0)
                .middle
                .iter()
                .all(|v| v.is_nan())
        );
        assert!(
            bollinger_bands(&vals, 3, -1.0)
                .middle
                .iter()
                .all(|v| v.is_nan())
        );
        assert!(sma(&[], 3).is_empty());
        assert!(ema(&[], 3).is_empty());
        assert!(bollinger_bands(&[], 3, 2.0).upper.is_empty());
    }

    #[test]
    fn extreme_finite_values_never_overflow() {
        let big = [1e308, -1e308, 1e308, -1e308];
        let s = sma(&big, 2);
        assert!(s[1].is_finite() && s[2].is_finite() && s[3].is_finite());

        let e = ema(&big, 2);
        assert!(e[1].is_finite() && e[2].is_finite() && e[3].is_finite());

        let bb = bollinger_bands(&big, 2, 1.0);
        assert!(bb.middle[1].is_finite());
        assert!(bb.upper[1].is_finite());
        assert!(bb.lower[1].is_finite());
        assert!(bb.upper[1] >= bb.middle[1]);
        assert!(bb.lower[1] <= bb.middle[1]);

        let ha = heikin_ashi(&[Candle::new("Big", 1e308, 1e308, 1e308, 1e308)]);
        assert!(ha[0].open.is_finite() && ha[0].close.is_finite());
    }

    #[test]
    fn waterfall_steps_handle_deltas_subtotals_and_totals() {
        let mut totals = std::collections::BTreeSet::new();
        totals.insert(3); // Gross Profit subtotal
        totals.insert(6); // Net Result final total
        // Gross Revenue +100k, Discounts -5k, Refunds -2k, [Subtotal 93k], OpEx -20k, Tax -8k, [Net 65k]
        let vals = [100_000.0, -5_000.0, -2_000.0, 0.0, -20_000.0, -8_000.0, 0.0];
        let steps = compute_waterfall_steps(&vals, &totals);
        assert_eq!(steps.len(), 7);
        assert_eq!(steps[0].kind, WaterfallStepKind::Increase);
        approx(steps[0].start, 0.0, 1e-9);
        approx(steps[0].end, 100_000.0, 1e-9);
        assert_eq!(steps[1].kind, WaterfallStepKind::Decrease);
        approx(steps[1].start, 100_000.0, 1e-9);
        approx(steps[1].end, 95_000.0, 1e-9);
        assert_eq!(steps[3].kind, WaterfallStepKind::Total);
        approx(steps[3].start, 0.0, 1e-9);
        approx(steps[3].end, 93_000.0, 1e-9);
        // Subsequent step continues from 93,000 (not reset to 0)
        approx(steps[4].start, 93_000.0, 1e-9);
        approx(steps[4].end, 73_000.0, 1e-9);
        assert_eq!(steps[6].kind, WaterfallStepKind::Total);
        approx(steps[6].start, 0.0, 1e-9);
        approx(steps[6].end, 65_000.0, 1e-9);
    }
}
