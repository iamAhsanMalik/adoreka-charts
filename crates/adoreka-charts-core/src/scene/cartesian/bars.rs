//! Bar mark renderers for Cartesian charts: Grouped Bar (Dual Y-Axis), StackedBar
//! (with diverging positive/negative stacking), and DivergingBar.

use std::sync::Arc;

use crate::data::YAxisSide;
use crate::math::{WaterfallStepKind, rect_path, rounded_bar_path};

use super::super::{
    HitBucket, Paint, SceneOp, TextAlign, TextKind, TooltipRow, format_opt, palette_color,
};
use super::prepare::CartesianCtx;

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

    if ctx.is_waterfall {
        if let Some(s) = ctx.visible.first() {
            let bar_w = (slot_w * 0.56).clamp(3.0, 38.0);
            let total_col: Arc<str> = Arc::from(palette_color(&ctx.cfg.palette, 0));
            let up_col: Arc<str> = Arc::from(Paint::CandleUp.as_svg().as_ref());
            let down_col: Arc<str> = Arc::from(Paint::CandleDown.as_svg().as_ref());
            let lbl_total: Arc<str> = Arc::from("Total");
            let mut prev_right: Option<(f64, f64)> = None;

            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
                let Some(&step) = ctx.waterfall_steps.get(i) else {
                    continue;
                };
                let cx = ctx.x_at(i);
                let x = cx - bar_w * 0.5;
                if !step.end.is_finite() {
                    prev_right = None;
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(&s.name),
                        color: Arc::clone(&up_col),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(cx),
                        py: None,
                        y_axis: s.y_axis,
                    });
                    continue;
                }

                let y_start = if ctx.is_log_y && step.start <= 0.0 {
                    ctx.pad_t + ctx.plot_h
                } else {
                    ctx.y_at(step.start)
                };
                let y_end = if ctx.is_log_y && step.end <= 0.0 {
                    ctx.pad_t + ctx.plot_h
                } else {
                    ctx.y_at(step.end)
                };

                // Bridge connector from previous bar's ending level to this bar's top/start level.
                if let Some((px_right, py_level)) = prev_right
                    && x > px_right + 0.5
                {
                    ops.push(SceneOp::Line {
                        x1: px_right,
                        y1: py_level,
                        x2: x,
                        y2: py_level,
                        stroke: Paint::GridStrong,
                        stroke_width: 1.0,
                        dashed: true,
                    });
                }

                let (paint, col_arc) = match step.kind {
                    WaterfallStepKind::Increase => (Paint::CandleUp, Arc::clone(&up_col)),
                    WaterfallStepKind::Decrease => (Paint::CandleDown, Arc::clone(&down_col)),
                    WaterfallStepKind::Total => {
                        (Paint::Color(Arc::clone(&total_col)), Arc::clone(&total_col))
                    }
                };

                let top = y_start.min(y_end);
                let bh = (y_start - y_end).abs().max(2.0);
                let d = rounded_bar_path(x, top, bar_w, bh, 4.0);
                if !d.is_empty() {
                    ops.push(SceneOp::Path {
                        d,
                        fill: paint,
                        fill_opacity: 0.94,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                }

                let val_txt = match step.kind {
                    WaterfallStepKind::Total => format_opt(ctx.cfg.y_formatter.as_ref(), step.end),
                    _ => format_signed_label(
                        format_opt(ctx.cfg.y_formatter.as_ref(), step.delta),
                        step.delta,
                    ),
                };

                if ctx.cfg.show_labels && ctx.n <= 24 {
                    let is_upward = match step.kind {
                        WaterfallStepKind::Total => step.end >= 0.0,
                        WaterfallStepKind::Increase => true,
                        WaterfallStepKind::Decrease => false,
                    };
                    let ly = if is_upward {
                        (top - 6.0).max(ctx.pad_t + 10.0)
                    } else {
                        (top + bh + 13.0).min(ctx.pad_t + ctx.plot_h - 4.0)
                    };
                    ops.push(SceneOp::Text {
                        x: cx,
                        y: ly,
                        text: val_txt.clone(),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }

                bucket.primary_value = match step.kind {
                    // Total/subtotal bars summarize prior deltas; mark NaN so `finalize_stats`
                    // excludes them from sum/average/rank/share without double-counting, while
                    // keeping the running balance in `bucket.rows[0].raw`.
                    WaterfallStepKind::Total => Some(f64::NAN),
                    WaterfallStepKind::Increase | WaterfallStepKind::Decrease => Some(step.delta),
                };
                match step.kind {
                    WaterfallStepKind::Total => {
                        bucket.rows.push(TooltipRow {
                            name: Arc::clone(&lbl_total),
                            color: col_arc,
                            raw: step.end,
                            value: Some(val_txt),
                            px: Some(cx),
                            py: Some(y_end),
                            y_axis: s.y_axis,
                        });
                    }
                    _ => {
                        bucket.rows.push(TooltipRow {
                            name: Arc::clone(&s.name),
                            color: col_arc,
                            raw: step.delta,
                            value: Some(val_txt),
                            px: Some(cx),
                            py: Some(y_end),
                            y_axis: s.y_axis,
                        });
                        bucket.rows.push(TooltipRow {
                            name: Arc::clone(&lbl_total),
                            color: Arc::clone(&total_col),
                            raw: step.end,
                            value: None,
                            px: Some(cx),
                            py: Some(y_end),
                            y_axis: s.y_axis,
                        });
                    }
                }
                prev_right = Some((x + bar_w, y_end));
            }
        }
        return;
    }

    if ctx.is_diverging {
        if let Some(s) = ctx.visible.first() {
            let bar_w = (slot_w * 0.56).clamp(3.0, 38.0);
            let pos_col: Arc<str> = Arc::from(palette_color(&ctx.cfg.palette, 0));
            let neg_col: Arc<str> = Arc::from(palette_color(&ctx.cfg.palette, 3));
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
                let raw_v = ctx.value_at(0, i);
                if !raw_v.is_finite() {
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(&s.name),
                        color: Arc::clone(&pos_col),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(ctx.x_at(i)),
                        py: None,
                        y_axis: s.y_axis,
                    });
                    continue;
                }
                let v = raw_v;
                let x = ctx.x_at(i) - bar_w * 0.5;
                let y_val = ctx.y_at(v);
                let bh = zero_y - y_val;
                let col_arc = if v >= 0.0 {
                    Arc::clone(&pos_col)
                } else {
                    Arc::clone(&neg_col)
                };
                let d = rounded_bar_path(x, if v >= 0.0 { y_val } else { zero_y }, bar_w, bh, 5.0);
                if !d.is_empty() {
                    ops.push(SceneOp::Path {
                        d,
                        fill: Paint::Color(Arc::clone(&col_arc)),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                }
                let txt = format_signed_label(format_opt(ctx.cfg.y_formatter.as_ref(), v), v);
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
                    name: Arc::clone(&s.name),
                    color: col_arc,
                    raw: v,
                    value: Some(txt),
                    px: Some(ctx.x_at(i)),
                    py: Some(y_val),
                    y_axis: s.y_axis,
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
            for (si, s) in ctx.visible.iter().enumerate() {
                let raw_v = ctx.value_at(si, i);
                if !raw_v.is_finite() {
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(&s.name),
                        color: Arc::clone(&s.color),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(ctx.x_at(i)),
                        py: None,
                        y_axis: s.y_axis,
                    });
                    continue;
                }
                let v = if ctx.is_log_y { raw_v.max(0.0) } else { raw_v };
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
                if v.abs() > 1e-12 && !d.is_empty() {
                    ops.push(SceneOp::Path {
                        d,
                        fill: Paint::Color(Arc::clone(&s.color)),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(&s.name),
                    color: Arc::clone(&s.color),
                    raw: v,
                    value: None,
                    px: Some(ctx.x_at(i)),
                    py: Some(py_anchor),
                    y_axis: s.y_axis,
                });
            }
            if ctx.cfg.show_labels && pos_acc > 0.0 {
                ops.push(SceneOp::Text {
                    x: ctx.x_at(i),
                    y: (ctx.y_at(pos_acc) - 6.0).max(ctx.pad_t + 10.0),
                    text: format_opt(ctx.cfg.y_formatter.as_ref(), pos_acc),
                    align: TextAlign::Middle,
                    kind: TextKind::Value,
                });
            }
            if ctx.cfg.show_labels && neg_acc < 0.0 {
                ops.push(SceneOp::Text {
                    x: ctx.x_at(i),
                    y: (ctx.y_at(neg_acc) + 13.0).min(ctx.pad_t + ctx.plot_h - 4.0),
                    text: format_opt(ctx.cfg.y_formatter.as_ref(), neg_acc),
                    align: TextAlign::Middle,
                    kind: TextKind::Value,
                });
            }
        }
    } else {
        let max_group_w = if slot_w.is_finite() {
            slot_w.clamp(0.0, 54.0)
        } else {
            0.0
        };
        let group_w = (slot_w * 0.72).clamp(max_group_w.min(3.0), max_group_w);
        let sc = ctx.visible.len().max(1);
        let raw_per = group_w / (sc as f64);
        let gap = if raw_per > 8.0 {
            3.0
        } else if raw_per > 4.0 {
            1.0
        } else {
            0.0
        };
        let bar_w = ((group_w - gap * (sc - 1) as f64) / (sc as f64)).max(1.0);
        let actual_group_w = bar_w * (sc as f64) + gap * (sc - 1) as f64;
        for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
            let start_x = ctx.x_at(i) - actual_group_w * 0.5;
            for (si, s) in ctx.visible.iter().enumerate() {
                let side = s.y_axis;
                let raw_v = ctx.value_at(si, i);
                let x = start_x + (si as f64) * (bar_w + gap);
                if !raw_v.is_finite() {
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(&s.name),
                        color: Arc::clone(&s.color),
                        raw: f64::NAN,
                        value: Some("—".to_string()),
                        px: Some(x + bar_w * 0.5),
                        py: None,
                        y_axis: side,
                    });
                    continue;
                }
                let v = raw_v;
                let y = ctx.y_at_side(side, v);
                let z_y = if side == YAxisSide::Right {
                    zero_y2
                } else {
                    zero_y
                };
                let log_s = if side == YAxisSide::Right {
                    ctx.is_log_y2
                } else {
                    ctx.is_log_y
                };
                let bar_y = if v >= 0.0 || log_s { y } else { z_y };
                let d = rounded_bar_path(x, bar_y, bar_w, z_y - y, 5.0);
                if !d.is_empty() {
                    ops.push(SceneOp::Path {
                        d,
                        fill: Paint::Color(Arc::clone(&s.color)),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                }
                if ctx.cfg.show_labels {
                    let ly = if v >= 0.0 || log_s {
                        (y - 6.0).max(ctx.pad_t + 10.0)
                    } else {
                        (y + 13.0).min(ctx.pad_t + ctx.plot_h - 4.0)
                    };
                    ops.push(SceneOp::Text {
                        x: x + bar_w * 0.5,
                        y: ly,
                        text: ctx.fmt_for_side(side, v),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(&s.name),
                    color: Arc::clone(&s.color),
                    raw: v,
                    value: None,
                    px: Some(x + bar_w * 0.5),
                    py: Some(y),
                    y_axis: side,
                });
            }
        }
    }
}

/// Prepends `+` to positive values unless the custom formatter already emitted a leading sign.
fn format_signed_label(formatted: String, value: f64) -> String {
    if value > 0.0 && !formatted.starts_with('+') && !formatted.starts_with('-') {
        format!("+{formatted}")
    } else {
        formatted
    }
}

#[cfg(test)]
mod tests {
    use super::format_signed_label;

    #[test]
    fn signed_label_does_not_double_prefix_plus() {
        assert_eq!(format_signed_label("+$54k".into(), 54.0), "+$54k");
        assert_eq!(format_signed_label("$54k".into(), 54.0), "+$54k");
        assert_eq!(format_signed_label("-$18k".into(), -18.0), "-$18k");
        assert_eq!(format_signed_label("0".into(), 0.0), "0");
    }
}
