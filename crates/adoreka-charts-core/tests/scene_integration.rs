//! Integration and regression tests for `adoreka-charts-core` scene compilation,
//! columnar zero-copy ingestion, multi-series LTTB, brush-before-aggregation zoom,
//! dual Y-axis analytics, polar invariants, horizontal bar anchoring, and SVG/CSV export.

use std::collections::BTreeSet;
use std::sync::Arc;

use adoreka_charts_core::{
    Candle, CategoricalSeries, ChartData, ChartKind, ChartSeries, DataPoint, DownsampleMode,
    HitMode, NumericSeriesRef, ReferenceBand, ReferenceLine, ScaleDomain, SceneConfig, SceneOp,
    TextAlign, TextKind, ValueFormatter, XScaleKind, YAxisSide, YScaleKind, build_chart_scene,
    build_chart_scene_data, build_chart_scene_numeric, compute_peak_callout,
    compute_tooltip_analytics, hit_test_scene, hit_test_scene_index, to_csv_string,
    to_svg_string_with_prefix,
};

#[test]
fn test_scene_ir_and_hit_test() {
    let series = vec![ChartSeries::new(
        "Sales",
        vec![
            DataPoint::new("Jan", 120.0),
            DataPoint::new("Feb", 240.0),
            DataPoint::new("Mar", 180.0),
        ],
    )];
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::default());
    assert_eq!(scene.hit_buckets.len(), 3);
    let hit = hit_test_scene(&scene, scene.hit_buckets[1].x.unwrap(), 100.0).unwrap();
    assert_eq!(hit.label, "Feb");
    let meta = compute_tooltip_analytics(&scene, &hit);
    assert_eq!(meta.rank, 1);
    assert!((meta.prev_pct.unwrap() - 100.0).abs() < 1e-6);
}

#[test]
fn log_scale_bar_uses_positive_min_and_fixed_domain_stays_exact() {
    let series = vec![ChartSeries::new(
        "Latency",
        vec![
            DataPoint::new("A", 100.0),
            DataPoint::new("B", 500.0),
            DataPoint::new("C", 1000.0),
        ],
    )];
    let bar_log = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Bar)
            .with_y_scale(YScaleKind::log10()),
    );
    let axis_texts: Vec<&str> = bar_log
        .ops
        .iter()
        .filter_map(|op| match op {
            SceneOp::Text {
                text,
                kind: TextKind::Axis,
                ..
            } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(axis_texts.contains(&"100"));
    assert!(!axis_texts.contains(&"0.001"));

    // Fixed domain [3, 97] must stay exact (not expanded to [0, 100]) and enable clipping
    let fixed_scene = build_chart_scene(
        &[ChartSeries::new(
            "S",
            vec![DataPoint::new("P1", 3.0), DataPoint::new("P2", 97.0)],
        )],
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_y_domain(ScaleDomain::fixed(3.0, 97.0)),
    );
    assert!(fixed_scene.clip_marks);
    let y0 = fixed_scene.hit_buckets[0].rows[0].py.unwrap();
    let y1 = fixed_scene.hit_buckets[1].rows[0].py.unwrap();
    assert!((y0 - (fixed_scene.plot_box.y + fixed_scene.plot_box.h)).abs() < 1e-6);
    assert!((y1 - fixed_scene.plot_box.y).abs() < 1e-6);
}

#[test]
fn log_scale_fixed_narrow_domain_stays_exact() {
    let series = vec![ChartSeries::new(
        "Narrow",
        vec![DataPoint::new("A", 10.0), DataPoint::new("B", 50.0)],
    )];
    let scene = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_y_scale(YScaleKind::log10())
            .with_y_domain(ScaleDomain::fixed(10.0, 50.0)),
    );
    assert!(scene.clip_marks);
    let y0 = scene.hit_buckets[0].rows[0].py.unwrap();
    let y1 = scene.hit_buckets[1].rows[0].py.unwrap();
    assert!((y0 - (scene.plot_box.y + scene.plot_box.h)).abs() < 1e-6);
    assert!((y1 - scene.plot_box.y).abs() < 1e-6);
}

#[test]
fn scale_domain_nan_inf_and_inverted_are_sanitized() {
    let series = vec![ChartSeries::new(
        "S",
        vec![DataPoint::new("A", 10.0), DataPoint::new("B", 50.0)],
    )];
    for domain in [
        ScaleDomain::fixed(f64::NAN, f64::INFINITY),
        ScaleDomain::fixed(100.0, 0.0),
        ScaleDomain::fixed(f64::NEG_INFINITY, 80.0),
    ] {
        let sc = build_chart_scene(
            &series,
            &[],
            &BTreeSet::new(),
            &SceneConfig::default()
                .with_kind(ChartKind::Line)
                .with_y_domain(domain),
        );
        let svg = sc.to_svg_string();
        assert!(!svg.contains("NaN") && !svg.contains("inf"));
        for b in &sc.hit_buckets {
            assert!(b.rows[0].py.unwrap().is_finite());
        }
    }
}

#[test]
fn time_and_linear_x_scales_position_points_proportionally() {
    let series = vec![ChartSeries::new(
        "Events",
        vec![
            DataPoint::new("2026-01-01", 10.0),
            DataPoint::new("2026-01-02", 20.0),
            DataPoint::new("2026-01-11", 50.0),
        ],
    )];
    let time_scene = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_x_scale(XScaleKind::Time),
    );
    let x0 = time_scene.hit_buckets[0].x.unwrap();
    let x1 = time_scene.hit_buckets[1].x.unwrap();
    let x2 = time_scene.hit_buckets[2].x.unwrap();
    let ratio = (x1 - x0) / (x2 - x0);
    assert!((ratio - 0.1).abs() < 1e-3, "unexpected time ratio: {ratio}");

    let lin_series = vec![ChartSeries::new(
        "XY",
        vec![
            DataPoint::new("0", 10.0),
            DataPoint::new("25", 20.0),
            DataPoint::new("100", 50.0),
        ],
    )];
    let lin_scene = build_chart_scene(
        &lin_series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_x_scale(XScaleKind::Linear),
    );
    let lx0 = lin_scene.hit_buckets[0].x.unwrap();
    let lx1 = lin_scene.hit_buckets[1].x.unwrap();
    let lx2 = lin_scene.hit_buckets[2].x.unwrap();
    let lratio = (lx1 - lx0) / (lx2 - lx0);
    assert!((lratio - 0.25).abs() < 1e-3);
}

