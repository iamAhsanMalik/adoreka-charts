//! Pure-Rust numerical algorithms: Heckbert nice ticks, index-only single/multi-series LTTB
//! downsampling, single-buffer Fritsch–Butland monotone cubic Hermite splines, and safe
//! fixed-point SVG path geometry builders.

mod curves;
mod financial;
mod fmt;
mod lttb;
mod shapes;

pub use curves::{build_area_band_path, build_curve_path};
pub use financial::{
    BollingerBands, WaterfallStep, WaterfallStepKind, bollinger_bands, candle_bollinger_bands,
    candle_ema, candle_sma, compute_waterfall_steps, ema, heikin_ashi, sma,
};
#[cfg(feature = "world-map")]
pub(crate) use fmt::push_f64_1;
pub(crate) use fmt::push_f64_2;
pub use lttb::{
    lttb_downsample, lttb_downsample_by, lttb_downsample_indices, lttb_downsample_multi, nice_ticks,
};
pub use shapes::{donut_arc_path, rect_path, rounded_bar_path, rounded_right_bar_path};

#[cfg(test)]
mod tests {
    use crate::data::{CurveKind, DataPoint};

    use super::*;

    #[test]
    fn fast_fixed_point_formatters_match_std() {
        for &v in &[0.0, -0.0, 0.05, -0.05, 12.345, -987.654, 123456.78] {
            let mut s2 = String::new();
            push_f64_2(&mut s2, v);
            let parsed2: f64 = s2.parse().unwrap();
            assert!((parsed2 - v).abs() <= 0.011, "s2={s2} v={v}");
            #[cfg(feature = "world-map")]
            {
                let mut s1 = String::new();
                push_f64_1(&mut s1, v);
                let parsed1: f64 = s1.parse().unwrap();
                assert!((parsed1 - v).abs() <= 0.11, "s1={s1} v={v}");
            }
        }
    }

    #[test]
    fn test_nice_ticks_covers_range_and_edges() {
        let t = nice_ticks(0.0, 93.0, 5);
        assert!(t.first().copied().unwrap() <= 0.0);
        assert!(t.last().copied().unwrap() >= 93.0);

        let huge_eq = nice_ticks(1e20, 1e20, 4);
        assert!(!huge_eq.is_empty());

        let huge_span = nice_ticks(-1e308, 1e308, 4);
        assert!(huge_span.len() >= 2);
        assert!(*huge_span.first().unwrap() <= -1e308);
        assert!(*huge_span.last().unwrap() >= 1e308);

        let all_zero = nice_ticks(0.0, 0.0, 4);
        assert_eq!(*all_zero.first().unwrap(), 0.0);
        assert!(*all_zero.last().unwrap() >= 10.0);

        let nan_case = nice_ticks(50.0, f64::NAN, 4);
        assert!(!nan_case.is_empty());
    }

    #[test]
    fn test_lttb_preserves_endpoints_and_handles_nan() {
        let pts: Vec<DataPoint> = (0..200)
            .map(|i| {
                let v = if i == 50 {
                    f64::NAN
                } else {
                    (i as f64).sin() * 100.0
                };
                DataPoint::new(format!("P{i}"), v)
            })
            .collect();
        let ds = lttb_downsample(&pts, 20);
        assert_eq!(ds.len(), 20);
        assert_eq!(ds[0].label, "P0");
        assert_eq!(ds[19].label, "P199");
        assert_eq!(lttb_downsample(&pts, 0).len(), 0);
        assert_eq!(lttb_downsample(&pts, 2).len(), 2);
    }

    #[test]
    fn lttb_multi_normalizes_dual_scale_and_preserves_secondary_spike() {
        let n = 200;
        let big: Vec<f64> = (0..n).map(|i| 1_000_000.0 + (i as f64) * 10.0).collect();
        let mut small: Vec<f64> = vec![1.0; n];
        small[97] = 5.0; // Huge spike on normalized scale, tiny in absolute units.
        let constant: Vec<f64> = vec![42.0; n];
        let all_nan: Vec<f64> = vec![f64::NAN; n];

        let idxs = lttb_downsample_multi(
            n,
            4,
            |s, i| match s {
                0 => big[i],
                1 => small[i],
                2 => constant[i],
                _ => all_nan[i],
            },
            20,
        );
        assert_eq!(idxs.len(), 20);
        assert_eq!(idxs[0], 0);
        assert_eq!(idxs[19], n - 1);
        assert!(idxs.contains(&97), "secondary spike must be kept: {idxs:?}");
    }

    #[test]
    fn test_monotone_curve_handles_duplicates_and_non_monotonic() {
        let path = build_curve_path(
            &[(0.0, 10.0), (50.0, 40.0), (100.0, 20.0)],
            CurveKind::Monotone,
        );
        assert!(path.starts_with("M0.00 10.00"));
        assert!(path.contains('C'));

        let non_mono = build_curve_path(
            &[(0.0, 0.0), (20.0, 10.0), (10.0, 20.0)],
            CurveKind::Monotone,
        );
        assert!(!non_mono.contains("NaN"));
        assert!(non_mono.contains('L'));

        let dup_x = build_curve_path(
            &[(0.0, 0.0), (10.0, 100.0), (10.0, 0.0), (20.0, 50.0)],
            CurveKind::Monotone,
        );
        assert!(!dup_x.contains("NaN"));
    }

