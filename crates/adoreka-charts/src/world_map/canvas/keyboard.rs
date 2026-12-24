//! Keyboard navigation handler for `world_map::Canvas` (`+`/`-` zoom, pinned-callout
//! stepping with Enter/Space selection, camera arrow panning, `Home` reset, `Escape` clear).

use adoreka_charts_core::world_map::iso2_to_flag;
use dioxus::prelude::*;

use super::super::context::{HoveredMapTarget, WorldMapContext};

pub(super) fn handle_map_keydown(
    evt: KeyboardEvent,
    mut ctx: WorldMapContext,
    mut active_pin_idx: Signal<Option<usize>>,
) {
    // Global zoom shortcuts (`+`, `=`, `-`) work with or without pinned callouts.
    match evt.key() {
        Key::Character(ref s) if s == "+" || s == "=" => {
            evt.prevent_default();
            ctx.zoom_by(1.22);
            return;
        }
        Key::Character(ref s) if s == "-" || s == "_" => {
            evt.prevent_default();
            ctx.zoom_by(0.82);
            return;
        }
        _ => {}
    }

    let list = ctx.pinned_callouts.peek().clone();
    if !list.is_empty() {
        let cur = *active_pin_idx.peek();
        let next = match evt.key() {
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => {
                evt.prevent_default();
                Some(cur.map(|i| (i + 1) % list.len()).unwrap_or(0))
            }
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => {
                evt.prevent_default();
                Some(match cur {
                    Some(0) | None => list.len() - 1,
                    Some(i) => i.min(list.len()).saturating_sub(1),
                })
            }
            Key::Named(NamedKey::Home) => {
                evt.prevent_default();
                Some(0)
            }
            Key::Named(NamedKey::End) => {
                evt.prevent_default();
                Some(list.len() - 1)
            }
            Key::Named(NamedKey::Enter) => {
                if let Some(idx) = cur
                    && let Some(c) = list.get(idx)
                {
                    evt.prevent_default();
                    ctx.select_country(c.name.clone());
                    ctx.focus_country(c.lon, c.lat);
                }
                return;
            }
            Key::Character(ref s) if s == " " => {
                if let Some(idx) = cur
                    && let Some(c) = list.get(idx)
                {
                    evt.prevent_default();
                    ctx.select_country(c.name.clone());
                    ctx.focus_country(c.lon, c.lat);
                }
                return;
            }
            Key::Named(NamedKey::Escape) => {
                let has_state = ctx.hovered_region.peek().is_some()
                    || ctx.selected_country.peek().is_some()
                    || ctx.selected_marker.peek().is_some();
                if has_state {
                    evt.prevent_default();
                    active_pin_idx.set(None);
                    ctx.clear_hover();
                    ctx.clear_selection();
                }
                return;
            }
            _ => return,
        };
        if let Some(idx) = next {
            let Some(c) = list.get(idx) else {
                return;
            };
            active_pin_idx.set(Some(idx));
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
        return;
    }

    let mut cam = *ctx.camera.peek();
    match evt.key() {
        Key::Named(NamedKey::ArrowLeft) => {
            evt.prevent_default();
            ctx.cancel_fly_to();
            cam.lon = (cam.lon - 12.0 + 180.0).rem_euclid(360.0) - 180.0;
            ctx.set_camera(cam);
        }
        Key::Named(NamedKey::ArrowRight) => {
            evt.prevent_default();
            ctx.cancel_fly_to();
            cam.lon = (cam.lon + 12.0 + 180.0).rem_euclid(360.0) - 180.0;
            ctx.set_camera(cam);
        }
        Key::Named(NamedKey::ArrowUp) => {
            evt.prevent_default();
            ctx.cancel_fly_to();
            cam.lat = (cam.lat + 8.0).clamp(-75.0, 75.0);
            ctx.set_camera(cam);
        }
        Key::Named(NamedKey::ArrowDown) => {
            evt.prevent_default();
            ctx.cancel_fly_to();
            cam.lat = (cam.lat - 8.0).clamp(-75.0, 75.0);
            ctx.set_camera(cam);
        }
        Key::Named(NamedKey::Home) => {
            evt.prevent_default();
            ctx.reset_view();
        }
        Key::Named(NamedKey::Escape) => {
            let has_state = ctx.hovered_region.peek().is_some()
                || ctx.selected_country.peek().is_some()
                || ctx.selected_marker.peek().is_some();
            if has_state {
                evt.prevent_default();
                ctx.clear_hover();
                ctx.clear_selection();
            }
        }
        _ => {}
    }
}
