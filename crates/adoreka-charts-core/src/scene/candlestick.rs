//! Candlestick & OHLC Bar scene builder with brush-before-aggregation zoom, `u128` bucket math,
//! `Log` Y-scale & `Linear`/`Time` X-scale support, optional synchronized lower Volume pane,
//! technical-indicator overlay `ChartSeries` lines (SMA, EMA, Bollinger Bands), dynamic axis
//! padding, shared overlays, and `primary_value = Some(close)` for accurate analytics and peak callouts.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::data::{Candle, CandleStyle, ChartSeries, DEFAULT_PALETTE, YAxisSide};
use crate::math::{build_curve_path, rect_path, rounded_bar_path};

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

#[inline]
fn resolve_overlay_color<'a>(
    palette: &'a [String],
    explicit: Option<&'a str>,
    idx: usize,
) -> &'a str {
    if let Some(c) = explicit {
        return c;
    }
    if palette.is_empty() {
        DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()]
    } else {
        palette[idx % palette.len()].as_str()
    }
}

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

/// Aligns a per-candle numeric slice (volumes or overlay indicator values) through `cont_x.order`,
/// `brush_range`, and optional OHLC `source_spans`.
fn align_auxiliary_series(
    raw_len: usize,
    value_at_raw: impl Fn(usize) -> f64,
    order: Option<&[usize]>,
    base_offset: usize,
    brushed_len: usize,
    agg_spans: Option<&[(usize, usize)]>,
    sum_bucket: bool,
) -> Vec<f64> {
    let raw_index = |sorted_pos: usize| -> usize {
        order
            .and_then(|ord| ord.get(sorted_pos).copied())
            .unwrap_or(sorted_pos)
    };

    if let Some(spans) = agg_spans {
        let mut out = Vec::with_capacity(spans.len());
        for &(lo, hi) in spans {
            let start = lo.min(raw_len);
            let end = (hi + 1).min(raw_len);
            if sum_bucket {
                let mut sum = 0.0_f64;
                let mut any = false;
                for pos in start..end {
                    let v = value_at_raw(raw_index(pos));
                    if v.is_finite() && v >= 0.0 {
                        sum += v;
                        any = true;
                    }
                }
                out.push(if any && sum.is_finite() {
                    sum
                } else {
                    f64::NAN
                });
            } else {
                // Indicator overlays use the last finite value in the bucket (matching `close`).
                let mut last = f64::NAN;
                for pos in (start..end).rev() {
                    let v = value_at_raw(raw_index(pos));
                    if v.is_finite() {
                        last = v;
                        break;
                    }
                }
                out.push(last);
            }
        }
        out
    } else {
        (0..brushed_len)
            .map(|k| value_at_raw(raw_index(base_offset + k)))
            .collect()
    }
}

