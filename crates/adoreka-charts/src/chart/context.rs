//! Reactive `ChartContext`, `ChartSyncContext`, zero-clone `HoverState` / `HoverBucketState`,
//! click-to-highlight selection (`ChartSelectEvent`), interactive brush/zoom
//! (`ChartBrushEvent`), bucket-change hover callback (`ChartHoverEvent`), PNG/SVG/CSV export
//! helpers, and `use_chart()` hook.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts_core::{
    BrushAnchor, Candle, CategoricalSeries, ChartData, ChartKind, ChartSeries, CurveKind,
    DEFAULT_PALETTE, JoinDuplicatePolicy, NumericSeries, RendererMode, SceneConfig, SceneIr,
    SceneWarning, TooltipAnalytics, TooltipIndicator, TooltipMode, XScaleKind,
    compute_tooltip_analytics, resolve_brush_labels,
};
use dioxus::prelude::*;

use crate::chart::canvas2d::export_scene_rc_to_png_data_url;

/// Explicit state machine for live brush/zoom anchor tracking so evenly-indexed
/// `NumericSeries` (`x == None`, where anchor is `None`) still clears cleanly on shrink
/// and invalid/OOB controlled ranges are rejected immediately.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BrushAnchorState {
    Unset,
    PendingCapture,
    Captured(Option<BrushAnchor>),
}

/// Zero-clone active bucket identity without high-frequency pointer coordinates (`Copy`).
/// Splitting bucket identity from pointer coordinates prevents 1px mousemove inside the same
/// bucket from re-rendering `ChartHoverOverlay` or recomputing tooltip analytics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoverBucketState {
    /// Index into `SceneIr::hit_buckets`.
    pub bucket_idx: usize,
    /// `true` when triggered from a sibling chart via `chart::SyncGroup`.
    pub is_synced: bool,
    /// `true` when derived from a pinned click/keyboard selection rather than live pointer hover.
    pub is_selected: bool,
    /// `true` when initiated by keyboard navigation (drives polite ARIA live announcements).
    pub is_keyboard: bool,
}

/// Zero-clone active pointer, keyboard, or pinned-selection hover snapshot (`Copy`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverState {
    /// Index into `SceneIr::hit_buckets`.
    pub bucket_idx: usize,
    /// Pointer or projected anchor X coordinate in viewport pixels.
    pub client_x: f64,
    /// Pointer or projected anchor Y coordinate in viewport pixels.
    pub client_y: f64,
    /// `true` when triggered from a sibling chart via `chart::SyncGroup`.
    pub is_synced: bool,
    /// `true` when derived from a pinned click/keyboard selection rather than live pointer hover.
    pub is_selected: bool,
}

/// Event payload emitted when hover enters a different chart bucket (not on every pixel).
#[derive(Debug, Clone, PartialEq)]
pub struct ChartHoverEvent {
    /// Index into `SceneIr::hit_buckets`.
    pub bucket_idx: usize,
    /// Category or timestamp label of the hovered bucket.
    pub label: String,
    /// `true` when initiated by keyboard navigation.
    pub is_keyboard: bool,
}

/// Event payload emitted when a user clicks or presses Enter/Space on a chart data bucket.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSelectEvent {
    /// Selected bucket index in `SceneIr::hit_buckets`, or `None` when cleared.
    pub bucket_idx: Option<usize>,
    /// Category or timestamp label of the selected bucket, or `None` when cleared.
    pub label: Option<String>,
}

/// Event payload emitted when a user drags a horizontal zoom/brush window or resets zoom.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBrushEvent {
    /// Inclusive `(start_idx, end_idx)` window in the full dataset, or `None` when zoom is reset.
    pub range: Option<(usize, usize)>,
    /// Label of the first visible bucket in the brushed window.
    pub start_label: Option<String>,
    /// Label of the last visible bucket in the brushed window.
    pub end_label: Option<String>,
}

/// Shared cross-chart hover synchronization state provided by `chart::SyncGroup`.
#[derive(Clone, Copy)]
pub struct ChartSyncContext {
    /// Shared active bucket label across sibling charts.
    pub active_label: Signal<Option<String>>,
    /// Whether cross-chart hover synchronization is currently enabled.
    pub enabled: ReadSignal<bool>,
}

