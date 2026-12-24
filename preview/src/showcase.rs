//! Full 16-ChartKind + WorldMap interactive showcase rendered on the default
//! `Overview & Showcase` docs page (Playwright & axe-core checked).

use adoreka_charts::prelude::*;
use dioxus::prelude::*;

use crate::docs_data::*;
use crate::world_map_demos::{
    CountrySearchCompareDemo, EdgeStatusMarkersDemo, RegionalPowerUserDemo, SaasChoroplethDemo,
    SupplyRoutesDemo,
};
use dx_docs_kit::prelude::{DocsHero, PartsTable, PreviewWindow, PropsTable};

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorldMapScenario {
    PinnedMarkets,
    SearchCompare,
    SaasChoropleth,
    EdgeStatus,
    SupplyRoutes,
    RegionalContext,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChartSuite {
    All,
    Enterprise,
    Pos,
    Selfima,
}

impl ChartSuite {
    pub fn includes(self, target: ChartSuite) -> bool {
        self == ChartSuite::All || self == target
    }
}

pub fn country_catalog() -> Vec<PinnedCountryCallout> {
    vec![
        PinnedCountryCallout {
            name: "Malaysia".into(),
            code: "MY".into(),
            lon: 101.9758,
            lat: 4.2105,
            primary_metric: "$482k · 14.2k orders".into(),
            secondary_metric: Some("+18.4% MoM".to_string()),
            color: Some("#818cf8".to_string()),
        },
        PinnedCountryCallout {
            name: "Pakistan".into(),
            code: "PK".into(),
            lon: 69.3451,
            lat: 30.3753,
            primary_metric: "$318k · 9.8k orders".into(),
            secondary_metric: Some("+24.1% MoM".to_string()),
            color: Some("#22c55e".to_string()),
        },
        PinnedCountryCallout {
            name: "India".into(),
            code: "IN".into(),
            lon: 78.9629,
            lat: 20.5937,
            primary_metric: "$612k · 21.4k orders".into(),
            secondary_metric: Some("+15.2% MoM".to_string()),
            color: Some("#f59e0b".to_string()),
        },
        PinnedCountryCallout {
            name: "United States".into(),
            code: "US".into(),
            lon: -95.7129,
            lat: 37.0902,
            primary_metric: "$1.24M · 38.6k orders".into(),
            secondary_metric: Some("+11.7% MoM".to_string()),
            color: Some("#38bdf8".to_string()),
        },
        PinnedCountryCallout {
            name: "United Kingdom".into(),
            code: "GB".into(),
            lon: -1.1743,
            lat: 52.3555,
            primary_metric: "$540k · 16.9k orders".into(),
            secondary_metric: Some("+9.3% MoM".to_string()),
            color: Some("#ec4899".to_string()),
        },
        PinnedCountryCallout {
            name: "Singapore".into(),
            code: "SG".into(),
            lon: 103.8198,
            lat: 1.3521,
            primary_metric: "$390k · 11.1k orders".into(),
            secondary_metric: Some("+21.0% MoM".to_string()),
            color: Some("#14b8a6".to_string()),
        },
        PinnedCountryCallout {
            name: "United Arab Emirates".into(),
            code: "AE".into(),
            lon: 53.8478,
            lat: 23.4241,
            primary_metric: "$428k · 12.6k orders".into(),
            secondary_metric: Some("+19.8% MoM".to_string()),
            color: Some("#a855f7".to_string()),
        },
        PinnedCountryCallout {
            name: "Germany".into(),
            code: "DE".into(),
            lon: 10.4515,
            lat: 51.1657,
            primary_metric: "$466k · 14.8k orders".into(),
            secondary_metric: Some("+12.4% MoM".to_string()),
            color: Some("#f97316".to_string()),
        },
    ]
}

pub fn default_pinned_countries() -> Vec<PinnedCountryCallout> {
    country_catalog()
        .into_iter()
        .filter(|c| matches!(c.code.as_str(), "MY" | "PK" | "IN" | "US"))
        .collect()
}

pub fn sample_gmv() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "1P Brand Stores",
            vec![
                DataPoint::new("Jan", 184_000.0),
                DataPoint::new("Feb", 212_000.0),
                DataPoint::new("Mar", 248_000.0),
                DataPoint::new("Apr", 231_000.0),
                DataPoint::new("May", 294_000.0),
                DataPoint::new("Jun", 342_000.0),
            ],
        )
        .with_color("#818cf8"),
        ChartSeries::new(
            "3P Multi-Seller",
            vec![
                DataPoint::new("Jan", 122_000.0),
                DataPoint::new("Feb", 148_000.0),
                DataPoint::new("Mar", 176_000.0),
                DataPoint::new("Apr", 192_000.0),
                DataPoint::new("May", 224_000.0),
                DataPoint::new("Jun", 268_000.0),
            ],
        )
        .with_color("#38bdf8"),
    ]
}

