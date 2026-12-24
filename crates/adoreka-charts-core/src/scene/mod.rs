//! Unified Scene Intermediate Representation (`SceneIr`) facade.
//!
//! Compiles [`ChartData`] (`ChartSeries`, zero-copy [`NumericSeriesRef`], `CategoricalSeries`,
//! or OHLC [`Candle`] slices) into a renderer-agnostic [`SceneIr`] with typed [`Paint`] tokens,
//! first-class [`Scale`] math, dual Y-axes, brush-before-LTTB slicing, reference overlays,
//! standalone SVG/CSV export, `O(log N)` hit-testing, and precomputed tooltip analytics.

mod analytics;
mod anchor;
#[cfg(feature = "candlestick")]
mod candlestick;
#[cfg(feature = "cartesian")]
mod cartesian;
mod config;
pub mod export;
mod format;
mod ir;
#[cfg(any(feature = "cartesian", feature = "candlestick"))]
mod layout;
#[cfg(any(feature = "cartesian", feature = "candlestick"))]
mod overlays;
#[cfg(feature = "polar")]
mod polar;
pub mod scale;
mod time;

#[cfg(any(feature = "cartesian", feature = "polar"))]
use std::borrow::Cow;
use std::collections::BTreeSet;
#[cfg(any(feature = "cartesian", feature = "polar"))]
use std::sync::Arc;

pub use analytics::{
    compute_peak_callout, compute_tooltip_analytics, hit_test_scene, hit_test_scene_index,
};
pub use anchor::{BrushAnchor, capture_brush_anchor, resolve_brush_anchor, resolve_brush_labels};
pub use config::{JoinDuplicatePolicy, SceneConfig};
pub use export::{to_csv_string, to_svg_string, to_svg_string_with_prefix};
#[cfg(any(feature = "cartesian", feature = "polar", feature = "candlestick"))]
pub(crate) use format::format_opt;
pub use format::{ValueFormatter, format_compact_number};
pub(crate) use ir::empty_scene;
pub use ir::{
    ADAPTIVE_AUTO_THRESHOLD, HitBucket, HitMode, LinearGradientDef, Paint, PeakCallout, PlotBox,
    SceneIr, SceneOp, SceneStats, SceneWarning, TextAlign, TextKind, TooltipAnalytics, TooltipRow,
    should_use_canvas,
};
pub use scale::{
    ReferenceBand, ReferenceLine, Scale, ScaleDomain, XScaleKind, YScaleKind, log_ticks,
};
pub use time::{format_timestamp_ms, parse_timestamp_ms, time_ticks};

#[cfg(any(feature = "cartesian", feature = "polar", feature = "candlestick"))]
use crate::data::DownsampleMode;
use crate::data::{Candle, ChartData, ChartKind, ChartSeries, NumericSeriesRef};
#[cfg(any(feature = "cartesian", feature = "polar"))]
use crate::data::{DEFAULT_PALETTE, DataPoint, YAxisSide};
#[cfg(any(feature = "cartesian", feature = "polar"))]
use crate::math::lttb_downsample_by;

