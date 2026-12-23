//! Shared layout utilities for Cartesian and Candlestick scenes:
//! - Brush/zoom slicing in sorted raw index space
//! - Continuous X parsing/sorting (with already-sorted fast path)
//! - Continuous X-scale construction with optional bar/candle slot inset
//! - Shared Y-axis grid/tick and X-axis tick emission

use super::{
    Paint, Scale, ScaleDomain, SceneConfig, SceneOp, SceneWarning, TextAlign, TextKind,
    ValueFormatter, XScaleKind, format_compact_number, format_opt, format_timestamp_ms,
    parse_timestamp_ms,
};

/// Result of parsing and optionally sorting continuous X coordinates.
pub(crate) struct ContinuousXOrder {
    /// Permutation indices into raw data (empty when identity `[0..raw_n)`).
    pub order: Option<Vec<usize>>,
    /// Sorted continuous X values (`f64` or Unix ms) when all labels parsed cleanly.
    pub sorted_x: Option<Vec<f64>>,
    /// Active continuous X scale kind, or `None` when falling back to `Category`.
    pub kind: Option<XScaleKind>,
    /// Non-fatal fallback diagnostic emitted when a coordinate/label failed to parse.
    pub warning: Option<SceneWarning>,
}

/// Parses continuous `Linear` or `Time` X coordinates from `label_at` (or directly from a
/// numeric slice `numeric_x` when available). Falls back cleanly to `Category` if any label
/// fails to parse or is non-finite, returning [`SceneWarning::XScaleFallback`] so callers can
/// inspect the failure. Avoids sorting when already monotonically non-decreasing.
pub(crate) fn resolve_continuous_x<F, S>(
    raw_n: usize,
    requested: XScaleKind,
    numeric_x: Option<&[f64]>,
    label_at: F,
) -> ContinuousXOrder
where
    F: Fn(usize) -> S,
    S: AsRef<str>,
{
    if requested == XScaleKind::Category || raw_n == 0 {
        return ContinuousXOrder {
            order: None,
            sorted_x: None,
            kind: None,
            warning: None,
        };
    }

    let mut pairs: Vec<(usize, f64)>;
    if let Some(xs) = numeric_x
        && xs.len() == raw_n
    {
        if xs.iter().all(|v| v.is_finite()) {
            if xs.windows(2).all(|w| w[0] <= w[1]) {
                return ContinuousXOrder {
                    order: None,
                    sorted_x: Some(xs.to_vec()),
                    kind: Some(requested),
                    warning: None,
                };
            }
            pairs = xs.iter().copied().enumerate().collect();
        } else {
            let bad = xs.iter().position(|v| !v.is_finite()).unwrap_or(0);
            let lbl = label_at(bad).as_ref().to_string();
            return ContinuousXOrder {
                order: None,
                sorted_x: None,
                kind: None,
                warning: Some(SceneWarning::XScaleFallback {
                    requested,
                    failed_index: bad,
                    failed_label: lbl,
                }),
            };
        }
    } else {
        pairs = Vec::with_capacity(raw_n);
        for i in 0..raw_n {
            let lbl = label_at(i);
            let parsed = match requested {
                XScaleKind::Linear => lbl
                    .as_ref()
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite()),
                XScaleKind::Time => parse_timestamp_ms(lbl.as_ref()),
                XScaleKind::Category => None,
            };
            let Some(v) = parsed else {
                return ContinuousXOrder {
                    order: None,
                    sorted_x: None,
                    kind: None,
                    warning: Some(SceneWarning::XScaleFallback {
                        requested,
                        failed_index: i,
                        failed_label: lbl.as_ref().to_string(),
                    }),
                };
            };
            pairs.push((i, v));
        }
    }

    let already_sorted = pairs.windows(2).all(|w| w[0].1 <= w[1].1);
    if !already_sorted {
        pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    let sorted_x = pairs.iter().map(|&(_, x)| x).collect();
    let order = (!already_sorted).then(|| pairs.into_iter().map(|(i, _)| i).collect());
    ContinuousXOrder {
        order,
        sorted_x: Some(sorted_x),
        kind: Some(requested),
        warning: None,
    }
}

