//! SSR integration tests for `adoreka-charts` covering all 15 `ChartKind`s,
//! `prelude` exports (matching README quick-start), `SyncGroup`, `XScaleKind::Time`,
//! logarithmic scales, exact `ScaleDomain::fixed` `<clipPath>`, dual Y-axis (`YAxisSide::Right`),
//! brush/zoom props, reference lines/bands, custom `ValueFormatter`, click-to-highlight
//! selection hooks, and (when `world-map` is enabled) `world_map::Root` + `Controls` +
//! `Legend` + `CountryCard` + `Tooltip`.

use adoreka_charts::prelude::*;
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
        ChartKind::Waterfall,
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
fn ssr_renders_world_map_headless_parts() {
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

#[component]
fn ColumnarNumericHarness() -> Element {
    let numeric_series = vec![
        NumericSeries::try_with_x("Revenue", vec![0.0, 10.0, 20.0], vec![100.0, 250.0, 180.0])
            .unwrap()
            .with_color("#6366f1"),
        NumericSeries::try_with_x("Margin", vec![0.0, 10.0, 20.0], vec![12.0, 24.0, 19.0])
            .unwrap()
            .with_color("#22c55e")
            .with_y_axis(YAxisSide::Right),
    ];
    rsx! {
        chart::Root {
            kind: ChartKind::Line,
            x_scale: XScaleKind::Linear,
            numeric_series,
            chart::Header {
                chart::Title { "Columnar Dual Axis" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}

#[component]
fn ColumnarCategoricalHarness() -> Element {
    use std::sync::Arc;
    let categorical_series = vec![
        CategoricalSeries::try_new(
            "Orders",
            vec![Arc::from("Mon"), Arc::from("Tue"), Arc::from("Wed")],
            vec![42.0, 88.0, 64.0],
        )
        .unwrap()
        .with_color("#38bdf8"),
    ];
    rsx! {
        chart::Root {
            kind: ChartKind::Bar,
            categorical_series,
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}

#[component]
fn CandlestickBrushHarness() -> Element {
    let candles: Vec<Candle> = (0..12)
        .map(|i| {
            let b = 100.0 + i as f64 * 2.0;
            Candle::new(format!("D{i}"), b, b + 5.0, b - 4.0, b + 1.5)
        })
        .collect();
    rsx! {
        chart::Root {
            kind: ChartKind::Candlestick,
            candles,
            brush_enabled: true,
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}

#[test]
fn ssr_renders_columnar_numeric_and_categorical_series() {
    let mut num_dom = VirtualDom::new(ColumnarNumericHarness);
    num_dom.rebuild_in_place();
    let num_html = dioxus_ssr::render(&num_dom);
    assert!(num_html.contains("Revenue"));
    assert!(num_html.contains("Margin"));
    assert!(num_html.contains("text-anchor=\"start\""));
    assert!(!num_html.contains("NaN"));

    let mut cat_dom = VirtualDom::new(ColumnarCategoricalHarness);
    cat_dom.rebuild_in_place();
    let cat_html = dioxus_ssr::render(&cat_dom);
    assert!(cat_html.contains("Mon"));
    assert!(cat_html.contains("Tue"));
    assert!(!cat_html.contains("NaN"));
}

#[test]
fn ssr_renders_candlestick_with_brush_enabled() {
    let mut dom = VirtualDom::new(CandlestickBrushHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("data-kind=\"candlestick\""));
    assert!(html.contains("touch-action:none"));
    assert!(html.contains("data-zoomed=\"false\""));
    assert!(!html.contains("NaN"));
}

#[component]
fn MultiChartPaletteAndSlotsHarness() -> Element {
    let s1 = vec![ChartSeries::new(
        "Alpha",
        vec![DataPoint::new("A", 10.0), DataPoint::new("B", 20.0)],
    )];
    let s2 = vec![ChartSeries::new(
        "Beta",
        vec![DataPoint::new("A", 15.0), DataPoint::new("B", 25.0)],
    )];
    rsx! {
        div {
            chart::Root {
                id: Some("chart-one".to_string()),
                kind: ChartKind::Area,
                palette: vec!["#ff1122".to_string()],
                series: s1,
                chart::Header {
                    chart::Title { "One" }
                    chart::Legend { show_single_series: true }
                }
                chart::Canvas {
                    text { "annot-one" }
                }
                chart::Tooltip {
                    div { "custom-tip-one" }
                }
            }
            chart::Root {
                id: Some("chart-two".to_string()),
                kind: ChartKind::Area,
                palette: vec!["#00cc88".to_string()],
                series: s2,
                chart::Header {
                    chart::Title { "Two" }
                    chart::Legend { show_single_series: true }
                }
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

#[test]
fn ssr_scopes_svg_defs_ids_honors_legend_palette_and_custom_slots() {
    let mut dom = VirtualDom::new(MultiChartPaletteAndSlotsHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("id=\"dx-chart-one-dx-grad-area-0\""));
    assert!(html.contains("id=\"dx-chart-two-dx-grad-area-0\""));
    assert!(html.contains("url(#dx-chart-one-dx-grad-area-0)"));
    assert!(html.contains("url(#dx-chart-two-dx-grad-area-0)"));
    assert!(html.contains("background:#ff1122"));
    assert!(html.contains("background:#00cc88"));
    assert!(html.contains("annot-one"));
    assert!(html.contains("custom-tip-one"));
    assert!(!html.contains("transition:opacity 160ms ease"));
}

#[cfg(feature = "world-map")]
#[component]
fn MultiWorldMapChoroplethHarness() -> Element {
    let mut values = std::collections::HashMap::new();
    values.insert("Malaysia".to_string(), 1234.0);
    rsx! {
        div {
            world_map::Root {
                id: Some("map-a".to_string()),
                initial_projection: MapProjection::Flat,
                country_values: values.clone(),
                world_map::Canvas {}
            }
            world_map::Root {
                id: Some("map-b".to_string()),
                initial_projection: MapProjection::Globe,
                world_map::Canvas {}
            }
        }
    }
}

#[cfg(feature = "world-map")]
#[test]
fn ssr_world_map_scopes_gradients_and_emits_choropleth_a11y_table() {
    let mut dom = VirtualDom::new(MultiWorldMapChoroplethHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("id=\"dx-map-map-a-ocean\""));
    assert!(html.contains("id=\"dx-map-map-b-ocean\""));
    assert!(html.contains("data-world-map-a11y-table"));
    assert!(html.contains("1234"));
}

#[cfg(feature = "world-map")]
#[component]
fn SrLiveAndRadialLegendHarness() -> Element {
    let series = vec![ChartSeries::new(
        "Utilization",
        vec![DataPoint::new("CPU", 75.0), DataPoint::new("RAM", 50.0)],
    )];
    rsx! {
        div {
            chart::Root {
                kind: ChartKind::RadialBar,
                series,
                y_formatter: Some(ValueFormatter::suffix("%")),
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
            world_map::Root {
                id: Some("sr-map".to_string()),
                world_map::Canvas {}
                world_map::Tooltip {}
            }
        }
    }
}

#[cfg(feature = "world-map")]
#[test]
fn ssr_emits_dedicated_sr_live_regions_and_avoids_double_percent_in_radial_legend() {
    let mut dom = VirtualDom::new(SrLiveAndRadialLegendHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    assert!(html.contains("data-chart-sr-live"));
    assert!(html.contains("data-world-map-sr-live"));
    assert!(html.contains("75%"));
    assert!(!html.contains("75%%"));
    assert!(html.contains("50%"));
    assert!(!html.contains("50%%"));
}

#[cfg(feature = "world-map")]
#[component]
fn WorldMapAdvancedFeaturesHarness() -> Element {
    let mut values = std::collections::HashMap::new();
    values.insert("United States".to_string(), 50_000.0);
    values.insert("Malaysia".to_string(), 850.0);
    values.insert("Germany".to_string(), 6_400.0);
    values.insert("Japan".to_string(), 4_200.0);

    let markers = vec![
        MapMarker::new("sin", "Singapore Edge", 103.82, 1.35)
            .with_value(12_400.0)
            .with_status(MarkerStatus::Healthy)
            .with_pulse(true),
        MapMarker::new("fra", "Frankfurt Core", 8.68, 50.11)
            .with_value(8_900.0)
            .with_status(MarkerStatus::Degraded)
            .with_pulse(false),
        MapMarker::new("sfo", "San Francisco PoP", -122.42, 37.77)
            .with_value(3_100.0)
            .with_status(MarkerStatus::Outage)
            .with_pulse(true),
    ];

    let routes = vec![
        MapRoute::new(
            "sin-fra",
            GeoLocation::new("Singapore", 103.82, 1.35),
            GeoLocation::new("Frankfurt", 8.68, 50.11),
        )
        .with_label("SIN → FRA Backbone")
        .with_weight(850.0)
        .with_animated(true),
    ];

    rsx! {
        world_map::Root {
            id: Some("adv-map".to_string()),
            initial_projection: MapProjection::Flat,
            country_values: values,
            choropleth_scale: ChoroplethScale::Log,
            show_country_labels: true,
            markers,
            routes,
            on_context_menu: move |_evt: MapContextMenuEvent| {},
            on_marker_click: move |_evt: MarkerClickEvent| {},
            world_map::Controls {}
            world_map::Canvas {}
            world_map::Legend {}
            world_map::Tooltip {}
        }
    }
}

#[cfg(feature = "world-map")]
#[test]
fn ssr_renders_world_map_markers_labels_weighted_animated_routes_and_log_legend() {
    let mut dom = VirtualDom::new(WorldMapAdvancedFeaturesHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);

    // Markers + pulse ring + a11y table rows
    assert!(html.contains("data-world-map-markers"));
    assert!(html.contains("data-marker-id=\"sin\""));
    assert!(html.contains("data-status=\"healthy\""));
    assert!(html.contains("data-status=\"outage\""));
    assert!(html.contains("data-part=\"marker-pulse\""));
    assert!(html.contains("Singapore Edge"));
    assert!(html.contains("Frankfurt Core"));

    // Progressive country labels
    assert!(html.contains("data-world-map-labels"));
    assert!(html.contains("data-part=\"country-label\""));

    // Weighted & animated route + prefers-reduced-motion CSS guard
    assert!(html.contains("data-animated=\"true\""));
    assert!(html.contains("prefers-reduced-motion:reduce"));

    // Choropleth Log scale legend
    assert!(html.contains("data-map-legend-scale=\"log\""));
    assert!(html.contains("Scale (Log):"));

    assert!(!html.contains("NaN"));
    assert!(!html.contains("Infinity"));
    assert!(!html.contains("inf\""));
}

#[test]
fn ssr_candlestick_with_ohlc_style_volumes_and_sma_overlay_renders_legend_without_nan() {
    #[component]
    fn FinancialHarness() -> Element {
        let candles = vec![
            Candle::new("D1", 100.0, 108.0, 96.0, 105.0),
            Candle::new("D2", 105.0, 112.0, 101.0, 109.0),
            Candle::new("D3", 109.0, 115.0, 104.0, 107.0),
            Candle::new("D4", 107.0, 118.0, 106.0, 116.0),
        ];
        let volumes = vec![1200.0, 1850.0, 1400.0, 2300.0];
        let overlays = vec![candle_sma(&candles, 2)];
        rsx! {
            chart::Root {
                kind: ChartKind::Candlestick,
                candle_style: CandleStyle::OhlcBar,
                candles,
                candle_volumes: volumes,
                series: overlays,
                chart::Legend {}
                chart::Canvas {}
            }
        }
    }

    let mut dom = VirtualDom::new(FinancialHarness);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("data-kind=\"candlestick\""));
    assert!(
        html.contains("SMA(2)"),
        "overlay legend should render SMA(2)"
    );
    assert!(!html.contains("NaN"));
}
