//! Real-world interactive `world_map::*` dashboard demos reused across `OverviewShowcase`
//! (via scenario tabs) and `WorldMapDocView`:
//! 1. `SaasChoroplethDemo` — skewed ARR dataset with `Linear`/`Log`/`Quantile` scale toggle
//!    and click-to-filter linked `adoreka-charts` Bar chart.
//! 2. `EdgeStatusMarkersDemo` — proportional `MapMarker` bubbles with `Healthy`/`Degraded`/`Outage`
//!    status pulse indicators and click inspection.
//! 3. `SupplyRoutesDemo` — weighted & animated great-circle `MapRoute` SLERP arcs (including
//!    trans-Pacific antimeridian wrapping).
//! 4. `RegionalPowerUserDemo` — `MapRegion` preset buttons with smooth `fly_to_region`,
//!    zoom-aware progressive country labels, `wheel_zoom` toggle + explicit shortcut hint,
//!    and a minimal consumer-side context menu wired to `on_context_menu`.

use std::collections::HashMap;

use adoreka_charts::prelude::*;
use dioxus::prelude::*;

fn skewed_saas_arr() -> HashMap<String, f64> {
    HashMap::from([
        ("United States".to_string(), 52_400.0),
        ("Germany".to_string(), 8_400.0),
        ("United Kingdom".to_string(), 7_100.0),
        ("Japan".to_string(), 4_900.0),
        ("Canada".to_string(), 4_100.0),
        ("France".to_string(), 3_600.0),
        ("India".to_string(), 2_100.0),
        ("Australia".to_string(), 1_950.0),
        ("Malaysia".to_string(), 1_450.0),
        ("United Arab Emirates".to_string(), 1_250.0),
        ("Brazil".to_string(), 980.0),
        ("Indonesia".to_string(), 680.0),
        ("Pakistan".to_string(), 420.0),
        ("South Africa".to_string(), 340.0),
        ("Mexico".to_string(), 290.0),
    ])
}

/// 1. SaaS Revenue / Analytics Choropleth with Linear / Log / Quantile toggle + linked Bar chart.
#[component]
pub fn SaasChoroplethDemo() -> Element {
    let values = use_signal(skewed_saas_arr);
    let mut scale = use_signal(|| ChoroplethScale::Log);
    let mut selected_country = use_signal(|| Some("Malaysia".to_string()));

    let active_scale = *scale.read();
    let sel_name = selected_country.read().clone();

    let linked_series = {
        let map = values.read();
        if let Some(ref name) = sel_name
            && let Some(&arr) = map.get(name)
        {
            vec![
                ChartSeries::new(
                    format!("{name} Quarterly ARR ($k)"),
                    vec![
                        DataPoint::new("Q1", (arr * 0.72).round()),
                        DataPoint::new("Q2", (arr * 0.84).round()),
                        DataPoint::new("Q3", (arr * 0.93).round()),
                        DataPoint::new("Q4", arr.round()),
                    ],
                )
                .with_color("#6366f1"),
            ]
        } else {
            vec![
                ChartSeries::new(
                    "Top Markets ARR ($k)",
                    vec![
                        DataPoint::new("US", 52_400.0),
                        DataPoint::new("DE", 8_400.0),
                        DataPoint::new("GB", 7_100.0),
                        DataPoint::new("JP", 4_900.0),
                        DataPoint::new("MY", 1_450.0),
                    ],
                )
                .with_color("#38bdf8"),
            ]
        }
    };

    let chart_title = match sel_name {
        Some(ref n) => format!("{n} — Quarterly ARR Trend (Click any country to filter)"),
        None => "Top Global Markets — ARR ($k)".to_string(),
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "wm-demo-toolbar",
                div { class: "wm-demo-pills", role: "group", "aria-label": "Choropleth scale mode",
                    for mode in [ChoroplethScale::Linear, ChoroplethScale::Log, ChoroplethScale::Quantile] {
                        button {
                            key: "sc-{mode.as_str()}",
                            r#type: "button",
                            class: "btn",
                            "data-testid": "scale-{mode.as_str()}",
                            "aria-pressed": if active_scale == mode { "true" } else { "false" },
                            onclick: move |_| scale.set(mode),
                            "{mode.label()} scale"
                        }
                    }
                }
                span { class: "wm-demo-hint",
                    "Skewed dataset (US $52.4k vs MY $1.45k vs PK $420) — toggle Log or Quantile to reveal smaller markets."
                }
            }
            world_map::Root {
                initial_projection: MapProjection::Flat,
                country_values: values,
                choropleth_scale: active_scale,
                selected_country: Some(selected_country),
                show_country_labels: true,
                on_country_click: move |evt: CountryClickEvent| {
                    selected_country.set(Some(evt.info.name));
                },
                world_map::Controls {}
                world_map::Canvas {}
                world_map::Legend {}
                world_map::Tooltip { mode: TooltipMode::Cursor }
            }
            div { class: "wm-linked-chart",
                chart::Root {
                    kind: ChartKind::Bar,
                    series: linked_series,
                    height: 210.0,
                    show_values: true,
                    y_formatter: Some(ValueFormatter::new(|v| format!("${}", format_compact_number(v)))),
                    chart::Header {
                        chart::Title { "{chart_title}" }
                    }
                    chart::Canvas {}
                    chart::Tooltip {}
                }
            }
        }
    }
}

