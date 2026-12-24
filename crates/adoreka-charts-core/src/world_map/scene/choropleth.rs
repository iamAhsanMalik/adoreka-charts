//! Choropleth intensity normalization (`Linear`, `Log`, `Quantile`) and legend break calculation.

use super::ChoroplethScale;

/// Computes normalized choropleth intensities in `[0.0, 1.0]` and up to 5 representative legend
/// break values for [`ChoroplethScale::Linear`], [`ChoroplethScale::Log`], or [`ChoroplethScale::Quantile`].
/// Non-positive (`<= 0.0`) and non-finite inputs map to intensity `0.0` (absent).
pub(super) fn compute_choropleth_scale(
    country_val_by_idx: &[Option<f64>],
    scale: ChoroplethScale,
) -> (Vec<f64>, Vec<f64>) {
    let mut intensities = vec![0.0_f64; country_val_by_idx.len()];
    let mut pos_vals: Vec<f64> = country_val_by_idx
        .iter()
        .copied()
        .flatten()
        .filter(|&v| v.is_finite() && v > 0.0)
        .collect();
    if pos_vals.is_empty() {
        return (intensities, Vec::new());
    }
    pos_vals.sort_by(f64::total_cmp);
    let min_pos = pos_vals[0];
    let max_pos = pos_vals[pos_vals.len() - 1];

    let uniform = (max_pos - min_pos).abs() <= f64::EPSILON * max_pos * 16.0;

    match scale {
        ChoroplethScale::Linear => {
            if max_pos > 0.0 {
                for (slot, val_opt) in intensities.iter_mut().zip(country_val_by_idx.iter()) {
                    if let Some(v) = val_opt.filter(|v| v.is_finite() && *v > 0.0) {
                        *slot = (v / max_pos).clamp(0.12, 1.0);
                    }
                }
            }
            let breaks = if uniform {
                vec![max_pos]
            } else {
                (0..5)
                    .map(|i| min_pos + (max_pos - min_pos) * (i as f64 / 4.0))
                    .collect()
            };
            (intensities, breaks)
        }
        ChoroplethScale::Log => {
            let lo = min_pos.ln();
            let hi = max_pos.ln();
            let span = hi - lo;
            for (slot, val_opt) in intensities.iter_mut().zip(country_val_by_idx.iter()) {
                if let Some(v) = val_opt.filter(|v| v.is_finite() && *v > 0.0) {
                    if uniform || !span.is_finite() || span.abs() <= 1e-12 {
                        *slot = 1.0;
                    } else {
                        let t = ((v.ln() - lo) / span).clamp(0.0, 1.0);
                        *slot = 0.12 + t * 0.88;
                    }
                }
            }
            let breaks = if uniform {
                vec![max_pos]
            } else {
                (0..5)
                    .map(|i| match i {
                        0 => min_pos,
                        4 => max_pos,
                        _ => (lo + span * (i as f64 / 4.0)).exp(),
                    })
                    .collect()
            };
            (intensities, breaks)
        }
        ChoroplethScale::Quantile => {
            let n = pos_vals.len();
            for (slot, val_opt) in intensities.iter_mut().zip(country_val_by_idx.iter()) {
                if let Some(v) = val_opt.filter(|v| v.is_finite() && *v > 0.0) {
                    if uniform || n <= 1 {
                        *slot = 1.0;
                    } else {
                        let first = pos_vals.partition_point(|&x| x < v);
                        let after = pos_vals.partition_point(|&x| x <= v);
                        let avg_rank = (first + after.saturating_sub(1)) as f64 * 0.5;
                        let t = (avg_rank / (n - 1) as f64).clamp(0.0, 1.0);
                        *slot = 0.12 + t * 0.88;
                    }
                }
            }
            let breaks = if uniform {
                vec![max_pos]
            } else {
                (0..5)
                    .map(|i| {
                        let idx = ((n - 1) * i) / 4;
                        pos_vals[idx]
                    })
                    .collect()
            };
            (intensities, breaks)
        }
    }
}
