use super::*;
use crate::world_map::geodesy::{
    GeoLocation, distance_miles, distance_nautical_miles, nearest_country,
};
use crate::world_map::meta::{
    country_center, country_meta, country_names, port_presets, resolve_country_info,
};
use crate::world_map::projection::unproject_point;
use crate::world_map::{Continent, project_point};

/// Parses each `M`/`L` vertex in an SVG path split by `Z` subpaths and asserts every
/// subpath is explicitly closed with `Z` and has no horizontal jump exceeding `max_jump`.
fn assert_closed_subpaths_no_jump(path: &str, max_jump: f64, label: &str) {
    assert!(!path.contains("NaN") && !path.contains("inf"), "{label}");
    assert!(path.contains('Z'), "{label}: missing closing Z");

    let mut cur_x: Option<f64> = None;
    let mut subpath_has_move = false;
    let tokens: Vec<&str> = path.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i];
        if let Some(rest) = tok.strip_prefix('M') {
            let x: f64 = rest
                .parse()
                .unwrap_or_else(|_| panic!("{label}: bad M x '{tok}'"));
            cur_x = Some(x);
            subpath_has_move = true;
            i += 2; // skip y
        } else if let Some(rest) = tok.strip_prefix('L') {
            let x: f64 = rest
                .parse()
                .unwrap_or_else(|_| panic!("{label}: bad L x '{tok}'"));
            if let Some(prev) = cur_x {
                assert!(
                    (x - prev).abs() <= max_jump,
                    "{label}: horizontal jump {} -> {} exceeds {max_jump}",
                    prev,
                    x
                );
            }
            cur_x = Some(x);
            i += 2; // skip y
        } else if tok == "Z" {
            assert!(subpath_has_move, "{label}: Z without M");
            cur_x = None;
            subpath_has_move = false;
            i += 1;
        } else {
            i += 1;
        }
    }
    assert!(
        !subpath_has_move,
        "{label}: unclosed subpath missing trailing Z"
    );
}

#[test]
fn project_and_unproject_round_trip() {
    let cam = MapCamera {
        lon: 68.0,
        lat: 20.0,
        zoom: 1.0,
    };
    for proj in [MapProjection::Flat, MapProjection::Globe] {
        let p = project_point(101.6869, 3.139, proj, cam, 880.0, 410.0);
        assert!(p.visible);
        let (lon, lat) = unproject_point(p.x, p.y, proj, cam, 880.0, 410.0).unwrap();
        assert!((lon - 101.6869).abs() < 1e-4, "{proj:?} lon={lon}");
        assert!((lat - 3.139).abs() < 1e-4, "{proj:?} lat={lat}");
    }
    assert!(unproject_point(2.0, 2.0, MapProjection::Globe, cam, 880.0, 410.0).is_none());
}

#[test]
fn unproject_point_rejects_nan_and_inf_camera() {
    for bad_cam in [
        MapCamera {
            lon: f64::NAN,
            lat: 20.0,
            zoom: 1.0,
        },
        MapCamera {
            lon: 68.0,
            lat: f64::INFINITY,
            zoom: 1.0,
        },
        MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: f64::NAN,
        },
        MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: f64::INFINITY,
        },
    ] {
        for proj in [MapProjection::Flat, MapProjection::Globe] {
            assert!(unproject_point(440.0, 205.0, proj, bad_cam, 880.0, 410.0).is_none());
        }
    }
    let cam = MapCamera::default();
    assert!(
        unproject_point(440.0, 205.0, MapProjection::Flat, cam, f64::INFINITY, 410.0).is_none()
    );
    assert!(unproject_point(440.0, 205.0, MapProjection::Globe, cam, 880.0, f64::NAN).is_none());
}

#[test]
fn case_insensitive_alias_lookup_and_dataset_contract() {
    assert_eq!(COUNTRIES.len(), 177);
    assert!(country_center("Malaysia").is_some());
    assert!(country_center("Pakistan").is_some());
    assert!(country_center("India").is_some());
    assert!(country_center("United States of America").is_some());
    assert!(country_center("united states").is_some());
    assert_eq!(country_names().len(), 177);
    assert!(!port_presets().is_empty());

    let m = country_meta("united states").expect("case-insensitive alias");
    assert_eq!(m.iso2, "US");
    let info = resolve_country_info("United States", Some(10.0), Vec::new())
        .expect("resolve_country_info must accept alias");
    assert_eq!(info.iso2, "US");
    assert_eq!(info.name, "United States of America");
}