#[test]
fn mixed_valid_and_invalid_dates_fall_back_without_dropping_points() {
    let time_series = vec![ChartSeries::new(
        "Events",
        vec![
            DataPoint::new("2026-01-01", 10.0),
            DataPoint::new("bad-date", 20.0),
            DataPoint::new("2026-01-10", 30.0),
        ],
    )];
    let time_scene = build_chart_scene(
        &time_series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_x_scale(XScaleKind::Time),
    );
    let time_labels: Vec<&str> = time_scene
        .hit_buckets
        .iter()
        .map(|b| b.label.as_str())
        .collect();
    assert_eq!(time_labels, vec!["2026-01-01", "bad-date", "2026-01-10"]);
    assert!(!time_scene.to_svg_string().contains("1970"));

    let lin_series = vec![ChartSeries::new(
        "Numeric",
        vec![
            DataPoint::new("10", 5.0),
            DataPoint::new("N/A", 15.0),
            DataPoint::new("30", 25.0),
        ],
    )];
    let lin_scene = build_chart_scene(
        &lin_series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_x_scale(XScaleKind::Linear),
    );
    let lin_labels: Vec<&str> = lin_scene
        .hit_buckets
        .iter()
        .map(|b| b.label.as_str())
        .collect();
    assert_eq!(lin_labels, vec!["10", "N/A", "30"]);
}

#[test]
fn custom_formatter_applies_to_peak_callout_polar_and_candlestick() {
    let fmt = ValueFormatter::new(|v| format!("RM{v:.0}"));
    let series = vec![ChartSeries::new(
        "Rev",
        vec![DataPoint::new("Jan", 100.0), DataPoint::new("Feb", 250.0)],
    )];
    let line = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_y_formatter(Some(fmt.clone())),
    );
    let peak = compute_peak_callout(&line).unwrap();
    assert!(peak.text.contains("RM250"), "peak text: {}", peak.text);

    let pie = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Pie)
            .with_y_formatter(Some(fmt.clone())),
    );
    assert!(
        pie.hit_buckets[1].rows[0]
            .display_value()
            .starts_with("RM250")
    );

    let candles = vec![Candle::new("Mon", 100.0, 130.0, 95.0, 120.0)];
    let cs = build_chart_scene(
        &[],
        &candles,
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Candlestick)
            .with_y_formatter(Some(fmt)),
    );
    assert_eq!(cs.format_row_value(&cs.hit_buckets[0].rows[3]), "RM120");
}

#[test]
fn log_scale_reference_overlays_formatter_and_label_join() {
    let s1 = ChartSeries::new(
        "Service A",
        vec![DataPoint::new("Jan", 10.0), DataPoint::new("Mar", 1000.0)],
    );
    let s2 = ChartSeries::new(
        "Service B",
        vec![DataPoint::new("Jan", 25.0), DataPoint::new("Feb", 250.0)],
    );
    let cfg = SceneConfig::default()
        .with_kind(ChartKind::Line)
        .with_y_scale(YScaleKind::log10())
        .with_y_domain(ScaleDomain::fixed(1.0, 10_000.0))
        .with_y_formatter(Some(ValueFormatter::new(|v| format!("${v:.0}"))))
        .with_reference_lines(vec![
            ReferenceLine::new(100.0)
                .with_label("SLA 100")
                .with_color("#22c55e"),
        ])
        .with_reference_bands(vec![
            ReferenceBand::new(10.0, 100.0)
                .with_label("Target")
                .with_color("#38bdf8"),
        ])
        .with_join_by_label(true);
    let scene = build_chart_scene(&[s1, s2], &[], &BTreeSet::new(), &cfg);
    let labels: Vec<&str> = scene.hit_buckets.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, vec!["Jan", "Mar", "Feb"]);
    assert!(scene.hit_buckets[2].rows[0].raw.is_nan());
    assert_eq!(scene.hit_buckets[2].rows[1].raw, 250.0);
    let texts: Vec<&str> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            SceneOp::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"$100"));
    assert!(texts.contains(&"SLA 100"));
    assert!(texts.contains(&"Target"));
}

#[test]
fn test_candlestick_axes_gridlines_and_value_labels() {
    let candles = vec![
        Candle::new("Mon", 410.0, 468.0, 392.0, 452.0),
        Candle::new("Tue", 452.0, 486.0, 430.0, 441.0),
        Candle::new("Wed", 441.0, 512.0, 438.0, 498.0),
    ];
    let cfg = SceneConfig::default()
        .with_kind(ChartKind::Candlestick)
        .with_show_grid(true)
        .with_show_axes(true)
        .with_show_labels(true);
    let sc = build_chart_scene(&[], &candles, &BTreeSet::new(), &cfg);
    let grid_lines = sc
        .ops
        .iter()
        .filter(|op| matches!(op, SceneOp::Line { stroke, .. } if stroke.is_grid()))
        .count();
    let axis_texts = sc
        .ops
        .iter()
        .filter(|op| {
            matches!(
                op,
                SceneOp::Text {
                    kind: TextKind::Axis,
                    ..
                }
            )
        })
        .count();
    let val_texts = sc
        .ops
        .iter()
        .filter(|op| {
            matches!(
                op,
                SceneOp::Text {
                    kind: TextKind::Value,
                    ..
                }
            )
        })
        .count();
    assert!(grid_lines >= 2);
    assert!(axis_texts >= candles.len() + 2);
    assert_eq!(val_texts, candles.len());
}

