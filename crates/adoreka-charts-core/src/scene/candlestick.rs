//! Candlestick (OHLC) scene builder with brush-before-aggregation zoom, `u128` bucket math,
//! `Log` Y-scale & `Linear`/`Time` X-scale support, dynamic axis padding, shared overlays,
//! and `primary_value = Some(close)` for accurate analytics and peak callouts.

use std::sync::Arc;

use crate::data::{Candle, DownsampleMode};
use crate::math::rounded_bar_path;

use super::overlays::{
    build_y_scale, estimate_axis_pad, render_reference_bands, render_reference_lines,
};
use super::{
    ADAPTIVE_AUTO_THRESHOLD, HitBucket, HitMode, Paint, PlotBox, Scale, SceneConfig, SceneIr,
    SceneOp, SceneStats, TextAlign, TextKind, TooltipRow, XScaleKind, YScaleKind, empty_scene,
    format_compact_number, format_opt, format_timestamp_ms, parse_timestamp_ms,
};

/// OHLC-preserving bucket aggregation using `u128` index math to avoid overflow on 32-bit/wasm32.
/// Returns `(aggregated_candles, inclusive_raw_source_spans)`.
fn aggregate_candles_ohlc(
    candles: &[Candle],
    target: usize,
    base_offset: usize,
) -> (Vec<Candle>, Vec<(usize, usize)>) {
    let n = candles.len();
    let buckets = target.max(1).min(n);
    let mut out = Vec::with_capacity(buckets);
    let mut spans = Vec::with_capacity(buckets);

    for bi in 0..buckets {
        let start = ((bi as u128 * n as u128) / buckets as u128) as usize;
        let end = ((((bi + 1) as u128 * n as u128) / buckets as u128) as usize)
            .max(start + 1)
            .min(n);
        let slice = &candles[start..end];

        let open = slice
            .iter()
            .find_map(|c| c.open.is_finite().then_some(c.open));
        let close = slice
            .iter()
            .rev()
            .find_map(|c| c.close.is_finite().then_some(c.close));

        let mut high = f64::NEG_INFINITY;
        let mut low = f64::INFINITY;
        for c in slice {
            for v in [c.open, c.high, c.low, c.close] {
                if v.is_finite() {
                    if v > high {
                        high = v;
                    }
                    if v < low {
                        low = v;
                    }
                }
            }
        }

        let safe_open = open
            .or(close)
            .or_else(|| high.is_finite().then_some(high))
            .unwrap_or(0.0);
        let safe_close = close
            .or(open)
            .or_else(|| low.is_finite().then_some(low))
            .unwrap_or(safe_open);
        let safe_high = if high.is_finite() {
            high
        } else {
            safe_open.max(safe_close)
        };
        let safe_low = if low.is_finite() {
            low
        } else {
            safe_open.min(safe_close)
        };

        out.push(Candle {
            label: slice[0].label.clone(),
            open: safe_open,
            high: safe_high,
            low: safe_low,
            close: safe_close,
        });
        spans.push((base_offset + start, base_offset + end.saturating_sub(1)));
    }
    (out, spans)
}