/// Reactive chart state and compiled `Rc<SceneIr>` exposed by `chart::Root` via [`use_chart`].
#[derive(Clone, Copy)]
pub struct ChartContext {
    /// Deterministic instance ID used to scope `<defs>` IDs, canvas IDs, and ARIA links.
    pub surface_id: ReadSignal<String>,
    /// Active chart geometry kind.
    pub kind: ReadSignal<ChartKind>,
    /// Active line/area curve interpolation mode.
    pub curve: ReadSignal<CurveKind>,
    /// Requested rendering backend (`Auto`, `Svg`, or `Canvas`).
    pub renderer: ReadSignal<RendererMode>,
    /// Point/bucket threshold above which `RendererMode::Auto` switches to HTML5 Canvas2D on wasm32.
    pub canvas_threshold: ReadSignal<usize>,
    /// Active color palette configured on `chart::Root` (empty falls back to `DEFAULT_PALETTE`).
    pub palette: ReadSignal<Vec<String>>,
    /// Reference-counted memoized `SceneIr` (cloning the `Rc` on hot paths is O(1)).
    pub scene: Memo<Rc<SceneIr>>,
    /// Reactive series input signal.
    pub series: ReadSignal<Vec<ChartSeries>>,
    /// Reactive zero-copy numeric columnar series input signal.
    pub numeric_series: ReadSignal<Vec<NumericSeries>>,
    /// Reactive columnar categorical series input signal.
    pub categorical_series: ReadSignal<Vec<CategoricalSeries>>,
    /// Reactive candlestick input signal.
    pub(crate) candles: ReadSignal<Vec<Candle>>,
    /// Active X-scale kind used for anchor resolution.
    pub(crate) x_scale: ReadSignal<XScaleKind>,
    /// Whether `join_by_label` is active.
    pub(crate) join_by_label: ReadSignal<bool>,
    /// Duplicate-label join policy.
    pub(crate) join_duplicate_policy: ReadSignal<JoinDuplicatePolicy>,
    /// Whether a `chart::Title` is currently mounted (guards `aria-labelledby` against dangling IDs).
    pub(crate) has_title: Signal<bool>,
    /// Set of series names currently toggled off via `chart::Legend`.
    pub hidden_series: Signal<BTreeSet<String>>,
    /// Bucket-only hover state (updates only when crossing bucket boundaries).
    pub hover_bucket: Signal<Option<HoverBucketState>>,
    /// High-frequency pointer coordinates `(client_x, client_y)` for `TooltipMode::Cursor`.
    pub hover_pointer: Signal<Option<(f64, f64)>>,
    /// Currently pinned/highlighted bucket index toggled by click or Enter/Space.
    pub selected_bucket: Signal<Option<usize>>,
    /// Label of the currently selected bucket for live-data re-anchoring across shifts/drains.
    pub(crate) selected_label: Signal<Option<String>>,
    /// Last selection value applied internally so external writes to `selected_bucket` take precedence.
    pub(crate) last_applied_selected: Signal<Option<usize>>,
    /// Optional callback emitted when hover changes bucket.
    pub on_hover: Option<EventHandler<Option<ChartHoverEvent>>>,
    /// Optional callback emitted whenever `selected_bucket` changes.
    pub on_select: Option<EventHandler<ChartSelectEvent>>,
    /// Whether horizontal drag-to-zoom / brush range selection is enabled.
    pub brush_enabled: ReadSignal<bool>,
    /// Active inclusive bucket zoom window `(start_idx, end_idx)` in the full dataset.
    pub brush_range: Signal<Option<(usize, usize)>>,
    /// Persistent sorted/joined-space anchor state for the active brush window.
    pub(crate) brush_anchor: Signal<BrushAnchorState>,
    /// Last brush range applied internally so external writes to `brush_range` take precedence.
    pub(crate) last_applied_brush: Signal<Option<(usize, usize)>>,
    /// Transient drag preview `(start_vx, cur_vx)` in viewBox pixels while brushing.
    pub brush_preview: Signal<Option<(f64, f64)>>,
    /// Optional callback emitted whenever `brush_range` changes.
    pub on_brush: Option<EventHandler<ChartBrushEvent>>,
    /// Active tooltip positioning mode (`Cursor`, `Pinned`, `Inline`, or `Off`).
    pub tooltip_mode: ReadSignal<TooltipMode>,
    /// Tooltip swatch indicator shape (`Dot`, `Line`, or `Dashed`).
    pub tooltip_indicator: ReadSignal<TooltipIndicator>,
    /// Whether multi-series tooltips display a summed total footer row.
    pub show_tooltip_total: ReadSignal<bool>,
    /// Whether tooltip header category labels are hidden.
    pub hide_tooltip_label: ReadSignal<bool>,
    /// Whether idle peak callout annotations are rendered.
    pub show_callouts: ReadSignal<bool>,
    /// Optional ancestor `chart::SyncGroup` context.
    pub sync: Option<ChartSyncContext>,
}

