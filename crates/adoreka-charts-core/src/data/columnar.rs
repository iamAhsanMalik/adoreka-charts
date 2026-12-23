//! Columnar numeric and categorical series types for zero-clone ingestion, streaming updates,
//! and invariant-checked deserialization.

use std::fmt;
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{ChartSeries, DataPoint, YAxisSide};

/// Validation error returned by columnar series constructors, mutators, and deserialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ColumnarError {
    /// The `x` (or `labels`) slice length does not match `y` (or `values`).
    LengthMismatch {
        /// Expected number of elements.
        expected: usize,
        /// Actual number of elements provided.
        found: usize,
    },
    /// A streaming push method did not match whether the series stores explicit `x` coordinates.
    ModeMismatch {
        /// `true` when the series requires `push_xy`; `false` when it requires `push_y`.
        expected_explicit_x: bool,
    },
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
            Self::ModeMismatch {
                expected_explicit_x: true,
            } => write!(
                f,
                "cannot push_y onto a series with explicit x coordinates; use push_xy"
            ),
            Self::ModeMismatch {
                expected_explicit_x: false,
            } => write!(
                f,
                "cannot push_xy onto an evenly indexed series without x coordinates; use push_y"
            ),
        }
    }
}

impl std::error::Error for ColumnarError {}

#[cfg(feature = "serde")]
#[derive(Deserialize)]
struct RawNumericSeries {
    name: Arc<str>,
    x: Option<Vec<f64>>,
    y: Vec<f64>,
    #[serde(default)]
    color: Option<Arc<str>>,
    #[serde(default)]
    y_axis: YAxisSide,
}

#[cfg(feature = "serde")]
impl TryFrom<RawNumericSeries> for NumericSeries {
    type Error = ColumnarError;

    fn try_from(raw: RawNumericSeries) -> Result<Self, Self::Error> {
        let mut s = match raw.x {
            Some(x) => Self::try_with_x(raw.name, x, raw.y)?,
            None => Self::new(raw.name, raw.y),
        };
        s.color = raw.color;
        s.y_axis = raw.y_axis;
        Ok(s)
    }
}

/// Owned columnar numeric series without per-point `String` allocations.
///
/// Fields are private so `x` and `y` lengths can never drift out of sync (including during
/// deserialization via `serde(try_from = ...)`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "RawNumericSeries"))]
pub struct NumericSeries {
    name: Arc<str>,
    x: Option<Vec<f64>>,
    y: Vec<f64>,
    #[cfg_attr(feature = "serde", serde(default))]
    color: Option<Arc<str>>,
    #[cfg_attr(feature = "serde", serde(default))]
    y_axis: YAxisSide,
}

impl NumericSeries {
    /// Creates an evenly indexed numeric series from `y` values alone.
    #[must_use]
    pub fn new(name: impl Into<Arc<str>>, y: Vec<f64>) -> Self {
        Self {
            name: name.into(),
            x: None,
            y,
            color: None,
            y_axis: YAxisSide::Left,
        }
    }

    /// Creates an empty evenly indexed numeric series pre-allocated for `capacity` samples.
    #[must_use]
    pub fn with_capacity(name: impl Into<Arc<str>>, capacity: usize) -> Self {
        Self {
            name: name.into(),
            x: None,
            y: Vec::with_capacity(capacity),
            color: None,
            y_axis: YAxisSide::Left,
        }
    }

