//! Regression and API contract tests for `adoreka-charts-core` `0.1.0` release hardening.

use std::collections::BTreeSet;

use adoreka_charts_core::{
    CategoricalSeriesRef, ChartData, ChartKind, ChartSeries, DataPoint, DownsampleMode,
    ReferenceBand, ScaleDomain, SceneConfig, ValueFormatter, XScaleKind, YScaleKind,
    build_chart_scene, build_chart_scene_data, compute_peak_callout, format_compact_number,
    format_timestamp_ms, lttb_downsample_multi, time_ticks,
};

#[test]
fn format_compact_number_and_composable_formatter() {
    let huge = format_compact_number(1e300);
    assert!(
        huge.contains('e'),
        "expected scientific notation, got {huge}"
    );
    assert!(huge.len() <= 16, "unexpectedly long format: {huge}");

    let a = ValueFormatter::fixed(2)
        .with_prefix("$")
        .with_suffix(" USD");
    let b = ValueFormatter::fixed(2)
        .with_prefix("$")
        .with_suffix(" USD");
    let c = ValueFormatter::fixed(1)
        .with_prefix("$")
        .with_suffix(" USD");
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.format(12.5), "$12.50 USD");
    assert_eq!(a.format(-0.0), "$0.00 USD");
}

#[test]
fn time_ticks_ulp_stall_and_negative_sub_ms_carry() {
    let ticks = time_ticks(1e20, 1e20 + 1.0, 4);
    assert!(
        ticks.len() <= 2,
        "must not emit duplicate ULP-stalled ticks: {ticks:?}"
    );
    let formatted = format_timestamp_ms(-1e-16, 1000.0);
    assert!(
        formatted.ends_with(".000"),
        "expected .000, got {formatted}"
    );
}

#[test]
fn peak_callout_handles_nan_and_tiny_dimensions_without_panicking() {
    let series = vec![ChartSeries::new(
        "s",
        vec![DataPoint::new("A", 10.0), DataPoint::new("B", 20.0)],
    )];
    let mut scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::default());
    scene.width = f64::NAN;
    assert!(compute_peak_callout(&scene).is_none());
    scene.width = 4.0;
    scene.height = 4.0;
    let _ = compute_peak_callout(&scene);
}

#[test]
fn reference_band_sanitizes_nan_opacity() {
    let b = ReferenceBand::new(10.0, 20.0).with_opacity(f64::NAN);
    assert!(b.opacity.is_finite());
    assert!((b.opacity - 0.14).abs() < 1e-6);
}

#[test]
fn lttb_multi_handles_extreme_f64_span_without_collapsing() {
    let mut s1 = vec![0.0; 100];
    s1[50] = 1e308;
    s1[51] = -1e308;
    // Linear ramp has zero triangle area, so keeping 50/51 strictly proves s1 did not collapse.
    let s2: Vec<f64> = (0..100).map(|i| i as f64).collect();
    let kept = lttb_downsample_multi(100, 2, |si, i| if si == 0 { s1[i] } else { s2[i] }, 12);
    assert_eq!(kept.len(), 12);
    assert!(
        kept.contains(&50) || kept.contains(&51),
        "extreme spike must be preserved: {kept:?}"
    );
}

#[test]
fn horizontal_bar_supports_log_scale_and_str_categorical_ref() {
    let cat =
        CategoricalSeriesRef::try_new("Latency", &["API", "DB", "Cache"], &[10.0, 100.0, 1000.0])
            .unwrap()
            .with_color("#38bdf8");
    let cfg = SceneConfig::new(ChartKind::HorizontalBar)
        .with_y_scale(YScaleKind::log10())
        .with_y_tick_count(5);
    let scene = build_chart_scene_data(ChartData::Categorical(&[cat]), &BTreeSet::new(), &cfg);
    assert_eq!(scene.hit_buckets.len(), 3);
    assert!(matches!(
        scene.x_scale,
        Some(adoreka_charts_core::Scale::Log { .. })
    ));
    let x0 = scene.hit_buckets[0].x.unwrap();
    let x1 = scene.hit_buckets[1].x.unwrap();
    let x2 = scene.hit_buckets[2].x.unwrap();
    assert!(x1 > x0 && x2 > x1);
    let spacing1 = x1 - x0;
    let spacing2 = x2 - x1;
    assert!(
        (spacing1 - spacing2).abs() < 2.0,
        "log decades should be evenly spaced: {spacing1} vs {spacing2}"
    );
}

