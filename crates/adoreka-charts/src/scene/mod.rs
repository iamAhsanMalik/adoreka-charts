//! Unified Scene Intermediate Representation (`SceneIr`), typed [`Paint`] tokens,
//! first-class [`Scale`] abstraction (`Category`, `Linear`, `Log`, `Time`), dual Y-axes,
//! interactive brush/zoom range slicing (applied before LTTB downsampling for full-resolution
//! zoom), custom [`ValueFormatter`] callbacks, [`ReferenceLine`]/[`ReferenceBand`] overlays,
//! standalone SVG/CSV export, `O(log N)` hit-testing, precomputed `O(log N)` tooltip analytics,
//! and idle peak callout geometry.

mod analytics;
#[cfg(feature = "candlestick")]
mod candlestick;
#[cfg(feature = "cartesian")]
mod cartesian;
pub mod export;
#[cfg(feature = "polar")]
mod polar;
pub mod scale;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

pub use analytics::{
    compute_peak_callout, compute_tooltip_analytics, hit_test_scene, hit_test_scene_index,
};
pub use export::{to_csv_string, to_svg_string};
pub use scale::{
    ReferenceBand, ReferenceLine, Scale, ScaleDomain, ValueFormatter, XScaleKind, YScaleKind,
    format_compact_number, format_timestamp_ms, log_ticks, parse_timestamp_ms, time_ticks,
};

use crate::data::{Candle, ChartKind, ChartSeries, CurveKind, DEFAULT_PALETTE, DownsampleMode};
#[cfg(any(feature = "cartesian", feature = "polar"))]
use crate::data::{DataPoint, YAxisSide};
use crate::math::lttb_downsample;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradientDef {
    pub id: String,
    pub color: String,
    pub top_opacity: f64,
    pub bot_opacity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextAlign {
    Start,
    Middle,
    End,
}

impl TextAlign {
    pub const fn svg_anchor(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextKind {
    Axis,
    Value,
    Kpi,
}

/// Typed semantic or literal paint for [`SceneOp`] primitives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Paint {
    /// Transparent / no paint (`"none"`).
    None,
    /// Standard subtle chart gridline token (`var(--dx-chart-grid, currentColor)`).
    Grid,
    /// Emphasized baseline/zero gridline token (`var(--dx-chart-grid-strong, currentColor)`).
    GridStrong,
    /// Card/chart surface cutout stroke (`var(--dx-chart-surface, #09090b)`).
    Surface,
    /// Bullish candlestick wick & body token (`var(--dx-chart-candle-up, #22c55e)`).
    CandleUp,
    /// Bearish candlestick wick & body token (`var(--dx-chart-candle-down, #f43f5e)`).
    CandleDown,
    /// Reference to a compiled [`LinearGradientDef`] by ID (`url(#id)`).
    Gradient(String),
    /// Literal CSS color string (hex, rgb, hsl, or custom var).
    Color(String),
}

impl Paint {
    /// Returns `true` if this paint represents a semantic gridline.
    pub const fn is_grid(&self) -> bool {
        matches!(self, Self::Grid | Self::GridStrong)
    }

    /// Resolves this paint to an SVG `fill` or `stroke` attribute string.
    pub fn as_svg(&self) -> Cow<'_, str> {
        match self {
            Self::None => Cow::Borrowed("none"),
            Self::Grid => Cow::Borrowed("var(--dx-chart-grid, currentColor)"),
            Self::GridStrong => Cow::Borrowed("var(--dx-chart-grid-strong, currentColor)"),
            Self::Surface => Cow::Borrowed("var(--dx-chart-surface, #09090b)"),
            Self::CandleUp => Cow::Borrowed("var(--dx-chart-candle-up, #22c55e)"),
            Self::CandleDown => Cow::Borrowed("var(--dx-chart-candle-down, #f43f5e)"),
            Self::Gradient(id) => Cow::Owned(format!("url(#{id})")),
            Self::Color(c) => Cow::Borrowed(c.as_str()),
        }
    }

    /// Default stroke opacity for semantic line paints.
    pub const fn stroke_opacity(&self) -> &'static str {
        match self {
            Self::Grid => "0.14",
            Self::GridStrong => "0.26",
            _ => "1",
        }
    }
}