    /// Creates an empty `(x, y)` numeric series pre-allocated for `capacity` samples.
    #[must_use]
    pub fn with_xy_capacity(name: impl Into<Arc<str>>, capacity: usize) -> Self {
        Self {
            name: name.into(),
            x: Some(Vec::with_capacity(capacity)),
            y: Vec::with_capacity(capacity),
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

    /// Sets a literal CSS color override for this series.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<Arc<str>>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Assigns this series to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    /// Appends a single `y` sample to an evenly indexed series.
    /// Returns [`ColumnarError::ModeMismatch`] if this series tracks explicit `x` coordinates.
    pub fn push_y(&mut self, y: f64) -> Result<(), ColumnarError> {
        if self.x.is_some() {
            return Err(ColumnarError::ModeMismatch {
                expected_explicit_x: true,
            });
        }
        self.y.push(y);
        Ok(())
    }

    /// Appends a single `(x, y)` sample to a series with explicit `x` coordinates.
    /// Returns [`ColumnarError::ModeMismatch`] if this series is evenly indexed (`x` is `None`).
    pub fn push_xy(&mut self, x: f64, y: f64) -> Result<(), ColumnarError> {
        match &mut self.x {
            Some(xs) => {
                xs.push(x);
                self.y.push(y);
                Ok(())
            }
            None => Err(ColumnarError::ModeMismatch {
                expected_explicit_x: false,
            }),
        }
    }

    /// Drops the oldest `count` samples (clamped to `self.len()`), keeping `x` and `y` aligned.
    pub fn drain_oldest(&mut self, count: usize) {
        let drop_n = count.min(self.y.len());
        if drop_n == 0 {
            return;
        }
        self.y.drain(..drop_n);
        if let Some(ref mut xs) = self.x {
            xs.drain(..drop_n);
        }
    }

    /// Keeps only the most recent `max_len` samples (rolling-window helper).
    pub fn retain_latest(&mut self, max_len: usize) {
        let excess = self.y.len().saturating_sub(max_len);
        self.drain_oldest(excess);
    }

    /// Truncates the series to at most `len` samples, keeping `x` and `y` aligned.
    pub fn truncate(&mut self, len: usize) {
        self.y.truncate(len);
        if let Some(ref mut xs) = self.x {
            xs.truncate(len);
        }
    }

    /// Removes all samples while retaining allocated buffer capacity.
    pub fn clear(&mut self) {
        self.y.clear();
        if let Some(ref mut xs) = self.x {
            xs.clear();
        }
    }

    /// Decomposes this series into its owned `(name, x, y)` columns without copying.
    #[must_use]
    pub fn into_parts(self) -> (Arc<str>, Option<Vec<f64>>, Vec<f64>) {
        (self.name, self.x, self.y)
    }

    /// Series name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Optional explicit X coordinate column.
    #[must_use]
    pub fn x(&self) -> Option<&[f64]> {
        self.x.as_deref()
    }

    /// Y value column.
    #[must_use]
    pub fn y(&self) -> &[f64] {
        &self.y
    }

    /// Number of samples.
    #[must_use]
    pub fn len(&self) -> usize {
        self.y.len()
    }

    /// Returns `true` if the series contains no samples.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.y.is_empty()
    }

    /// Optional literal CSS color override.
    #[must_use]
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// Assigned Y-axis side.
    #[must_use]
    pub fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }

    /// Borrows this series as a zero-copy [`NumericSeriesRef`], preserving color and axis side.
    #[must_use]
    pub fn as_ref(&self) -> NumericSeriesRef<'_> {
        NumericSeriesRef {
            name: &self.name,
            x: self.x.as_deref(),
            y: &self.y,
            color: self.color.as_deref(),
            y_axis: self.y_axis,
        }
    }

    /// Materializes a [`ChartSeries`] for APIs that still take owned [`DataPoint`] slices.
    #[must_use]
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
    color: Option<&'a str>,
    y_axis: YAxisSide,
}

impl<'a> NumericSeriesRef<'a> {
    /// Borrows an evenly indexed slice of `y` values with zero allocations.
    #[must_use]
    pub const fn from_y(name: &'a str, y: &'a [f64]) -> Self {
        Self {
            name,
            x: None,
            y,
            color: None,
            y_axis: YAxisSide::Left,
        }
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
            color: None,
            y_axis: YAxisSide::Left,
        })
    }

    /// Sets a literal CSS color override.
    #[must_use]
    pub const fn with_color(mut self, color: &'a str) -> Self {
        self.color = Some(color);
        self
    }

    /// Assigns this series to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub const fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    /// Series name.
    #[must_use]
    pub const fn name(&self) -> &'a str {
        self.name
    }

    /// Optional explicit X coordinate slice.
    #[must_use]
    pub const fn x(&self) -> Option<&'a [f64]> {
        self.x
    }

    /// Y value slice.
    #[must_use]
    pub const fn y(&self) -> &'a [f64] {
        self.y
    }

    /// Number of samples.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.y.len()
    }

    /// Returns `true` if the series contains no samples.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.y.is_empty()
    }

    /// Optional literal CSS color override.
    #[must_use]
    pub const fn color(&self) -> Option<&'a str> {
        self.color
    }

    /// Assigned Y-axis side.
    #[must_use]
    pub const fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }
}

