//! Isolated 1-path selection overlay + pin-style callout for `world_map::Canvas` so clicking
//! any country highlights it and displays an anchored callout without re-diffing the base layer.

use std::rc::Rc;

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::project_point;
use dioxus::prelude::*;

use super::context::use_world_map;

#[component]
pub(crate) fn WorldMapSelectionOverlay(show_callout: bool) -> Element {
    let ctx = use_world_map();
    let selected = ctx.selected_country.read().clone();
    let Some(name) = selected else {
        return rsx! {};
    };
    let scene = Rc::clone(&ctx.scene.read());
    let Some(country) = scene.countries.iter().find(|c| c.name == name) else {
        return rsx! {};
    };

    let already_pinned = ctx
        .pinned_callouts
        .read()
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(country.name));

    let callout_geom = if show_callout && !already_pinned {
        ctx.country_info(country.name).and_then(|info| {
            let pt = project_point(
                info.centroid_lon,
                info.centroid_lat,
                scene.projection,
                *ctx.camera.read(),
                scene.width,
                scene.height,
            );
            if !pt.visible {
                return None;
            }
            let title = format!("{} {} ({})", info.flag, info.name, info.iso2);
            let sub = match info.metric_value {
                Some(v) => format!("{} · {}", info.capital, format_number(v)),
                None => format!("{} · {}", info.capital, info.utc_offset),
            };
            let max_chars = title.chars().count().max(sub.chars().count());
            let box_w = ((max_chars as f64) * 5.9 + 20.0).clamp(112.0, 210.0);
            let box_h = 34.0;
            let on_right = pt.x < scene.width * 0.62;
            let tx = (if on_right {
                pt.x + 28.0
            } else {
                pt.x - box_w - 28.0
            })
            .clamp(8.0, (scene.width - box_w - 8.0).max(8.0));
            let ty = (pt.y - 36.0).clamp(8.0, (scene.height - box_h - 8.0).max(8.0));
            let bx = if on_right { tx } else { tx + box_w };
            let by = ty + box_h * 0.5;
            Some((
                info.iso2, pt.x, pt.y, bx, by, tx, ty, box_w, box_h, title, sub,
            ))
        })
    } else {
        None
    };

    rsx! {
        g { "data-world-map-selection": "", style: "pointer-events:none;",
            path {
                "data-part": "selected-country",
                "data-country": "{country.name}",
                "data-selected": "true",
                d: "{country.d}",
                fill: "var(--dx-accent, #6366f1)",
                fill_opacity: "0.92",
                stroke: "#ffffff",
                stroke_width: "1.4",
            }
            if let Some((iso2, px, py, bx, by, tx, ty, box_w, box_h, title, sub)) = callout_geom {
                g {
                    "data-world-map-callout": "{iso2}",
                    "data-world-map-selection-callout": "{iso2}",
                    line {
                        x1: "{px}",
                        y1: "{py}",
                        x2: "{bx}",
                        y2: "{by}",
                        stroke: "var(--dx-accent, #6366f1)",
                        stroke_width: "1.4",
                        stroke_dasharray: "3 2",
                    }
                    circle {
                        cx: "{px}",
                        cy: "{py}",
                        r: "4.2",
                        fill: "var(--dx-accent, #6366f1)",
                        stroke: "#ffffff",
                        stroke_width: "1.4",
                    }
                    rect {
                        x: "{tx}",
                        y: "{ty}",
                        width: "{box_w}",
                        height: "{box_h}",
                        rx: "7",
                        fill: "var(--dx-chart-surface, #111114)",
                        stroke: "var(--dx-accent, #6366f1)",
                        stroke_width: "1.2",
                    }
                    text {
                        x: "{tx + 8.0}",
                        y: "{ty + 13.5}",
                        fill: "currentColor",
                        font_size: "10",
                        font_weight: "600",
                        "{title}"
                    }
                    text {
                        x: "{tx + 8.0}",
                        y: "{ty + 26.0}",
                        fill: "currentColor",
                        fill_opacity: "0.78",
                        font_size: "9",
                        font_weight: "500",
                        "{sub}"
                    }
                }
            }
        }
    }
}