#[test]
fn test_stacked_area_edge_label_alignment() {
    let s = vec![
        ChartSeries::new(
            "A",
            vec![
                DataPoint::new("Jan", 100.0),
                DataPoint::new("Feb", 150.0),
                DataPoint::new("Mar", 200.0),
            ],
        ),
        ChartSeries::new(
            "B",
            vec![
                DataPoint::new("Jan", 50.0),
                DataPoint::new("Feb", 75.0),
                DataPoint::new("Mar", 100.0),
            ],
        ),
    ];
    let cfg = SceneConfig::default()
        .with_kind(ChartKind::StackedArea)
        .with_show_labels(true);
    let sc = build_chart_scene(&s, &[], &BTreeSet::new(), &cfg);
    let vals: Vec<_> = sc
        .ops
        .iter()
        .filter_map(|op| match op {
            SceneOp::Text {
                align,
                kind: TextKind::Value,
                ..
            } => Some(*align),
            _ => None,
        })
        .collect();
    assert_eq!(
        vals,
        vec![TextAlign::Start, TextAlign::Middle, TextAlign::End]
    );
}

#[test]
fn all_15_chart_kinds_golden_invariants() {
    let series = vec![
        ChartSeries::new(
            "A",
            vec![
                DataPoint::new("Jan", 120.0),
                DataPoint::new("Feb", 180.0),
                DataPoint::new("Mar", 150.0),
                DataPoint::new("Apr", 220.0),
            ],
        ),
        ChartSeries::new(
            "B",
            vec![
                DataPoint::new("Jan", 80.0),
                DataPoint::new("Feb", 95.0),
                DataPoint::new("Mar", 110.0),
                DataPoint::new("Apr", 130.0),
            ],
        ),
    ];
    let candles = vec![
        Candle::new("D1", 100.0, 120.0, 95.0, 115.0),
        Candle::new("D2", 115.0, 125.0, 105.0, 108.0),
    ];
    let expected: &[(ChartKind, HitMode, usize)] = &[
        (ChartKind::Area, HitMode::CartesianX, 4),
        (ChartKind::StackedArea, HitMode::CartesianX, 4),
        (ChartKind::StackedAreaExpanded, HitMode::CartesianX, 4),
        (ChartKind::Line, HitMode::CartesianX, 4),
        (ChartKind::Bar, HitMode::CartesianX, 4),
        (ChartKind::StackedBar, HitMode::CartesianX, 4),
        (ChartKind::HorizontalBar, HitMode::CartesianY, 4),
        (ChartKind::DivergingBar, HitMode::CartesianX, 4),
        (ChartKind::Scatter, HitMode::CartesianX, 4),
        (ChartKind::Pie, HitMode::PolarSlice, 4),
        (ChartKind::Donut, HitMode::PolarSlice, 4),
        (ChartKind::Radar, HitMode::PolarRadar, 4),
        (ChartKind::RadialBar, HitMode::PolarRing, 4),
        (ChartKind::Sparkline, HitMode::CartesianX, 4),
        (ChartKind::Candlestick, HitMode::CartesianX, 2),
        (ChartKind::Waterfall, HitMode::CartesianX, 4),
    ];
    let hidden = BTreeSet::new();
    for &(kind, mode, buckets) in expected {
        let cfg = SceneConfig::default().with_kind(kind);
        let scene = build_chart_scene(&series, &candles, &hidden, &cfg);
        assert_eq!(scene.hit_mode, mode, "{kind:?} hit_mode mismatch");
        assert_eq!(scene.hit_buckets.len(), buckets, "{kind:?} bucket count");
        assert!(!scene.ops.is_empty(), "{kind:?} produced empty ops");
        for op in &scene.ops {
            if let SceneOp::Path { d, .. } = op {
                assert!(
                    !d.contains("NaN") && !d.contains("inf"),
                    "{kind:?} path invalid: {d}"
                );
            }
        }
    }
}

#[test]
fn hit_test_scene_index_matches_cartesian_x() {
    let series = vec![ChartSeries::new(
        "Rev",
        vec![
            DataPoint::new("Q1", 10.0),
            DataPoint::new("Q2", 40.0),
            DataPoint::new("Q3", 25.0),
            DataPoint::new("Q4", 80.0),
        ],
    )];
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &SceneConfig::default());
    for (expected_idx, bucket) in scene.hit_buckets.iter().enumerate() {
        let bx = bucket.x.unwrap();
        assert_eq!(hit_test_scene_index(&scene, bx, 100.0), Some(expected_idx));
    }
}

#[test]
fn line_and_area_scenes_split_on_nan_gaps() {
    let series = vec![ChartSeries::new(
        "Telemetry",
        vec![
            DataPoint::new("T1", 10.0),
            DataPoint::new("T2", 25.0),
            DataPoint::new("T3", f64::NAN),
            DataPoint::new("T4", 30.0),
            DataPoint::new("T5", 15.0),
        ],
    )];
    let hidden = BTreeSet::new();

    for kind in [ChartKind::Line, ChartKind::Area] {
        let cfg = SceneConfig::default().with_kind(kind).with_show_dots(true);
        let scene = build_chart_scene(&series, &[], &hidden, &cfg);
        let paths: Vec<&str> = scene
            .ops
            .iter()
            .filter_map(|op| match op {
                SceneOp::Path { d, .. } => Some(d.as_str()),
                _ => None,
            })
            .collect();
        assert!(!paths.is_empty());
        for d in paths {
            assert_eq!(d.matches('M').count(), 2, "{kind:?} must split on NaN: {d}");
            assert!(!d.contains("NaN") && !d.contains("inf"));
        }
        let dot_count = scene
            .ops
            .iter()
            .filter(|op| matches!(op, SceneOp::Circle { .. }))
            .count();
        assert_eq!(dot_count, 4, "{kind:?} must skip dot for NaN point");
        assert!(scene.hit_buckets[2].rows[0].py.is_none());
    }
}

