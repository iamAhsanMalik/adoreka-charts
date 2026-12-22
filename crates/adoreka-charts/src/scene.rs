//! Unified Scene Intermediate Representation (`SceneIr`), `O(log N)` hit-testing,
//! rich tooltip analytics, and idle peak callout geometry.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::data::{Candle, ChartKind, ChartSeries, CurveKind, DEFAULT_PALETTE, format_number};
use crate::math::{
    build_area_band_path, build_curve_path, donut_arc_path, lttb_downsample, nice_ticks,
    rounded_bar_path, rounded_right_bar_path,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradientDef {
    pub id: String,
    pub color: String,
    pub top_opacity: f64,
    pub bot_opacity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Middle,
    End,
}

impl TextAlign {
    pub const fn svg_anchor(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Axis,
    Value,
    Kpi,
}

/// Renderer-agnostic SVG draw primitive compiled into [`SceneIr`].
#[derive(Debug, Clone, PartialEq)]
pub enum SceneOp {
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stroke: String,
        stroke_width: f64,
        dashed: bool,
    },
    Path {
        d: String,
        fill: String,
        fill_opacity: f64,
        stroke: String,
        stroke_width: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: String,
        fill_opacity: f64,
        stroke: String,
        stroke_width: f64,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        align: TextAlign,
        kind: TextKind,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TooltipRow {
    pub name: String,
    pub color: String,
    pub raw: f64,
    pub value: String,
    pub px: Option<f64>,
    pub py: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitBucket {
    pub index: usize,
    pub label: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub in_r: Option<f64>,
    pub out_r: Option<f64>,
    pub start_deg: Option<f64>,
    pub end_deg: Option<f64>,
    pub rows: Vec<TooltipRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitMode {
    CartesianX,
    CartesianY,
    PolarSlice,
    PolarRing,
    PolarRadar,
}

/// Complete compiled chart scene — computed once inside `use_memo`, queried in `O(log N)` on hover.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneIr {
    pub width: f64,
    pub height: f64,
    pub plot_box: PlotBox,
    pub ops: Vec<SceneOp>,
    pub gradients: Vec<LinearGradientDef>,
    pub hit_buckets: Vec<HitBucket>,
    pub hit_mode: HitMode,
}

/// Configuration passed into [`build_chart_scene`].
#[derive(Debug, Clone, PartialEq)]
pub struct SceneConfig {
    pub kind: ChartKind,
    pub curve: CurveKind,
    pub width: f64,
    pub height: f64,
    pub show_grid: bool,
    pub show_axes: bool,
    pub show_labels: bool,
    pub show_dots: bool,
    pub inner_radius: f64,
    pub center_label: String,
    pub center_sublabel: String,
    pub radial_semi: bool,
    pub max_points: Option<usize>,
    pub palette: Vec<String>,
}

impl Default for SceneConfig {
    fn default() -> Self {
        Self {
            kind: ChartKind::Area,
            curve: CurveKind::Monotone,
            width: 560.0,
            height: 240.0,
            show_grid: true,
            show_axes: true,
            show_labels: true,
            show_dots: false,
            inner_radius: 0.62,
            center_label: String::new(),
            center_sublabel: String::new(),
            radial_semi: true,
            max_points: None,
            palette: DEFAULT_PALETTE.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

/// Rich contextual analytics automatically computed for any hovered `HitBucket`.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipAnalytics {
    pub cur_total: f64,
    pub rank: usize,
    pub count: usize,
    pub prev_pct: Option<f64>,
    pub vs_avg_pct: Option<f64>,
    pub share_of_all: Option<f64>,
    pub row_max: f64,
    pub row_sum: f64,
}

/// Idle peak/slice callout arrow geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct PeakCallout {
    pub ax: f64,
    pub ay: f64,
    pub kx: Option<f64>,
    pub ky: Option<f64>,
    pub ex: f64,
    pub ey: f64,
    pub tx: f64,
    pub ty: f64,
    pub box_w: f64,
    pub text: String,
    pub color: String,
}

fn palette_color(palette: &[String], idx: usize) -> String {
    if palette.is_empty() {
        DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string()
    } else {
        palette[idx % palette.len()].clone()
    }
}

/// Compiles chart data and options into a renderer-agnostic [`SceneIr`].
pub fn build_chart_scene(
    series: &[ChartSeries],
    candles: &[Candle],
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> SceneIr {
    let w = cfg.width.max(120.0);
    let h = cfg.height.max(60.0);
    let mut ops = Vec::new();
    let mut gradients = Vec::new();
    let mut hit_buckets = Vec::new();

    let visible: Vec<(String, String, Vec<crate::data::DataPoint>)> = series
        .iter()
        .enumerate()
        .filter(|(_, s)| !hidden_series.contains(&s.name))
        .map(|(idx, s)| {
            let color = s
                .color
                .clone()
                .unwrap_or_else(|| palette_color(&cfg.palette, idx));
            let pts = match cfg.max_points {
                Some(cap) if cap >= 3 && s.points.len() > cap => lttb_downsample(&s.points, cap),
                _ => s.points.clone(),
            };
            (s.name.clone(), color, pts)
        })
        .collect();

    // 1. PIE / DONUT
    if matches!(cfg.kind, ChartKind::Pie | ChartKind::Donut) {
        let Some((_, _, pts)) = visible.first() else {
            return SceneIr {
                width: w,
                height: h,
                plot_box: PlotBox {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                },
                ops,
                gradients,
                hit_buckets,
                hit_mode: HitMode::PolarSlice,
            };
        };
        let cx = w * 0.5;
        let cy = h * 0.5;
        let out_r = (w.min(h) * 0.5 - 24.0).max(24.0);
        let in_r = if cfg.kind == ChartKind::Donut {
            out_r * cfg.inner_radius.clamp(0.25, 0.85)
        } else {
            0.0
        };
        let total: f64 = pts.iter().map(|p| p.value.max(0.0)).sum::<f64>().max(1e-9);
        let mut angle = -90.0_f64;

        for (i, p) in pts.iter().enumerate() {
            let v = p.value.max(0.0);
            let sweep = (v / total) * 360.0;
            let color = p
                .color
                .clone()
                .unwrap_or_else(|| palette_color(&cfg.palette, i));
            ops.push(SceneOp::Path {
                d: donut_arc_path(cx, cy, in_r, out_r, angle + 90.0, angle + sweep + 90.0),
                fill: color.clone(),
                fill_opacity: 1.0,
                stroke: "surface".into(),
                stroke_width: 2.0,
            });
            hit_buckets.push(HitBucket {
                index: i,
                label: p.label.clone(),
                x: None,
                y: None,
                in_r: Some(in_r),
                out_r: Some(out_r),
                start_deg: Some(angle),
                end_deg: Some(angle + sweep),
                rows: vec![TooltipRow {
                    name: p.label.clone(),
                    color,
                    raw: v,
                    value: format!("{} ({:.1}%)", format_number(v), (v / total) * 100.0),
                    px: None,
                    py: None,
                }],
            });
            angle += sweep;
        }
        if cfg.kind == ChartKind::Donut && !cfg.center_label.is_empty() {
            ops.push(SceneOp::Text {
                x: cx,
                y: cy + 5.0,
                text: cfg.center_label.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Kpi,
            });
            if !cfg.center_sublabel.is_empty() {
                ops.push(SceneOp::Text {
                    x: cx,
                    y: cy + 22.0,
                    text: cfg.center_sublabel.clone(),
                    align: TextAlign::Middle,
                    kind: TextKind::Axis,
                });
            }
        }
        return SceneIr {
            width: w,
            height: h,
            plot_box: PlotBox {
                x: 0.0,
                y: 0.0,
                w,
                h,
            },
            ops,
            gradients,
            hit_buckets,
            hit_mode: HitMode::PolarSlice,
        };
    }

    // 2. HORIZONTAL BAR (with dynamic left padding & smart label truncation for mobile!)
    if cfg.kind == ChartKind::HorizontalBar {
        let Some((_, s_color, pts)) = visible.first() else {
            return SceneIr {
                width: w,
                height: h,
                plot_box: PlotBox {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                },
                ops,
                gradients,
                hit_buckets,
                hit_mode: HitMode::CartesianY,
            };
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

        for (ti, &t) in ticks.iter().enumerate() {
            let x = pad_l + (t / max_v) * plot_w;
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: x,
                    y1: pad_t,
                    x2: x,
                    y2: pad_t + plot_h,
                    stroke: "grid".into(),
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
            let color = p.color.clone().unwrap_or_else(|| s_color.clone());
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
                fill: color.clone(),
                fill_opacity: 1.0,
                stroke: "none".into(),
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
                    name: p.label.clone(),
                    color,
                    raw: p.value,
                    value: format_number(p.value),
                    px: Some(pad_l + bw),
                    py: Some(y + bar_h * 0.5),
                }],
            });
        }
        return SceneIr {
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
            hit_mode: HitMode::CartesianY,
        };
    }

    // 3. RADAR
    if cfg.kind == ChartKind::Radar {
        let axes: Vec<String> = visible
            .iter()
            .find(|(_, _, pts)| !pts.is_empty())
            .map(|(_, _, pts)| pts.iter().map(|p| p.label.clone()).collect())
            .unwrap_or_default();
        if visible.is_empty() || axes.is_empty() {
            return SceneIr {
                width: w,
                height: h,
                plot_box: PlotBox {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                },
                ops,
                gradients,
                hit_buckets,
                hit_mode: HitMode::PolarRadar,
            };
        }
        let n = axes.len().max(3);
        let cx = w * 0.5;
        let cy = h * 0.5;
        let r = (w.min(h) * 0.5 - 34.0).max(24.0);
        let max_v = visible
            .iter()
            .flat_map(|(_, _, pts)| pts.iter().map(|p| p.value))
            .fold(10.0_f64, f64::max);

        for level in 1..=4 {
            let lr = r * (level as f64 / 4.0);
            let mut poly = String::with_capacity(n * 18 + 2);
            for i in 0..n {
                let a = (i as f64 / n as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
                let px = cx + lr * a.cos();
                let py = cy + lr * a.sin();
                let _ = write!(poly, "{}{px:.2} {py:.2}", if i == 0 { "M" } else { " L" });
            }
            poly.push_str(" Z");
            ops.push(SceneOp::Path {
                d: poly,
                fill: "none".into(),
                fill_opacity: 1.0,
                stroke: "grid".into(),
                stroke_width: 1.0,
            });
        }

        for (i, label) in axes.iter().enumerate() {
            let a = (i as f64 / n as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            let ex = cx + r * a.cos();
            let ey = cy + r * a.sin();
            ops.push(SceneOp::Line {
                x1: cx,
                y1: cy,
                x2: ex,
                y2: ey,
                stroke: "grid".into(),
                stroke_width: 1.0,
                dashed: false,
            });
            ops.push(SceneOp::Text {
                x: cx + (r + 16.0) * a.cos(),
                y: cy + (r + 16.0) * a.sin() + 4.0,
                text: label.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
            let mut rows = Vec::new();
            for (name, color, pts) in &visible {
                let val = pts.get(i).map(|p| p.value).unwrap_or(0.0);
                rows.push(TooltipRow {
                    name: name.clone(),
                    color: color.clone(),
                    raw: val,
                    value: format_number(val),
                    px: None,
                    py: None,
                });
            }
            hit_buckets.push(HitBucket {
                index: i,
                label: label.clone(),
                x: Some(ex),
                y: Some(ey),
                in_r: None,
                out_r: None,
                start_deg: None,
                end_deg: None,
                rows,
            });
        }

        for (_, color, pts) in &visible {
            let mut poly = String::with_capacity(n * 18 + 2);
            for i in 0..n {
                let val = pts.get(i).map(|p| p.value).unwrap_or(0.0);
                let a = (i as f64 / n as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
                let pr = (val / max_v).clamp(0.0, 1.0) * r;
                let px = cx + pr * a.cos();
                let py = cy + pr * a.sin();
                let _ = write!(poly, "{}{px:.2} {py:.2}", if i == 0 { "M" } else { " L" });
            }
            poly.push_str(" Z");
            ops.push(SceneOp::Path {
                d: poly,
                fill: color.clone(),
                fill_opacity: 0.22,
                stroke: color.clone(),
                stroke_width: 2.0,
            });
        }

        return SceneIr {
            width: w,
            height: h,
            plot_box: PlotBox {
                x: 0.0,
                y: 0.0,
                w,
                h,
            },
            ops,
            gradients,
            hit_buckets,
            hit_mode: HitMode::PolarRadar,
        };
    }

    // 3B. RADIAL BAR
    if cfg.kind == ChartKind::RadialBar {
        let Some((s_name, _, pts)) = visible.iter().find(|(_, _, p)| !p.is_empty()) else {
            return SceneIr {
                width: w,
                height: h,
                plot_box: PlotBox {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                },
                ops,
                gradients,
                hit_buckets,
                hit_mode: HitMode::PolarRing,
            };
        };
        let cx = w * 0.5;
        let cy = if cfg.radial_semi { h * 0.78 } else { h * 0.5 };
        let outer_max = if cfg.radial_semi {
            (w * 0.44).min(h * 0.68)
        } else {
            (w.min(h) * 0.42).max(40.0)
        };
        let max_v = pts
            .iter()
            .map(|p| {
                if p.value.is_finite() {
                    p.value.max(0.0)
                } else {
                    0.0
                }
            })
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let ring_count = pts.len().max(1);
        let ring_band = (outer_max * 0.68) / ring_count as f64;
        let gap = (ring_band * 0.22).min(6.0);
        let start_base = if cfg.radial_semi { 270.0 } else { 0.0 };
        let full_sweep = if cfg.radial_semi { 180.0 } else { 359.5 };

        for (i, p) in pts.iter().enumerate() {
            let out_r = outer_max - (i as f64) * ring_band;
            let in_r = (out_r - (ring_band - gap)).max(8.0);
            let col = p
                .color
                .clone()
                .unwrap_or_else(|| palette_color(&cfg.palette, i));
            ops.push(SceneOp::Path {
                d: donut_arc_path(cx, cy, in_r, out_r, start_base, start_base + full_sweep),
                fill: "var(--dx-chart-grid, currentColor)".into(),
                fill_opacity: 0.12,
                stroke: "none".into(),
                stroke_width: 0.0,
            });
            let v = if p.value.is_finite() {
                p.value.max(0.0)
            } else {
                0.0
            };
            let sweep = ((v / max_v) * full_sweep).clamp(0.5, full_sweep);
            ops.push(SceneOp::Path {
                d: donut_arc_path(cx, cy, in_r, out_r, start_base, start_base + sweep),
                fill: col.clone(),
                fill_opacity: 0.92,
                stroke: "none".into(),
                stroke_width: 0.0,
            });
            let mid_r = (in_r + out_r) * 0.5;
            let mid_rad = (start_base + sweep - 90.0).to_radians();
            hit_buckets.push(HitBucket {
                index: i,
                label: p.label.clone(),
                x: Some(cx + mid_r * mid_rad.cos()),
                y: Some(cy + mid_r * mid_rad.sin()),
                in_r: Some(in_r),
                out_r: Some(out_r),
                start_deg: Some(start_base),
                end_deg: Some(start_base + sweep),
                rows: vec![TooltipRow {
                    name: s_name.clone(),
                    value: format_number(v),
                    raw: v,
                    color: col,
                    px: Some(cx + mid_r * mid_rad.cos()),
                    py: Some(cy + mid_r * mid_rad.sin()),
                }],
            });
        }
        if !cfg.center_label.is_empty() {
            ops.push(SceneOp::Text {
                x: cx,
                y: cy - 4.0,
                text: cfg.center_label.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Kpi,
            });
        }
        if !cfg.center_sublabel.is_empty() {
            ops.push(SceneOp::Text {
                x: cx,
                y: cy + 14.0,
                text: cfg.center_sublabel.clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
        }
        return SceneIr {
            width: w,
            height: h,
            plot_box: PlotBox {
                x: cx,
                y: cy,
                w: outer_max * 2.0,
                h: outer_max * 2.0,
            },
            ops,
            gradients,
            hit_buckets,
            hit_mode: HitMode::PolarRing,
        };
    }

    // 4. CANDLESTICK
    if cfg.kind == ChartKind::Candlestick {
        if candles.is_empty() {
            return SceneIr {
                width: w,
                height: h,
                plot_box: PlotBox {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                },
                ops,
                gradients,
                hit_buckets,
                hit_mode: HitMode::CartesianX,
            };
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

        if cfg.show_grid || cfg.show_axes {
            for (ti, &t) in ticks.iter().enumerate() {
                let y = y_at(t);
                if cfg.show_grid {
                    ops.push(SceneOp::Line {
                        x1: pad_l,
                        y1: y,
                        x2: pad_l + plot_w,
                        y2: y,
                        stroke: if ti == 0 { "grid-strong" } else { "grid" }.into(),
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
            let col = if up {
                "var(--dx-chart-candle-up, #22c55e)"
            } else {
                "var(--dx-chart-candle-down, #f43f5e)"
            };
            ops.push(SceneOp::Line {
                x1: cx,
                y1: y_at(high),
                x2: cx,
                y2: y_at(low),
                stroke: col.into(),
                stroke_width: 1.5,
                dashed: false,
            });
            let top = y_at(open.max(close));
            let bot = y_at(open.min(close));
            ops.push(SceneOp::Path {
                d: rounded_bar_path(cx - body_w * 0.5, top, body_w, (bot - top).max(2.0), 2.0),
                fill: col.into(),
                fill_opacity: 1.0,
                stroke: "none".into(),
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
                        name: "Open".into(),
                        color: col.into(),
                        raw: c.open,
                        value: format_number(c.open),
                        px: Some(cx),
                        py: Some(y_at(c.open)),
                    },
                    TooltipRow {
                        name: "High".into(),
                        color: "#22c55e".into(),
                        raw: c.high,
                        value: format_number(c.high),
                        px: Some(cx),
                        py: Some(y_at(c.high)),
                    },
                    TooltipRow {
                        name: "Low".into(),
                        color: "#f43f5e".into(),
                        raw: c.low,
                        value: format_number(c.low),
                        px: Some(cx),
                        py: Some(y_at(c.low)),
                    },
                    TooltipRow {
                        name: "Close".into(),
                        color: col.into(),
                        raw: c.close,
                        value: format_number(c.close),
                        px: Some(cx),
                        py: Some(y_at(c.close)),
                    },
                ],
            });
        }
        return SceneIr {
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
        };
    }

    // 5. CARTESIAN (Area, StackedArea, ExpandedArea, Line, Bar, StackedBar, DivergingBar, Scatter, Sparkline)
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
        return SceneIr {
            width: w,
            height: h,
            plot_box: PlotBox {
                x: 0.0,
                y: 0.0,
                w,
                h,
            },
            ops,
            gradients,
            hit_buckets,
            hit_mode: HitMode::CartesianX,
        };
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

    let labels: Vec<String> = (0..n)
        .map(|i| {
            visible
                .first()
                .and_then(|(_, _, pts)| pts.get(i))
                .map(|p| p.label.clone())
                .unwrap_or_else(|| format!("{}", i + 1))
        })
        .collect();

    let mut totals = vec![0.0_f64; n];
    for (_, _, pts) in &visible {
        for (i, p) in pts.iter().enumerate() {
            if p.value.is_finite() {
                totals[i] += p.value.max(0.0);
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
        for (_, _, pts) in &visible {
            for p in pts {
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

    let x_at = |i: usize| -> f64 {
        if is_bar {
            pad_l + ((i as f64) + 0.5) * (plot_w / n as f64)
        } else if n == 1 {
            pad_l + plot_w * 0.5
        } else {
            pad_l + (i as f64 / (n - 1) as f64) * plot_w
        }
    };
    let y_at = |v: f64| -> f64 { pad_t + plot_h - ((v - y_min) / (y_max - y_min)) * plot_h };

    if !is_spark && (cfg.show_grid || cfg.show_axes) {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = y_at(t);
            if cfg.show_grid {
                ops.push(SceneOp::Line {
                    x1: pad_l,
                    y1: y,
                    x2: pad_l + plot_w,
                    y2: y,
                    stroke: if t == 0.0 { "grid-strong" } else { "grid" }.into(),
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
                text: labels[i].clone(),
                align: TextAlign::Middle,
                kind: TextKind::Axis,
            });
            i += step;
        }
    }

    for (i, label) in labels.iter().enumerate().take(n) {
        hit_buckets.push(HitBucket {
            index: i,
            label: label.clone(),
            x: Some(x_at(i)),
            y: None,
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            rows: Vec::new(),
        });
    }

    if is_bar {
        let slot_w = plot_w / (n as f64);
        let zero_y = y_at(0.0);
        if is_diverging {
            if let Some((s_name, _, pts)) = visible.first() {
                let bar_w = (slot_w * 0.56).min(38.0);
                let pos_col = palette_color(&cfg.palette, 0);
                let neg_col = palette_color(&cfg.palette, 3);
                for (i, p) in pts.iter().enumerate() {
                    let x = x_at(i) - bar_w * 0.5;
                    let y_val = y_at(p.value);
                    let bh = zero_y - y_val;
                    let color = if p.value >= 0.0 {
                        pos_col.clone()
                    } else {
                        neg_col.clone()
                    };
                    ops.push(SceneOp::Path {
                        d: rounded_bar_path(
                            x,
                            if p.value >= 0.0 { y_val } else { zero_y },
                            bar_w,
                            bh,
                            5.0,
                        ),
                        fill: color.clone(),
                        fill_opacity: 1.0,
                        stroke: "none".into(),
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
                        name: s_name.clone(),
                        color,
                        raw: p.value,
                        value: txt,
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
                    let is_top = si == top_si;
                    let d = if is_top {
                        rounded_bar_path(x, y_top, bar_w, y_bot - y_top, 5.0)
                    } else {
                        format!(
                            "M{:.2} {:.2} H{:.2} V{:.2} H{:.2} Z",
                            x,
                            y_top,
                            x + bar_w,
                            y_bot,
                            x
                        )
                    };
                    ops.push(SceneOp::Path {
                        d,
                        fill: s_color.clone(),
                        fill_opacity: 1.0,
                        stroke: "none".into(),
                        stroke_width: 0.0,
                    });
                    bucket.rows.push(TooltipRow {
                        name: s_name.clone(),
                        color: s_color.clone(),
                        raw: v,
                        value: format_number(v),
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
                        fill: s_color.clone(),
                        fill_opacity: 1.0,
                        stroke: "none".into(),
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
                        name: s_name.clone(),
                        color: s_color.clone(),
                        raw: v,
                        value: format_number(v),
                        px: Some(x + bar_w * 0.5),
                        py: Some(y),
                    });
                }
            }
        }
    } else {
        // Line / Area / StackedArea / ExpandedArea / Scatter / Sparkline
        let mut cum = vec![0.0_f64; n];
        let has_area = matches!(
            cfg.kind,
            ChartKind::Area
                | ChartKind::StackedArea
                | ChartKind::StackedAreaExpanded
                | ChartKind::Sparkline
        );
        for (si, (s_name, s_color, pts)) in visible.iter().enumerate() {
            let mut top_pts = Vec::with_capacity(n);
            let mut bot_pts = Vec::with_capacity(n);
            for i in 0..n {
                let raw_in = pts.get(i).map(|p| p.value).unwrap_or(f64::NAN);
                let px = x_at(i);
                if !is_stacked_area && !raw_in.is_finite() {
                    top_pts.push((px, f64::NAN));
                    bot_pts.push((px, f64::NAN));
                    hit_buckets[i].rows.push(TooltipRow {
                        name: s_name.clone(),
                        color: s_color.clone(),
                        raw: f64::NAN,
                        value: "—".into(),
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
                let b_val = if is_stacked_area { cum[i] } else { y_min };
                let t_val = if is_stacked_area { cum[i] + v } else { v };
                if is_stacked_area {
                    cum[i] += v;
                }
                let py = y_at(t_val);
                top_pts.push((px, py));
                bot_pts.push((px, y_at(b_val)));
                let pct = if totals[i] > 0.0 {
                    ((raw / totals[i]) * 100.0).round() as i64
                } else {
                    0
                };
                hit_buckets[i].rows.push(TooltipRow {
                    name: s_name.clone(),
                    color: s_color.clone(),
                    raw,
                    value: if is_expanded {
                        format!("{pct}%")
                    } else {
                        format_number(raw)
                    },
                    px: Some(px),
                    py: Some(py),
                });
            }
            if has_area {
                let gid = format!("dx-grad-{}-{}", cfg.kind.as_str(), si);
                gradients.push(LinearGradientDef {
                    id: gid.clone(),
                    color: s_color.clone(),
                    top_opacity: if is_stacked_area { 0.5 } else { 0.36 },
                    bot_opacity: 0.02,
                });
                ops.push(SceneOp::Path {
                    d: build_area_band_path(&top_pts, &bot_pts, cfg.curve),
                    fill: format!("url(#{gid})"),
                    fill_opacity: 1.0,
                    stroke: "none".into(),
                    stroke_width: 0.0,
                });
            }
            if cfg.kind != ChartKind::Scatter {
                ops.push(SceneOp::Path {
                    d: build_curve_path(&top_pts, cfg.curve),
                    fill: "none".into(),
                    fill_opacity: 1.0,
                    stroke: s_color.clone(),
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
                        fill: s_color.clone(),
                        fill_opacity: if cfg.kind == ChartKind::Scatter {
                            0.88
                        } else {
                            1.0
                        },
                        stroke: "surface".into(),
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
    }
}

fn nearest_sorted_index(
    buckets: &[HitBucket],
    target: f64,
    axis: fn(&HitBucket) -> f64,
) -> Option<usize> {
    if buckets.is_empty() {
        return None;
    }
    let pos = buckets.partition_point(|b| axis(b) < target);
    if pos == 0 {
        return Some(0);
    }
    if pos >= buckets.len() {
        return Some(buckets.len() - 1);
    }
    let d_prev = (axis(&buckets[pos - 1]) - target).abs();
    let d_curr = (axis(&buckets[pos]) - target).abs();
    Some(if d_prev <= d_curr { pos - 1 } else { pos })
}

/// Zero-clone pointer hit-testing returning the matching bucket index in `scene.hit_buckets`.
/// Uses `O(log N)` binary search (`partition_point`) for sorted Cartesian axes.
pub fn hit_test_scene_index(scene: &SceneIr, rel_x: f64, rel_y: f64) -> Option<usize> {
    if scene.hit_buckets.is_empty() || !rel_x.is_finite() || !rel_y.is_finite() {
        return None;
    }
    match scene.hit_mode {
        HitMode::CartesianX => {
            if rel_x < scene.plot_box.x - 10.0 || rel_x > scene.plot_box.x + scene.plot_box.w + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_x, |b| b.x.unwrap_or(0.0))
        }
        HitMode::CartesianY => {
            if rel_y < scene.plot_box.y - 10.0 || rel_y > scene.plot_box.y + scene.plot_box.h + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_y, |b| b.y.unwrap_or(0.0))
        }
        _ => hit_test_scene(scene, rel_x, rel_y)
            .and_then(|hit| scene.hit_buckets.iter().position(|b| b.index == hit.index)),
    }
}

/// Pointer hit-testing on a compiled [`SceneIr`], returning a cloned [`HitBucket`].
/// Uses `O(log N)` binary search for sorted Cartesian axes and linear scan for polar modes.
pub fn hit_test_scene(scene: &SceneIr, rel_x: f64, rel_y: f64) -> Option<HitBucket> {
    if scene.hit_buckets.is_empty() || !rel_x.is_finite() || !rel_y.is_finite() {
        return None;
    }
    match scene.hit_mode {
        HitMode::CartesianX => {
            if rel_x < scene.plot_box.x - 10.0 || rel_x > scene.plot_box.x + scene.plot_box.w + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_x, |b| b.x.unwrap_or(0.0))
                .map(|i| scene.hit_buckets[i].clone())
        }
        HitMode::CartesianY => {
            if rel_y < scene.plot_box.y - 10.0 || rel_y > scene.plot_box.y + scene.plot_box.h + 10.0
            {
                return None;
            }
            nearest_sorted_index(&scene.hit_buckets, rel_y, |b| b.y.unwrap_or(0.0))
                .map(|i| scene.hit_buckets[i].clone())
        }
        HitMode::PolarSlice => {
            let dx = rel_x - scene.width * 0.5;
            let dy = rel_y - scene.height * 0.5;
            let dist = dx.hypot(dy);
            let mut deg = dy.atan2(dx).to_degrees();
            if deg < -90.0 {
                deg += 360.0;
            }
            scene
                .hit_buckets
                .iter()
                .find(|b| {
                    let in_r = b.in_r.unwrap_or(0.0);
                    let out_r = b.out_r.unwrap_or(0.0);
                    let s = b.start_deg.unwrap_or(0.0);
                    let e = b.end_deg.unwrap_or(0.0);
                    dist >= in_r && dist <= out_r + 6.0 && deg >= s && deg <= e
                })
                .cloned()
        }
        HitMode::PolarRing => {
            let cx = if scene.plot_box.w > 0.0 {
                scene.plot_box.x
            } else {
                scene.width * 0.5
            };
            let cy = if scene.plot_box.h > 0.0 {
                scene.plot_box.y
            } else {
                scene.height * 0.5
            };
            let dist = (rel_x - cx).hypot(rel_y - cy);
            let max_r = if scene.plot_box.w > 0.0 {
                scene.plot_box.w * 0.5 + 12.0
            } else {
                scene.width.min(scene.height) * 0.5 + 12.0
            };
            if dist > max_r {
                return None;
            }
            scene
                .hit_buckets
                .iter()
                .find(|b| {
                    let in_r = b.in_r.unwrap_or(0.0);
                    let out_r = b.out_r.unwrap_or(0.0);
                    dist >= (in_r - 4.0).max(0.0) && dist <= out_r + 4.0
                })
                .or_else(|| {
                    scene.hit_buckets.iter().min_by(|a, b| {
                        let da = (a.x.unwrap_or(0.0) - rel_x).hypot(a.y.unwrap_or(0.0) - rel_y);
                        let db = (b.x.unwrap_or(0.0) - rel_x).hypot(b.y.unwrap_or(0.0) - rel_y);
                        da.total_cmp(&db)
                    })
                })
                .cloned()
        }
        HitMode::PolarRadar => {
            let cx = scene.width * 0.5;
            let cy = scene.height * 0.5;
            let max_r = (scene.width.min(scene.height) * 0.5) + 16.0;
            if (rel_x - cx).hypot(rel_y - cy) > max_r {
                return None;
            }
            scene
                .hit_buckets
                .iter()
                .min_by(|a, b| {
                    let da = (a.x.unwrap_or(0.0) - rel_x).hypot(a.y.unwrap_or(0.0) - rel_y);
                    let db = (b.x.unwrap_or(0.0) - rel_x).hypot(b.y.unwrap_or(0.0) - rel_y);
                    da.total_cmp(&db)
                })
                .cloned()
        }
    }
}

/// Computes rich tooltip analytics (rank, % delta vs prev, % share, vs average) for any hovered bucket.
pub fn compute_tooltip_analytics(scene: &SceneIr, bucket: &HitBucket) -> TooltipAnalytics {
    let bucket_total = |b: &HitBucket| -> f64 {
        b.rows
            .iter()
            .map(|r| if r.raw.is_finite() { r.raw } else { 0.0 })
            .sum()
    };
    let totals: Vec<f64> = scene.hit_buckets.iter().map(bucket_total).collect();
    let cur_idx = scene
        .hit_buckets
        .iter()
        .position(|b| b.index == bucket.index);
    let cur_total = cur_idx
        .map(|i| totals[i])
        .unwrap_or_else(|| bucket_total(bucket));
    let sum_all: f64 = totals.iter().map(|v| v.abs()).sum();
    let avg_all = if totals.is_empty() {
        0.0
    } else {
        totals.iter().sum::<f64>() / totals.len() as f64
    };

    let mut sorted_desc = totals.clone();
    sorted_desc.sort_by(|a, b| b.total_cmp(a));
    let rank = sorted_desc
        .iter()
        .position(|v| (v - cur_total).abs() < 1e-9)
        .map(|i| i + 1)
        .unwrap_or(1);

    let prev_pct = cur_idx.and_then(|i| {
        if i > 0 && totals[i - 1].abs() > 1e-9 {
            Some(((cur_total - totals[i - 1]) / totals[i - 1].abs()) * 100.0)
        } else {
            None
        }
    });
    let vs_avg_pct = if avg_all.abs() > 1e-9 {
        Some(((cur_total - avg_all) / avg_all.abs()) * 100.0)
    } else {
        None
    };
    let share_of_all = if sum_all > 1e-9 {
        Some((cur_total.abs() / sum_all) * 100.0)
    } else {
        None
    };
    let row_max = bucket
        .rows
        .iter()
        .map(|r| if r.raw.is_finite() { r.raw.abs() } else { 0.0 })
        .fold(1e-9_f64, f64::max);
    let row_sum: f64 = bucket
        .rows
        .iter()
        .map(|r| if r.raw.is_finite() { r.raw.abs() } else { 0.0 })
        .sum();

    TooltipAnalytics {
        cur_total,
        rank,
        count: scene.hit_buckets.len(),
        prev_pct,
        vs_avg_pct,
        share_of_all,
        row_max,
        row_sum,
    }
}

/// Computes idle peak/slice leader-line callout arrow geometry.
pub fn compute_peak_callout(scene: &SceneIr) -> Option<PeakCallout> {
    if scene.hit_buckets.is_empty() {
        return None;
    }
    let sum_b = |b: &HitBucket| -> f64 {
        b.rows
            .iter()
            .map(|r| if r.raw.is_finite() { r.raw } else { 0.0 })
            .sum()
    };
    let total_all: f64 = scene.hit_buckets.iter().map(|b| sum_b(b).abs()).sum();
    let best = scene
        .hit_buckets
        .iter()
        .max_by(|a, b| sum_b(a).total_cmp(&sum_b(b)))?;
    let best_val = sum_b(best);
    let color = best
        .rows
        .first()
        .map(|r| r.color.clone())
        .unwrap_or_else(|| "#6366f1".into());
    let short_lbl: String = best.label.chars().take(14).collect();

    match scene.hit_mode {
        HitMode::CartesianX => {
            let ax = best.x?;
            let ay = best
                .rows
                .iter()
                .filter_map(|r| r.py)
                .fold(f64::INFINITY, f64::min);
            let ay = if ay.is_finite() {
                ay
            } else {
                scene.plot_box.y + 28.0
            };
            let text = format!("Peak: {short_lbl} · {}", format_number(best_val));
            let max_bw = (scene.width - 16.0).clamp(60.0, 176.0);
            let box_w =
                ((text.chars().count() as f64) * 6.2 + 18.0).clamp(60.0_f64.min(max_bw), max_bw);
            let on_right = ax < scene.width * 0.62;
            let tx = (if on_right {
                ax + 36.0
            } else {
                ax - box_w - 44.0
            })
            .clamp(8.0, (scene.width - box_w - 8.0).max(8.0));
            let ty = (ay - 38.0).clamp(4.0, (scene.height - 30.0).max(4.0));
            Some(PeakCallout {
                ax,
                ay,
                kx: None,
                ky: None,
                ex: if on_right { tx } else { tx + box_w },
                ey: ty + 11.0,
                tx,
                ty,
                box_w,
                text,
                color,
            })
        }
        HitMode::PolarSlice => {
            let mid_rad = ((best.start_deg? + best.end_deg?) * 0.5).to_radians();
            let cx = scene.width * 0.5;
            let cy = scene.height * 0.5;
            let r = best.out_r.unwrap_or(75.0);
            let ax = cx + mid_rad.cos() * (r * 0.92);
            let ay = cy + mid_rad.sin() * (r * 0.92);
            let kx = cx + mid_rad.cos() * (r + 16.0);
            let ky = cy + mid_rad.sin() * (r + 16.0);
            let share = if total_all > 0.0 {
                ((best_val.abs() / total_all) * 100.0).round() as i64
            } else {
                0
            };
            let text = format!("{short_lbl} · {share}%");
            let max_bw = (scene.width - 16.0).clamp(60.0, 156.0);
            let box_w =
                ((text.chars().count() as f64) * 6.3 + 16.0).clamp(60.0_f64.min(max_bw), max_bw);
            let on_right = mid_rad.cos() >= 0.0;
            let tx = (if on_right {
                kx + 10.0
            } else {
                kx - box_w - 10.0
            })
            .clamp(6.0, (scene.width - box_w - 6.0).max(6.0));
            let ty = (ky - 11.0).clamp(6.0, (scene.height - 26.0).max(6.0));
            Some(PeakCallout {
                ax,
                ay,
                kx: Some(kx),
                ky: Some(ky),
                ex: if on_right { tx } else { tx + box_w },
                ey: ty + 11.0,
                tx,
                ty,
                box_w,
                text,
                color,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::DataPoint;

    #[test]
    fn test_scene_ir_and_hit_test() {
        let series = vec![ChartSeries::new(
            "Sales",
            vec![
                DataPoint::new("Jan", 120.0),
                DataPoint::new("Feb", 240.0),
                DataPoint::new("Mar", 180.0),
            ],
        )];
        let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::default());
        assert_eq!(scene.hit_buckets.len(), 3);
        let hit = hit_test_scene(&scene, scene.hit_buckets[1].x.unwrap(), 100.0).unwrap();
        assert_eq!(hit.label, "Feb");
        let meta = compute_tooltip_analytics(&scene, &hit);
        assert_eq!(meta.rank, 1);
        assert!((meta.prev_pct.unwrap() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn test_candlestick_axes_gridlines_and_value_labels() {
        let candles = vec![
            Candle {
                label: "Mon".into(),
                open: 410.0,
                high: 468.0,
                low: 392.0,
                close: 452.0,
            },
            Candle {
                label: "Tue".into(),
                open: 452.0,
                high: 486.0,
                low: 430.0,
                close: 441.0,
            },
            Candle {
                label: "Wed".into(),
                open: 441.0,
                high: 512.0,
                low: 438.0,
                close: 498.0,
            },
        ];
        let cfg = SceneConfig {
            kind: ChartKind::Candlestick,
            show_grid: true,
            show_axes: true,
            show_labels: true,
            ..Default::default()
        };
        let sc = build_chart_scene(&[], &candles, &BTreeSet::new(), &cfg);
        let grid_lines = sc
            .ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    SceneOp::Line { stroke, .. } if stroke == "grid" || stroke == "grid-strong"
                )
            })
            .count();
        let axis_texts = sc
            .ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    SceneOp::Text {
                        kind: TextKind::Axis,
                        ..
                    }
                )
            })
            .count();
        let val_texts = sc
            .ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    SceneOp::Text {
                        kind: TextKind::Value,
                        ..
                    }
                )
            })
            .count();
        assert!(grid_lines >= 2);
        assert!(axis_texts >= candles.len() + 2);
        assert_eq!(val_texts, candles.len());
    }

    #[test]
    fn test_stacked_area_edge_label_alignment() {
        let s = vec![
            ChartSeries::new(
                "A",
                vec![
                    DataPoint::new("Jan", 100.0),
                    DataPoint::new("Feb", 150.0),
                    DataPoint::new("Mar", 200.0),
                ],
            ),
            ChartSeries::new(
                "B",
                vec![
                    DataPoint::new("Jan", 50.0),
                    DataPoint::new("Feb", 75.0),
                    DataPoint::new("Mar", 100.0),
                ],
            ),
        ];
        let cfg = SceneConfig {
            kind: ChartKind::StackedArea,
            show_labels: true,
            ..Default::default()
        };
        let sc = build_chart_scene(&s, &[], &BTreeSet::new(), &cfg);
        let vals: Vec<_> = sc
            .ops
            .iter()
            .filter_map(|op| match op {
                SceneOp::Text {
                    align,
                    kind: TextKind::Value,
                    ..
                } => Some(*align),
                _ => None,
            })
            .collect();
        assert_eq!(
            vals,
            vec![TextAlign::Start, TextAlign::Middle, TextAlign::End]
        );
    }

    #[test]
    fn all_15_chart_kinds_compile_without_nan_paths() {
        let series = vec![
            ChartSeries::new(
                "A",
                vec![
                    DataPoint::new("Jan", 120.0),
                    DataPoint::new("Feb", 180.0),
                    DataPoint::new("Mar", 150.0),
                    DataPoint::new("Apr", 220.0),
                ],
            ),
            ChartSeries::new(
                "B",
                vec![
                    DataPoint::new("Jan", 80.0),
                    DataPoint::new("Feb", 95.0),
                    DataPoint::new("Mar", 110.0),
                    DataPoint::new("Apr", 130.0),
                ],
            ),
        ];
        let candles = vec![
            Candle {
                label: "D1".into(),
                open: 100.0,
                high: 120.0,
                low: 95.0,
                close: 115.0,
            },
            Candle {
                label: "D2".into(),
                open: 115.0,
                high: 125.0,
                low: 105.0,
                close: 108.0,
            },
        ];
        let kinds = [
            ChartKind::Area,
            ChartKind::StackedArea,
            ChartKind::StackedAreaExpanded,
            ChartKind::Line,
            ChartKind::Bar,
            ChartKind::StackedBar,
            ChartKind::HorizontalBar,
            ChartKind::DivergingBar,
            ChartKind::Scatter,
            ChartKind::Pie,
            ChartKind::Donut,
            ChartKind::Radar,
            ChartKind::RadialBar,
            ChartKind::Sparkline,
            ChartKind::Candlestick,
        ];
        let hidden = BTreeSet::new();
        for kind in kinds {
            let cfg = SceneConfig {
                kind,
                ..SceneConfig::default()
            };
            let scene = build_chart_scene(&series, &candles, &hidden, &cfg);
            assert!(!scene.ops.is_empty(), "{kind:?} produced empty ops");
            for op in &scene.ops {
                if let SceneOp::Path { d, .. } = op {
                    assert!(
                        !d.contains("NaN") && !d.contains("inf"),
                        "{kind:?} path invalid: {d}"
                    );
                }
            }
        }
    }

    #[test]
    fn hit_test_scene_index_matches_cartesian_x() {
        let series = vec![ChartSeries::new(
            "Rev",
            vec![
                DataPoint::new("Q1", 10.0),
                DataPoint::new("Q2", 40.0),
                DataPoint::new("Q3", 25.0),
                DataPoint::new("Q4", 80.0),
            ],
        )];
        let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::default());
        for (expected_idx, bucket) in scene.hit_buckets.iter().enumerate() {
            let bx = bucket.x.unwrap();
            assert_eq!(hit_test_scene_index(&scene, bx, 100.0), Some(expected_idx));
        }
    }

    #[test]
    fn line_and_area_scenes_split_on_nan_gaps() {
        let series = vec![ChartSeries::new(
            "Telemetry",
            vec![
                DataPoint::new("T1", 10.0),
                DataPoint::new("T2", 25.0),
                DataPoint::new("T3", f64::NAN),
                DataPoint::new("T4", 30.0),
                DataPoint::new("T5", 15.0),
            ],
        )];
        let hidden = BTreeSet::new();

        for kind in [ChartKind::Line, ChartKind::Area] {
            let cfg = SceneConfig {
                kind,
                show_dots: true,
                ..SceneConfig::default()
            };
            let scene = build_chart_scene(&series, &[], &hidden, &cfg);
            let paths: Vec<&str> = scene
                .ops
                .iter()
                .filter_map(|op| match op {
                    SceneOp::Path { d, .. } => Some(d.as_str()),
                    _ => None,
                })
                .collect();
            assert!(!paths.is_empty());
            for d in paths {
                assert_eq!(d.matches('M').count(), 2, "{kind:?} must split on NaN: {d}");
                assert!(!d.contains("NaN") && !d.contains("inf"));
            }
            let dot_count = scene
                .ops
                .iter()
                .filter(|op| matches!(op, SceneOp::Circle { .. }))
                .count();
            assert_eq!(dot_count, 4, "{kind:?} must skip dot for NaN point");
            assert!(scene.hit_buckets[2].rows[0].py.is_none());
        }
    }

    #[test]
    fn hit_test_polar_slice_ring_and_radar() {
        let series = vec![ChartSeries::new(
            "Share",
            vec![
                DataPoint::new("Alpha", 50.0),
                DataPoint::new("Beta", 30.0),
                DataPoint::new("Gamma", 20.0),
            ],
        )];
        let hidden = BTreeSet::new();

        // PolarSlice (Donut)
        let donut = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::Donut,
                ..SceneConfig::default()
            },
        );
        let b0 = &donut.hit_buckets[0];
        let mid_r = (b0.in_r.unwrap() + b0.out_r.unwrap()) * 0.5;
        let mid_rad = ((b0.start_deg.unwrap() + b0.end_deg.unwrap()) * 0.5).to_radians();
        let hx = donut.width * 0.5 + mid_r * mid_rad.cos();
        let hy = donut.height * 0.5 + mid_r * mid_rad.sin();
        assert_eq!(hit_test_scene_index(&donut, hx, hy), Some(0));

        // PolarRing (RadialBar)
        let radial = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::RadialBar,
                ..SceneConfig::default()
            },
        );
        let r0 = &radial.hit_buckets[0];
        assert_eq!(
            hit_test_scene_index(&radial, r0.x.unwrap(), r0.y.unwrap()),
            Some(0)
        );

        // PolarRadar (Radar)
        let radar = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::Radar,
                ..SceneConfig::default()
            },
        );
        let a1 = &radar.hit_buckets[1];
        assert_eq!(
            hit_test_scene_index(&radar, a1.x.unwrap(), a1.y.unwrap()),
            Some(1)
        );
    }
}