/// Computes the inclusive brush slice `(base_offset, len, remapped)` for a dataset of length `raw_n`.
#[inline]
pub(crate) fn compute_brush_window(
    raw_n: usize,
    brush_range: Option<(usize, usize)>,
) -> (usize, usize, bool) {
    if let Some((b_start, b_end)) = brush_range
        && raw_n >= 2
    {
        let last = raw_n - 1;
        let lo = b_start.min(b_end).min(last);
        let hi = b_start.max(b_end).min(last);
        if hi > lo {
            return (lo, hi - lo + 1, true);
        }
    }
    (0, raw_n, false)
}

/// Builds the X-axis [`Scale`] and slot width for Cartesian and Candlestick scenes,
/// applying symmetric edge inset when `inset_slots` is `true` (bars and candlesticks).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_x_scale_and_slot(
    continuous_kind: Option<XScaleKind>,
    sorted_x: Option<&[f64]>,
    x_domain: ScaleDomain,
    n: usize,
    pad_l: f64,
    plot_w: f64,
    inset_slots: bool,
    padded_category: bool,
) -> (Scale, f64) {
    let default_slot = plot_w / (n.max(1) as f64);
    let (Some(kind), Some(xs)) = (continuous_kind, sorted_x) else {
        return (
            Scale::Category {
                count: n,
                range_start: pad_l,
                range_end: pad_l + plot_w,
                padded: padded_category,
            },
            default_slot,
        );
    };

    let (min_span, fallback_hi) = if kind == XScaleKind::Time {
        (1.0, 86_400_000.0)
    } else {
        (1e-9, 1.0)
    };
    let mut auto_xmin = xs.first().copied().unwrap_or(0.0);
    let mut auto_xmax = xs.last().copied().unwrap_or(fallback_hi);
    if !x_domain.is_constrained() && auto_xmax <= auto_xmin {
        auto_xmin -= fallback_hi;
        auto_xmax += fallback_hi;
    }
    let d_min = x_domain.min.unwrap_or(auto_xmin);
    let d_max = x_domain.max.unwrap_or(auto_xmax).max(d_min + min_span);

    let make_scale = |rs: f64, re: f64| match kind {
        XScaleKind::Time => Scale::Time {
            domain_min_ms: d_min,
            domain_max_ms: d_max,
            range_start: rs,
            range_end: re,
        },
        _ => Scale::Linear {
            domain_min: d_min,
            domain_max: d_max,
            range_start: rs,
            range_end: re,
        },
    };

    let mut r_start = pad_l;
    let mut r_end = pad_l + plot_w;
    let mut slot_w = default_slot;

    if inset_slots {
        let probe = make_scale(r_start, r_end);
        let mut min_dx = f64::INFINITY;
        for pair in xs.windows(2) {
            let dx = (probe.map(pair[1]) - probe.map(pair[0])).abs();
            if dx > 1e-6 {
                min_dx = min_dx.min(dx);
            }
        }
        let raw_slot = if min_dx.is_finite() {
            min_dx.min(default_slot)
        } else {
            default_slot
        };
        slot_w = raw_slot.clamp(6.0, 56.0);
        let inset = (slot_w * 0.5).min(plot_w * 0.25);
        r_start = pad_l + inset;
        r_end = pad_l + plot_w - inset;
    }

    (make_scale(r_start, r_end), slot_w)
}

