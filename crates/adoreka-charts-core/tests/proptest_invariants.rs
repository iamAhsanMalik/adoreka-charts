//! Property-based invariants (`proptest`) for `adoreka-charts-core`:
//! verifies zero `NaN`/`inf` leaks, monotonic X-sorting on unsorted continuous inputs,
//! `Scale::{Linear, Log, Time}` map/invert round-trips, `hit_test_scene_index` bounds,
//! log bar non-zero height, invalid-date fallback, and `StackedBar` negative stacking.

use std::collections::BTreeSet;

use adoreka_charts_core::{
    Candle, ChartKind, ChartSeries, DataPoint, NumericSeriesRef, Scale, SceneConfig, SceneOp,
    XScaleKind, YScaleKind, build_chart_scene, build_chart_scene_numeric, hit_test_scene_index,
    lttb_downsample_multi,
};
use proptest::prelude::*;

proptest! {
    #[test]
    fn scale_linear_and_log_round_trip(
        d_min in -1e6_f64..1e6_f64,
        span in 1e-3_f64..1e6_f64,
        t in 0.0_f64..=1.0_f64,
    ) {
        let d_max = d_min + span;
        let lin = Scale::Linear {
            domain_min: d_min,
            domain_max: d_max,
            range_start: 200.0,
            range_end: 20.0,
        };
        let v = d_min + t * span;
        let px = lin.map(v);
        prop_assert!(px.is_finite());
        let back = lin.invert(px);
        prop_assert!((back - v).abs() <= span * 1e-6 + 1e-6);

        let log_lo = d_min.abs().max(1e-3);
        let log_hi = log_lo * (10.0_f64).powf(1.0 + t * 4.0);
        let log = Scale::Log {
            base: 10.0,
            domain_min: log_lo,
            domain_max: log_hi,
            range_start: 200.0,
            range_end: 20.0,
        };
        let mid = (log_lo * log_hi).sqrt();
        let lpx = log.map(mid);
        prop_assert!(lpx.is_finite());
        let lback = log.invert(lpx);
        prop_assert!((lback - mid).abs() <= mid * 1e-4 + 1e-4);
    }

    #[test]
    fn unsorted_linear_and_stacked_bar_scenes_have_no_nan_and_valid_hit_tests(
        xs in prop::collection::vec(-500_i32..500_i32, 2..20),
        ys1 in prop::collection::vec(-1000.0_f64..1000.0_f64, 2..20),
        ys2 in prop::collection::vec(-1000.0_f64..1000.0_f64, 2..20),
        probe_t in 0.0_f64..=1.0_f64,
    ) {
        let len = xs.len().min(ys1.len()).min(ys2.len());
        let s1 = ChartSeries::new(
            "A",
            (0..len).map(|i| DataPoint::new(xs[i].to_string(), ys1[i])).collect(),
        );
        let s2 = ChartSeries::new(
            "B",
            (0..len).map(|i| DataPoint::new(xs[i].to_string(), ys2[i])).collect(),
        );
        let hidden = BTreeSet::new();

        for kind in [ChartKind::Line, ChartKind::Area, ChartKind::Bar, ChartKind::StackedBar] {
            let cfg = SceneConfig::new(kind).with_x_scale(XScaleKind::Linear);
            let scene = build_chart_scene(&[s1.clone(), s2.clone()], &[], &hidden, &cfg);

            // Hit buckets must be monotonically non-decreasing in X
            for pair in scene.hit_buckets.windows(2) {
                let x0 = pair[0].x.unwrap();
                let x1 = pair[1].x.unwrap();
                prop_assert!(x0 <= x1 + 1e-9, "buckets not sorted: {x0} > {x1}");
            }

            // No NaN or inf in any SVG path or standalone SVG export
            for op in &scene.ops {
                if let SceneOp::Path { d, .. } = op {
                    prop_assert!(!d.contains("NaN") && !d.contains("inf"));
                }
            }
            let svg = scene.to_svg_string();
            prop_assert!(!svg.contains("NaN") && !svg.contains("inf"));

            // Hit testing inside plot_box always returns a valid bucket index
            let px = scene.plot_box.x + probe_t * scene.plot_box.w;
            if let Some(idx) = hit_test_scene_index(&scene, px, scene.plot_box.y + 10.0) {
                prop_assert!(idx < scene.hit_buckets.len());
            }
        }
    }
}