#[cfg(feature = "serde")]
#[derive(Deserialize)]
struct RawCategoricalSeries {
    name: Arc<str>,
    labels: Vec<Arc<str>>,
    values: Vec<f64>,
    #[serde(default)]
    color: Option<Arc<str>>,
    #[serde(default)]
    y_axis: YAxisSide,
}

#[cfg(feature = "serde")]
impl TryFrom<RawCategoricalSeries> for CategoricalSeries {
    type Error = ColumnarError;

    fn try_from(raw: RawCategoricalSeries) -> Result<Self, Self::Error> {
        let mut s = Self::try_new(raw.name, raw.labels, raw.values)?;
        s.color = raw.color;
        s.y_axis = raw.y_axis;
        Ok(s)
    }
}

/// Owned columnar categorical series storing shared `Arc<str>` labels separately from values.
///
/// Fields are private so `labels` and `values` lengths can never drift out of sync (including
/// during deserialization via `serde(try_from = ...)`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "RawCategoricalSeries"))]
pub struct CategoricalSeries {
    name: Arc<str>,
    labels: Vec<Arc<str>>,
    values: Vec<f64>,
    #[cfg_attr(feature = "serde", serde(default))]
    color: Option<Arc<str>>,
    #[cfg_attr(feature = "serde", serde(default))]
    y_axis: YAxisSide,
}

impl CategoricalSeries {
    /// Creates an empty categorical series pre-allocated for `capacity` entries.
    #[must_use]
    pub fn with_capacity(name: impl Into<Arc<str>>, capacity: usize) -> Self {
        Self {
            name: name.into(),
            labels: Vec::with_capacity(capacity),
            values: Vec::with_capacity(capacity),
            color: None,
            y_axis: YAxisSide::Left,
        }
    }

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

    /// Sets a literal CSS color override.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<Arc<str>>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Assigns this series to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    /// Appends a single `(label, value)` entry.
    pub fn push(&mut self, label: impl Into<Arc<str>>, value: f64) {
        self.labels.push(label.into());
        self.values.push(value);
    }

    /// Drops the oldest `count` entries (clamped to `self.len()`).
    pub fn drain_oldest(&mut self, count: usize) {
        let drop_n = count.min(self.values.len());
        if drop_n == 0 {
            return;
        }
        self.labels.drain(..drop_n);
        self.values.drain(..drop_n);
    }

    /// Keeps only the most recent `max_len` entries (rolling-window helper).
    pub fn retain_latest(&mut self, max_len: usize) {
        let excess = self.values.len().saturating_sub(max_len);
        self.drain_oldest(excess);
    }

    /// Truncates the series to at most `len` entries.
    pub fn truncate(&mut self, len: usize) {
        self.labels.truncate(len);
        self.values.truncate(len);
    }

    /// Removes all entries while retaining allocated buffer capacity.
    pub fn clear(&mut self) {
        self.labels.clear();
        self.values.clear();
    }

    /// Decomposes this series into its owned `(name, labels, values)` columns without copying.
    #[must_use]
    pub fn into_parts(self) -> (Arc<str>, Vec<Arc<str>>, Vec<f64>) {
        (self.name, self.labels, self.values)
    }

    /// Series name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Category label slice.
    #[must_use]
    pub fn labels(&self) -> &[Arc<str>] {
        &self.labels
    }

    /// Numeric value slice.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if the series contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Optional literal CSS color override.
    #[must_use]
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// Assigned Y-axis side.
    #[must_use]
    pub fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }

    /// Borrows this series as a zero-copy [`CategoricalSeriesRef`], preserving color and axis side.
    #[must_use]
    pub fn as_ref(&self) -> CategoricalSeriesRef<'_> {
        CategoricalSeriesRef {
            name: &self.name,
            labels: LabelSlice::ArcStr(&self.labels),
            values: &self.values,
            color: self.color.as_deref(),
            y_axis: self.y_axis,
        }
    }

    /// Materializes a [`ChartSeries`] for APIs that still take owned [`DataPoint`] slices.
    #[must_use]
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