#[test]
fn nearest_country_matches_interior_points_of_large_countries() {
    let (us, us_km) = nearest_country(-98.5, 39.8).expect("US interior");
    assert_eq!(us, "United States of America");
    assert_eq!(us_km, 0.0);

    let (au, au_km) = nearest_country(134.0, -25.0).expect("Australia interior");
    assert_eq!(au, "Australia");
    assert_eq!(au_km, 0.0);

    let (br, br_km) = nearest_country(-51.9, -10.5).expect("Brazil interior");
    assert_eq!(br, "Brazil");
    assert_eq!(br_km, 0.0);

    assert!(nearest_country(f64::NAN, 0.0).is_none());
    assert!(nearest_country(0.0, f64::INFINITY).is_none());
}

#[test]
fn flat_default_camera_splits_antimeridian_without_open_or_torn_paths() {
    let cam = MapCamera {
        lon: 68.0,
        lat: 20.0,
        zoom: 1.0,
    };
    let w = 880.0;
    let h = 410.0;
    let scene = build_world_map_scene(MapProjection::Flat, cam, w, h, &HashMap::new(), &[], &[]);
    let max_jump = w * 0.6;
    for name in ["United States of America", "Canada", "Mexico"] {
        let country = scene
            .countries
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_closed_subpaths_no_jump(&country.d, max_jump, name);
    }
}

#[test]
fn globe_projection_emits_finite_closed_paths_and_horizon_arcs() {
    let cam = MapCamera {
        lon: 68.0,
        lat: 20.0,
        zoom: 1.0,
    };
    let scene = build_world_map_scene(
        MapProjection::Globe,
        cam,
        880.0,
        410.0,
        &HashMap::new(),
        &[],
        &[],
    );
    assert!(scene.countries.len() > 60);
    let mut saw_horizon_arc = false;
    for c in &scene.countries {
        assert!(!c.d.contains("NaN") && !c.d.contains("inf"));
        assert!(c.d.contains('Z'));
        if c.d.contains('A') {
            saw_horizon_arc = true;
        }
    }
    assert!(
        saw_horizon_arc,
        "expected at least one limb-clipped country to emit a circular SVG arc"
    );
}

#[test]
fn geodesy_haversine_bearing_compass_and_transit() {
    let km = distance_km(101.3928, 3.0005, -0.1276, 51.5072);
    assert!(km > 10_000.0 && km < 11_000.0);
    let nm = distance_nautical_miles(101.3928, 3.0005, -0.1276, 51.5072);
    let mi = distance_miles(101.3928, 3.0005, -0.1276, 51.5072);
    assert!((nm - km / 1.852).abs() < 1e-6);
    assert!((mi - km / 1.609344).abs() < 1e-6);

    let north = initial_bearing_deg(0.0, 0.0, 0.0, 45.0);
    assert!((north - 0.0).abs() < 1e-6);
    assert_eq!(compass_direction(north), "N");

    let east = initial_bearing_deg(0.0, 0.0, 45.0, 0.0);
    assert!((east - 90.0).abs() < 1e-6);
    assert_eq!(compass_direction(east), "E");

    let sea = estimated_transit_hours(km, RouteMode::Sea);
    let air = estimated_transit_hours(km, RouteMode::Air);
    let exp = estimated_transit_hours(km, RouteMode::Express);
    assert!(sea > air && air > exp && exp > 0.0);

    assert!(great_circle_arc(f64::NAN, 0.0, 10.0, 10.0, 10).is_empty());
    assert!(great_circle_arc(0.0, 0.0, 10.0, f64::INFINITY, 10).is_empty());
    assert_eq!(estimated_transit_hours(f64::NAN, RouteMode::Air), 0.0);
    assert!(distance_km(f64::NAN, 0.0, 1.0, 1.0).is_nan());
    assert!(initial_bearing_deg(0.0, f64::INFINITY, 1.0, 1.0).is_nan());
}