#[test]
fn scene_ir_exposes_compiled_scales_and_x_formatter() {
    let series = vec![ChartSeries::new(
        "s",
        vec![
            DataPoint::new("0", 1.0),
            DataPoint::new("50", 5.0),
            DataPoint::new("100", 2.0),
        ],
    )];
    let cfg = SceneConfig::new(ChartKind::Line)
        .with_x_scale(XScaleKind::Linear)
        .with_x_formatter(ValueFormatter::suffix("s"))
        .with_y_domain(ScaleDomain::min(0.0))
        .with_downsample_mode(DownsampleMode::None);
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &cfg);
    assert!(scene.x_scale.is_some());
    assert!(scene.y_scale.is_some());
    assert!(scene.to_svg_string().contains("100s") || scene.to_svg_string().contains("0s"));
}

#[cfg(feature = "world-map")]
#[test]
fn world_map_config_sanitizes_inverted_nan_bounds_and_country_lookup_works() {
    use adoreka_charts_core::world_map::{
        MapCamera, MapProjection, WorldMapConfig, build_world_map_scene_with_config,
        country_at_lon_lat,
    };
    use std::collections::HashMap;

    let bad_cfg = WorldMapConfig::default()
        .with_min_size(500.0, f64::NAN)
        .with_max_dimension(100.0)
        .with_fallback_size(f64::INFINITY, -5.0)
        .with_route_steps(0);
    let scene = build_world_map_scene_with_config(
        MapProjection::Flat,
        MapCamera::default(),
        f64::NAN,
        400.0,
        &HashMap::new(),
        &[],
        &[],
        bad_cfg,
    );
    assert!(scene.width.is_finite() && scene.height.is_finite());

    assert_eq!(country_at_lon_lat(-51.9, -14.2), Some("Brazil"));
    assert_eq!(country_at_lon_lat(101.7, 3.1), Some("Malaysia"));
    assert_eq!(country_at_lon_lat(69.3, 30.4), Some("Pakistan"));
    assert_eq!(country_at_lon_lat(78.9, 20.6), Some("India"));
    assert_eq!(
        country_at_lon_lat(-98.5, 39.8),
        Some("United States of America")
    );
    assert_eq!(country_at_lon_lat(-140.0, 0.0), None);
}

#[cfg(feature = "serde")]
#[test]
fn serde_validates_columnar_lengths_and_round_trips_nan_stats() {
    use adoreka_charts_core::{CategoricalSeries, NumericSeries};

    let bad_num = r#"{"name":"s","x":[1.0],"y":[10.0,20.0]}"#;
    assert!(serde_json::from_str::<NumericSeries>(bad_num).is_err());

    let bad_cat = r#"{"name":"c","labels":["A"],"values":[1.0,2.0]}"#;
    assert!(serde_json::from_str::<CategoricalSeries>(bad_cat).is_err());

    let good_num = NumericSeries::try_with_x("ok", vec![1.0, 2.0], vec![10.0, 20.0]).unwrap();
    let json = serde_json::to_string(&good_num).unwrap();
    let back: NumericSeries = serde_json::from_str(&json).unwrap();
    assert_eq!(good_num, back);

    let series = vec![ChartSeries::new(
        "s",
        vec![DataPoint::new("A", f64::NAN), DataPoint::new("B", 10.0)],
    )];
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::default());
    assert!(scene.stats.bucket_totals[0].is_nan());
    let stats_json = serde_json::to_string(&scene.stats).unwrap();
    let decoded: adoreka_charts_core::SceneStats = serde_json::from_str(&stats_json).unwrap();
    assert!(decoded.bucket_totals[0].is_nan());
    assert_eq!(decoded.bucket_totals[1], 10.0);

    #[cfg(feature = "world-map")]
    {
        let cfg = adoreka_charts_core::world_map::WorldMapConfig::default().with_route_steps(24);
        let cfg_json = serde_json::to_string(&cfg).unwrap();
        let cfg_back: adoreka_charts_core::world_map::WorldMapConfig =
            serde_json::from_str(&cfg_json).unwrap();
        assert_eq!(cfg, cfg_back);
    }
}

