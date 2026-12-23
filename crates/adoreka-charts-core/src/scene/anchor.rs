//! Sorted/joined-space brush/zoom anchor capture and resolution for live streaming charts.
//!
//! Stores continuous X values (`Linear`/`Time`) or exact inclusive `(start_label, end_label)`
//! endpoints in the **exact same** sorted/joined index space compiled by `SceneIr` — fixing
//! unsorted newest-first `Time` resets, `join_by_label` mismatches, and truncated OHLC
//! candlestick end-labels without cloning all raw labels on every update.

use std::collections::BTreeSet;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::data::ChartData;

use super::config::SceneConfig;

/// Persistent anchor describing an active brush/zoom window across live streaming updates.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum BrushAnchor {
    /// Sorted continuous X endpoints `(x_start, x_end)` for `Linear` or `Time` axes.
    ContinuousX(f64, f64),
    /// Inclusive `(start_label, end_label)` in sorted or `join_by_label` dataset space.
    Labels(String, String),
}

#[cfg(any(feature = "cartesian", feature = "candlestick"))]
mod inner {
    use std::borrow::Cow;
    use std::collections::{BTreeSet, HashSet};

    use crate::data::{Candle, ChartData, ChartKind};

    use super::super::config::SceneConfig;
    use super::super::layout::{ContinuousXOrder, compute_brush_window, resolve_continuous_x};
    use super::BrushAnchor;

    enum RawOrder<'a> {
        Candles(&'a [Candle], ContinuousXOrder),
        Joined {
            labels: Vec<Cow<'a, str>>,
            cont_x: ContinuousXOrder,
        },
        SingleSeries {
            len: usize,
            has_labels: bool,
            source: SingleSource<'a>,
            cont_x: ContinuousXOrder,
        },
    }

    enum SingleSource<'a> {
        Points(&'a [crate::data::DataPoint]),
        Numeric(crate::data::NumericSeriesRef<'a>),
        Categorical(crate::data::CategoricalSeriesRef<'a>),
    }

    impl<'a> SingleSource<'a> {
        #[inline]
        fn label_at(&self, i: usize) -> Cow<'a, str> {
            match self {
                Self::Points(pts) => pts
                    .get(i)
                    .map(|p| Cow::Borrowed(p.label.as_str()))
                    .unwrap_or_else(|| Cow::Owned((i + 1).to_string())),
                Self::Numeric(n) => match n.x() {
                    Some(xs) => xs
                        .get(i)
                        .map(|v| Cow::Owned(v.to_string()))
                        .unwrap_or_else(|| Cow::Owned((i + 1).to_string())),
                    None => Cow::Owned(i.to_string()),
                },
                Self::Categorical(c) => c
                    .labels()
                    .get(i)
                    .map(Cow::Borrowed)
                    .unwrap_or_else(|| Cow::Owned((i + 1).to_string())),
            }
        }
    }

    impl<'a> RawOrder<'a> {
        #[inline]
        fn len(&self) -> usize {
            match self {
                Self::Candles(c, _) => c.len(),
                Self::Joined { labels, .. } => labels.len(),
                Self::SingleSeries { len, .. } => *len,
            }
        }

        #[inline]
        fn cont_x(&self) -> &ContinuousXOrder {
            match self {
                Self::Candles(_, cx) => cx,
                Self::Joined { cont_x, .. } => cont_x,
                Self::SingleSeries { cont_x, .. } => cont_x,
            }
        }

        #[inline]
        fn has_meaningful_labels(&self) -> bool {
            match self {
                Self::Candles(_, _) | Self::Joined { .. } => true,
                Self::SingleSeries { has_labels, .. } => *has_labels,
            }
        }

        #[inline]
        fn raw_index(&self, sorted_pos: usize) -> usize {
            self.cont_x()
                .order
                .as_deref()
                .and_then(|ord| ord.get(sorted_pos).copied())
                .unwrap_or(sorted_pos)
        }

        #[inline]
        fn label_at_sorted(&self, sorted_pos: usize) -> Cow<'a, str> {
            let raw_i = self.raw_index(sorted_pos);
            match self {
                Self::Candles(c, _) => Cow::Borrowed(c[raw_i].label.as_str()),
                Self::Joined { labels, .. } => labels[raw_i].clone(),
                Self::SingleSeries { source, .. } => source.label_at(raw_i),
            }
        }
    }

