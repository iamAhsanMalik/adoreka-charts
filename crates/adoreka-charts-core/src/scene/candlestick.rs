//! Candlestick (OHLC) scene builder with brush-before-aggregation zoom, `u128` bucket math,
//! `Log` Y-scale & `Linear`/`Time` X-scale support, dynamic axis padding, shared overlays,
//! and `primary_value = Some(close)` for accurate analytics and peak callouts.

use std::sync::Arc;

use crate::data::{Candle, YAxisSide};
use crate::math::rounded_bar_path;

use super::layout::{
    build_x_scale_and_slot, compute_brush_window, emit_x_axis_ticks, emit_y_grid_and_ticks,
    resolve_continuous_x,
};
use super::overlays::{
    build_y_scale, estimate_axis_pad, render_reference_bands, render_reference_lines,
};
use super::{
    HitBucket, HitMode, Paint, PlotBox, Scale, SceneConfig, SceneIr, SceneOp, SceneStats,
    TextAlign, TextKind, TooltipRow, YScaleKind, empty_scene, format_opt, resolve_downsample_cap,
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

        let (safe_open, safe_high, safe_low, safe_close) =
            if open.is_none() && close.is_none() && !high.is_finite() && !low.is_finite() {
                (f64::NAN, f64::NAN, f64::NAN, f64::NAN)
            } else {
                let o = open
                    .or(close)
                    .or_else(|| high.is_finite().then_some(high))
                    .unwrap_or(f64::NAN);
                let cl = close
                    .or(open)
                    .or_else(|| low.is_finite().then_some(low))
                    .unwrap_or(o);
                let hi = if high.is_finite() { high } else { o.max(cl) };
                let lo = if low.is_finite() { low } else { o.min(cl) };
                (o, hi, lo, cl)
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

fn candle_y_bounds(candles: &[Candle], is_log_y: bool) -> (f64, f64) {
    let mut auto_min = f64::INFINITY;
    let mut auto_pos_min = f64::INFINITY;
    let mut auto_max = f64::NEG_INFINITY;
    for c in candles {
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
        (if is_log_y { 1.0 } else { 0.0 }, 10.0)
    } else if is_log_y {
        let lo = if auto_pos_min.is_finite() {
            auto_pos_min
        } else {
            1.0
        };
        (lo, auto_max.max(lo * 1.01))
    } else {
        (auto_min, auto_max)
    }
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
    let cont_x = resolve_continuous_x(candles.len(), cfg.x_scale, None, |i| &candles[i].label);
    let warnings = cont_x.warning.into_iter().collect();

    // Step 1: Apply brush/zoom slicing BEFORE OHLC aggregation so repeated zooms reveal raw detail.
    let (base_offset, brushed_len, remapped) = compute_brush_window(candles.len(), cfg.brush_range);
    let ordered_buf: Vec<Candle>;
    let sliced: &[Candle] = if let Some(ref ord) = cont_x.order {
        ordered_buf = ord[base_offset..base_offset + brushed_len]
            .iter()
            .map(|&i| candles[i].clone())
            .collect();
        &ordered_buf
    } else if remapped {
        &candles[base_offset..base_offset + brushed_len]
    } else {
        candles
    };
    let brushed_x: Option<&[f64]> = cont_x
        .sorted_x
        .as_deref()
        .map(|xs| &xs[base_offset..base_offset + brushed_len]);

    // Step 2: Determine OHLC aggregation target via unified policy.
    let plot_w_est = (w - if cfg.show_axes { 64.0 } else { 30.0 }).max(40.0);
    let agg_target = resolve_downsample_cap(
        cfg.downsample_mode,
        cfg.max_points,
        plot_w_est,
        sliced.len(),
        true,
        1,
    );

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
    let active_x_owned: Option<Vec<f64>> = if agg_target.is_some() {
        brushed_x.map(|xs| {
            source_spans
                .iter()
                .map(|&(lo, _)| xs[lo.saturating_sub(base_offset).min(xs.len() - 1)])
                .collect()
        })
    } else {
        None
    };
    let active_x: Option<&[f64]> = active_x_owned.as_deref().or(brushed_x);

    let n = active_candles.len();
    if n == 0 {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let is_log_y = matches!(cfg.y_scale, YScaleKind::Log { .. });
    let (auto_min, auto_max) = candle_y_bounds(active_candles, is_log_y);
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
        cfg.effective_y_ticks(),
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

    let (x_scale, slot_w) = build_x_scale_and_slot(
        cont_x.kind,
        active_x,
        x_domain,
        n,
        pad_l,
        plot_w,
        true,
        true,
    );
    let x_at = |i: usize| match active_x {
        Some(xs) => x_scale.map(xs[i]),
        None => x_scale.map(i as f64),
    };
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
    emit_y_grid_and_ticks(
        &mut ops,
        &y_scale,
        &ticks,
        pad_l,
        plot_w,
        cfg.show_grid,
        cfg.show_axes,
        false,
        !y_domain.is_constrained(),
        cfg,
    );
    if cfg.show_axes {
        emit_x_axis_ticks(
            &mut ops,
            &x_scale,
            n,
            plot_w,
            h,
            false,
            cfg.x_formatter.as_ref(),
            x_at,
            |i| active_candles[i].label.clone(),
        );
    }

    let body_w = (slot_w * 0.54).clamp(4.0, 28.0);
    let lbl_open: Arc<str> = Arc::from("Open");
    let lbl_high: Arc<str> = Arc::from("High");
    let lbl_low: Arc<str> = Arc::from("Low");
    let lbl_close: Arc<str> = Arc::from("Close");
    let col_up: Arc<str> = Arc::from(Paint::CandleUp.as_svg().as_ref());
    let col_down: Arc<str> = Arc::from(Paint::CandleDown.as_svg().as_ref());

    for (i, c) in active_candles.iter().enumerate() {
        let cx = x_at(i);
        let all_nan = !c.open.is_finite()
            && !c.high.is_finite()
            && !c.low.is_finite()
            && !c.close.is_finite();
        if all_nan {
            hit_buckets.push(HitBucket {
                index: i,
                label: c.label.clone(),
                x: Some(cx),
                y: None,
                in_r: None,
                out_r: None,
                start_deg: None,
                end_deg: None,
                primary_value: None,
                rows: vec![
                    TooltipRow {
                        name: Arc::clone(&lbl_open),
                        color: Arc::clone(&col_up),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(cx),
                        py: None,
                        y_axis: YAxisSide::Left,
                    },
                    TooltipRow {
                        name: Arc::clone(&lbl_high),
                        color: Arc::clone(&col_up),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(cx),
                        py: None,
                        y_axis: YAxisSide::Left,
                    },
                    TooltipRow {
                        name: Arc::clone(&lbl_low),
                        color: Arc::clone(&col_up),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(cx),
                        py: None,
                        y_axis: YAxisSide::Left,
                    },
                    TooltipRow {
                        name: Arc::clone(&lbl_close),
                        color: Arc::clone(&col_up),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(cx),
                        py: None,
                        y_axis: YAxisSide::Left,
                    },
                ],
            });
            continue;
        }
        let (open, close) = match (c.open.is_finite(), c.close.is_finite()) {
            (true, true) => (c.open, c.close),
            (true, false) => (c.open, c.open),
            (false, true) => (c.close, c.close),
            (false, false) => {
                let fallback = if c.high.is_finite() && c.low.is_finite() {
                    (c.high + c.low) * 0.5
                } else if c.high.is_finite() {
                    c.high
                } else if c.low.is_finite() {
                    c.low
                } else {
                    domain_min
                };
                (fallback, fallback)
            }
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
        let y_high = y_scale.map(high);
        let y_low = y_scale.map(low);
        let y_open = y_scale.map(open);
        let y_close = y_scale.map(close);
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
                    value: None,
                    px: Some(cx),
                    py: Some(y_open),
                    y_axis: YAxisSide::Left,
                },
                TooltipRow {
                    name: Arc::clone(&lbl_high),
                    color: Arc::clone(&col_arc),
                    raw: high,
                    value: None,
                    px: Some(cx),
                    py: Some(y_high),
                    y_axis: YAxisSide::Left,
                },
                TooltipRow {
                    name: Arc::clone(&lbl_low),
                    color: Arc::clone(&col_arc),
                    raw: low,
                    value: None,
                    px: Some(cx),
                    py: Some(y_low),
                    y_axis: YAxisSide::Left,
                },
                TooltipRow {
                    name: Arc::clone(&lbl_close),
                    color: col_arc,
                    raw: close,
                    value: None,
                    px: Some(cx),
                    py: Some(y_close),
                    y_axis: YAxisSide::Left,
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
        y2_formatter: None,
        x_scale: Some(x_scale),
        y_scale: Some(y_scale),
        y2_scale: None,
        clip_marks: y_domain.is_constrained() || x_domain.is_constrained(),
        warnings,
    }
}