pub(crate) fn build_candlestick_scene(
    candles: &[Candle],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    if candles.is_empty() {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let y_domain = cfg.y_domain.sanitize();
    let x_domain = cfg.x_domain.sanitize();

    // Optional continuous X parsing/sorting on the raw candles before brushing.
    let mut order: Vec<usize> = (0..candles.len()).collect();
    let mut sorted_x: Option<Vec<f64>> = None;
    let mut continuous_x_kind: Option<XScaleKind> = None;

    match cfg.x_scale {
        XScaleKind::Category => {}
        XScaleKind::Linear => {
            let mut pairs = Vec::with_capacity(candles.len());
            let mut all_valid = true;
            for (i, c) in candles.iter().enumerate() {
                if let Some(v) = c.label.trim().parse::<f64>().ok().filter(|v| v.is_finite()) {
                    pairs.push((i, v));
                } else {
                    all_valid = false;
                    break;
                }
            }
            if all_valid && !pairs.is_empty() {
                if pairs.windows(2).any(|w_p| w_p[0].1 > w_p[1].1) {
                    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                }
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(XScaleKind::Linear);
            }
        }
        XScaleKind::Time => {
            let mut pairs = Vec::with_capacity(candles.len());
            let mut all_valid = true;
            for (i, c) in candles.iter().enumerate() {
                if let Some(ms) = parse_timestamp_ms(&c.label) {
                    pairs.push((i, ms));
                } else {
                    all_valid = false;
                    break;
                }
            }
            if all_valid && !pairs.is_empty() {
                if pairs.windows(2).any(|w_p| w_p[0].1 > w_p[1].1) {
                    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                }
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(XScaleKind::Time);
            }
        }
    }

    // Step 1: Apply brush/zoom slicing BEFORE OHLC aggregation so repeated zooms reveal raw detail.
    let mut base_offset = 0usize;
    let mut remapped = false;
    if let Some((b_start, b_end)) = cfg.brush_range
        && order.len() >= 2
    {
        let last = order.len() - 1;
        let lo = b_start.min(b_end).min(last);
        let hi = b_start.max(b_end).min(last);
        if hi > lo {
            base_offset = lo;
            remapped = true;
            order = order[lo..=hi].to_vec();
            if let Some(ref xs) = sorted_x {
                sorted_x = Some(xs[lo..=hi].to_vec());
            }
        }
    }

    let ordered_buf: Vec<Candle>;
    let sliced: &[Candle] = if continuous_x_kind.is_some()
        && order
            .iter()
            .enumerate()
            .any(|(pos, &raw)| raw != base_offset + pos)
    {
        ordered_buf = order.iter().map(|&i| candles[i].clone()).collect();
        &ordered_buf
    } else if remapped {
        &candles[base_offset..base_offset + order.len()]
    } else {
        candles
    };

    // Step 2: Determine OHLC aggregation target.
    let plot_w_est = (w - if cfg.show_axes { 64.0 } else { 30.0 }).max(40.0);
    let agg_target = match (cfg.downsample_mode, cfg.max_points) {
        (DownsampleMode::None, _) => None,
        (DownsampleMode::Adaptive, None) if sliced.len() > ADAPTIVE_AUTO_THRESHOLD => {
            Some((plot_w_est * 0.5).round().clamp(80.0, 500.0) as usize)
        }
        (_, Some(cap)) if cap >= 1 && sliced.len() > cap => Some(cap),
        _ => None,
    };

    let (agg_owned, source_spans): (Option<Vec<Candle>>, Vec<(usize, usize)>) =
        if let Some(cap) = agg_target {
            let (agg, spans) = aggregate_candles_ohlc(sliced, cap, base_offset);
            (Some(agg), spans)
        } else if remapped {
            let spans = (0..sliced.len())
                .map(|k| (base_offset + k, base_offset + k))
                .collect();
            (None, spans)
        } else {
            (None, Vec::new())
        };

    let active_candles: &[Candle] = agg_owned.as_deref().unwrap_or(sliced);
    let active_x: Option<Vec<f64>> = if agg_target.is_some() {
        sorted_x.as_ref().map(|xs| {
            source_spans
                .iter()
                .map(|&(lo, _)| xs[lo.saturating_sub(base_offset).min(xs.len() - 1)])
                .collect()
        })
    } else {
        sorted_x
    };

    let n = active_candles.len();
    if n == 0 {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let is_log_y = matches!(cfg.y_scale, YScaleKind::Log { .. });
    let mut auto_min = f64::INFINITY;
    let mut auto_pos_min = f64::INFINITY;
    let mut auto_max = f64::NEG_INFINITY;
    for c in active_candles {
        for v in [c.open, c.high, c.low, c.close] {
            if v.is_finite() {
                auto_min = auto_min.min(v);
                if v > 0.0 {
                    auto_pos_min = auto_pos_min.min(v);
                }
                auto_max = auto_max.max(v);
            }
        }
    }
    if !auto_min.is_finite() || !auto_max.is_finite() {
        auto_min = if is_log_y { 1.0 } else { 0.0 };
        auto_max = 10.0;
    } else if is_log_y {
        auto_min = if auto_pos_min.is_finite() {
            auto_pos_min
        } else {
            1.0
        };
        auto_max = auto_max.max(auto_min * 1.01);
    }

    let pad_t = 20.0;
    let pad_b = if cfg.show_axes { 28.0 } else { 10.0 };
    let plot_h = (h - pad_t - pad_b).max(30.0);

    let (y_scale, ticks) = build_y_scale(
        cfg.y_scale,
        y_domain,
        auto_min,
        auto_max,
        false,
        false,
        pad_t,
        plot_h,
    );
    let domain_min = match y_scale {
        Scale::Linear { domain_min, .. } | Scale::Log { domain_min, .. } => domain_min,
        _ => ticks.first().copied().unwrap_or(0.0),
    };

    let max_gutter = (w * 0.22).clamp(48.0, 88.0);
    let pad_l = if cfg.show_axes {
        estimate_axis_pad(
            &ticks,
            |t| format_opt(cfg.y_formatter.as_ref(), t),
            48.0,
            max_gutter,
        )
    } else {
        14.0
    };
    let pad_r = 16.0;
    let plot_w = (w - pad_l - pad_r).max(40.0);

    let mut slot_w = plot_w / (n as f64);
    let x_scale = match (continuous_x_kind, &active_x) {
        (Some(XScaleKind::Linear), Some(xs)) => {
            let mut auto_xmin = xs.first().copied().unwrap_or(0.0);
            let mut auto_xmax = xs.last().copied().unwrap_or(1.0);
            if !x_domain.is_constrained() && auto_xmax <= auto_xmin {
                auto_xmin -= 1.0;
                auto_xmax += 1.0;
            }
            let d_min = x_domain.min.unwrap_or(auto_xmin);
            let d_max = x_domain.max.unwrap_or(auto_xmax).max(d_min + 1e-9);
            let probe = Scale::Linear {
                domain_min: d_min,
                domain_max: d_max,
                range_start: pad_l,
                range_end: pad_l + plot_w,
            };
            let mut min_dx = f64::INFINITY;
            for w_p in xs.windows(2) {
                let dx = (probe.map(w_p[1]) - probe.map(w_p[0])).abs();
                if dx > 1e-6 {
                    min_dx = min_dx.min(dx);
                }
            }
            slot_w = if min_dx.is_finite() {
                min_dx.min(plot_w / (n as f64))
            } else {
                plot_w / (n as f64)
            };
            let inset = (slot_w.clamp(6.0, 56.0) * 0.5).min(plot_w * 0.25);
            Scale::Linear {
                domain_min: d_min,
                domain_max: d_max,
                range_start: pad_l + inset,
                range_end: pad_l + plot_w - inset,
            }
        }
        (Some(XScaleKind::Time), Some(xs)) => {
            let mut auto_xmin = xs.first().copied().unwrap_or(0.0);
            let mut auto_xmax = xs.last().copied().unwrap_or(86_400_000.0);
            if !x_domain.is_constrained() && auto_xmax <= auto_xmin {
                auto_xmin -= 86_400_000.0;
                auto_xmax += 86_400_000.0;
            }
            let d_min = x_domain.min.unwrap_or(auto_xmin);
            let d_max = x_domain.max.unwrap_or(auto_xmax).max(d_min + 1.0);
            let probe = Scale::Time {
                domain_min_ms: d_min,
                domain_max_ms: d_max,
                range_start: pad_l,
                range_end: pad_l + plot_w,
            };
            let mut min_dx = f64::INFINITY;
            for w_p in xs.windows(2) {
                let dx = (probe.map(w_p[1]) - probe.map(w_p[0])).abs();
                if dx > 1e-6 {
                    min_dx = min_dx.min(dx);
                }
            }
            slot_w = if min_dx.is_finite() {
                min_dx.min(plot_w / (n as f64))
            } else {
                plot_w / (n as f64)
            };
            let inset = (slot_w.clamp(6.0, 56.0) * 0.5).min(plot_w * 0.25);
            Scale::Time {
                domain_min_ms: d_min,
                domain_max_ms: d_max,
                range_start: pad_l + inset,
                range_end: pad_l + plot_w - inset,
            }
        }
        _ => Scale::Category {
            count: n,
            range_start: pad_l,
            range_end: pad_l + plot_w,
            padded: true,
        },
    };

    let x_at = |i: usize| -> f64 {
        match &active_x {
            Some(xs) => x_scale.map(xs[i]),
            None => x_scale.map(i as f64),
        }
    };
    let y_at = |v: f64| -> f64 { y_scale.map(v) };

    let plot_box = PlotBox {
        x: pad_l,
        y: pad_t,
        w: plot_w,
        h: plot_h,
    };

    let mut ops = Vec::with_capacity(
        ticks.len() * 2 + n * 4 + cfg.reference_bands.len() * 2 + cfg.reference_lines.len() * 2,
    );
    let mut hit_buckets = Vec::with_capacity(n);

    render_reference_bands(&cfg.reference_bands, plot_box, &y_scale, None, &mut ops);

    if cfg.show_grid || cfg.show_axes {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = y_at(t);
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: pad_l,
                    y1: y,
                    x2: pad_l + plot_w,
                    y2: y,
                    stroke: if ti == 0 && !y_domain.is_constrained() {
                        Paint::GridStrong
                    } else {
                        Paint::Grid
                    },
                    stroke_width: 1.0,
                    dashed: ti > 0,
                });
            }
            if cfg.show_axes {
                ops.push(SceneOp::Text {
                    x: pad_l - 8.0,
                    y: y + 4.0,
                    text: format_opt(cfg.y_formatter.as_ref(), t),
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    if cfg.show_axes {
        let max_labels = ((plot_w / 68.0).floor() as usize).max(2);
        match x_scale {
            Scale::Category { .. } => {
                let step = if n > max_labels {
                    n.div_ceil(max_labels)
                } else {
                    1
                };
                let mut i = 0;
                while i < n {
                    ops.push(SceneOp::Text {
                        x: x_at(i),
                        y: h - 8.0,
                        text: active_candles[i].label.clone(),
                        align: TextAlign::Middle,
                        kind: TextKind::Axis,
                    });
                    i += step;
                }
            }
            Scale::Linear { .. } => {
                for t in x_scale.ticks_in_domain(max_labels.min(7)) {
                    ops.push(SceneOp::Text {
                        x: x_scale.map(t),
                        y: h - 8.0,
                        text: format_compact_number(t),
                        align: TextAlign::Middle,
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
                for t in x_scale.ticks_in_domain(max_labels.min(7)) {
                    ops.push(SceneOp::Text {
                        x: x_scale.map(t),
                        y: h - 8.0,
                        text: format_timestamp_ms(t, span_ms),
                        align: TextAlign::Middle,
                        kind: TextKind::Axis,
                    });
                }
            }
            Scale::Log { .. } => {}
        }
    }

    let body_w = (slot_w * 0.54).clamp(4.0, 28.0);
    let lbl_open: Arc<str> = Arc::from("Open");
    let lbl_high: Arc<str> = Arc::from("High");
    let lbl_low: Arc<str> = Arc::from("Low");
    let lbl_close: Arc<str> = Arc::from("Close");
    let col_up: Arc<str> = Arc::from(Paint::CandleUp.as_svg().as_ref());
    let col_down: Arc<str> = Arc::from(Paint::CandleDown.as_svg().as_ref());

    for (i, c) in active_candles.iter().enumerate() {
        let open = if c.open.is_finite() {
            c.open
        } else {
            domain_min
        };
        let close = if c.close.is_finite() {
            c.close
        } else {
            domain_min
        };
        let high = if c.high.is_finite() {
            c.high
        } else {
            open.max(close)
        };
        let low = if c.low.is_finite() {
            c.low
        } else {
            open.min(close)
        };
        let cx = x_at(i);
        let up = close >= open;
        let paint = if up {
            Paint::CandleUp
        } else {
            Paint::CandleDown
        };
        let col_arc = if up {
            Arc::clone(&col_up)
        } else {
            Arc::clone(&col_down)
        };
        let y_high = y_at(high);
        let y_low = y_at(low);
        let y_open = y_at(open);
        let y_close = y_at(close);
        let body_top = y_open.min(y_close);
        let body_h = (y_open - y_close).abs().max(2.0);

        ops.push(SceneOp::Line {
            x1: cx,
            y1: y_high,
            x2: cx,
            y2: y_low,
            stroke: paint.clone(),
            stroke_width: 1.6,
            dashed: false,
        });
        let body_d = rounded_bar_path(cx - body_w * 0.5, body_top, body_w, body_h, 2.5);
        if !body_d.is_empty() {
            ops.push(SceneOp::Path {
                d: body_d,
                fill: paint,
                fill_opacity: 0.92,
                stroke: Paint::None,
                stroke_width: 0.0,
            });
        }

        if cfg.show_labels && n <= 16 {
            ops.push(SceneOp::Text {
                x: cx,
                y: (y_high - 6.0).max(pad_t + 10.0),
                text: format_opt(cfg.y_formatter.as_ref(), close),
                align: TextAlign::Middle,
                kind: TextKind::Value,
            });
        }

        hit_buckets.push(HitBucket {
            index: i,
            label: c.label.clone(),
            x: Some(cx),
            y: None,
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            primary_value: Some(close),
            rows: vec![
                TooltipRow {
                    name: Arc::clone(&lbl_open),
                    color: Arc::clone(&col_arc),
                    raw: open,
                    value: cfg.y_formatter.as_ref().map(|f| f.format(open)),
                    px: Some(cx),
                    py: Some(y_open),
                },
                TooltipRow {
                    name: Arc::clone(&lbl_high),
                    color: Arc::clone(&col_arc),
                    raw: high,
                    value: cfg.y_formatter.as_ref().map(|f| f.format(high)),
                    px: Some(cx),
                    py: Some(y_high),
                },
                TooltipRow {
                    name: Arc::clone(&lbl_low),
                    color: Arc::clone(&col_arc),
                    raw: low,
                    value: cfg.y_formatter.as_ref().map(|f| f.format(low)),
                    px: Some(cx),
                    py: Some(y_low),
                },
                TooltipRow {
                    name: Arc::clone(&lbl_close),
                    color: col_arc,
                    raw: close,
                    value: cfg.y_formatter.as_ref().map(|f| f.format(close)),
                    px: Some(cx),
                    py: Some(y_close),
                },
            ],
        });
    }

    render_reference_lines(&cfg.reference_lines, plot_box, &y_scale, None, &mut ops);

    SceneIr {
        width: w,
        height: h,
        plot_box,
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::CartesianX,
        stats: SceneStats {
            source_spans,
            ..SceneStats::default()
        },
        formatter: cfg.y_formatter.clone(),
        clip_marks: y_domain.is_constrained() || x_domain.is_constrained(),
    }
}
