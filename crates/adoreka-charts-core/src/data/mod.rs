//! Core data models and configuration enums for `adoreka-charts-core`.
//!
//! # Invalid-input contract
//!
//! Non-finite floats (`NaN`, `±Infinity`) are sanitized at render time rather than panicking:
//! line and area builders break segments on `NaN` gaps, bar/polar builders treat non-finite
//! values as `0.0`, and [`format_number`] returns `"0"`. Columnar constructors
//! ([`NumericSeries::try_with_x`], [`CategoricalSeries::try_new`], [`NumericSeriesRef::try_new`],
//! [`CategoricalSeriesRef::try_new`]) validate matching column lengths explicitly and return
//! `Result<_, ColumnarError>`.

mod columnar;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub use columnar::{
    CategoricalSeries, CategoricalSeriesRef, ChartData, ColumnarError, LabelSlice, NumericSeries,
    NumericSeriesRef,
};

/// Supported chart visualization kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ChartKind {
    #[default]
    Area,
    StackedArea,
    StackedAreaExpanded,
    Line,
    Bar,
    StackedBar,
    HorizontalBar,
    DivergingBar,
    Pie,
    Donut,
    Radar,
    RadialBar,
    Scatter,
    Sparkline,
    Candlestick,
    Waterfall,
}

impl ChartKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Area => "area",
            Self::StackedArea => "stacked-area",
            Self::StackedAreaExpanded => "stacked-area-expanded",
            Self::Line => "line",
            Self::Bar => "bar",
            Self::StackedBar => "stacked-bar",
            Self::HorizontalBar => "horizontal-bar",
            Self::DivergingBar => "diverging-bar",
            Self::Pie => "pie",
            Self::Donut => "donut",
            Self::Radar => "radar",
            Self::RadialBar => "radial-bar",
            Self::Scatter => "scatter",
            Self::Sparkline => "sparkline",
            Self::Candlestick => "candlestick",
            Self::Waterfall => "waterfall",
        }
    }
}

/// Visual rendering style for [`ChartKind::Candlestick`] charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum CandleStyle {
    /// Traditional filled candlestick bodies with high/low wicks (default).
    #[default]
    Candlestick,
    /// Open-High-Low-Close (OHLC) bar: vertical high–low stem with left open tick and right close tick.
    OhlcBar,
}

impl CandleStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Candlestick => "candlestick",
            Self::OhlcBar => "ohlc-bar",
        }
    }
}

/// Curve interpolation strategy for Line and Area charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum CurveKind {
    /// Fritsch–Butland monotone cubic Hermite spline (never overshoots extrema).
    #[default]
    Monotone,
    /// Straight line segments.
    Linear,
    /// Midpoint staircase interpolation (vertical transition placed halfway between adjacent X
    /// coordinates, matching `math::build_curve_path` and `math::build_area_band_path`).
    Step,
}

impl CurveKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Monotone => "monotone",
            Self::Linear => "linear",
            Self::Step => "step",
        }
    }
}

/// Rendering backend selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum RendererMode {
    /// Automatically selects SVG below `canvas_threshold` and HTML5 Canvas2D above on `wasm32`.
    #[default]
    Auto,
    /// Pure inline SVG (works across Web, Desktop, Mobile, Blitz Native & SSR).
    Svg,
    /// HiDPI HTML5 `<canvas>` 2D on `wasm32` (falls back to SVG on Desktop/SSR/Blitz).
    Canvas,
}

/// Tooltip presentation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum TooltipMode {
    #[default]
    Cursor,
    Pinned,
    Inline,
    Off,
}

impl TooltipMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cursor => "cursor",
            Self::Pinned => "pinned",
            Self::Inline => "inline",
            Self::Off => "off",
        }
    }
}

/// Indicator marker style inside `chart::Tooltip`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum TooltipIndicator {
    #[default]
    Dot,
    Line,
    Dashed,
}

impl TooltipIndicator {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dot => "dot",
            Self::Line => "line",
            Self::Dashed => "dashed",
        }
    }
}