/// Renderer-agnostic SVG/Canvas draw primitive compiled into [`SceneIr`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum SceneOp {
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stroke: Paint,
        stroke_width: f64,
        dashed: bool,
    },
    Path {
        d: String,
        fill: Paint,
        fill_opacity: f64,
        stroke: Paint,
        stroke_width: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: Paint,
        fill_opacity: f64,
        stroke: Paint,
        stroke_width: f64,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        align: TextAlign,
        kind: TextKind,
    },
}

impl SceneOp {
    /// Returns `true` for data marks (`Path`, `Circle`, non-grid `Line`) that should be clipped
    /// to `SceneIr::plot_box` when `SceneIr::clip_marks` is active or dimmed during selection.
    #[inline]
    pub const fn is_clipped_mark(&self) -> bool {
        match self {
            Self::Path { .. } | Self::Circle { .. } => true,
            Self::Line { stroke, .. } => !stroke.is_grid(),
            Self::Text { .. } => false,
        }
    }
}

/// Compact tooltip row sharing series `name` and `color` via `Arc<str>` (zero per-point String
/// clones) and formatting numeric values lazily on hover unless a custom `value` is provided.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipRow {
    pub name: Arc<str>,
    pub color: Arc<str>,
    pub raw: f64,
    pub value: Option<String>,
    pub px: Option<f64>,
    pub py: Option<f64>,
}

