//! Shared preparation logic for Cartesian scenes: label joining, zero-allocation numeric X
//! parsing/sorting, brush-before-LTTB slicing (single & multi-series normalized), adaptive
//! downsampling, dual Y-axis domain computation, and continuous bar X-inset calculation.

use std::collections::HashMap;

use crate::data::{ChartKind, DownsampleMode, YAxisSide};
use crate::math::{lttb_downsample_by, lttb_downsample_multi};

use super::super::overlays::{build_y_scale, estimate_axis_pad};
use super::super::{
    ADAPTIVE_AUTO_THRESHOLD, Scale, SceneConfig, SeriesSource, VisibleSeries, XScaleKind,
    YScaleKind, format_opt, parse_timestamp_ms,
};

/// Shared computed geometry and scales passed into `bars::render_bars` and
/// `lines::render_lines_areas_scatter`.
pub(super) struct CartesianCtx<'a> {
    pub cfg: &'a SceneConfig,
    pub visible: &'a [VisibleSeries<'a>],
    pub n: usize,
    pub pad_t: f64,
    pub plot_h: f64,
    pub bar_slot_w: f64,
    pub is_spark: bool,
    pub is_expanded: bool,
    pub is_stacked_area: bool,
    pub is_stacked_bar: bool,
    pub is_diverging: bool,
    pub is_log_y: bool,
    pub is_log_y2: bool,
    pub has_left_axis: bool,
    pub has_right_axis: bool,
    pub y_scale: Scale,
    pub y_min: f64,
    pub y2_scale: Option<Scale>,
    pub x_scale: Scale,
    pub sorted_x: Option<Vec<f64>>,
    pub pos_totals: Vec<f64>,
    pub any_finite: Vec<bool>,
    pub order: Vec<usize>,
    pub joined_labels: Vec<String>,
    pub joined_maps: Vec<HashMap<String, f64>>,
}

impl<'a> CartesianCtx<'a> {
    #[inline]
    pub fn value_at(&self, si: usize, pos: usize) -> f64 {
        let raw_i = self.order[pos];
        if self.cfg.join_by_label && !self.joined_labels.is_empty() {
            self.joined_maps[si]
                .get(self.joined_labels[raw_i].as_str())
                .copied()
                .unwrap_or(f64::NAN)
        } else {
            self.visible[si].source.value_at(raw_i)
        }
    }

    #[inline]
    pub fn label_at(&self, pos: usize) -> String {
        let raw_i = self.order[pos];
        if self.cfg.join_by_label && !self.joined_labels.is_empty() {
            self.joined_labels[raw_i].clone()
        } else {
            self.visible
                .first()
                .map(|s| s.source.label_str(raw_i).into_owned())
                .unwrap_or_else(|| (raw_i + 1).to_string())
        }
    }

    #[inline]
    pub fn x_at(&self, pos: usize) -> f64 {
        match &self.sorted_x {
            Some(xs) => self.x_scale.map(xs[pos]),
            None => self.x_scale.map(pos as f64),
        }
    }

    #[inline]
    pub fn y_at(&self, v: f64) -> f64 {
        self.y_scale.map(v)
    }

    #[inline]
    pub fn y_at_side(&self, side: YAxisSide, v: f64) -> f64 {
        if side == YAxisSide::Right
            && let Some(ref y2s) = self.y2_scale
        {
            y2s.map(v)
        } else {
            self.y_scale.map(v)
        }
    }

    #[inline]
    pub fn fmt_for_side(&self, side: YAxisSide, v: f64) -> String {
        if side == YAxisSide::Right && self.has_right_axis {
            format_opt(self.cfg.y2_formatter.as_ref(), v)
        } else {
            format_opt(self.cfg.y_formatter.as_ref(), v)
        }
    }

    #[inline]
    pub fn custom_for_side(&self, side: YAxisSide, v: f64) -> Option<String> {
        if side == YAxisSide::Right && self.has_right_axis {
            self.cfg.y2_formatter.as_ref().map(|f| f.format(v))
        } else {
            self.cfg.y_formatter.as_ref().map(|f| f.format(v))
        }
    }
}

pub(super) struct PreparedCartesian<'a> {
    pub ctx: CartesianCtx<'a>,
    pub pad_l: f64,
    pub plot_w: f64,
    pub ticks: Vec<f64>,
    pub y2_pair: Option<(Scale, Vec<f64>)>,
    pub source_spans: Vec<(usize, usize)>,
}

