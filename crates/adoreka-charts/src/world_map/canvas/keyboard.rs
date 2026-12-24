//! Keyboard navigation handler for `world_map::Canvas`:
//! - `+`/`=` and `-`/`_`: zoom in/out
//! - `Shift + Arrow`: pan camera longitude/latitude (`Shift + Home` resets view)
//! - `Arrow` / `Home` / `End`: step pinned callouts (when present) or all visible countries
//! - `Enter` / `Space`: select and focus the active callout or country
//! - `Escape`: clear hover and selection state

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::iso2_to_flag;
use dioxus::prelude::*;

use super::super::context::{HoveredMapTarget, WorldMapContext};

fn step_index(cur: Option<usize>, len: usize, key: &Key) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match key {
        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => {
            Some(cur.map(|i| (i + 1) % len).unwrap_or(0))
        }
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => Some(match cur {
            Some(0) | None => len - 1,
            Some(i) => i.min(len).saturating_sub(1),
        }),
        Key::Named(NamedKey::Home) => Some(0),
        Key::Named(NamedKey::End) => Some(len - 1),
        _ => None,
    }
}

fn is_activate_key(key: &Key) -> bool {
    matches!(key, Key::Named(NamedKey::Enter)) || matches!(key, Key::Character(s) if s == " ")
}

pub(super) fn handle_map_keydown(
    evt: KeyboardEvent,
    mut ctx: WorldMapContext,
    mut active_idx: Signal<Option<usize>>,
) {
    let key = evt.key();

    // Global zoom shortcuts (`+`, `=`, `-`, `_`).
    match &key {
        Key::Character(s) if s == "+" || s == "=" => {
            evt.prevent_default();
            ctx.zoom_by(1.22);
            return;
        }
        Key::Character(s) if s == "-" || s == "_" => {
            evt.prevent_default();
            ctx.zoom_by(0.82);
            return;
        }
        Key::Named(NamedKey::Escape) => {
            let has_state = ctx.hovered_region.peek().is_some()
                || ctx.selected_country.peek().is_some()
                || ctx.selected_marker.peek().is_some();
            if has_state {
                evt.prevent_default();
                active_idx.set(None);
                ctx.clear_hover();
                ctx.clear_selection();
            }
            return;
        }
        _ => {}
    }

    // Shift + Arrow pans the camera (and Shift + Home resets view) even when pins/countries exist.
    if evt.modifiers().shift() {
        let mut cam = *ctx.camera.peek();
        match key {
            Key::Named(NamedKey::ArrowLeft) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lon = (cam.lon - 12.0 + 180.0).rem_euclid(360.0) - 180.0;
                ctx.set_camera(cam);
                return;
            }
            Key::Named(NamedKey::ArrowRight) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lon = (cam.lon + 12.0 + 180.0).rem_euclid(360.0) - 180.0;
                ctx.set_camera(cam);
                return;
            }
            Key::Named(NamedKey::ArrowUp) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lat = (cam.lat + 8.0).clamp(-75.0, 75.0);
                ctx.set_camera(cam);
                return;
            }
            Key::Named(NamedKey::ArrowDown) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lat = (cam.lat - 8.0).clamp(-75.0, 75.0);
                ctx.set_camera(cam);
                return;
            }
            Key::Named(NamedKey::Home) => {
                evt.prevent_default();
                ctx.reset_view();
                return;
            }
            _ => {}
        }
    }

    // When pinned callouts are present, step through them first.
    let pins = ctx.pinned_callouts.peek().clone();
    if !pins.is_empty() {
        let cur = *active_idx.peek();
        if is_activate_key(&key) {
            if let Some(idx) = cur
                && let Some(c) = pins.get(idx)
            {
                evt.prevent_default();
                ctx.select_country(c.name.clone());
                ctx.focus_country(c.lon, c.lat);
            }
            return;
        }
        if let Some(idx) = step_index(cur, pins.len(), &key) {
            evt.prevent_default();
            if let Some(c) = pins.get(idx) {
                active_idx.set(Some(idx));
                let lbl = format!(
                    "{} {} ({}) — {}",
                    iso2_to_flag(&c.code),
                    c.name,
                    c.code,
                    c.primary_metric
                );
                ctx.set_hovered(
                    Some(HoveredMapTarget::Callout {
                        name: c.name.clone(),
                        code: c.code.clone(),
                        primary_metric: c.primary_metric.clone(),
                    }),
                    Some(lbl),
                    None,
                );
            }
        }
        return;
    }

    // Otherwise step through all countries in the active scene in deterministic name order,
    // announcing each via the polite ARIA status region and selecting on Enter/Space.
    let sc = ctx.scene.peek();
    let mut countries: Vec<(&'static str, &'static str, Option<f64>)> = sc
        .countries
        .iter()
        .map(|c| (c.name, c.iso2, c.value))
        .collect();
    drop(sc);
    if countries.is_empty() {
        return;
    }
    countries.sort_unstable_by(|a, b| a.0.cmp(b.0));

    let cur = *active_idx.peek();
    if is_activate_key(&key) {
        if let Some(idx) = cur
            && let Some(&(name, _, _)) = countries.get(idx)
        {
            evt.prevent_default();
            ctx.selected_marker.set(None);
            ctx.select_country(name);
            if let Some(info) = ctx.country_info_peek(name) {
                ctx.focus_country(info.centroid_lon, info.centroid_lat);
            }
        }
        return;
    }

    if let Some(idx) = step_index(cur, countries.len(), &key) {
        evt.prevent_default();
        if let Some(&(name, iso2, value)) = countries.get(idx) {
            active_idx.set(Some(idx));
            let flag = iso2_to_flag(iso2);
            let lbl = match value {
                Some(v) => format!("{flag} {name} — {}", format_number(v)),
                None => format!("{flag} {name}"),
            };
            ctx.set_hovered(
                Some(HoveredMapTarget::Country {
                    name: name.to_string(),
                    iso2: iso2.to_string(),
                    value,
                }),
                Some(lbl),
                None,
            );
        }
    }
}