#[test]
fn join_by_label_reports_duplicates_and_applies_policy() {
    use adoreka_charts_core::{JoinDuplicatePolicy, SceneWarning};

    let s1 = ChartSeries::new(
        "A",
        vec![
            DataPoint::new("Jan", 10.0),
            DataPoint::new("Jan", 30.0),
            DataPoint::new("Feb", 20.0),
        ],
    );
    let s2 = ChartSeries::new(
        "B",
        vec![DataPoint::new("Jan", 5.0), DataPoint::new("Feb", 15.0)],
    );
    let cases = [
        (JoinDuplicatePolicy::Last, 30.0),
        (JoinDuplicatePolicy::First, 10.0),
        (JoinDuplicatePolicy::Sum, 40.0),
        (JoinDuplicatePolicy::Mean, 20.0),
    ];
    for (policy, expected_jan) in cases {
        let cfg = SceneConfig::new(ChartKind::Line)
            .with_join_by_label(true)
            .with_join_duplicate_policy(policy);
        let scene = build_chart_scene(&[s1.clone(), s2.clone()], &[], &BTreeSet::new(), &cfg);
        assert_eq!(scene.hit_buckets[0].rows[0].raw, expected_jan, "{policy:?}");
        assert!(scene.warnings.iter().any(|w| matches!(
            w,
            SceneWarning::DuplicateJoinedLabel {
                series_name,
                label,
                occurrences: 2,
            } if series_name.as_ref() == "A" && label == "Jan"
        )));
    }
}

#[test]
fn continuous_x_fallback_emits_scene_warning() {
    use adoreka_charts_core::SceneWarning;

    let series = vec![ChartSeries::new(
        "rev",
        vec![
            DataPoint::new("2026-01-01", 10.0),
            DataPoint::new("not-a-date", 20.0),
            DataPoint::new("2026-01-03", 30.0),
        ],
    )];
    let cfg = SceneConfig::new(ChartKind::Line).with_x_scale(XScaleKind::Time);
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &cfg);
    assert!(matches!(
        scene.x_scale,
        Some(adoreka_charts_core::Scale::Category { .. })
    ));
    assert_eq!(
        scene.warnings,
        vec![SceneWarning::XScaleFallback {
            requested: XScaleKind::Time,
            failed_index: 1,
            failed_label: "not-a-date".to_string(),
        }]
    );

    #[cfg(feature = "candlestick")]
    {
        let candles = vec![
            adoreka_charts_core::Candle::new("2026-01-01", 1.0, 2.0, 0.5, 1.5),
            adoreka_charts_core::Candle::new("bad", 1.5, 2.5, 1.0, 2.0),
        ];
        let c_cfg = SceneConfig::new(ChartKind::Candlestick).with_x_scale(XScaleKind::Time);
        let c_scene = build_chart_scene(&[], &candles, &BTreeSet::new(), &c_cfg);
        assert_eq!(
            c_scene.warnings,
            vec![SceneWarning::XScaleFallback {
                requested: XScaleKind::Time,
                failed_index: 1,
                failed_label: "bad".to_string(),
            }]
        );
    }
}

