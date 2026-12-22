//! Core data models and configuration enums for `adoreka-charts`.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Supported chart visualization kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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

/// Vertical axis assignment for dual Y-axis Cartesian charts (`Left` primary or `Right` secondary).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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

    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Assigns this series to the primary (`Left`) or secondary (`Right`) Y-axis.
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
}