#[test]
fn unsorted_time_series_sorts_buckets_and_hits_exact_date() {
    let s1 = ChartSeries::new(
        "A",
        vec![
            DataPoint::new("2026-01-20", 30.0),
            DataPoint::new("2026-01-05", 10.0),
            DataPoint::new("2026-01-12", 20.0),
        ],
    );
    let scene = build_chart_scene(
        &[s1],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Line).with_x_scale(XScaleKind::Time),
    );
    let labels: Vec<&str> = scene.hit_buckets.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, vec!["2026-01-05", "2026-01-12", "2026-01-20"]);
    for (idx, b) in scene.hit_buckets.iter().enumerate() {
        assert_eq!(hit_test_scene_index(&scene, b.x.unwrap(), 100.0), Some(idx));
    }
}

#[test]
fn invalid_dates_fall_back_gracefully_without_1970_epoch() {
    let s = ChartSeries::new(
        "Metrics",
        vec![
            DataPoint::new("NotADate", 10.0),
            DataPoint::new("AlsoBad", 20.0),
        ],
    );
    let scene = build_chart_scene(
        &[s],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Line).with_x_scale(XScaleKind::Time),
    );
    let svg = scene.to_svg_string();
    assert!(!svg.contains("1970"), "must not inject 1970 epoch: {svg}");
    assert!(svg.contains("NotADate"));
    assert!(svg.contains("AlsoBad"));
}

#[test]
fn log_bar_gives_smallest_bar_nonzero_height_and_time_bars_stay_in_plot_box() {
    let log_series = vec![ChartSeries::new(
        "Latency",
        vec![
            DataPoint::new("A", 100.0),
            DataPoint::new("B", 500.0),
            DataPoint::new("C", 1000.0),
        ],
    )];
    let log_scene = build_chart_scene(
        &log_series,
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Bar).with_y_scale(YScaleKind::log10()),
    );
    let min_bar_py = log_scene.hit_buckets[0].rows[0].py.unwrap();
    let baseline = log_scene.plot_box.y + log_scene.plot_box.h;
    assert!(
        baseline - min_bar_py > 10.0,
        "smallest log bar must have visible height (baseline={baseline}, py={min_bar_py})"
    );

    let time_bars = vec![ChartSeries::new(
        "Deploys",
        vec![
            DataPoint::new("2026-01-01", 10.0),
            DataPoint::new("2026-01-02", 25.0),
            DataPoint::new("2026-01-10", 15.0),
        ],
    )];
    let tb_scene = build_chart_scene(
        &time_bars,
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::Bar).with_x_scale(XScaleKind::Time),
    );
    let first_x = tb_scene.hit_buckets[0].x.unwrap();
    let last_x = tb_scene.hit_buckets[2].x.unwrap();
    assert!(
        first_x > tb_scene.plot_box.x + 1.0,
        "first bar must be inset"
    );
    assert!(
        last_x < tb_scene.plot_box.x + tb_scene.plot_box.w - 1.0,
        "last bar must be inset"
    );
}