#[test]
fn brush_anchor_handles_unsorted_newest_first_time_series() {
    use adoreka_charts_core::{ChartData, capture_brush_anchor, resolve_brush_anchor};

    let newest_first = vec![ChartSeries::new(
        "latency",
        vec![
            DataPoint::new("2026-01-05", 50.0),
            DataPoint::new("2026-01-04", 40.0),
            DataPoint::new("2026-01-03", 30.0),
            DataPoint::new("2026-01-02", 20.0),
            DataPoint::new("2026-01-01", 10.0),
        ],
    )];
    let hidden = BTreeSet::new();
    // Sorted order is Jan 01..Jan 05; brush indices (0, 2) correspond to Jan 01..Jan 03.
    let cfg = SceneConfig::new(ChartKind::Line)
        .with_x_scale(XScaleKind::Time)
        .with_brush_range(Some((0, 2)));
    let anchor = capture_brush_anchor(ChartData::Series(&newest_first), &hidden, &cfg)
        .expect("should capture ContinuousX anchor");
    assert_eq!(
        resolve_brush_anchor(
            ChartData::Series(&newest_first),
            &hidden,
            &cfg,
            Some(&anchor)
        ),
        Some((0, 2))
    );

    // Prepend a newer point (Jan 06): sorted Jan 01..Jan 03 must stay at (0, 2).
    let mut updated = newest_first.clone();
    updated[0]
        .points
        .insert(0, DataPoint::new("2026-01-06", 60.0));
    assert_eq!(
        resolve_brush_anchor(ChartData::Series(&updated), &hidden, &cfg, Some(&anchor)),
        Some((0, 2))
    );
}

#[test]
fn brush_anchor_handles_mismatched_join_by_label_series() {
    use adoreka_charts_core::{ChartData, capture_brush_anchor, resolve_brush_anchor};

    let s1 = ChartSeries::new(
        "A",
        vec![
            DataPoint::new("Jan", 10.0),
            DataPoint::new("Mar", 30.0),
            DataPoint::new("May", 50.0),
        ],
    );
    let s2 = ChartSeries::new(
        "B",
        vec![
            DataPoint::new("Feb", 20.0),
            DataPoint::new("Mar", 35.0),
            DataPoint::new("Apr", 40.0),
            DataPoint::new("Jun", 60.0),
        ],
    );
    let hidden = BTreeSet::new();
    // Union insertion order: ["Jan", "Mar", "May", "Feb", "Apr", "Jun"].
    let cfg = SceneConfig::new(ChartKind::Line)
        .with_join_by_label(true)
        .with_brush_range(Some((1, 4)));
    let data = [s1.clone(), s2.clone()];
    let anchor = capture_brush_anchor(ChartData::Series(&data), &hidden, &cfg)
        .expect("should capture joined Labels anchor");
    assert_eq!(
        resolve_brush_anchor(ChartData::Series(&data), &hidden, &cfg, Some(&anchor)),
        Some((1, 4))
    );

    // Drop "Jan" from A: union becomes ["Mar", "May", "Feb", "Apr", "Jun"] -> (0, 3).
    let mut s1_trimmed = s1;
    s1_trimmed.points.remove(0);
    let trimmed = [s1_trimmed, s2];
    assert_eq!(
        resolve_brush_anchor(ChartData::Series(&trimmed), &hidden, &cfg, Some(&anchor)),
        Some((0, 3))
    );
}

#[cfg(feature = "candlestick")]
#[test]
fn brush_anchor_preserves_full_aggregated_candlestick_tail() {
    use adoreka_charts_core::{
        BrushAnchor, Candle, ChartData, DownsampleMode, capture_brush_anchor, resolve_brush_anchor,
    };

    let candles: Vec<Candle> = (0..100)
        .map(|i| Candle::new(format!("C{i}"), 100.0, 105.0, 95.0, 102.0))
        .collect();
    let hidden = BTreeSet::new();
    let agg_cfg = SceneConfig::new(ChartKind::Candlestick)
        .with_downsample_mode(DownsampleMode::Lttb)
        .with_max_points(Some(10));
    let scene = build_chart_scene(&[], &candles, &hidden, &agg_cfg);
    // Buckets 2..=4 cover raw indices 20..=49 (end candle is C49, NOT bucket label C40).
    let raw_range = scene.source_range_for(2, 4);
    assert_eq!(raw_range, (20, 49));

    let brush_cfg = agg_cfg.clone().with_brush_range(Some(raw_range));
    let anchor = capture_brush_anchor(ChartData::Candles(&candles), &hidden, &brush_cfg)
        .expect("should capture candle Labels anchor");
    assert_eq!(
        anchor,
        BrushAnchor::Labels("C20".to_string(), "C49".to_string())
    );

    // Drain 5 oldest candles -> resolves to (15, 44) keeping all 30 candles.
    let drained = &candles[5..];
    assert_eq!(
        resolve_brush_anchor(
            ChartData::Candles(drained),
            &hidden,
            &brush_cfg,
            Some(&anchor)
        ),
        Some((15, 44))
    );
}