#[test]
fn hemisphere_backface_culling_and_zoom_clamp() {
    let cam = MapCamera {
        lon: 101.9,
        lat: 4.2,
        zoom: -5.0,
    };
    let kl = project_point(101.9, 4.2, MapProjection::Globe, cam, 800.0, 400.0);
    let antipode = project_point(-78.1, -4.2, MapProjection::Globe, cam, 800.0, 400.0);
    assert!(kl.visible);
    assert!(!antipode.visible);
}

#[test]
fn flat_antimeridian_wrap_and_nan_guards() {
    let cam = MapCamera {
        lon: 170.0,
        lat: 0.0,
        zoom: 1.0,
    };
    let a = project_point(179.0, 0.0, MapProjection::Flat, cam, 720.0, 360.0);
    let b = project_point(-179.0, 0.0, MapProjection::Flat, cam, 720.0, 360.0);
    assert!(a.visible && b.visible);
    assert!((b.x - a.x - 4.0).abs() < 0.01);
    let bad = project_point(f64::NAN, 0.0, MapProjection::Globe, cam, f64::NAN, 360.0);
    assert!(!bad.visible && bad.x.is_finite() && bad.y.is_finite());
}

#[test]
fn antipodal_slerp_stays_on_unit_sphere() {
    let arc = great_circle_arc(0.0, 0.0, 180.0, 0.0, 4);
    assert_eq!(arc.len(), 5);
    for &(lon, lat) in &arc {
        assert!(lon.is_finite() && lat.is_finite());
    }
    assert!(great_circle_arc(0.0, 0.0, 10.0, 10.0, 0).is_empty());
}

#[test]
fn build_world_map_scene_choropleth_routes_and_callouts() {
    let mut values = HashMap::new();
    values.insert("Malaysia".to_string(), 482_000.0);
    values.insert("United States".to_string(), 1_240_000.0);

    let routes = vec![
        MapRoute::new(
            "kl-rtm",
            GeoLocation::new("Port Klang", 101.3928, 3.0005),
            GeoLocation::new("Rotterdam", 4.4777, 51.9244),
        )
        .with_mode(RouteMode::Sea)
        .with_label("KL → Rotterdam"),
    ];
    let pinned = vec![PinnedCountryCallout {
        name: "United States".into(),
        code: "US".into(),
        lon: -95.7129,
        lat: 37.0902,
        primary_metric: "$1.24M".into(),
        secondary_metric: Some("+11.7%".into()),
        color: Some("#38bdf8".into()),
    }];

    let cam = MapCamera {
        lon: 5.0,
        lat: 12.0,
        zoom: 1.0,
    };
    let scene = build_world_map_scene(
        MapProjection::Flat,
        cam,
        880.0,
        410.0,
        &values,
        &routes,
        &pinned,
    );
    assert_eq!(scene.countries.len(), 177);
    let us = scene
        .countries
        .iter()
        .find(|c| c.name == "United States of America")
        .unwrap();
    assert_eq!(us.iso2, "US");
    assert_eq!(us.continent, Continent::NorthAmerica);
    assert!((us.intensity - 1.0).abs() < 1e-6);
    let my = scene
        .countries
        .iter()
        .find(|c| c.name == "Malaysia")
        .unwrap();
    assert_eq!(my.iso2, "MY");
    assert!(my.intensity > 0.3 && my.intensity < 0.5);
    assert_eq!(scene.routes.len(), 1);
    assert!(scene.routes[0].distance_km > 9_500.0);
    assert_eq!(scene.callouts.len(), 1);
    let c = &scene.callouts[0];
    assert!(c.tx >= 8.0);
    assert!(c.tx + c.box_w <= c.px - 40.0 || c.tx >= c.px + 40.0);

    // Non-finite dimensions clamp cleanly to configured fallbacks.
    let sanitized = build_world_map_scene(
        MapProjection::Flat,
        cam,
        f64::NAN,
        f64::INFINITY,
        &HashMap::new(),
        &[],
        &[],
    );
    assert_eq!(sanitized.width, 880.0);
    assert_eq!(sanitized.height, 410.0);
}