impl ChartContext {
    /// Returns the DOM ID for `chart::Title` linked by `aria-labelledby`.
    pub fn title_element_id(&self) -> String {
        format!("dx-chart-title-{}", self.surface_id.read())
    }

    /// Returns the DOM ID for the visually-hidden accessible data table (`aria-describedby`).
    pub fn a11y_table_element_id(&self) -> String {
        format!("dx-chart-table-{}", self.surface_id.read())
    }

    /// Returns the DOM ID for the HTML5 `<canvas>` backing element.
    pub fn canvas_element_id(&self) -> String {
        format!("dx-chart-canvas-{}", self.surface_id.read())
    }

    /// Resolves the active palette color at index `idx`, falling back to `DEFAULT_PALETTE`.
    pub fn palette_color(&self, idx: usize) -> String {
        let pal = self.palette.read();
        if pal.is_empty() {
            DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string()
        } else {
            pal[idx % pal.len()].clone()
        }
    }

    /// Resolves the active renderer (`"canvas"` on wasm32 when the `canvas` feature is enabled
    /// and `adoreka_charts_core::should_use_canvas` returns `true`; `"svg"` everywhere else
    /// including SSR, Desktop, and Blitz).
    pub fn active_renderer(&self) -> &'static str {
        #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
        {
            let mode = *self.renderer.read();
            let threshold = *self.canvas_threshold.read();
            if adoreka_charts_core::should_use_canvas(mode, self.scene.read().as_ref(), threshold) {
                "canvas"
            } else {
                "svg"
            }
        }
        #[cfg(not(all(target_arch = "wasm32", feature = "canvas")))]
        {
            let _ = (&self.renderer, &self.canvas_threshold);
            "svg"
        }
    }

    /// Returns `true` when `selected_bucket` points to a valid bucket in the current scene.
    pub fn has_valid_selection(&self) -> bool {
        match *self.selected_bucket.read() {
            Some(idx) => idx < self.scene.read().hit_buckets.len(),
            None => false,
        }
    }

    /// Toggles series visibility while guaranteeing at least one series remains visible.
    pub fn toggle_series(&mut self, name: &str) {
        let current_names: BTreeSet<String> = {
            let num = self.numeric_series.read();
            if !num.is_empty() {
                num.iter().map(|s| s.name().to_string()).collect()
            } else {
                let cat = self.categorical_series.read();
                if !cat.is_empty() {
                    cat.iter().map(|s| s.name().to_string()).collect()
                } else {
                    self.series.read().iter().map(|s| s.name.clone()).collect()
                }
            }
        };
        let mut hidden = self.hidden_series.write();
        if hidden.contains(name) {
            hidden.remove(name);
        } else {
            let visible_count = current_names
                .iter()
                .filter(|n| !hidden.contains(*n))
                .count();
            if visible_count > 1 {
                hidden.insert(name.to_string());
            }
        }
    }

    /// Toggles selection of `idx` (clicking an already-selected bucket clears selection).
    pub fn toggle_select_bucket(&mut self, idx: usize) {
        let next = if *self.selected_bucket.peek() == Some(idx) {
            None
        } else {
            Some(idx)
        };
        self.select_bucket(next);
    }

    /// Returns non-fatal scene compilation diagnostics (e.g., `XScaleFallback`,
    /// `DuplicateJoinedLabel`).
    #[must_use]
    pub fn warnings(&self) -> Vec<SceneWarning> {
        self.scene.read().warnings.clone()
    }

    /// Programmatically selects or clears a highlighted bucket and notifies `on_select`.
    pub fn select_bucket(&mut self, next: Option<usize>) {
        let clamped = next.filter(|&i| i < self.scene.peek().hit_buckets.len());
        if *self.selected_bucket.peek() == clamped {
            return;
        }
        let label = clamped.and_then(|i| {
            self.scene
                .peek()
                .hit_buckets
                .get(i)
                .map(|b| b.label.clone())
        });
        self.last_applied_selected.set(clamped);
        self.selected_bucket.set(clamped);
        self.selected_label.set(label.clone());
        if let Some(cb) = self.on_select {
            cb.call(ChartSelectEvent {
                bucket_idx: clamped,
                label,
            });
        }
    }

    /// Clears any active bucket selection.
    pub fn clear_selection(&mut self) {
        self.select_bucket(None);
    }

    /// Applies a brushed sub-window `(sub_lo, sub_hi)` relative to the currently visible buckets,
    /// mapping through `SceneIr::source_range_for` so zooming into LTTB/OHLC-downsampled charts
    /// slices the raw dataset for full-resolution detail.
    pub fn apply_brush_subrange(&mut self, sub_lo: usize, sub_hi: usize) {
        let (lo, hi) = if sub_lo <= sub_hi {
            (sub_lo, sub_hi)
        } else {
            (sub_hi, sub_lo)
        };
        if hi <= lo {
            return;
        }
        let sc = Rc::clone(&self.scene.peek());
        let (raw_lo, raw_hi) = sc.source_range_for(lo, hi);
        if raw_hi <= raw_lo {
            return;
        }
        let next = Some((raw_lo, raw_hi));

        // Resolve exact inclusive raw start/end labels so aggregated candlesticks report the
        // last candle of the ending group (not the first).
        let exact_labels = {
            let cur_kind = *self.kind.peek();
            let cfg = SceneConfig::new(cur_kind)
                .with_x_scale(*self.x_scale.peek())
                .with_join_by_label(*self.join_by_label.peek())
                .with_join_duplicate_policy(*self.join_duplicate_policy.peek())
                .with_brush_range(next);
            let hidden = self.hidden_series.peek();
            if cur_kind == ChartKind::Candlestick {
                let c = self.candles.peek();
                resolve_brush_labels(ChartData::Candles(&c), &hidden, &cfg)
            } else {
                let num = self.numeric_series.peek();
                if !num.is_empty() {
                    resolve_brush_labels(ChartData::NumericOwned(&num), &hidden, &cfg)
                } else {
                    let cat = self.categorical_series.peek();
                    if !cat.is_empty() {
                        resolve_brush_labels(ChartData::CategoricalOwned(&cat), &hidden, &cfg)
                    } else {
                        let s = self.series.peek();
                        resolve_brush_labels(ChartData::Series(&s), &hidden, &cfg)
                    }
                }
            }
        };
        let (start_label, end_label) = match exact_labels {
            Some((s, e)) => (Some(s), Some(e)),
            None => (
                sc.hit_buckets.get(lo).map(|b| b.label.clone()),
                sc.hit_buckets.get(hi).map(|b| b.label.clone()),
            ),
        };

        self.clear_selection();
        self.set_hover(None);
        // Mark PendingCapture so Root captures the exact sorted/joined raw endpoint anchor.
        self.brush_anchor.set(BrushAnchorState::PendingCapture);
        self.last_applied_brush.set(next);
        self.brush_range.set(next);
        if let Some(cb) = self.on_brush {
            cb.call(ChartBrushEvent {
                range: next,
                start_label,
                end_label,
            });
        }
    }

    /// Resets any active brush/zoom window back to the full dataset.
    pub fn reset_zoom(&mut self) {
        if self.brush_range.peek().is_none() {
            return;
        }
        self.brush_range.set(None);
        self.last_applied_brush.set(None);
        self.brush_anchor.set(BrushAnchorState::Unset);
        self.brush_preview.set(None);
        self.clear_selection();
        if let Some(cb) = self.on_brush {
            cb.call(ChartBrushEvent {
                range: None,
                start_label: None,
                end_label: None,
            });
        }
    }

    /// Exports the current compiled chart scene as a standalone XML SVG string.
    #[must_use]
    pub fn export_svg(&self) -> String {
        let sid = self.surface_id.read();
        adoreka_charts_core::to_svg_string_with_prefix(
            self.scene.read().as_ref(),
            &format!("dx-{sid}"),
        )
    }

    /// Exports the current compiled chart scene's data buckets as an RFC-4180 CSV string.
    #[must_use]
    pub fn export_csv(&self) -> String {
        self.scene.read().to_csv_string()
    }

    /// Renders the current compiled chart scene to an offscreen HiDPI HTML5 Canvas2D on `wasm32`
    /// styled from this chart's own `<figure>` element without cloning `SceneIr` (returns `None`
    /// on non-wasm targets).
    #[must_use]
    pub fn export_png(&self, scale: f64) -> Option<String> {
        let sc = Rc::clone(&self.scene.read());
        let id = format!("dx-chart-fig-{}", self.surface_id.read());
        export_scene_rc_to_png_data_url(&sc, scale, Some(&id))
    }

    /// Updates hover state while keeping `hover_bucket` isolated from 1px pointer moves inside
    /// the same bucket. Broadcasts bucket changes to `SyncGroup` and `on_hover`.
    pub fn set_hover(&mut self, next: Option<HoverState>) {
        self.set_hover_with_source(next, false);
    }

    /// Updates hover state, marking whether it originated from keyboard navigation (used for
    /// polite ARIA live announcements without flooding screen readers on mousemove).
    pub fn set_hover_with_source(&mut self, next: Option<HoverState>, is_keyboard: bool) {
        let next_bucket = next.map(|h| HoverBucketState {
            bucket_idx: h.bucket_idx,
            is_synced: h.is_synced,
            is_selected: h.is_selected,
            is_keyboard,
        });
        let next_ptr = next.map(|h| (h.client_x, h.client_y));
        let prev_bucket = *self.hover_bucket.peek();
        let bucket_changed = prev_bucket != next_bucket;

        if bucket_changed {
            if let Some(mut sync) = self.sync
                && *sync.enabled.peek()
            {
                let sc = self.scene.peek();
                match next_bucket {
                    Some(h) => {
                        if let Some(bucket) = sc.hit_buckets.get(h.bucket_idx) {
                            let changed =
                                sync.active_label.peek().as_deref() != Some(bucket.label.as_str());
                            if changed {
                                sync.active_label.set(Some(bucket.label.clone()));
                            }
                        }
                    }
                    None => {
                        let prev_lbl = prev_bucket
                            .and_then(|h| sc.hit_buckets.get(h.bucket_idx))
                            .map(|b| b.label.as_str());
                        if prev_lbl.is_some() && sync.active_label.peek().as_deref() == prev_lbl {
                            sync.active_label.set(None);
                        }
                    }
                }
            }
            self.hover_bucket.set(next_bucket);
            if let Some(cb) = self.on_hover {
                let evt = next_bucket.and_then(|h| {
                    self.scene
                        .peek()
                        .hit_buckets
                        .get(h.bucket_idx)
                        .map(|b| ChartHoverEvent {
                            bucket_idx: h.bucket_idx,
                            label: b.label.clone(),
                            is_keyboard: h.is_keyboard,
                        })
                });
                cb.call(evt);
            }
        }

        if *self.hover_pointer.peek() != next_ptr {
            self.hover_pointer.set(next_ptr);
        }
    }

    /// Returns active bucket identity without subscribing to high-frequency pointer coordinates.
    pub fn effective_hover_bucket(&self) -> Option<HoverBucketState> {
        if let Some(local) = *self.hover_bucket.read() {
            return Some(local);
        }
        if let Some(sel_idx) = *self.selected_bucket.read()
            && sel_idx < self.scene.read().hit_buckets.len()
        {
            return Some(HoverBucketState {
                bucket_idx: sel_idx,
                is_synced: false,
                is_selected: true,
                is_keyboard: false,
            });
        }
        let sync = self.sync?;
        if !*sync.enabled.read() {
            return None;
        }
        let active_label = sync.active_label.read();
        let label = active_label.as_deref()?;
        let scene = self.scene.read();
        let idx = scene.hit_buckets.iter().position(|b| b.label == label)?;
        Some(HoverBucketState {
            bucket_idx: idx,
            is_synced: true,
            is_selected: false,
            is_keyboard: false,
        })
    }

    /// Returns local hover state if active, otherwise falls back to pinned click selection,
    /// and finally resolves a matching bucket index from `SyncGroup`.
    pub fn effective_hover(&self) -> Option<HoverState> {
        let bucket_state = self.effective_hover_bucket()?;
        let scene = self.scene.read();
        let bucket = scene.hit_buckets.get(bucket_state.bucket_idx)?;
        let (client_x, client_y) = if !bucket_state.is_synced && !bucket_state.is_selected {
            (*self.hover_pointer.read()).unwrap_or_else(|| {
                (
                    bucket.x.unwrap_or(scene.width * 0.5),
                    bucket.y.unwrap_or(28.0),
                )
            })
        } else {
            (
                bucket.x.unwrap_or(scene.width * 0.5),
                bucket.y.unwrap_or(28.0),
            )
        };
        Some(HoverState {
            bucket_idx: bucket_state.bucket_idx,
            client_x,
            client_y,
            is_synced: bucket_state.is_synced,
            is_selected: bucket_state.is_selected,
        })
    }

    /// Computes live analytics (rank, % delta, % share, vs average) for the active hover bucket.
    pub fn tooltip_analytics(&self) -> Option<TooltipAnalytics> {
        let hover = self.effective_hover_bucket()?;
        let scene = self.scene.read();
        let bucket = scene.hit_buckets.get(hover.bucket_idx)?;
        Some(compute_tooltip_analytics(scene.as_ref(), bucket))
    }
}

/// Escape-hatch hook to read or control the nearest ancestor `chart::Root`.
pub fn use_chart() -> ChartContext {
    use_context::<ChartContext>()
}