#[cfg(any(feature = "cartesian", feature = "polar"))]
#[derive(Debug, Clone)]
pub(crate) enum SeriesSource<'a> {
    Points(Cow<'a, [DataPoint]>),
    Numeric(NumericSeriesRef<'a>),
    Categorical(crate::data::CategoricalSeriesRef<'a>),
}

#[cfg(any(feature = "cartesian", feature = "polar"))]
impl<'a> SeriesSource<'a> {
    #[inline]
    pub fn len(&self) -> usize {
        match self {
            Self::Points(pts) => pts.len(),
            Self::Numeric(num) => num.len(),
            Self::Categorical(cat) => cat.len(),
        }
    }

    #[cfg(feature = "polar")]
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn value_at(&self, i: usize) -> f64 {
        match self {
            Self::Points(pts) => pts.get(i).map(|p| p.value).unwrap_or(f64::NAN),
            Self::Numeric(num) => num.y().get(i).copied().unwrap_or(f64::NAN),
            Self::Categorical(cat) => cat.values().get(i).copied().unwrap_or(f64::NAN),
        }
    }

    #[inline]
    pub fn point_color(&self, i: usize) -> Option<&str> {
        match self {
            Self::Points(pts) => pts.get(i).and_then(|p| p.color.as_deref()),
            Self::Numeric(_) | Self::Categorical(_) => None,
        }
    }

    /// Returns a borrowed label slice for `Points`/`Categorical`, or lazily formats the X value
    /// for `Numeric` without allocating a per-point `Vec<String>`.
    #[inline]
    pub fn label_str(&self, i: usize) -> Cow<'_, str> {
        match self {
            Self::Points(pts) => pts
                .get(i)
                .map(|p| Cow::Borrowed(p.label.as_str()))
                .unwrap_or_else(|| Cow::Owned((i + 1).to_string())),
            Self::Categorical(cat) => cat
                .labels()
                .get(i)
                .map(Cow::Borrowed)
                .unwrap_or_else(|| Cow::Owned((i + 1).to_string())),
            Self::Numeric(num) => match num.x() {
                Some(xs) => xs
                    .get(i)
                    .map(|v| Cow::Owned(v.to_string()))
                    .unwrap_or_else(|| Cow::Owned((i + 1).to_string())),
                None => Cow::Owned(i.to_string()),
            },
        }
    }
}

#[cfg(any(feature = "cartesian", feature = "polar"))]
pub(crate) struct VisibleSeries<'a> {
    pub name: Arc<str>,
    pub color: Arc<str>,
    pub source: SeriesSource<'a>,
    #[cfg(feature = "cartesian")]
    pub y_axis: YAxisSide,
}

#[cfg(any(feature = "cartesian", feature = "polar"))]
pub(crate) fn palette_color(palette: &[String], idx: usize) -> String {
    if palette.is_empty() {
        DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string()
    } else {
        palette[idx % palette.len()].clone()
    }
}

#[cfg(any(feature = "cartesian", feature = "polar"))]
fn maybe_downsample_source<'a>(source: SeriesSource<'a>, cap: usize) -> SeriesSource<'a> {
    if cap < 3 || source.len() <= cap {
        return source;
    }
    let idxs = lttb_downsample_by(source.len(), |i| source.value_at(i), cap);
    let pts = idxs
        .into_iter()
        .map(|i| {
            let mut p = DataPoint::new(source.label_str(i).into_owned(), source.value_at(i));
            if let Some(c) = source.point_color(i) {
                p.color = Some(c.to_string());
            }
            p
        })
        .collect();
    SeriesSource::Points(Cow::Owned(pts))
}

#[inline]
fn hit_mode_for_kind(kind: ChartKind) -> HitMode {
    match kind {
        ChartKind::Pie | ChartKind::Donut => HitMode::PolarSlice,
        ChartKind::HorizontalBar => HitMode::CartesianY,
        ChartKind::Radar => HitMode::PolarRadar,
        ChartKind::RadialBar => HitMode::PolarRing,
        _ => HitMode::CartesianX,
    }
}

#[inline]
fn sanitize_dimensions(cfg: &SceneConfig) -> (f64, f64) {
    let w = if cfg.width.is_finite() {
        cfg.width.clamp(120.0, 16_384.0)
    } else {
        560.0
    };
    let h = if cfg.height.is_finite() {
        cfg.height.clamp(60.0, 16_384.0)
    } else {
        240.0
    };
    (w, h)
}

#[cfg(any(feature = "cartesian", feature = "candlestick"))]
pub(crate) fn resolve_downsample_cap(
    mode: DownsampleMode,
    max_points: Option<usize>,
    plot_w: f64,
    len: usize,
    chart_supports_auto: bool,
    min_cap: usize,
) -> Option<usize> {
    match mode {
        DownsampleMode::None => None,
        DownsampleMode::Auto => {
            if !chart_supports_auto {
                return None;
            }
            if let Some(cap) = max_points {
                (cap >= min_cap && len > cap).then_some(cap)
            } else if len > ADAPTIVE_AUTO_THRESHOLD {
                let adaptive = (plot_w * 2.0).round().clamp(512.0, 2048.0) as usize;
                (len > adaptive).then_some(adaptive)
            } else {
                None
            }
        }
        DownsampleMode::Adaptive => {
            if !chart_supports_auto {
                return None;
            }
            if let Some(cap) = max_points {
                (cap >= min_cap && len > cap).then_some(cap)
            } else {
                let adaptive = (plot_w * 2.0).round().clamp(256.0, 2048.0) as usize;
                (len > adaptive).then_some(adaptive)
            }
        }
        DownsampleMode::Lttb => {
            let cap =
                max_points.unwrap_or_else(|| (plot_w * 2.0).round().clamp(256.0, 2048.0) as usize);
            (cap >= min_cap && len > cap).then_some(cap)
        }
    }
}