impl TooltipRow {
    /// Returns the formatted display string, formatting `self.raw` lazily on demand.
    #[inline]
    pub fn display_value(&self) -> Cow<'_, str> {
        match &self.value {
            Some(s) => Cow::Borrowed(s.as_str()),
            None => Cow::Owned(format_compact_number(self.raw)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitBucket {
    pub index: usize,
    pub label: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub in_r: Option<f64>,
    pub out_r: Option<f64>,
    pub start_deg: Option<f64>,
    pub end_deg: Option<f64>,
    pub rows: Vec<TooltipRow>,
}

/// Precomputed summary statistics attached to [`SceneIr`] so [`compute_tooltip_analytics`]
/// runs in `O(log N)` time with zero heap allocations on every pointer hover, plus optional
/// `source_indices` mapping visible buckets back to full sorted dataset indices for zoom/LTTB.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneStats {
    pub sum_abs: f64,
    pub sum_signed: f64,
    pub bucket_totals: Vec<f64>,
    pub sorted_desc_totals: Vec<f64>,
    /// Parallel to `SceneIr::hit_buckets` when brushed or LTTB-downsampled; empty when 1:1.
    pub source_indices: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HitMode {
    CartesianX,
    CartesianY,
    PolarSlice,
    PolarRing,
    PolarRadar,
}

/// Complete compiled chart scene — computed once inside `use_memo`, queried in `O(log N)` on hover.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneIr {
    pub width: f64,
    pub height: f64,
    pub plot_box: PlotBox,
    pub ops: Vec<SceneOp>,
    pub gradients: Vec<LinearGradientDef>,
    pub hit_buckets: Vec<HitBucket>,
    pub hit_mode: HitMode,
    pub stats: SceneStats,
    /// Optional custom value formatter inherited from `SceneConfig::y_formatter`.
    pub formatter: Option<ValueFormatter>,
    /// When `true`, data marks are clipped to `plot_box` (enabled automatically for fixed domains).
    pub clip_marks: bool,
}

impl SceneIr {
    /// Formats a numeric value using the scene's configured [`ValueFormatter`], or falls back
    /// to [`format_compact_number`].
    #[inline]
    pub fn format_value(&self, val: f64) -> String {
        match &self.formatter {
            Some(f) => f.format(val),
            None => format_compact_number(val),
        }
    }

    /// Maps a visible `hit_buckets` index back to its absolute index in the full sorted dataset
    /// (preserves full-resolution zoom ranges even when LTTB downsampling is active).
    #[inline]
    pub fn source_index_for(&self, bucket_idx: usize) -> usize {
        self.stats
            .source_indices
            .get(bucket_idx)
            .copied()
            .unwrap_or(bucket_idx)
    }

    /// Populates [`SceneStats`] in one pass + unstable sort so hover analytics are `O(log N)`.
    pub(crate) fn finalize_stats(mut self) -> Self {
        let source_indices = std::mem::take(&mut self.stats.source_indices);
        let n = self.hit_buckets.len();
        let mut bucket_totals = Vec::with_capacity(n);
        let mut sum_abs = 0.0_f64;
        let mut sum_signed = 0.0_f64;
        for b in &self.hit_buckets {
            let mut t = 0.0_f64;
            for r in &b.rows {
                if r.raw.is_finite() {
                    t += r.raw;
                }
            }
            bucket_totals.push(t);
            sum_abs += t.abs();
            sum_signed += t;
        }
        let mut sorted_desc_totals = bucket_totals.clone();
        sorted_desc_totals.sort_unstable_by(|a, b| b.total_cmp(a));
        self.stats = SceneStats {
            sum_abs,
            sum_signed,
            bucket_totals,
            sorted_desc_totals,
            source_indices,
        };
        self
    }

    /// Serializes this scene into a standalone XML SVG string.
    pub fn to_svg_string(&self) -> String {
        to_svg_string(self)
    }

    /// Exports this scene's data buckets as an RFC-4180 CSV string.
    pub fn to_csv_string(&self) -> String {
        to_csv_string(self)
    }
}

/// Configuration passed into [`build_chart_scene`].
#[derive(Debug, Clone, PartialEq)]
pub struct SceneConfig {
    pub kind: ChartKind,
    pub curve: CurveKind,
    pub width: f64,
    pub height: f64,
    pub show_grid: bool,
    pub show_axes: bool,
    pub show_labels: bool,
    pub show_dots: bool,
    pub inner_radius: f64,
    pub center_label: String,
    pub center_sublabel: String,
    pub radial_semi: bool,
    pub max_points: Option<usize>,
    /// Data-reduction strategy used when `max_points` is set (`Auto`, `Lttb`, or `None`).
    pub downsample_mode: DownsampleMode,
    pub palette: Vec<String>,
    /// X-axis scaling mode (`Category`, `Linear`, or `Time`).
    pub x_scale: XScaleKind,
    /// Optional explicit X-axis domain bounds (`min` and/or `max`, used with `Linear` or `Time`).
    pub x_domain: ScaleDomain,
    /// Optional inclusive bucket index window `(start, end)` in full sorted dataset space
    /// for interactive brush/zoom (sliced BEFORE `max_points` LTTB downsampling).
    pub brush_range: Option<(usize, usize)>,
    /// Primary (left) Y-axis scaling mode (`Linear` or `Log`).
    pub y_scale: YScaleKind,
    /// Optional explicit primary (left) Y-axis domain bounds (`min` and/or `max`).
    pub y_domain: ScaleDomain,
    /// Optional custom formatter callback for primary (left) axis ticks, labels, tooltips, and callouts.
    pub y_formatter: Option<ValueFormatter>,
    /// Secondary (right) Y-axis scaling mode (`Linear` or `Log`) used when any series sets `YAxisSide::Right`.
    pub y2_scale: YScaleKind,
    /// Optional explicit secondary (right) Y-axis domain bounds (`min` and/or `max`).
    pub y2_domain: ScaleDomain,
    /// Optional custom formatter callback for secondary (right) Y-axis ticks & tooltip rows.
    pub y2_formatter: Option<ValueFormatter>,
    /// Horizontal threshold reference lines drawn across the Cartesian plot area.
    pub reference_lines: Vec<ReferenceLine>,
    /// Shaded horizontal target zones drawn across the Cartesian plot area.
    pub reference_bands: Vec<ReferenceBand>,
    /// When `true`, aligns multiple series by `DataPoint::label` (union of labels) instead of raw index.
    pub join_by_label: bool,
}

impl Default for SceneConfig {
    fn default() -> Self {
        Self {
            kind: ChartKind::Area,
            curve: CurveKind::Monotone,
            width: 560.0,
            height: 240.0,
            show_grid: true,
            show_axes: true,
            show_labels: true,
            show_dots: false,
            inner_radius: 0.62,
            center_label: String::new(),
            center_sublabel: String::new(),
            radial_semi: true,
            max_points: None,
            downsample_mode: DownsampleMode::Auto,
            palette: DEFAULT_PALETTE.iter().map(|s| (*s).to_string()).collect(),
            x_scale: XScaleKind::Category,
            x_domain: ScaleDomain::auto(),
            brush_range: None,
            y_scale: YScaleKind::Linear,
            y_domain: ScaleDomain::auto(),
            y_formatter: None,
            y2_scale: YScaleKind::Linear,
            y2_domain: ScaleDomain::auto(),
            y2_formatter: None,
            reference_lines: Vec::new(),
            reference_bands: Vec::new(),
            join_by_label: false,
        }
    }
}

/// Rich contextual analytics automatically computed for any hovered `HitBucket`.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipAnalytics {
    pub cur_total: f64,
    pub rank: usize,
    pub count: usize,
    pub prev_pct: Option<f64>,
    pub vs_avg_pct: Option<f64>,
    pub share_of_all: Option<f64>,
    pub row_max: f64,
    pub row_sum: f64,
}

/// Idle peak/slice callout arrow geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct PeakCallout {
    pub ax: f64,
    pub ay: f64,
    pub kx: Option<f64>,
    pub ky: Option<f64>,
    pub ex: f64,
    pub ey: f64,
    pub tx: f64,
    pub ty: f64,
    pub box_w: f64,
    pub text: String,
    pub color: String,
}

