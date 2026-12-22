//! Core renderer-agnostic Scene Intermediate Representation (`SceneIr`) types and draw primitives.

use std::borrow::Cow;
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::export::{to_csv_string, to_svg_string};
use super::format::{ValueFormatter, format_compact_number};

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PlotBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct LinearGradientDef {
    pub id: String,
    pub color: String,
    pub top_opacity: f64,
    pub bot_opacity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum TextKind {
    Axis,
    Value,
    Kpi,
}

/// Typed semantic or literal paint for [`SceneOp`] primitives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
    /// Optional override for summary totals, analytics, and peak callout (e.g. `Close` for
    /// Candlestick or Left-axis sum for Dual Y-Axis charts).
    pub primary_value: Option<f64>,
    pub rows: Vec<TooltipRow>,
}

impl HitBucket {
    /// Returns `primary_value` when finite, otherwise the sum of finite row values.
    /// Returns `None` when neither `primary_value` nor any row is finite.
    #[inline]
    pub(crate) fn summary_value(&self) -> Option<f64> {
        if let Some(v) = self.primary_value
            && v.is_finite()
        {
            return Some(v);
        }
        let mut sum = 0.0_f64;
        let mut has_finite = false;
        for r in &self.rows {
            if r.raw.is_finite() {
                sum += r.raw;
                has_finite = true;
            }
        }
        if has_finite { Some(sum) } else { None }
    }
}

/// Precomputed summary statistics attached to [`SceneIr`] so tooltip analytics run in `O(log N)`
/// time with zero heap allocations on every pointer hover, plus inclusive `source_spans` mapping
/// visible buckets back to raw dataset index ranges for full-resolution brush/zoom and OHLC.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SceneStats {
    pub sum_abs: f64,
    pub sum_signed: f64,
    pub bucket_totals: Vec<f64>,
    pub sorted_desc_totals: Vec<f64>,
    /// Parallel to `SceneIr::hit_buckets` when brushed, LTTB-downsampled, or OHLC-aggregated;
    /// empty when buckets are 1:1 with the input dataset.
    pub source_spans: Vec<(usize, usize)>,
    /// Compiled draw-primitive complexity (max of `ops.len()` and total plotted samples),
    /// used by `RendererMode::Auto` / [`should_use_canvas`].
    pub render_complexity: usize,
}

/// Input length above which [`crate::data::DownsampleMode::Auto`] applies a plot-width-derived
/// adaptive cap when `SceneConfig::max_points` is `None`.
pub const ADAPTIVE_AUTO_THRESHOLD: usize = 4_000;

/// Pure-Rust renderer selection helper used by `ChartContext::active_renderer` on `wasm32`.
/// Returns `true` when the compiled scene should render with HTML5 Canvas2D instead of SVG.
#[inline]
pub fn should_use_canvas(
    mode: crate::data::RendererMode,
    scene: &SceneIr,
    threshold: usize,
) -> bool {
    match mode {
        crate::data::RendererMode::Canvas => true,
        crate::data::RendererMode::Svg => false,
        crate::data::RendererMode::Auto => scene.render_complexity() >= threshold,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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

    /// Returns the compiled draw-primitive complexity (`self.stats.render_complexity`).
    #[inline]
    pub const fn render_complexity(&self) -> usize {
        self.stats.render_complexity
    }

    /// Maps a visible `hit_buckets` index back to its starting raw dataset index.
    #[inline]
    pub fn source_index_for(&self, bucket_idx: usize) -> usize {
        self.stats
            .source_spans
            .get(bucket_idx)
            .map(|&(lo, _)| lo)
            .unwrap_or(bucket_idx)
    }

    /// Maps a visible inclusive bucket range `[lo, hi]` back to its inclusive raw dataset span.
    /// Swaps `lo` and `hi` automatically if `lo > hi`.
    #[inline]
    pub fn source_range_for(&self, lo: usize, hi: usize) -> (usize, usize) {
        let (a, b) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        let start = self.stats.source_spans.get(a).map(|&(s, _)| s).unwrap_or(a);
        let end = self.stats.source_spans.get(b).map(|&(_, e)| e).unwrap_or(b);
        (start, end)
    }

    /// Populates [`SceneStats`] in one pass + unstable sort so hover analytics are `O(log N)`.
    /// All-`NaN` buckets store `f64::NAN` in `bucket_totals` and are excluded from sums and ranking.
    pub(crate) fn finalize_stats(mut self) -> Self {
        let source_spans = std::mem::take(&mut self.stats.source_spans);
        let n = self.hit_buckets.len();
        let mut bucket_totals = Vec::with_capacity(n);
        let mut sorted_desc_totals = Vec::with_capacity(n);
        let mut sum_abs = 0.0_f64;
        let mut sum_signed = 0.0_f64;
        for b in &self.hit_buckets {
            match b.summary_value() {
                Some(t) => {
                    bucket_totals.push(t);
                    sorted_desc_totals.push(t);
                    sum_abs += t.abs();
                    sum_signed += t;
                }
                None => {
                    bucket_totals.push(f64::NAN);
                }
            }
        }
        sorted_desc_totals.sort_unstable_by(|a, b| b.total_cmp(a));
        let plotted_samples: usize = self.hit_buckets.iter().map(|b| b.rows.len().max(1)).sum();
        let render_complexity = self.ops.len().max(plotted_samples);
        self.stats = SceneStats {
            sum_abs,
            sum_signed,
            bucket_totals,
            sorted_desc_totals,
            source_spans,
            render_complexity,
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

/// Rich contextual analytics automatically computed for any hovered `HitBucket`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