    #[test]
    fn stacked_area_band_reverses_monotone_cubics_without_seams() {
        let bot = [(0.0, 100.0), (50.0, 100.0), (100.0, 100.0), (150.0, 100.0)];
        let mid = [(0.0, 60.0), (50.0, 45.0), (100.0, 70.0), (150.0, 50.0)];
        let top = [(0.0, 20.0), (50.0, 10.0), (100.0, 30.0), (150.0, 15.0)];

        let lower_band = build_area_band_path(&mid, &bot, CurveKind::Monotone);
        let upper_band = build_area_band_path(&top, &mid, CurveKind::Monotone);

        let lower_top_part = lower_band.split(" L").next().unwrap();
        let upper_bot_part = upper_band
            .split(" L")
            .nth(1)
            .unwrap()
            .trim_end_matches(" Z");

        let parse_cubics = |segment: &str| -> Vec<[(f64, f64); 3]> {
            segment
                .split(" C")
                .skip(1)
                .map(|c| {
                    let mut pairs = c.split(',').map(|pair| {
                        let mut nums = pair.split_whitespace();
                        let x: f64 = nums.next().unwrap().parse().unwrap();
                        let y: f64 = nums.next().unwrap().parse().unwrap();
                        (x, y)
                    });
                    [
                        pairs.next().unwrap(),
                        pairs.next().unwrap(),
                        pairs.next().unwrap(),
                    ]
                })
                .collect()
        };

        let lower_top_cubics = parse_cubics(lower_top_part);
        let upper_bot_cubics = parse_cubics(upper_bot_part);
        assert_eq!(lower_top_cubics.len(), 3);
        assert_eq!(upper_bot_cubics.len(), 3);

        for (i, fwd) in lower_top_cubics.iter().enumerate() {
            let rev = upper_bot_cubics[2 - i];
            assert_eq!(fwd[0], rev[1], "cp1 must match reversed cp2 at seg {i}");
            assert_eq!(fwd[1], rev[0], "cp2 must match reversed cp1 at seg {i}");
            assert_eq!(mid[i], rev[2], "reversed endpoint must match mid[{i}]");
        }
        assert!(upper_band.ends_with(" Z"));
        assert!(!upper_band.contains("NaN"));
    }

    #[test]
    fn curve_path_splits_on_nan_gaps() {
        let pts = [
            (0.0, 10.0),
            (10.0, 20.0),
            (20.0, f64::NAN),
            (30.0, 15.0),
            (40.0, 5.0),
        ];
        let d = build_curve_path(&pts, CurveKind::Linear);
        assert_eq!(d.matches('M').count(), 2, "NaN gap: {d}");
        assert!(!d.contains("NaN"));

        let bot = [
            (0.0, 50.0),
            (10.0, 50.0),
            (20.0, f64::NAN),
            (30.0, 50.0),
            (40.0, 50.0),
        ];
        let band = build_area_band_path(&pts, &bot, CurveKind::Monotone);
        assert_eq!(band.matches('M').count(), 2, "Area NaN gap: {band}");
        assert_eq!(band.matches(" Z").count(), 2);
        assert!(!band.contains("NaN"));
    }

    #[test]
    fn shapes_guard_non_finite_and_small_dimensions() {
        assert!(rect_path(0.0, f64::NAN, 10.0, 20.0).is_empty());
        assert!(rect_path(0.0, 0.0, 0.2, 20.0).is_empty());
        assert_eq!(
            rect_path(10.0, 20.0, 30.0, 50.0),
            "M10.00 20.00 L40.00 20.00 L40.00 50.00 L10.00 50.00 Z"
        );
        assert!(rounded_bar_path(f64::INFINITY, 0.0, 10.0, 20.0, 4.0).is_empty());
        assert!(rounded_right_bar_path(0.0, 0.0, 10.0, f64::NAN, 4.0).is_empty());
        assert!(donut_arc_path(0.0, 0.0, 10.0, f64::NAN, 0.0, 90.0).is_empty());
        assert!(donut_arc_path(0.0, 0.0, 0.0, 0.0, 0.0, 90.0).is_empty());
    }

    #[test]
    fn lttb_multi_handles_zero_series_and_sub_picoscale_values() {
        assert!(lttb_downsample_multi(100, 0, |_, _| panic!("must not call y_at"), 10).is_empty());
        let n = 100usize;
        let tiny_idx = lttb_downsample_multi(
            n,
            2,
            |s, i| {
                if s == 0 {
                    if i == 50 { 5e-15 } else { 0.0 }
                } else {
                    0.0
                }
            },
            10,
        );
        assert_eq!(tiny_idx.len(), 10);
        assert!(tiny_idx.contains(&50));
    }
}