#[test]
fn lttb_preserves_short_nan_outages_in_single_and_multi_series() {
    use adoreka_charts_core::{DownsampleMode, lttb_downsample_by, lttb_downsample_multi};

    let n = 1_000usize;
    let vals: Vec<f64> = (0..n)
        .map(|i| {
            if (500..505).contains(&i) {
                f64::NAN
            } else {
                (i as f64 * 0.05).sin() * 50.0 + 100.0
            }
        })
        .collect();
    let kept = lttb_downsample_by(n, |i| vals[i], 50);
    assert!(kept.len() <= 50);
    assert_eq!(kept[0], 0);
    assert_eq!(*kept.last().unwrap(), n - 1);
    assert!(kept.windows(2).all(|w| w[0] < w[1]));
    assert!(
        kept.iter().any(|&i| !vals[i].is_finite()),
        "short NaN outage must be preserved in single-series LTTB"
    );

    let series = vec![ChartSeries::new(
        "uptime",
        vals.iter()
            .enumerate()
            .map(|(i, &v)| DataPoint::new(format!("T{i}"), v))
            .collect(),
    )];
    let sc = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Line)
            .with_downsample_mode(DownsampleMode::Lttb)
            .with_max_points(Some(50)),
    );
    let m_count = sc
        .ops
        .iter()
        .filter_map(|op| match op {
            adoreka_charts_core::SceneOp::Path {
                d,
                fill: adoreka_charts_core::Paint::None,
                ..
            } => Some(d.matches('M').count()),
            _ => None,
        })
        .next()
        .unwrap_or(0);
    assert!(
        m_count >= 2,
        "line SVG path must break across NaN outage (got {m_count} M commands)"
    );

    // Multi-series: series 0 has a short NaN outage while series 1 is finite everywhere.
    let s0: Vec<f64> = (0..n)
        .map(|i| {
            if (400..405).contains(&i) {
                f64::NAN
            } else {
                (i as f64 * 0.03).cos() * 20.0 + 50.0
            }
        })
        .collect();
    let s1: Vec<f64> = (0..n)
        .map(|i| (i as f64 * 0.02).sin() * 10.0 + 25.0)
        .collect();
    let kept_m = lttb_downsample_multi(n, 2, |si, i| if si == 0 { s0[i] } else { s1[i] }, 50);
    assert!(kept_m.len() <= 50);
    assert!(kept_m.windows(2).all(|w| w[0] < w[1]));
    assert!(
        kept_m.iter().any(|&i| !s0[i].is_finite()),
        "short NaN outage must be preserved in multi-series LTTB"
    );
}

#[test]
fn lttb_multi_with_single_nan_preserves_both_spike_and_gap() {
    use adoreka_charts_core::lttb_downsample_multi;

    let n = 10_000usize;
    let spike_idx = 4_327usize;
    let nan_idx = 1_234usize;
    let s0: Vec<f64> = (0..n)
        .map(|i| if i == spike_idx { 10_000.0 } else { 1.0 })
        .collect();
    let s1: Vec<f64> = (0..n)
        .map(|i| if i == nan_idx { f64::NAN } else { 2.0 })
        .collect();
    let kept = lttb_downsample_multi(n, 2, |si, i| if si == 0 { s0[i] } else { s1[i] }, 800);
    assert!(kept.len() <= 800);
    assert_eq!(kept[0], 0);
    assert_eq!(*kept.last().unwrap(), n - 1);
    assert!(kept.windows(2).all(|w| w[0] < w[1]));
    assert!(
        kept.contains(&spike_idx),
        "single-point spike at {spike_idx} must survive a single NaN in series 1"
    );
    assert!(
        kept.contains(&nan_idx),
        "missing value at {nan_idx} must survive multi-series LTTB"
    );
}

