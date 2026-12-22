//! Unified Scene Intermediate Representation (`SceneIr`), typed [`Paint`] tokens,
//! first-class [`Scale`] abstraction (`Category`, `Linear`, `Log`, `Time`), dual Y-axes,
//! interactive brush/zoom range slicing, custom [`ValueFormatter`] callbacks,
//! [`ReferenceLine`]/[`ReferenceBand`] overlays, standalone SVG/CSV export, `O(log N)`
//! hit-testing, precomputed `O(log N)` tooltip analytics, and idle peak callout geometry.

mod analytics;
mod candlestick;
mod cartesian;
pub mod export;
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

use crate::data::{
    Candle, ChartKind, ChartSeries, CurveKind, DEFAULT_PALETTE, DataPoint, YAxisSide,
};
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
pub enum TextKind {
    Axis,
    Value,
    Kpi,
}

/// Typed semantic or literal paint for [`SceneOp`] primitives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    /// to `SceneIr::plot_box` when `SceneIr::clip_marks` is active (e.g., fixed-domain zoom).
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
/// runs in `O(log N)` time with zero heap allocations on every pointer hover.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneStats {
    pub sum_abs: f64,
    pub sum_signed: f64,
    pub bucket_totals: Vec<f64>,
    pub sorted_desc_totals: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    /// Populates [`SceneStats`] in one pass + unstable sort so hover analytics are `O(log N)`.
    pub(crate) fn finalize_stats(mut self) -> Self {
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
    pub palette: Vec<String>,
    /// X-axis scaling mode (`Category`, `Linear`, or `Time`).
    pub x_scale: XScaleKind,
    /// Optional explicit X-axis domain bounds (`min` and/or `max`, used with `Linear` or `Time`).
    pub x_domain: ScaleDomain,
    /// Optional inclusive bucket index window `(start, end)` for interactive brush/zoom.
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

pub(crate) type VisibleSeries<'a> = (Arc<str>, Arc<str>, Cow<'a, [DataPoint]>, YAxisSide);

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
/// Borrows input series slices via `Cow::Borrowed` when LTTB downsampling is not triggered,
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
        return candlestick::build_candlestick_scene(candles, w, h, cfg).finalize_stats();
    }

    let visible: Vec<VisibleSeries<'_>> = series
        .iter()
        .enumerate()
        .filter(|(_, s)| !hidden_series.contains(&s.name))
        .map(|(idx, s)| {
            let color: Arc<str> = match &s.color {
                Some(c) => Arc::from(c.as_str()),
                None => Arc::from(palette_color(&cfg.palette, idx)),
            };
            let pts = match cfg.max_points {
                Some(cap) if cap >= 3 && s.points.len() > cap => {
                    Cow::Owned(lttb_downsample(&s.points, cap))
                }
                _ => Cow::Borrowed(s.points.as_slice()),
            };
            (Arc::from(s.name.as_str()), color, pts, s.y_axis)
        })
        .collect();

    let scene = match cfg.kind {
        ChartKind::Pie | ChartKind::Donut => polar::build_pie_donut_scene(&visible, w, h, cfg),
        ChartKind::HorizontalBar => cartesian::build_horizontal_bar_scene(&visible, w, h, cfg),
        ChartKind::Radar => polar::build_radar_scene(&visible, w, h, cfg),
        ChartKind::RadialBar => polar::build_radial_bar_scene(&visible, w, h, cfg),
        ChartKind::Candlestick => unreachable!(),
        _ => cartesian::build_cartesian_scene(&visible, w, h, cfg),
    };
    scene.finalize_stats()
}

#[cfg(test)]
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
    }
}
