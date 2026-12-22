//! `chart::Root` and `chart::SyncGroup` — owns reactive `use_memo` `Rc<SceneIr>` and hover state
//! with zero render-time signal writes.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts::{
    Candle, ChartKind, ChartSeries, CurveKind, DEFAULT_PALETTE, RendererMode, SceneConfig,
    TooltipIndicator, TooltipMode, build_chart_scene,
};
use dioxus::prelude::*;

use crate::chart::context::{ChartContext, ChartSyncContext, HoverState};

/// Synchronizes hover highlights across multiple sibling `chart::Root` instances.
#[component]
pub fn SyncGroup(
    #[props(default = true)] enabled: ReadSignal<bool>,
    children: Element,
) -> Element {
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
/// Note: `renderer` and `canvas_threshold` are accepted for forward compatibility;
/// the active universal rendering backend is currently SVG (`"svg"`).
#[component]
pub fn Root(
    #[props(default)] kind: ReadSignal<ChartKind>,
    #[props(default)] renderer: RendererMode,
    #[props(default = 1500)] canvas_threshold: usize,
    #[props(default)] curve: ReadSignal<CurveKind>,
    #[props(default)] series: ReadSignal<Vec<ChartSeries>>,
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
    #[props(default)] tooltip_mode: ReadSignal<TooltipMode>,
    #[props(default)] tooltip_indicator: ReadSignal<TooltipIndicator>,
    #[props(default = true)] show_tooltip_total: ReadSignal<bool>,
    #[props(default = false)] hide_tooltip_label: ReadSignal<bool>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let _ = (renderer, canvas_threshold);
    let hidden_series = use_signal(BTreeSet::<String>::new);
    let hover_state = use_signal(|| None::<HoverState>);
    let sync = try_use_context::<ChartSyncContext>();

    // SVG is the active universal backend across Web, Desktop, Mobile, SSR & Blitz.
    let renderer_label = "svg";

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
        let cfg = SceneConfig {
            kind: *kind.read(),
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
            palette: resolved_palette,
        };
        Rc::new(build_chart_scene(
            &series.read(),
            &candles.read(),
            &hidden_series.read(),
            &cfg,
        ))
    });

    use_context_provider(|| ChartContext {
        kind,
        curve,
        renderer_label,
        scene,
        series,
        hidden_series,
        hover_state,
        tooltip_mode,
        tooltip_indicator,
        show_tooltip_total,
        hide_tooltip_label,
        show_callouts,
        sync,
    });

    rsx! {
        figure {
            class: "{class}",
            "data-chart": "",
            "data-kind": kind.read().as_str(),
            "data-renderer": renderer_label,
            "data-curve": curve.read().as_str(),
            "data-tooltip-mode": tooltip_mode.read().as_str(),
            {children}
        }
    }
}