#[test]
fn lttb_many_outages_never_drops_latest_point() {
    use adoreka_charts_core::{lttb_downsample_by, lttb_downsample_multi};

    // 40 finite segments (39 gaps), budget = 100 -> must NOT truncate tail or drop n - 1!
    let mut vals = Vec::new();
    for seg in 0..40 {
        for j in 0..5 {
            vals.push((seg * 10 + j) as f64);
        }
        if seg < 39 {
            vals.push(f64::NAN);
        }
    }
    let n = vals.len();
    let kept = lttb_downsample_by(n, |i| vals[i], 100);
    assert!(kept.len() <= 100, "len={} > 100", kept.len());
    assert_eq!(kept[0], 0);
    assert_eq!(
        *kept.last().unwrap(),
        n - 1,
        "latest point n - 1 was dropped!"
    );
    assert!(kept.windows(2).all(|w| w[0] < w[1]));

    // Also test the exact repro: n = 32, 3 runs, 2 gaps, threshold = 6.
    let vals32: Vec<f64> = (0..32)
        .map(|i| {
            if i == 10 || i == 21 {
                f64::NAN
            } else {
                i as f64
            }
        })
        .collect();
    let kept32 = lttb_downsample_by(32, |i| vals32[i], 6);
    assert!(kept32.len() <= 6);
    assert_eq!(kept32[0], 0);
    assert_eq!(*kept32.last().unwrap(), 31);

    // Multi-series dense outages exceeding threshold (39 gaps, budget 30).
    let other: Vec<f64> = (0..n).map(|i| (i as f64 * 0.1).sin()).collect();
    let kept_dense =
        lttb_downsample_multi(n, 2, |si, i| if si == 0 { vals[i] } else { other[i] }, 30);
    assert!(kept_dense.len() <= 30);
    assert_eq!(kept_dense[0], 0);
    assert_eq!(*kept_dense.last().unwrap(), n - 1);
    assert!(kept_dense.windows(2).all(|w| w[0] < w[1]));
    assert!(kept_dense.iter().any(|&i| !vals[i].is_finite()));
}