/// Compiles unified [`ChartData`] (`Series`, zero-copy `Numeric`, `Categorical`, or `Candles`)
/// and [`SceneConfig`] into a renderer-agnostic [`SceneIr`].
///
/// Direct `Numeric` and `Categorical` paths avoid per-point `String` allocations entirely.
#[must_use]
pub fn build_chart_scene_data(
    data: ChartData<'_>,
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> SceneIr {
    let (w, h) = sanitize_dimensions(cfg);

    if let ChartData::Candles(candles) = data {
        if cfg.kind != ChartKind::Candlestick {
            return empty_scene(w, h, hit_mode_for_kind(cfg.kind)).finalize_stats();
        }
        #[cfg(feature = "candlestick")]
        {
            return candlestick::build_candlestick_scene(candles, &[], hidden_series, w, h, cfg)
                .finalize_stats();
        }
        #[cfg(not(feature = "candlestick"))]
        {
            let _ = candles;
            return empty_scene(w, h, HitMode::CartesianX).finalize_stats();
        }
    }

    if cfg.kind == ChartKind::Candlestick {
        return empty_scene(w, h, HitMode::CartesianX).finalize_stats();
    }

    #[cfg(not(any(feature = "cartesian", feature = "polar")))]
    {
        let _ = (data, hidden_series);
        return empty_scene(w, h, hit_mode_for_kind(cfg.kind)).finalize_stats();
    }

    #[cfg(any(feature = "cartesian", feature = "polar"))]
    {
        let is_cartesian_x = !matches!(
            cfg.kind,
            ChartKind::Pie | ChartKind::Donut | ChartKind::Radar | ChartKind::RadialBar
        );
        let lttb_cap = if !is_cartesian_x && cfg.downsample_mode == DownsampleMode::Lttb {
            Some(cfg.max_points.unwrap_or_else(|| {
                ((w - 64.0).max(40.0) * 2.0).round().clamp(256.0, 2048.0) as usize
            }))
            .filter(|&c| c >= 3)
        } else {
            None
        };

        fn make_visible<'a>(
            idx: usize,
            name: &str,
            color: Option<&str>,
            y_axis: YAxisSide,
            source: SeriesSource<'a>,
            palette: &[String],
            lttb_cap: Option<usize>,
        ) -> VisibleSeries<'a> {
            let color_arc: Arc<str> = match color {
                Some(c) => Arc::from(c),
                None => Arc::from(palette_color(palette, idx)),
            };
            let source = match lttb_cap {
                Some(cap) => maybe_downsample_source(source, cap),
                None => source,
            };
            #[cfg(not(feature = "cartesian"))]
            let _ = y_axis;
            VisibleSeries {
                name: Arc::from(name),
                color: color_arc,
                source,
                #[cfg(feature = "cartesian")]
                y_axis,
            }
        }

        let visible: Vec<VisibleSeries<'_>> = match data {
            ChartData::Series(series) => series
                .iter()
                .enumerate()
                .filter(|(_, s)| !hidden_series.contains(&s.name))
                .map(|(idx, s)| {
                    make_visible(
                        idx,
                        &s.name,
                        s.color.as_deref(),
                        s.y_axis,
                        SeriesSource::Points(Cow::Borrowed(s.points.as_slice())),
                        &cfg.palette,
                        lttb_cap,
                    )
                })
                .collect(),
            ChartData::Numeric(series) => series
                .iter()
                .enumerate()
                .filter(|(_, s)| !hidden_series.contains(s.name()))
                .map(|(idx, s)| {
                    make_visible(
                        idx,
                        s.name(),
                        s.color(),
                        s.y_axis(),
                        SeriesSource::Numeric(*s),
                        &cfg.palette,
                        lttb_cap,
                    )
                })
                .collect(),
            ChartData::NumericOwned(series) => series
                .iter()
                .enumerate()
                .filter(|(_, s)| !hidden_series.contains(s.name()))
                .map(|(idx, s)| {
                    make_visible(
                        idx,
                        s.name(),
                        s.color(),
                        s.y_axis(),
                        SeriesSource::Numeric(s.as_ref()),
                        &cfg.palette,
                        lttb_cap,
                    )
                })
                .collect(),
            ChartData::Categorical(series) => series
                .iter()
                .enumerate()
                .filter(|(_, s)| !hidden_series.contains(s.name()))
                .map(|(idx, s)| {
                    make_visible(
                        idx,
                        s.name(),
                        s.color(),
                        s.y_axis(),
                        SeriesSource::Categorical(*s),
                        &cfg.palette,
                        lttb_cap,
                    )
                })
                .collect(),
            ChartData::CategoricalOwned(series) => series
                .iter()
                .enumerate()
                .filter(|(_, s)| !hidden_series.contains(s.name()))
                .map(|(idx, s)| {
                    make_visible(
                        idx,
                        s.name(),
                        s.color(),
                        s.y_axis(),
                        SeriesSource::Categorical(s.as_ref()),
                        &cfg.palette,
                        lttb_cap,
                    )
                })
                .collect(),
            ChartData::Candles(_) => return empty_scene(w, h, hit_mode_for_kind(cfg.kind)),
        };

        let scene = match cfg.kind {
            ChartKind::Pie | ChartKind::Donut => {
                #[cfg(feature = "polar")]
                {
                    polar::build_pie_donut_scene(&visible, w, h, cfg)
                }
                #[cfg(not(feature = "polar"))]
                {
                    let _ = &visible;
                    empty_scene(w, h, HitMode::PolarSlice)
                }
            }
            ChartKind::HorizontalBar => {
                #[cfg(feature = "cartesian")]
                {
                    cartesian::build_horizontal_bar_scene(&visible, w, h, cfg)
                }
                #[cfg(not(feature = "cartesian"))]
                {
                    let _ = &visible;
                    empty_scene(w, h, HitMode::CartesianY)
                }
            }
            ChartKind::Radar => {
                #[cfg(feature = "polar")]
                {
                    polar::build_radar_scene(&visible, w, h, cfg)
                }
                #[cfg(not(feature = "polar"))]
                {
                    let _ = &visible;
                    empty_scene(w, h, HitMode::PolarRadar)
                }
            }
            ChartKind::RadialBar => {
                #[cfg(feature = "polar")]
                {
                    polar::build_radial_bar_scene(&visible, w, h, cfg)
                }
                #[cfg(not(feature = "polar"))]
                {
                    let _ = &visible;
                    empty_scene(w, h, HitMode::PolarRing)
                }
            }
            ChartKind::Candlestick => empty_scene(w, h, HitMode::CartesianX),
            _ => {
                #[cfg(feature = "cartesian")]
                {
                    cartesian::build_cartesian_scene(&visible, w, h, cfg)
                }
                #[cfg(not(feature = "cartesian"))]
                {
                    let _ = &visible;
                    empty_scene(w, h, HitMode::CartesianX)
                }
            }
        };
        scene.finalize_stats()
    }
}

