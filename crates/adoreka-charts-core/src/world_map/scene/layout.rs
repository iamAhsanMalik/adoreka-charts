//! Collision-avoiding layout for pinned country callouts and zoom-aware progressive country labels.

use crate::world_map::meta::country_meta_by_geom_index;
use crate::world_map::projection::{MapCamera, MapProjection, ProjectionFrame, project_point};

use super::{
    CountryLabelConfig, PinnedCountryCallout, PlacedCallout, PlacedCountryLabel, ProjectedCountry,
};

/// Computes collision-avoiding leader-line callout placement for pinned countries.
pub fn layout_callouts(
    pinned: &[PinnedCountryCallout],
    proj: MapProjection,
    cam: MapCamera,
    w: f64,
    h: f64,
) -> Vec<PlacedCallout> {
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let base_box_w = (w * 0.16).clamp(112.0, 148.0).min((w - 16.0).max(40.0));
    let max_box_w = (w * 0.28).max(base_box_w).min((w - 16.0).max(40.0));
    let mut left_side = Vec::new();
    let mut right_side = Vec::new();

    for item in pinned {
        let p = project_point(item.lon, item.lat, proj, cam, w, h);
        if !p.visible {
            continue;
        }
        let title_chars = item.name.chars().count() + item.code.chars().count() + 3;
        let primary_chars = item.primary_metric.chars().count();
        let secondary_chars = item
            .secondary_metric
            .as_ref()
            .map_or(0, |s| s.chars().count());
        let needed_w = (title_chars as f64 * 6.4 + 26.0)
            .max(primary_chars as f64 * 6.2 + 20.0)
            .max(secondary_chars as f64 * 5.8 + 20.0);
        let box_w = needed_w.clamp(base_box_w, max_box_w);
        let box_h = if item.secondary_metric.is_some() {
            42.0
        } else {
            30.0
        };
        let prefer_right = p.x >= w * 0.5;
        let can_right = p.x + 42.0 + box_w <= w - 8.0;
        let can_left = p.x - 42.0 - box_w >= 8.0;
        let on_right = if prefer_right {
            can_right || !can_left
        } else {
            !can_left && can_right
        };
        let bx = if on_right {
            (p.x + 56.0).min((w - box_w - 8.0).max(8.0))
        } else {
            (p.x - 56.0).max(box_w + 8.0)
        };
        let tx = if on_right { bx } else { (bx - box_w).max(8.0) };
        let max_y = (h - box_h * 0.5 - 8.0).max(box_h * 0.5 + 8.0);
        let by = p.y.clamp(box_h * 0.5 + 8.0, max_y);
        let placed = PlacedCallout {
            code: item.code.clone(),
            name: item.name.clone(),
            primary_metric: item.primary_metric.clone(),
            secondary_metric: item.secondary_metric.clone(),
            color: item.color.clone().unwrap_or_else(|| "#818cf8".to_string()),
            px: p.x,
            py: p.y,
            bx,
            by,
            tx,
            ty: by - box_h * 0.5,
            box_w,
            box_h,
        };
        if on_right {
            right_side.push(placed);
        } else {
            left_side.push(placed);
        }
    }

    let relax = |side: &mut Vec<PlacedCallout>| {
        side.sort_by(|a, b| a.by.total_cmp(&b.by));
        let gap = 10.0;
        for i in 1..side.len() {
            let min_by = side[i - 1].by + (side[i - 1].box_h + side[i].box_h) * 0.5 + gap;
            if side[i].by < min_by {
                side[i].by = min_by;
            }
        }
        if let Some(last) = side.last() {
            let max_bottom = h - 8.0;
            let overflow = (last.by + last.box_h * 0.5) - max_bottom;
            if overflow > 0.0 {
                for item in side.iter_mut() {
                    item.by -= overflow;
                }
                let mut cur_min = 8.0_f64;
                for item in side.iter_mut() {
                    let floor = cur_min + item.box_h * 0.5;
                    if item.by < floor {
                        item.by = floor;
                    }
                    cur_min = item.by + item.box_h * 0.5 + gap;
                }
            }
        }
        for item in side.iter_mut() {
            item.ty = item.by - item.box_h * 0.5;
        }
    };

    relax(&mut left_side);
    relax(&mut right_side);
    left_side.extend(right_side);
    left_side
}

