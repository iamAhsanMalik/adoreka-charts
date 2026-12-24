//! Real-world flagship interactive `world_map::*` dashboard demos reused across
//! `OverviewShowcase` (via scenario tabs) and `WorldMapDocView`:
//! 0. `CountrySearchCompareDemo` — search all 177 countries with live autocomplete + smooth
//!    `fly_to` zoom, `CountryCard` inspector, and 2–3 country side-by-side comparison with
//!    geodesic distance, bearing, pinned callouts, and optional great-circle route arc.
//! 1. `SaasChoroplethDemo` — skewed ARR dataset with `Linear`/`Log`/`Quantile` scale toggle,
//!    `CountryCard`, and click-to-filter linked `adoreka-charts` Bar chart.
//! 2. `EdgeStatusMarkersDemo` — proportional `MapMarker` bubbles with interactive
//!    `Healthy`/`Degraded`/`Outage` status filters, pulse rings, and click-to-fly inspection.
//! 3. `SupplyRoutesDemo` — weighted & animated great-circle `MapRoute` SLERP arcs with
//!    `Sea`/`Air`/`Express` mode filter and live distance/ETA summary.
//! 4. `RegionalPowerUserDemo` — all 10 `MapRegion` presets with smooth `fly_to_region`,
//!    zoom-aware progressive country labels, `wheel_zoom` toggle + clean bottom caption,
//!    and a minimal consumer-side context menu wired to `on_context_menu`.

use std::collections::HashMap;

use adoreka_charts::prelude::*;
use dioxus::prelude::*;

