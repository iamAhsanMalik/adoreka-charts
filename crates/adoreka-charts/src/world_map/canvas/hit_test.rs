//! Delegated SVG viewBox hit-testing for proportional markers and route endpoints.

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::{MarkerStatus, ProjectedMarker, ProjectedRoute};

/// Delegated hit-test for proportional markers in SVG viewBox coordinates.
/// Returns the closest visible marker within `radius + 4px` (preferring topmost on ties).
pub(super) fn hit_test_marker(
    vx: f64,
    vy: f64,
    markers: &[ProjectedMarker],
) -> Option<&ProjectedMarker> {
    if !vx.is_finite() || !vy.is_finite() {
        return None;
    }
    let mut best: Option<(&ProjectedMarker, f64)> = None;
    for m in markers.iter() {
        let hit_r = m.radius + 4.0;
        let dx = vx - m.x;
        let dy = vy - m.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= hit_r * hit_r && best.is_none_or(|(_, b_sq)| dist_sq <= b_sq) {
            best = Some((m, dist_sq));
        }
    }
    best.map(|(m, _)| m)
}

/// Checks if a point in SVG viewBox coordinates is near a visible route endpoint.
pub(super) fn hit_test_route_endpoint(
    vx: f64,
    vy: f64,
    routes: &[ProjectedRoute],
) -> Option<&ProjectedRoute> {
    if !vx.is_finite() || !vy.is_finite() {
        return None;
    }
    const HIT_R_SQ: f64 = 64.0; // 8px radius
    for r in routes {
        if r.start.visible {
            let dx = vx - r.start.x;
            let dy = vy - r.start.y;
            if dx * dx + dy * dy <= HIT_R_SQ {
                return Some(r);
            }
        }
        if r.end.visible {
            let dx = vx - r.end.x;
            let dy = vy - r.end.y;
            if dx * dx + dy * dy <= HIT_R_SQ {
                return Some(r);
            }
        }
    }
    None
}

pub(super) fn format_marker_hover_label(m: &ProjectedMarker) -> String {
    let base = match m.value {
        Some(v) => format!("{} — {}", m.label, format_number(v)),
        None => m.label.clone(),
    };
    match m.status {
        Some(s) if s != MarkerStatus::Normal => format!("{base} ({})", s.as_str()),
        _ => base,
    }
}