#[test]
fn scales_shapes_exports_analytics_and_dual_axis_nan_invariants() {
    use adoreka_charts_core::{
        Scale, ScaleDomain, YAxisSide, YScaleKind, compute_tooltip_analytics, donut_arc_path,
        nice_ticks, parse_timestamp_ms, time_ticks, to_csv_string, to_svg_string,
    };

    // Scale::Log::map(NaN) == NaN, sub-1e-9 domain, Scale::Linear inverted / tiny / huge.
    let log_sc = Scale::Log {
        base: 10.0,
        domain_min: 1.0,
        domain_max: 100.0,
        range_start: 200.0,
        range_end: 0.0,
    };
    assert!(log_sc.map(f64::NAN).is_nan());
    let tiny_log = Scale::Log {
        base: 10.0,
        domain_min: 1e-12,
        domain_max: 1e-10,
        range_start: 200.0,
        range_end: 0.0,
    };
    assert!((tiny_log.map(1e-11) - 100.0).abs() < 1e-6);
    let tiny_lin = Scale::Linear {
        domain_min: 0.0,
        domain_max: 1e-15,
        range_start: 200.0,
        range_end: 0.0,
    };
    assert!((tiny_lin.map(1e-15) - 0.0).abs() < 1e-6);
    let inv_lin = Scale::Linear {
        domain_min: 100.0,
        domain_max: 0.0,
        range_start: 200.0,
        range_end: 0.0,
    };
    assert!((inv_lin.map(50.0) - 100.0).abs() < 1e-6);
    let huge_lin = Scale::Linear {
        domain_min: -1e308,
        domain_max: 1e308,
        range_start: 200.0,
        range_end: 0.0,
    };
    assert!((huge_lin.map(0.0) - 100.0).abs() < 1e-6);
    assert!(huge_lin.map(1e308).is_finite());

    // nice_ticks sub-femtoscale & f64::MAX
    let st = nice_ticks(0.0, 5e-16, 5);
    assert!(st.last().copied().unwrap_or(0.0) < 1e-14);
    let ht = nice_ticks(f64::MAX, f64::MAX, 5);
    assert!(ht.iter().all(|v| v.is_finite()));

    // donut_arc_path 100% slice at small radius emits two semicircular arcs.
    let full = donut_arc_path(100.0, 100.0, 0.0, 24.0, 0.0, 360.0);
    assert_eq!(full.matches('A').count(), 2, "got {full}");
    assert!(donut_arc_path(100.0, 100.0, 10.0, 10.0, 0.0, 90.0).is_empty());
    assert!(donut_arc_path(100.0, 100.0, 0.0, 24.0, 90.0, 90.0).is_empty());

    // parse_timestamp_ms rejects 1e308; time_ticks handles ±1e308.
    assert_eq!(parse_timestamp_ms("1e308"), None);
    let tt = time_ticks(-1e308, 1e308, 5);
    assert!(tt.iter().all(|v| v.is_finite()));

    // Dual Y-axis NaN Left + finite Right does NOT leak Right-axis into summary/analytics.
    let left = ChartSeries::new(
        "Rev",
        vec![
            DataPoint::new("Jan", 100.0),
            DataPoint::new("Feb", f64::NAN),
            DataPoint::new("Mar", 120.0),
        ],
    );
    let right = ChartSeries::new(
        "Users",
        vec![
            DataPoint::new("Jan", 50_000.0),
            DataPoint::new("Feb", 80_000.0),
            DataPoint::new("Mar", 60_000.0),
        ],
    )
    .with_y_axis(YAxisSide::Right);
    let sc = build_chart_scene(
        &[left, right],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Line),
    );
    assert!(sc.stats.bucket_totals[1].is_nan());
    let ana = compute_tooltip_analytics(&sc, &sc.hit_buckets[1]);
    assert!(ana.cur_total.is_nan());
    assert_eq!(ana.prev_pct, None);
    assert_eq!(ana.vs_avg_pct, None);

    // Bar chart NaN cell exports empty CSV field, not 0; "+inf"/"+NaN" formula guarded; SVG strips \0.
    let b1 = ChartSeries::new(
        "A",
        vec![
            DataPoint::new("+inf", 10.0),
            DataPoint::new("Bad\x07Ctrl", f64::NAN),
        ],
    );
    let bsc = build_chart_scene(
        &[b1],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Bar),
    );
    let csv = to_csv_string(&bsc);
    assert!(csv.contains("\"'+inf\",10"));
    assert!(
        csv.contains(",\n"),
        "NaN bar cell must be empty in CSV: {csv}"
    );
    let svg = to_svg_string(&bsc);
    assert!(!svg.contains('\x07'));

    // Unconstrained build_y_scale linear [1..101] has no ticks above domain_max.
    let sc_y = build_chart_scene(
        &[ChartSeries::new(
            "s",
            vec![DataPoint::new("a", 1.0), DataPoint::new("b", 101.0)],
        )],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Line),
    );
    let (_, dmax) = sc_y.y_scale.unwrap().domain();
    assert!(dmax >= 101.0);

    // HorizontalBar Log snaps x_scale to tick bounds.
    let hb = build_chart_scene(
        &[ChartSeries::new(
            "s",
            vec![DataPoint::new("a", 15.0), DataPoint::new("b", 250.0)],
        )],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::HorizontalBar)
            .with_y_scale(YScaleKind::log10())
            .with_y_domain(ScaleDomain::auto()),
    );
    let (hlo, hhi) = hb.x_scale.unwrap().domain();
    assert!(hlo <= 10.0 && hhi >= 1000.0, "got ({hlo}, {hhi})");

    // Candlestick all-NaN aggregated bucket does not pull Y-axis to 0.
    #[cfg(feature = "candlestick")]
    {
        let mut candles: Vec<adoreka_charts_core::Candle> = (0..100)
            .map(|i| adoreka_charts_core::Candle::new(format!("C{i}"), 500.0, 520.0, 490.0, 510.0))
            .collect();
        for c in &mut candles[40..46] {
            c.open = f64::NAN;
            c.high = f64::NAN;
            c.low = f64::NAN;
            c.close = f64::NAN;
        }
        let cs = build_chart_scene(
            &[],
            &candles,
            &BTreeSet::new(),
            &SceneConfig::new(ChartKind::Candlestick)
                .with_downsample_mode(adoreka_charts_core::DownsampleMode::Lttb)
                .with_max_points(Some(20)),
        );
        let (cmin, _) = cs.y_scale.unwrap().domain();
        assert!(cmin > 400.0, "all-NaN bucket pulled Y-axis down to {cmin}");
        let lbls = adoreka_charts_core::resolve_brush_labels(
            adoreka_charts_core::ChartData::Candles(&candles),
            &BTreeSet::new(),
            &SceneConfig::new(ChartKind::Candlestick).with_brush_range(Some((20, 49))),
        );
        assert_eq!(lbls, Some(("C20".to_string(), "C49".to_string())));
    }

    // WorldMap wide Flat map antimeridian wrap breaks polyline cleanly.
    #[cfg(feature = "world-map")]
    {
        use adoreka_charts_core::world_map::{MapCamera, MapProjection, project_polyline_path};
        let d = project_polyline_path(
            &[(179.0, 0.0), (-179.0, 0.0)],
            MapProjection::Flat,
            MapCamera {
                lon: 0.0,
                lat: 0.0,
                zoom: 1.0,
            },
            1800.0,
            400.0,
        );
        assert_eq!(
            d.matches('M').count(),
            2,
            "wide Flat map must split across antimeridian: {d}"
        );
    }

    // 1000-bar dense grouped Bar chart must never panic in width clamping (slot_w < 3.0).
    let pts: Vec<DataPoint> = (0..1000)
        .map(|i| DataPoint::new(format!("B{i}"), (i % 100) as f64 + 1.0))
        .collect();
    let dense_bar = build_chart_scene(
        &[ChartSeries::new("S", pts)],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Bar).with_max_points(None),
    );
    assert_eq!(dense_bar.hit_buckets.len(), 1000);
}