/// Compact display name for on-map country labels so long official titles stay readable.
fn short_country_label(name: &'static str) -> &'static str {
    match name {
        "United States of America" => "United States",
        "United Kingdom" => "UK",
        "United Arab Emirates" => "UAE",
        "Dem. Rep. Congo" => "DR Congo",
        "Central African Republic" => "CAR",
        "Bosnia and Herzegovina" => "Bosnia",
        "Dominican Republic" => "Dominican Rep.",
        "Papua New Guinea" => "Papua NG",
        "South Africa" => "South Africa",
        "Saudi Arabia" => "Saudi Arabia",
        "New Zealand" => "New Zealand",
        _ => name,
    }
}

/// Projects and lays out zoom-aware, collision-free country labels for visible countries.
pub(super) fn layout_country_labels(
    countries: &[ProjectedCountry],
    callouts: &[PlacedCallout],
    frame: &ProjectionFrame,
    config: CountryLabelConfig,
) -> Vec<PlacedCountryLabel> {
    if config.max_labels == 0 || !frame.valid {
        return Vec::new();
    }
    let zoom = frame.zoom;
    let w = frame.width;
    let h = frame.height;
    let limb_r2 = (frame.r * 0.90).powi(2);

    // Gather eligible candidates with area priority so major countries win collisions.
    let mut candidates: Vec<(&ProjectedCountry, u32, u8)> = Vec::new();
    for c in countries {
        if !c.centroid_visible {
            continue;
        }
        if c.centroid_x < 18.0
            || c.centroid_x > w - 18.0
            || c.centroid_y < 14.0
            || c.centroid_y > h - 14.0
        {
            continue;
        }
        if frame.projection == MapProjection::Globe {
            let dx = c.centroid_x - frame.cx;
            let dy = c.centroid_y - frame.cy;
            if dx * dx + dy * dy > limb_r2 {
                continue;
            }
        }
        let area = country_meta_by_geom_index(c.index)
            .map(|m| m.area_km2)
            .unwrap_or(0);
        let tier = if area >= 1_200_000 {
            1
        } else if area >= 250_000 {
            2
        } else {
            3
        };
        let min_zoom = match tier {
            1 => config.major_min_zoom,
            2 => config.medium_min_zoom,
            _ => config.small_min_zoom,
        };
        if zoom + 1e-6 < min_zoom {
            continue;
        }
        candidates.push((c, area, tier));
    }

    candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.name.cmp(b.0.name)));

    // Seed occupied AABBs with pinned callout boxes so country labels never collide with them.
    let mut occupied: Vec<(f64, f64, f64, f64)> = callouts
        .iter()
        .map(|co| {
            (
                co.tx - 4.0,
                co.ty - 4.0,
                co.tx + co.box_w + 4.0,
                co.ty + co.box_h + 4.0,
            )
        })
        .collect();
    let mut placed = Vec::with_capacity(config.max_labels.min(candidates.len()));

    for (c, _, tier) in candidates {
        if placed.len() >= config.max_labels {
            break;
        }
        let display = short_country_label(c.name);
        let half_w = (display.chars().count() as f64 * 5.6 + 8.0) * 0.5;
        let half_h = 7.0;
        let x0 = c.centroid_x - half_w;
        let y0 = c.centroid_y - half_h;
        let x1 = c.centroid_x + half_w;
        let y1 = c.centroid_y + half_h;
        if x0 < 4.0 || x1 > w - 4.0 || y0 < 4.0 || y1 > h - 4.0 {
            continue;
        }
        let overlaps = occupied
            .iter()
            .any(|&(ox0, oy0, ox1, oy1)| x0 < ox1 && x1 > ox0 && y0 < oy1 && y1 > oy0);
        if overlaps {
            continue;
        }
        occupied.push((x0, y0, x1, y1));
        placed.push(PlacedCountryLabel {
            name: c.name,
            display_name: display,
            iso2: c.iso2,
            x: c.centroid_x,
            y: c.centroid_y,
            tier,
        });
    }

    placed
}