pub fn sample_region_share() -> Vec<ChartSeries> {
    vec![ChartSeries::new(
        "Regional Buyers",
        vec![
            DataPoint::new("APAC", 640_000.0).with_color("#818cf8"),
            DataPoint::new("North America", 520_000.0).with_color("#38bdf8"),
            DataPoint::new("Europe", 384_000.0).with_color("#22c55e"),
            DataPoint::new("MENA", 218_000.0).with_color("#f59e0b"),
            DataPoint::new("LATAM", 100_000.0).with_color("#ec4899"),
        ],
    )]
}

pub fn sample_cashflow() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "Net Cashflow",
            vec![
                DataPoint::new("Q1", 142_000.0),
                DataPoint::new("Q2", -38_000.0),
                DataPoint::new("Q3", 196_000.0),
                DataPoint::new("Q4", 264_000.0),
            ],
        )
        .with_color("#38bdf8"),
    ]
}

pub fn sample_candles() -> Vec<Candle> {
    vec![
        Candle {
            label: "Mon".into(),
            open: 410.0,
            high: 468.0,
            low: 392.0,
            close: 452.0,
        },
        Candle {
            label: "Tue".into(),
            open: 452.0,
            high: 486.0,
            low: 430.0,
            close: 441.0,
        },
        Candle {
            label: "Wed".into(),
            open: 441.0,
            high: 512.0,
            low: 438.0,
            close: 498.0,
        },
        Candle {
            label: "Thu".into(),
            open: 498.0,
            high: 534.0,
            low: 472.0,
            close: 526.0,
        },
        Candle {
            label: "Fri".into(),
            open: 526.0,
            high: 590.0,
            low: 518.0,
            close: 574.0,
        },
    ]
}

pub fn sample_velocity() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "Organic Reads",
            vec![
                DataPoint::new("Jan", 14_200.0),
                DataPoint::new("Feb", 18_900.0),
                DataPoint::new("Mar", 24_100.0),
                DataPoint::new("Apr", 22_800.0),
                DataPoint::new("May", 31_500.0),
                DataPoint::new("Jun", 38_400.0),
            ],
        )
        .with_color("#22c55e"),
        ChartSeries::new(
            "Newsletter Shares",
            vec![
                DataPoint::new("Jan", 4_800.0),
                DataPoint::new("Feb", 6_100.0),
                DataPoint::new("Mar", 8_900.0),
                DataPoint::new("Apr", 7_600.0),
                DataPoint::new("May", 11_200.0),
                DataPoint::new("Jun", 14_900.0),
            ],
        )
        .with_color("#38bdf8"),
    ]
}

