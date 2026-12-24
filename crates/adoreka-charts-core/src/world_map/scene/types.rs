//! Public configuration and compiled scene-IR types for the `world_map` engine.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::geodesy::RouteMode;
use crate::world_map::meta::Continent;
use crate::world_map::projection::{MapProjection, ProjectedPoint};

/// Choropleth color normalization scale mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ChoroplethScale {
    /// Linear ratio against the maximum positive country value (default).
    #[default]
    Linear,
    /// Logarithmic scaling (`ln`) for heavily skewed distributions (guards `<= 0.0`, `NaN`, `inf`).
    Log,
    /// Rank/quantile scaling mapping countries evenly across percentile bands (handles ties cleanly).
    Quantile,
}

impl ChoroplethScale {
    /// Stable kebab-case identifier for `data-*` attributes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Log => "log",
            Self::Quantile => "quantile",
        }
    }

    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Log => "Log",
            Self::Quantile => "Quantile",
        }
    }
}

/// Optional status classification for [`MapMarker`] bubbles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MarkerStatus {
    /// Generic neutral marker (default).
    #[default]
    Normal,
    /// Operational / healthy status indicator.
    Healthy,
    /// Warning / degraded status indicator.
    Degraded,
    /// Critical / outage status indicator.
    Outage,
}

impl MarkerStatus {
    /// Stable kebab-case status attribute value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Outage => "outage",
        }
    }

    /// Human-readable label for tooltips and accessibility tables.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Healthy => "Healthy",
            Self::Degraded => "Degraded",
            Self::Outage => "Outage",
        }
    }

    /// Default semantic fill color when a marker omits an explicit `color`.
    pub const fn default_color(self) -> &'static str {
        match self {
            Self::Normal => "#6366f1",
            Self::Healthy => "#22c55e",
            Self::Degraded => "#f59e0b",
            Self::Outage => "#ef4444",
        }
    }
}

/// Arbitrary geographic point marker / proportional bubble rendered on the map.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MapMarker {
    pub id: String,
    pub label: String,
    pub lon: f64,
    pub lat: f64,
    /// Optional numeric metric used to scale marker bubble radius proportionally.
    #[cfg_attr(feature = "serde", serde(default))]
    pub value: Option<f64>,
    /// Optional explicit CSS fill color overriding status/default color.
    #[cfg_attr(feature = "serde", serde(default))]
    pub color: Option<String>,
    /// Optional semantic status indicator.
    #[cfg_attr(feature = "serde", serde(default))]
    pub status: Option<MarkerStatus>,
    /// Enables a subtle pulsing ring animation (respects `prefers-reduced-motion`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub pulse: bool,
}

impl MapMarker {
    /// Creates a new geographic marker at `(lon, lat)` in WGS84 degrees.
    pub fn new(id: impl Into<String>, label: impl Into<String>, lon: f64, lat: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            lon,
            lat,
            value: None,
            color: None,
            status: None,
            pulse: false,
        }
    }

    /// Attaches a positive metric value for proportional radius scaling.
    #[must_use]
    pub const fn with_value(mut self, value: f64) -> Self {
        self.value = Some(value);
        self
    }

    /// Sets an explicit CSS color for this marker.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Sets an optional semantic [`MarkerStatus`].
    #[must_use]
    pub const fn with_status(mut self, status: MarkerStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Enables or disables the pulsing ring indicator.
    #[must_use]
    pub const fn with_pulse(mut self, pulse: bool) -> Self {
        self.pulse = pulse;
        self
    }
}

/// Zoom thresholds and cap controlling progressive on-map country labels.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CountryLabelConfig {
    /// Minimum zoom level at which major countries (`area_km2 >= 1_200_000`) appear.
    pub major_min_zoom: f64,
    /// Minimum zoom level at which medium countries (`area_km2 >= 250_000`) appear.
    pub medium_min_zoom: f64,
    /// Minimum zoom level at which smaller countries appear.
    pub small_min_zoom: f64,
    /// Maximum number of non-overlapping country labels rendered simultaneously.
    pub max_labels: usize,
}

impl Default for CountryLabelConfig {
    fn default() -> Self {
        Self {
            major_min_zoom: 0.9,
            medium_min_zoom: 1.6,
            small_min_zoom: 2.6,
            max_labels: 48,
        }
    }
}