fn skewed_saas_arr() -> HashMap<String, f64> {
    HashMap::from([
        ("United States of America".to_string(), 52_400.0),
        ("China".to_string(), 14_200.0),
        ("Germany".to_string(), 8_400.0),
        ("United Kingdom".to_string(), 7_100.0),
        ("Japan".to_string(), 4_900.0),
        ("Canada".to_string(), 4_100.0),
        ("France".to_string(), 3_600.0),
        ("Singapore".to_string(), 2_850.0),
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

/// Curated demo-only Population & GDP facts keyed by canonical Natural Earth country name.
fn demo_macro_facts(name: &str) -> (&'static str, &'static str) {
    match name {
        "United States of America" => ("334.9M", "$27.7T"),
        "China" => ("1.41B", "$17.8T"),
        "Germany" => ("84.5M", "$4.53T"),
        "United Kingdom" => ("68.4M", "$3.38T"),
        "Japan" => ("124.5M", "$4.21T"),
        "Canada" => ("40.1M", "$2.14T"),
        "France" => ("68.2M", "$3.05T"),
        "Singapore" => ("5.92M", "$501B"),
        "India" => ("1.43B", "$3.57T"),
        "Australia" => ("26.6M", "$1.72T"),
        "Malaysia" => ("34.3M", "$400B"),
        "United Arab Emirates" => ("9.52M", "$504B"),
        "Brazil" => ("216.4M", "$2.17T"),
        "Indonesia" => ("277.5M", "$1.37T"),
        "Pakistan" => ("240.5M", "$338B"),
        "South Africa" => ("60.4M", "$378B"),
        "Mexico" => ("128.5M", "$1.79T"),
        "South Korea" => ("51.7M", "$1.71T"),
        "Saudi Arabia" => ("36.9M", "$1.07T"),
        "Turkey" => ("85.3M", "$1.11T"),
        _ => ("—", "—"),
    }
}

fn demo_custom_metadata() -> HashMap<String, Vec<(String, String)>> {
    let arr = skewed_saas_arr();
    let mut out = HashMap::new();
    for name in [
        "United States of America",
        "China",
        "Germany",
        "United Kingdom",
        "Japan",
        "Canada",
        "France",
        "Singapore",
        "India",
        "Australia",
        "Malaysia",
        "United Arab Emirates",
        "Brazil",
        "Indonesia",
        "Pakistan",
        "South Africa",
        "Mexico",
    ] {
        let (pop, gdp) = demo_macro_facts(name);
        let mut rows = vec![
            ("Population".to_string(), pop.to_string()),
            ("GDP (est.)".to_string(), gdp.to_string()),
        ];
        if let Some(&v) = arr.get(name) {
            rows.push((
                "SaaS ARR".to_string(),
                format!("${}", format_compact_number(v * 1000.0)),
            ));
        }
        out.insert(name.to_string(), rows);
    }
    out
}

/// Child search + compare preset bar inside `CountrySearchCompareDemo` so it can call `use_world_map()`.
#[component]
fn CountrySearchCompareBar(
    mut compare_list: Signal<Vec<String>>,
    mut show_compare_arc: Signal<bool>,
    mut action_note: Signal<String>,
) -> Element {
    let mut map = use_world_map();
    let mut query = use_signal(String::new);
    let mut dropdown_open = use_signal(|| false);

    let q_text = query.read().clone();
    let q_lower = q_text.trim().to_lowercase();
    let is_open = *dropdown_open.read();
    let arc_on = *show_compare_arc.read();
    let compared = compare_list.read().clone();

    let matches: Vec<&'static str> = if q_lower.is_empty() {
        vec![
            "Malaysia",
            "Singapore",
            "Indonesia",
            "United States of America",
            "Germany",
            "Japan",
            "Pakistan",
            "United Kingdom",
        ]
    } else {
        country_names()
            .into_iter()
            .filter(|name| {
                if name.to_lowercase().contains(&q_lower) {
                    return true;
                }
                if let Some(meta) = country_meta(name) {
                    return meta.iso2.to_lowercase().contains(&q_lower)
                        || meta.iso3.to_lowercase().contains(&q_lower)
                        || meta.capital.to_lowercase().contains(&q_lower);
                }
                false
            })
            .take(8)
            .collect()
    };

    let mut focus_and_select = move |name: &'static str| {
        if let Some(loc) = country_center(name) {
            map.fly_to(MapCamera {
                lon: loc.lon,
                lat: loc.lat,
                zoom: 2.4,
            });
        }
        map.select_country(name);
        query.set(name.to_string());
        dropdown_open.set(false);
        action_note.set(format!("Flew to {name}"));
    };

    let mut apply_compare_preset = move |label: &'static str, names: &[&'static str]| {
        let vec_names: Vec<String> = names.iter().map(|s| (*s).to_string()).collect();
        compare_list.set(vec_names);
        dropdown_open.set(false);
        if let Some(first) = names.first() {
            map.select_country(*first);
        }
        let coords: Vec<(f64, f64)> = names
            .iter()
            .filter_map(|n| country_center(n).map(|loc| (loc.lon, loc.lat)))
            .collect();
        if coords.len() >= 2 {
            let min_lon = coords.iter().map(|c| c.0).fold(f64::INFINITY, f64::min) - 10.0;
            let max_lon = coords.iter().map(|c| c.0).fold(f64::NEG_INFINITY, f64::max) + 10.0;
            let min_lat = coords.iter().map(|c| c.1).fold(f64::INFINITY, f64::min) - 8.0;
            let max_lat = coords.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max) + 8.0;
            map.fit_bounds(min_lon, max_lon, min_lat, max_lat);
        }
        action_note.set(format!("Comparing {label}"));
    };

    let first_match = matches.first().copied();

    rsx! {
        div { class: "wm-utility-row",
            div { class: "wm-search-wrap",
                input {
                    class: "wm-search-input",
                    r#type: "search",
                    "aria-label": "Search any of 177 countries by name, ISO code, or capital",
                    placeholder: "Search 177 countries (e.g. Malaysia, JP, Berlin)...",
                    value: "{q_text}",
                    onfocus: move |_| dropdown_open.set(true),
                    oninput: move |evt| {
                        query.set(evt.value());
                        dropdown_open.set(true);
                    },
                    onkeydown: move |evt: KeyboardEvent| {
                        match evt.key() {
                            Key::Named(NamedKey::Enter) => {
                                if let Some(hit) = first_match {
                                    focus_and_select(hit);
                                }
                            }
                            Key::Named(NamedKey::Escape) => dropdown_open.set(false),
                            _ => {}
                        }
                    },
                }
                if is_open && !matches.is_empty() {
                    div { class: "wm-search-dropdown", role: "listbox", "aria-label": "Country search results",
                        for name in matches {
                            {
                                let meta = country_meta(name);
                                let iso2 = meta.map(|m| m.iso2).unwrap_or("");
                                let flag = iso2_to_flag(iso2);
                                let continent = meta.map(|m| m.continent.as_str()).unwrap_or("");
                                let in_cmp = compared.iter().any(|c| c == name);
                                rsx! {
                                    div { key: "srch-{name}", class: "wm-search-item", role: "option",
                                        button {
                                            r#type: "button",
                                            class: "wm-search-item-main",
                                            onclick: move |_| focus_and_select(name),
                                            span { "{flag}" }
                                            span { "{name}" }
                                            span { class: "wm-search-item-meta", "{iso2} · {continent}" }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "wm-search-add",
                                            onclick: move |_| {
                                                let mut cur = compare_list.read().clone();
                                                if let Some(pos) = cur.iter().position(|c| c == name) {
                                                    cur.remove(pos);
                                                } else {
                                                    if cur.len() >= 3 {
                                                        cur.remove(0);
                                                    }
                                                    cur.push(name.to_string());
                                                }
                                                compare_list.set(cur);
                                                focus_and_select(name);
                                            },
                                            if in_cmp { "✓ Added" } else { "+ Compare" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "wm-demo-pills", role: "group", "aria-label": "Quick country comparison presets",
                button {
                    r#type: "button",
                    class: "btn",
                    onclick: move |_| apply_compare_preset("MY · SG · ID", &["Malaysia", "Singapore", "Indonesia"]),
                    "MY · SG · ID"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    onclick: move |_| apply_compare_preset("US · CN · DE", &["United States of America", "China", "Germany"]),
                    "US · CN · DE"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    onclick: move |_| apply_compare_preset("UK · JP · BR", &["United Kingdom", "Japan", "Brazil"]),
                    "UK · JP · BR"
                }
                if compared.len() >= 2 {
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if arc_on { "true" } else { "false" },
                        onclick: move |_| show_compare_arc.set(!arc_on),
                        if arc_on { "Compare Arc: On" } else { "Compare Arc: Off" }
                    }
                }
                if !compared.is_empty() {
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| {
                            compare_list.set(Vec::new());
                            map.clear_selection();
                            map.reset_view();
                            action_note.set("Cleared comparison".to_string());
                        },
                        "Clear"
                    }
                }
            }
        }
    }
}

/// 0. Flagship Country Search & Fly-To + Multi-Country Compare Workspace.
#[component]
pub fn CountrySearchCompareDemo() -> Element {
    let values = use_signal(skewed_saas_arr);
    let custom_meta = use_signal(demo_custom_metadata);
    let mut compare_list = use_signal(|| {
        vec![
            "Malaysia".to_string(),
            "Singapore".to_string(),
            "Indonesia".to_string(),
        ]
    });
    let show_compare_arc = use_signal(|| true);
    let mut selected_country = use_signal(|| Some("Malaysia".to_string()));
    let action_note =
        use_signal(|| "Search any country or click a preset to fly & compare".to_string());

    let compared = compare_list.read().clone();
    let arc_on = *show_compare_arc.read();
    let arr_map = values.read();

    let colors = ["#6366f1", "#22c55e", "#f59e0b"];
    let pinned_callouts: Vec<PinnedCountryCallout> = compared
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let loc = country_center(name)?;
            let meta = country_meta(name);
            let code = meta.map(|m| m.iso2).unwrap_or("??").to_string();
            let primary = arr_map
                .get(name)
                .map(|&v| format!("${}", format_compact_number(v * 1000.0)))
                .unwrap_or_else(|| meta.map(|m| m.capital.to_string()).unwrap_or_default());
            let (pop, _) = demo_macro_facts(name);
            Some(PinnedCountryCallout {
                name: name.clone(),
                code,
                lon: loc.lon,
                lat: loc.lat,
                primary_metric: primary,
                secondary_metric: (pop != "—").then(|| format!("Pop {pop}")),
                color: Some(colors[i % colors.len()].to_string()),
            })
        })
        .collect();

    let compare_routes: Vec<MapRoute> = if arc_on && compared.len() >= 2 {
        let mut out = Vec::new();
        for pair in compared.windows(2) {
            if let (Some(a), Some(b)) = (country_center(&pair[0]), country_center(&pair[1])) {
                out.push(
                    MapRoute::new(format!("cmp-{}-{}", pair[0], pair[1]), a, b)
                        .with_mode(RouteMode::Air)
                        .with_label(format!("{} ↔ {}", pair[0], pair[1]))
                        .with_color("#38bdf8")
                        .with_weight(500.0)
                        .with_animated(true),
                );
            }
        }
        out
    } else {
        Vec::new()
    };

    let geodesic_summary = if compared.len() >= 2 {
        if let (Some(a), Some(b)) = (country_center(&compared[0]), country_center(&compared[1])) {
            let km = distance_km(a.lon, a.lat, b.lon, b.lat);
            let brg = initial_bearing_deg(a.lon, a.lat, b.lon, b.lat);
            let dir = compass_direction(brg);
            Some(format!(
                "{} → {}: {} km ({:.0}° {dir})",
                compared[0],
                compared[1],
                format_number(km.round()),
                brg
            ))
        } else {
            None
        }
    } else {
        None
    };

    rsx! {
        div { class: "wm-demo-stack",
            world_map::Root {
                initial_projection: MapProjection::Flat,
                country_values: values,
                choropleth_scale: ChoroplethScale::Log,
                custom_metadata: custom_meta,
                pinned_callouts: pinned_callouts,
                routes: compare_routes,
                selected_country: Some(selected_country),
                show_country_labels: true,
                on_country_click: move |evt: CountryClickEvent| {
                    selected_country.set(Some(evt.info.name));
                },
                CountrySearchCompareBar {
                    compare_list,
                    show_compare_arc,
                    action_note,
                }
                world_map::Controls {}
                div { class: "wm-canvas-stage",
                    world_map::Canvas {}
                    world_map::CountryCard {
                        placement: InspectorPlacement::TopRight,
                        show_custom_fields: true,
                    }
                    world_map::Tooltip { mode: TooltipMode::Cursor }
                }
                world_map::Legend {}
            }
            if compared.len() >= 2 {
                div { class: "wm-compare-strip",
                    div { class: "wm-compare-geo-bar",
                        span { class: "wm-demo-hint", "Side-by-side Country Comparison ({compared.len()}/3)" }
                        if let Some(geo) = geodesic_summary {
                            span { class: "wm-demo-readout", "{geo}" }
                        }
                    }
                    div { class: "wm-compare-grid",
                        for (idx, name) in compared.iter().enumerate() {
                            {
                                let meta = country_meta(name);
                                let iso2 = meta.map(|m| m.iso2).unwrap_or("");
                                let iso3 = meta.map(|m| m.iso3).unwrap_or("");
                                let flag = iso2_to_flag(iso2);
                                let capital = meta.map(|m| m.capital).unwrap_or("—");
                                let continent = meta.map(|m| m.continent.as_str()).unwrap_or("—");
                                let area = meta
                                    .map(|m| format!("{} km²", format_number(m.area_km2 as f64)))
                                    .unwrap_or_else(|| "—".to_string());
                                let (pop, gdp) = demo_macro_facts(name);
                                let arr_str = arr_map
                                    .get(name)
                                    .map(|&v| format!("${}", format_compact_number(v * 1000.0)))
                                    .unwrap_or_else(|| "—".to_string());
                                let rm_name = name.clone();
                                rsx! {
                                    div { key: "cmp-card-{idx}-{name}", class: "wm-compare-card",
                                        div { class: "wm-compare-card-head",
                                            span { "{flag} {name} ({iso2}/{iso3})" }
                                            button {
                                                r#type: "button",
                                                class: "wm-search-add",
                                                "aria-label": "Remove {name} from comparison",
                                                onclick: move |_| {
                                                    compare_list.write().retain(|c| c != &rm_name);
                                                },
                                                "×"
                                            }
                                        }
                                        div { class: "wm-compare-kv", span { "Capital" } span { "{capital}" } }
                                        div { class: "wm-compare-kv", span { "Continent" } span { "{continent}" } }
                                        div { class: "wm-compare-kv", span { "Area" } span { "{area}" } }
                                        div { class: "wm-compare-kv", span { "Population" } span { "{pop}" } }
                                        div { class: "wm-compare-kv", span { "GDP (est.)" } span { "{gdp}" } }
                                        div { class: "wm-compare-kv", span { "SaaS ARR" } span { "{arr_str}" } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "wm-caption",
                span { "Type any country name, ISO2/ISO3, or capital to fly & zoom; click + Compare to benchmark up to 3 countries." }
                span { class: "wm-demo-readout", "{action_note}" }
            }
        }
    }
}

/// 1. SaaS Revenue / Analytics Choropleth with Linear / Log / Quantile toggle + linked Bar chart.
#[component]
pub fn SaasChoroplethDemo() -> Element {
    let values = use_signal(skewed_saas_arr);
    let custom_meta = use_signal(demo_custom_metadata);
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
                        DataPoint::new("CN", 14_200.0),
                        DataPoint::new("DE", 8_400.0),
                        DataPoint::new("GB", 7_100.0),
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
            div { class: "wm-utility-row",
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
                    if sel_name.is_some() {
                        button {
                            r#type: "button",
                            class: "btn",
                            onclick: move |_| selected_country.set(None),
                            "Clear Filter"
                        }
                    }
                }
                span { class: "wm-demo-hint",
                    "Skewed dataset (US $52.4k vs MY $1.45k vs PK $420) — toggle Log or Quantile."
                }
            }
            world_map::Root {
                initial_projection: MapProjection::Flat,
                country_values: values,
                custom_metadata: custom_meta,
                choropleth_scale: active_scale,
                selected_country: Some(selected_country),
                show_country_labels: true,
                on_country_click: move |evt: CountryClickEvent| {
                    selected_country.set(Some(evt.info.name));
                },
                world_map::Controls {}
                div { class: "wm-canvas-stage",
                    world_map::Canvas {}
                    world_map::CountryCard {
                        placement: InspectorPlacement::TopRight,
                        show_custom_fields: true,
                    }
                    world_map::Tooltip { mode: TooltipMode::Cursor }
                }
                world_map::Legend {}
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

/// Child helper inside `EdgeStatusMarkersDemo` so clicking a marker can smoothly `fly_to` it.
#[component]
fn EdgeMarkerFlyHelper(target: ReadSignal<Option<(f64, f64)>>) -> Element {
    let mut map = use_world_map();
    let mut last_seen = use_signal(|| None::<(f64, f64)>);
    use_effect(move || {
        if let Some((lon, lat)) = *target.read()
            && *last_seen.peek() != Some((lon, lat))
        {
            last_seen.set(Some((lon, lat)));
            map.fly_to(MapCamera {
                lon,
                lat,
                zoom: 2.2,
            });
        }
    });
    rsx! {}
}

/// 2. Global Edge / Server Status with proportional `MapMarker` bubbles, status filters & click-to-fly.
#[component]
pub fn EdgeStatusMarkersDemo() -> Element {
    let mut status_filter = use_signal(|| None::<MarkerStatus>);
    let mut fly_target = use_signal(|| None::<(f64, f64)>);
    let mut selected = use_signal(|| {
        Some((
            "Singapore Edge (sin1)".to_string(),
            14_800.0_f64,
            MarkerStatus::Healthy,
            (103.82_f64, 1.35_f64),
        ))
    });

    let all_markers = vec![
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
    ];

    let active_filter = *status_filter.read();
    let healthy_cnt = all_markers
        .iter()
        .filter(|m| m.status == Some(MarkerStatus::Healthy))
        .count();
    let degraded_cnt = all_markers
        .iter()
        .filter(|m| m.status == Some(MarkerStatus::Degraded))
        .count();
    let outage_cnt = all_markers
        .iter()
        .filter(|m| m.status == Some(MarkerStatus::Outage))
        .count();
    let total_cnt = all_markers.len();

    let visible_markers: Vec<MapMarker> = all_markers
        .into_iter()
        .filter(|m| active_filter.is_none() || m.status == active_filter)
        .collect();

    let sel_info = selected.read().clone();

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "wm-utility-row",
                div { class: "wm-demo-pills", role: "group", "aria-label": "Filter edge PoPs by status",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if active_filter.is_none() { "true" } else { "false" },
                        onclick: move |_| status_filter.set(None),
                        "All ({total_cnt})"
                    }
                    button {
                        r#type: "button",
                        class: "wm-status-chip wm-status-healthy",
                        "aria-pressed": if active_filter == Some(MarkerStatus::Healthy) { "true" } else { "false" },
                        onclick: move |_| status_filter.set(Some(MarkerStatus::Healthy)),
                        "● Healthy ({healthy_cnt})"
                    }
                    button {
                        r#type: "button",
                        class: "wm-status-chip wm-status-degraded",
                        "aria-pressed": if active_filter == Some(MarkerStatus::Degraded) { "true" } else { "false" },
                        onclick: move |_| status_filter.set(Some(MarkerStatus::Degraded)),
                        "● Degraded ({degraded_cnt})"
                    }
                    button {
                        r#type: "button",
                        class: "wm-status-chip wm-status-outage",
                        "aria-pressed": if active_filter == Some(MarkerStatus::Outage) { "true" } else { "false" },
                        onclick: move |_| status_filter.set(Some(MarkerStatus::Outage)),
                        "● Outage ({outage_cnt})"
                    }
                }
                if let Some((label, rps, status, (lon, lat))) = sel_info {
                    span { class: "wm-demo-readout", "data-testid": "marker-readout",
                        "{label} · {format_number(rps)} req/s · {status.label()} ({lat:.2}°, {lon:.2}°)"
                    }
                }
            }
            world_map::Root {
                initial_projection: MapProjection::Flat,
                markers: visible_markers,
                on_marker_click: move |evt: MarkerClickEvent| {
                    fly_target.set(Some((evt.lon, evt.lat)));
                    selected.set(Some((
                        evt.label,
                        evt.value.unwrap_or(0.0),
                        evt.status.unwrap_or(MarkerStatus::Normal),
                        (evt.lon, evt.lat),
                    )));
                },
                EdgeMarkerFlyHelper { target: fly_target }
                world_map::Controls {}
                div { class: "wm-canvas-stage",
                    world_map::Canvas {}
                    world_map::Tooltip { mode: TooltipMode::Cursor }
                }
            }
        }
    }
}

/// 3. Global Supply Chain / Live Traffic Routes with weighted widths, mode filter & animated SLERP arcs.
#[component]
pub fn SupplyRoutesDemo() -> Element {
    let mut animate_routes = use_signal(|| true);
    let mut mode_filter = use_signal(|| None::<RouteMode>);
    let is_anim = *animate_routes.read();
    let active_mode = *mode_filter.read();

    let all_routes = vec![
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
        .with_mode(RouteMode::Express)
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

    let routes: Vec<MapRoute> = all_routes
        .into_iter()
        .filter(|r| active_mode.is_none() || Some(r.mode) == active_mode)
        .collect();

    let total_km: f64 = routes
        .iter()
        .map(|r| distance_km(r.from.lon, r.from.lat, r.to.lon, r.to.lat))
        .sum();
    let avg_eta_h: f64 = if routes.is_empty() {
        0.0
    } else {
        routes
            .iter()
            .map(|r| {
                let d = distance_km(r.from.lon, r.from.lat, r.to.lon, r.to.lat);
                estimated_transit_hours(d, r.mode)
            })
            .sum::<f64>()
            / routes.len() as f64
    };
    let route_cnt = routes.len();
    let total_km_str = format_number(total_km.round());

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "wm-utility-row",
                div { class: "wm-demo-pills", role: "group", "aria-label": "Filter corridors by transport mode",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if active_mode.is_none() { "true" } else { "false" },
                        onclick: move |_| mode_filter.set(None),
                        "All Modes"
                    }
                    for (mode, label) in [
                        (RouteMode::Sea, "Sea"),
                        (RouteMode::Air, "Air"),
                        (RouteMode::Express, "Express"),
                    ] {
                        button {
                            key: "rmode-{mode.as_str()}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active_mode == Some(mode) { "true" } else { "false" },
                            onclick: move |_| mode_filter.set(Some(mode)),
                            "{label}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if is_anim { "true" } else { "false" },
                        onclick: move |_| animate_routes.set(!is_anim),
                        if is_anim { "Directional Flow: On" } else { "Directional Flow: Off" }
                    }
                }
                span { class: "wm-demo-readout",
                    "{route_cnt} corridors · {total_km_str} km total · avg ETA {avg_eta_h:.0}h"
                }
            }
            world_map::Root {
                initial_projection: MapProjection::Globe,
                routes,
                world_map::Controls { show_theme: false }
                div { class: "wm-canvas-stage",
                    world_map::Canvas {}
                    world_map::Tooltip { mode: TooltipMode::Cursor }
                }
            }
            div { class: "wm-caption",
                span { "Stroke width scales by route weight; trans-Pacific arc wraps cleanly across the antimeridian." }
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
    let mut active_region = use_signal(|| MapRegion::World);
    let labels_on = *show_labels.read();
    let wheel_on = *wheel_zoom.read();
    let cur_region = *active_region.read();
    let menu_evt = ctx_menu.read().clone();
    let has_pins = !pinned.read().is_empty();

    rsx! {
        div { class: "wm-demo-pills", role: "group", "aria-label": "Fly to region preset",
            for &region in MapRegion::ALL {
                button {
                    key: "reg-{region.as_str()}",
                    r#type: "button",
                    class: "btn",
                    "data-region-preset": "{region.as_str()}",
                    "aria-pressed": if cur_region == region { "true" } else { "false" },
                    onclick: move |_| {
                        ctx_menu.set(None);
                        active_region.set(region);
                        map.fly_to_region(region);
                        action_log.set(format!("Flew to {}", region.label()));
                    },
                    "{region.label()}"
                }
            }
        }
        div { class: "wm-utility-row",
            div { class: "wm-demo-pills",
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
            }
            world_map::Controls {}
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
                    "position:fixed;left:clamp(8px, {:.0}px, calc(100vw - 216px));top:clamp(8px, {:.0}px, calc(100vh - 210px));z-index:60;",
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
                        if has_pins {
                            button {
                                r#type: "button",
                                role: "menuitem",
                                onclick: move |_| {
                                    pinned.set(Vec::new());
                                    action_log.set("Cleared pins".to_string());
                                    ctx_menu.set(None);
                                },
                                "Clear pins"
                            }
                        }
                        button {
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| {
                                active_region.set(MapRegion::World);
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
    let action_log = use_signal(|| "Flew to World".to_string());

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
                div { class: "wm-canvas-stage",
                    world_map::Canvas {}
                    world_map::CountryCard { placement: InspectorPlacement::TopRight }
                    world_map::Tooltip { mode: TooltipMode::Cursor }
                }
            }
            div { class: "wm-caption",
                span { "Ctrl/Cmd + Scroll or +/- to zoom · Right-click anywhere for context menu" }
                if !action_log.read().is_empty() {
                    span { class: "wm-demo-readout", "{action_log}" }
                }
            }
        }
    }
}