/// 2. Global Edge / Server Status with proportional `MapMarker` bubbles & pulse rings.
#[component]
pub fn EdgeStatusMarkersDemo() -> Element {
    let mut selected = use_signal(|| {
        Some((
            "Singapore Edge".to_string(),
            14_800.0_f64,
            MarkerStatus::Healthy,
            (103.82_f64, 1.35_f64),
        ))
    });

    let markers = use_signal(|| {
        vec![
            MapMarker::new("us-east", "Virginia Core (iad1)", -77.49, 39.04)
                .with_value(28_400.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(true),
            MapMarker::new("eu-central", "Frankfurt Core (fra1)", 8.68, 50.11)
                .with_value(19_200.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(false),
            MapMarker::new("ap-se", "Singapore Edge (sin1)", 103.82, 1.35)
                .with_value(14_800.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(true),
            MapMarker::new("my-kl", "Kuala Lumpur PoP (kul1)", 101.6869, 3.1390)
                .with_value(8_600.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(false),
            MapMarker::new("ap-ne", "Tokyo Edge (hnd1)", 139.69, 35.69)
                .with_value(16_100.0)
                .with_status(MarkerStatus::Degraded)
                .with_pulse(true),
            MapMarker::new("eu-west", "London Edge (lhr1)", -0.12, 51.51)
                .with_value(12_300.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(false),
            MapMarker::new("sa-east", "São Paulo PoP (gru1)", -46.63, -23.55)
                .with_value(4_900.0)
                .with_status(MarkerStatus::Outage)
                .with_pulse(true),
            MapMarker::new("ap-south", "Mumbai PoP (bom1)", 72.88, 19.08)
                .with_value(11_400.0)
                .with_status(MarkerStatus::Degraded)
                .with_pulse(false),
            MapMarker::new("oc-syd", "Sydney PoP (syd1)", 151.21, -33.87)
                .with_value(6_200.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(false),
        ]
    });

    let sel_info = selected.read().clone();

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "wm-demo-toolbar",
                span { class: "wm-status-chip wm-status-healthy", "● Healthy" }
                span { class: "wm-status-chip wm-status-degraded", "● Degraded" }
                span { class: "wm-status-chip wm-status-outage", "● Outage (Pulsing)" }
                if let Some((label, rps, status, (lon, lat))) = sel_info {
                    span { class: "wm-demo-readout", "data-testid": "marker-readout",
                        "Selected: {label} · {format_number(rps)} req/s · {status.label()} ({lat:.2}°, {lon:.2}°)"
                    }
                }
            }
            world_map::Root {
                initial_projection: MapProjection::Flat,
                markers,
                on_marker_click: move |evt: MarkerClickEvent| {
                    selected.set(Some((
                        evt.label,
                        evt.value.unwrap_or(0.0),
                        evt.status.unwrap_or(MarkerStatus::Normal),
                        (evt.lon, evt.lat),
                    )));
                },
                world_map::Controls {}
                world_map::Canvas {}
                world_map::Tooltip { mode: TooltipMode::Cursor }
            }
        }
    }
}

/// 3. Global Supply Chain / Live Traffic Routes with weighted widths & animated SLERP arcs.
#[component]
pub fn SupplyRoutesDemo() -> Element {
    let mut animate_routes = use_signal(|| true);
    let is_anim = *animate_routes.read();

    let routes = vec![
        MapRoute::new(
            "sin-rtm",
            GeoLocation::new("Port of Singapore", 103.82, 1.26),
            GeoLocation::new("Port of Rotterdam", 4.48, 51.92),
        )
        .with_mode(RouteMode::Sea)
        .with_label("Singapore → Rotterdam (Maritime Trunk)")
        .with_color("#38bdf8")
        .with_weight(920.0)
        .with_animated(is_anim),
        MapRoute::new(
            "hnd-lax",
            GeoLocation::new("Tokyo Haneda", 139.78, 35.55),
            GeoLocation::new("Los Angeles LAX", -118.41, 33.94),
        )
        .with_mode(RouteMode::Air)
        .with_label("Tokyo → Los Angeles (Trans-Pacific Air)")
        .with_color("#818cf8")
        .with_weight(640.0)
        .with_animated(is_anim),
        MapRoute::new(
            "kul-dxb",
            GeoLocation::new("Kuala Lumpur KUL", 101.71, 2.75),
            GeoLocation::new("Dubai DXB", 55.36, 25.25),
        )
        .with_mode(RouteMode::Air)
        .with_label("Kuala Lumpur → Dubai (MENA Express)")
        .with_color("#22c55e")
        .with_weight(420.0)
        .with_animated(is_anim),
        MapRoute::new(
            "jfk-lhr",
            GeoLocation::new("New York JFK", -73.78, 40.64),
            GeoLocation::new("London LHR", -0.45, 51.47),
        )
        .with_mode(RouteMode::Air)
        .with_label("New York → London (Trans-Atlantic)")
        .with_color("#f59e0b")
        .with_weight(780.0)
        .with_animated(is_anim),
        MapRoute::new(
            "khi-syd",
            GeoLocation::new("Karachi Port", 66.98, 24.84),
            GeoLocation::new("Sydney Port", 151.21, -33.86),
        )
        .with_mode(RouteMode::Sea)
        .with_label("Karachi → Sydney (Indian Ocean Lane)")
        .with_color("#ec4899")
        .with_weight(240.0)
        .with_animated(is_anim),
    ];

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "wm-demo-toolbar",
                button {
                    r#type: "button",
                    class: "btn",
                    "aria-pressed": if is_anim { "true" } else { "false" },
                    onclick: move |_| animate_routes.set(!is_anim),
                    if is_anim { "Directional Flow: On" } else { "Directional Flow: Off" }
                }
                span { class: "wm-demo-hint",
                    "Stroke width scales by route weight; trans-Pacific arc wraps across the antimeridian without artifacts."
                }
            }
            world_map::Root {
                initial_projection: MapProjection::Globe,
                routes,
                world_map::Controls {}
                world_map::Canvas {}
                world_map::Tooltip { mode: TooltipMode::Cursor }
            }
        }
    }
}

