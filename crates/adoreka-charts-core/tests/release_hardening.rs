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
