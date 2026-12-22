//! `chart::Root` and `chart::SyncGroup` — owns reactive `use_memo` `Rc<SceneIr>`,
//! direct columnar series inputs (`numeric_series`, `categorical_series`), hover state,
//! click-to-highlight selection, dual Y-axis config, and interactive brush/zoom range
//! selection with zero render-time signal writes.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts_core::{
    Candle, CategoricalSeries, ChartData, ChartKind, ChartSeries, CurveKind, DEFAULT_PALETTE,
    DownsampleMode, NumericSeries, NumericSeriesRef, ReferenceBand, ReferenceLine, RendererMode,
    ScaleDomain, SceneConfig, TooltipIndicator, TooltipMode, ValueFormatter, XScaleKind,
    YScaleKind, build_chart_scene, build_chart_scene_data, build_chart_scene_numeric,
};
use dioxus::prelude::*;

use crate::chart::context::{
    ChartBrushEvent, ChartContext, ChartSelectEvent, ChartSyncContext, HoverState,
};

/// Synchronizes hover highlights across multiple sibling `chart::Root` instances.
#[component]
pub fn SyncGroup(#[props(default = true)] enabled: ReadSignal<bool>, children: Element) -> Element {
    let mut active_label = use_signal(|| None::<String>);
    use_effect(move || {
        if !*enabled.read() && active_label.peek().is_some() {
            active_label.set(None);
        }
    });
    use_context_provider(|| ChartSyncContext {
        active_label,
        enabled,
    });
    rsx! {
        div {
            "data-chart-sync-group": "",
            "data-sync-enabled": if *enabled.read() { "true" } else { "false" },
            {children}
        }
    }
}

