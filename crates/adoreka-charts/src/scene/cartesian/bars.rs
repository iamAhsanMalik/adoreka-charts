//! Bar mark renderers for Cartesian charts: Grouped Bar (Dual Y-Axis), StackedBar
//! (with diverging positive/negative stacking), and DivergingBar.

use std::sync::Arc;

use crate::data::YAxisSide;
use crate::math::{push_f64_2, rounded_bar_path};

use super::{CartesianCtx, fmt_val};
use crate::scene::{HitBucket, Paint, SceneOp, TextAlign, TextKind, TooltipRow, palette_color};

pub(super) fn render_bars(
    ctx: &CartesianCtx<'_>,
    ops: &mut Vec<SceneOp>,
    hit_buckets: &mut [HitBucket],
) {
    let slot_w = ctx.bar_slot_w;
    let zero_y = if ctx.is_log_y {
        ctx.pad_t + ctx.plot_h
    } else {
        ctx.y_at(0.0)
    };
    let zero_y2 = if let Some(ref y2s) = ctx.y2_scale {
        if ctx.is_log_y2 {
            ctx.pad_t + ctx.plot_h
        } else {
            y2s.map(0.0)
        }
    } else {
        zero_y
    };

    if ctx.is_diverging {
        if let Some((s_name, _, _, _)) = ctx.visible.first() {
            let bar_w = (slot_w * 0.56).clamp(3.0, 38.0);
            let pos_col: Arc<str> = Arc::from(palette_color(&ctx.cfg.palette, 0));
            let neg_col: Arc<str> = Arc::from(palette_color(&ctx.cfg.palette, 3));
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
                let val = ctx.value_at(0, i);
                let v = if val.is_finite() { val } else { 0.0 };
                let x = ctx.x_at(i) - bar_w * 0.5;
                let y_val = ctx.y_at(v);
                let bh = zero_y - y_val;
                let col_arc = if v >= 0.0 {
                    Arc::clone(&pos_col)
                } else {
                    Arc::clone(&neg_col)
                };
                ops.push(SceneOp::Path {
                    d: rounded_bar_path(
                        x,
                        if v >= 0.0 { y_val } else { zero_y },
                        bar_w,
                        bh,
                        5.0,
                    ),
                    fill: Paint::Color(col_arc.to_string()),
                    fill_opacity: 1.0,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
                let txt = format!("{}{}", if v > 0.0 { "+" } else { "" }, fmt_val(ctx.cfg, v));
                if ctx.cfg.show_labels {
                    ops.push(SceneOp::Text {
                        x: ctx.x_at(i),
                        y: if v >= 0.0 {
                            (y_val - 6.0).max(ctx.pad_t + 10.0)
                        } else {
                            (y_val + 13.0).min(ctx.pad_t + ctx.plot_h - 4.0)
                        },
                        text: txt.clone(),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(s_name),
                    color: col_arc,
                    raw: v,
                    value: Some(txt),
                    px: Some(ctx.x_at(i)),
                    py: Some(y_val),
                });
            }
        }
    } else if ctx.is_stacked_bar {
        let bar_w = (slot_w * 0.58).clamp(3.0, 40.0);
        for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
            let x = ctx.x_at(i) - bar_w * 0.5;
            let mut pos_acc = 0.0;
            let mut neg_acc = 0.0;
            let top_pos_si = (0..ctx.visible.len()).rev().find(|&si| {
                let v = ctx.value_at(si, i);
                v.is_finite() && v > 0.0
            });
            let bot_neg_si = if ctx.is_log_y {
                None
            } else {
                (0..ctx.visible.len()).rev().find(|&si| {
                    let v = ctx.value_at(si, i);
                    v.is_finite() && v < 0.0
                })
            };
            for (si, (s_name, s_color, _, _)) in ctx.visible.iter().enumerate() {
                let raw_v = ctx.value_at(si, i);
                let v = if !raw_v.is_finite() {
                    0.0
                } else if ctx.is_log_y {
                    raw_v.max(0.0)
                } else {
                    raw_v
                };
                let (d, py_anchor) = if v >= 0.0 {
                    let y_top = ctx.y_at(pos_acc + v);
                    let y_bot = if ctx.is_log_y && pos_acc <= 0.0 {
                        ctx.pad_t + ctx.plot_h
                    } else {
                        ctx.y_at(pos_acc)
                    };
                    pos_acc += v;
                    let path_d = if Some(si) == top_pos_si {
                        rounded_bar_path(x, y_top, bar_w, y_bot - y_top, 5.0)
                    } else {
                        rect_path(x, y_top, bar_w, y_bot)
                    };
                    (path_d, y_top)
                } else {
                    let y_top = ctx.y_at(neg_acc);
                    let y_bot = ctx.y_at(neg_acc + v);
                    neg_acc += v;
                    let path_d = if Some(si) == bot_neg_si {
                        rounded_bar_path(x, y_top, bar_w, y_top - y_bot, 5.0)
                    } else {
                        rect_path(x, y_top, bar_w, y_bot)
                    };
                    (path_d, y_bot)
                };
                if v.abs() > 1e-12 {
                    ops.push(SceneOp::Path {
                        d,
                        fill: Paint::Color(s_color.to_string()),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(s_name),
                    color: Arc::clone(s_color),
                    raw: v,
                    value: ctx.cfg.y_formatter.as_ref().map(|f| f.format(v)),
                    px: Some(ctx.x_at(i)),
                    py: Some(py_anchor),
                });
            }
            if ctx.cfg.show_labels && pos_acc > 0.0 {
                ops.push(SceneOp::Text {
                    x: ctx.x_at(i),
                    y: (ctx.y_at(pos_acc) - 6.0).max(ctx.pad_t + 10.0),
                    text: fmt_val(ctx.cfg, pos_acc),
                    align: TextAlign::Middle,
                    kind: TextKind::Value,
                });
            }
            if ctx.cfg.show_labels && neg_acc < 0.0 {
                ops.push(SceneOp::Text {
                    x: ctx.x_at(i),
                    y: (ctx.y_at(neg_acc) + 13.0).min(ctx.pad_t + ctx.plot_h - 4.0),
                    text: fmt_val(ctx.cfg, neg_acc),
                    align: TextAlign::Middle,
                    kind: TextKind::Value,
                });
            }
        }
    } else {
        let group_w = (slot_w * 0.72).clamp(3.0, 54.0);
        let gap = if group_w > 12.0 { 4.0 } else { 1.0 };
        let sc = ctx.visible.len().max(1);
        let bar_w = ((group_w - gap * (sc - 1) as f64) / (sc as f64)).max(2.0);
        let actual_group_w = bar_w * (sc as f64) + gap * (sc - 1) as f64;
        for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
            let start_x = ctx.x_at(i) - actual_group_w * 0.5;
            for (si, (s_name, s_color, _, side)) in ctx.visible.iter().enumerate() {
                let raw_v = ctx.value_at(si, i);
                let v = if raw_v.is_finite() { raw_v } else { 0.0 };
                let x = start_x + (si as f64) * (bar_w + gap);
                let y = ctx.y_at_side(*side, v);
                let z_y = if *side == YAxisSide::Right {
                    zero_y2
                } else {
                    zero_y
                };
                let log_s = if *side == YAxisSide::Right {
                    ctx.is_log_y2
                } else {
                    ctx.is_log_y
                };
                let bar_y = if v >= 0.0 || log_s { y } else { z_y };
                ops.push(SceneOp::Path {
                    d: rounded_bar_path(x, bar_y, bar_w, z_y - y, 5.0),
                    fill: Paint::Color(s_color.to_string()),
                    fill_opacity: 1.0,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
                if ctx.cfg.show_labels {
                    let ly = if v >= 0.0 || log_s {
                        (y - 6.0).max(ctx.pad_t + 10.0)
                    } else {
                        (y + 13.0).min(ctx.pad_t + ctx.plot_h - 4.0)
                    };
                    ops.push(SceneOp::Text {
                        x: x + bar_w * 0.5,
                        y: ly,
                        text: ctx.fmt_for_side(*side, v),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(s_name),
                    color: Arc::clone(s_color),
                    raw: v,
                    value: ctx.custom_for_side(*side, v),
                    px: Some(x + bar_w * 0.5),
                    py: Some(y),
                });
            }
        }
    }
}

fn rect_path(x: f64, y_top: f64, bar_w: f64, y_bot: f64) -> String {
    let mut rect_d = String::with_capacity(48);
    rect_d.push('M');
    push_f64_2(&mut rect_d, x);
    rect_d.push(' ');
    push_f64_2(&mut rect_d, y_top);
    rect_d.push_str(" H");
    push_f64_2(&mut rect_d, x + bar_w);
    rect_d.push_str(" V");
    push_f64_2(&mut rect_d, y_bot);
    rect_d.push_str(" H");
    push_f64_2(&mut rect_d, x);
    rect_d.push_str(" Z");
    rect_d
}