#[test]
fn hit_test_polar_slice_ring_and_radar() {
    let series = vec![ChartSeries::new(
        "Share",
        vec![
            DataPoint::new("Alpha", 50.0),
            DataPoint::new("Beta", 30.0),
            DataPoint::new("Gamma", 20.0),
        ],
    )];
    let hidden = BTreeSet::new();

    let donut = build_chart_scene(
        &series,
        &[],
        &hidden,
        &SceneConfig::default().with_kind(ChartKind::Donut),
    );
    let b0 = &donut.hit_buckets[0];
    let mid_r = (b0.in_r.unwrap() + b0.out_r.unwrap()) * 0.5;
    let mid_rad = ((b0.start_deg.unwrap() + b0.end_deg.unwrap()) * 0.5).to_radians();
    let hx = donut.width * 0.5 + mid_r * mid_rad.cos();
    let hy = donut.height * 0.5 + mid_r * mid_rad.sin();
    assert_eq!(hit_test_scene_index(&donut, hx, hy), Some(0));

    let radial = build_chart_scene(
        &series,
        &[],
        &hidden,
        &SceneConfig::default().with_kind(ChartKind::RadialBar),
    );
    let r0 = &radial.hit_buckets[0];
    let r_hit = hit_test_scene_index(&radial, r0.x.unwrap(), r0.y.unwrap());
    assert_eq!(r_hit, Some(0));

    let radar = build_chart_scene(
        &series,
        &[],
        &hidden,
        &SceneConfig::default().with_kind(ChartKind::Radar),
    );
    let a1 = &radar.hit_buckets[1];
    let a_hit = hit_test_scene_index(&radar, a1.x.unwrap(), a1.y.unwrap());
    assert_eq!(a_hit, Some(1));
}

#[test]
fn polar_handles_nan_inf_zero_small_radar_and_radial_invariants() {
    let hidden = BTreeSet::new();

    // Radar with < 3 axes returns empty scene cleanly.
    let two_axes = vec![ChartSeries::new(
        "Small",
        vec![DataPoint::new("A", 1.0), DataPoint::new("B", 2.0)],
    )];
    let empty_radar = build_chart_scene(
        &two_axes,
        &[],
        &hidden,
        &SceneConfig::default().with_kind(ChartKind::Radar),
    );
    assert!(empty_radar.hit_buckets.is_empty());
    assert!(empty_radar.ops.is_empty());

    // Radar with small positive values (no hardcoded 10.0 floor) & NaN/Inf.
    let small_radar = vec![ChartSeries::new(
        "Small",
        vec![
            DataPoint::new("A", 0.2),
            DataPoint::new("B", f64::NAN),
            DataPoint::new("C", f64::INFINITY),
            DataPoint::new("D", 0.1),
        ],
    )];
    let r_sc = build_chart_scene(
        &small_radar,
        &[],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Radar)
            .with_show_grid(false)
            .with_show_axes(false),
    );
    let r_svg = r_sc.to_svg_string();
    assert!(!r_svg.contains("NaN") && !r_svg.contains("inf"));
    assert_eq!(
        r_sc.ops
            .iter()
            .filter(|op| matches!(op, SceneOp::Line { .. } | SceneOp::Text { .. }))
            .count(),
        0,
        "radar must honor show_grid=false & show_axes=false"
    );

    // RadialBar: semi-circle lower half returns None, in_r < out_r always, top-left PlotBox.
    let rad_series = vec![ChartSeries::new(
        "Health",
        vec![
            DataPoint::new("CPU", 0.0),
            DataPoint::new("RAM", 50.0),
            DataPoint::new("IO", f64::NAN),
            DataPoint::new("NET", 100.0),
        ],
    )];
    let rb = build_chart_scene(
        &rad_series,
        &[],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::RadialBar)
            .with_radial_semi(true),
    );
    assert!(rb.plot_box.x >= 0.0 && rb.plot_box.w > 0.0);
    let cx = rb.plot_box.x + rb.plot_box.w * 0.5;
    let cy = rb.plot_box.y + rb.plot_box.h * 0.5;
    assert!((cx - rb.width * 0.5).abs() < 1e-6);
    assert_eq!(hit_test_scene_index(&rb, cx, cy + 40.0), None);
    for b in &rb.hit_buckets {
        assert!(
            b.in_r.unwrap() < b.out_r.unwrap(),
            "in_r must be < out_r: {b:?}"
        );
    }
    // Zero and NaN rings should NOT emit sliver value arcs (only 4 track arcs + 2 value arcs).
    let path_count = rb
        .ops
        .iter()
        .filter(|op| matches!(op, SceneOp::Path { .. }))
        .count();
    assert_eq!(path_count, 6);
}

#[test]
fn dual_y_axis_scales_left_and_right_series_and_peak_callout_ignores_right() {
    let revenue = ChartSeries::new(
        "Revenue",
        vec![
            DataPoint::new("Q1", 100_000.0),
            DataPoint::new("Q2", 400_000.0),
            DataPoint::new("Q3", 250_000.0),
        ],
    );
    let margin = ChartSeries::new(
        "Margin %",
        vec![
            DataPoint::new("Q1", 12.0),
            DataPoint::new("Q2", 18.0),
            DataPoint::new("Q3", 24.0),
        ],
    )
    .with_y_axis(YAxisSide::Right);

    let cfg = SceneConfig::default()
        .with_kind(ChartKind::Line)
        .with_y_formatter(Some(ValueFormatter::new(|v| format!("${v:.0}"))))
        .with_y2_formatter(Some(ValueFormatter::new(|v| format!("{v:.0}%"))));
    let scene = build_chart_scene(&[revenue, margin], &[], &BTreeSet::new(), &cfg);

    let right_labels: Vec<&str> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            SceneOp::Text {
                x,
                text,
                align: TextAlign::Start,
                kind: TextKind::Axis,
                ..
            } if *x > scene.plot_box.x + scene.plot_box.w => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!right_labels.is_empty());
    assert!(right_labels.iter().all(|t| t.ends_with('%')));

    // Peak callout must report Left-axis sum ($400000), NOT $400018!
    let peak = compute_peak_callout(&scene).unwrap();
    assert!(peak.text.contains("$400000"), "got {}", peak.text);
    assert_eq!(scene.format_row_value(&scene.hit_buckets[2].rows[1]), "24%");
}