/// Headless root container for any chart. Compiles `Rc<SceneIr>` inside `use_memo` driven
/// directly by `ReadSignal` props (zero render-time `Signal::set` mutations) so pointer hover
/// and keyboard navigation never recompute or deep-clone chart geometry.
///
/// Accepts `series` (`ChartSeries`), zero-copy `numeric_series` (`NumericSeries`), or
/// `categorical_series` (`CategoricalSeries`) — when `numeric_series` is non-empty it takes
/// precedence without allocating per-point label `String`s.
#[component]
pub fn Root(
    #[props(default)] kind: ReadSignal<ChartKind>,
    #[props(default)] renderer: ReadSignal<RendererMode>,
    #[props(default = 1500usize)] canvas_threshold: ReadSignal<usize>,
    #[props(default)] curve: ReadSignal<CurveKind>,
    #[props(default)] series: ReadSignal<Vec<ChartSeries>>,
    #[props(default)] numeric_series: ReadSignal<Vec<NumericSeries>>,
    #[props(default)] categorical_series: ReadSignal<Vec<CategoricalSeries>>,
    #[props(default)] candles: ReadSignal<Vec<Candle>>,
    #[props(default)] palette: ReadSignal<Vec<String>>,
    #[props(default = 560.0)] width: ReadSignal<f64>,
    #[props(default = 240.0)] height: ReadSignal<f64>,
    #[props(default = true)] show_grid: ReadSignal<bool>,
    #[props(default = true)] show_axes: ReadSignal<bool>,
    #[props(default = true)] show_values: ReadSignal<bool>,
    #[props(default = false)] show_dots: ReadSignal<bool>,
    #[props(default = true)] show_callouts: ReadSignal<bool>,
    #[props(default = 0.62)] inner_radius: ReadSignal<f64>,
    #[props(default)] center_label: ReadSignal<String>,
    #[props(default)] center_sublabel: ReadSignal<String>,
    #[props(default = true)] radial_semi: ReadSignal<bool>,
    #[props(default)] max_points: ReadSignal<Option<usize>>,
    #[props(default)] downsample_mode: ReadSignal<DownsampleMode>,
    #[props(default)] x_scale: ReadSignal<XScaleKind>,
    #[props(default)] x_domain: ReadSignal<ScaleDomain>,
    #[props(default)] y_scale: ReadSignal<YScaleKind>,
    #[props(default)] y_domain: ReadSignal<ScaleDomain>,
    #[props(default)] y_formatter: ReadSignal<Option<ValueFormatter>>,
    #[props(default)] y2_scale: ReadSignal<YScaleKind>,
    #[props(default)] y2_domain: ReadSignal<ScaleDomain>,
    #[props(default)] y2_formatter: ReadSignal<Option<ValueFormatter>>,
    #[props(default)] reference_lines: ReadSignal<Vec<ReferenceLine>>,
    #[props(default)] reference_bands: ReadSignal<Vec<ReferenceBand>>,
    #[props(default = false)] join_by_label: ReadSignal<bool>,
    #[props(default = false)] brush_enabled: ReadSignal<bool>,
    #[props(default)] on_select: Option<EventHandler<ChartSelectEvent>>,
    #[props(default)] on_brush: Option<EventHandler<ChartBrushEvent>>,
    #[props(default)] tooltip_mode: ReadSignal<TooltipMode>,
    #[props(default)] tooltip_indicator: ReadSignal<TooltipIndicator>,
    #[props(default = true)] show_tooltip_total: ReadSignal<bool>,
    #[props(default = false)] hide_tooltip_label: ReadSignal<bool>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let hidden_series = use_signal(BTreeSet::<String>::new);
    let hover_state = use_signal(|| None::<HoverState>);
    let mut selected_bucket = use_signal(|| None::<usize>);
    let mut brush_range = use_signal(|| None::<(usize, usize)>);
    let brush_preview = use_signal(|| None::<(f64, f64)>);
    let mut prev_kind = use_signal(|| *kind.peek());
    let sync = try_use_context::<ChartSyncContext>();

    let scene = use_memo(move || {
        let pal = palette.read();
        let resolved_palette = if pal.is_empty() {
            DEFAULT_PALETTE
                .iter()
                .map(|s| (*s).to_string())
                .collect::<Vec<_>>()
        } else {
            pal.clone()
        };
        let chart_kind = *kind.read();
        let cfg = SceneConfig {
            kind: chart_kind,
            curve: *curve.read(),
            width: *width.read(),
            height: *height.read(),
            show_grid: *show_grid.read(),
            show_axes: *show_axes.read(),
            show_labels: *show_values.read(),
            show_dots: *show_dots.read(),
            inner_radius: *inner_radius.read(),
            center_label: center_label.read().clone(),
            center_sublabel: center_sublabel.read().clone(),
            radial_semi: *radial_semi.read(),
            max_points: *max_points.read(),
            downsample_mode: *downsample_mode.read(),
            palette: resolved_palette,
            x_scale: *x_scale.read(),
            x_domain: *x_domain.read(),
            brush_range: *brush_range.read(),
            y_scale: *y_scale.read(),
            y_domain: *y_domain.read(),
            y_formatter: y_formatter.read().clone(),
            y2_scale: *y2_scale.read(),
            y2_domain: *y2_domain.read(),
            y2_formatter: y2_formatter.read().clone(),
            reference_lines: reference_lines.read().clone(),
            reference_bands: reference_bands.read().clone(),
            join_by_label: *join_by_label.read(),
        };
        let hidden = hidden_series.read();
        if chart_kind == ChartKind::Candlestick {
            return Rc::new(build_chart_scene(&[], &candles.read(), &hidden, &cfg));
        }
        let num = numeric_series.read();
        if !num.is_empty() {
            let refs: Vec<NumericSeriesRef<'_>> = num.iter().map(|s| s.as_ref()).collect();
            return Rc::new(build_chart_scene_numeric(&refs, &hidden, &cfg));
        }
        let cat = categorical_series.read();
        if !cat.is_empty() {
            return Rc::new(build_chart_scene_data(
                ChartData::Categorical(&cat),
                &hidden,
                &cfg,
            ));
        }
        Rc::new(build_chart_scene(&series.read(), &[], &hidden, &cfg))
    });

    // Clear stale brush/selection state when switching chart kind or when data shrinks.
    use_effect(move || {
        let cur_kind = *kind.read();
        if *prev_kind.peek() != cur_kind {
            prev_kind.set(cur_kind);
            if brush_range.peek().is_some() {
                brush_range.set(None);
            }
            if selected_bucket.peek().is_some() {
                selected_bucket.set(None);
            }
        }
        let bucket_count = scene.read().hit_buckets.len();
        let cur_sel = *selected_bucket.peek();
        if let Some(sel) = cur_sel
            && sel >= bucket_count
        {
            selected_bucket.set(None);
        }
    });

    let ctx = use_context_provider(|| ChartContext {
        kind,
        curve,
        renderer,
        canvas_threshold,
        scene,
        series,
        numeric_series,
        categorical_series,
        hidden_series,
        hover_state,
        selected_bucket,
        on_select,
        brush_enabled,
        brush_range,
        brush_preview,
        on_brush,
        tooltip_mode,
        tooltip_indicator,
        show_tooltip_total,
        hide_tooltip_label,
        show_callouts,
        sync,
    });

    let renderer_label = ctx.active_renderer();
    let has_selection = ctx.has_valid_selection();
    let is_zoomed = brush_range.read().is_some();

    rsx! {
        figure {
            class: "{class}",
            "data-chart": "",
            "data-kind": kind.read().as_str(),
            "data-renderer": renderer_label,
            "data-curve": curve.read().as_str(),
            "data-tooltip-mode": tooltip_mode.read().as_str(),
            "data-has-selection": if has_selection { "true" } else { "false" },
            "data-zoomed": if is_zoomed { "true" } else { "false" },
            {children}
        }
    }
}