#[cfg(any(feature = "cartesian", feature = "polar"))]
pub(crate) type VisibleSeries<'a> = (Arc<str>, Arc<str>, Cow<'a, [DataPoint]>, YAxisSide);

#[allow(dead_code)]
pub(crate) fn palette_color(palette: &[String], idx: usize) -> String {
    if palette.is_empty() {
        DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string()
    } else {
        palette[idx % palette.len()].clone()
    }
}

pub(crate) fn empty_scene(w: f64, h: f64, hit_mode: HitMode) -> SceneIr {
    SceneIr {
        width: w,
        height: h,
        plot_box: PlotBox {
            x: 0.0,
            y: 0.0,
            w,
            h,
        },
        ops: Vec::new(),
        gradients: Vec::new(),
        hit_buckets: Vec::new(),
        hit_mode,
        stats: SceneStats::default(),
        formatter: None,
        clip_marks: false,
    }
}

/// Compiles chart data and options into a renderer-agnostic [`SceneIr`].
/// Borrows input series slices via `Cow::Borrowed`, applies `brush_range` slicing BEFORE
/// LTTB downsampling on Cartesian charts so zooming into large datasets reveals full detail,
/// shares series `name`/`color` via `Arc<str>`, and precomputes `SceneStats` for `O(log N)` hover.
pub fn build_chart_scene(
    series: &[ChartSeries],
    candles: &[Candle],
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> SceneIr {
    let w = cfg.width.max(120.0);
    let h = cfg.height.max(60.0);

    if cfg.kind == ChartKind::Candlestick {
        #[cfg(feature = "candlestick")]
        {
            return candlestick::build_candlestick_scene(candles, w, h, cfg).finalize_stats();
        }
        #[cfg(not(feature = "candlestick"))]
        {
            let _ = candles;
            return empty_scene(w, h, HitMode::CartesianX).finalize_stats();
        }
    }
    let _ = candles;

    #[cfg(not(any(feature = "cartesian", feature = "polar")))]
    {
        let _ = (series, hidden_series, lttb_downsample);
        return empty_scene(w, h, HitMode::CartesianX).finalize_stats();
    }

    #[cfg(any(feature = "cartesian", feature = "polar"))]
    {
        let is_cartesian_x = !matches!(
            cfg.kind,
            ChartKind::Pie
                | ChartKind::Donut
                | ChartKind::HorizontalBar
                | ChartKind::Radar
                | ChartKind::RadialBar
        );

        let visible: Vec<VisibleSeries<'_>> = series
            .iter()
            .enumerate()
            .filter(|(_, s)| !hidden_series.contains(&s.name))
            .map(|(idx, s)| {
                let color: Arc<str> = match &s.color {
                    Some(c) => Arc::from(c.as_str()),
                    None => Arc::from(palette_color(&cfg.palette, idx)),
                };
                // Cartesian charts apply `brush_range` slicing BEFORE `max_points` LTTB downsampling
                // inside `cartesian::build_cartesian_scene` so zoom reveals full raw resolution.
                // Polar and horizontal bar charts only downsample when `DownsampleMode::Lttb` is
                // explicitly requested.
                let pts = if is_cartesian_x || cfg.downsample_mode != DownsampleMode::Lttb {
                    Cow::Borrowed(s.points.as_slice())
                } else {
                    match cfg.max_points {
                        Some(cap) if cap >= 3 && s.points.len() > cap => {
                            Cow::Owned(lttb_downsample(&s.points, cap))
                        }
                        _ => Cow::Borrowed(s.points.as_slice()),
                    }
                };
                (Arc::from(s.name.as_str()), color, pts, s.y_axis)
            })
            .collect();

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
            ChartKind::Candlestick => unreachable!(),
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

#[cfg(all(
    test,
    feature = "cartesian",
    feature = "polar",
    feature = "candlestick"
))]
mod tests {
    use super::*;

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
            &SceneConfig {
                kind: ChartKind::Bar,
                y_scale: YScaleKind::log10(),
                ..SceneConfig::default()
            },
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
            &SceneConfig {
                kind: ChartKind::Line,
                y_domain: ScaleDomain::fixed(3.0, 97.0),
                ..SceneConfig::default()
            },
        );
        assert!(fixed_scene.clip_marks);
        let y0 = fixed_scene.hit_buckets[0].rows[0].py.unwrap();
        let y1 = fixed_scene.hit_buckets[1].rows[0].py.unwrap();
        assert!((y0 - (fixed_scene.plot_box.y + fixed_scene.plot_box.h)).abs() < 1e-6);
        assert!((y1 - fixed_scene.plot_box.y).abs() < 1e-6);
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
            &SceneConfig {
                kind: ChartKind::Line,
                x_scale: XScaleKind::Time,
                ..SceneConfig::default()
            },
        );
        let x0 = time_scene.hit_buckets[0].x.unwrap();
        let x1 = time_scene.hit_buckets[1].x.unwrap();
        let x2 = time_scene.hit_buckets[2].x.unwrap();
        // Day 1 -> Day 2 is 1/10th of the 10-day span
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
            &SceneConfig {
                kind: ChartKind::Line,
                x_scale: XScaleKind::Linear,
                ..SceneConfig::default()
            },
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
            &SceneConfig {
                kind: ChartKind::Line,
                x_scale: XScaleKind::Time,
                ..SceneConfig::default()
            },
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
            &SceneConfig {
                kind: ChartKind::Line,
                x_scale: XScaleKind::Linear,
                ..SceneConfig::default()
            },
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
            &SceneConfig {
                kind: ChartKind::Line,
                y_formatter: Some(fmt.clone()),
                ..SceneConfig::default()
            },
        );
        let peak = compute_peak_callout(&line).unwrap();
        assert!(peak.text.contains("RM250"), "peak text: {}", peak.text);

        let pie = build_chart_scene(
            &series,
            &[],
            &BTreeSet::new(),
            &SceneConfig {
                kind: ChartKind::Pie,
                y_formatter: Some(fmt.clone()),
                ..SceneConfig::default()
            },
        );
        assert!(
            pie.hit_buckets[1].rows[0]
                .display_value()
                .starts_with("RM250")
        );

        let candles = vec![Candle {
            label: "Mon".into(),
            open: 100.0,
            high: 130.0,
            low: 95.0,
            close: 120.0,
        }];
        let cs = build_chart_scene(
            &[],
            &candles,
            &BTreeSet::new(),
            &SceneConfig {
                kind: ChartKind::Candlestick,
                y_formatter: Some(fmt),
                ..SceneConfig::default()
            },
        );
        assert_eq!(cs.hit_buckets[0].rows[3].display_value(), "RM120");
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
        let cfg = SceneConfig {
            kind: ChartKind::Line,
            y_scale: YScaleKind::log10(),
            y_domain: ScaleDomain::fixed(1.0, 10_000.0),
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}"))),
            reference_lines: vec![
                ReferenceLine::new(100.0)
                    .with_label("SLA 100")
                    .with_color("#22c55e"),
            ],
            reference_bands: vec![
                ReferenceBand::new(10.0, 100.0)
                    .with_label("Target")
                    .with_color("#38bdf8"),
            ],
            join_by_label: true,
            ..SceneConfig::default()
        };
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
            Candle {
                label: "Mon".into(),
                open: 410.0,
                high: 468.0,
                low: 392.0,
                close: 452.0,
            },
            Candle {
                label: "Tue".into(),
                open: 452.0,
                high: 486.0,
                low: 430.0,
                close: 441.0,
            },
            Candle {
                label: "Wed".into(),
                open: 441.0,
                high: 512.0,
                low: 438.0,
                close: 498.0,
            },
        ];
        let cfg = SceneConfig {
            kind: ChartKind::Candlestick,
            show_grid: true,
            show_axes: true,
            show_labels: true,
            ..Default::default()
        };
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
        let cfg = SceneConfig {
            kind: ChartKind::StackedArea,
            show_labels: true,
            ..Default::default()
        };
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
            Candle {
                label: "D1".into(),
                open: 100.0,
                high: 120.0,
                low: 95.0,
                close: 115.0,
            },
            Candle {
                label: "D2".into(),
                open: 115.0,
                high: 125.0,
                low: 105.0,
                close: 108.0,
            },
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
        ];
        let hidden = BTreeSet::new();
        for &(kind, mode, buckets) in expected {
            let cfg = SceneConfig {
                kind,
                ..SceneConfig::default()
            };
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
            let cfg = SceneConfig {
                kind,
                show_dots: true,
                ..SceneConfig::default()
            };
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
            &SceneConfig {
                kind: ChartKind::Donut,
                ..SceneConfig::default()
            },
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
            &SceneConfig {
                kind: ChartKind::RadialBar,
                ..SceneConfig::default()
            },
        );
        let r0 = &radial.hit_buckets[0];
        let r_hit = hit_test_scene_index(&radial, r0.x.unwrap(), r0.y.unwrap());
        assert_eq!(r_hit, Some(0));

        let radar = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::Radar,
                ..SceneConfig::default()
            },
        );
        let a1 = &radar.hit_buckets[1];
        let a_hit = hit_test_scene_index(&radar, a1.x.unwrap(), a1.y.unwrap());
        assert_eq!(a_hit, Some(1));
    }

    #[test]
    fn dual_y_axis_scales_left_and_right_series_independently() {
        let revenue = ChartSeries::new(
            "Revenue",
            vec![
                DataPoint::new("Q1", 100_000.0),
                DataPoint::new("Q2", 250_000.0),
                DataPoint::new("Q3", 400_000.0),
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

        let cfg = SceneConfig {
            kind: ChartKind::Line,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}"))),
            y2_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}%"))),
            ..SceneConfig::default()
        };
        let scene = build_chart_scene(&[revenue, margin], &[], &BTreeSet::new(), &cfg);

        // Right-hand axis labels should be rendered with TextAlign::Start and '%' suffix
        let right_labels: Vec<&str> = scene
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
        assert!(
            !right_labels.is_empty(),
            "expected right Y-axis tick labels"
        );
        assert!(right_labels.iter().all(|t| t.ends_with('%')));

        // Q3 is maximum on both axes, so both series should map near plot top (not crushed to bottom)
        let py_rev = scene.hit_buckets[2].rows[0].py.unwrap();
        let py_margin = scene.hit_buckets[2].rows[1].py.unwrap();
        assert!((py_rev - py_margin).abs() < 20.0);
        assert_eq!(scene.hit_buckets[2].rows[1].display_value(), "24%");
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
            &SceneConfig {
                kind: ChartKind::Line,
                brush_range: Some((1, 3)),
                ..SceneConfig::default()
            },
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

        // Full view downsampled to 50 buckets
        let full = build_chart_scene(
            &series,
            &[],
            &BTreeSet::new(),
            &SceneConfig {
                kind: ChartKind::Line,
                max_points: Some(50),
                ..SceneConfig::default()
            },
        );
        assert_eq!(full.hit_buckets.len(), 50);
        let raw_lo = full.source_index_for(10);
        let raw_hi = full.source_index_for(20);
        assert!(raw_hi - raw_lo > 100);

        // Zooming into raw [raw_lo..=raw_hi] slices raw data BEFORE LTTB, yielding 50 full-detail
        // buckets across just that sub-range instead of only ~11 downsampled buckets!
        let zoomed = build_chart_scene(
            &series,
            &[],
            &BTreeSet::new(),
            &SceneConfig {
                kind: ChartKind::Line,
                max_points: Some(50),
                brush_range: Some((raw_lo, raw_hi)),
                ..SceneConfig::default()
            },
        );
        assert_eq!(zoomed.hit_buckets.len(), 50);
        assert_eq!(zoomed.source_index_for(0), raw_lo);
        assert_eq!(zoomed.source_index_for(49), raw_hi);

        // Zooming further into a 20-point window (< max_points) shows every single raw point
        let micro = build_chart_scene(
            &series,
            &[],
            &BTreeSet::new(),
            &SceneConfig {
                kind: ChartKind::Line,
                max_points: Some(50),
                brush_range: Some((200, 219)),
                ..SceneConfig::default()
            },
        );
        assert_eq!(micro.hit_buckets.len(), 20);
        assert_eq!(micro.hit_buckets[0].label, "T200");
        assert_eq!(micro.hit_buckets[19].label, "T219");
    }

    #[test]
    fn auto_downsample_preserves_bar_scatter_and_polar_while_lttb_runs_on_lines() {
        let pts: Vec<DataPoint> = (0..100)
            .map(|i| DataPoint::new(format!("P{i}"), (i as f64 * 0.2).sin() * 50.0 + 100.0))
            .collect();
        let series = vec![ChartSeries::new("S", pts)];
        let hidden = BTreeSet::new();

        // Line chart downsamples under DownsampleMode::Auto
        let line = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::Line,
                max_points: Some(20),
                ..SceneConfig::default()
            },
        );
        assert_eq!(line.hit_buckets.len(), 20);

        // Bar, StackedBar, Scatter, and Pie preserve full points under DownsampleMode::Auto
        for kind in [
            ChartKind::Bar,
            ChartKind::StackedBar,
            ChartKind::Scatter,
            ChartKind::Pie,
        ] {
            let sc = build_chart_scene(
                &series,
                &[],
                &hidden,
                &SceneConfig {
                    kind,
                    max_points: Some(20),
                    ..SceneConfig::default()
                },
            );
            assert_eq!(
                sc.hit_buckets.len(),
                100,
                "{kind:?} should not auto-LTTB under DownsampleMode::Auto"
            );
        }

        // Explicit DownsampleMode::Lttb forces reduction on Bar
        let forced = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::Bar,
                max_points: Some(20),
                downsample_mode: DownsampleMode::Lttb,
                ..SceneConfig::default()
            },
        );
        assert_eq!(forced.hit_buckets.len(), 20);

        // Explicit DownsampleMode::None disables reduction on Line
        let disabled = build_chart_scene(
            &series,
            &[],
            &hidden,
            &SceneConfig {
                kind: ChartKind::Line,
                max_points: Some(20),
                downsample_mode: DownsampleMode::None,
                ..SceneConfig::default()
            },
        );
        assert_eq!(disabled.hit_buckets.len(), 100);
    }

    #[test]
    fn multi_series_lttb_preserves_spike_in_secondary_series() {
        let n = 200;
        let flat: Vec<DataPoint> = (0..n)
            .map(|i| DataPoint::new(format!("T{i}"), 10.0))
            .collect();
        let mut spike_pts: Vec<DataPoint> = (0..n)
            .map(|i| DataPoint::new(format!("T{i}"), 10.0))
            .collect();
        spike_pts[100].value = 5_000.0;

        let series = vec![
            ChartSeries::new("Flat", flat),
            ChartSeries::new("Spike", spike_pts),
        ];
        for kind in [ChartKind::Line, ChartKind::StackedArea] {
            let sc = build_chart_scene(
                &series,
                &[],
                &BTreeSet::new(),
                &SceneConfig {
                    kind,
                    max_points: Some(25),
                    ..SceneConfig::default()
                },
            );
            assert_eq!(sc.hit_buckets.len(), 25);
            let max_s2 = sc
                .hit_buckets
                .iter()
                .map(|b| b.rows[1].raw)
                .fold(f64::NEG_INFINITY, f64::max);
            assert_eq!(
                max_s2, 5_000.0,
                "{kind:?} dropped spike in secondary series"
            );
        }
    }

    #[test]
    fn candlestick_max_points_aggregates_ohlc_preserving_extrema() {
        let candles: Vec<Candle> = (0..100)
            .map(|i| {
                let base = 100.0 + i as f64;
                Candle {
                    label: format!("C{i}"),
                    open: base,
                    high: if i == 42 { 999.0 } else { base + 5.0 },
                    low: if i == 77 { 1.0 } else { base - 5.0 },
                    close: base + 2.0,
                }
            })
            .collect();

        let sc = build_chart_scene(
            &[],
            &candles,
            &BTreeSet::new(),
            &SceneConfig {
                kind: ChartKind::Candlestick,
                max_points: Some(20),
                ..SceneConfig::default()
            },
        );
        assert_eq!(sc.hit_buckets.len(), 20);
        // First bucket open == candles[0].open; last bucket close == candles[99].close
        assert_eq!(sc.hit_buckets[0].rows[0].raw, 100.0);
        assert_eq!(sc.hit_buckets[19].rows[3].raw, 201.0);
        let max_high = sc
            .hit_buckets
            .iter()
            .map(|b| b.rows[1].raw)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_low = sc
            .hit_buckets
            .iter()
            .map(|b| b.rows[2].raw)
            .fold(f64::INFINITY, f64::min);
        assert_eq!(max_high, 999.0);
        assert_eq!(min_low, 1.0);
    }
}
