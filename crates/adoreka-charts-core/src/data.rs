//! Core data models and configuration enums for `adoreka-charts-core`.
//!
//! # Invalid-input contract
//!
//! Non-finite floats (`NaN`, `±Infinity`) are sanitized at render time rather than panicking:
//! line and area builders break segments on `NaN` gaps, bar/polar builders treat non-finite
//! values as `0.0`, and [`format_number`] returns `"0"`. Columnar constructors
//! ([`NumericSeries::try_with_x`], [`CategoricalSeries::try_new`], [`NumericSeriesRef::try_new`])
//! validate matching column lengths explicitly and return `Result<_, ColumnarError>`.

use std::fmt;
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Supported chart visualization kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
        }
    }
}

/// Curve interpolation strategy for Line and Area charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum CurveKind {
    /// Fritsch–Butland monotone cubic Hermite spline (never overshoots extrema).
    #[default]
    Monotone,
    /// Straight line segments.
    Linear,
    /// Step-after staircase interpolation (ideal for SLA ceilings & state transitions).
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

/// Data-reduction strategy applied when `SceneConfig::max_points` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum DownsampleMode {
    /// Chart-aware default: applies LTTB to `Line`, `Area`, `StackedArea`,
    /// `StackedAreaExpanded`, and `Sparkline`; OHLC bucket aggregation to `Candlestick`;
    /// and preserves all categories/points for `Bar`, `StackedBar`, `HorizontalBar`,
    /// `DivergingBar`, `Scatter`, and polar charts.
    #[default]
    Auto,
    /// Forces LTTB downsampling even on categorical/scatter/polar charts when `max_points` is set.
    Lttb,
    /// Disables downsampling even when `max_points` is set.
    None,
}

/// Vertical axis assignment for dual Y-axis Cartesian charts (`Left` primary or `Right` secondary).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

/// Default semantic palette (consumers can override via `palette` prop or CSS variables).
pub const DEFAULT_PALETTE: &[&str] = &[
    "#6366f1", "#38bdf8", "#22c55e", "#f59e0b", "#ec4899", "#a78bfa",
];

/// Compact human-readable number formatter with `-0.0` normalization and rounding boundaries.
pub fn format_number(val: f64) -> String {
    if !val.is_finite() {
        return "0".to_string();
    }
    let val = if val.abs() < 1e-12 { 0.0 } else { val };
    let abs = val.abs();
    if abs >= 999_950.0 {
        format!("{:.1}M", val / 1_000_000.0)
    } else if abs >= 9_999.95 {
        format!("{:.1}k", val / 1_000.0)
    } else if (val - val.round()).abs() < 1e-6 {
        let rounded = val.round() as i64;
        format!("{rounded}")
    } else if abs < 0.1 {
        let s = format!("{val:.3}");
        if s == "-0.000" {
            "0.000".to_string()
        } else {
            s
        }
    } else {
        let s = format!("{val:.1}");
        if s == "-0.0" { "0.0".to_string() } else { s }
    }
}

/// Validation error returned by columnar series constructors when column lengths do not match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColumnarError {
    /// The `x` (or `labels`) slice length does not match `y` (or `values`).
    LengthMismatch { expected: usize, found: usize },
}

impl fmt::Display for ColumnarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch { expected, found } => {
                write!(
                    f,
                    "column length mismatch: expected {expected}, found {found}"
                )
            }
        }
    }
}

impl std::error::Error for ColumnarError {}

/// Owned columnar numeric series without per-point `String` allocations.
///
/// Fields are private so `x` and `y` lengths can never drift out of sync.
#[derive(Debug, Clone, PartialEq)]
pub struct NumericSeries {
    name: Arc<str>,
    x: Option<Vec<f64>>,
    y: Vec<f64>,
    color: Option<Arc<str>>,
    y_axis: YAxisSide,
}

impl NumericSeries {
    /// Creates an evenly indexed numeric series from `y` values alone.
    pub fn new(name: impl Into<Arc<str>>, y: Vec<f64>) -> Self {
        Self {
            name: name.into(),
            x: None,
            y,
            color: None,
            y_axis: YAxisSide::Left,
        }
    }

    /// Creates a numeric series with explicit `x` and `y` columns, rejecting length mismatches.
    pub fn try_with_x(
        name: impl Into<Arc<str>>,
        x: Vec<f64>,
        y: Vec<f64>,
    ) -> Result<Self, ColumnarError> {
        if x.len() != y.len() {
            return Err(ColumnarError::LengthMismatch {
                expected: y.len(),
                found: x.len(),
            });
        }
        Ok(Self {
            name: name.into(),
            x: Some(x),
            y,
            color: None,
            y_axis: YAxisSide::Left,
        })
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<Arc<str>>) -> Self {
        self.color = Some(color.into());
        self
    }

    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn x(&self) -> Option<&[f64]> {
        self.x.as_deref()
    }

    pub fn y(&self) -> &[f64] {
        &self.y
    }

    pub fn len(&self) -> usize {
        self.y.len()
    }