#[test]
fn markers_project_scale_and_cull_back_hemisphere_and_nan() {
    let markers = vec![
        MapMarker::new("kl", "Kuala Lumpur", 101.6869, 3.139)
            .with_value(100.0)
            .with_status(MarkerStatus::Healthy)
            .with_pulse(true),
        MapMarker::new("nyc", "New York", -74.006, 40.7128)
            .with_value(400.0)
            .with_status(MarkerStatus::Outage),
        MapMarker::new("bad-nan", "Broken", f64::NAN, 10.0).with_value(50.0),
        MapMarker::new("bad-lat", "OutOfRange", 10.0, 95.0).with_value(50.0),
        MapMarker::new("sg", "Singapore", 103.8198, 1.3521).with_value(f64::NAN),
    ];

    // Flat: all 3 valid markers visible; NYC (400) has larger radius than KL (100); SG falls back to 5.5.
    let flat_cam = MapCamera {
        lon: 5.0,
        lat: 12.0,
        zoom: 1.0,
    };
    let flat = build_world_map_scene_full(
        MapProjection::Flat,
        flat_cam,
        880.0,
        410.0,
        &HashMap::new(),
        &[],
        &markers,
        &[],
        WorldMapConfig::default(),
    );
    assert_eq!(flat.markers.len(), 3);
    let kl = flat.markers.iter().find(|m| m.id == "kl").unwrap();
    let nyc = flat.markers.iter().find(|m| m.id == "nyc").unwrap();
    let sg = flat.markers.iter().find(|m| m.id == "sg").unwrap();
    assert!(nyc.radius > kl.radius);
    assert!((nyc.radius - 14.0).abs() < 1e-6);
    assert!((sg.radius - 5.5).abs() < 1e-6);
    assert!(kl.pulse);
    assert_eq!(nyc.status, Some(MarkerStatus::Outage));

    // Globe centered on Asia: KL & SG visible, NYC culled on back hemisphere.
    let globe_cam = MapCamera {
        lon: 100.0,
        lat: 5.0,
        zoom: 1.0,
    };
    let globe = build_world_map_scene_full(
        MapProjection::Globe,
        globe_cam,
        880.0,
        410.0,
        &HashMap::new(),
        &[],
        &markers,
        &[],
        WorldMapConfig::default(),
    );
    assert!(globe.markers.iter().any(|m| m.id == "kl"));
    assert!(globe.markers.iter().any(|m| m.id == "sg"));
    assert!(!globe.markers.iter().any(|m| m.id == "nyc"));
}

