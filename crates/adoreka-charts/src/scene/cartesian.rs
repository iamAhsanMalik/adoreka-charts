//! Cartesian scene builders: HorizontalBar, Bar, StackedBar, DivergingBar,
//! Area, StackedArea, StackedAreaExpanded, Line, Scatter, and Sparkline.

use std::sync::Arc;

use crate::data::{ChartKind, format_number};
use crate::math::{
    build_area_band_path, build_curve_path, nice_ticks, push_f64_2, rounded_bar_path,
    rounded_right_bar_path,
};

use super::{
    HitBucket, HitMode, LinearGradientDef, Paint, PlotBox, SceneConfig, SceneIr, SceneOp,
    SceneStats, TextAlign, TextKind, TooltipRow, VisibleSeries, empty_scene, palette_color,
};

pub(crate) fn build_horizontal_bar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some((_, s_color, pts)) = visible.first() else {
        return empty_scene(w, h, HitMode::CartesianY);
    };
    let n = pts.len().max(1);
    let max_chars = pts
        .iter()
        .map(|p| p.label.chars().count())
        .max()
        .unwrap_or(8)
        .clamp(8, 18);
    let pad_r = if cfg.show_labels { 52.0 } else { 16.0 };
    let max_pad_l = (w * 0.42).clamp(64.0, 138.0);
    let pad_l = ((max_chars as f64 * 6.8) + 16.0).clamp(64.0_f64.min(max_pad_l), max_pad_l);
    let pad_t = 14.0;
    let pad_b = if cfg.show_axes { 28.0 } else { 12.0 };
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(40.0);
    let raw_max = pts.iter().map(|p| p.value).fold(10.0_f64, f64::max);
    let ticks = nice_ticks(0.0, raw_max, 4);
    let max_v = ticks.last().copied().unwrap_or(10.0).max(1e-9);

    let mut ops = Vec::with_capacity(pts.len() * 3 + ticks.len() * 2);
    let mut hit_buckets = Vec::with_capacity(pts.len());

    for (ti, &t) in ticks.iter().enumerate() {
        let x = pad_l + (t / max_v) * plot_w;
        if cfg.show_grid {
            ops.push(SceneOp::Line {
                x1: x,
                y1: pad_t,
                x2: x,
                y2: pad_t + plot_h,
                stroke: Paint::Grid,
                stroke_width: 1.0,
                dashed: ti > 0,
            });
        }
        if cfg.show_axes {
            ops.push(SceneOp::Text {
                x,
                y: h - 8.0,
                text: format_number(t),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
    }

    let row_h = plot_h / (n as f64);
    let bar_h = (row_h * 0.62).min(24.0);
    for (i, p) in pts.iter().enumerate() {
        let y = pad_t + (i as f64) * row_h + (row_h - bar_h) * 0.5;
        let bw = (p.value.max(0.0) / max_v) * plot_w;
        let col_arc: Arc<str> = match &p.color {
            Some(c) => Arc::from(c.as_str()),
            None => Arc::clone(s_color),
        };
        let short_lbl = if p.label.chars().count() > 18 {
            format!("{}…", p.label.chars().take(17).collect::<String>())
        } else {
            p.label.clone()
        };
        if cfg.show_axes {
            ops.push(SceneOp::Text {
                x: pad_l - 10.0,
                y: y + bar_h * 0.5 + 4.0,
                text: short_lbl,
                align: TextAlign::End,
                kind: TextKind::Axis,
            });
        }
        ops.push(SceneOp::Path {
            d: rounded_right_bar_path(pad_l, y, bw, bar_h, 5.0),
            fill: Paint::Color(col_arc.to_string()),
            fill_opacity: 1.0,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        if cfg.show_labels {
            ops.push(SceneOp::Text {
                x: pad_l + bw + 7.0,
                y: y + bar_h * 0.5 + 4.0,
                text: format_number(p.value),
                align: TextAlign::Start,
                kind: TextKind::Value,
            });
        }
        hit_buckets.push(HitBucket {
            index: i,
            label: p.label.clone(),
            x: Some(pad_l + bw),
            y: Some(y + bar_h * 0.5),
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            rows: vec![TooltipRow {
                name: Arc::from(p.label.as_str()),
                color: col_arc,
                raw: p.value,
                value: None,
                px: Some(pad_l + bw),
                py: Some(y + bar_h * 0.5),
            }],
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
        hit_mode: HitMode::CartesianY,
        stats: SceneStats::default(),
    }
}

pub(crate) fn build_cartesian_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let is_spark = cfg.kind == ChartKind::Sparkline;
    let is_expanded = cfg.kind == ChartKind::StackedAreaExpanded;
    let is_stacked_area = matches!(
        cfg.kind,
        ChartKind::StackedArea | ChartKind::StackedAreaExpanded
    );
    let is_stacked_bar = cfg.kind == ChartKind::StackedBar;
    let is_diverging = cfg.kind == ChartKind::DivergingBar;
    let is_bar = matches!(
        cfg.kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::DivergingBar
    );

    let n = visible
        .iter()
        .map(|(_, _, pts)| pts.len())
        .max()
        .unwrap_or(0);
    if n == 0 {
        return empty_scene(w, h, HitMode::CartesianX);
    }

    let pad_l = if is_spark {
        4.0
    } else if cfg.show_axes {
        48.0
    } else {
        14.0
    };
    let pad_r = if is_spark { 4.0 } else { 16.0 };
    let pad_t = if is_spark { 4.0 } else { 20.0 };
    let pad_b = if is_spark {
        4.0
    } else if cfg.show_axes {
        28.0
    } else {
        10.0
    };
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(30.0);

    let first_pts = visible.first().map(|(_, _, pts)| pts.as_ref());
    let label_at = |i: usize| -> String {
        first_pts
            .and_then(|pts| pts.get(i))
            .map(|p| p.label.clone())
            .unwrap_or_else(|| (i + 1).to_string())
    };

    let mut totals = vec![0.0_f64; n];
    if is_stacked_area || is_stacked_bar || is_expanded {
        for (_, _, pts) in visible {
            for (i, p) in pts.iter().enumerate() {
                if p.value.is_finite() {
                    totals[i] += p.value.max(0.0);
                }
            }
        }
    }

    let (raw_min, raw_max) = if is_expanded {
        (0.0, 100.0)
    } else if is_stacked_area || is_stacked_bar {
        (0.0, totals.iter().copied().fold(10.0_f64, f64::max))
    } else {
        let mut mn = f64::INFINITY;
        let mut mx = f64::NEG_INFINITY;
        for (_, _, pts) in visible {
            for p in pts.iter() {
                if p.value.is_finite() {
                    mn = mn.min(p.value);
                    mx = mx.max(p.value);
                }
            }
        }
        if !mn.is_finite() || !mx.is_finite() {
            (0.0, 10.0)
        } else {
            if is_bar {
                mn = mn.min(0.0);
                mx = mx.max(0.0);
            }
            if (mx - mn).abs() < 1e-12 && mn >= 0.0 {
                (0.0, (mx * 1.2).max(10.0))
            } else {
                (mn, mx)
            }
        }
    };

    let ticks = nice_ticks(raw_min, raw_max, 4);
    let y_min = ticks.first().copied().unwrap_or(0.0);
    let y_max = ticks.last().copied().unwrap_or(10.0).max(y_min + 1e-6);
    let inv_y_span = plot_h / (y_max - y_min);

    let x_step_px = if is_bar {
        plot_w / n as f64
    } else if n > 1 {
        plot_w / (n - 1) as f64
    } else {
        0.0
    };
    let x_at = |i: usize| -> f64 {
        if is_bar {
            pad_l + ((i as f64) + 0.5) * x_step_px
        } else if n == 1 {
            pad_l + plot_w * 0.5
        } else {
            pad_l + (i as f64) * x_step_px
        }
    };
    let y_at = |v: f64| -> f64 { pad_t + plot_h - (v - y_min) * inv_y_span };

    let mut ops = Vec::with_capacity(ticks.len() * 2 + visible.len() * 4);
    let mut gradients = Vec::new();
    let mut hit_buckets = Vec::with_capacity(n);

    if !is_spark && (cfg.show_grid || cfg.show_axes) {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = y_at(t);
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: pad_l,
                    y1: y,
                    x2: pad_l + plot_w,
                    y2: y,
                    stroke: if t == 0.0 {
                        Paint::GridStrong
                    } else {
                        Paint::Grid
                    },
                    stroke_width: 1.0,
                    dashed: t != 0.0 && ti > 0,
                });
            }
            if cfg.show_axes {
                ops.push(SceneOp::Text {
                    x: pad_l - 8.0,
                    y: y + 4.0,
                    text: if is_expanded {
                        format!("{}%", t.round() as i64)
                    } else {
                        format_number(t)
                    },
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    if !is_spark && cfg.show_axes {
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
                text: label_at(i),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
            i += step;
        }
    }

    let series_count = visible.len();
    for i in 0..n {
        hit_buckets.push(HitBucket {
            index: i,
            label: label_at(i),
            x: Some(x_at(i)),
            y: None,
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            rows: Vec::with_capacity(series_count),
        });
    }

    if is_bar {
        let slot_w = plot_w / (n as f64);
        let zero_y = y_at(0.0);
        if is_diverging {
            if let Some((s_name, _, pts)) = visible.first() {
                let bar_w = (slot_w * 0.56).min(38.0);
                let pos_col: Arc<str> = Arc::from(palette_color(&cfg.palette, 0));
                let neg_col: Arc<str> = Arc::from(palette_color(&cfg.palette, 3));
                for (i, p) in pts.iter().enumerate() {
                    let x = x_at(i) - bar_w * 0.5;
                    let y_val = y_at(p.value);
                    let bh = zero_y - y_val;
                    let col_arc = if p.value >= 0.0 {
                        Arc::clone(&pos_col)
                    } else {
                        Arc::clone(&neg_col)
                    };
                    ops.push(SceneOp::Path {
                        d: rounded_bar_path(
                            x,
                            if p.value >= 0.0 { y_val } else { zero_y },
                            bar_w,
                            bh,
                            5.0,
                        ),
                        fill: Paint::Color(col_arc.to_string()),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                    let txt = format!(
                        "{}{}",
                        if p.value > 0.0 { "+" } else { "" },
                        format_number(p.value)
                    );
                    if cfg.show_labels {
                        ops.push(SceneOp::Text {
                            x: x_at(i),
                            y: if p.value >= 0.0 {
                                (y_val - 6.0).max(pad_t + 10.0)
                            } else {
                                (y_val + 13.0).min(pad_t + plot_h - 4.0)
                            },
                            text: txt.clone(),
                            align: TextAlign::Middle,
                            kind: TextKind::Value,
                        });
                    }
                    hit_buckets[i].rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: col_arc,
                        raw: p.value,
                        value: Some(txt),
                        px: Some(x_at(i)),
                        py: Some(y_val),
                    });
                }
            }
        } else if is_stacked_bar {
            let bar_w = (slot_w * 0.58).min(40.0);
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                let x = x_at(i) - bar_w * 0.5;
                let mut acc = 0.0;
                let top_si = visible
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, (_, _, ps))| ps.get(i).map(|p| p.value > 0.0).unwrap_or(false))
                    .map(|(idx, _)| idx)
                    .unwrap_or(visible.len() - 1);
                for (si, (s_name, s_color, pts)) in visible.iter().enumerate() {
                    let raw_v = pts.get(i).map(|p| p.value).unwrap_or(0.0);
                    let v = if raw_v.is_finite() {
                        raw_v.max(0.0)
                    } else {
                        0.0
                    };
                    let y_top = y_at(acc + v);
                    let y_bot = y_at(acc);
                    let d = if si == top_si {
                        rounded_bar_path(x, y_top, bar_w, y_bot - y_top, 5.0)
                    } else {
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
                    };
                    ops.push(SceneOp::Path {
                        d,
                        fill: Paint::Color(s_color.to_string()),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: Arc::clone(s_color),
                        raw: v,
                        value: None,
                        px: Some(x_at(i)),
                        py: Some(y_top),
                    });
                    acc += v;
                }
                if cfg.show_labels && acc > 0.0 {
                    ops.push(SceneOp::Text {
                        x: x_at(i),
                        y: (y_at(acc) - 6.0).max(pad_t + 10.0),
                        text: format_number(acc),
                        align: TextAlign::Middle,
                        kind: TextKind::Value,
                    });
                }
            }
        } else {
            let group_w = (slot_w * 0.72).min(54.0);
            let gap = 4.0;
            let sc = visible.len().max(1);
            let bar_w = (group_w - gap * (sc - 1) as f64) / (sc as f64);
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                let start_x = x_at(i) - group_w * 0.5;
                for (si, (s_name, s_color, pts)) in visible.iter().enumerate() {
                    let v = pts.get(i).map(|p| p.value).unwrap_or(0.0);
                    let x = start_x + (si as f64) * (bar_w + gap);
                    let y = y_at(v);
                    let bar_y = if v >= 0.0 { y } else { zero_y };
                    ops.push(SceneOp::Path {
                        d: rounded_bar_path(x, bar_y, bar_w, zero_y - y, 5.0),
                        fill: Paint::Color(s_color.to_string()),
                        fill_opacity: 1.0,
                        stroke: Paint::None,
                        stroke_width: 0.0,
                    });
                    if cfg.show_labels {
                        let ly = if v >= 0.0 {
                            (y - 6.0).max(pad_t + 10.0)
                        } else {
                            (y + 13.0).min(pad_t + plot_h - 4.0)
                        };
                        ops.push(SceneOp::Text {
                            x: x + bar_w * 0.5,
                            y: ly,
                            text: format_number(v),
                            align: TextAlign::Middle,
                            kind: TextKind::Value,
                        });
                    }
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: Arc::clone(s_color),
                        raw: v,
                        value: None,
                        px: Some(x + bar_w * 0.5),
                        py: Some(y),
                    });
                }
            }
        }
    } else {
        let mut cum = if is_stacked_area {
            vec![0.0_f64; n]
        } else {
            Vec::new()
        };
        let has_area = matches!(
            cfg.kind,
            ChartKind::Area
                | ChartKind::StackedArea
                | ChartKind::StackedAreaExpanded
                | ChartKind::Sparkline
        );
        let y_base = y_at(y_min);
        for (si, (s_name, s_color, pts)) in visible.iter().enumerate() {
            let mut top_pts = Vec::with_capacity(n);
            let mut bot_pts = if has_area {
                Vec::with_capacity(n)
            } else {
                Vec::new()
            };
            for (i, bucket) in hit_buckets.iter_mut().enumerate().take(n) {
                let raw_in = pts.get(i).map(|p| p.value).unwrap_or(f64::NAN);
                let px = x_at(i);
                if !is_stacked_area && !raw_in.is_finite() {
                    top_pts.push((px, f64::NAN));
                    if has_area {
                        bot_pts.push((px, f64::NAN));
                    }
                    bucket.rows.push(TooltipRow {
                        name: Arc::clone(s_name),
                        color: Arc::clone(s_color),
                        raw: f64::NAN,
                        value: Some("—".into()),
                        px: Some(px),
                        py: None,
                    });
                    continue;
                }
                let raw = if !raw_in.is_finite() {
                    0.0
                } else if is_stacked_area {
                    raw_in.max(0.0)
                } else {
                    raw_in
                };
                let v = if is_expanded {
                    if totals[i] > 0.0 {
                        (raw / totals[i]) * 100.0
                    } else {
                        0.0
                    }
                } else {
                    raw
                };
                let (b_y, t_val) = if is_stacked_area {
                    let prev = cum[i];
                    cum[i] = prev + v;
                    (y_at(prev), prev + v)
                } else {
                    (y_base, v)
                };
                let py = y_at(t_val);
                top_pts.push((px, py));
                if has_area {
                    bot_pts.push((px, b_y));
                }
                let custom_val = if is_expanded {
                    let pct = if totals[i] > 0.0 {
                        ((raw / totals[i]) * 100.0).round() as i64
                    } else {
                        0
                    };
                    Some(format!("{pct}%"))
                } else {
                    None
                };
                bucket.rows.push(TooltipRow {
                    name: Arc::clone(s_name),
                    color: Arc::clone(s_color),
                    raw,
                    value: custom_val,
                    px: Some(px),
                    py: Some(py),
                });
            }
            if has_area {
                let gid = format!("dx-grad-{}-{}", cfg.kind.as_str(), si);
                gradients.push(LinearGradientDef {
                    id: gid.clone(),
                    color: s_color.to_string(),
                    top_opacity: if is_stacked_area { 0.5 } else { 0.36 },
                    bot_opacity: 0.02,
                });
                ops.push(SceneOp::Path {
                    d: build_area_band_path(&top_pts, &bot_pts, cfg.curve),
                    fill: Paint::Gradient(gid),
                    fill_opacity: 1.0,
                    stroke: Paint::None,
                    stroke_width: 0.0,
                });
            }
            if cfg.kind != ChartKind::Scatter {
                ops.push(SceneOp::Path {
                    d: build_curve_path(&top_pts, cfg.curve),
                    fill: Paint::None,
                    fill_opacity: 1.0,
                    stroke: Paint::Color(s_color.to_string()),
                    stroke_width: if is_spark { 2.0 } else { 2.3 },
                });
            }
            if (cfg.show_dots || cfg.kind == ChartKind::Scatter) && !is_spark {
                for &(px, py) in &top_pts {
                    if !px.is_finite() || !py.is_finite() {
                        continue;
                    }
                    ops.push(SceneOp::Circle {
                        cx: px,
                        cy: py,
                        r: if cfg.kind == ChartKind::Scatter {
                            4.8
                        } else {
                            3.8
                        },
                        fill: Paint::Color(s_color.to_string()),
                        fill_opacity: if cfg.kind == ChartKind::Scatter {
                            0.88
                        } else {
                            1.0
                        },
                        stroke: Paint::Surface,
                        stroke_width: 1.8,
                    });
                }
            }
            if cfg.show_labels && !is_spark && n <= 12 && si == visible.len() - 1 {
                for (i, &(px, py)) in top_pts.iter().enumerate() {
                    if !px.is_finite() || !py.is_finite() {
                        continue;
                    }
                    let val = if is_stacked_area {
                        totals[i]
                    } else {
                        pts.get(i).map(|p| p.value).unwrap_or(0.0)
                    };
                    let (lx, align) = if n > 1 && i == 0 {
                        (px + 4.0, TextAlign::Start)
                    } else if n > 1 && i == n - 1 {
                        (px - 4.0, TextAlign::End)
                    } else {
                        (px, TextAlign::Middle)
                    };
                    ops.push(SceneOp::Text {
                        x: lx,
                        y: (py - 9.0).max(pad_t + 10.0),
                        text: if is_expanded {
                            if totals[i] > 0.0 {
                                "100%".into()
                            } else {
                                "0%".into()
                            }
                        } else {
                            format_number(val)
                        },
                        align,
                        kind: TextKind::Value,
                    });
                }
            }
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
        gradients,
        hit_buckets,
        hit_mode: HitMode::CartesianX,
        stats: SceneStats::default(),
    }
}