    pub fn is_empty(&self) -> bool {
        self.y.is_empty()
    }

    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    pub fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }

    /// Borrows this series as a zero-copy [`NumericSeriesRef`].
    pub fn as_ref(&self) -> NumericSeriesRef<'_> {
        NumericSeriesRef {
            name: &self.name,
            x: self.x.as_deref(),
            y: &self.y,
        }
    }

    /// Materializes a [`ChartSeries`] for APIs that still take owned [`DataPoint`] slices.
    pub fn to_chart_series(&self) -> ChartSeries {
        let mut points = Vec::with_capacity(self.y.len());
        for (idx, &val) in self.y.iter().enumerate() {
            let label = match &self.x {
                Some(xs) => xs[idx].to_string(),
                None => idx.to_string(),
            };
            points.push(DataPoint::new(label, val));
        }
        let mut s = ChartSeries::new(self.name.as_ref(), points).with_y_axis(self.y_axis);
        if let Some(ref c) = self.color {
            s = s.with_color(c.as_ref());
        }
        s
    }
}

/// Zero-copy borrowed view over numeric columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericSeriesRef<'a> {
    name: &'a str,
    x: Option<&'a [f64]>,
    y: &'a [f64],
}

impl<'a> NumericSeriesRef<'a> {
    /// Borrows an evenly indexed slice of `y` values with zero allocations.
    pub const fn from_y(name: &'a str, y: &'a [f64]) -> Self {
        Self { name, x: None, y }
    }

    /// Borrows explicit `x` and `y` slices after checking equal lengths.
    pub fn try_new(name: &'a str, x: &'a [f64], y: &'a [f64]) -> Result<Self, ColumnarError> {
        if x.len() != y.len() {
            return Err(ColumnarError::LengthMismatch {
                expected: y.len(),
                found: x.len(),
            });
        }
        Ok(Self {
            name,
            x: Some(x),
            y,
        })
    }

    pub const fn name(&self) -> &'a str {
        self.name
    }

    pub const fn x(&self) -> Option<&'a [f64]> {
        self.x
    }

    pub const fn y(&self) -> &'a [f64] {
        self.y
    }

    pub const fn len(&self) -> usize {
        self.y.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.y.is_empty()
    }
}

/// Owned columnar categorical series storing shared `Arc<str>` labels separately from values.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoricalSeries {
    name: Arc<str>,
    labels: Vec<Arc<str>>,
    values: Vec<f64>,
    color: Option<Arc<str>>,
    y_axis: YAxisSide,
}

impl CategoricalSeries {
    /// Creates a categorical series after checking that `labels` and `values` have equal length.
    pub fn try_new(
        name: impl Into<Arc<str>>,
        labels: Vec<Arc<str>>,
        values: Vec<f64>,
    ) -> Result<Self, ColumnarError> {
        if labels.len() != values.len() {
            return Err(ColumnarError::LengthMismatch {
                expected: values.len(),
                found: labels.len(),
            });
        }
        Ok(Self {
            name: name.into(),
            labels,
            values,
            color: None,
            y_axis: YAxisSide::Left,
        })
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<Arc<str>>) -> Self {
        self.color = Some(color.into());
        self
    }

    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn labels(&self) -> &[Arc<str>] {
        &self.labels
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    pub fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }

    /// Materializes a [`ChartSeries`] for APIs that still take owned [`DataPoint`] slices.
    pub fn to_chart_series(&self) -> ChartSeries {
        let points = self
            .labels
            .iter()
            .zip(self.values.iter().copied())
            .map(|(lbl, val)| DataPoint::new(lbl.as_ref(), val))
            .collect();
        let mut s = ChartSeries::new(self.name.as_ref(), points).with_y_axis(self.y_axis);
        if let Some(ref c) = self.color {
            s = s.with_color(c.as_ref());
        }
        s
    }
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
    }

    #[test]
    fn columnar_series_validates_lengths_and_converts() {
        let err = NumericSeries::try_with_x("s", vec![1.0], vec![10.0, 20.0]).unwrap_err();
        assert_eq!(
            err,
            ColumnarError::LengthMismatch {
                expected: 2,
                found: 1
            }
        );

        let num = NumericSeries::try_with_x("temp", vec![1.0, 2.0], vec![24.5, 25.0])
            .unwrap()
            .with_y_axis(YAxisSide::Right);
        assert_eq!(num.len(), 2);
        assert_eq!(num.as_ref().y(), &[24.5, 25.0]);
        assert_eq!(num.to_chart_series().y_axis, YAxisSide::Right);

        let borrowed = NumericSeriesRef::try_new("b", &[0.0, 1.0], &[3.0, 4.0]).unwrap();
        assert_eq!(borrowed.x(), Some(&[0.0, 1.0][..]));
        assert!(NumericSeriesRef::try_new("bad", &[0.0], &[3.0, 4.0]).is_err());

        let cat = CategoricalSeries::try_new(
            "sales",
            vec![Arc::from("Jan"), Arc::from("Feb")],
            vec![100.0, 150.0],
        )
        .unwrap();
        assert_eq!(cat.to_chart_series().points.len(), 2);
        assert!(CategoricalSeries::try_new("bad", vec![Arc::from("Jan")], vec![]).is_err());
    }
}
