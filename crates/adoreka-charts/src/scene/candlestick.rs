//! Candlestick (OHLC) scene builder with `y_domain` clipping, `y_formatter`,
//! `ReferenceLine`/`ReferenceBand` support, and non-finite guards.

use std::borrow::Cow;
use std::sync::Arc;

use crate::data::{Candle, DownsampleMode};
use crate::math::{nice_ticks, push_f64_2, rounded_bar_path};

use super::{
    HitBucket, HitMode, Paint, PlotBox, Scale, SceneConfig, SceneIr, SceneOp, SceneStats,
    TextAlign, TextKind, TooltipRow, empty_scene, format_compact_number,
};

#[inline]
fn fmt_val(cfg: &SceneConfig, v: f64) -> String {
    match &cfg.y_formatter {
        Some(f) => f.format(v),
        None => format_compact_number(v),
    }
}

/// OHLC-preserving bucket aggregation: merges contiguous candle windows while preserving
/// first open, maximum high, minimum low, and last close in each bucket.
fn aggregate_candles_ohlc(candles: &[Candle], target: usize) -> Vec<Candle> {
    let n = candles.len();
    let buckets = target.max(1).min(n);
    let mut out = Vec::with_capacity(buckets);
    for bi in 0..buckets {
        let start = (bi * n) / buckets;
        let end = (((bi + 1) * n) / buckets).max(start + 1).min(n);
        let slice = &candles[start..end];
        let open = slice
            .iter()
            .find_map(|c| c.open.is_finite().then_some(c.open))
            .unwrap_or(slice[0].open);
        let close = slice
            .iter()
            .rev()
            .find_map(|c| c.close.is_finite().then_some(c.close))
            .unwrap_or(slice[slice.len() - 1].close);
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
        if !high.is_finite() {
            high = open.max(close);
        }
        if !low.is_finite() {
            low = open.min(close);
        }
        out.push(Candle {
            label: slice[0].label.clone(),
            open,
            high,
            low,
            close,
        });
    }
    out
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

    let candles_cow: Cow<'_, [Candle]> = match (cfg.downsample_mode, cfg.max_points) {
        (DownsampleMode::None, _) => Cow::Borrowed(candles),
        (_, Some(cap)) if cap >= 1 && candles.len() > cap => {
            Cow::Owned(aggregate_candles_ohlc(candles, cap))
        }
        _ => Cow::Borrowed(candles),
    };
    let candles: &[Candle] = candles_cow.as_ref();

    let pad_l = if cfg.show_axes { 48.0 } else { 14.0 };
    let pad_r = 16.0;
    let pad_t = 20.0;
    let pad_b = if cfg.show_axes { 28.0 } else { 10.0 };
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(30.0);

    let mut auto_min = f64::INFINITY;
    let mut auto_max = f64::NEG_INFINITY;
    for c in candles {
        for v in [c.open, c.high, c.low, c.close] {
            if v.is_finite() {
                auto_min = auto_min.min(v);
                auto_max = auto_max.max(v);
            }
        }
    }
    if !auto_min.is_finite() || !auto_max.is_finite() {
        auto_min = 0.0;
        auto_max = 10.0;
    }

    let raw_min = cfg.y_domain.min.unwrap_or(auto_min);
    let raw_max = cfg.y_domain.max.unwrap_or(auto_max);
    let nice = nice_ticks(raw_min, raw_max, 4);
    let domain_min = cfg
        .y_domain
        .min
        .unwrap_or_else(|| nice.first().copied().unwrap_or(raw_min));
    let domain_max = cfg
        .y_domain
        .max
        .unwrap_or_else(|| nice.last().copied().unwrap_or(raw_max))
        .max(domain_min + 1e-6);

    let y_scale = Scale::Linear {
        domain_min,
        domain_max,
        range_start: pad_t + plot_h,
        range_end: pad_t,
    };
    let ticks = if cfg.y_domain.is_constrained() {
        y_scale.ticks_in_domain(4)
    } else {
        nice
    };

    let n = candles.len();
    let x_scale = Scale::Category {
        count: n,
        range_start: pad_l,
        range_end: pad_l + plot_w,
        padded: true,
    };
    let x_at = |i: usize| -> f64 { x_scale.map(i as f64) };
    let y_at = |v: f64| -> f64 { y_scale.map(v) };

    let mut ops = Vec::with_capacity(
        ticks.len() * 2 + n * 4 + cfg.reference_bands.len() * 2 + cfg.reference_lines.len() * 2,
    );
    let mut hit_buckets = Vec::with_capacity(n);

    // Reference bands (drawn behind gridlines and candles)
    for band in &cfg.reference_bands {
        if !band.from.is_finite() || !band.to.is_finite() {
            continue;
        }
        let y1 = y_at(band.from).clamp(pad_t, pad_t + plot_h);
        let y2 = y_at(band.to).clamp(pad_t, pad_t + plot_h);
        let top = y1.min(y2);
        let bot = y1.max(y2);
        if (bot - top).abs() < 0.5 {
            continue;
        }
        let mut d = String::with_capacity(48);
        d.push('M');
        push_f64_2(&mut d, pad_l);
        d.push(' ');
        push_f64_2(&mut d, top);
        d.push_str(" H");
        push_f64_2(&mut d, pad_l + plot_w);
        d.push_str(" V");
        push_f64_2(&mut d, bot);
        d.push_str(" H");
        push_f64_2(&mut d, pad_l);
        d.push_str(" Z");
        let col = band.color.clone().unwrap_or_else(|| "#6366f1".to_string());
        ops.push(SceneOp::Path {
            d,
            fill: Paint::Color(col),
            fill_opacity: band.opacity,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        if let Some(ref lbl) = band.label {
            ops.push(SceneOp::Text {
                x: pad_l + plot_w - 6.0,
                y: top + 12.0,
                text: lbl.clone(),
                align: TextAlign::End,
                kind: TextKind::Axis,
            });
        }
    }

    if cfg.show_grid || cfg.show_axes {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = y_at(t);
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: pad_l,
                    y1: y,
                    x2: pad_l + plot_w,
                    y2: y,
                    stroke: if ti == 0 && !cfg.y_domain.is_constrained() {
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
                    text: fmt_val(cfg, t),
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    if cfg.show_axes {
        let max_labels = ((plot_w / 68.0).floor() as usize).max(2);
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
                text: candles[i].label.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
            i += step;
        }
    }

    let slot_w = plot_w / n as f64;
    let body_w = (slot_w * 0.54).clamp(4.0, 28.0);
    let lbl_open: Arc<str> = Arc::from("Open");
    let lbl_high: Arc<str> = Arc::from("High");
    let lbl_low: Arc<str> = Arc::from("Low");
    let lbl_close: Arc<str> = Arc::from("Close");
    let col_up: Arc<str> = Arc::from(Paint::CandleUp.as_svg().as_ref());
    let col_down: Arc<str> = Arc::from(Paint::CandleDown.as_svg().as_ref());

    for (i, c) in candles.iter().enumerate() {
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
        ops.push(SceneOp::Path {
            d: rounded_bar_path(cx - body_w * 0.5, body_top, body_w, body_h, 2.5),
            fill: paint,
            fill_opacity: 0.92,
            stroke: Paint::None,
            stroke_width: 0.0,
        });

        if cfg.show_labels && n <= 16 {
            ops.push(SceneOp::Text {
                x: cx,
                y: (y_high - 6.0).max(pad_t + 10.0),
                text: fmt_val(cfg, close),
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

    // Reference threshold lines (e.g., support / resistance price levels)
    for rl in &cfg.reference_lines {
        if !rl.value.is_finite() {
            continue;
        }
        let y = y_at(rl.value);
        if y < pad_t - 4.0 || y > pad_t + plot_h + 4.0 {
            continue;
        }
        let col = rl.color.clone().unwrap_or_else(|| "#f59e0b".to_string());
        ops.push(SceneOp::Line {
            x1: pad_l,
            y1: y,
            x2: pad_l + plot_w,
            y2: y,
            stroke: Paint::Color(col),
            stroke_width: 1.4,
            dashed: rl.dashed,
        });
        if let Some(ref lbl) = rl.label {
            ops.push(SceneOp::Text {
                x: pad_l + plot_w - 4.0,
                y: (y - 5.0).max(pad_t + 10.0),
                text: lbl.clone(),
                align: TextAlign::End,
                kind: TextKind::Value,
            });
        }
    }

    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: pad_l,
            y: pad_t,
            w: plot_w,
            h: plot_h,
        },
        ops,
        gradients: Vec::new(),
        hit_buckets,
        hit_mode: HitMode::CartesianX,
        stats: SceneStats::default(),
        formatter: cfg.y_formatter.clone(),
        clip_marks: cfg.y_domain.is_constrained(),
    }
}
