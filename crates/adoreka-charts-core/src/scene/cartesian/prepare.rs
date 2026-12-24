//! Shared preparation logic for Cartesian scenes: dense flat-matrix label joining,
//! zero-allocation numeric X parsing/sorting, brush-before-LTTB slicing (single & multi-series
//! normalized), adaptive downsampling, dual Y-axis domain computation, and slot layout.

use std::collections::HashMap;

use crate::data::{ChartKind, YAxisSide};
use crate::math::{
    WaterfallStep, compute_waterfall_steps, lttb_downsample_by, lttb_downsample_multi,
};

use super::super::layout::{build_x_scale_and_slot, compute_brush_window, resolve_continuous_x};
use super::super::overlays::{build_y_scale, estimate_axis_pad};
use super::super::{
    JoinDuplicatePolicy, Scale, SceneConfig, SceneWarning, SeriesSource, VisibleSeries, YScaleKind,
    format_opt, resolve_downsample_cap,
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
    pub is_waterfall: bool,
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
    pub waterfall_steps: Vec<WaterfallStep>,
    pub any_finite: Vec<bool>,
    pub order: Option<Vec<usize>>,
    pub base_offset: usize,
    pub joined_labels: Vec<String>,
    /// Flat row-major matrix of length `visible.len() * joined_labels.len()` (`si * raw_n + col`).
    pub joined_matrix: Vec<f64>,
    pub joined_stride: usize,
}

impl<'a> CartesianCtx<'a> {
    #[inline]
    pub fn raw_index(&self, pos: usize) -> usize {
        match &self.order {
            Some(ord) => ord[pos],
            None => self.base_offset + pos,
        }
    }

    #[inline]
    pub fn value_at(&self, si: usize, pos: usize) -> f64 {
        let raw_i = self.raw_index(pos);
        if self.joined_stride > 0 {
            self.joined_matrix[si * self.joined_stride + raw_i]
        } else {
            self.visible[si].source.value_at(raw_i)
        }
    }