fn candle_y_bounds(candles: &[Candle], overlay_values: &[Vec<f64>], is_log_y: bool) -> (f64, f64) {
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
    for vals in overlay_values {
        for &v in vals {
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
    overlays: &[ChartSeries],
    hidden_series: &BTreeSet<String>,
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

    let agg_spans_opt = agg_target.map(|_| source_spans.as_slice());

    // Step 3: Align optional volumes and visible overlay indicator series to the active candles.
    let active_volumes: Vec<f64> = if cfg.candle_volumes.is_empty() {
        Vec::new()
    } else {
        align_auxiliary_series(
            candles.len(),
            |raw_i| cfg.candle_volumes.get(raw_i).copied().unwrap_or(f64::NAN),
            cont_x.order.as_deref(),
            base_offset,
            brushed_len,
            agg_spans_opt,
            true,
        )
    };
    let max_vol = active_volumes
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0_f64, f64::max);
    let has_volume_pane = max_vol > 0.0;

    let visible_overlays: Vec<(Arc<str>, Arc<str>, Vec<f64>)> = overlays
        .iter()
        .enumerate()
        .filter(|(_, s)| !hidden_series.contains(&s.name))
        .map(|(idx, s)| {
            let col = Arc::from(resolve_overlay_color(&cfg.palette, s.color.as_deref(), idx));
            let vals = align_auxiliary_series(
                candles.len(),
                |raw_i| s.points.get(raw_i).map(|p| p.value).unwrap_or(f64::NAN),
                cont_x.order.as_deref(),
                base_offset,
                brushed_len,
                agg_spans_opt,
                false,
            );
            (Arc::from(s.name.as_str()), col, vals)
        })
        .collect();

    let overlay_value_slices: Vec<Vec<f64>> = visible_overlays
        .iter()
        .map(|(_, _, vals)| vals.clone())
        .collect();

    let is_log_y = matches!(cfg.y_scale, YScaleKind::Log { .. });
    let (auto_min, auto_max) = candle_y_bounds(active_candles, &overlay_value_slices, is_log_y);
    let pad_t = 20.0;
    let pad_b = if cfg.show_axes { 28.0 } else { 10.0 };
    let total_plot_h = (h - pad_t - pad_b).max(30.0);

    // Dedicated lower volume pane (~22% height) separated by a crisp divider when volumes exist.
    let (price_h, vol_pane): (f64, Option<(f64, f64)>) = if has_volume_pane && total_plot_h >= 72.0
    {
        let gap = 10.0;
        let vh = (total_plot_h * 0.22).clamp(16.0, 64.0);
        let ph = (total_plot_h - vh - gap).max(24.0);
        (ph, Some((pad_t + ph + gap, vh)))
    } else {
        (total_plot_h, None)
    };

    let (y_scale, ticks) = build_y_scale(
        cfg.y_scale,
        y_domain,
        auto_min,
        auto_max,
        false,
        false,
        pad_t,
        price_h,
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
        h: total_plot_h,
    };
    let price_box = PlotBox {
        x: pad_l,
        y: pad_t,
        w: plot_w,
        h: price_h,
    };

    let mut ops = Vec::with_capacity(
        ticks.len() * 2
            + n * 5
            + visible_overlays.len()
            + cfg.reference_bands.len() * 2
            + cfg.reference_lines.len() * 2,
    );
    let mut hit_buckets = Vec::with_capacity(n);

    render_reference_bands(&cfg.reference_bands, price_box, &y_scale, None, &mut ops);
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
    if let Some((vol_top, _)) = vol_pane {
        let div_y = vol_top - 5.0;
        ops.push(SceneOp::Line {
            x1: pad_l,
            y1: div_y,
            x2: pad_l + plot_w,
            y2: div_y,
            stroke: Paint::Grid,
            stroke_width: 1.0,
            dashed: false,
        });
    }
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
    let vol_w = (slot_w * 0.58).clamp(2.0, 28.0);
    let tick_w = (body_w * 0.5).max(2.5);
    let is_ohlc_bar = cfg.candle_style == CandleStyle::OhlcBar;

    let lbl_open: Arc<str> = Arc::from("Open");
    let lbl_high: Arc<str> = Arc::from("High");
    let lbl_low: Arc<str> = Arc::from("Low");
    let lbl_close: Arc<str> = Arc::from("Close");
    let lbl_vol: Arc<str> = Arc::from("Volume");
    let col_up: Arc<str> = Arc::from(Paint::CandleUp.as_svg().as_ref());
    let col_down: Arc<str> = Arc::from(Paint::CandleDown.as_svg().as_ref());

    for (i, c) in active_candles.iter().enumerate() {
        let cx = x_at(i);
        let all_nan = !c.open.is_finite()
            && !c.high.is_finite()
            && !c.low.is_finite()
            && !c.close.is_finite();
        if all_nan {
            let mut rows = vec![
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
            ];
            if has_volume_pane {
                rows.push(TooltipRow {
                    name: Arc::clone(&lbl_vol),
                    color: Arc::clone(&col_up),
                    raw: f64::NAN,
                    value: Some("—".to_string()),
                    px: Some(cx),
                    py: None,
                    y_axis: YAxisSide::Left,
                });
            }
            for (name, col, _) in &visible_overlays {
                rows.push(TooltipRow {
                    name: Arc::clone(name),
                    color: Arc::clone(col),
                    raw: f64::NAN,
                    value: Some("—".to_string()),
                    px: Some(cx),
                    py: None,
                    y_axis: YAxisSide::Left,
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
                primary_value: None,
                rows,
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
            c.high.max(open.max(close))
        } else {
            open.max(close)
        };
        let low = if c.low.is_finite() {
            c.low.min(open.min(close))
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

        if is_ohlc_bar {
            ops.push(SceneOp::Line {
                x1: cx,
                y1: y_high,
                x2: cx,
                y2: y_low,
                stroke: paint.clone(),
                stroke_width: 1.8,
                dashed: false,
            });
            ops.push(SceneOp::Line {
                x1: cx - tick_w,
                y1: y_open,
                x2: cx,
                y2: y_open,
                stroke: paint.clone(),
                stroke_width: 1.8,
                dashed: false,
            });
            ops.push(SceneOp::Line {
                x1: cx,
                y1: y_close,
                x2: cx + tick_w,
                y2: y_close,
                stroke: paint.clone(),
                stroke_width: 1.8,
                dashed: false,
            });
        } else {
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
                    fill: paint.clone(),
                    fill_opacity: 0.92,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
            }
        }

        // Render synchronized volume bar in dedicated lower pane.
        let vol_val = active_volumes.get(i).copied().unwrap_or(f64::NAN);
        if let Some((vol_top, vol_h)) = vol_pane
            && vol_val.is_finite()
            && vol_val > 0.0
        {
            let ratio = (vol_val / max_vol).clamp(0.0, 1.0);
            let bar_h = (ratio * vol_h).max(1.5);
            let bar_y = vol_top + vol_h - bar_h;
            let vd = rect_path(cx - vol_w * 0.5, bar_y, vol_w, vol_top + vol_h);
            if !vd.is_empty() {
                ops.push(SceneOp::Path {
                    d: vd,
                    fill: paint,
                    fill_opacity: 0.52,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
            }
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

        let mut rows =
            Vec::with_capacity(4 + usize::from(has_volume_pane) + visible_overlays.len());
        rows.push(TooltipRow {
            name: Arc::clone(&lbl_open),
            color: Arc::clone(&col_arc),
            raw: open,
            value: None,
            px: Some(cx),
            py: Some(y_open),
            y_axis: YAxisSide::Left,
        });
        rows.push(TooltipRow {
            name: Arc::clone(&lbl_high),
            color: Arc::clone(&col_arc),
            raw: high,
            value: None,
            px: Some(cx),
            py: Some(y_high),
            y_axis: YAxisSide::Left,
        });
        rows.push(TooltipRow {
            name: Arc::clone(&lbl_low),
            color: Arc::clone(&col_arc),
            raw: low,
            value: None,
            px: Some(cx),
            py: Some(y_low),
            y_axis: YAxisSide::Left,
        });
        rows.push(TooltipRow {
            name: Arc::clone(&lbl_close),
            color: Arc::clone(&col_arc),
            raw: close,
            value: None,
            px: Some(cx),
            py: Some(y_close),
            y_axis: YAxisSide::Left,
        });
        if has_volume_pane {
            rows.push(TooltipRow {
                name: Arc::clone(&lbl_vol),
                color: col_arc,
                raw: vol_val,
                value: if vol_val.is_finite() {
                    Some(crate::scene::format_compact_number(vol_val))
                } else {
                    Some("—".to_string())
                },
                px: Some(cx),
                py: None,
                y_axis: YAxisSide::Left,
            });
        }
        for (name, col, vals) in &visible_overlays {
            let ov = vals.get(i).copied().unwrap_or(f64::NAN);
            rows.push(TooltipRow {
                name: Arc::clone(name),
                color: Arc::clone(col),
                raw: ov,
                value: if ov.is_finite() {
                    None
                } else {
                    Some("—".to_string())
                },
                px: Some(cx),
                py: if ov.is_finite() {
                    Some(y_scale.map(ov))
                } else {
                    None
                },
                y_axis: YAxisSide::Left,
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
            rows,
        });
    }

    // Render technical-indicator overlay lines (SMA, EMA, Bollinger Bands) on top of price bars.
    for (_, col, vals) in &visible_overlays {
        let pts: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let v = vals.get(i).copied().unwrap_or(f64::NAN);
                if v.is_finite() {
                    (x_at(i), y_scale.map(v))
                } else {
                    (x_at(i), f64::NAN)
                }
            })
            .collect();
        let d = build_curve_path(&pts, cfg.curve);
        if !d.is_empty() {
            ops.push(SceneOp::Path {
                d,
                fill: Paint::None,
                fill_opacity: 0.0,
                stroke: Paint::Color(Arc::clone(col)),
                stroke_width: 1.6,
            });
        }
    }

    render_reference_lines(&cfg.reference_lines, price_box, &y_scale, None, &mut ops);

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
