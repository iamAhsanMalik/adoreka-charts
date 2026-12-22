//! Columnar numeric and categorical series types for zero-clone ingestion and validation.

use std::fmt;
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{ChartSeries, DataPoint, YAxisSide};

#[cfg(feature = "serde")]
mod arc_str_serde {
    use std::sync::Arc;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(value: &Arc<str>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(value.as_ref())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Arc<str>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Ok(Arc::from(s))
    }
}

#[cfg(feature = "serde")]
mod opt_arc_str_serde {
    use std::sync::Arc;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(value: &Option<Arc<str>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(v) => serializer.serialize_some(v.as_ref()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Arc<str>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let opt = Option::<String>::deserialize(deserializer)?;
        Ok(opt.map(Arc::from))
    }
}

#[cfg(feature = "serde")]
mod vec_arc_str_serde {
    use std::sync::Arc;

    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(value: &[Arc<str>], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(value.len()))?;
        for item in value {
            seq.serialize_element(item.as_ref())?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<Arc<str>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let items = Vec::<String>::deserialize(deserializer)?;
        Ok(items.into_iter().map(Arc::from).collect())
    }
}

/// Validation error returned by columnar series constructors when column lengths do not match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct NumericSeries {
    #[cfg_attr(feature = "serde", serde(with = "arc_str_serde"))]
    name: Arc<str>,
    x: Option<Vec<f64>>,
    y: Vec<f64>,
    #[cfg_attr(feature = "serde", serde(default, with = "opt_arc_str_serde"))]
    color: Option<Arc<str>>,
    #[cfg_attr(feature = "serde", serde(default))]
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

    /// Borrows this series as a zero-copy [`NumericSeriesRef`], preserving color and axis side.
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

    #[must_use]
    pub fn with_color(mut self, color: &'a str) -> Self {
        self.color = Some(color);
        self
    }

    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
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

    pub const fn color(&self) -> Option<&'a str> {
        self.color
    }

    pub const fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }
}

/// Owned columnar categorical series storing shared `Arc<str>` labels separately from values.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CategoricalSeries {
    #[cfg_attr(feature = "serde", serde(with = "arc_str_serde"))]
    name: Arc<str>,
    #[cfg_attr(feature = "serde", serde(with = "vec_arc_str_serde"))]
    labels: Vec<Arc<str>>,
    values: Vec<f64>,
    #[cfg_attr(feature = "serde", serde(default, with = "opt_arc_str_serde"))]
    color: Option<Arc<str>>,
    #[cfg_attr(feature = "serde", serde(default))]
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

    /// Borrows this series as a zero-copy [`CategoricalSeriesRef`], preserving color and axis side.
    pub fn as_ref(&self) -> CategoricalSeriesRef<'_> {
        CategoricalSeriesRef {
            name: &self.name,
            labels: &self.labels,
            values: &self.values,
            color: self.color.as_deref(),
            y_axis: self.y_axis,
        }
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

/// Zero-copy borrowed view over categorical label and numeric value columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CategoricalSeriesRef<'a> {
    name: &'a str,
    labels: &'a [Arc<str>],
    values: &'a [f64],
    color: Option<&'a str>,
    y_axis: YAxisSide,
}

impl<'a> CategoricalSeriesRef<'a> {
    /// Borrows explicit `labels` and `values` slices after checking equal lengths.
    pub fn try_new(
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
            labels,
            values,
            color: None,
            y_axis: YAxisSide::Left,
        })
    }

    #[must_use]
    pub fn with_color(mut self, color: &'a str) -> Self {
        self.color = Some(color);
        self
    }

    #[must_use]
    pub fn with_y_axis(mut self, side: YAxisSide) -> Self {
        self.y_axis = side;
        self
    }

    pub const fn name(&self) -> &'a str {
        self.name
    }

    pub const fn labels(&self) -> &'a [Arc<str>] {
        self.labels
    }

    pub const fn values(&self) -> &'a [f64] {
        self.values
    }

    pub const fn len(&self) -> usize {
        self.values.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub const fn color(&self) -> Option<&'a str> {
        self.color
    }

    pub const fn y_axis(&self) -> YAxisSide {
        self.y_axis
    }
}

/// Unified borrowed input view accepted by chart scene builders.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum ChartData<'a> {
    Series(&'a [ChartSeries]),
    Numeric(&'a [NumericSeriesRef<'a>]),
    Categorical(&'a [CategoricalSeries]),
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
        assert_eq!(cat.to_chart_series().points.len(), 2);
        assert!(CategoricalSeries::try_new("bad", vec![Arc::from("Jan")], vec![]).is_err());
        assert!(CategoricalSeriesRef::try_new("bad", &labels, &[1.0]).is_err());
    }
}
