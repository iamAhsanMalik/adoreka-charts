//! Builder configuration (`SceneConfig`) passed into chart scene compilers.

use crate::data::{ChartKind, CurveKind, DEFAULT_PALETTE, DownsampleMode};

use super::format::{ValueFormatter, format_opt};
use super::scale::{ReferenceBand, ReferenceLine, ScaleDomain, XScaleKind, YScaleKind};

/// Configuration passed into chart scene builders.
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
    /// Data-reduction strategy used when `max_points` is set or datasets exceed the adaptive cap.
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

impl SceneConfig {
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
    pub fn with_max_points(mut self, max_points: Option<usize>) -> Self {
        self.max_points = max_points;
        self
    }

    #[must_use]
    pub fn with_downsample_mode(mut self, mode: DownsampleMode) -> Self {
        self.downsample_mode = mode;
        self
    }

    #[must_use]
    pub fn with_brush_range(mut self, range: Option<(usize, usize)>) -> Self {
        self.brush_range = range;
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
    pub fn with_y_formatter(mut self, formatter: Option<ValueFormatter>) -> Self {
        self.y_formatter = formatter;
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
    pub fn with_y2_formatter(mut self, formatter: Option<ValueFormatter>) -> Self {
        self.y2_formatter = formatter;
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
}
