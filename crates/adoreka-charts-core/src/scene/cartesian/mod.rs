//! Cartesian scene builders: HorizontalBar, Bar, StackedBar, DivergingBar,
//! Area, StackedArea, StackedAreaExpanded, Line, Scatter, and Sparkline.
//!
//! Modularized into:
//! - `cartesian/mod.rs`: Top-level orchestration, gridlines, axis ticks, and shared overlays.
//! - `cartesian/prepare.rs`: Dense matrix label join, brush-before-LTTB, scales.
//! - `cartesian/horizontal.rs`: HorizontalBar with zero anchoring, log scale, and vertical overlays.
//! - `cartesian/bars.rs`: Grouped, Stacked (with negative stacking), and Diverging bar marks.
//! - `cartesian/lines.rs`: Line, Area, StackedArea, StackedAreaExpanded, Scatter, and Sparkline.

mod bars;
mod horizontal;
mod lines;
mod prepare;

use super::layout::{emit_x_axis_ticks, emit_y_grid_and_ticks};
pub(crate) use horizontal::build_horizontal_bar_scene;

use crate::data::YAxisSide;

use super::overlays::{render_reference_bands, render_reference_lines};
use super::{
    HitBucket, HitMode, PlotBox, SceneConfig, SceneIr, SceneOp, SceneStats, TextAlign, TextKind,
    VisibleSeries, empty_scene, format_opt,
};

pub(crate) fn build_cartesian_scene<'a>(
    visible: &'a [VisibleSeries<'a>],
    w: f64,
    h: f64,
    cfg: &'a SceneConfig,
) -> SceneIr {
    let Some(prepared) = prepare::prepare_cartesian(visible, w, h, cfg) else {
        return empty_scene(w, h, HitMode::CartesianX);
    };
    let ctx = prepared.ctx;
    let pad_l = prepared.pad_l;
    let plot_w = prepared.plot_w;
    let ticks = prepared.ticks;
    let y2_pair = prepared.y2_pair;
    let plot_box = PlotBox {
        x: pad_l,
        y: ctx.pad_t,
        w: plot_w,
        h: ctx.plot_h,
    };

    let mut ops = Vec::with_capacity(
        ticks.len() * 3
            + ctx.visible.len() * 4
            + cfg.reference_bands.len() * 2
            + cfg.reference_lines.len() * 2,
    );
    let mut gradients = Vec::new();
    let mut hit_buckets = Vec::with_capacity(ctx.n);

    if !ctx.is_spark {
        render_reference_bands(
            &cfg.reference_bands,
            plot_box,
            &ctx.y_scale,
            ctx.y2_scale.as_ref(),
            &mut ops,
        );
        emit_y_grid_and_ticks(
            &mut ops,
            &ctx.y_scale,
            &ticks,
            pad_l,
            plot_w,
            cfg.show_grid,
            cfg.show_axes && ctx.has_left_axis,
            ctx.is_expanded,
            false,
            cfg,
        );
        if cfg.show_axes
            && let Some((ref y2s, ref r_ticks)) = y2_pair
        {
            for &t in r_ticks {
                ops.push(SceneOp::Text {
                    x: pad_l + plot_w + 8.0,
                    y: y2s.map(t) + 4.0,
                    text: format_opt(cfg.y2_formatter.as_ref(), t),
                    align: TextAlign::Start,
                    kind: TextKind::Axis,
                });
            }
        }
        if cfg.show_axes {
            emit_x_axis_ticks(
                &mut ops,
                &ctx.x_scale,
                ctx.n,
                plot_w,
                h,
                true,
                cfg.x_formatter.as_ref(),
                |i| ctx.x_at(i),
                |i| ctx.label_at(i),
            );
        }
    }

    let series_count = ctx.visible.len();
    let compute_left_primary = ctx.has_right_axis && ctx.has_left_axis;
    let is_stacked_or_waterfall = matches!(
        cfg.kind,
        crate::data::ChartKind::StackedBar
            | crate::data::ChartKind::StackedArea
            | crate::data::ChartKind::StackedAreaExpanded
            | crate::data::ChartKind::DivergingBar
            | crate::data::ChartKind::Waterfall
    );
    for pos in 0..ctx.n {
        let primary_value = if is_stacked_or_waterfall {
            if compute_left_primary {
                let mut sum = 0.0_f64;
                let mut has_finite = false;
                for (si, s) in ctx.visible.iter().enumerate() {
                    if s.y_axis == YAxisSide::Left {
                        let v = ctx.value_at(si, pos);
                        if v.is_finite() {
                            sum += v;
                            has_finite = true;
                        }
                    }
                }
                if has_finite {
                    Some(sum)
                } else {
                    Some(f64::NAN)
                }
            } else {
                None
            }
        } else {
            // Unstacked multi-series charts (Area, Line, Bar, Scatter, Sparkline):
            // track the maximum single series value per bucket so peak callouts
            // and bucket ranking reflect the plotted Y value instead of summing
            // independent series.
            let mut best: Option<f64> = None;
            for (si, s) in ctx.visible.iter().enumerate() {
                if compute_left_primary && s.y_axis != YAxisSide::Left {
                    continue;
                }
                let v = ctx.value_at(si, pos);
                if v.is_finite() {
                    best = Some(best.map_or(v, |b| b.max(v)));
                }
            }
            Some(best.unwrap_or(f64::NAN))
        };
        hit_buckets.push(HitBucket {
            index: pos,
            label: ctx.label_at(pos),
            x: Some(ctx.x_at(pos)),
            y: None,
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            primary_value,
            rows: Vec::with_capacity(series_count),
        });
    }

    let is_bar = matches!(
        cfg.kind,
        crate::data::ChartKind::Bar
            | crate::data::ChartKind::StackedBar
            | crate::data::ChartKind::DivergingBar
            | crate::data::ChartKind::Waterfall
    );
    if is_bar {
        bars::render_bars(&ctx, &mut ops, &mut hit_buckets);
    } else {
        lines::render_lines_areas_scatter(&ctx, &mut ops, &mut gradients, &mut hit_buckets);
    }

    if !ctx.is_spark {
        render_reference_lines(
            &cfg.reference_lines,
            plot_box,
            &ctx.y_scale,
            ctx.y2_scale.as_ref(),
            &mut ops,
        );
    }

    let (formatter, y2_formatter) = if ctx.has_right_axis && !ctx.has_left_axis {
        (cfg.y2_formatter.clone(), cfg.y2_formatter.clone())
    } else {
        (cfg.y_formatter.clone(), cfg.y2_formatter.clone())
    };

    SceneIr {
        width: w,
        height: h,
        plot_box,
        ops,
        gradients,
        hit_buckets,
        hit_mode: HitMode::CartesianX,
        stats: SceneStats {
            source_spans: prepared.source_spans,
            ..SceneStats::default()
        },
        formatter,
        y2_formatter,
        x_scale: Some(ctx.x_scale),
        y_scale: Some(ctx.y_scale),
        y2_scale: ctx.y2_scale,
        clip_marks: cfg.y_domain.sanitize().is_constrained()
            || cfg.y2_domain.sanitize().is_constrained()
            || cfg.x_domain.sanitize().is_constrained(),
        warnings: prepared.warnings,
    }
}
