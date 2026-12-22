//! Cartesian scene builders: HorizontalBar, Bar, StackedBar, DivergingBar,
//! Area, StackedArea, StackedAreaExpanded, Line, Scatter, and Sparkline.
//!
//! Modularized into:
//! - `cartesian/mod.rs`: Top-level orchestration, gridlines, axis ticks, and shared overlays.
//! - `cartesian/prepare.rs`: Label join, continuous X fast path, brush-before-LTTB, scales.
//! - `cartesian/horizontal.rs`: HorizontalBar with zero anchoring and vertical reference overlays.
//! - `cartesian/bars.rs`: Grouped, Stacked (with negative stacking), and Diverging bar marks.
//! - `cartesian/lines.rs`: Line, Area, StackedArea, StackedAreaExpanded, Scatter, and Sparkline.

mod bars;
mod horizontal;
mod lines;
mod prepare;

pub(crate) use horizontal::build_horizontal_bar_scene;

use crate::data::YAxisSide;

use super::overlays::{render_reference_bands, render_reference_lines};
use super::{
    HitBucket, HitMode, Paint, PlotBox, Scale, SceneConfig, SceneIr, SceneOp, SceneStats,
    TextAlign, TextKind, VisibleSeries, empty_scene, format_compact_number, format_opt,
    format_timestamp_ms,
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
    }

    if !ctx.is_spark && (cfg.show_grid || (cfg.show_axes && ctx.has_left_axis)) {
        for (ti, &t) in ticks.iter().enumerate() {
            let y = ctx.y_scale.map(t);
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
            if cfg.show_axes && ctx.has_left_axis {
                ops.push(SceneOp::Text {
                    x: pad_l - 8.0,
                    y: y + 4.0,
                    text: if ctx.is_expanded {
                        format!("{}%", t.round() as i64)
                    } else {
                        format_opt(cfg.y_formatter.as_ref(), t)
                    },
                    align: TextAlign::End,
                    kind: TextKind::Axis,
                });
            }
        }
    }

    if !ctx.is_spark
        && cfg.show_axes
        && let Some((ref y2s, ref r_ticks)) = y2_pair
    {
        for &t in r_ticks {
            let y = y2s.map(t);
            ops.push(SceneOp::Text {
                x: pad_l + plot_w + 8.0,
                y: y + 4.0,
                text: format_opt(cfg.y2_formatter.as_ref(), t),
                align: TextAlign::Start,
                kind: TextKind::Axis,
            });
        }
    }

    if !ctx.is_spark && cfg.show_axes {
        let max_labels = ((plot_w / 68.0).floor() as usize).max(2);
        match ctx.x_scale {
            Scale::Category { padded, .. } => {
                let step = if ctx.n > max_labels {
                    ctx.n.div_ceil(max_labels)
                } else {
                    1
                };
                let mut i = 0;
                while i < ctx.n {
                    let align = if !padded && ctx.n > 1 {
                        if i == 0 {
                            TextAlign::Start
                        } else if i + step >= ctx.n {
                            TextAlign::End
                        } else {
                            TextAlign::Middle
                        }
                    } else {
                        TextAlign::Middle
                    };
                    ops.push(SceneOp::Text {
                        x: ctx.x_at(i),
                        y: h - 8.0,
                        text: ctx.label_at(i),
                        align,
                        kind: TextKind::Axis,
                    });
                    i += step;
                }
            }
            Scale::Linear { .. } => {
                let x_ticks = ctx.x_scale.ticks_in_domain(max_labels.min(7));
                for (ti, &t) in x_ticks.iter().enumerate() {
                    let align = if x_ticks.len() > 1 && ti == 0 {
                        TextAlign::Start
                    } else if x_ticks.len() > 1 && ti == x_ticks.len() - 1 {
                        TextAlign::End
                    } else {
                        TextAlign::Middle
                    };
                    ops.push(SceneOp::Text {
                        x: ctx.x_scale.map(t),
                        y: h - 8.0,
                        text: format_compact_number(t),
                        align,
                        kind: TextKind::Axis,
                    });
                }
            }
            Scale::Time {
                domain_min_ms,
                domain_max_ms,
                ..
            } => {
                let span_ms = (domain_max_ms - domain_min_ms).max(1.0);
                let x_ticks = ctx.x_scale.ticks_in_domain(max_labels.min(7));
                for (ti, &t) in x_ticks.iter().enumerate() {
                    let align = if x_ticks.len() > 1 && ti == 0 {
                        TextAlign::Start
                    } else if x_ticks.len() > 1 && ti == x_ticks.len() - 1 {
                        TextAlign::End
                    } else {
                        TextAlign::Middle
                    };
                    ops.push(SceneOp::Text {
                        x: ctx.x_scale.map(t),
                        y: h - 8.0,
                        text: format_timestamp_ms(t, span_ms),
                        align,
                        kind: TextKind::Axis,
                    });
                }
            }
            Scale::Log { .. } => {}
        }
    }

    let series_count = ctx.visible.len();
    let compute_left_primary = ctx.has_right_axis && ctx.has_left_axis;
    for pos in 0..ctx.n {
        let primary_value = if compute_left_primary {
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
            has_finite.then_some(sum)
        } else {
            None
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
        formatter: if ctx.has_right_axis && !ctx.has_left_axis {
            cfg.y2_formatter.clone()
        } else {
            cfg.y_formatter.clone()
        },
        clip_marks: cfg.y_domain.is_constrained()
            || cfg.y2_domain.is_constrained()
            || cfg.x_domain.is_constrained(),
    }
}
