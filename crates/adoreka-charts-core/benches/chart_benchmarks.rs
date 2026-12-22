use std::collections::BTreeSet;
use std::hint::black_box;

use adoreka_charts_core::{
    Candle, ChartKind, ChartSeries, CurveKind, DataPoint, SceneConfig, build_area_band_path,
    build_chart_scene, build_curve_path, compute_tooltip_analytics, hit_test_scene_index,
    lttb_downsample,
};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};

fn synthetic_points(count: usize) -> Vec<DataPoint> {
    (0..count)
        .map(|i| {
            let x = i as f64;
            let value = 500.0 + (x * 0.017).sin() * 220.0 + (x * 0.003).cos() * 95.0;
            DataPoint::new(format!("P{i}"), value)
        })
        .collect()
}

fn synthetic_xy(count: usize) -> Vec<(f64, f64)> {
    (0..count)
        .map(|i| {
            let x = i as f64;
            (x, 120.0 + (x * 0.025).sin() * 60.0)
        })
        .collect()
}

fn bench_lttb_downsample(c: &mut Criterion) {
    let mut group = c.benchmark_group("lttb_downsample");
    for &size in &[1_000usize, 10_000, 100_000, 1_000_000, 5_000_000] {
        let pts = synthetic_points(size);
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(size), &pts, |b, data| {
            b.iter(|| lttb_downsample(black_box(data), black_box(200)));
        });
    }
    group.finish();
}

fn bench_scene_compilation(c: &mut Criterion) {
    let mut group = c.benchmark_group("build_chart_scene");
    let hidden = BTreeSet::new();
    let empty: &[Candle] = &[];

    for &size in &[1_000usize, 10_000, 50_000] {
        let series = vec![ChartSeries::new("Metric", synthetic_points(size))];
        group.throughput(Throughput::Elements(size as u64));

        for &(label, kind) in &[
            ("line", ChartKind::Line),
            ("area", ChartKind::Area),
            ("stacked_area", ChartKind::StackedArea),
            ("bar", ChartKind::Bar),
        ] {
            let cfg = SceneConfig {
                kind,
                curve: CurveKind::Monotone,
                show_labels: false,
                ..SceneConfig::default()
            };
            group.bench_with_input(BenchmarkId::new(label, size), &series, |b, s| {
                b.iter(|| {
                    build_chart_scene(black_box(s), black_box(empty), black_box(&hidden), &cfg)
                });
            });
        }
    }

    for &size in &[100_000usize, 1_000_000, 5_000_000] {
        let series = vec![ChartSeries::new("Metric", synthetic_points(size))];
        let cfg = SceneConfig {
            kind: ChartKind::Area,
            curve: CurveKind::Monotone,
            max_points: Some(200),
            show_labels: false,
            ..SceneConfig::default()
        };
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(BenchmarkId::new("area_lttb_200", size), &series, |b, s| {
            b.iter(|| build_chart_scene(black_box(s), black_box(empty), black_box(&hidden), &cfg));
        });
    }

    group.finish();
}

fn bench_curve_and_band_paths(c: &mut Criterion) {
    let mut group = c.benchmark_group("curve_paths");
    for &size in &[1_000usize, 10_000] {
        let pts = synthetic_xy(size);
        group.throughput(Throughput::Elements(size as u64));
        for &(label, curve) in &[
            ("monotone", CurveKind::Monotone),
            ("linear", CurveKind::Linear),
            ("step", CurveKind::Step),
        ] {
            group.bench_with_input(BenchmarkId::new(label, size), &pts, |b, data| {
                b.iter(|| build_curve_path(black_box(data), curve));
            });
        }
    }

    let top = synthetic_xy(1_000);
    let bot: Vec<(f64, f64)> = top.iter().map(|&(x, y)| (x, y + 35.0)).collect();
    group.throughput(Throughput::Elements(1_000));
    group.bench_function("area_band_monotone_1000", |b| {
        b.iter(|| build_area_band_path(black_box(&top), black_box(&bot), CurveKind::Monotone));
    });
    group.finish();
}