/// Zero-copy borrowed slice of category labels supporting both `&[&str]` and `&[Arc<str>]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelSlice<'a> {
    /// Borrowed slice of plain string slices (`&[&str]`).
    Str(&'a [&'a str]),
    /// Borrowed slice of shared `Arc<str>` labels (`&[Arc<str>]`).
    ArcStr(&'a [Arc<str>]),
}

impl<'a> LabelSlice<'a> {
    /// Number of labels in this slice.
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::Str(s) => s.len(),
            Self::ArcStr(s) => s.len(),
        }
    }

    /// Returns `true` if this slice is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Retrieves the label at index `i` without allocating.
    #[must_use]
    pub fn get(&self, i: usize) -> Option<&'a str> {
        match self {
            Self::Str(s) => s.get(i).copied(),
            Self::ArcStr(s) => s.get(i).map(Arc::as_ref),
        }
    }
}

/// Zero-copy borrowed view over categorical label and numeric value columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CategoricalSeriesRef<'a> {
    name: &'a str,
    labels: LabelSlice<'a>,
    values: &'a [f64],
    color: Option<&'a str>,
    y_axis: YAxisSide,
}

impl<'a> CategoricalSeriesRef<'a> {
    /// Borrows plain `&[&str]` labels and `&[f64]` values after checking equal lengths.
    pub fn try_new(
        name: &'a str,
        labels: &'a [&'a str],
        values: &'a [f64],
    ) -> Result<Self, ColumnarError> {
        if labels.len() != values.len() {
            return Err(ColumnarError::LengthMismatch {
                expected: values.len(),
                found: labels.len(),
            });
        }
        Ok(Self {
            name,
            labels: LabelSlice::Str(labels),
            values,
            color: None,
            y_axis: YAxisSide::Left,
        })
    }

    /// Borrows `&[Arc<str>]` labels and `&[f64]` values after checking equal lengths.
    pub fn try_from_arc(
        name: &'a str,
        labels: &'a [Arc<str>],
        values: &'a [f64],
    ) -> Result<Self, ColumnarError> {
        if labels.len() != values.len() {
            return Err(ColumnarError::LengthMismatch {
                expected: values.len(),
                found: labels.len(),
            });
        }
        Ok(Self {
            name,
            labels: LabelSlice::ArcStr(labels),
            values,
            color: None,
            y_axis: YAxisSide::Left,
        })
    }

    /// Sets a literal CSS color override.
    #[must_use]
    pub const fn with_color(mut self, color: &'a str) -> Self {
        self.color = Some(color);
        self
    }

    /// Assigns this series to the primary (`Left`) or secondary (`Right`) Y-axis.
    #[must_use]
    pub const fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    /// Series name.
    #[must_use]
    pub const fn name(&self) -> &'a str {
        self.name
    }

    /// Borrowed category label slice.
    #[must_use]
    pub const fn labels(&self) -> LabelSlice<'a> {
        self.labels
    }

    /// Numeric value slice.
    #[must_use]
    pub const fn values(&self) -> &'a [f64] {
        self.values
    }

    /// Number of entries.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if the series contains no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Optional literal CSS color override.
    #[must_use]
    pub const fn color(&self) -> Option<&'a str> {
        self.color
    }

    /// Assigned Y-axis side.
    #[must_use]
    pub const fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }
}