#[test]
fn right_only_dual_y_axis_has_no_duplicate_left_axis() {
    let only_right = vec![
        ChartSeries::new(
            "Margin %",
            vec![
                DataPoint::new("Q1", 10.0),
                DataPoint::new("Q2", 25.0),
                DataPoint::new("Q3", 40.0),
            ],
        )
        .with_y_axis(YAxisSide::Right),
    ];
    let scene = build_chart_scene(
        &only_right,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_y_formatter(Some(ValueFormatter::new(|v| format!("LEFT_{v:.0}"))))
            .with_y2_formatter(Some(ValueFormatter::new(|v| format!("{v:.0}%")))),
    );
    let left_axis_texts: Vec<&str> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            SceneOp::Text {
                text,
                align: TextAlign::End,
                kind: TextKind::Axis,
                ..
            } if text.starts_with("LEFT_") => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        left_axis_texts.is_empty(),
        "must not emit duplicate left axis: {left_axis_texts:?}"
    );
    let right_axis_texts: Vec<&str> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            SceneOp::Text {
                text,
                align: TextAlign::Start,
                kind: TextKind::Axis,
                ..
            } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!right_axis_texts.is_empty());
}

#[test]
fn horizontal_bar_negative_small_values_and_csv_headers() {
    let series = vec![ChartSeries::new(
        "Revenue",
        vec![
            DataPoint::new("APAC", -0.04),
            DataPoint::new("EMEA", 0.08),
            DataPoint::new("AMER", 0.02),
        ],
    )];
    let hidden = BTreeSet::new();
    let hb = build_chart_scene(
        &series,
        &[],
        &hidden,
        &SceneConfig::default().with_kind(ChartKind::HorizontalBar),
    );
    let csv_hb = to_csv_string(&hb);
    assert!(
        csv_hb.starts_with("Category,Revenue\n"),
        "CSV header must be series name: {csv_hb}"
    );
    // Negative bar tip must be left of positive bar tip.
    assert!(hb.hit_buckets[0].x.unwrap() < hb.hit_buckets[1].x.unwrap());

    for kind in [ChartKind::Pie, ChartKind::Donut] {
        let sc = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig::default().with_kind(kind),
        );
        let csv = to_csv_string(&sc);
        assert!(
            csv.starts_with("Category,Revenue\n"),
            "{kind:?} CSV header must be series name: {csv}"
        );
    }
}

#[test]
fn columnar_numeric_and_categorical_match_chart_series_and_support_lttb() {
    let xs = vec![0.0, 25.0, 100.0];
    let ys = vec![10.0, 20.0, 50.0];
    let num = NumericSeriesRef::try_new("Temp", &xs, &ys)
        .unwrap()
        .with_color("#22c55e")
        .with_y_axis(YAxisSide::Left);
    let series = vec![
        ChartSeries::new(
            "Temp",
            vec![
                DataPoint::new("0", 10.0),
                DataPoint::new("25", 20.0),
                DataPoint::new("100", 50.0),
            ],
        )
        .with_color("#22c55e"),
    ];
    let cfg = SceneConfig::default()
        .with_kind(ChartKind::Line)
        .with_x_scale(XScaleKind::Linear);
    let hidden = BTreeSet::new();
    let sc_pts = build_chart_scene(&series, &[], &hidden, &cfg);
    let sc_num = build_chart_scene_numeric(&[num], &hidden, &cfg);
    assert_eq!(sc_pts.hit_buckets.len(), sc_num.hit_buckets.len());
    for (a, b) in sc_pts.hit_buckets.iter().zip(sc_num.hit_buckets.iter()) {
        assert!((a.x.unwrap() - b.x.unwrap()).abs() < 1e-6);
        assert!((a.rows[0].py.unwrap() - b.rows[0].py.unwrap()).abs() < 1e-6);
    }

    // Large numeric series with max_points LTTB downsampling.
    let big_x: Vec<f64> = (0..1_000).map(|i| i as f64).collect();
    let big_y: Vec<f64> = (0..1_000).map(|i| (i as f64 * 0.05).sin() * 50.0).collect();
    let big_num = NumericSeriesRef::try_new("Wave", &big_x, &big_y).unwrap();
    let big_sc = build_chart_scene_numeric(
        &[big_num],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Area)
            .with_max_points(Some(40)),
    );
    assert_eq!(big_sc.hit_buckets.len(), 40);

    // CategoricalSeries via build_chart_scene_data.
    let labels = vec![Arc::from("Jan"), Arc::from("Feb"), Arc::from("Mar")];
    let cat = CategoricalSeries::try_new("Sales", labels, vec![30.0, 60.0, 45.0])
        .unwrap()
        .with_color("#f59e0b");
    let cat_sc = build_chart_scene_data(
        ChartData::CategoricalOwned(&[cat]),
        &hidden,
        &SceneConfig::default().with_kind(ChartKind::Bar),
    );
    assert_eq!(cat_sc.hit_buckets.len(), 3);
    assert_eq!(cat_sc.hit_buckets[1].label, "Feb");
    assert_eq!(cat_sc.hit_buckets[1].rows[0].raw, 60.0);
}