    fn build_raw_order<'a>(
        data: ChartData<'a>,
        hidden_series: &BTreeSet<String>,
        cfg: &SceneConfig,
    ) -> Option<RawOrder<'a>> {
        if let ChartData::Candles(candles) = data {
            if candles.is_empty() || cfg.kind != ChartKind::Candlestick {
                return None;
            }
            let cx = resolve_continuous_x(candles.len(), cfg.x_scale, None, |i| &candles[i].label);
            return Some(RawOrder::Candles(candles, cx));
        }
        if cfg.kind == ChartKind::Candlestick {
            return None;
        }

        // Collect visible sources without allocating full series data.
        let mut sources: Vec<SingleSource<'a>> = Vec::new();
        match data {
            ChartData::Series(list) => {
                for s in list {
                    if !hidden_series.contains(&s.name) {
                        sources.push(SingleSource::Points(&s.points));
                    }
                }
            }
            ChartData::Numeric(list) => {
                for s in list {
                    if !hidden_series.contains(s.name()) {
                        sources.push(SingleSource::Numeric(*s));
                    }
                }
            }
            ChartData::NumericOwned(list) => {
                for s in list {
                    if !hidden_series.contains(s.name()) {
                        sources.push(SingleSource::Numeric(s.as_ref()));
                    }
                }
            }
            ChartData::Categorical(list) => {
                for s in list {
                    if !hidden_series.contains(s.name()) {
                        sources.push(SingleSource::Categorical(*s));
                    }
                }
            }
            ChartData::CategoricalOwned(list) => {
                for s in list {
                    if !hidden_series.contains(s.name()) {
                        sources.push(SingleSource::Categorical(s.as_ref()));
                    }
                }
            }
            ChartData::Candles(_) => unreachable!(),
        }
        if sources.is_empty() {
            return None;
        }

        if cfg.join_by_label && sources.len() > 1 {
            let mut labels: Vec<Cow<'a, str>> = Vec::new();
            let mut seen: HashSet<Cow<'a, str>> = HashSet::new();
            for src in &sources {
                let len = match src {
                    SingleSource::Points(pts) => pts.len(),
                    SingleSource::Numeric(n) => n.len(),
                    SingleSource::Categorical(c) => c.len(),
                };
                for i in 0..len {
                    let lbl = src.label_at(i);
                    if seen.insert(lbl.clone()) {
                        labels.push(lbl);
                    }
                }
            }
            if labels.is_empty() {
                return None;
            }
            let cont_x = resolve_continuous_x(labels.len(), cfg.x_scale, None, |i| &*labels[i]);
            return Some(RawOrder::Joined { labels, cont_x });
        }

        let len = sources
            .iter()
            .map(|src| match src {
                SingleSource::Points(pts) => pts.len(),
                SingleSource::Numeric(n) => n.len(),
                SingleSource::Categorical(c) => c.len(),
            })
            .max()
            .unwrap_or(0);
        if len == 0 {
            return None;
        }
        let first_idx = sources
            .iter()
            .position(|src| {
                let slen = match src {
                    SingleSource::Points(pts) => pts.len(),
                    SingleSource::Numeric(n) => n.len(),
                    SingleSource::Categorical(c) => c.len(),
                };
                slen == len
            })
            .unwrap_or(0);
        let first = sources.swap_remove(first_idx);
        let (has_labels, numeric_x) = match &first {
            SingleSource::Numeric(n) => (n.x().is_some(), n.x()),
            SingleSource::Points(_) | SingleSource::Categorical(_) => (true, None),
        };
        let cont_x = resolve_continuous_x(len, cfg.x_scale, numeric_x, |i| first.label_at(i));
        Some(RawOrder::SingleSeries {
            len,
            has_labels,
            source: first,
            cont_x,
        })
    }

    pub fn capture_impl(
        data: ChartData<'_>,
        hidden_series: &BTreeSet<String>,
        cfg: &SceneConfig,
    ) -> Option<BrushAnchor> {
        let range = cfg.brush_range?;
        let raw = build_raw_order(data, hidden_series, cfg)?;
        let (lo, len, remapped) = compute_brush_window(raw.len(), Some(range));
        if !remapped || len < 2 {
            return None;
        }
        let hi = lo + len - 1;
        if let Some(xs) = raw.cont_x().sorted_x.as_deref()
            && let (Some(&x_lo), Some(&x_hi)) = (xs.get(lo), xs.get(hi))
        {
            return Some(BrushAnchor::ContinuousX(x_lo, x_hi));
        }
        if raw.has_meaningful_labels() {
            let s = raw.label_at_sorted(lo).into_owned();
            let e = raw.label_at_sorted(hi).into_owned();
            return Some(BrushAnchor::Labels(s, e));
        }
        None
    }

    pub fn resolve_labels_impl(
        data: ChartData<'_>,
        hidden_series: &BTreeSet<String>,
        cfg: &SceneConfig,
    ) -> Option<(String, String)> {
        let range = cfg.brush_range?;
        let raw = build_raw_order(data, hidden_series, cfg)?;
        let (lo, len, remapped) = compute_brush_window(raw.len(), Some(range));
        if !remapped || len < 2 {
            return None;
        }
        let hi = lo + len - 1;
        Some((
            raw.label_at_sorted(lo).into_owned(),
            raw.label_at_sorted(hi).into_owned(),
        ))
    }

    pub fn resolve_impl(
        data: ChartData<'_>,
        hidden_series: &BTreeSet<String>,
        cfg: &SceneConfig,
        anchor: Option<&BrushAnchor>,
    ) -> Option<(usize, usize)> {
        let (cur_lo, cur_hi) = cfg.brush_range?;
        let lo = cur_lo.min(cur_hi);
        let hi = cur_lo.max(cur_hi);
        let raw = build_raw_order(data, hidden_series, cfg)?;
        let raw_n = raw.len();
        if raw_n < 2 {
            return None;
        }

        match anchor {
            None => (hi > lo && hi < raw_n).then_some((lo, hi)),
            Some(BrushAnchor::ContinuousX(x_lo, x_hi)) => {
                let xs = raw.cont_x().sorted_x.as_deref()?;
                if hi > lo && xs.get(lo) == Some(x_lo) && xs.get(hi) == Some(x_hi) {
                    return Some((lo, hi));
                }
                let new_lo = xs.partition_point(|&x| x < *x_lo);
                let new_hi_excl = xs.partition_point(|&x| x <= *x_hi);
                (new_hi_excl >= 2 && new_hi_excl - 1 > new_lo).then_some((new_lo, new_hi_excl - 1))
            }
            Some(BrushAnchor::Labels(s_lbl, e_lbl)) => {
                if hi > lo
                    && hi < raw_n
                    && raw.label_at_sorted(lo) == s_lbl.as_str()
                    && raw.label_at_sorted(hi) == e_lbl.as_str()
                {
                    return Some((lo, hi));
                }
                let mut new_lo = None;
                let mut new_hi = None;
                for pos in 0..raw_n {
                    let lbl = raw.label_at_sorted(pos);
                    if new_lo.is_none() && lbl == s_lbl.as_str() {
                        new_lo = Some(pos);
                    }
                    if lbl == e_lbl.as_str() {
                        new_hi = Some(pos);
                    }
                }
                match (new_lo, new_hi) {
                    (Some(a), Some(b)) if b > a => Some((a, b)),
                    _ => None,
                }
            }
        }
    }
}