fn bench_hit_test_and_analytics(c: &mut Criterion) {
    let mut group = c.benchmark_group("hit_test_scene_index");
    let hidden = BTreeSet::new();

    for &size in &[1_000usize, 10_000, 100_000] {
        let series = vec![ChartSeries::new("Metric", synthetic_points(size))];
        let cfg = SceneConfig {
            kind: ChartKind::Line,
            curve: CurveKind::Linear,
            show_labels: false,
            ..SceneConfig::default()
        };
        let scene = build_chart_scene(&series, &[], &hidden, &cfg);
        let probe_x = scene.plot_box.x + scene.plot_box.w * 0.63;
        group.bench_with_input(BenchmarkId::from_parameter(size), &scene, |b, sc| {
            b.iter(|| hit_test_scene_index(black_box(sc), black_box(probe_x), black_box(120.0)));
        });
    }
    group.finish();

    let mut agroup = c.benchmark_group("tooltip_analytics");
    for &size in &[1_000usize, 10_000, 100_000] {
        let series = vec![ChartSeries::new("Metric", synthetic_points(size))];
        let cfg = SceneConfig {
            kind: ChartKind::Line,
            curve: CurveKind::Linear,
            show_labels: false,
            ..SceneConfig::default()
        };
        let scene = build_chart_scene(&series, &[], &hidden, &cfg);
        let mid_bucket = &scene.hit_buckets[size / 2];
        agroup.bench_with_input(BenchmarkId::from_parameter(size), &scene, |b, sc| {
            b.iter(|| compute_tooltip_analytics(black_box(sc), black_box(mid_bucket)));
        });
    }
    agroup.finish();
}

#[cfg(feature = "world-map")]
fn bench_world_map_projection(c: &mut Criterion) {
    use std::collections::HashMap;

    use adoreka_charts_core::world_map::{
        GeoLocation, MapCamera, MapProjection, MapRoute, RouteMode, build_world_map_scene,
        nearest_country, unproject_point,
    };

    let mut values = HashMap::new();
    values.insert("Malaysia".to_string(), 482_000.0);
    values.insert("United States of America".to_string(), 1_240_000.0);
    values.insert("India".to_string(), 612_000.0);
    let routes = vec![MapRoute {
        id: "kl-rtm".into(),
        from: GeoLocation::new("Port Klang", 101.3928, 3.0005),
        to: GeoLocation::new("Rotterdam", 4.4777, 51.9244),
        mode: RouteMode::Sea,
        label: Some("KL → Rotterdam".into()),
        color: None,
    }];

    let mut group = c.benchmark_group("world_map_177_countries");
    for &(label, proj) in &[
        ("flat", MapProjection::Flat),
        ("globe", MapProjection::Globe),
    ] {
        let cam = MapCamera::default();
        group.bench_function(label, |b| {
            b.iter(|| {
                build_world_map_scene(
                    black_box(proj),
                    black_box(cam),
                    880.0,
                    410.0,
                    black_box(&values),
                    black_box(&routes),
                    black_box(&[]),
                )
            });
        });
    }
    group.bench_function("nearest_country", |b| {
        b.iter(|| nearest_country(black_box(101.6869), black_box(3.139)));
    });
    group.bench_function("unproject_globe", |b| {
        let cam = MapCamera::default();
        b.iter(|| {
            unproject_point(
                black_box(510.0),
                black_box(220.0),
                MapProjection::Globe,
                black_box(cam),
                880.0,
                410.0,
            )
        });
    });
    group.finish();
}

#[cfg(not(feature = "world-map"))]
fn bench_world_map_projection(_c: &mut Criterion) {}

criterion_group!(
    benches,
    bench_lttb_downsample,
    bench_scene_compilation,
    bench_curve_and_band_paths,
    bench_hit_test_and_analytics,
    bench_world_map_projection
);
criterion_main!(benches);