#[test]
fn brush_range_zooms_into_sub_window_and_refits_axes() {
    let series = vec![ChartSeries::new(
        "Traffic",
        vec![
            DataPoint::new("D1", 10.0),
            DataPoint::new("D2", 20.0),
            DataPoint::new("D3", 30.0),
            DataPoint::new("D4", 40.0),
            DataPoint::new("D5", 50.0),
        ],
    )];
    let scene = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_brush_range(Some((1, 3))),
    );
    let labels: Vec<&str> = scene.hit_buckets.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, vec!["D2", "D3", "D4"]);
    assert_eq!(scene.source_index_for(0), 1);
    assert_eq!(scene.source_index_for(2), 3);
}

#[test]
fn brush_zoom_before_lttb_reveals_full_resolution_detail() {
    let pts: Vec<DataPoint> = (0..1_000)
        .map(|i| DataPoint::new(format!("T{i}"), (i as f64 * 0.1).sin() * 100.0 + 200.0))
        .collect();
    let series = vec![ChartSeries::new("HighRes", pts)];

    let full = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_max_points(Some(50)),
    );
    assert_eq!(full.hit_buckets.len(), 50);
    let raw_lo = full.source_index_for(10);
    let raw_hi = full.source_index_for(20);
    assert!(raw_hi - raw_lo > 100);

    let zoomed = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_max_points(Some(50))
            .with_brush_range(Some((raw_lo, raw_hi))),
    );
    assert_eq!(zoomed.hit_buckets.len(), 50);
    assert_eq!(zoomed.source_index_for(0), raw_lo);
    assert_eq!(zoomed.source_index_for(49), raw_hi);

    let micro = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_max_points(Some(50))
            .with_brush_range(Some((200, 219))),
    );
    assert_eq!(micro.hit_buckets.len(), 20);
    assert_eq!(micro.hit_buckets[0].label, "T200");
    assert_eq!(micro.hit_buckets[19].label, "T219");
}

#[test]
fn adaptive_vs_auto_vs_none_downsample_modes() {
    let small: Vec<f64> = (0..1_000).map(|i| i as f64).collect();
    let large: Vec<f64> = (0..5_000)
        .map(|i| (i as f64 * 0.01).sin() * 100.0)
        .collect();
    let hidden = BTreeSet::new();

    // Auto preserves <= ADAPTIVE_AUTO_THRESHOLD (4,000) points at full resolution.
    let auto_small = build_chart_scene_numeric(
        &[NumericSeriesRef::from_y("S", &small)],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_downsample_mode(DownsampleMode::Auto)
            .with_max_points(None),
    );
    assert_eq!(auto_small.hit_buckets.len(), 1_000);

    // Auto caps > 4,000 points to a plot-width-derived budget when max_points is None.
    let auto_large = build_chart_scene_numeric(
        &[NumericSeriesRef::from_y("L", &large)],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_downsample_mode(DownsampleMode::Auto)
            .with_max_points(None),
    );
    assert!(auto_large.hit_buckets.len() < 5_000);
    assert!(auto_large.hit_buckets.len() >= 512);

    // Adaptive always applies a plot-width cap on continuous charts (even <= 4,000).
    let adapt_small = build_chart_scene_numeric(
        &[NumericSeriesRef::from_y("S", &small)],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_downsample_mode(DownsampleMode::Adaptive)
            .with_max_points(None),
    );
    assert!(adapt_small.hit_buckets.len() <= 1_000);
    assert!(adapt_small.hit_buckets.len() >= 256);

    // Adaptive downsamples > 4,000 points when max_points is None.
    let adapt_large = build_chart_scene_numeric(
        &[NumericSeriesRef::from_y("L", &large)],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_downsample_mode(DownsampleMode::Adaptive)
            .with_max_points(None),
    );
    assert!(adapt_large.hit_buckets.len() < 5_000);
    assert!(adapt_large.hit_buckets.len() >= 500);

    // DownsampleMode::None preserves everything even when max_points is set.
    let none_large = build_chart_scene_numeric(
        &[NumericSeriesRef::from_y("L", &large)],
        &hidden,
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_downsample_mode(DownsampleMode::None)
            .with_max_points(Some(50)),
    );
    assert_eq!(none_large.hit_buckets.len(), 5_000);
}

#[test]
fn multi_series_lttb_preserves_dual_scale_spikes_and_negative_troughs() {
    let n = 400;
    let mut big = vec![1_000_000.0; n];
    big[300] = 1_000_000.0 - 500_000.0; // negative trough on large scale
    let mut small = vec![1.0; n];
    small[120] = 2.0; // tiny absolute spike, huge relative spike on secondary scale

    let s1 = NumericSeriesRef::from_y("Big", &big);
    let s2 = NumericSeriesRef::from_y("Small%", &small).with_y_axis(YAxisSide::Right);

    let sc = build_chart_scene_numeric(
        &[s1, s2],
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_max_points(Some(40)),
    );
    assert_eq!(sc.hit_buckets.len(), 40);
    let min_big = sc
        .hit_buckets
        .iter()
        .map(|b| b.rows[0].raw)
        .fold(f64::INFINITY, f64::min);
    let max_small = sc
        .hit_buckets
        .iter()
        .map(|b| b.rows[1].raw)
        .fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(min_big, 500_000.0);
    assert_eq!(max_small, 2.0);
}

