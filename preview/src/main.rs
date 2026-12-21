//! Live interactive preview app for `adoreka-charts` + `dioxus-ui-charts` (`dioxus = 0.8.0-alpha.4`).
//! Used both for GitHub Pages deployment and Playwright E2E + Axe-core A11y CI.

use dioxus::prelude::*;
use dioxus_ui_charts::prelude::*;

const PREVIEW_CSS: Asset = asset!("/assets/preview.css");

fn main() {
    dioxus::launch(App);
}

fn default_pinned_countries() -> Vec<PinnedCountryCallout> {
    vec![
        PinnedCountryCallout {
            name: "Malaysia".into(),
            code: "MY".into(),
            lon: 101.9758,
            lat: 4.2105,
            primary_metric: "$482k · 14.2k orders".into(),
            secondary_metric: Some("+18.4% MoM".into()),
            color: Some("#818cf8".into()),
        },
        PinnedCountryCallout {
            name: "Pakistan".into(),
            code: "PK".into(),
            lon: 69.3451,
            lat: 30.3753,
            primary_metric: "$318k · 9.8k orders".into(),
            secondary_metric: Some("+24.1% MoM".into()),
            color: Some("#22c55e".into()),
        },
        PinnedCountryCallout {
            name: "India".into(),
            code: "IN".into(),
            lon: 78.9629,
            lat: 20.5937,
            primary_metric: "$612k · 21.4k orders".into(),
            secondary_metric: Some("+15.2% MoM".into()),
            color: Some("#f59e0b".into()),
        },
        PinnedCountryCallout {
            name: "United States".into(),
            code: "US".into(),
            lon: -95.7129,
            lat: 37.0902,
            primary_metric: "$1.24M · 38.6k orders".into(),
            secondary_metric: Some("+11.7% MoM".into()),
            color: Some("#38bdf8".into()),
        },
    ]
}

#[component]
fn WorldMapControls(
    mut pinned: Signal<Vec<PinnedCountryCallout>>,
    mut pinned_set: Signal<bool>,
) -> Element {
    let mut map = use_world_map();
    let is_hover_on = *map.show_country_on_hover.read();
    let is_flat = *map.projection.read() == MapProjection::Flat;
    let has_pinned = *pinned_set.read();

    rsx! {
        div { class: "map-toolbar",
            div {
                h2 { class: "map-title", "Global Multi-Tenant Sales WorldMap" }
                p { class: "map-subtitle",
                    "Search-driven pinned callouts (MY, PK, IN, US) with Globe/Flat projection, drag rotation & hover toggle"
                }
            }
            div { class: "map-controls",
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "toggle-projection",
                    "aria-pressed": if is_flat { "true" } else { "false" },
                    onclick: move |_| {
                        let next = if *map.projection.read() == MapProjection::Globe {
                            MapProjection::Flat
                        } else {
                            MapProjection::Globe
                        };
                        map.projection.set(next);
                    },
                    "Flat projection"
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
                    "data-testid": "toggle-pinned-countries",
                    "aria-pressed": if has_pinned { "true" } else { "false" },
                    onclick: move |_| {
                        if *pinned_set.read() {
                            pinned.set(Vec::new());
                            pinned_set.set(false);
                        } else {
                            pinned.set(default_pinned_countries());
                            pinned_set.set(true);
                        }
                    },
                    "Pin MY · PK · IN · US"
                }
            }
        }
    }
}