/// Captures a [`BrushAnchor`] for `cfg.brush_range` in the exact sorted/joined dataset space
/// used by scene compilation (storing continuous X values when available, or exact inclusive
/// start/end raw labels — never truncated grouped candle labels).
pub fn capture_brush_anchor(
    data: ChartData<'_>,
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> Option<BrushAnchor> {
    #[cfg(any(feature = "cartesian", feature = "candlestick"))]
    {
        inner::capture_impl(data, hidden_series, cfg)
    }
    #[cfg(not(any(feature = "cartesian", feature = "candlestick")))]
    {
        let _ = (data, hidden_series, cfg);
        None
    }
}

/// Resolves a previously captured [`BrushAnchor`] back into an inclusive `(lo, hi)` window in
/// the current sorted/joined dataset space. Uses O(1) endpoint fast-paths and O(log N) binary
/// search on continuous axes without cloning all raw labels.
pub fn resolve_brush_anchor(
    data: ChartData<'_>,
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
    anchor: Option<&BrushAnchor>,
) -> Option<(usize, usize)> {
    #[cfg(any(feature = "cartesian", feature = "candlestick"))]
    {
        inner::resolve_impl(data, hidden_series, cfg, anchor)
    }
    #[cfg(not(any(feature = "cartesian", feature = "candlestick")))]
    {
        let _ = (data, hidden_series, cfg, anchor);
        None
    }
}

/// Resolves the exact inclusive raw `(start_label, end_label)` for `cfg.brush_range` in sorted
/// or joined dataset space (returning the **last** raw candle label on aggregated OHLC groups).
pub fn resolve_brush_labels(
    data: ChartData<'_>,
    hidden_series: &BTreeSet<String>,
    cfg: &SceneConfig,
) -> Option<(String, String)> {
    #[cfg(any(feature = "cartesian", feature = "candlestick"))]
    {
        inner::resolve_labels_impl(data, hidden_series, cfg)
    }
    #[cfg(not(any(feature = "cartesian", feature = "candlestick")))]
    {
        let _ = (data, hidden_series, cfg);
        None
    }
}