#[test]
fn choropleth_log_and_quantile_handle_skew_ties_zero_and_nan() {
    let mut values = HashMap::new();
    values.insert("United States".to_string(), 50_000.0);
    values.insert("Malaysia".to_string(), 200.0);
    values.insert("Germany".to_string(), 2_000.0);
    values.insert("Brazil".to_string(), 200.0); // tie with Malaysia
    values.insert("France".to_string(), 0.0); // non-positive
    values.insert("Japan".to_string(), -15.0); // negative
    values.insert("India".to_string(), f64::NAN); // NaN

    let cam = MapCamera {
        lon: 5.0,
        lat: 12.0,
        zoom: 1.0,
    };
    let linear = build_world_map_scene_with_config(
        MapProjection::Flat,
        cam,
        880.0,
        410.0,
        &values,
        &[],
        &[],
        WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Linear),
    );
    let log_sc = build_world_map_scene_with_config(
        MapProjection::Flat,
        cam,
        880.0,
        410.0,
        &values,
        &[],
        &[],
        WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Log),
    );
    let quant = build_world_map_scene_with_config(
        MapProjection::Flat,
        cam,
        880.0,
        410.0,
        &values,
        &[],
        &[],
        WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Quantile),
    );

    let get_i = |sc: &ProjectedWorldScene, name: &str| {
        sc.countries
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .intensity
    };
    // Log gives mid-tier Germany much higher visibility than Linear (2000/50000 = 0.04 -> clamped 0.12).
    assert!(get_i(&log_sc, "Germany") > get_i(&linear, "Germany") + 0.25);
    // Non-positive and NaN always yield 0.0.
    assert_eq!(get_i(&log_sc, "France"), 0.0);
    assert_eq!(get_i(&log_sc, "Japan"), 0.0);
    assert_eq!(get_i(&log_sc, "India"), 0.0);
    // Quantile assigns equal intensity to tied values (Malaysia == Brazil) and preserves order.
    assert!((get_i(&quant, "Malaysia") - get_i(&quant, "Brazil")).abs() < 1e-6);
    assert!(get_i(&quant, "Germany") > get_i(&quant, "Malaysia"));
    assert!(get_i(&quant, "United States of America") > get_i(&quant, "Germany"));
    assert_eq!(log_sc.choropleth_breaks.len(), 5);
    assert_eq!(quant.choropleth_breaks.len(), 5);

    // Uniform single-value dataset must not divide by zero.
    let mut uniform = HashMap::new();
    uniform.insert("Malaysia".to_string(), 500.0);
    uniform.insert("Germany".to_string(), 500.0);
    for mode in [
        ChoroplethScale::Linear,
        ChoroplethScale::Log,
        ChoroplethScale::Quantile,
    ] {
        let sc = build_world_map_scene_with_config(
            MapProjection::Flat,
            cam,
            880.0,
            410.0,
            &uniform,
            &[],
            &[],
            WorldMapConfig::default().with_choropleth_scale(mode),
        );
        assert!((get_i(&sc, "Malaysia") - 1.0).abs() < 1e-6);
    }
}

#[test]
fn fit_bounds_antimeridian_regions_and_camera_interpolation() {
    use crate::world_map::projection::{MapRegion, fit_bounds, interpolate_camera};

    // Antimeridian Pacific box: 150°E to -140°W spans 70° centered at -175° (185° wrapped).
    let pac = fit_bounds(
        150.0,
        -140.0,
        -25.0,
        25.0,
        MapProjection::Flat,
        880.0,
        410.0,
    );
    assert!((pac.lon - (-175.0)).abs() < 1e-6, "pac.lon={}", pac.lon);
    assert!(pac.lat.abs() < 1e-6);
    assert!(pac.zoom >= 0.6 && pac.zoom <= 5.0);

    // Non-finite guard returns default camera.
    let bad = fit_bounds(
        f64::NAN,
        10.0,
        0.0,
        10.0,
        MapProjection::Globe,
        880.0,
        410.0,
    );
    assert_eq!(bad, MapCamera::default());

    // All MapRegion presets produce valid finite cameras on both projections.
    for &region in MapRegion::ALL {
        for proj in [MapProjection::Flat, MapProjection::Globe] {
            let cam = region.camera(proj, 880.0, 410.0);
            assert!(cam.lon.is_finite() && cam.lat.is_finite() && cam.zoom.is_finite());
            assert!(cam.zoom >= 0.6 && cam.zoom <= 5.0);
        }
    }

    // Shortest-arc longitude interpolation across ±180°.
    let a = MapCamera {
        lon: 170.0,
        lat: 10.0,
        zoom: 1.0,
    };
    let b = MapCamera {
        lon: -170.0,
        lat: 20.0,
        zoom: 2.0,
    };
    let mid = interpolate_camera(a, b, 0.5);
    assert!(
        mid.lon.abs() > 170.0,
        "expected antimeridian path, got {}",
        mid.lon
    );
    assert_eq!(interpolate_camera(a, b, 1.0), b);
}