fn resolve_cap(
    mode: DownsampleMode,
    max_points: Option<usize>,
    est_plot_w: f64,
    len: usize,
    chart_supports_auto: bool,
) -> Option<usize> {
    match mode {
        DownsampleMode::None => None,
        DownsampleMode::Auto => {
            if !chart_supports_auto {
                return None;
            }
            if let Some(cap) = max_points {
                (cap >= 3 && len > cap).then_some(cap)
            } else if len > ADAPTIVE_AUTO_THRESHOLD {
                let adaptive = (est_plot_w * 2.0).round().clamp(512.0, 2048.0) as usize;
                (len > adaptive).then_some(adaptive)
            } else {
                None
            }
        }
        DownsampleMode::Adaptive => {
            if !chart_supports_auto {
                return None;
            }
            let adaptive = (est_plot_w * 2.0).round().clamp(256.0, 2048.0) as usize;
            let cap = max_points.map_or(adaptive, |m| m.min(adaptive));
            (cap >= 3 && len > cap).then_some(cap)
        }
        DownsampleMode::Lttb => {
            let cap = max_points
                .unwrap_or_else(|| (est_plot_w * 2.0).round().clamp(256.0, 2048.0) as usize);
            (cap >= 3 && len > cap).then_some(cap)
        }
    }
}

