//! Headless composable `world_map` UI primitives: `CountryCard`, `Controls`, `Legend`,
//! and `Tooltip`.

use adoreka_charts_core::world_map::{Continent, MapProjection};
use adoreka_charts_core::{TooltipMode, format_number};
use dioxus::prelude::*;

use super::context::{InspectorPlacement, use_world_map};

/// Headless composable Country Inspector card.
#[component]
pub fn CountryCard(
    #[props(default)] placement: InspectorPlacement,
    #[props(default = true)] show_flag: bool,
    #[props(default = true)] show_iso: bool,
    #[props(default = true)] show_capital: bool,
    #[props(default = true)] show_region: bool,
    #[props(default = true)] show_currency: bool,
    #[props(default = true)] show_dial_code: bool,
    #[props(default = true)] show_timezone: bool,
    #[props(default = true)] show_area: bool,
    #[props(default = true)] show_coordinates: bool,
    #[props(default = true)] show_metric: bool,
    #[props(default = true)] show_custom_fields: bool,
    #[props(default)] class: String,
    #[props(default)] children: Option<Element>,
) -> Element {
    let mut ctx = use_world_map();
    let selected = ctx.selected_info();
    let ocean_click = ctx
        .last_map_click
        .read()
        .clone()
        .filter(|c| c.country.is_none());

    if selected.is_none() && ocean_click.is_none() {
        return rsx! {};
    }

    let pos_style = match placement {
        InspectorPlacement::TopRight => "position:absolute;top:12px;right:12px;z-index:20;",
        InspectorPlacement::BottomLeft => "position:absolute;bottom:12px;left:12px;z-index:20;",
        InspectorPlacement::Inline | InspectorPlacement::Unstyled => "",
    };

    if let Some(custom_children) = children {
        return rsx! {
            aside {
                "data-world-map-card": "",
                "data-placement": placement.as_str(),
                style: "{pos_style}",
                class: "{class}",
                {custom_children}
            }
        };
    }

    rsx! {
        aside {
            "data-world-map-card": "",
            "data-placement": placement.as_str(),
            role: "region",
            "aria-label": "Selected location details",
            style: "{pos_style}",
            class: "{class}",
            if let Some(info) = selected {
                div { "data-card-header": "",
                    div { "data-card-title-group": "",
                        if show_flag {
                            span { "data-card-flag": "", "data-iso2": "{info.iso2}", "aria-hidden": "true", "{info.flag}" }
                        }
                        div {
                            strong { "data-card-name": "", "{info.name}" }
                            if show_iso && info.iso2 != "—" {
                                span { "data-card-iso": "", "{info.iso2} · {info.iso3}" }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        "data-card-close": "",
                        "aria-label": "Close country details",
                        onclick: move |_| ctx.clear_selection(),
                        "×"
                    }
                }
                dl { "data-card-facts": "",
                    if show_capital {
                        div { "data-card-row": "",
                            dt { "Capital" }
                            dd { "{info.capital}" }
                        }
                    }
                    if show_region {
                        div { "data-card-row": "",
                            dt { "Region" }
                            dd { "{info.continent.as_str()} · {info.subregion}" }
                        }
                    }
                    if show_currency {
                        div { "data-card-row": "",
                            dt { "Currency" }
                            dd { "{info.currency_code} ({info.currency_symbol})" }
                        }
                    }
                    if show_dial_code {
                        div { "data-card-row": "",
                            dt { "Dial Code" }
                            dd { "{info.dial_code}" }
                        }
                    }
                    if show_timezone {
                        div { "data-card-row": "",
                            dt { "Timezone" }
                            dd { "{info.utc_offset}" }
                        }
                    }
                    if let Some(area) = info.area_km2.filter(|_| show_area) {
                        div { "data-card-row": "",
                            dt { "Area" }
                            dd { "{format_number(area as f64)} km²" }
                        }
                    }
                    if show_coordinates {
                        div { "data-card-row": "",
                            dt { "Coords" }
                            dd { "{info.centroid_lat:.2}°, {info.centroid_lon:.2}°" }
                        }
                    }
                    if let Some(val) = info.metric_value.filter(|_| show_metric) {
                        div { "data-card-row": "",
                            dt { "Metric" }
                            dd { "{format_number(val)}" }
                        }
                    }
                    if show_custom_fields {
                        for (k, v) in info.custom_fields.iter() {
                            div { key: "cf-{k}", "data-card-row": "",
                                dt { "{k}" }
                                dd { "{v}" }
                            }
                        }
                    }
                }
            } else if let Some(click) = ocean_click {
                div { "data-card-header": "",
                    strong { "data-card-name": "", "🌊 Open Water" }
                    button {
                        r#type: "button",
                        "data-card-close": "",
                        "aria-label": "Close location details",
                        onclick: move |_| ctx.clear_selection(),
                        "×"
                    }
                }
                dl { "data-card-facts": "",
                    div { "data-card-row": "",
                        dt { "Coordinates" }
                        dd { "{click.lat:.2}°, {click.lon:.2}°" }
                    }
                    if let Some((near_name, near_km)) = click.nearest_country {
                        div { "data-card-row": "",
                            dt { "Nearest" }
                            dd { "{near_name} ({format_number(near_km)} km)" }
                        }
                    }
                }
            }
        }
    }
}

/// Headless composable map controls toolbar (`projection`, `theme`, `zoom`, `auto-rotate`, `reset`).
#[component]
pub fn Controls(
    #[props(default = true)] show_projection: bool,
    #[props(default = true)] show_theme: bool,
    #[props(default = true)] show_zoom: bool,
    #[props(default = true)] show_rotate: bool,
    #[props(default = true)] show_reset: bool,
    #[props(default)] class: String,
    /// Optional custom controls overriding the default toolbar buttons.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let mut ctx = use_world_map();
    if let Some(custom) = children {
        return rsx! {
            div {
                "data-world-map-controls": "",
                role: "toolbar",
                "aria-label": "World map controls",
                class: "{class}",
                {custom}
            }
        };
    }
    let is_flat = *ctx.projection.read() == MapProjection::Flat;
    let active_theme = *ctx.theme.read();
    let is_rot = *ctx.auto_rotate.read();
    let show_rotate_btn = show_rotate && cfg!(target_arch = "wasm32");

    rsx! {
        div {
            "data-world-map-controls": "",
            role: "toolbar",
            "aria-label": "World map controls",
            class: "{class}",
            if show_projection {
                button {
                    r#type: "button",
                    "data-map-control": "projection",
                    "aria-pressed": if !is_flat { "true" } else { "false" },
                    onclick: move |_| {
                        let next = if *ctx.projection.peek() == MapProjection::Globe {
                            MapProjection::Flat
                        } else {
                            MapProjection::Globe
                        };
                        ctx.set_projection(next);
                    },
                    if is_flat { "3D Globe" } else { "Flat Map" }
                }
            }
            if show_theme {
                button {
                    r#type: "button",
                    "data-map-control": "theme",
                    onclick: move |_| ctx.cycle_theme(),
                    "Theme: {active_theme.label()}"
                }
            }
            if show_rotate_btn {
                button {
                    r#type: "button",
                    "data-map-control": "auto-rotate",
                    "aria-pressed": if is_rot { "true" } else { "false" },
                    onclick: move |_| {
                        let next = !*ctx.auto_rotate.peek();
                        if next && *ctx.projection.peek() == MapProjection::Flat {
                            ctx.set_projection(MapProjection::Globe);
                        }
                        ctx.auto_rotate.set(next);
                    },
                    "Auto-rotate"
                }
            }
            if show_zoom {
                button {
                    r#type: "button",
                    "data-map-control": "zoom-in",
                    "aria-label": "Zoom in",
                    onclick: move |_| ctx.zoom_by(1.22),
                    "+"
                }
                button {
                    r#type: "button",
                    "data-map-control": "zoom-out",
                    "aria-label": "Zoom out",
                    onclick: move |_| ctx.zoom_by(0.82),
                    "−"
                }
            }
            if show_reset {
                button {
                    r#type: "button",
                    "data-map-control": "reset",
                    onclick: move |_| {
                        ctx.auto_rotate.set(false);
                        ctx.reset_view();
                    },
                    "Reset"
                }
            }
        }
    }
}

/// Headless legend displaying active choropleth scale bands (when `country_values` are provided)
/// or active continent theme swatches.
#[component]
pub fn Legend(
    #[props(default)] class: String,
    /// Optional custom legend content overriding the default swatches / choropleth scale.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let ctx = use_world_map();
    if let Some(custom) = children {
        return rsx! {
            div {
                "data-world-map-legend": "",
                role: "group",
                "aria-label": "Map theme legend",
                class: "{class}",
                {custom}
            }
        };
    }
    let scene = ctx.scene.read();
    if !scene.choropleth_breaks.is_empty() {
        let scale_label = scene.choropleth_scale.label();
        let scale_slug = scene.choropleth_scale.as_str();
        let count = scene.choropleth_breaks.len();
        return rsx! {
            div {
                "data-world-map-legend": "",
                "data-map-legend-scale": "{scale_slug}",
                role: "group",
                "aria-label": "Choropleth {scale_label} scale legend",
                class: "{class}",
                span { "data-map-legend-scale-label": "", "Scale ({scale_label}):" }
                for (idx, val) in scene.choropleth_breaks.iter().enumerate() {
                    {
                        let t = if count <= 1 {
                            1.0
                        } else {
                            idx as f64 / (count - 1) as f64
                        };
                        let opacity = format!("{:.2}", 0.36 + t * 0.60);
                        rsx! {
                            span { key: "ch-{idx}", "data-map-legend-item": "break-{idx}",
                                span {
                                    "data-map-legend-swatch": "",
                                    "aria-hidden": "true",
                                    style: "background:var(--dx-accent, #6366f1);opacity:{opacity};"
                                }
                                "{format_number(*val)}"
                            }
                        }
                    }
                }
            }
        };
    }

    let theme = *ctx.theme.read();
    let continents = [
        Continent::NorthAmerica,
        Continent::SouthAmerica,
        Continent::Europe,
        Continent::Africa,
        Continent::Asia,
        Continent::Oceania,
    ];

    rsx! {
        div {
            "data-world-map-legend": "",
            role: "group",
            "aria-label": "Map theme legend",
            class: "{class}",
            for (idx, cont) in continents.iter().enumerate() {
                span { key: "leg-{cont.slug()}", "data-map-legend-item": "{cont.slug()}",
                    span {
                        "data-map-legend-swatch": "",
                        "aria-hidden": "true",
                        style: "background:{theme.country_fill(*cont, idx)};"
                    }
                    "{cont.as_str()}"
                }
            }
        }
    }
}

/// Accessible tooltip displaying the hovered or focused country, marker, or route.
/// Uses `role="status"` + `aria-live="polite"` on keyboard focus (cursor = `None`) and
/// `role="tooltip"` during continuous pointer hover to avoid flooding screen readers.
#[component]
pub fn Tooltip(
    #[props(default)] mode: TooltipMode,
    #[props(default)] class: String,
    /// Optional custom tooltip content overriding the default pill.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let ctx = use_world_map();
    if mode == TooltipMode::Off {
        return rsx! {};
    }
    if let Some(custom) = children {
        return rsx! {
            div {
                class: "{class}",
                "data-world-map-tooltip": "",
                "data-mode": mode.as_str(),
                {custom}
            }
        };
    }
    let enabled = *ctx.show_country_on_hover.read();
    let hovered = if enabled {
        ctx.hovered_region.read().clone()
    } else {
        None
    };
    let cursor = *ctx.hover_client.read();
    let is_active = hovered.is_some();
    let announce_live = is_active && cursor.is_none();
    let sr_announcement = if announce_live {
        hovered.clone().unwrap_or_default()
    } else {
        String::new()
    };
    let role_attr = is_active.then_some("tooltip");

    let style = if !is_active {
        "display:none;pointer-events:none;".to_string()
    } else if mode == TooltipMode::Cursor
        && let Some((cx, cy)) = cursor
    {
        format!(
            "display:block;position:fixed;left:0;top:0;right:auto;transform:translate3d(clamp(10px, {:.1}px, calc(100vw - 240px)), clamp(12px, {:.1}px, calc(100vh - 64px)), 0);will-change:transform;pointer-events:none;z-index:40;",
            cx + 14.0,
            cy - 34.0
        )
    } else {
        "display:block;position:absolute;left:auto;right:12px;top:48px;pointer-events:none;z-index:40;"
            .to_string()
    };

    rsx! {
        div {
            role: "status",
            "aria-live": "polite",
            "aria-atomic": "true",
            "data-world-map-sr-live": "",
            style: "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;",
            "{sr_announcement}"
        }
        div {
            role: role_attr,
            "aria-hidden": if !is_active { Some("true") } else { None },
            class: "{class}",
            "data-world-map-tooltip": "",
            "data-mode": mode.as_str(),
            "data-active": if is_active { "true" } else { "false" },
            style: "{style}",
            if let Some(ref region) = hovered {
                "{region}"
            }
        }
    }
}