#[test]
fn candlestick_brush_before_aggregation_and_close_peak_callout() {
    let candles: Vec<Candle> = (0..100)
        .map(|i| {
            let base = 100.0 + i as f64;
            Candle::new(
                format!("C{i}"),
                base,
                if i == 42 { 999.0 } else { base + 5.0 },
                if i == 77 { 1.0 } else { base - 5.0 },
                base + 2.0,
            )
        })
        .collect();

    let agg = build_chart_scene(
        &[],
        &candles,
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Candlestick)
            .with_max_points(Some(20)),
    );
    assert_eq!(agg.hit_buckets.len(), 20);
    assert_eq!(agg.hit_buckets[0].rows[0].raw, 100.0);
    assert_eq!(agg.hit_buckets[19].rows[3].raw, 201.0);
    assert_eq!(agg.source_range_for(0, 19), (0, 99));

    // Peak callout must report Close price (201), NOT Open+High+Low+Close!
    let peak = compute_peak_callout(&agg).unwrap();
    assert!(peak.text.contains("201"), "got {}", peak.text);

    // Multi-level brush zoom into raw range [20..=39] slices BEFORE aggregation.
    let (r_lo, r_hi) = agg.source_range_for(4, 7);
    let zoomed = build_chart_scene(
        &[],
        &candles,
        &BTreeSet::new(),
        &SceneConfig::default()
            .with_kind(ChartKind::Candlestick)
            .with_max_points(Some(20))
            .with_brush_range(Some((r_lo, r_hi))),
    );
    assert_eq!(zoomed.hit_buckets.len(), r_hi - r_lo + 1);
    assert_eq!(zoomed.source_range_for(0, 0), (r_lo, r_lo));
    assert_eq!(zoomed.hit_buckets[0].label, format!("C{r_lo}"));
}

#[test]
fn svg_prefix_and_render_complexity_invariants() {
    let s1 = ChartSeries::new(
        "A",
        vec![DataPoint::new("Jan", 10.0), DataPoint::new("Feb", 30.0)],
    );
    let s2 = ChartSeries::new(
        "B",
        vec![DataPoint::new("Jan", 15.0), DataPoint::new("Feb", 25.0)],
    );
    let hidden = BTreeSet::new();
    let cfg = SceneConfig::default().with_kind(ChartKind::Area);
    let one = build_chart_scene(std::slice::from_ref(&s1), &[], &hidden, &cfg);
    let two = build_chart_scene(&[s1, s2], &[], &hidden, &cfg);
    assert!(two.render_complexity() > one.render_complexity());

    let svg_a = to_svg_string_with_prefix(&one, "chart-a");
    let svg_b = to_svg_string_with_prefix(&one, "chart-b");
    assert!(svg_a.contains("id=\"chart-a-"));
    assert!(svg_b.contains("id=\"chart-b-"));
    assert!(!svg_a.contains("chart-b-"));
    assert!(svg_a.contains("stroke-opacity=\"0.14\""));
}

#[test]
fn waterfall_cumulative_totals_connectors_and_brush_preserve_running_balance() {
    let series = vec![ChartSeries::new(
        "P&L",
        vec![
            DataPoint::new("Gross", 100_000.0),
            DataPoint::new("Discounts", -5_000.0),
            DataPoint::new("Refunds", -2_000.0),
            DataPoint::new("Gross Profit", 0.0),
            DataPoint::new("OpEx", -20_000.0),
            DataPoint::new("Tax", -8_000.0),
            DataPoint::new("Net Result", 0.0),
        ],
    )];
    let cfg = SceneConfig::new(ChartKind::Waterfall).with_waterfall_totals([3usize, 6usize]);
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &cfg);

    assert_eq!(scene.hit_buckets.len(), 7);
    // Delta steps record their signed delta as primary_value; Total/Subtotal bars use NaN so
    // SceneStats excludes them from sum/average/rank/share without double-counting.
    assert_eq!(scene.hit_buckets[0].primary_value, Some(100_000.0));
    assert_eq!(scene.hit_buckets[1].primary_value, Some(-5_000.0));
    assert_eq!(scene.hit_buckets[1].rows[1].raw, 95_000.0);
    assert!(scene.hit_buckets[3].primary_value.unwrap().is_nan());
    assert_eq!(scene.hit_buckets[3].rows[0].raw, 93_000.0);
    assert!(scene.hit_buckets[6].primary_value.unwrap().is_nan());
    assert_eq!(scene.hit_buckets[6].rows[0].raw, 65_000.0);
    assert!((scene.stats.sum_signed - 65_000.0).abs() < 1e-6);
    assert!((scene.stats.sum_abs - 135_000.0).abs() < 1e-6);
    assert_eq!(scene.stats.sorted_desc_totals.len(), 5);
    // Subtotal & final total emit 1 Total row; delta steps emit Delta + Total rows.
    assert_eq!(scene.hit_buckets[0].rows.len(), 2);
    assert_eq!(scene.hit_buckets[3].rows.len(), 1);
    assert_eq!(scene.hit_buckets[3].rows[0].name.as_ref(), "Total");

    // Dashed bridge connector lines must be emitted between consecutive bars.
    let dashed_connectors = scene
        .ops
        .iter()
        .filter(|op| {
            matches!(
                op,
                SceneOp::Line {
                    stroke: adoreka_charts_core::Paint::GridStrong,
                    dashed: true,
                    ..
                }
            )
        })
        .count();
    assert_eq!(dashed_connectors, 6);

    let svg = scene.to_svg_string();
    assert!(!svg.contains("NaN"));
    let csv = to_csv_string(&scene);
    assert!(csv.contains("Net Result"));

    // Brushing to the tail [4..=6] must still preserve the true cumulative running total (93k -> 65k).
    let zoomed = build_chart_scene(
        &series,
        &[],
        &BTreeSet::new(),
        &cfg.clone().with_brush_range(Some((4, 6))),
    );
    assert_eq!(zoomed.hit_buckets.len(), 3);
    assert_eq!(zoomed.hit_buckets[0].label, "OpEx");
    assert_eq!(zoomed.hit_buckets[0].primary_value, Some(-20_000.0));
    assert_eq!(zoomed.hit_buckets[0].rows[1].raw, 73_000.0);
    assert_eq!(zoomed.hit_buckets[2].label, "Net Result");
    assert!(zoomed.hit_buckets[2].primary_value.unwrap().is_nan());
    assert_eq!(zoomed.hit_buckets[2].rows[0].raw, 65_000.0);
}