#[component]
pub fn WorldMapControls(mut pinned: Signal<Vec<PinnedCountryCallout>>) -> Element {
    let mut map = use_world_map();
    let mut search_query = use_signal(String::new);

    let is_hover_on = *map.show_country_on_hover.read();
    let is_flat = *map.projection.read() == MapProjection::Flat;
    let is_auto_rot = *map.auto_rotate.read();
    let current_pinned = pinned.read().clone();
    let has_preset = ["MY", "PK", "IN", "US"]
        .iter()
        .all(|code| current_pinned.iter().any(|c| c.code == *code));

    let q = search_query.read().trim().to_lowercase();
    let catalog = country_catalog();
    let filtered: Vec<PinnedCountryCallout> = catalog
        .iter()
        .filter(|c| {
            q.is_empty() || c.name.to_lowercase().contains(&q) || c.code.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    rsx! {
        div { class: "map-toolbar",
            div {
                h2 { class: "map-title", "Global Multi-Tenant Sales WorldMap" }
                p { class: "map-subtitle",
                    "Search-driven pinned callouts (MY, PK, IN, US & more) with 3D Globe / Flat projection, auto-rotate & focus zoom"
                }
            }
            div { class: "map-controls",
                input {
                    id: "country-search",
                    r#type: "search",
                    class: "map-search-input",
                    "data-testid": "country-search",
                    placeholder: "Search country (MY, PK, IN, US...)",
                    "aria-label": "Search country to pin",
                    value: "{search_query}",
                    oninput: move |evt| search_query.set(evt.value()),
                    onkeydown: move |evt| {
                        if evt.key() == Key::Named(NamedKey::Enter) {
                            let query = search_query.read().trim().to_lowercase();
                            if let Some(found) = country_catalog().into_iter().find(|c| {
                                !query.is_empty()
                                    && (c.name.to_lowercase().contains(&query)
                                        || c.code.to_lowercase().contains(&query))
                            }) {
                                let focus_lon = found.lon;
                                let focus_lat = found.lat;
                                let summary = format!(
                                    "{} ({}) — {}",
                                    found.name, found.code, found.primary_metric
                                );
                                {
                                    let mut list = pinned.write();
                                    if !list.iter().any(|x| x.code == found.code) {
                                        list.push(found);
                                    }
                                }
                                map.focus_country(focus_lon, focus_lat);
                                map.hovered_region.set(Some(summary));
                            }
                        }
                    },
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "toggle-pinned-countries",
                    "aria-pressed": if has_preset { "true" } else { "false" },
                    onclick: move |_| {
                        let cur = pinned.read().clone();
                        let preset_on = ["MY", "PK", "IN", "US"]
                            .iter()
                            .all(|code| cur.iter().any(|c| c.code == *code));
                        if preset_on {
                            pinned.set(Vec::new());
                        } else {
                            pinned.set(default_pinned_countries());
                        }
                    },
                    "Pin MY · PK · IN · US"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "clear-pins",
                    onclick: move |_| pinned.set(Vec::new()),
                    "Clear pins"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "toggle-projection",
                    "aria-pressed": if is_flat { "true" } else { "false" },
                    onclick: move |_| {
                        if *map.projection.read() == MapProjection::Globe {
                            map.projection.set(MapProjection::Flat);
                            map.camera.set(MapCamera { lon: 5.0, lat: 12.0, zoom: 1.0 });
                        } else {
                            map.projection.set(MapProjection::Globe);
                            map.camera.set(MapCamera { lon: 68.0, lat: 20.0, zoom: 1.08 });
                        }
                    },
                    if is_flat { "Flat projection" } else { "3D Globe" }
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "toggle-map-hover",
                    "aria-pressed": if is_hover_on { "true" } else { "false" },
                    onclick: move |_| {
                        let cur = *map.show_country_on_hover.read();
                        map.show_country_on_hover.set(!cur);
                    },
                    "Hover tooltip"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "toggle-auto-rotate",
                    "aria-pressed": if is_auto_rot { "true" } else { "false" },
                    onclick: move |_| {
                        let next = !*map.auto_rotate.read();
                        if next && *map.projection.read() == MapProjection::Flat {
                            map.projection.set(MapProjection::Globe);
                            map.camera.set(MapCamera { lon: 68.0, lat: 20.0, zoom: 1.08 });
                        }
                        map.auto_rotate.set(next);
                    },
                    "Auto-rotate"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "map-zoom-in",
                    "aria-label": "Zoom in map",
                    onclick: move |_| map.zoom_by(1.22),
                    "+"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "map-zoom-out",
                    "aria-label": "Zoom out map",
                    onclick: move |_| map.zoom_by(0.82),
                    "-"
                }
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "map-reset-view",
                    onclick: move |_| {
                        map.auto_rotate.set(false);
                        map.reset_view();
                    },
                    "Reset view"
                }
            }
        }
        div {
            class: "country-pills",
            role: "group",
            "aria-label": "Toggle pinned countries",
            for c in filtered.iter() {
                {
                    let is_pinned = current_pinned.iter().any(|p| p.code == c.code);
                    let item = c.clone();
                    let color = c.color.clone().unwrap_or_else(|| "#818cf8".to_string());
                    rsx! {
                        button {
                            key: "pill-{c.code}",
                            r#type: "button",
                            class: "country-pill",
                            "data-pin-code": "{c.code}",
                            "aria-pressed": if is_pinned { "true" } else { "false" },
                            onclick: move |_| {
                                let mut just_pinned = false;
                                {
                                    let mut list = pinned.write();
                                    if let Some(pos) = list.iter().position(|x| x.code == item.code) {
                                        list.remove(pos);
                                    } else {
                                        list.push(item.clone());
                                        just_pinned = true;
                                    }
                                }
                                if just_pinned {
                                    map.focus_country(item.lon, item.lat);
                                    map.hovered_region.set(Some(format!(
                                        "{} ({}) — {}",
                                        item.name, item.code, item.primary_metric
                                    )));
                                }
                            },
                            span {
                                class: "pill-dot",
                                "aria-hidden": "true",
                                style: "background:{color}"
                            }
                            "{c.name} ({c.code})"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn OverviewShowcase(
    mut show_values: Signal<bool>,
    mut show_callouts: Signal<bool>,
    mut sync_enabled: Signal<bool>,
    on_navigate: EventHandler<&'static str>,
) -> Element {
    let mut active_suite = use_signal(|| ChartSuite::All);
    let mut pinned_countries = use_signal(default_pinned_countries);
    let mut map_reset_tick = use_signal(|| 0u32);
    let mut map_scenario = use_signal(|| WorldMapScenario::PinnedMarkets);

    let gmv_series = use_signal(sample_gmv);
    let tenant_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "Verified Customers",
                vec![
                    DataPoint::new("Apex Retail", 482_000.0),
                    DataPoint::new("SwiftMart", 396_000.0),
                    DataPoint::new("CuratedShop", 318_000.0),
                    DataPoint::new("Nova Luxury", 214_000.0),
                    DataPoint::new("Adoreka POS", 168_000.0),
                ],
            )
            .with_color("#818cf8"),
        ]
    });
    let selfima_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "Profile Views",
                vec![
                    DataPoint::new("Portfolio", 42_800.0),
                    DataPoint::new("Articles", 31_400.0),
                    DataPoint::new("Social Hub", 28_900.0),
                    DataPoint::new("Speaking", 16_200.0),
                    DataPoint::new("Open Source", 24_600.0),
                ],
            )
            .with_color("#22c55e"),
            ChartSeries::new(
                "Inbound Leads",
                vec![
                    DataPoint::new("Portfolio", 12_400.0),
                    DataPoint::new("Articles", 9_800.0),
                    DataPoint::new("Social Hub", 7_100.0),
                    DataPoint::new("Speaking", 6_500.0),
                    DataPoint::new("Open Source", 8_900.0),
                ],
            )
            .with_color("#f59e0b"),
        ]
    });
    let region_share_series = use_signal(sample_region_share);
    let cashflow_series = use_signal(sample_cashflow);
    let pos_candles = use_signal(sample_candles);
    let pos_candle_volumes = use_signal(|| vec![14_200.0, 18_900.0, 16_400.0, 22_100.0, 26_800.0]);
    let pos_candle_overlays = use_signal(|| {
        let c = sample_candles();
        vec![candle_sma(&c, 3).with_color("#f59e0b")]
    });
    let pos_waterfall_series = use_signal(|| {
        vec![ChartSeries::new(
            "P&L Delta",
            vec![
                DataPoint::new("Gross Rev", 100_000.0),
                DataPoint::new("Discounts", -5_000.0),
                DataPoint::new("Refunds", -2_000.0),
                DataPoint::new("Gross Profit", 0.0),
                DataPoint::new("OpEx", -20_000.0),
                DataPoint::new("Tax", -8_000.0),
                DataPoint::new("Net Result", 0.0),
            ],
        )]
    });
    let pos_waterfall_totals = use_signal(|| vec![3usize, 6usize]);
    let sla_radial = use_signal(|| {
        vec![ChartSeries::new(
            "POS Uptime",
            vec![
                DataPoint::new("Checkout API", 99.9).with_color("#22c55e"),
                DataPoint::new("Inventory Sync", 94.2).with_color("#38bdf8"),
                DataPoint::new("Tax Engine", 88.5).with_color("#818cf8"),
            ],
        )]
    });
    let pos_margin_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "Net Margin",
                vec![
                    DataPoint::new("KL Flagship", 42_500.0),
                    DataPoint::new("PJ Outlet", 28_400.0),
                    DataPoint::new("Penang Pop-up", -6_200.0),
                    DataPoint::new("JB Mall", 34_100.0),
                    DataPoint::new("SG Orchard", 51_800.0),
                ],
            )
            .with_color("#818cf8"),
        ]
    });
    let read_velocity_series = use_signal(sample_velocity);
    let pos_throughput_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "In-Store Orders / Hr",
                vec![
                    DataPoint::new("09:00", 120.0),
                    DataPoint::new("11:00", 285.0),
                    DataPoint::new("13:00", 490.0),
                    DataPoint::new("15:00", 340.0),
                    DataPoint::new("17:00", 520.0),
                    DataPoint::new("19:00", 640.0),
                ],
            )
            .with_color("#f59e0b"),
            ChartSeries::new(
                "Pickup Orders / Hr",
                vec![
                    DataPoint::new("09:00", 64.0),
                    DataPoint::new("11:00", 142.0),
                    DataPoint::new("13:00", 268.0),
                    DataPoint::new("15:00", 195.0),
                    DataPoint::new("17:00", 310.0),
                    DataPoint::new("19:00", 390.0),
                ],
            )
            .with_color("#38bdf8"),
        ]
    });
    let channel_mix_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "Web Store",
                vec![
                    DataPoint::new("Jan", 52.0),
                    DataPoint::new("Feb", 49.0),
                    DataPoint::new("Mar", 46.0),
                    DataPoint::new("Apr", 44.0),
                    DataPoint::new("May", 41.0),
                    DataPoint::new("Jun", 39.0),
                ],
            )
            .with_color("#818cf8"),
            ChartSeries::new(
                "Mobile App",
                vec![
                    DataPoint::new("Jan", 28.0),
                    DataPoint::new("Feb", 31.0),
                    DataPoint::new("Mar", 33.0),
                    DataPoint::new("Apr", 35.0),
                    DataPoint::new("May", 37.0),
                    DataPoint::new("Jun", 39.0),
                ],
            )
            .with_color("#38bdf8"),
            ChartSeries::new(
                "In-Store POS",
                vec![
                    DataPoint::new("Jan", 20.0),
                    DataPoint::new("Feb", 20.0),
                    DataPoint::new("Mar", 21.0),
                    DataPoint::new("Apr", 21.0),
                    DataPoint::new("May", 22.0),
                    DataPoint::new("Jun", 22.0),
                ],
            )
            .with_color("#22c55e"),
        ]
    });
    let discount_scatter_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "Conversion Lift (%)",
                vec![
                    DataPoint::new("5% Off", 4.2),
                    DataPoint::new("10% Off", 9.8),
                    DataPoint::new("15% Off", 16.4),
                    DataPoint::new("20% Off", 21.9),
                    DataPoint::new("25% Off", 24.1),
                    DataPoint::new("30% Off", 25.0),
                ],
            )
            .with_color("#ec4899"),
        ]
    });
    let tender_pie_series = use_signal(|| {
        vec![ChartSeries::new(
            "Tender Mix",
            vec![
                DataPoint::new("Card / Tap", 48.0).with_color("#818cf8"),
                DataPoint::new("DuitNow QR", 29.0).with_color("#22c55e"),
                DataPoint::new("E-Wallet", 15.0).with_color("#38bdf8"),
                DataPoint::new("Cash", 8.0).with_color("#f59e0b"),
            ],
        )]
    });
    let latency_spark_series = use_signal(|| {
        vec![
            ChartSeries::new(
                "P95 Latency (ms)",
                vec![
                    DataPoint::new("T-7", 34.0),
                    DataPoint::new("T-6", 29.0),
                    DataPoint::new("T-5", 31.0),
                    DataPoint::new("T-4", 26.0),
                    DataPoint::new("T-3", 24.0),
                    DataPoint::new("T-2", 27.0),
                    DataPoint::new("T-1", 21.0),
                    DataPoint::new("Now", 19.0),
                ],
            )
            .with_color("#14b8a6"),
        ]
    });

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let is_sync = *sync_enabled.read();
    let suite = *active_suite.read();
    let wm_tick = *map_reset_tick.read();

    rsx! {
        div { class: "dx-doc-article",
            div {
                DocsHero {
                    subtitle: "adoreka-charts · v0.1.0 · Dioxus 0.8",
                    title: "Headless Charting & 3D WorldMap Primitives",
                    summary: "Pure-Rust SVG Scene IR core (adoreka-charts-core) paired with strictly headless compound Dioxus 0.8 primitives — zero document::eval, all 16 ChartKinds, SyncGroup, WCAG 2.1 AA keyboard navigation, and Flat / 3D Globe WorldMap.",
                    command: "cargo add adoreka-charts --features full",
                    primary_label: "Get Started",
                    on_primary: move |_| on_navigate.call("installation"),
                    secondary_label: Some("Explore API Reference"),
                    on_secondary: Some(EventHandler::new(move |_| on_navigate.call("api-chart"))),
                }
            }

            section { id: "world-map-demo", class: "dx-doc-section", "aria-label": "Global Sales World Map",
                PreviewWindow {
                    title: "WorldMap — Dioxus Charts",
                    code: CODE_WORLDMAP,
                    on_reset: Some(EventHandler::new(move |_| {
                        pinned_countries.set(default_pinned_countries());
                        let next = *map_reset_tick.read() + 1;
                        map_reset_tick.set(next);
                    })),
                    div { key: "showcase-wm-{wm_tick}",
                      div { class: "wm-demo-toolbar", role: "tablist", "aria-label": "WorldMap dashboard scenarios",
                        for (scen, label, tid) in [
                            (WorldMapScenario::PinnedMarkets, "Pinned Markets", "wm-tab-pinned"),
                            (WorldMapScenario::SearchCompare, "Search & Compare", "wm-tab-search-compare"),
                            (WorldMapScenario::SaasChoropleth, "SaaS Choropleth", "wm-tab-choropleth"),
                            (WorldMapScenario::EdgeStatus, "Edge Status Markers", "wm-tab-markers"),
                            (WorldMapScenario::SupplyRoutes, "Supply Chain Routes", "wm-tab-routes"),
                            (WorldMapScenario::RegionalContext, "Regional & Context Menu", "wm-tab-regional"),
                        ] {
                            button {
                                key: "{tid}",
                                r#type: "button",
                                class: "btn",
                                role: "tab",
                                "data-testid": "{tid}",
                                "aria-selected": if *map_scenario.read() == scen { "true" } else { "false" },
                                onclick: move |_| map_scenario.set(scen),
                                "{label}"
                            }
                        }
                    }
                    div {
                        match *map_scenario.read() {
                            WorldMapScenario::PinnedMarkets => rsx! {
                                world_map::Root {
                                    initial_projection: MapProjection::Flat,
                                    show_country_on_hover: true,
                                    auto_rotate: false,
                                    pinned_callouts: pinned_countries,
                                    WorldMapControls { pinned: pinned_countries }
                                    world_map::Canvas {}
                                    world_map::Tooltip {}
                                }
                            },
                            WorldMapScenario::SearchCompare => rsx! { CountrySearchCompareDemo {} },
                            WorldMapScenario::SaasChoropleth => rsx! { SaasChoroplethDemo {} },
                            WorldMapScenario::EdgeStatus => rsx! { EdgeStatusMarkersDemo {} },
                            WorldMapScenario::SupplyRoutes => rsx! { SupplyRoutesDemo {} },
                            WorldMapScenario::RegionalContext => rsx! { RegionalPowerUserDemo {} },
                        }
                      }
                    }
                }
            }

            section { id: "charts-showcase", class: "dx-doc-section",
                div { class: "section-head-row",
                    h2 { class: "dx-h2", "All 16 ChartKinds Showcase" }
                    span { class: "dx-role-pill", "SVG Scene IR · Headless" }
                }
                div {
                    class: "suite-tabs",
                    role: "tablist",
                    "aria-label": "Filter charts by product suite",
                    button {
                        r#type: "button",
                        class: "btn",
                        role: "tab",
                        "data-testid": "suite-all",
                        "aria-controls": "charts-tabpanel",
                        "aria-selected": if suite == ChartSuite::All { "true" } else { "false" },
                        onclick: move |_| active_suite.set(ChartSuite::All),
                        "All 16 ChartKinds"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        role: "tab",
                        "data-testid": "suite-enterprise",
                        "aria-controls": "charts-tabpanel",
                        "aria-selected": if suite == ChartSuite::Enterprise { "true" } else { "false" },
                        onclick: move |_| active_suite.set(ChartSuite::Enterprise),
                        "Enterprise & Platform"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        role: "tab",
                        "data-testid": "suite-pos",
                        "aria-controls": "charts-tabpanel",
                        "aria-selected": if suite == ChartSuite::Pos { "true" } else { "false" },
                        onclick: move |_| active_suite.set(ChartSuite::Pos),
                        "Adoreka POS"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        role: "tab",
                        "data-testid": "suite-selfima",
                        "aria-controls": "charts-tabpanel",
                        "aria-selected": if suite == ChartSuite::Selfima { "true" } else { "false" },
                        onclick: move |_| active_suite.set(ChartSuite::Selfima),
                        "Selfima Identity"
                    }
                }
                div { class: "toolbar",
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "toggle-values",
                        "aria-pressed": if vals_on { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *show_values.read();
                            show_values.set(!cur);
                        },
                        "Values"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "toggle-callouts",
                        "aria-pressed": if callouts_on { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *show_callouts.read();
                            show_callouts.set(!cur);
                        },
                        "Callouts"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "toggle-sync",
                        "aria-pressed": if is_sync { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *sync_enabled.read();
                            sync_enabled.set(!cur);
                        },
                        if is_sync { "Sync: On" } else { "Sync: Off" }
                    }
                    span {
                        id: "sync-status",
                        class: "sync-status",
                        if is_sync {
                            "SyncGroup: active · Focus any chart & press ArrowRight / Home / End / Escape"
                        } else {
                            "SyncGroup: paused"
                        }
                    }
                }

                chart::SyncGroup { enabled: is_sync,
                    div {
                        id: "charts-tabpanel",
                        role: "tabpanel",
                        "aria-label": "Charts showcase",
                        class: "grid-2",
                        if suite.includes(ChartSuite::Enterprise) {
                            chart::Root {
                                kind: ChartKind::StackedArea,
                                curve: CurveKind::Monotone,
                                series: gmv_series,
                                show_values: vals_on,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Multi-tenant GMV across 1P brands & 3P curated sellers".to_string()),
                                        "Storefront Ecosystem Growth"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Storefront Ecosystem Growth stacked area chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Enterprise) {
                            chart::Root {
                                kind: ChartKind::HorizontalBar,
                                series: tenant_series,
                                show_values: vals_on,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Total verified customers owned by each enterprise tenant".to_string()),
                                        "Customers per Tenant Leaderboard"
                                    }
                                }
                                chart::Canvas { aria_label: Some("Customers per Tenant Leaderboard horizontal bar chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Selfima) {
                            chart::Root {
                                kind: ChartKind::StackedBar,
                                series: selfima_series,
                                show_values: vals_on,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Selfima identity hub engagement across modules".to_string()),
                                        "Selfima Identity Reach & Leads"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Selfima Identity Reach stacked bar chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Enterprise) {
                            chart::Root {
                                kind: ChartKind::Donut,
                                series: region_share_series,
                                center_label: "1,862k",
                                center_sublabel: "Global Buyers",
                                show_values: vals_on,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Verified buyer distribution across world regions".to_string()),
                                        "Regional Customer Share"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Regional Customer Share donut chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Enterprise) {
                            chart::Root {
                                kind: ChartKind::DivergingBar,
                                series: cashflow_series,
                                show_values: vals_on,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Quarterly net operating cashflow & settlement variance".to_string()),
                                        "Accounting Net Cashflow Variance"
                                    }
                                }
                                chart::Canvas { aria_label: Some("Accounting Net Cashflow diverging bar chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Selfima) {
                            chart::Root {
                                kind: ChartKind::Radar,
                                series: selfima_series,
                                show_values: vals_on,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Multi-dimensional Selfima profile strength & authority".to_string()),
                                        "Selfima Identity Authority Radar"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Selfima Identity Authority radar chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Pos) {
                            chart::Root {
                                kind: ChartKind::Candlestick,
                                candles: pos_candles,
                                candle_volumes: pos_candle_volumes,
                                series: pos_candle_overlays,
                                show_values: vals_on,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Adoreka POS daily OHLC candles with synchronized volume pane & SMA(3) overlay".to_string()),
                                        "Adoreka POS Daily Settlement OHLC"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Adoreka POS Daily Settlement candlestick chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Pos) {
                            chart::Root {
                                kind: ChartKind::Waterfall,
                                series: pos_waterfall_series,
                                waterfall_totals: pos_waterfall_totals,
                                show_values: vals_on,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                y_formatter: Some(ValueFormatter::new(|v| {
                                    if v.abs() >= 1_000.0 {
                                        format!("${:.0}k", v / 1_000.0)
                                    } else {
                                        format!("${v:.0}")
                                    }
                                })),
                                chart::Header {
                                    chart::Title {
                                        description: Some("Cumulative POS revenue-to-net-profit bridge with subtotal & total anchors".to_string()),
                                        "Adoreka POS Quarterly P&L Waterfall"
                                    }
                                }
                                chart::Canvas { aria_label: Some("Adoreka POS Quarterly P&L waterfall chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Pos) {
                            chart::Root {
                                kind: ChartKind::RadialBar,
                                series: sla_radial,
                                center_label: "99.9%",
                                center_sublabel: "POS SLA",
                                show_values: vals_on,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Adoreka POS real-time service health concentric rings".to_string()),
                                        "Adoreka POS Service SLA Rings"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Adoreka POS Service SLA radial bar chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Pos) {
                            chart::Root {
                                kind: ChartKind::Bar,
                                series: pos_margin_series,
                                show_values: vals_on,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Positive & negative outlet margin across Adoreka POS stores".to_string()),
                                        "POS Terminal Net Margin (Pos & Neg)"
                                    }
                                }
                                chart::Canvas { aria_label: Some("POS Terminal Net Margin bar chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Selfima) {
                            chart::Root {
                                kind: ChartKind::Line,
                                curve: CurveKind::Monotone,
                                series: read_velocity_series,
                                show_values: vals_on,
                                show_dots: true,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Monthly organic article reads vs newsletter shares".to_string()),
                                        "Selfima Article Read Velocity"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Selfima Article Read Velocity line chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Pos) {
                            chart::Root {
                                kind: ChartKind::Area,
                                curve: CurveKind::Monotone,
                                series: pos_throughput_series,
                                show_values: vals_on,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Hourly completed checkout volume across live terminals".to_string()),
                                        "Adoreka POS Checkout Throughput"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Adoreka POS Checkout Throughput area chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Enterprise) {
                            chart::Root {
                                kind: ChartKind::StackedAreaExpanded,
                                curve: CurveKind::Monotone,
                                series: channel_mix_series,
                                show_values: false,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Normalized 100% revenue share across Web, Mobile & POS".to_string()),
                                        "Channel Share Mix (100% Expanded)"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("Channel Share Mix 100 percent expanded area chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Enterprise) {
                            chart::Root {
                                kind: ChartKind::Scatter,
                                series: discount_scatter_series,
                                show_values: vals_on,
                                show_dots: true,
                                show_callouts: callouts_on,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Promotion discount tiers vs measured conversion lift".to_string()),
                                        "Discount Rate vs Conversion Lift"
                                    }
                                }
                                chart::Canvas { aria_label: Some("Discount Rate vs Conversion Lift scatter chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Pos) {
                            chart::Root {
                                kind: ChartKind::Pie,
                                series: tender_pie_series,
                                show_values: vals_on,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Cursor,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Payment method breakdown across Malaysia & regional POS".to_string()),
                                        "POS Payment Tender Mix"
                                    }
                                    chart::Legend {}
                                }
                                chart::Canvas { aria_label: Some("POS Payment Tender Mix pie chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }

                        if suite.includes(ChartSuite::Selfima) {
                            chart::Root {
                                kind: ChartKind::Sparkline,
                                curve: CurveKind::Monotone,
                                series: latency_spark_series,
                                height: 140.0,
                                show_values: false,
                                show_callouts: false,
                                tooltip_mode: TooltipMode::Inline,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Edge API P95 response latency trending down to 19ms".to_string()),
                                        "Selfima Live API Latency (ms)"
                                    }
                                }
                                chart::Canvas { aria_label: Some("Selfima Live API Latency sparkline chart".to_string()) }
                                chart::Tooltip {}
                            }
                        }
                    }
                }
            }

            section { id: "quick-api", class: "dx-doc-section",
                div { class: "section-head-row",
                    h2 { class: "dx-h2", "Quick API Reference" }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| on_navigate.call("api-chart"),
                        "Full API Docs →"
                    }
                }
                PartsTable { rows: CHART_PARTS }
                PropsTable { rows: WORLD_MAP_METHODS }
            }
        }
    }
}