/// Data-reduction strategy applied when `SceneConfig::max_points` is set or datasets exceed
/// the adaptive threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum DownsampleMode {
    /// Chart-aware default: applies LTTB to continuous line/area/sparkline and OHLC aggregation
    /// to `Candlestick` when `max_points` is set. When `max_points` is `None` and the dataset
    /// exceeds `ADAPTIVE_AUTO_THRESHOLD` (4,000), applies an adaptive plot-width cap
    /// (`(plot_w * 2.0).round().clamp(512.0, 2048.0)`). Preserves normal <=4,000 charts at
    /// full resolution and keeps bars/scatter/polar un-downsampled.
    #[default]
    Auto,
    /// Always applies a plot-width adaptive cap (`(plot_w * 2.0).round().clamp(256.0, 2048.0)`)
    /// on continuous/candlestick charts unless `max_points` is explicitly set.
    Adaptive,
    /// Forces LTTB downsampling even on categorical/scatter/polar charts when `max_points` is
    /// set (or adaptive cap when `None`).
    Lttb,
    /// Disables all downsampling (guaranteed full resolution).
    None,
}

/// Vertical axis assignment for dual Y-axis Cartesian charts (`Left` primary or `Right` secondary).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum YAxisSide {
    #[default]
    Left,
    Right,
}

/// Single labeled numeric data point.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DataPoint {
    pub label: String,
    pub value: f64,
    pub color: Option<String>,
}

impl DataPoint {
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            color: None,
        }
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// Named data series (assignable to the primary `Left` or secondary `Right` Y-axis).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ChartSeries {
    pub name: String,
    pub points: Vec<DataPoint>,
    pub color: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub y_axis: YAxisSide,
}

impl ChartSeries {
    pub fn new(name: impl Into<String>, points: Vec<DataPoint>) -> Self {
        Self {
            name: name.into(),
            points,
            color: None,
            y_axis: YAxisSide::Left,
        }
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Assigns this series to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }
}

/// Financial OHLC candlestick bar.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Candle {
    pub label: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

impl Candle {
    /// Creates a new OHLC candlestick bar.
    pub fn new(label: impl Into<String>, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            label: label.into(),
            open,
            high,
            low,
            close,
        }
    }

    /// Returns `true` if all four OHLC fields are finite and satisfy
    /// `low <= open.min(close)` and `high >= open.max(close)`.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.open.is_finite()
            && self.high.is_finite()
            && self.low.is_finite()
            && self.close.is_finite()
            && self.high >= self.open.max(self.close)
            && self.low <= self.open.min(self.close)
            && self.low <= self.high
    }

    /// Returns a copy whose `high` and `low` are expanded when finite so
    /// `low <= open.min(close)` and `high >= open.max(close)` hold.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut out = self.clone();
        if out.open.is_finite() && out.close.is_finite() {
            let body_hi = out.open.max(out.close);
            let body_lo = out.open.min(out.close);
            if out.high.is_finite() {
                out.high = out.high.max(body_hi);
            }
            if out.low.is_finite() {
                out.low = out.low.min(body_lo);
            }
        }
        if out.high.is_finite() && out.low.is_finite() && out.low > out.high {
            std::mem::swap(&mut out.low, &mut out.high);
        }
        out
    }
}

/// Default semantic palette (consumers can override via `palette` prop or CSS variables).
pub const DEFAULT_PALETTE: &[&str] = &[
    "#6366f1", "#38bdf8", "#22c55e", "#f59e0b", "#ec4899", "#a78bfa",
];

/// Compact human-readable number formatter delegating to [`crate::scene::format_compact_number`]
/// as the single source of truth.
#[inline]
pub fn format_number(val: f64) -> String {
    crate::scene::format_compact_number(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_number_edges() {
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(-0.0000001), "0");
        assert_eq!(format_number(-0.01), "-0.010");
        assert_eq!(format_number(999_950.0), "1.0M");
        assert_eq!(format_number(9_999.99), "10.0k");
        assert_eq!(format_number(482_000.0), "482.0k");
        assert_eq!(format_number(f64::NAN), "0");
        assert_eq!(format_number(f64::INFINITY), "0");
    }

    #[test]
    fn test_chart_kind_as_str() {
        assert_eq!(ChartKind::RadialBar.as_str(), "radial-bar");
        assert_eq!(ChartKind::Scatter.as_str(), "scatter");
        assert_eq!(ChartKind::Candlestick.as_str(), "candlestick");
        assert_eq!(ChartKind::Waterfall.as_str(), "waterfall");
        assert_eq!(CandleStyle::Candlestick.as_str(), "candlestick");
        assert_eq!(CandleStyle::OhlcBar.as_str(), "ohlc-bar");
    }

    #[test]
    fn candle_new_sets_fields() {
        let c = Candle::new("Mon", 10.0, 14.0, 9.0, 12.5);
        assert_eq!(c.label, "Mon");
        assert_eq!(c.open, 10.0);
        assert_eq!(c.high, 14.0);
        assert_eq!(c.low, 9.0);
        assert_eq!(c.close, 12.5);
    }
}
