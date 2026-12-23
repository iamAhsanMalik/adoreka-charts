//! Horizontal bar scene builder with negative-bar zero anchoring, `YScaleKind::Log` support,
//! dynamic right-label padding, `brush_range` slicing, vertical reference overlays, and
//! accurate series-name CSV headers.

use std::sync::Arc;

use crate::data::YAxisSide;
use crate::math::{nice_ticks, rect_path, rounded_right_bar_path};

use super::super::layout::compute_brush_window;
use super::super::overlays::estimate_axis_pad;
use super::super::{
    HitBucket, HitMode, Paint, PlotBox, Scale, SceneConfig, SceneIr, SceneOp, SceneStats,
    TextAlign, TextKind, TooltipRow, VisibleSeries, YScaleKind, empty_scene, format_opt,
};

pub(crate) fn build_horizontal_bar_scene(
    visible: &[VisibleSeries<'_>],
    w: f64,
    h: f64,
    cfg: &SceneConfig,
) -> SceneIr {
    let Some(s) = visible.first() else {
        return empty_scene(w, h, HitMode::CartesianY);
    };
    let raw_n = s.source.len();
    if raw_n == 0 {
        return empty_scene(w, h, HitMode::CartesianY);
    }

    let (base_offset, brushed_n, remapped) = compute_brush_window(raw_n, cfg.brush_range);
    let kept_indices: Option<Vec<usize>> =
        if cfg.downsample_mode == crate::data::DownsampleMode::Lttb {
            let cap = cfg.max_points.unwrap_or_else(|| {
                ((w - 64.0).max(40.0) * 2.0).round().clamp(256.0, 2048.0) as usize
            });
            if cap >= 3 && brushed_n > cap {
                Some(crate::math::lttb_downsample_by(
                    brushed_n,
                    |k| s.source.value_at(base_offset + k),
                    cap,
                ))
            } else {
                None
            }
        } else {
            None
        };
    let n = kept_indices.as_ref().map_or(brushed_n, Vec::len);
    let source_spans: Vec<(usize, usize)> = if let Some(ref kept) = kept_indices {
        kept.iter()
            .map(|&k| (base_offset + k, base_offset + k))
            .collect()
    } else if remapped {
        (0..brushed_n)
            .map(|k| (base_offset + k, base_offset + k))
            .collect()
    } else {
        Vec::new()
    };
    let raw_idx_of = |k: usize| -> usize {
        match &kept_indices {
            Some(kept) => base_offset + kept[k],
            None => base_offset + k,
        }
    };

    let is_log = matches!(cfg.y_scale, YScaleKind::Log { .. });
    let mut max_label_chars = 8usize;
    let mut data_min = 0.0_f64;
    let mut pos_min = f64::INFINITY;
    let mut data_max = 0.0_f64;
    let mut any_nonzero = false;
    let mut sample_vals: Vec<f64> = Vec::with_capacity(n.min(4));
    for k in 0..n {
        let i = raw_idx_of(k);
        let lbl_len = s.source.label_str(i).chars().count();
        if lbl_len > max_label_chars {
            max_label_chars = lbl_len;
        }
        let v = s.source.value_at(i);
        if v.is_finite() {
            data_min = data_min.min(v);
            if v > 0.0 {
                pos_min = pos_min.min(v);
            }
            data_max = data_max.max(v);
            if v != 0.0 {
                any_nonzero = true;
            }
            if sample_vals.len() < 4 || v.abs() > sample_vals[0].abs() {
                if sample_vals.len() < 4 {
                    sample_vals.push(v);
                } else {
                    sample_vals[0] = v;
                }
            }
        }
    }
    if !any_nonzero {
        data_min = if is_log { 1.0 } else { 0.0 };
        data_max = 10.0;
    }

    let y_domain = cfg.y_domain.sanitize();
    let y_tick_count = cfg.effective_y_ticks();
    let max_chars = max_label_chars.clamp(8, 18);
    let max_pad_l = (w * 0.42).clamp(64.0, 138.0);
    let pad_l = ((max_chars as f64 * 6.8) + 16.0).clamp(64.0_f64.min(max_pad_l), max_pad_l);

    let (x_scale, ticks) = if let YScaleKind::Log { base } = cfg.y_scale {
        let b = if base.is_finite() && base > 1.0 {
            base
        } else {
            10.0
        };
        let safe_pos_min = if pos_min.is_finite() { pos_min } else { 1.0 };
        let base_lo = y_domain
            .min
            .map(|m| m.max(1e-6))
            .unwrap_or_else(|| (safe_pos_min / b).max(1e-6));
        let base_hi = y_domain
            .max
            .unwrap_or_else(|| data_max.max(base_lo * b))
            .max(base_lo * 1.01);
        let probe = Scale::Log {
            base: b,
            domain_min: base_lo,
            domain_max: base_hi,
            range_start: pad_l,
            range_end: w - 16.0,
        };
        let (scale, t) = if y_domain.is_constrained() {
            (probe, probe.ticks_in_domain(y_tick_count))
        } else {
            let t = probe.ticks(y_tick_count);
            let snap_lo = t.first().copied().unwrap_or(base_lo);
            let snap_hi = t.last().copied().unwrap_or(base_hi).max(snap_lo * 1.01);
            (
                Scale::Log {
                    base: b,
                    domain_min: snap_lo,
                    domain_max: snap_hi,
                    range_start: pad_l,
                    range_end: w - 16.0,
                },
                t,
            )
        };
        (scale, t)
    } else {
        let raw_min = y_domain.min.unwrap_or(data_min);
        let raw_max = y_domain.max.unwrap_or(data_max);
        let nice = nice_ticks(raw_min, raw_max, y_tick_count);
        let domain_min = y_domain
            .min
            .unwrap_or_else(|| nice.first().copied().unwrap_or(data_min));
        let domain_max = y_domain
            .max
            .unwrap_or_else(|| nice.last().copied().unwrap_or(data_max))
            .max(domain_min + 1e-9);
        let sc = Scale::Linear {
            domain_min,
            domain_max,
            range_start: pad_l,
            range_end: w - 16.0,
        };
        let t = if y_domain.is_constrained() {
            sc.ticks_in_domain(y_tick_count)
        } else {
            nice
        };
        (sc, t)
    };

    let (domain_min, domain_max) = x_scale.domain();
    let pad_r = if cfg.show_labels {
        let max_pad_r = (w * 0.25).clamp(48.0, 112.0);
        let mut probe_vals = vec![domain_min, domain_max];
        probe_vals.extend_from_slice(&sample_vals);
        estimate_axis_pad(
            &probe_vals,
            |v| format_opt(cfg.y_formatter.as_ref(), v),
            48.0,
            max_pad_r,
        )
    } else {
        16.0
    };
    let pad_t = 14.0;
    let pad_b = if cfg.show_axes { 28.0 } else { 12.0 };
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(40.0);

    let x_scale = match x_scale {
        Scale::Log {
            base,
            domain_min,
            domain_max,
            ..
        } => Scale::Log {
            base,
            domain_min,
            domain_max,
            range_start: pad_l,
            range_end: pad_l + plot_w,
        },
        _ => Scale::Linear {
            domain_min,
            domain_max,
            range_start: pad_l,
            range_end: pad_l + plot_w,
        },
    };
    let zero_x = if is_log {
        pad_l
    } else {
        x_scale.map(0.0).clamp(pad_l, pad_l + plot_w)
    };

    let mut ops = Vec::with_capacity(
        n * 3 + ticks.len() * 2 + cfg.reference_bands.len() * 2 + cfg.reference_lines.len() * 2,
    );
    let mut hit_buckets = Vec::with_capacity(n);

    for band in &cfg.reference_bands {
        if !band.from.is_finite() || !band.to.is_finite() {
            continue;
        }
        let xa = x_scale.map(band.from).clamp(pad_l, pad_l + plot_w);
        let xb = x_scale.map(band.to).clamp(pad_l, pad_l + plot_w);
        let x_left = xa.min(xb);
        let bw = (xa - xb).abs();
        let d = rect_path(x_left, pad_t, bw, pad_t + plot_h);
        if d.is_empty() {
            continue;
        }
        let col = band.color.as_deref().unwrap_or("#6366f1");
        ops.push(SceneOp::Path {
            d,
            fill: Paint::color(col),
            fill_opacity: band.opacity,
            stroke: Paint::None,
            stroke_width: 0.0,
        });
        if let Some(ref lbl) = band.label
            && !lbl.is_empty()
        {
            ops.push(SceneOp::Text {
                x: x_left + bw - 4.0,
                y: pad_t + 12.0,
                text: lbl.clone(),
                align: TextAlign::End,
                kind: TextKind::Axis,
            });
        }
    }

    for (ti, &t) in ticks.iter().enumerate() {
        let x = x_scale.map(t);
        if cfg.show_grid {
            ops.push(SceneOp::Line {
                x1: x,
                y1: pad_t,
                x2: x,
                y2: pad_t + plot_h,
                stroke: if t == 0.0 || (is_log && ti == 0) {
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
                x,
                y: h - 8.0,
                text: format_opt(cfg.y_formatter.as_ref(), t),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
    }

    let row_h = plot_h / (n as f64);
    let bar_h = (row_h * 0.62).min(24.0);
    for k in 0..n {
        let i = raw_idx_of(k);
        let y = pad_t + (k as f64) * row_h + (row_h - bar_h) * 0.5;
        let raw_v = s.source.value_at(i);
        let val = if raw_v.is_finite() {
            if is_log { raw_v.max(domain_min) } else { raw_v }
        } else {
            if is_log { domain_min } else { 0.0 }
        };
        let x_val = x_scale.map(val);
        let col_arc: Arc<str> = match s.source.point_color(i) {
            Some(c) => Arc::from(c),
            None => Arc::clone(&s.color),
        };
        let label = s.source.label_str(i).into_owned();
        let short_lbl = if label.chars().count() > 18 {
            format!("{}…", label.chars().take(17).collect::<String>())
        } else {
            label.clone()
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

        let (bar_d, tip_x) = if !raw_v.is_finite() {
            (String::new(), zero_x)
        } else if val >= 0.0 || is_log {
            let bw = (x_val - zero_x).max(0.0);
            (
                rounded_right_bar_path(zero_x, y, bw, bar_h, 5.0),
                zero_x + bw,
            )
        } else {
            let bw = (zero_x - x_val).max(0.0);
            (rect_path(x_val, y, bw, y + bar_h), x_val)
        };
        if !bar_d.is_empty() {
            ops.push(SceneOp::Path {
                d: bar_d,
                fill: Paint::Color(Arc::clone(&col_arc)),
                fill_opacity: 1.0,
                stroke: Paint::None,
                stroke_width: 0.0,
            });
        }

        if cfg.show_labels && raw_v.is_finite() {
            let formatted = format_opt(cfg.y_formatter.as_ref(), raw_v);
            if val >= 0.0 || is_log {
                let lx = (tip_x + 7.0).min(w - 8.0);
                ops.push(SceneOp::Text {
                    x: lx,
                    y: y + bar_h * 0.5 + 4.0,
                    text: formatted,
                    align: TextAlign::Start,
                    kind: TextKind::Value,
                });
            } else {
                let lx = (tip_x - 6.0).max(pad_l + 4.0);
                let align = if tip_x - 6.0 >= pad_l + 4.0 {
                    TextAlign::End
                } else {
                    TextAlign::Start
                };
                ops.push(SceneOp::Text {
                    x: lx,
                    y: y + bar_h * 0.5 + 4.0,
                    text: formatted,
                    align,
                    kind: TextKind::Value,
                });
            }
        }

        hit_buckets.push(HitBucket {
            index: k,
            label,
            x: Some(tip_x),
            y: Some(y + bar_h * 0.5),
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            primary_value: Some(if raw_v.is_finite() { raw_v } else { f64::NAN }),
            rows: vec![TooltipRow {
                name: Arc::clone(&s.name),
                color: col_arc,
                raw: if raw_v.is_finite() { raw_v } else { f64::NAN },
                value: (!raw_v.is_finite()).then(|| "—".to_string()),
                px: raw_v.is_finite().then_some(tip_x),
                py: raw_v.is_finite().then_some(y + bar_h * 0.5),
                y_axis: YAxisSide::Left,
            }],
        });
    }

    for rl in &cfg.reference_lines {
        if !rl.value.is_finite() {
            continue;
        }
        let rx = x_scale.map(rl.value);
        if !rx.is_finite() || rx < pad_l - 1.0 || rx > pad_l + plot_w + 1.0 {
            continue;
        }
        let col = rl.color.as_deref().unwrap_or("#f59e0b");
        ops.push(SceneOp::Line {
            x1: rx,
            y1: pad_t,
            x2: rx,
            y2: pad_t + plot_h,
            stroke: Paint::color(col),
            stroke_width: 1.5,
            dashed: rl.dashed,
        });
        if let Some(ref lbl) = rl.label
            && !lbl.is_empty()
        {
            ops.push(SceneOp::Text {
                x: (rx - 4.0).max(pad_l + 4.0),
                y: pad_t + 12.0,
                text: lbl.clone(),
                align: TextAlign::End,
                kind: TextKind::Axis,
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
        hit_mode: HitMode::CartesianY,
        stats: SceneStats {
            source_spans,
            ..SceneStats::default()
        },
        formatter: cfg.y_formatter.clone(),
        y2_formatter: None,
        x_scale: Some(x_scale),
        y_scale: None,
        y2_scale: None,
        clip_marks: y_domain.is_constrained(),
        warnings: Vec::new(),
    }
}