/// Emits horizontal gridlines and optional primary (left) Y-axis tick labels.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_y_grid_and_ticks(
    ops: &mut Vec<SceneOp>,
    y_scale: &Scale,
    ticks: &[f64],
    pad_l: f64,
    plot_w: f64,
    show_grid: bool,
    show_left_ticks: bool,
    is_expanded: bool,
    strong_first_tick: bool,
    cfg: &SceneConfig,
) {
    if !show_grid && !show_left_ticks {
        return;
    }
    for (ti, &t) in ticks.iter().enumerate() {
        let y = y_scale.map(t);
        if show_grid {
            let is_strong = if strong_first_tick { ti == 0 } else { t == 0.0 };
            ops.push(SceneOp::Line {
                x1: pad_l,
                y1: y,
                x2: pad_l + plot_w,
                y2: y,
                stroke: if is_strong {
                    Paint::GridStrong
                } else {
                    Paint::Grid
                },
                stroke_width: 1.0,
                dashed: !is_strong && ti > 0,
            });
        }
        if show_left_ticks {
            ops.push(SceneOp::Text {
                x: pad_l - 8.0,
                y: y + 4.0,
                text: if is_expanded {
                    format!("{}%", t.round() as i64)
                } else {
                    format_opt(cfg.y_formatter.as_ref(), t)
                },
                align: TextAlign::End,
                kind: TextKind::Axis,
            });
        }
    }
}

/// Emits bottom X-axis labels for `Category`, `Linear`, and `Time` scales, honoring
/// `SceneConfig::x_formatter` when configured on continuous scales.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_x_axis_ticks<XAt, LblAt>(
    ops: &mut Vec<SceneOp>,
    x_scale: &Scale,
    n: usize,
    plot_w: f64,
    h: f64,
    edge_align_category: bool,
    x_formatter: Option<&ValueFormatter>,
    x_at: XAt,
    label_at: LblAt,
) where
    XAt: Fn(usize) -> f64,
    LblAt: Fn(usize) -> String,
{
    let max_labels = ((plot_w / 68.0).floor() as usize).max(2);
    match *x_scale {
        Scale::Category { padded, .. } => {
            let step = if n > max_labels {
                n.div_ceil(max_labels)
            } else {
                1
            };
            let mut i = 0;
            while i < n {
                let align = if edge_align_category && !padded && n > 1 {
                    if i == 0 {
                        TextAlign::Start
                    } else if i + step >= n {
                        TextAlign::End
                    } else {
                        TextAlign::Middle
                    }
                } else {
                    TextAlign::Middle
                };
                ops.push(SceneOp::Text {
                    x: x_at(i),
                    y: h - 8.0,
                    text: label_at(i),
                    align,
                    kind: TextKind::Axis,
                });
                i += step;
            }
        }
        Scale::Linear { .. } => {
            let x_ticks = x_scale.ticks_in_domain(max_labels.min(7));
            for (ti, &t) in x_ticks.iter().enumerate() {
                let align = if edge_align_category && x_ticks.len() > 1 && ti == 0 {
                    TextAlign::Start
                } else if edge_align_category && x_ticks.len() > 1 && ti == x_ticks.len() - 1 {
                    TextAlign::End
                } else {
                    TextAlign::Middle
                };
                let text = match x_formatter {
                    Some(f) => f.format(t),
                    None => format_compact_number(t),
                };
                ops.push(SceneOp::Text {
                    x: x_scale.map(t),
                    y: h - 8.0,
                    text,
                    align,
                    kind: TextKind::Axis,
                });
            }
        }
        Scale::Time {
            domain_min_ms,
            domain_max_ms,
            ..
        } => {
            let span_ms = (domain_max_ms - domain_min_ms).max(1.0);
            let x_ticks = x_scale.ticks_in_domain(max_labels.min(7));
            for (ti, &t) in x_ticks.iter().enumerate() {
                let align = if edge_align_category && x_ticks.len() > 1 && ti == 0 {
                    TextAlign::Start
                } else if edge_align_category && x_ticks.len() > 1 && ti == x_ticks.len() - 1 {
                    TextAlign::End
                } else {
                    TextAlign::Middle
                };
                let text = match x_formatter {
                    Some(f) => f.format(t),
                    None => format_timestamp_ms(t, span_ms),
                };
                ops.push(SceneOp::Text {
                    x: x_scale.map(t),
                    y: h - 8.0,
                    text,
                    align,
                    kind: TextKind::Axis,
                });
            }
        }
        Scale::Log { .. } => {}
    }
}
