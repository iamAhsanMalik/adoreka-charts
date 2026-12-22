//! Line, Area, StackedArea, StackedAreaExpanded, Scatter, and Sparkline mark renderers
//! with Dual Y-Axis scaling, `NaN` gap splitting (including stacked bands), and multi-series labels.

use std::sync::Arc;

use crate::data::{ChartKind, YAxisSide};
use crate::math::{build_area_band_path, build_curve_path};

use super::super::{HitBucket, LinearGradientDef, Paint, SceneOp, TextAlign, TextKind, TooltipRow};
use super::prepare::CartesianCtx;

pub(super) fn render_lines_areas_scatter(
    ctx: &CartesianCtx<'_>,
    ops: &mut Vec<SceneOp>,
    gradients: &mut Vec<LinearGradientDef>,
    hit_buckets: &mut [HitBucket],
) {
    let mut cum = if ctx.is_stacked_area {
        vec![0.0_f64; ctx.n]
    } else {
        Vec::new()
    };
    let has_area = matches!(
        ctx.cfg.kind,
        ChartKind::Area
            | ChartKind::StackedArea
            | ChartKind::StackedAreaExpanded
            | ChartKind::Sparkline
    );
    let y_base = ctx.y_at(ctx.y_min);
    let y2_base = ctx.pad_t + ctx.plot_h;

    for (si, s) in ctx.visible.iter().enumerate() {
        let side = s.y_axis;
        let mut top_pts = Vec::with_capacity(ctx.n);
        let mut bot_pts = if has_area {
            Vec::with_capacity(ctx.n)
        } else {
            Vec::new()
        };

        for (i, bucket) in hit_buckets.iter_mut().enumerate().take(ctx.n) {
            let raw_in = ctx.value_at(si, i);
            let px = ctx.x_at(i);

            if !ctx.is_stacked_area && !raw_in.is_finite() {
                top_pts.push((px, f64::NAN));
                if has_area {
                    bot_pts.push((px, f64::NAN));
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(&s.name),
                    color: Arc::clone(&s.color),
                    raw: f64::NAN,
                    value: Some("—".into()),
                    px: Some(px),
                    py: None,
                    y_axis: side,
                });
                continue;
            }

            if ctx.is_stacked_area && !ctx.any_finite[i] {
                top_pts.push((px, f64::NAN));
                if has_area {
                    bot_pts.push((px, f64::NAN));
                }
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(&s.name),
                    color: Arc::clone(&s.color),
                    raw: f64::NAN,
                    value: Some("—".into()),
                    px: Some(px),
                    py: None,
                    y_axis: side,
                });
                continue;
            }

            let raw_plot = if !raw_in.is_finite() {
                0.0
            } else if ctx.is_stacked_area {
                raw_in.max(0.0)
            } else {
                raw_in
            };
            let v = if ctx.is_expanded {
                if ctx.pos_totals[i] > 0.0 {
                    (raw_plot / ctx.pos_totals[i]) * 100.0
                } else {
                    0.0
                }
            } else {
                raw_plot
            };
            let (b_y, py) = if ctx.is_stacked_area {
                let prev = cum[i];
                cum[i] = prev + v;
                let base = if ctx.is_log_y && prev <= 0.0 {
                    ctx.pad_t + ctx.plot_h
                } else {
                    ctx.y_at(prev)
                };
                (base, ctx.y_at(prev + v))
            } else {
                let base = if side == YAxisSide::Right && ctx.has_right_axis {
                    y2_base
                } else {
                    y_base
                };
                (base, ctx.y_at_side(side, v))
            };
            top_pts.push((px, py));
            if has_area {
                bot_pts.push((px, b_y));
            }

            // Preserve actual `raw_in` in TooltipRow (never silently clamp negatives to 0.0).
            if !raw_in.is_finite() {
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(&s.name),
                    color: Arc::clone(&s.color),
                    raw: f64::NAN,
                    value: Some("—".into()),
                    px: Some(px),
                    py: None,
                    y_axis: side,
                });
            } else {
                let custom_val = if ctx.is_expanded {
                    let pct = if ctx.pos_totals[i] > 0.0 {
                        ((raw_plot / ctx.pos_totals[i]) * 100.0).round() as i64
                    } else {
                        0
                    };
                    Some(format!("{pct}%"))
                } else {
                    None
                };
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(&s.name),
                    color: Arc::clone(&s.color),
                    raw: raw_in,
                    value: custom_val,
                    px: Some(px),
                    py: Some(py),
                    y_axis: side,
                });
            }
        }

        if has_area {
            let band_d = build_area_band_path(&top_pts, &bot_pts, ctx.cfg.curve);
            if !band_d.is_empty() {
                let gid = format!("dx-grad-{}-{}", ctx.cfg.kind.as_str(), si);
                let gid_arc: Arc<str> = Arc::from(gid.as_str());
                gradients.push(LinearGradientDef {
                    id: gid,
                    color: s.color.to_string(),
                    top_opacity: if ctx.is_stacked_area { 0.5 } else { 0.36 },
                    bot_opacity: 0.02,
                });
                ops.push(SceneOp::Path {
                    d: band_d,
                    fill: Paint::Gradient(gid_arc),
                    fill_opacity: 1.0,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
            }
        }
        if ctx.cfg.kind != ChartKind::Scatter {
            let curve_d = build_curve_path(&top_pts, ctx.cfg.curve);
            if !curve_d.is_empty() {
                ops.push(SceneOp::Path {
                    d: curve_d,
                    fill: Paint::None,
                    fill_opacity: 1.0,
                    stroke: Paint::Color(Arc::clone(&s.color)),
                    stroke_width: if ctx.is_spark { 2.0 } else { 2.3 },
                });
            }
        }
        if (ctx.cfg.show_dots || ctx.cfg.kind == ChartKind::Scatter) && !ctx.is_spark {
            for &(px, py) in &top_pts {
                if !px.is_finite() || !py.is_finite() {
                    continue;
                }
                ops.push(SceneOp::Circle {
                    cx: px,
                    cy: py,
                    r: if ctx.cfg.kind == ChartKind::Scatter {
                        4.8
                    } else {
                        3.8
                    },
                    fill: Paint::Color(Arc::clone(&s.color)),
                    fill_opacity: if ctx.cfg.kind == ChartKind::Scatter {
                        0.88
                    } else {
                        1.0
                    },
                    stroke: Paint::Surface,
                    stroke_width: 1.8,
                });
            }
        }

        let draw_series_labels = ctx.cfg.show_labels
            && !ctx.is_spark
            && ctx.n <= 12
            && (!ctx.is_stacked_area || si == ctx.visible.len() - 1);
        if draw_series_labels {
            for (i, &(px, py)) in top_pts.iter().enumerate() {
                if !px.is_finite() || !py.is_finite() {
                    continue;
                }
                let val = if ctx.is_stacked_area {
                    ctx.pos_totals[i]
                } else {
                    ctx.value_at(si, i)
                };
                if !val.is_finite() {
                    continue;
                }
                let (lx, align) = if ctx.n > 1 && i == 0 {
                    (px + 4.0, TextAlign::Start)
                } else if ctx.n > 1 && i == ctx.n - 1 {
                    (px - 4.0, TextAlign::End)
                } else {
                    (px, TextAlign::Middle)
                };
                ops.push(SceneOp::Text {
                    x: lx,
                    y: (py - 9.0).max(ctx.pad_t + 10.0),
                    text: if ctx.is_expanded {
                        if ctx.pos_totals[i] > 0.0 {
                            "100%".into()
                        } else {
                            "0%".into()
                        }
                    } else {
                        ctx.fmt_for_side(side, val)
                    },
                    align,
                    kind: TextKind::Value,
                });
            }
        }
    }
}
