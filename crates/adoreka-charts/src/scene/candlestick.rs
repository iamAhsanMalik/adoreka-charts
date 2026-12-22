//! OHLC Candlestick scene builder.

use std::sync::Arc;

use crate::data::{Candle, format_number};
use crate::math::{nice_ticks, rounded_bar_path};

use super::{
    HitBucket, HitMode, Paint, PlotBox, SceneConfig, SceneIr, SceneOp, SceneStats, TextAlign,
    TextKind, TooltipRow, empty_scene,
};

pub(crate) fn build_candlestick_scene(
    candles: &[Candle],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    if candles.is_empty() {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let pad_l = 52.0;
    let pad_r = 16.0;
    let pad_t = 16.0;
    let pad_b = 28.0;
    let plot_w = (w - pad_l - pad_r).max(80.0);
    let plot_h = (h - pad_t - pad_b).max(40.0);
    let lo = candles
        .iter()
        .filter_map(|c| c.low.is_finite().then_some(c.low))
        .fold(f64::INFINITY, f64::min);
    let hi = candles
        .iter()
        .filter_map(|c| c.high.is_finite().then_some(c.high))
        .fold(f64::NEG_INFINITY, f64::max);
    let ticks = nice_ticks(lo, hi, 4);
    let y_min = ticks.first().copied().unwrap_or(lo);
    let y_max = ticks.last().copied().unwrap_or(hi).max(y_min + 1e-6);
    let y_at = |v: f64| pad_t + plot_h - ((v - y_min) / (y_max - y_min)) * plot_h;
    let slot_w = plot_w / (candles.len() as f64);
    let body_w = (slot_w * 0.56).clamp(4.0, 18.0);

    let mut ops = Vec::with_capacity(candles.len() * 3 + ticks.len() * 2);
    let mut hit_buckets = Vec::with_capacity(candles.len());

    if cfg.show_grid || cfg.show_axes {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = y_at(t);
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: pad_l,
                    y1: y,
                    x2: pad_l + plot_w,
                    y2: y,
                    stroke: if ti == 0 {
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
                    text: format_number(t),
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    let max_x_labels = ((plot_w / 68.0).floor() as usize).max(2);
    let x_step = if candles.len() > max_x_labels {
        candles.len().div_ceil(max_x_labels)
    } else {
        1
    };

    let lbl_open: Arc<str> = Arc::from("Open");
    let lbl_high: Arc<str> = Arc::from("High");
    let lbl_low: Arc<str> = Arc::from("Low");
    let lbl_close: Arc<str> = Arc::from("Close");
    let col_up: Arc<str> = Arc::from(Paint::CandleUp.as_svg().as_ref());
    let col_down: Arc<str> = Arc::from(Paint::CandleDown.as_svg().as_ref());
    let col_green: Arc<str> = Arc::from("#22c55e");
    let col_red: Arc<str> = Arc::from("#f43f5e");

    for (i, c) in candles.iter().enumerate() {
        let open = if c.open.is_finite() { c.open } else { y_min };
        let close = if c.close.is_finite() { c.close } else { y_min };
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
        let cx = pad_l + (i as f64 + 0.5) * slot_w;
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

        ops.push(SceneOp::Line {
            x1: cx,
            y1: y_at(high),
            x2: cx,
            y2: y_at(low),
            stroke: paint.clone(),
            stroke_width: 1.5,
            dashed: false,
        });
        let top = y_at(open.max(close));
        let bot = y_at(open.min(close));
        ops.push(SceneOp::Path {
            d: rounded_bar_path(cx - body_w * 0.5, top, body_w, (bot - top).max(2.0), 2.0),
            fill: paint,
            fill_opacity: 1.0,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        if cfg.show_axes && i % x_step == 0 {
            ops.push(SceneOp::Text {
                x: cx,
                y: h - 8.0,
                text: c.label.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
        if cfg.show_labels && candles.len() <= 12 {
            ops.push(SceneOp::Text {
                x: cx,
                y: (y_at(high) - 6.0).max(pad_t + 10.0),
                text: format_number(close),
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
                    raw: c.open,
                    value: None,
                    px: Some(cx),
                    py: Some(y_at(c.open)),
                },
                TooltipRow {
                    name: Arc::clone(&lbl_high),
                    color: Arc::clone(&col_green),
                    raw: c.high,
                    value: None,
                    px: Some(cx),
                    py: Some(y_at(c.high)),
                },
                TooltipRow {
                    name: Arc::clone(&lbl_low),
                    color: Arc::clone(&col_red),
                    raw: c.low,
                    value: None,
                    px: Some(cx),
                    py: Some(y_at(c.low)),
                },
                TooltipRow {
                    name: Arc::clone(&lbl_close),
                    color: col_arc,
                    raw: c.close,
                    value: None,
                    px: Some(cx),
                    py: Some(y_at(c.close)),
                },
            ],
        });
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
    }
}