#[test]
fn stacked_bar_preserves_negative_values_below_zero() {
    let s1 = ChartSeries::new("Profit", vec![DataPoint::new("Q1", 100.0)]);
    let s2 = ChartSeries::new("Loss", vec![DataPoint::new("Q1", -40.0)]);
    let scene = build_chart_scene(
        &[s1, s2],
        &[],
        &BTreeSet::new(),
        &SceneConfig::new(ChartKind::StackedBar),
    );
    assert_eq!(scene.hit_buckets[0].rows[0].raw, 100.0);
    assert_eq!(scene.hit_buckets[0].rows[1].raw, -40.0);
    let py_pos = scene.hit_buckets[0].rows[0].py.unwrap();
    let py_neg = scene.hit_buckets[0].rows[1].py.unwrap();
    assert!(
        py_neg > py_pos,
        "negative stack must extend below positive stack"
    );
}

proptest! {
    #[test]
    fn lttb_multi_preserves_length_endpoints_and_monotonic_indices(
        len in 10_usize..250,
        target in 3_usize..30,
        s1 in prop::collection::vec(-500.0_f64..500.0_f64, 250),
        s2 in prop::collection::vec(-5.0_f64..5.0_f64, 250),
    ) {
        let cap = target.min(len);
        let idxs = lttb_downsample_multi(
            len,
            2,
            |si, i| if si == 0 { s1[i] } else { s2[i] },
            cap,
        );
        prop_assert_eq!(idxs.len(), cap);
        prop_assert_eq!(idxs[0], 0);
        prop_assert_eq!(idxs[cap - 1], len - 1);
        for w in idxs.windows(2) {
            prop_assert!(w[0] < w[1], "indices must be strictly increasing: {:?}", w);
        }
    }

    #[test]
    fn candlestick_brush_and_ohlc_invariants(
        raw in prop::collection::vec((50.0_f64..200.0_f64, -10.0_f64..10.0_f64, 0.0_f64..15.0_f64, 0.0_f64..15.0_f64), 10..80),
        b_a in 0_usize..80,
        b_b in 0_usize..80,
        max_pts in 3_usize..20,
    ) {
        let candles: Vec<Candle> = raw
            .into_iter()
            .enumerate()
            .map(|(i, (open, delta, up, dn))| {
                let close = open + delta;
                let high = open.max(close) + up;
                let low = open.min(close) - dn;
                Candle::new(format!("C{i}"), open, high, low, close)
            })
            .collect();
        let n = candles.len();
        let lo = b_a.min(n - 1);
        let hi = b_b.min(n - 1);
        let sc = build_chart_scene(
            &[],
            &candles,
            &BTreeSet::new(),
            &SceneConfig::default()
                .with_kind(ChartKind::Candlestick)
                .with_brush_range(Some((lo, hi)))
                .with_max_points(Some(max_pts)),
        );
        let expected_lo = if lo != hi { lo.min(hi) } else { 0 };
        let expected_hi = if lo != hi { lo.max(hi) } else { n - 1 };
        let (src_lo, src_hi) = sc.source_range_for(0, sc.hit_buckets.len() - 1);
        prop_assert_eq!(src_lo, expected_lo);
        prop_assert_eq!(src_hi, expected_hi);
        for b in &sc.hit_buckets {
            let open = b.rows[0].raw;
            let high = b.rows[1].raw;
            let low = b.rows[2].raw;
            let close = b.rows[3].raw;
            prop_assert!(high + 1e-9 >= open.max(close));
            prop_assert!(low - 1e-9 <= open.min(close));
            prop_assert_eq!(b.primary_value, Some(close));
        }
    }

    #[test]
    fn numeric_series_ref_matches_chart_series_positions(
        vals in prop::collection::vec(-1000.0_f64..1000.0_f64, 3..30),
    ) {
        let xs: Vec<f64> = (0..vals.len()).map(|i| i as f64 * 2.5).collect();
        let owned = [ChartSeries::new(
            "S",
            xs.iter()
                .zip(vals.iter().copied())
                .map(|(&x, y)| DataPoint::new(format!("{x}"), y))
                .collect(),
        )];
        let nref = [NumericSeriesRef::try_new("S", &xs, &vals).unwrap()];
        let cfg = SceneConfig::default()
            .with_kind(ChartKind::Line)
            .with_x_scale(XScaleKind::Linear);
        let hidden = BTreeSet::new();
        let a = build_chart_scene(&owned, &[], &hidden, &cfg);
        let b = build_chart_scene_numeric(&nref, &hidden, &cfg);
        prop_assert_eq!(a.hit_buckets.len(), b.hit_buckets.len());
        for (ba, bb) in a.hit_buckets.iter().zip(b.hit_buckets.iter()) {
            prop_assert!((ba.x.unwrap() - bb.x.unwrap()).abs() < 1e-6);
            prop_assert!((ba.rows[0].py.unwrap() - bb.rows[0].py.unwrap()).abs() < 1e-6);
        }
    }

    #[test]
    fn waterfall_running_total_invariants(
        deltas in prop::collection::vec(-500.0_f64..500.0_f64, 2..25),
        total_mask in prop::collection::vec(any::<bool>(), 2..25),
    ) {
        let len = deltas.len().min(total_mask.len());
        let deltas = &deltas[..len];
        let totals: BTreeSet<usize> = total_mask[..len]
            .iter()
            .enumerate()
            .filter_map(|(i, &is_t)| is_t.then_some(i))
            .collect();

        let steps = adoreka_charts_core::compute_waterfall_steps(deltas, &totals);
        prop_assert_eq!(steps.len(), len);
        let mut expected_running = 0.0_f64;
        for (i, step) in steps.iter().enumerate() {
            if totals.contains(&i) {
                prop_assert_eq!(step.start, 0.0);
                prop_assert!((step.end - expected_running).abs() <= 1e-9);
            } else {
                prop_assert!((step.start - expected_running).abs() <= 1e-9);
                expected_running += deltas[i];
                prop_assert!((step.end - expected_running).abs() <= 1e-9);
            }
        }

        let series = vec![ChartSeries::new(
            "Bridge",
            deltas
                .iter()
                .enumerate()
                .map(|(i, &v)| DataPoint::new(format!("S{i}"), v))
                .collect(),
        )];
        let cfg = SceneConfig::new(ChartKind::Waterfall).with_waterfall_totals(totals);
        let sc = build_chart_scene(&series, &[], &BTreeSet::new(), &cfg);
        prop_assert_eq!(sc.hit_buckets.len(), len);
        let svg = sc.to_svg_string();
        prop_assert!(!svg.contains("NaN"));
    }

    #[test]
    fn bollinger_and_moving_average_invariants(
        vals in prop::collection::vec(-1e6_f64..1e6_f64, 1..40),
        period in 1usize..12usize,
    ) {
        let s = adoreka_charts_core::sma(&vals, period);
        let e = adoreka_charts_core::ema(&vals, period);
        let bb = adoreka_charts_core::bollinger_bands(&vals, period, 2.0);
        prop_assert_eq!(s.len(), vals.len());
        prop_assert_eq!(e.len(), vals.len());
        prop_assert_eq!(bb.upper.len(), vals.len());
        prop_assert_eq!(bb.middle.len(), vals.len());
        prop_assert_eq!(bb.lower.len(), vals.len());

        let vmin = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let vmax = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        for i in 0..vals.len() {
            if i + 1 < period {
                prop_assert!(s[i].is_nan());
                prop_assert!(e[i].is_nan());
                prop_assert!(bb.middle[i].is_nan());
            } else {
                prop_assert!(s[i].is_finite() && s[i] >= vmin - 1e-6 && s[i] <= vmax + 1e-6);
                prop_assert!(e[i].is_finite() && e[i] >= vmin - 1e-6 && e[i] <= vmax + 1e-6);
                prop_assert!(bb.lower[i] <= bb.middle[i] + 1e-6);
                prop_assert!(bb.middle[i] <= bb.upper[i] + 1e-6);
            }
        }
    }
}