    #[inline]
    pub fn label_at(&self, pos: usize) -> String {
        let raw_i = self.raw_index(pos);
        if self.joined_stride > 0 {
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
}

pub(super) struct PreparedCartesian<'a> {
    pub ctx: CartesianCtx<'a>,
    pub pad_l: f64,
    pub plot_w: f64,
    pub ticks: Vec<f64>,
    pub y2_pair: Option<(Scale, Vec<f64>)>,
    pub source_spans: Vec<(usize, usize)>,
    pub warnings: Vec<SceneWarning>,
}

/// Aligns multiple series by label into a dense row-major `Vec<f64>` matrix (`NaN` for missing),
/// resolving duplicate labels per series according to `policy` and emitting
/// [`SceneWarning::DuplicateJoinedLabel`] diagnostics when collisions occur.
fn build_label_join(
    visible: &[VisibleSeries<'_>],
    policy: JoinDuplicatePolicy,
) -> (Vec<String>, Vec<f64>, usize, Vec<SceneWarning>) {
    let mut labels = Vec::new();
    let mut index_by_label = HashMap::<String, usize>::new();
    // Pass 1: discover unique union of labels in insertion order.
    for s in visible {
        let len = s.source.len();
        for i in 0..len {
            let lbl = s.source.label_str(i);
            if !index_by_label.contains_key(lbl.as_ref()) {
                let owned = lbl.into_owned();
                let col = labels.len();
                labels.push(owned.clone());
                index_by_label.insert(owned, col);
            }
        }
    }
    let stride = labels.len();
    let total_cells = visible.len() * stride;
    let mut matrix = vec![f64::NAN; total_cells];
    let mut seen_counts = vec![0u32; total_cells];
    let mut finite_counts = if matches!(policy, JoinDuplicatePolicy::Mean) {
        vec![0u32; total_cells]
    } else {
        Vec::new()
    };
    let mut warnings = Vec::new();

    // Pass 2: populate flat dense matrix with explicit duplicate-collision handling.
    for (si, s) in visible.iter().enumerate() {
        let row_offset = si * stride;
        let len = s.source.len();
        for i in 0..len {
            let lbl = s.source.label_str(i);
            if let Some(&col) = index_by_label.get(lbl.as_ref()) {
                let cell = row_offset + col;
                let v = s.source.value_at(i);
                let count = seen_counts[cell] + 1;
                seen_counts[cell] = count;
                if count == 1 {
                    matrix[cell] = v;
                    if !finite_counts.is_empty() && v.is_finite() {
                        finite_counts[cell] = 1;
                    }
                } else {
                    match policy {
                        JoinDuplicatePolicy::Last => {
                            matrix[cell] = v;
                        }
                        JoinDuplicatePolicy::First => {}
                        JoinDuplicatePolicy::Sum | JoinDuplicatePolicy::Mean => {
                            if v.is_finite() {
                                if matrix[cell].is_finite() {
                                    matrix[cell] += v;
                                } else {
                                    matrix[cell] = v;
                                }
                                if !finite_counts.is_empty() {
                                    finite_counts[cell] += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        for (col, label) in labels.iter().enumerate() {
            let cell = row_offset + col;
            if !finite_counts.is_empty() && finite_counts[cell] > 1 {
                matrix[cell] /= f64::from(finite_counts[cell]);
            }
            if seen_counts[cell] > 1 {
                warnings.push(SceneWarning::DuplicateJoinedLabel {
                    series_name: std::sync::Arc::clone(&s.name),
                    label: label.clone(),
                    occurrences: seen_counts[cell] as usize,
                });
            }
        }
    }
    (labels, matrix, stride, warnings)
}

fn compute_side_minmax(
    visible: &[VisibleSeries<'_>],
    n: usize,
    target_side: Option<YAxisSide>,
    log_mode: bool,
    is_bar: bool,
    value_at: &impl Fn(usize, usize) -> f64,
) -> (f64, f64) {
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
}

struct BrushedOrder {
    order: Option<Vec<usize>>,
    sorted_x: Option<Vec<f64>>,
    base_offset: usize,
    n: usize,
    source_spans: Vec<(usize, usize)>,
}

#[allow(clippy::too_many_arguments)]
fn apply_brush_and_lttb(
    visible: &[VisibleSeries<'_>],
    raw_n: usize,
    order_opt: Option<Vec<usize>>,
    sorted_x_opt: Option<Vec<f64>>,
    w: f64,
    cfg: &SceneConfig,
    is_stacked_area: bool,
    is_expanded: bool,
    raw_value_at: &impl Fn(usize, usize) -> f64,
) -> BrushedOrder {
    let (base_offset, brushed_len, remapped) = compute_brush_window(raw_n, cfg.brush_range);
    let mut order = order_opt.map(|ord| {
        if remapped {
            ord[base_offset..base_offset + brushed_len].to_vec()
        } else {
            ord
        }
    });
    let mut sorted_x = sorted_x_opt.map(|xs| {
        if remapped {
            xs[base_offset..base_offset + brushed_len].to_vec()
        } else {
            xs
        }
    });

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
    let cur_len = brushed_len;

    if let Some(cap) = resolve_downsample_cap(
        cfg.downsample_mode,
        cfg.max_points,
        est_plot_w,
        cur_len,
        chart_supports_auto,
        3,
    ) {
        let series_count = visible.len();
        let raw_idx = |pos: usize| match &order {
            Some(ord) => ord[pos],
            None => base_offset + pos,
        };
        let kept_local = if series_count <= 1 {
            lttb_downsample_by(cur_len, |pos| raw_value_at(0, raw_idx(pos)), cap)
        } else if is_stacked_area || is_expanded {
            lttb_downsample_by(
                cur_len,
                |pos| {
                    let idx = raw_idx(pos);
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
                cur_len,
                series_count,
                |si, pos| raw_value_at(si, raw_idx(pos)),
                cap,
            )
        };
        source_spans = kept_local
            .iter()
            .map(|&k| (base_offset + k, base_offset + k))
            .collect();
        order = Some(kept_local.iter().map(|&k| raw_idx(k)).collect());
        if let Some(ref xs) = sorted_x {
            sorted_x = Some(kept_local.iter().map(|&k| xs[k]).collect());
        }
        let final_n = kept_local.len();
        BrushedOrder {
            order,
            sorted_x,
            base_offset,
            n: final_n,
            source_spans,
        }
    } else {
        if remapped {
            source_spans = (0..cur_len)
                .map(|k| (base_offset + k, base_offset + k))
                .collect();
        }
        BrushedOrder {
            order,
            sorted_x,
            base_offset,
            n: cur_len,
            source_spans,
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
    let is_waterfall = cfg.kind == ChartKind::Waterfall;
    let is_stacked = is_stacked_area || is_stacked_bar || is_expanded;
    let is_bar = matches!(
        cfg.kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::DivergingBar | ChartKind::Waterfall
    );
    let is_log_y = matches!(cfg.y_scale, YScaleKind::Log { .. }) && !is_expanded;
    let is_log_y2 = matches!(cfg.y2_scale, YScaleKind::Log { .. }) && !is_expanded;
    let can_dual_axis = !is_spark
        && !is_expanded
        && !is_stacked_area
        && !is_stacked_bar
        && !is_diverging
        && !is_waterfall;
    let has_right_axis = can_dual_axis && visible.iter().any(|s| s.y_axis == YAxisSide::Right);
    let has_left_axis = !has_right_axis || visible.iter().any(|s| s.y_axis == YAxisSide::Left);

    let x_domain = cfg.x_domain.sanitize();
    let y_domain = cfg.y_domain.sanitize();
    let y2_domain = cfg.y2_domain.sanitize();

    let (joined_labels, joined_matrix, joined_stride, mut warnings) =
        if cfg.join_by_label && visible.len() > 1 {
            build_label_join(visible, cfg.join_duplicate_policy)
        } else {
            (Vec::new(), Vec::new(), 0, Vec::new())
        };
    let raw_n = if joined_stride > 0 {
        joined_stride
    } else {
        visible.iter().map(|s| s.source.len()).max().unwrap_or(0)
    };
    if raw_n == 0 {
        return None;
    }

    let first_src = visible
        .iter()
        .find(|s| s.source.len() == raw_n)
        .or_else(|| visible.first())
        .map(|s| &s.source);
    let raw_value_at = |si: usize, i: usize| -> f64 {
        if joined_stride > 0 {
            joined_matrix[si * joined_stride + i]
        } else {
            visible[si].source.value_at(i)
        }
    };
    let numeric_x = if joined_stride == 0 {
        first_src.and_then(|s| match s {
            SeriesSource::Numeric(nref) => nref.x(),
            _ => None,
        })
    } else {
        None
    };

    let cont_x = resolve_continuous_x(raw_n, cfg.x_scale, numeric_x, |i| {
        if joined_stride > 0 {
            std::borrow::Cow::Borrowed(joined_labels[i].as_str())
        } else {
            first_src
                .map(|src| src.label_str(i))
                .unwrap_or_else(|| std::borrow::Cow::Owned((i + 1).to_string()))
        }
    });
    let continuous_x_kind = cont_x.kind;
    if let Some(w_x) = cont_x.warning {
        warnings.push(w_x);
    }

    let BrushedOrder {
        order,
        sorted_x,
        base_offset,
        n,
        source_spans,
    } = apply_brush_and_lttb(
        visible,
        raw_n,
        cont_x.order,
        cont_x.sorted_x,
        w,
        cfg,
        is_stacked_area,
        is_expanded,
        &raw_value_at,
    );
    if n == 0 {
        return None;
    }

    let value_at = |si: usize, pos: usize| -> f64 {
        let raw_i = match &order {
            Some(ord) => ord[pos],
            None => base_offset + pos,
        };
        raw_value_at(si, raw_i)
    };

    let waterfall_steps = if is_waterfall && !visible.is_empty() {
        // Compute cumulative steps in full sorted/raw space so brush zoom preserves true running totals.
        let full_vals: Vec<f64> = (0..raw_n).map(|raw_i| raw_value_at(0, raw_i)).collect();
        let full_steps = compute_waterfall_steps(&full_vals, &cfg.waterfall_totals);
        (0..n)
            .map(|pos| {
                let raw_i = match &order {
                    Some(ord) => ord[pos],
                    None => base_offset + pos,
                };
                full_steps[raw_i]
            })
            .collect()
    } else {
        Vec::new()
    };

    let (pos_totals, neg_totals, any_finite) = if is_stacked {
        let mut pt = vec![0.0_f64; n];
        let mut nt = if is_stacked_bar && !is_log_y {
            vec![0.0_f64; n]
        } else {
            Vec::new()
        };
        let mut af = vec![false; n];
        for si in 0..visible.len() {
            for pos in 0..n {
                let v = value_at(si, pos);
                if v.is_finite() {
                    af[pos] = true;
                    if is_stacked_bar && !is_log_y && v < 0.0 {
                        nt[pos] += v;
                    } else {
                        pt[pos] += v.max(0.0);
                    }
                }
            }
        }
        (pt, nt, af)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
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
    let y_tick_count = cfg.effective_y_ticks();

    let (y_scale, ticks, y2_pair) = if has_right_axis && !has_left_axis {
        // Right-only dual-axis: compute once and share between gridlines and right axis labels.
        let (r_min, r_max) = compute_side_minmax(
            visible,
            n,
            Some(YAxisSide::Right),
            is_log_y2,
            is_bar,
            &value_at,
        );
        let (ys, ts) = build_y_scale(
            cfg.y2_scale,
            y2_domain,
            r_min,
            r_max,
            is_bar,
            false,
            pad_t,
            plot_h,
            y_tick_count,
        );
        (ys, ts.clone(), Some((ys, ts)))
    } else {
        let (auto_min, auto_max) = if is_expanded {
            (0.0, 100.0)
        } else if is_waterfall {
            let mut mn = 0.0_f64;
            let mut mx = 0.0_f64;
            let mut pos_mn = f64::INFINITY;
            for step in &waterfall_steps {
                for v in [step.start, step.end] {
                    if v.is_finite() {
                        mn = mn.min(v);
                        mx = mx.max(v);
                        if v > 0.0 {
                            pos_mn = pos_mn.min(v);
                        }
                    }
                }
            }
            if is_log_y {
                let lo = if pos_mn.is_finite() { pos_mn } else { 1.0 };
                (lo, mx.max(lo * 10.0))
            } else if (mx - mn).abs() < 1e-12 {
                (0.0, 10.0)
            } else {
                (mn, mx)
            }
        } else if is_stacked_area || is_stacked_bar {
            let mx = pos_totals.iter().copied().fold(0.0_f64, f64::max);
            let mn_neg = neg_totals.iter().copied().fold(0.0_f64, f64::min);
            if is_log_y {
                let mut pos_min = f64::INFINITY;
                for si in 0..visible.len() {
                    for pos in 0..n {
                        let v = value_at(si, pos);
                        if v.is_finite() && v > 0.0 && v < pos_min {
                            pos_min = v;
                        }
                    }
                }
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
        } else if has_right_axis {
            compute_side_minmax(
                visible,
                n,
                Some(YAxisSide::Left),
                is_log_y,
                is_bar,
                &value_at,
            )
        } else {
            compute_side_minmax(visible, n, None, is_log_y, is_bar, &value_at)
        };
        let (ys, ts) = build_y_scale(
            cfg.y_scale,
            y_domain,
            auto_min,
            auto_max,
            is_bar,
            is_expanded,
            pad_t,
            plot_h,
            y_tick_count,
        );
        let y2 = if has_right_axis {
            let (r_min, r_max) = compute_side_minmax(
                visible,
                n,
                Some(YAxisSide::Right),
                is_log_y2,
                is_bar,
                &value_at,
            );
            Some(build_y_scale(
                cfg.y2_scale,
                y2_domain,
                r_min,
                r_max,
                is_bar,
                false,
                pad_t,
                plot_h,
                y_tick_count,
            ))
        } else {
            None
        };
        (ys, ts, y2)
    };

    let y_min = match y_scale {
        Scale::Linear { domain_min, .. } | Scale::Log { domain_min, .. } => domain_min,
        _ => ticks.first().copied().unwrap_or(0.0),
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

    let (x_scale, bar_slot_w) = build_x_scale_and_slot(
        continuous_x_kind,
        sorted_x.as_deref(),
        x_domain,
        n,
        pad_l,
        plot_w,
        is_bar,
        is_bar,
    );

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
            is_waterfall,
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
            waterfall_steps,
            any_finite,
            order,
            base_offset,
            joined_labels,
            joined_matrix,
            joined_stride,
        },
        pad_l,
        plot_w,
        ticks,
        y2_pair,
        source_spans,
        warnings,
    })
}