pub(super) fn prepare_cartesian<'a>(
    visible: &'a [VisibleSeries<'a>],
    w: f64,
    h: f64,
    cfg: &'a SceneConfig,
) -> Option<PreparedCartesian<'a>> {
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
    let is_log_y = matches!(cfg.y_scale, YScaleKind::Log { .. }) && !is_expanded;
    let is_log_y2 = matches!(cfg.y2_scale, YScaleKind::Log { .. }) && !is_expanded;
    let can_dual_axis =
        !is_spark && !is_expanded && !is_stacked_area && !is_stacked_bar && !is_diverging;
    let has_right_axis = can_dual_axis && visible.iter().any(|s| s.y_axis == YAxisSide::Right);
    let has_left_axis = !has_right_axis || visible.iter().any(|s| s.y_axis == YAxisSide::Left);

    let x_domain = cfg.x_domain.sanitize();
    let y_domain = cfg.y_domain.sanitize();
    let y2_domain = cfg.y2_domain.sanitize();

    // Optional label-based series alignment (`join_by_label = true`)
    let joined_labels: Vec<String>;
    let joined_maps: Vec<HashMap<String, f64>>;
    let raw_n = if cfg.join_by_label && visible.len() > 1 {
        let mut labels = Vec::new();
        let mut seen = HashMap::<String, usize>::new();
        let mut maps = Vec::with_capacity(visible.len());
        for s in visible {
            let len = s.source.len();
            let mut m = HashMap::with_capacity(len);
            for i in 0..len {
                let lbl = s.source.label_str(i).into_owned();
                if !seen.contains_key(&lbl) {
                    seen.insert(lbl.clone(), labels.len());
                    labels.push(lbl.clone());
                }
                m.insert(lbl, s.source.value_at(i));
            }
            maps.push(m);
        }
        joined_labels = labels;
        joined_maps = maps;
        joined_labels.len()
    } else {
        joined_labels = Vec::new();
        joined_maps = Vec::new();
        visible.iter().map(|s| s.source.len()).max().unwrap_or(0)
    };

    if raw_n == 0 {
        return None;
    }

    let use_join = cfg.join_by_label && !joined_labels.is_empty();
    let first_src = visible.first().map(|s| &s.source);
    let raw_label_at = |i: usize| -> String {
        if use_join {
            joined_labels[i].clone()
        } else {
            first_src
                .map(|src| src.label_str(i).into_owned())
                .unwrap_or_else(|| (i + 1).to_string())
        }
    };
    let raw_value_at = |si: usize, i: usize| -> f64 {
        if use_join {
            joined_maps[si]
                .get(joined_labels[i].as_str())
                .copied()
                .unwrap_or(f64::NAN)
        } else {
            visible[si].source.value_at(i)
        }
    };

    // Monotonically sort continuous X-scales (`Linear` / `Time`).
    // Fast path: when primary series is columnar `Numeric` with explicit `x`, sort directly on f64.
    let mut order: Vec<usize> = (0..raw_n).collect();
    let mut sorted_x: Option<Vec<f64>> = None;
    let mut continuous_x_kind: Option<XScaleKind> = None;

    match cfg.x_scale {
        XScaleKind::Category => {}
        XScaleKind::Linear | XScaleKind::Time => {
            let numeric_x = if !use_join {
                first_src.and_then(|s| match s {
                    SeriesSource::Numeric(nref) => nref.x(),
                    _ => None,
                })
            } else {
                None
            };
            if let Some(xs) = numeric_x
                && xs.len() == raw_n
                && xs.iter().all(|v| v.is_finite())
            {
                let mut pairs: Vec<(usize, f64)> = xs.iter().copied().enumerate().collect();
                pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                order = pairs.iter().map(|&(i, _)| i).collect();
                sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                continuous_x_kind = Some(cfg.x_scale);
            } else if cfg.x_scale == XScaleKind::Linear {
                let mut pairs: Vec<(usize, f64)> = Vec::with_capacity(raw_n);
                let mut all_valid = true;
                for i in 0..raw_n {
                    if let Some(v) = raw_label_at(i)
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                    {
                        pairs.push((i, v));
                    } else {
                        all_valid = false;
                        break;
                    }
                }
                if all_valid && !pairs.is_empty() {
                    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                    order = pairs.iter().map(|&(i, _)| i).collect();
                    sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                    continuous_x_kind = Some(XScaleKind::Linear);
                }
            } else {
                let mut pairs: Vec<(usize, f64)> = Vec::with_capacity(raw_n);
                let mut all_valid = true;
                for i in 0..raw_n {
                    if let Some(ms) = parse_timestamp_ms(&raw_label_at(i)) {
                        pairs.push((i, ms));
                    } else {
                        all_valid = false;
                        break;
                    }
                }
                if all_valid && !pairs.is_empty() {
                    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
                    order = pairs.iter().map(|&(i, _)| i).collect();
                    sorted_x = Some(pairs.into_iter().map(|(_, x)| x).collect());
                    continuous_x_kind = Some(XScaleKind::Time);
                }
            }
        }
    }

    // Step 1: Apply optional interactive brush/zoom inclusive bucket window on FULL raw data.
    let mut base_offset = 0usize;
    let mut remapped = false;
    if let Some((b_start, b_end)) = cfg.brush_range
        && order.len() >= 2
    {
        let last = order.len() - 1;
        let lo = b_start.min(b_end).min(last);
        let hi = b_start.max(b_end).min(last);
        if hi > lo {
            base_offset = lo;
            remapped = true;
            order = order[lo..=hi].to_vec();
            if let Some(ref xs) = sorted_x {
                sorted_x = Some(xs[lo..=hi].to_vec());
            }
        }
    }

    // Step 2: Chart-aware LTTB downsampling AFTER brush slicing so zoomed views show full detail.
    let chart_supports_auto = matches!(
        cfg.kind,
        ChartKind::Line
            | ChartKind::Area
            | ChartKind::StackedArea
            | ChartKind::StackedAreaExpanded
            | ChartKind::Sparkline
    );
    let est_plot_w = (w - 64.0).max(40.0);
    let mut source_spans: Vec<(usize, usize)> = Vec::new();
    if let Some(cap) = resolve_cap(
        cfg.downsample_mode,
        cfg.max_points,
        est_plot_w,
        order.len(),
        chart_supports_auto,
    ) {
        let series_count = visible.len();
        let kept_local = if series_count <= 1 {
            lttb_downsample_by(order.len(), |pos| raw_value_at(0, order[pos]), cap)
        } else if is_stacked_area || is_expanded {
            lttb_downsample_by(
                order.len(),
                |pos| {
                    let idx = order[pos];
                    let mut sum = 0.0_f64;
                    let mut any = false;
                    for si in 0..series_count {
                        let v = raw_value_at(si, idx);
                        if v.is_finite() {
                            sum += v.max(0.0);
                            any = true;
                        }
                    }
                    if any { sum } else { f64::NAN }
                },
                cap,
            )
        } else {
            lttb_downsample_multi(
                order.len(),
                series_count,
                |si, pos| raw_value_at(si, order[pos]),
                cap,
            )
        };
        source_spans = kept_local
            .iter()
            .map(|&k| (base_offset + k, base_offset + k))
            .collect();
        order = kept_local.iter().map(|&k| order[k]).collect();
        if let Some(ref xs) = sorted_x {
            sorted_x = Some(kept_local.iter().map(|&k| xs[k]).collect());
        }
    } else if remapped {
        source_spans = (0..order.len())
            .map(|k| (base_offset + k, base_offset + k))
            .collect();
    }

    let n = order.len();
    if n == 0 {
        return None;
    }

    let value_at = |si: usize, pos: usize| -> f64 { raw_value_at(si, order[pos]) };

    let mut pos_totals = vec![0.0_f64; n];
    let mut neg_totals = vec![0.0_f64; n];
    let mut any_finite = vec![false; n];
    if is_stacked_area || is_stacked_bar || is_expanded {
        for si in 0..visible.len() {
            for pos in 0..n {
                let v = value_at(si, pos);
                if v.is_finite() {
                    any_finite[pos] = true;
                    if is_stacked_bar && !is_log_y && v < 0.0 {
                        neg_totals[pos] += v;
                    } else {
                        pos_totals[pos] += v.max(0.0);
                    }
                }
            }
        }
    }

    let compute_side_minmax = |target_side: Option<YAxisSide>, log_mode: bool| -> (f64, f64) {
        let mut mn = f64::INFINITY;
        let mut pos_mn = f64::INFINITY;
        let mut mx = f64::NEG_INFINITY;
        for (si, s) in visible.iter().enumerate() {
            if let Some(ts) = target_side
                && s.y_axis != ts
            {
                continue;
            }
            for pos in 0..n {
                let v = value_at(si, pos);
                if v.is_finite() {
                    mn = mn.min(v);
                    if v > 0.0 {
                        pos_mn = pos_mn.min(v);
                    }
                    mx = mx.max(v);
                }
            }
        }
        if !mn.is_finite() || !mx.is_finite() {
            (if log_mode { 1.0 } else { 0.0 }, 10.0)
        } else if log_mode {
            let lo = if pos_mn.is_finite() { pos_mn } else { 1.0 };
            let hi = mx.max(lo * 10.0);
            (lo, hi)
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

    let (auto_min, auto_max) = if is_expanded {
        (0.0, 100.0)
    } else if is_stacked_area || is_stacked_bar {
        let mx = pos_totals.iter().copied().fold(0.0_f64, f64::max);
        let mn_neg = neg_totals.iter().copied().fold(0.0_f64, f64::min);
        if is_log_y {
            let pos_min = pos_totals
                .iter()
                .copied()
                .filter(|&v| v.is_finite() && v > 0.0)
                .fold(f64::INFINITY, f64::min);
            let lo = if pos_min.is_finite() { pos_min } else { 1.0 };
            (lo, mx.max(lo * 10.0))
        } else {
            let hi = if mx > 0.0 {
                mx
            } else if mn_neg < 0.0 {
                0.0
            } else {
                10.0
            };
            (mn_neg.min(0.0), hi)
        }
    } else if has_right_axis && !has_left_axis {
        // Right-only dual-axis: fit primary scale to right axis so gridlines still render cleanly.
        compute_side_minmax(Some(YAxisSide::Right), is_log_y2)
    } else if has_right_axis {
        compute_side_minmax(Some(YAxisSide::Left), is_log_y)
    } else {
        compute_side_minmax(None, is_log_y)
    };

    let pad_t = if is_spark { 4.0 } else { 20.0 };
    let pad_b = if is_spark {
        4.0
    } else if cfg.show_axes {
        28.0
    } else {
        10.0
    };
    let plot_h = (h - pad_t - pad_b).max(30.0);

    let (primary_scale_kind, primary_domain) = if has_right_axis && !has_left_axis {
        (cfg.y2_scale, y2_domain)
    } else {
        (cfg.y_scale, y_domain)
    };
    let (y_scale, ticks) = build_y_scale(
        primary_scale_kind,
        primary_domain,
        auto_min,
        auto_max,
        is_bar,
        is_expanded,
        pad_t,
        plot_h,
    );
    let y_min = match y_scale {
        Scale::Linear { domain_min, .. } | Scale::Log { domain_min, .. } => domain_min,
        _ => ticks.first().copied().unwrap_or(0.0),
    };

    let y2_pair = if has_right_axis {
        let (r_min, r_max) = compute_side_minmax(Some(YAxisSide::Right), is_log_y2);
        Some(build_y_scale(
            cfg.y2_scale,
            y2_domain,
            r_min,
            r_max,
            is_bar,
            false,
            pad_t,
            plot_h,
        ))
    } else {
        None
    };

    let max_gutter = (w * 0.22).clamp(48.0, 88.0);
    let pad_l = if is_spark {
        4.0
    } else if cfg.show_axes && has_left_axis {
        estimate_axis_pad(
            &ticks,
            |t| {
                if is_expanded {
                    format!("{}%", t.round() as i64)
                } else {
                    format_opt(cfg.y_formatter.as_ref(), t)
                }
            },
            48.0,
            max_gutter,
        )
    } else {
        14.0
    };
    let pad_r = if is_spark {
        4.0
    } else if cfg.show_axes
        && let Some((_, ref r_ticks)) = y2_pair
    {
        estimate_axis_pad(
            r_ticks,
            |t| format_opt(cfg.y2_formatter.as_ref(), t),
            52.0,
            max_gutter,
        )
    } else {
        16.0
    };
    let plot_w = (w - pad_l - pad_r).max(40.0);

    let mut bar_slot_w = plot_w / (n as f64);
    let x_scale = match (continuous_x_kind, &sorted_x) {
        (Some(XScaleKind::Linear), Some(xs)) => {
            let auto_xmin = xs.first().copied().unwrap_or(0.0);
            let auto_xmax = xs.last().copied().unwrap_or(1.0);
            let d_min = x_domain.min.unwrap_or(auto_xmin);
            let d_max = x_domain.max.unwrap_or(auto_xmax).max(d_min + 1e-9);
            let mut r_start = pad_l;
            let mut r_end = pad_l + plot_w;
            if is_bar {
                let probe = Scale::Linear {
                    domain_min: d_min,
                    domain_max: d_max,
                    range_start: r_start,
                    range_end: r_end,
                };
                let mut min_dx = f64::INFINITY;
                for w_pair in xs.windows(2) {
                    let dx = (probe.map(w_pair[1]) - probe.map(w_pair[0])).abs();
                    if dx > 1e-6 {
                        min_dx = min_dx.min(dx);
                    }
                }
                let raw_slot = if min_dx.is_finite() {
                    min_dx.min(plot_w / (n as f64))
                } else {
                    plot_w / (n as f64)
                };
                bar_slot_w = raw_slot.clamp(6.0, 56.0);
                let inset = (bar_slot_w * 0.5).min(plot_w * 0.25);
                r_start = pad_l + inset;
                r_end = pad_l + plot_w - inset;
            }
            Scale::Linear {
                domain_min: d_min,
                domain_max: d_max,
                range_start: r_start,
                range_end: r_end,
            }
        }
        (Some(XScaleKind::Time), Some(xs)) => {
            let auto_xmin = xs.first().copied().unwrap_or(0.0);
            let auto_xmax = xs.last().copied().unwrap_or(86_400_000.0);
            let d_min = x_domain.min.unwrap_or(auto_xmin);
            let d_max = x_domain.max.unwrap_or(auto_xmax).max(d_min + 1.0);
            let mut r_start = pad_l;
            let mut r_end = pad_l + plot_w;
            if is_bar {
                let probe = Scale::Time {
                    domain_min_ms: d_min,
                    domain_max_ms: d_max,
                    range_start: r_start,
                    range_end: r_end,
                };
                let mut min_dx = f64::INFINITY;
                for w_pair in xs.windows(2) {
                    let dx = (probe.map(w_pair[1]) - probe.map(w_pair[0])).abs();
                    if dx > 1e-6 {
                        min_dx = min_dx.min(dx);
                    }
                }
                let raw_slot = if min_dx.is_finite() {
                    min_dx.min(plot_w / (n as f64))
                } else {
                    plot_w / (n as f64)
                };
                bar_slot_w = raw_slot.clamp(6.0, 56.0);
                let inset = (bar_slot_w * 0.5).min(plot_w * 0.25);
                r_start = pad_l + inset;
                r_end = pad_l + plot_w - inset;
            }
            Scale::Time {
                domain_min_ms: d_min,
                domain_max_ms: d_max,
                range_start: r_start,
                range_end: r_end,
            }
        }
        _ => Scale::Category {
            count: n,
            range_start: pad_l,
            range_end: pad_l + plot_w,
            padded: is_bar,
        },
    };

    Some(PreparedCartesian {
        ctx: CartesianCtx {
            cfg,
            visible,
            n,
            pad_t,
            plot_h,
            bar_slot_w,
            is_spark,
            is_expanded,
            is_stacked_area,
            is_stacked_bar,
            is_diverging,
            is_log_y,
            is_log_y2,
            has_left_axis,
            has_right_axis,
            y_scale,
            y_min,
            y2_scale: y2_pair.as_ref().map(|(s, _)| *s),
            x_scale,
            sorted_x,
            pos_totals,
            any_finite,
            order,
            joined_labels,
            joined_maps,
        },
        pad_l,
        plot_w,
        ticks,
        y2_pair,
        source_spans,
    })
}