/// Unified borrowed input view accepted by chart scene builders.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum ChartData<'a> {
    /// Owned point-based [`ChartSeries`] slice.
    Series(&'a [ChartSeries]),
    /// Zero-copy borrowed [`NumericSeriesRef`] slice.
    Numeric(&'a [NumericSeriesRef<'a>]),
    /// Owned [`NumericSeries`] slice (no temporary `Vec<NumericSeriesRef>` required).
    NumericOwned(&'a [NumericSeries]),
    /// Zero-copy borrowed [`CategoricalSeriesRef`] slice (supports `&[&str]` and `&[Arc<str>]`).
    Categorical(&'a [CategoricalSeriesRef<'a>]),
    /// Owned [`CategoricalSeries`] slice.
    CategoricalOwned(&'a [CategoricalSeries]),
    /// OHLC [`Candle`](super::Candle) slice for candlestick charts.
    Candles(&'a [super::Candle]),
}

#[cfg(test)]
mod tests {
    use super::*;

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
            .with_color("#38bdf8")
            .with_y_axis(YAxisSide::Right);
        assert_eq!(num.len(), 2);
        let num_ref = num.as_ref();
        assert_eq!(num_ref.y(), &[24.5, 25.0]);
        assert_eq!(num_ref.color(), Some("#38bdf8"));
        assert_eq!(num_ref.y_axis(), YAxisSide::Right);
        assert_eq!(num.to_chart_series().y_axis, YAxisSide::Right);

        let borrowed = NumericSeriesRef::try_new("b", &[0.0, 1.0], &[3.0, 4.0])
            .unwrap()
            .with_color("#22c55e")
            .with_y_axis(YAxisSide::Right);
        assert_eq!(borrowed.x(), Some(&[0.0, 1.0][..]));
        assert_eq!(borrowed.color(), Some("#22c55e"));
        assert_eq!(borrowed.y_axis(), YAxisSide::Right);
        assert!(NumericSeriesRef::try_new("bad", &[0.0], &[3.0, 4.0]).is_err());

        let labels = vec![Arc::from("Jan"), Arc::from("Feb")];
        let cat = CategoricalSeries::try_new("sales", labels.clone(), vec![100.0, 150.0])
            .unwrap()
            .with_color("#f59e0b")
            .with_y_axis(YAxisSide::Right);
        let cat_ref = cat.as_ref();
        assert_eq!(cat_ref.name(), "sales");
        assert_eq!(cat_ref.color(), Some("#f59e0b"));
        assert_eq!(cat_ref.y_axis(), YAxisSide::Right);
        assert_eq!(cat_ref.labels().get(0), Some("Jan"));
        assert_eq!(cat.to_chart_series().points.len(), 2);
        assert!(CategoricalSeries::try_new("bad", vec![Arc::from("Jan")], vec![]).is_err());
        assert!(CategoricalSeriesRef::try_from_arc("bad", &labels, &[1.0]).is_err());

        let str_cat = CategoricalSeriesRef::try_new("s", &["Q1", "Q2"], &[1.0, 2.0]).unwrap();
        assert_eq!(str_cat.labels().get(1), Some("Q2"));
    }

    #[test]
    fn streaming_rolling_window_preserves_invariants() {
        let mut s = NumericSeries::with_xy_capacity("live", 8);
        assert_eq!(
            s.push_y(1.0),
            Err(ColumnarError::ModeMismatch {
                expected_explicit_x: true
            })
        );
        let mut even = NumericSeries::with_capacity("even", 4);
        assert_eq!(
            even.push_xy(0.0, 1.0),
            Err(ColumnarError::ModeMismatch {
                expected_explicit_x: false
            })
        );
        s.push_xy(0.0, 10.0).unwrap();
        s.push_xy(1.0, 20.0).unwrap();
        s.push_xy(2.0, 30.0).unwrap();
        s.retain_latest(2);
        assert_eq!(s.x(), Some(&[1.0, 2.0][..]));
        assert_eq!(s.y(), &[20.0, 30.0]);
        s.truncate(1);
        assert_eq!(s.len(), 1);
        s.clear();
        assert!(s.is_empty());

        let mut c = CategoricalSeries::with_capacity("cat", 4);
        c.push("A", 1.0);
        c.push("B", 2.0);
        c.push("C", 3.0);
        c.drain_oldest(1);
        assert_eq!(c.values(), &[2.0, 3.0]);
        let (name, lbls, vals) = c.into_parts();
        assert_eq!(name.as_ref(), "cat");
        assert_eq!(lbls.len(), vals.len());
    }
}