/// Child toolbar inside `RegionalPowerUserDemo` so it can call `use_world_map().fly_to_region()`.
#[component]
fn RegionalFlyToBar(
    mut show_labels: Signal<bool>,
    mut wheel_zoom: Signal<bool>,
    mut pinned: Signal<Vec<PinnedCountryCallout>>,
    mut ctx_menu: Signal<Option<MapContextMenuEvent>>,
    mut action_log: Signal<String>,
) -> Element {
    let mut map = use_world_map();
    let labels_on = *show_labels.read();
    let wheel_on = *wheel_zoom.read();
    let menu_evt = ctx_menu.read().clone();

    let regions = [
        MapRegion::World,
        MapRegion::SoutheastAsia,
        MapRegion::Europe,
        MapRegion::NorthAmerica,
        MapRegion::EastAsia,
        MapRegion::Mena,
        MapRegion::Oceania,
        MapRegion::SouthAmerica,
        MapRegion::Africa,
    ];

    rsx! {
        div { class: "wm-demo-toolbar",
            div { class: "wm-demo-pills", role: "group", "aria-label": "Fly to region preset",
                for region in regions {
                    button {
                        key: "reg-{region.as_str()}",
                        r#type: "button",
                        class: "btn",
                        "data-region-preset": "{region.as_str()}",
                        onclick: move |_| {
                            ctx_menu.set(None);
                            map.fly_to_region(region);
                            action_log.set(format!("Flew to {}", region.label()));
                        },
                        "{region.label()}"
                    }
                }
            }
        }
        div { class: "wm-demo-toolbar",
            button {
                r#type: "button",
                class: "btn",
                "aria-pressed": if labels_on { "true" } else { "false" },
                onclick: move |_| show_labels.set(!labels_on),
                if labels_on { "Country Labels: On" } else { "Country Labels: Off" }
            }
            button {
                r#type: "button",
                class: "btn",
                "aria-pressed": if wheel_on { "true" } else { "false" },
                onclick: move |_| wheel_zoom.set(!wheel_on),
                if wheel_on { "Wheel Zoom: Direct" } else { "Wheel Zoom: Ctrl/Cmd" }
            }
            span { class: "wm-demo-hint",
                "Ctrl/Cmd + Scroll or +/- to zoom · Right-click anywhere for context menu"
            }
            if !action_log.read().is_empty() {
                span { class: "wm-demo-readout", "{action_log}" }
            }
        }
        if let Some(evt) = menu_evt {
            {
                let target_title = match &evt.target {
                    MapContextTarget::Country { name, value } => match value {
                        Some(v) => format!("Country: {name} ({})", format_number(*v)),
                        None => format!("Country: {name}"),
                    },
                    MapContextTarget::Marker { label, .. } => format!("Marker: {label}"),
                    MapContextTarget::Route { label, .. } => format!("Route: {label}"),
                    MapContextTarget::Ocean => "Open Ocean".to_string(),
                    _ => "Map Point".to_string(),
                };
                let pin_label = match &evt.target {
                    MapContextTarget::Country { name, .. } => name.clone(),
                    MapContextTarget::Marker { label, .. } => label.clone(),
                    _ => format!("{:.1}°, {:.1}°", evt.lat, evt.lon),
                };
                let lon = evt.lon;
                let lat = evt.lat;
                let menu_style = format!(
                    "position:fixed;left:clamp(8px, {:.0}px, calc(100vw - 210px));top:clamp(8px, {:.0}px, calc(100vh - 180px));z-index:60;",
                    evt.client_x, evt.client_y
                );
                rsx! {
                    div {
                        class: "wm-context-backdrop",
                        onclick: move |_| ctx_menu.set(None),
                    }
                    div {
                        class: "wm-context-menu",
                        role: "menu",
                        "aria-label": "Map context actions",
                        style: "{menu_style}",
                        div { class: "wm-context-header", "{target_title}" }
                        button {
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| {
                                action_log.set(format!("Copied coords: {lat:.4}, {lon:.4}"));
                                ctx_menu.set(None);
                            },
                            "Copy coords ({lat:.2}°, {lon:.2}°)"
                        }
                        button {
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| {
                                let cur = *map.camera.peek();
                                map.fly_to(MapCamera { lon, lat, zoom: cur.zoom.max(2.0) });
                                action_log.set(format!("Centered on {lat:.2}°, {lon:.2}°"));
                                ctx_menu.set(None);
                            },
                            "Center here"
                        }
                        button {
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| {
                                let code = format!("P{}", pinned.read().len() + 1);
                                pinned.write().push(PinnedCountryCallout {
                                    name: pin_label.clone(),
                                    code,
                                    lon,
                                    lat,
                                    primary_metric: format!("{lat:.2}°, {lon:.2}°"),
                                    secondary_metric: Some("Context pin".to_string()),
                                    color: Some("#38bdf8".to_string()),
                                });
                                action_log.set(format!("Pinned {pin_label}"));
                                ctx_menu.set(None);
                            },
                            "Pin callout"
                        }
                        button {
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| {
                                map.reset_view();
                                action_log.set("Reset view".to_string());
                                ctx_menu.set(None);
                            },
                            "Reset zoom"
                        }
                    }
                }
            }
        }
    }
}

/// 4. Regional Focus, Progressive Country Labels, Wheel Zoom Hint & Consumer Context Menu.
#[component]
pub fn RegionalPowerUserDemo() -> Element {
    let show_labels = use_signal(|| true);
    let wheel_zoom = use_signal(|| false);
    let pinned = use_signal(Vec::<PinnedCountryCallout>::new);
    let mut ctx_menu = use_signal(|| None::<MapContextMenuEvent>);
    let action_log = use_signal(String::new);

    rsx! {
        div { class: "wm-demo-stack",
            world_map::Root {
                initial_projection: MapProjection::Flat,
                show_country_labels: show_labels,
                wheel_zoom: wheel_zoom,
                pinned_callouts: pinned,
                on_context_menu: move |evt: MapContextMenuEvent| {
                    ctx_menu.set(Some(evt));
                },
                RegionalFlyToBar {
                    show_labels,
                    wheel_zoom,
                    pinned,
                    ctx_menu,
                    action_log,
                }
                world_map::Controls {}
                world_map::Canvas {}
                world_map::CountryCard { placement: InspectorPlacement::TopRight }
                world_map::Tooltip { mode: TooltipMode::Cursor }
            }
        }
    }
}