#[test]
fn lttb_single_handles_extreme_f64_span_without_overflow() {
    // 4+ consecutive 1e308 values in a single bucket plus a -1e308 trough:
    // unnormalized sums and half-scaled sums both overflow f64::MAX.
    let mut vals = vec![1e308_f64; 60];
    vals[27] = -1e308_f64;
    let idx = adoreka_charts_core::math::lttb_downsample_by(vals.len(), |i| vals[i], 10);
    assert_eq!(idx.len(), 10);
    assert_eq!(idx[0], 0);
    assert_eq!(*idx.last().unwrap(), 59);
    assert!(
        idx.contains(&27),
        "single-series LTTB must preserve the -1e308 trough without overflowing: {idx:?}"
    );
}

#[test]
fn lttb_single_handles_extreme_f64_with_nan_gaps() {
    let mut vals = vec![1e308_f64; 80];
    vals[20] = -1e308_f64;
    vals[40] = f64::NAN;
    vals[41] = f64::NAN;
    vals[60] = -1e308_f64;
    let idx = adoreka_charts_core::math::lttb_downsample_by(vals.len(), |i| vals[i], 14);
    assert!(idx.len() <= 14);
    assert!(idx.windows(2).all(|w| w[0] < w[1]));
    assert!(
        idx.iter().any(|&i| vals[i].is_nan()),
        "mixed NaN + extreme values must retain a gap separator: {idx:?}"
    );
    assert!(
        idx.contains(&20) || idx.contains(&60),
        "extreme finite troughs must be preserved alongside NaN gaps: {idx:?}"
    );
}
