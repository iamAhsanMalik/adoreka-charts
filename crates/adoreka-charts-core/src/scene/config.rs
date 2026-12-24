//! Builder configuration (`SceneConfig`) passed into chart scene compilers.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use std::collections::BTreeSet;

use crate::data::{CandleStyle, ChartKind, CurveKind, DEFAULT_PALETTE, DownsampleMode};

use super::format::{ValueFormatter, format_opt};
use super::scale::{ReferenceBand, ReferenceLine, ScaleDomain, XScaleKind, YScaleKind};

/// Resolution strategy when `join_by_label` encounters duplicate labels within the same series.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum JoinDuplicatePolicy {
    /// Keep the last value encountered for a duplicate label (default).
    #[default]
    Last,
    /// Keep the first value encountered for a duplicate label.
    First,
    /// Sum all finite values for a duplicate label (`NaN` if none are finite).
    Sum,
    /// Average all finite values for a duplicate label (`NaN` if none are finite).
    Mean,
}

/// Configuration passed into chart scene builders.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SceneConfig {
    /// Chart visualization kind.
    pub kind: ChartKind,
    /// Line/area interpolation curve mode.
    pub curve: CurveKind,
    /// Logical SVG/Canvas width in user units.
    pub width: f64,
    /// Logical SVG/Canvas height in user units.
    pub height: f64,
    /// Whether to draw gridlines.
    pub show_grid: bool,
    /// Whether to draw axis tick labels.
    pub show_axes: bool,
    /// Whether to draw value labels on marks.
    pub show_labels: bool,
    /// Whether to draw marker dots on line/area charts.
    pub show_dots: bool,
    /// Donut inner radius ratio (`0.25..=0.85`).
    pub inner_radius: f64,
    /// Optional KPI center label for Donut/RadialBar.
    pub center_label: String,
    /// Optional KPI center sublabel for Donut/RadialBar.
    pub center_sublabel: String,
    /// Whether RadialBar uses a semi-circular arc.
    pub radial_semi: bool,
    /// Explicit point/candle cap for downsampling (`None` uses `downsample_mode` defaults).
    pub max_points: Option<usize>,
    /// Data-reduction strategy used when `max_points` is set or datasets exceed the adaptive cap.
    pub downsample_mode: DownsampleMode,
    /// Color palette cycled across series/slices.
    pub palette: Vec<String>,
    /// X-axis scaling mode (`Category`, `Linear`, or `Time`).
    pub x_scale: XScaleKind,
    /// Optional explicit X-axis domain bounds (`min` and/or `max`, used with `Linear` or `Time`).
    pub x_domain: ScaleDomain,
    /// Optional custom formatter for continuous X-axis ticks (`Linear` or `Time`).
    pub x_formatter: Option<ValueFormatter>,
    /// Optional inclusive bucket index window `(start, end)` in full sorted dataset space
    /// for interactive brush/zoom (sliced BEFORE `max_points` LTTB/OHLC downsampling).
    pub brush_range: Option<(usize, usize)>,
    /// Primary (left) Y-axis scaling mode (`Linear` or `Log`).
    pub y_scale: YScaleKind,
    /// Optional explicit primary (left) Y-axis domain bounds (`min` and/or `max`).
    pub y_domain: ScaleDomain,
    /// Target number of Y-axis ticks (clamped to `2..=12`; defaults to `4`).
    pub y_tick_count: usize,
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
    /// When `true`, aligns multiple series by label (union of labels) instead of raw index.
    pub join_by_label: bool,
    /// Policy for resolving duplicate labels within a single series when `join_by_label` is enabled.
    pub join_duplicate_policy: JoinDuplicatePolicy,
    /// Visual rendering style for [`ChartKind::Candlestick`] (`Candlestick` or `OhlcBar`).
    pub candle_style: CandleStyle,
    /// Optional per-candle volume values rendered in a synchronized lower volume pane.
    pub candle_volumes: Vec<f64>,
    /// Zero-based bucket indices in [`ChartKind::Waterfall`] that render as subtotal/total bars
    /// anchored at `0.0` up to the running cumulative total.
    pub waterfall_totals: BTreeSet<usize>,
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
            x_formatter: None,
            brush_range: None,
            y_scale: YScaleKind::Linear,
            y_domain: ScaleDomain::auto(),
            y_tick_count: 4,
            y_formatter: None,
            y2_scale: YScaleKind::Linear,
            y2_domain: ScaleDomain::auto(),
            y2_formatter: None,
            reference_lines: Vec::new(),
            reference_bands: Vec::new(),
            join_by_label: false,
            join_duplicate_policy: JoinDuplicatePolicy::Last,
            candle_style: CandleStyle::Candlestick,
            candle_volumes: Vec::new(),
            waterfall_totals: BTreeSet::new(),
        }
    }
}

impl SceneConfig {
    /// Creates a new [`SceneConfig`] with defaults for the given [`ChartKind`].
    #[must_use]
    pub fn new(kind: ChartKind) -> Self {
        Self::default().with_kind(kind)
    }

    #[must_use]
    pub fn with_kind(mut self, kind: ChartKind) -> Self {
        self.kind = kind;
        self
    }

    #[must_use]
    pub fn with_curve(mut self, curve: CurveKind) -> Self {
        self.curve = curve;
        self
    }