#[test]
fn waterfall_analytics_uses_deltas_and_excludes_totals() {
    use adoreka_charts_core::compute_tooltip_analytics;

    let series = vec![ChartSeries::new(
        "P&L",
        vec![
            DataPoint::new("Revenue", 100.0),
            DataPoint::new("Cost", -40.0),
            DataPoint::new("Net", 0.0),
        ],
    )];
    let cfg = SceneConfig::new(ChartKind::Waterfall).with_waterfall_totals([2usize]);
    let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &cfg);

    // Stats must record signed deltas [100, -40] and exclude the Net total bar.
    assert_eq!(scene.stats.bucket_totals[0], 100.0);
    assert_eq!(scene.stats.bucket_totals[1], -40.0);
    assert!(scene.stats.bucket_totals[2].is_nan());
    assert!((scene.stats.sum_signed - 60.0).abs() < 1e-6);
    assert!((scene.stats.sum_abs - 140.0).abs() < 1e-6);
    assert_eq!(scene.stats.sorted_desc_totals, vec![100.0, -40.0]);

    let rev = compute_tooltip_analytics(&scene, &scene.hit_buckets[0]);
    assert_eq!(rev.cur_total, 100.0);
    assert_eq!(rev.rank, 1);
    assert_eq!(rev.count, 2);
    assert!((rev.share_of_all.unwrap() - (100.0 / 140.0 * 100.0)).abs() < 1e-6);

    let cost = compute_tooltip_analytics(&scene, &scene.hit_buckets[1]);
    assert_eq!(cost.cur_total, -40.0);
    assert_eq!(cost.rank, 2);
    assert_eq!(cost.count, 2);
    assert!((cost.share_of_all.unwrap() - (40.0 / 140.0 * 100.0)).abs() < 1e-6);

    let net = compute_tooltip_analytics(&scene, &scene.hit_buckets[2]);
    assert!(net.cur_total.is_nan());
    assert!(net.share_of_all.is_none());
    assert!(net.vs_avg_pct.is_none());
    assert_eq!(scene.hit_buckets[2].rows[0].raw, 60.0);
}

#[test]
fn candlestick_ohlc_bar_volume_pane_and_indicator_overlays() {
    use adoreka_charts_core::{
        CandleStyle, Paint, candle_bollinger_bands, candle_ema, candle_sma, heikin_ashi,
    };

    let candles: Vec<Candle> = (0..40)
        .map(|i| {
            let base = 100.0 + (i as f64) * 1.5 + ((i as f64) * 0.4).sin() * 4.0;
            Candle::new(format!("D{i}"), base, base + 5.0, base - 4.0, base + 2.0)
        })
        .collect();
    assert!(candles.iter().all(Candle::is_valid));
    let invalid = Candle::new("Bad", 100.0, 90.0, 110.0, 105.0);
    assert!(!invalid.is_valid());
    assert!(invalid.sanitized().is_valid());

    let volumes: Vec<f64> = (0..40).map(|i| 1_000.0 + (i as f64) * 250.0).collect();
    let sma5 = candle_sma(&candles, 5);
    let ema5 = candle_ema(&candles, 5);
    let [bb_up, bb_mid, bb_lo] = candle_bollinger_bands(&candles, 10, 2.0);
    let overlays = vec![sma5, ema5, bb_up, bb_mid, bb_lo];

    // 1. OHLC Bar style + Volume lower pane + 5 overlays
    let cfg = SceneConfig::new(ChartKind::Candlestick)
        .with_candle_style(CandleStyle::OhlcBar)
        .with_candle_volumes(volumes.clone())
        .with_size(640.0, 320.0);
    let scene = build_chart_scene(&overlays, &candles, &BTreeSet::new(), &cfg);
    assert_eq!(scene.hit_buckets.len(), 40);
    // Each bucket has 4 OHLC rows + 1 Volume row + 5 overlay rows = 10 rows.
    assert_eq!(scene.hit_buckets[20].rows.len(), 10);
    assert_eq!(scene.hit_buckets[20].rows[4].name.as_ref(), "Volume");
    assert_eq!(scene.hit_buckets[20].rows[4].raw, volumes[20]);
    assert_eq!(scene.hit_buckets[20].rows[5].name.as_ref(), "SMA(5)");
    assert!(scene.hit_buckets[20].rows[5].raw.is_finite());

    // OHLC bars emit 3 non-dashed lines per candle (stem + open tick + close tick).
    let ohlc_lines = scene
        .ops
        .iter()
        .filter(|op| {
            matches!(
                op,
                SceneOp::Line {
                    stroke: Paint::CandleUp | Paint::CandleDown,
                    ..
                }
            )
        })
        .count();
    assert_eq!(ohlc_lines, 40 * 3);

    // 2. Hiding an overlay series via hidden_series removes it from tooltip rows.
    let mut hidden = BTreeSet::new();
    hidden.insert("EMA(5)".to_string());
    let scene_hidden = build_chart_scene(&overlays, &candles, &hidden, &cfg);
    assert_eq!(scene_hidden.hit_buckets[20].rows.len(), 9);

    // 3. Aggregating candles sums volumes across each bucket and keeps overlays aligned.
    let agg_cfg = cfg.clone().with_max_points(Some(10));
    let agg = build_chart_scene(&overlays, &candles, &BTreeSet::new(), &agg_cfg);
    assert_eq!(agg.hit_buckets.len(), 10);
    let total_raw_vol: f64 = volumes.iter().sum();
    let total_agg_vol: f64 = agg.hit_buckets.iter().map(|b| b.rows[4].raw).sum();
    assert!((total_raw_vol - total_agg_vol).abs() < 1e-6);

    // 4. Heikin-Ashi candles render cleanly without NaN.
    let ha = heikin_ashi(&candles);
    let ha_scene = build_chart_scene(
        &[],
        &ha,
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Candlestick),
    );
    assert_eq!(ha_scene.hit_buckets.len(), 40);
    assert!(!ha_scene.to_svg_string().contains("NaN"));
}