/// Zero-copy convenience entry point compiling [`NumericSeriesRef`] slices directly without
/// per-point `String` allocations.
#[must_use]
pub fn build_chart_scene_numeric(
    series: &[NumericSeriesRef<'_>],
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> SceneIr {
    build_chart_scene_data(ChartData::Numeric(series), hidden_series, cfg)
}

/// Compiles chart series or candlestick data and options into a renderer-agnostic [`SceneIr`].
/// Delegates directly to [`build_chart_scene_data`].
#[must_use]
pub fn build_chart_scene(
    series: &[ChartSeries],
    candles: &[Candle],
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> SceneIr {
    if cfg.kind == ChartKind::Candlestick {
        let w = if cfg.width.is_finite() {
            cfg.width.max(120.0)
        } else {
            560.0
        };
        let h = if cfg.height.is_finite() {
            cfg.height.max(60.0)
        } else {
            240.0
        };
        #[cfg(feature = "candlestick")]
        {
            candlestick::build_candlestick_scene(candles, series, hidden_series, w, h, cfg)
                .finalize_stats()
        }
        #[cfg(not(feature = "candlestick"))]
        {
            let _ = (candles, series, hidden_series);
            empty_scene(w, h, HitMode::CartesianX).finalize_stats()
        }
    } else {
        build_chart_scene_data(ChartData::Series(series), hidden_series, cfg)
    }
}