#[component]
fn App() -> Element {
    let mut show_values = use_signal(|| true);
    let mut show_callouts = use_signal(|| true);
    let mut light_theme = use_signal(|| false);
    let pinned_countries = use_signal(default_pinned_countries);
    let pinned_set = use_signal(|| true);

    let gmv_series = use_signal(|| {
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
    });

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

    let cashflow_series = use_signal(|| {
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
    });

    let region_share_series = use_signal(|| {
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
    });

    let pos_candles = use_signal(|| {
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
    });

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

    let vals_on = *show_values.read();
    let callouts_on = *show_callouts.read();
    let is_light = *light_theme.read();

    rsx! {
        document::Stylesheet { href: PREVIEW_CSS }
        div {
            class: "page-wrap",
            "data-theme": if is_light { "light" } else { "dark" },

            header { class: "hero",
                div {
                    h1 { "Adoreka Charts · dioxus-ui-charts (Dioxus 0.8)" }
                    p { "Pure-Rust core + headless compound primitives, SyncGroup, keyboard A11y & 3D WorldMap" }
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
                        "Show values"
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
                        "Peak callouts"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "toggle-theme",
                        "aria-pressed": if is_light { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *light_theme.read();
                            light_theme.set(!cur);
                        },
                        "Light theme"
                    }
                }
            }

            main { class: "app-shell",
                section { class: "map-section", "aria-label": "Global Sales World Map",
                    world_map::Root {
                        initial_projection: MapProjection::Flat,
                        show_country_on_hover: true,
                        auto_rotate: false,
                        pinned_callouts: pinned_countries,
                        WorldMapControls { pinned: pinned_countries, pinned_set }
                        world_map::Canvas {}
                        world_map::Tooltip {}
                    }
                }

                chart::SyncGroup {
                    div { class: "grid-2",
                        chart::Root {
                            kind: ChartKind::StackedArea,
                            curve: CurveKind::Monotone,
                            series: gmv_series,
                            show_values: vals_on,
                            show_callouts: callouts_on,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Multi-tenant GMV across 1P brands & 3P curated sellers".into()),
                                    "Storefront Ecosystem Growth"
                                }
                                chart::Legend {}
                            }
                            chart::Canvas { aria_label: Some("Storefront Ecosystem Growth stacked area chart".into()) }
                            chart::Tooltip {}
                        }

                        chart::Root {
                            kind: ChartKind::HorizontalBar,
                            series: tenant_series,
                            show_values: vals_on,
                            show_callouts: callouts_on,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Total verified customers owned by each enterprise tenant".into()),
                                    "Customers per Tenant Leaderboard"
                                }
                            }
                            chart::Canvas { aria_label: Some("Customers per Tenant Leaderboard horizontal bar chart".into()) }
                            chart::Tooltip {}
                        }
                    }

                    div { class: "grid-2",
                        chart::Root {
                            kind: ChartKind::StackedBar,
                            series: selfima_series,
                            show_values: vals_on,
                            show_callouts: callouts_on,
                            tooltip_mode: TooltipMode::Inline,
                            chart::Header {
                                chart::Title {
                                    description: Some("Selfima identity hub engagement across modules".into()),
                                    "Selfima Identity Reach & Leads"
                                }
                                chart::Legend {}
                            }
                            chart::Canvas { aria_label: Some("Selfima Identity Reach stacked bar chart".into()) }
                            chart::Tooltip {}
                        }

                        chart::Root {
                            kind: ChartKind::Donut,
                            series: region_share_series,
                            center_label: "1,862k",
                            center_sublabel: "Global Buyers",
                            show_values: vals_on,
                            show_callouts: false,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Verified buyer distribution across world regions".into()),
                                    "Regional Customer Share"
                                }
                            }
                            chart::Canvas { aria_label: Some("Regional Customer Share donut chart".into()) }
                            chart::Tooltip {}
                        }
                    }

                    div { class: "grid-2",
                        chart::Root {
                            kind: ChartKind::DivergingBar,
                            series: cashflow_series,
                            show_values: vals_on,
                            show_callouts: callouts_on,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Quarterly net operating cashflow & settlement variance".into()),
                                    "Accounting Net Cashflow"
                                }
                            }
                            chart::Canvas { aria_label: Some("Accounting Net Cashflow diverging bar chart".into()) }
                            chart::Tooltip {}
                        }

                        chart::Root {
                            kind: ChartKind::Radar,
                            series: selfima_series,
                            show_values: vals_on,
                            show_callouts: false,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Multi-dimensional Selfima profile strength & authority".into()),
                                    "Identity Authority Radar"
                                }
                                chart::Legend {}
                            }
                            chart::Canvas { aria_label: Some("Identity Authority radar chart".into()) }
                            chart::Tooltip {}
                        }
                    }

                    div { class: "grid-2",
                        chart::Root {
                            kind: ChartKind::Candlestick,
                            candles: pos_candles,
                            show_values: vals_on,
                            show_callouts: false,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Adoreka POS daily settlement OHLC band across terminals".into()),
                                    "Adoreka POS Daily Settlement OHLC"
                                }
                            }
                            chart::Canvas { aria_label: Some("Adoreka POS Daily Settlement candlestick chart".into()) }
                            chart::Tooltip {}
                        }

                        chart::Root {
                            kind: ChartKind::RadialBar,
                            series: sla_radial,
                            center_label: "99.9%",
                            center_sublabel: "POS SLA",
                            show_values: vals_on,
                            show_callouts: false,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some("Adoreka POS real-time service health concentric rings".into()),
                                    "Adoreka POS Service SLA Rings"
                                }
                            }
                            chart::Canvas { aria_label: Some("Adoreka POS Service SLA radial bar chart".into()) }
                            chart::Tooltip {}
                        }
                    }
                }
            }
        }
    }
}