    #[must_use]
    pub fn with_size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    #[must_use]
    pub fn with_show_grid(mut self, show: bool) -> Self {
        self.show_grid = show;
        self
    }

    #[must_use]
    pub fn with_show_axes(mut self, show: bool) -> Self {
        self.show_axes = show;
        self
    }

    #[must_use]
    pub fn with_show_labels(mut self, show: bool) -> Self {
        self.show_labels = show;
        self
    }

    #[must_use]
    pub fn with_show_dots(mut self, show: bool) -> Self {
        self.show_dots = show;
        self
    }

    #[must_use]
    pub fn with_inner_radius(mut self, ratio: f64) -> Self {
        self.inner_radius = ratio;
        self
    }

    #[must_use]
    pub fn with_center_label(mut self, label: impl Into<String>) -> Self {
        self.center_label = label.into();
        self
    }

    #[must_use]
    pub fn with_center_sublabel(mut self, sublabel: impl Into<String>) -> Self {
        self.center_sublabel = sublabel.into();
        self
    }

    #[must_use]
    pub fn with_radial_semi(mut self, semi: bool) -> Self {
        self.radial_semi = semi;
        self
    }

    #[must_use]
    pub fn with_max_points(mut self, max_points: impl Into<Option<usize>>) -> Self {
        self.max_points = max_points.into();
        self
    }

    #[must_use]
    pub fn with_downsample_mode(mut self, mode: DownsampleMode) -> Self {
        self.downsample_mode = mode;
        self
    }

    #[must_use]
    pub fn with_palette(mut self, palette: Vec<String>) -> Self {
        self.palette = palette;
        self
    }

    #[must_use]
    pub fn with_brush_range(mut self, range: impl Into<Option<(usize, usize)>>) -> Self {
        self.brush_range = range.into();
        self
    }

    #[must_use]
    pub fn with_x_scale(mut self, scale: XScaleKind) -> Self {
        self.x_scale = scale;
        self
    }

    #[must_use]
    pub fn with_x_domain(mut self, domain: ScaleDomain) -> Self {
        self.x_domain = domain;
        self
    }

    #[must_use]
    pub fn with_x_formatter(mut self, formatter: impl Into<Option<ValueFormatter>>) -> Self {
        self.x_formatter = formatter.into();
        self
    }

    #[must_use]
    pub fn with_y_scale(mut self, scale: YScaleKind) -> Self {
        self.y_scale = scale;
        self
    }

    #[must_use]
    pub fn with_y_domain(mut self, domain: ScaleDomain) -> Self {
        self.y_domain = domain;
        self
    }

    #[must_use]
    pub fn with_y_tick_count(mut self, count: usize) -> Self {
        self.y_tick_count = count.clamp(2, 12);
        self
    }

    #[must_use]
    pub fn with_y_formatter(mut self, formatter: impl Into<Option<ValueFormatter>>) -> Self {
        self.y_formatter = formatter.into();
        self
    }

    #[must_use]
    pub fn with_y2_scale(mut self, scale: YScaleKind) -> Self {
        self.y2_scale = scale;
        self
    }

    #[must_use]
    pub fn with_y2_domain(mut self, domain: ScaleDomain) -> Self {
        self.y2_domain = domain;
        self
    }

    #[must_use]
    pub fn with_y2_formatter(mut self, formatter: impl Into<Option<ValueFormatter>>) -> Self {
        self.y2_formatter = formatter.into();
        self
    }

    #[must_use]
    pub fn with_reference_lines(mut self, lines: Vec<ReferenceLine>) -> Self {
        self.reference_lines = lines;
        self
    }

    #[must_use]
    pub fn with_reference_bands(mut self, bands: Vec<ReferenceBand>) -> Self {
        self.reference_bands = bands;
        self
    }

    #[must_use]
    pub fn with_join_by_label(mut self, join: bool) -> Self {
        self.join_by_label = join;
        self
    }

    #[must_use]
    pub fn with_join_duplicate_policy(mut self, policy: JoinDuplicatePolicy) -> Self {
        self.join_duplicate_policy = policy;
        self
    }

    #[must_use]
    pub fn with_candle_style(mut self, style: CandleStyle) -> Self {
        self.candle_style = style;
        self
    }

    #[must_use]
    pub fn with_candle_volumes(mut self, volumes: Vec<f64>) -> Self {
        self.candle_volumes = volumes;
        self
    }

    #[must_use]
    pub fn with_waterfall_totals(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.waterfall_totals = indices.into_iter().collect();
        self
    }

    /// Formats a value using `y_formatter`, falling back to `format_compact_number`.
    #[inline]
    pub fn format_y(&self, v: f64) -> String {
        format_opt(self.y_formatter.as_ref(), v)
    }

    /// Formats a value using `y2_formatter`, falling back to `format_compact_number`.
    #[inline]
    pub fn format_y2(&self, v: f64) -> String {
        format_opt(self.y2_formatter.as_ref(), v)
    }

    /// Returns the sanitized Y-axis tick target clamped to `2..=12`.
    #[inline]
    pub const fn effective_y_ticks(&self) -> usize {
        if self.y_tick_count < 2 {
            2
        } else if self.y_tick_count > 12 {
            12
        } else {
            self.y_tick_count
        }
    }
}