impl CountryLabelConfig {
    /// Returns a panic-safe copy with finite monotonic thresholds.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let major = if self.major_min_zoom.is_finite() {
            self.major_min_zoom.clamp(0.5, 12.0)
        } else {
            0.9
        };
        let medium = if self.medium_min_zoom.is_finite() {
            self.medium_min_zoom.clamp(major, 12.0)
        } else {
            major.max(1.6)
        };
        let small = if self.small_min_zoom.is_finite() {
            self.small_min_zoom.clamp(medium, 12.0)
        } else {
            medium.max(2.6)
        };
        Self {
            major_min_zoom: major,
            medium_min_zoom: medium,
            small_min_zoom: small,
            max_labels: self.max_labels.min(177),
        }
    }
}

/// Configuration options controlling [`super::build_world_map_scene_with_config`] and [`super::build_world_map_scene_full`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct WorldMapConfig {
    /// Minimum clamped scene width in SVG user units.
    pub min_width: f64,
    /// Minimum clamped scene height in SVG user units.
    pub min_height: f64,
    /// Maximum clamped scene width/height in SVG user units.
    pub max_dimension: f64,
    /// Fallback width when the caller provides a non-finite value.
    pub fallback_width: f64,
    /// Fallback height when the caller provides a non-finite value.
    pub fallback_height: f64,
    /// Number of spherical interpolation segments per great-circle route.
    pub route_steps: usize,
    /// Normalization scale used for choropleth country intensities.
    #[cfg_attr(feature = "serde", serde(default))]
    pub choropleth_scale: ChoroplethScale,
    /// Whether zoom-aware progressive country labels are laid out into the scene.
    #[cfg_attr(feature = "serde", serde(default))]
    pub show_country_labels: bool,
    /// Zoom gating and collision cap for progressive country labels.
    #[cfg_attr(feature = "serde", serde(default))]
    pub country_label_config: CountryLabelConfig,
}

impl Default for WorldMapConfig {
    fn default() -> Self {
        Self {
            min_width: 60.0,
            min_height: 60.0,
            max_dimension: 16_384.0,
            fallback_width: 880.0,
            fallback_height: 410.0,
            route_steps: 36,
            choropleth_scale: ChoroplethScale::Linear,
            show_country_labels: false,
            country_label_config: CountryLabelConfig::default(),
        }
    }
}

impl WorldMapConfig {
    /// Sets the minimum clamped viewport dimensions.
    #[must_use]
    pub const fn with_min_size(mut self, min_width: f64, min_height: f64) -> Self {
        self.min_width = min_width;
        self.min_height = min_height;
        self
    }

    /// Sets the maximum clamped viewport dimension.
    #[must_use]
    pub const fn with_max_dimension(mut self, max_dimension: f64) -> Self {
        self.max_dimension = max_dimension;
        self
    }

    /// Sets fallback viewport dimensions used when callers pass non-finite values.
    #[must_use]
    pub const fn with_fallback_size(mut self, width: f64, height: f64) -> Self {
        self.fallback_width = width;
        self.fallback_height = height;
        self
    }

    /// Sets the number of spherical interpolation segments per great-circle route.
    #[must_use]
    pub const fn with_route_steps(mut self, steps: usize) -> Self {
        self.route_steps = steps;
        self
    }

    /// Sets the choropleth normalization scale (`Linear`, `Log`, or `Quantile`).
    #[must_use]
    pub const fn with_choropleth_scale(mut self, scale: ChoroplethScale) -> Self {
        self.choropleth_scale = scale;
        self
    }

    /// Enables or disables zoom-aware progressive country labels.
    #[must_use]
    pub const fn with_country_labels(mut self, show: bool) -> Self {
        self.show_country_labels = show;
        self
    }

    /// Sets zoom gating and collision caps for progressive country labels.
    #[must_use]
    pub const fn with_country_label_config(mut self, config: CountryLabelConfig) -> Self {
        self.country_label_config = config;
        self
    }