#[test]
fn progressive_country_labels_gate_by_zoom_and_avoid_overlap() {
    let cam_low = MapCamera {
        lon: 100.0,
        lat: 15.0,
        zoom: 1.0,
    };
    let cam_high = MapCamera {
        lon: 100.0,
        lat: 15.0,
        zoom: 3.0,
    };
    let cfg = WorldMapConfig::default().with_country_labels(true);

    let low_scene = build_world_map_scene_with_config(
        MapProjection::Flat,
        cam_low,
        880.0,
        410.0,
        &HashMap::new(),
        &[],
        &[],
        cfg,
    );
    let high_scene = build_world_map_scene_with_config(
        MapProjection::Flat,
        cam_high,
        880.0,
        410.0,
        &HashMap::new(),
        &[],
        &[],
        cfg,
    );

    assert!(!low_scene.country_labels.is_empty());
    assert!(low_scene.country_labels.iter().all(|l| l.tier == 1));
    assert!(high_scene.country_labels.iter().any(|l| l.tier >= 2));

    // Verify zero label overlap in high_scene.
    for (i, a) in high_scene.country_labels.iter().enumerate() {
        let aw = (a.display_name.chars().count() as f64 * 5.6 + 8.0) * 0.5;
        for b in &high_scene.country_labels[i + 1..] {
            let bw = (b.display_name.chars().count() as f64 * 5.6 + 8.0) * 0.5;
            let overlap_x = (a.x - b.x).abs() < aw + bw - 0.1;
            let overlap_y = (a.y - b.y).abs() < 13.9;
            assert!(
                !(overlap_x && overlap_y),
                "labels overlapped: {} and {}",
                a.name,
                b.name
            );
        }
    }
}

#[test]
fn weighted_and_animated_routes_clamp_stroke_width() {
    let routes = vec![
        MapRoute::new(
            "heavy",
            GeoLocation::new("Singapore", 103.8198, 1.3521),
            GeoLocation::new("Rotterdam", 4.4777, 51.9244),
        )
        .with_weight(10_000.0)
        .with_animated(true),
        MapRoute::new(
            "light",
            GeoLocation::new("Tokyo", 139.6917, 35.6895),
            GeoLocation::new("Los Angeles", -118.2437, 33.7405),
        )
        .with_weight(100.0),
        MapRoute::new(
            "unweighted",
            GeoLocation::new("London", -0.1276, 51.5072),
            GeoLocation::new("New York", -74.006, 40.7128),
        )
        .with_weight(f64::NAN),
    ];
    let scene = build_world_map_scene(
        MapProjection::Flat,
        MapCamera {
            lon: 5.0,
            lat: 12.0,
            zoom: 1.0,
        },
        880.0,
        410.0,
        &HashMap::new(),
        &routes,
        &[],
    );
    assert_eq!(scene.routes.len(), 3);
    let heavy = scene.routes.iter().find(|r| r.id == "heavy").unwrap();
    let light = scene.routes.iter().find(|r| r.id == "light").unwrap();
    let unwt = scene.routes.iter().find(|r| r.id == "unweighted").unwrap();
    assert!(heavy.animated);
    assert!((heavy.stroke_width - 5.0).abs() < 1e-6);
    assert!(light.stroke_width >= 1.2 && light.stroke_width < heavy.stroke_width);
    assert!((unwt.stroke_width - 1.8).abs() < 1e-6);
}

#[test]
fn choropleth_log_breaks_stay_finite_on_extreme_positive_range() {
    let mut vals = HashMap::new();
    vals.insert("United States of America".to_string(), 1e-300_f64);
    vals.insert("Germany".to_string(), 1.0_f64);
    vals.insert("Japan".to_string(), 1e300_f64);

    let sc = build_world_map_scene_full(
        MapProjection::Flat,
        MapCamera::default(),
        880.0,
        410.0,
        &vals,
        &[],
        &[],
        &[],
        WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Log),
    );
    assert_eq!(sc.choropleth_breaks.len(), 5);
    assert!(
        sc.choropleth_breaks
            .iter()
            .all(|b| b.is_finite() && *b > 0.0),
        "all log breaks must be finite and positive: {:?}",
        sc.choropleth_breaks
    );
    assert!(
        sc.choropleth_breaks.windows(2).all(|w| w[0] < w[1]),
        "log breaks must be strictly increasing: {:?}",
        sc.choropleth_breaks
    );
    assert_eq!(sc.choropleth_breaks[0], 1e-300_f64);
    assert_eq!(sc.choropleth_breaks[4], 1e300_f64);
}
