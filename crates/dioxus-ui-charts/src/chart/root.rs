//! `chart::Root` and `chart::SyncGroup` — owns reactive `use_memo` `Rc<SceneIr>` and hover state.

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
pub fn SyncGroup(#[props(default = true)] enabled: bool, children: Element) -> Element {
    let mut active_label = use_signal(|| None::<String>);
    let mut enabled_sig = use_signal(|| enabled);
    if *enabled_sig.peek() != enabled {
        enabled_sig.set(enabled);
        if !enabled {
            active_label.set(None);
        }
    }
    use_context_provider(|| ChartSyncContext {
        active_label,
        enabled: enabled_sig,
    });
    rsx! {
        div {
            "data-chart-sync-group": "",
            "data-sync-enabled": if enabled { "true" } else { "false" },
            {children}
        }
    }
}

/// Headless root container for any chart. Compiles `Rc<SceneIr>` inside `use_memo` so
/// pointer hover and keyboard navigation never recompute or deep-clone chart geometry.
///
/// Note: `renderer` and `canvas_threshold` are accepted for forward compatibility;
/// the active universal rendering backend is currently SVG (`"svg"`).
#[component]
pub fn Root(
    #[props(default)] kind: ChartKind,
    #[props(default)] renderer: RendererMode,
    #[props(default = 1500)] canvas_threshold: usize,
    #[props(default)] curve: CurveKind,
    #[props(default)] series: ReadSignal<Vec<ChartSeries>>,
    #[props(default)] candles: ReadSignal<Vec<Candle>>,
    #[props(default)] palette: Vec<String>,
    #[props(default = 560.0)] width: f64,
    #[props(default = 240.0)] height: f64,
    #[props(default = true)] show_grid: bool,
    #[props(default = true)] show_axes: bool,
    #[props(default = true)] show_values: bool,
    #[props(default = false)] show_dots: bool,
    #[props(default = true)] show_callouts: bool,
    #[props(default = 0.62)] inner_radius: f64,
    #[props(default)] center_label: String,
    #[props(default)] center_sublabel: String,
    #[props(default = true)] radial_semi: bool,
    #[props(default)] max_points: Option<usize>,
    #[props(default)] tooltip_mode: TooltipMode,
    #[props(default)] tooltip_indicator: TooltipIndicator,
    #[props(default = true)] show_tooltip_total: bool,
    #[props(default = false)] hide_tooltip_label: bool,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let _ = (renderer, canvas_threshold);
    let hidden_series = use_signal(BTreeSet::<String>::new);
    let hover_state = use_signal(|| None::<HoverState>);
    let sync = try_use_context::<ChartSyncContext>();

    let resolved_palette = if palette.is_empty() {
        DEFAULT_PALETTE
            .iter()
            .map(|s| (*s).to_string())
            .collect::<Vec<_>>()
    } else {
        palette
    };

    let current_cfg = SceneConfig {
        kind,
        curve,
        width,
        height,
        show_grid,
        show_axes,
        show_labels: show_values,
        show_dots,
        inner_radius,
        center_label,
        center_sublabel,
        radial_semi,
        max_points,
        palette: resolved_palette,
    };

    let mut cfg_sig = use_signal(|| current_cfg.clone());
    if *cfg_sig.peek() != current_cfg {
        cfg_sig.set(current_cfg);
    }

    let mut kind_sig = use_signal(|| kind);
    if *kind_sig.peek() != kind {
        kind_sig.set(kind);
    }
    let mut curve_sig = use_signal(|| curve);
    if *curve_sig.peek() != curve {
        curve_sig.set(curve);
    }
    let mut tooltip_mode_sig = use_signal(|| tooltip_mode);
    if *tooltip_mode_sig.peek() != tooltip_mode {
        tooltip_mode_sig.set(tooltip_mode);
    }
    let mut tooltip_indicator_sig = use_signal(|| tooltip_indicator);
    if *tooltip_indicator_sig.peek() != tooltip_indicator {
        tooltip_indicator_sig.set(tooltip_indicator);
    }
    let mut show_tooltip_total_sig = use_signal(|| show_tooltip_total);
    if *show_tooltip_total_sig.peek() != show_tooltip_total {
        show_tooltip_total_sig.set(show_tooltip_total);
    }
    let mut hide_tooltip_label_sig = use_signal(|| hide_tooltip_label);
    if *hide_tooltip_label_sig.peek() != hide_tooltip_label {
        hide_tooltip_label_sig.set(hide_tooltip_label);
    }
    let mut show_callouts_sig = use_signal(|| show_callouts);
    if *show_callouts_sig.peek() != show_callouts {
        show_callouts_sig.set(show_callouts);
    }

    // SVG is the active universal backend across Web, Desktop, Mobile, SSR & Blitz.
    let renderer_label = "svg";

    let scene = use_memo(move || {
        let cfg = cfg_sig.read();
        Rc::new(build_chart_scene(
            &series.read(),
            &candles.read(),
            &hidden_series.read(),
            &cfg,
        ))
    });

    use_context_provider(|| ChartContext {
        kind: kind_sig,
        curve: curve_sig,
        renderer_label,
        scene,
        series,
        hidden_series,
        hover_state,
        tooltip_mode: tooltip_mode_sig,
        tooltip_indicator: tooltip_indicator_sig,
        show_tooltip_total: show_tooltip_total_sig,
        hide_tooltip_label: hide_tooltip_label_sig,
        show_callouts: show_callouts_sig,
        sync,
    });

    rsx! {
        figure {
            class: "{class}",
            "data-chart": "",
            "data-kind": kind.as_str(),
            "data-renderer": renderer_label,
            "data-curve": curve.as_str(),
            "data-tooltip-mode": tooltip_mode.as_str(),
            {children}
        }
    }
}