    /// Returns a panic-safe copy with finite positive bounds, `max_dimension >= min_*`,
    /// clamped fallbacks, and `route_steps >= 1`.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let min_w = if self.min_width.is_finite() && self.min_width > 0.0 {
            self.min_width
        } else {
            60.0
        };
        let min_h = if self.min_height.is_finite() && self.min_height > 0.0 {
            self.min_height
        } else {
            60.0
        };
        let req_max = if self.max_dimension.is_finite() && self.max_dimension > 0.0 {
            self.max_dimension
        } else {
            16_384.0
        };
        let max_dim = req_max.max(min_w).max(min_h);
        let fb_w = if self.fallback_width.is_finite() {
            self.fallback_width.clamp(min_w, max_dim)
        } else {
            880.0_f64.clamp(min_w, max_dim)
        };
        let fb_h = if self.fallback_height.is_finite() {
            self.fallback_height.clamp(min_h, max_dim)
        } else {
            410.0_f64.clamp(min_h, max_dim)
        };
        Self {
            min_width: min_w,
            min_height: min_h,
            max_dimension: max_dim,
            fallback_width: fb_w,
            fallback_height: fb_h,
            route_steps: self.route_steps.max(1),
            choropleth_scale: self.choropleth_scale,
            show_country_labels: self.show_country_labels,
            country_label_config: self.country_label_config.sanitized(),
        }
    }
}

/// Data-driven country callout pinned by user search/filter (e.g. Malaysia, Pakistan, India, US).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PinnedCountryCallout {
    pub name: String,
    pub code: String,
    pub lon: f64,
    pub lat: f64,
    pub primary_metric: String,
    pub secondary_metric: Option<String>,
    pub color: Option<String>,
}

/// Compiled SVG path, static region/ISO tags, and choropleth metadata for one Natural Earth country.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because `name` and
/// `iso2` borrow static slices.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedCountry {
    pub index: usize,
    pub name: &'static str,
    pub iso2: &'static str,
    pub continent: Continent,
    pub d: String,
    pub centroid_x: f64,
    pub centroid_y: f64,
    pub centroid_visible: bool,
    pub value: Option<f64>,
    /// Normalized choropleth intensity in `[0.0, 1.0]` when `value.is_some()`.
    pub intensity: f64,
}

/// Compiled great-circle SVG arc and geodesic metrics for one [`crate::world_map::MapRoute`].
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because `compass`
/// borrows a static string slice.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedRoute {
    pub id: String,
    pub label: String,
    pub d: String,
    pub start: ProjectedPoint,
    pub end: ProjectedPoint,
    pub color: String,
    pub mode: RouteMode,
    pub distance_km: f64,
    pub bearing_deg: f64,
    pub compass: &'static str,
    pub transit_hours: f64,
    /// Optional raw positive weight supplied on the source [`crate::world_map::MapRoute`].
    pub weight: Option<f64>,
    /// Computed SVG stroke width clamped to `[1.2, 5.0]` (defaults to `1.8` when unweighted).
    pub stroke_width: f64,
    /// Whether directional arc dash animation is enabled.
    pub animated: bool,
}

/// Projected 2D marker bubble ready for delegated `<svg>` rendering and hit-testing.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProjectedMarker {
    pub id: String,
    pub label: String,
    pub lon: f64,
    pub lat: f64,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub value: Option<f64>,
    pub color: String,
    pub status: Option<MarkerStatus>,
    pub pulse: bool,
}

/// Collision-resolved, zoom-gated country label placed directly on the map canvas.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct PlacedCountryLabel {
    pub name: &'static str,
    pub display_name: &'static str,
    pub iso2: &'static str,
    pub x: f64,
    pub y: f64,
    pub tier: u8,
}

/// Collision-resolved leader-line callout geometry.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PlacedCallout {
    pub code: String,
    pub name: String,
    pub primary_metric: String,
    pub secondary_metric: Option<String>,
    pub color: String,
    pub px: f64,
    pub py: f64,
    pub bx: f64,
    pub by: f64,
    pub tx: f64,
    pub ty: f64,
    pub box_w: f64,
    pub box_h: f64,
}

/// Complete compiled WorldMap scene cached in `Memo<Rc<ProjectedWorldScene>>` so pointer
/// hovering never re-projects any of the 177 Natural Earth countries.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because contained
/// [`ProjectedCountry`] and [`ProjectedRoute`] items borrow static string slices.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedWorldScene {
    pub width: f64,
    pub height: f64,
    pub projection: MapProjection,
    pub globe_radius: f64,
    pub graticule: Vec<String>,
    pub countries: Vec<ProjectedCountry>,
    pub routes: Vec<ProjectedRoute>,
    pub markers: Vec<ProjectedMarker>,
    pub callouts: Vec<PlacedCallout>,
    pub country_labels: Vec<PlacedCountryLabel>,
    pub choropleth_scale: ChoroplethScale,
    /// Representative scale band stops (up to 5 sorted values) for legend rendering.
    pub choropleth_breaks: Vec<f64>,
}
