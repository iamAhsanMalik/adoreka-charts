//! SSR integration tests for `adoreka-kit-charts` covering all 15 `ChartKind`s,
//! `prelude` exports (matching README quick-start), `SyncGroup`, `XScaleKind::Time`,
//! logarithmic scales, exact `ScaleDomain::fixed` `<clipPath>`, dual Y-axis (`YAxisSide::Right`),
//! brush/zoom props, reference lines/bands, custom `ValueFormatter`, click-to-highlight
//! selection hooks, and (when `world-map` is enabled) `world_map::Root` + `Controls` +
//! `Legend` + `CountryCard` + `Tooltip`.

use adoreka_kit_charts::prelude::*;
use dioxus::prelude::*;

fn sample_series() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "Revenue",
            vec![
                DataPoint::new("Jan", 120.0),
                DataPoint::new("Feb", 240.0),
                DataPoint::new("Mar", 180.0),
                DataPoint::new("Apr", 320.0),
            ],
        ),
        ChartSeries::new(
            "Expenses",
            vec![
                DataPoint::new("Jan", 80.0),
                DataPoint::new("Feb", 110.0),
                DataPoint::new("Mar", 95.0),
                DataPoint::new("Apr", 140.0),
            ],
        ),
    ]
}

fn sample_candles() -> Vec<Candle> {
    vec![
        Candle {
            label: "Mon".into(),
            open: 100.0,
            high: 130.0,
            low: 92.0,
            close: 122.0,
        },
        Candle {
            label: "Tue".into(),
            open: 122.0,
            high: 140.0,
            low: 115.0,
            close: 118.0,
        },
    ]
}

#[derive(Props, Clone, PartialEq)]
struct KindHarnessProps {
    kind: ChartKind,
}

#[component]
fn KindHarness(props: KindHarnessProps) -> Element {
    let series = sample_series();
    let candles = sample_candles();
    rsx! {
        chart::Root {
            kind: props.kind,
            series,
            candles,
            center_label: "42%".to_string(),
            chart::Header {
                chart::Title { "Test Chart" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}

#[component]
fn LogOverlayHarness() -> Element {
    let series = sample_series();
    rsx! {
        chart::SyncGroup {
            chart::Root {
                kind: ChartKind::Line,
                series,
                y_scale: YScaleKind::log10(),
                y_domain: ScaleDomain::fixed(10.0, 1000.0),
                y_formatter: Some(ValueFormatter::new(|v| format!("RM{v:.0}"))),
                reference_lines: vec![ReferenceLine::new(200.0).with_label("Target 200")],
                reference_bands: vec![ReferenceBand::new(100.0, 300.0).with_label("Safe Zone")],
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

#[component]
fn TimeSeriesHarness() -> Element {
    let series = vec![ChartSeries::new(
        "Active Users",
        vec![
            DataPoint::new("2026-01-01", 120.0),
            DataPoint::new("2026-01-05", 240.0),
            DataPoint::new("2026-01-15", 380.0),
        ],
    )];
    rsx! {
        chart::Root {
            kind: ChartKind::Area,
            x_scale: XScaleKind::Time,
            y_domain: ScaleDomain::fixed(50.0, 350.0),
            series,
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}

#[component]
fn DualAxisBrushHarness() -> Element {
    let series = vec![
        ChartSeries::new(
            "Revenue",
            vec![
                DataPoint::new("Q1", 100_000.0),
                DataPoint::new("Q2", 240_000.0),
                DataPoint::new("Q3", 390_000.0),
            ],
        ),
        ChartSeries::new(
            "Margin %",
            vec![
                DataPoint::new("Q1", 14.0),
                DataPoint::new("Q2", 21.0),
                DataPoint::new("Q3", 28.0),
            ],
        )
        .with_y_axis(YAxisSide::Right),
    ];
    rsx! {
        chart::Root {
            kind: ChartKind::Line,
            series,
            brush_enabled: true,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}"))),
            y2_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}%"))),
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}

#[cfg(feature = "world-map")]
#[component]
fn WorldMapHarness() -> Element {
    rsx! {
        world_map::Root {
            initial_projection: MapProjection::Flat,
            initial_theme: MapTheme::AppleDark,
            world_map::Controls {}
            world_map::Canvas { show_selection_callout: true }
            world_map::CountryCard { placement: InspectorPlacement::TopRight }
            world_map::Legend {}
            world_map::Tooltip { mode: TooltipMode::Cursor }
        }
    }
}

#[test]
fn ssr_renders_all_15_chart_kinds_without_nan() {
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

    for kind in kinds {
        let mut dom = VirtualDom::new_with_props(KindHarness, KindHarnessProps { kind });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);

        assert!(
            html.contains(&format!("data-kind=\"{}\"", kind.as_str())),
            "missing data-kind for {kind:?}"
        );
        assert!(
            html.contains("data-renderer=\"svg\""),
            "SSR must fall back to SVG for {kind:?}"
        );
        assert!(
            html.contains("data-has-selection=\"false\""),
            "missing selection attribute for {kind:?}"
        );
        assert!(
            html.contains("data-zoomed=\"false\""),
            "missing zoom attribute for {kind:?}"
        );
        assert!(
            html.contains("data-chart-a11y-table"),
            "missing accessible table for {kind:?}"
        );
        assert!(
            !html.contains("NaN"),
            "NaN leaked into SSR HTML for {kind:?}"
        );
        assert!(
            !html.contains("inf"),
            "inf leaked into SSR HTML for {kind:?}"
        );
    }
}

#[test]
fn ssr_renders_log_scale_reference_overlays_and_custom_formatter() {
    let mut dom = VirtualDom::new(LogOverlayHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("data-chart-sync-group"));
    assert!(html.contains("Target 200"));
    assert!(html.contains("Safe Zone"));
    assert!(html.contains("RM100"));
    assert!(html.contains("<clipPath"));
    assert!(!html.contains("NaN"));
}

#[test]
fn ssr_renders_time_series_x_scale_with_plot_clipping() {
    let mut dom = VirtualDom::new(TimeSeriesHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("Jan "));
    assert!(html.contains("<clipPath"));
    assert!(!html.contains("NaN"));
}

#[test]
fn ssr_renders_dual_y_axis_and_brush_hooks() {
    let mut dom = VirtualDom::new(DualAxisBrushHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("data-zoomed=\"false\""));
    assert!(html.contains("text-anchor=\"start\""));
    assert!(html.contains('%'));
    assert!(!html.contains("NaN"));
}

#[cfg(feature = "world-map")]
#[test]
fn ssr_renders_world_map_v3_headless_parts() {
    let mut dom = VirtualDom::new(WorldMapHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("data-world-map"));
    assert!(html.contains("data-map-theme=\"apple-dark\""));
    assert!(html.contains("data-country=\"Malaysia\""));
    assert!(html.contains("data-world-map-controls"));
    assert!(html.contains("data-world-map-legend"));
    assert!(html.contains("data-world-map-tooltip"));
    assert!(html.contains("data-mode=\"cursor\""));
    assert!(!html.contains("NaN"));
}
