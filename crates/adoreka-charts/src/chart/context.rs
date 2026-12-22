//! Reactive `ChartContext`, `ChartSyncContext`, zero-clone `HoverState`,
//! click-to-highlight selection (`ChartSelectEvent`), interactive brush/zoom
//! (`ChartBrushEvent`), PNG/SVG/CSV export helpers, and `use_chart()` hook.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts_core::{
    CategoricalSeries, ChartKind, ChartSeries, CurveKind, NumericSeries, RendererMode, SceneIr,
    TooltipAnalytics, TooltipIndicator, TooltipMode, compute_tooltip_analytics,
};
use dioxus::prelude::*;

use crate::chart::canvas2d::export_scene_to_png_data_url;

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
    /// Active chart geometry kind.
    pub kind: ReadSignal<ChartKind>,
    /// Active line/area curve interpolation mode.
    pub curve: ReadSignal<CurveKind>,
    /// Requested rendering backend (`Auto`, `Svg`, or `Canvas`).
    pub renderer: ReadSignal<RendererMode>,
    /// Point/bucket threshold above which `RendererMode::Auto` switches to HTML5 Canvas2D on wasm32.
    pub canvas_threshold: ReadSignal<usize>,
    /// Reference-counted memoized `SceneIr` (cloning the `Rc` on hot paths is O(1)).
    pub scene: Memo<Rc<SceneIr>>,
    /// Reactive series input signal.
    pub series: ReadSignal<Vec<ChartSeries>>,
    /// Reactive zero-copy numeric columnar series input signal.
    pub numeric_series: ReadSignal<Vec<NumericSeries>>,
    /// Reactive columnar categorical series input signal.
    pub categorical_series: ReadSignal<Vec<CategoricalSeries>>,
    /// Set of series names currently toggled off via `chart::Legend`.
    pub hidden_series: Signal<BTreeSet<String>>,
    /// Local pointer or keyboard hover state.
    pub hover_state: Signal<Option<HoverState>>,
    /// Currently pinned/highlighted bucket index toggled by click or Enter/Space.
    pub selected_bucket: Signal<Option<usize>>,
    /// Optional callback emitted whenever `selected_bucket` changes.
    pub on_select: Option<EventHandler<ChartSelectEvent>>,
    /// Whether horizontal drag-to-zoom / brush range selection is enabled.
    pub brush_enabled: ReadSignal<bool>,
    /// Active inclusive bucket zoom window `(start_idx, end_idx)` in the full dataset.
    pub brush_range: Signal<Option<(usize, usize)>>,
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

    /// Programmatically selects or clears a highlighted bucket and notifies `on_select`.
    pub fn select_bucket(&mut self, next: Option<usize>) {
        if *self.selected_bucket.peek() == next {
            return;
        }
        self.selected_bucket.set(next);
        if let Some(cb) = self.on_select {
            let label = next.and_then(|i| {
                self.scene
                    .peek()
                    .hit_buckets
                    .get(i)
                    .map(|b| b.label.clone())
            });
            cb.call(ChartSelectEvent {
                bucket_idx: next,
                label,
            });
        }
    }

    /// Clears any active bucket selection.
    pub fn clear_selection(&mut self) {
        self.select_bucket(None);
    }

    /// Applies a brushed sub-window `(sub_lo, sub_hi)` relative to the currently visible buckets,
    /// mapping through `SceneIr::source_index_for` so zooming into LTTB-downsampled charts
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
        let start_label = sc.hit_buckets.get(lo).map(|b| b.label.clone());
        let end_label = sc.hit_buckets.get(hi).map(|b| b.label.clone());
        let (raw_lo, raw_hi) = sc.source_range_for(lo, hi);
        if raw_hi <= raw_lo {
            return;
        }
        let next = Some((raw_lo, raw_hi));
        self.selected_bucket.set(None);
        self.hover_state.set(None);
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
        self.brush_preview.set(None);
        self.selected_bucket.set(None);
        if let Some(cb) = self.on_brush {
            cb.call(ChartBrushEvent {
                range: None,
                start_label: None,
                end_label: None,
            });
        }
    }

    /// Exports the current compiled chart scene as a standalone XML SVG string.
    pub fn export_svg(&self) -> String {
        self.scene.read().to_svg_string()
    }

    /// Exports the current compiled chart scene's data buckets as an RFC-4180 CSV string.
    pub fn export_csv(&self) -> String {
        self.scene.read().to_csv_string()
    }

    /// Renders the current compiled chart scene to an offscreen HiDPI HTML5 Canvas2D on `wasm32`
    /// and returns a `data:image/png;base64,...` data URL (returns `None` on non-wasm targets).
    pub fn export_png(&self, scale: f64) -> Option<String> {
        let sc = Rc::clone(&self.scene.read());
        export_scene_to_png_data_url(&sc, scale)
    }

    /// Updates local hover state and broadcasts the active bucket label to `SyncGroup` if enabled.
    /// Skips redundant `SyncGroup` signal writes when the active label has not changed.
    pub fn set_hover(&mut self, next: Option<HoverState>) {
        if let Some(mut sync) = self.sync
            && *sync.enabled.peek()
        {
            let sc = self.scene.peek();
            match next {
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
                    let prev_lbl = (*self.hover_state.peek())
                        .and_then(|h| sc.hit_buckets.get(h.bucket_idx))
                        .map(|b| b.label.as_str());
                    if prev_lbl.is_some() && sync.active_label.peek().as_deref() == prev_lbl {
                        sync.active_label.set(None);
                    }
                }
            }
        }
        self.hover_state.set(next);
    }

    /// Returns local hover state if active, otherwise falls back to pinned click selection,
    /// and finally resolves a matching bucket index from `SyncGroup`.
    pub fn effective_hover(&self) -> Option<HoverState> {
        if let Some(local) = *self.hover_state.read() {
            return Some(local);
        }
        if let Some(sel_idx) = *self.selected_bucket.read() {
            let scene = self.scene.read();
            if let Some(bucket) = scene.hit_buckets.get(sel_idx) {
                return Some(HoverState {
                    bucket_idx: sel_idx,
                    client_x: bucket.x.unwrap_or(scene.width * 0.5),
                    client_y: bucket.y.unwrap_or(28.0),
                    is_synced: false,
                    is_selected: true,
                });
            }
        }
        let sync = self.sync?;
        if !*sync.enabled.read() {
            return None;
        }
        let active_label = sync.active_label.read();
        let label = active_label.as_deref()?;
        let scene = self.scene.read();
        let idx = scene.hit_buckets.iter().position(|b| b.label == label)?;
        let bucket = &scene.hit_buckets[idx];
        Some(HoverState {
            bucket_idx: idx,
            client_x: bucket.x.unwrap_or(scene.width * 0.5),
            client_y: bucket.y.unwrap_or(28.0),
            is_synced: true,
            is_selected: false,
        })
    }

    /// Computes live analytics (rank, % delta, % share, vs average) for the active hover bucket.
    pub fn tooltip_analytics(&self) -> Option<TooltipAnalytics> {
        let hover = self.effective_hover()?;
        let scene = self.scene.read();
        let bucket = scene.hit_buckets.get(hover.bucket_idx)?;
        Some(compute_tooltip_analytics(scene.as_ref(), bucket))
    }
}

/// Escape-hatch hook to read or control the nearest ancestor `chart::Root`.
pub fn use_chart() -> ChartContext {
    use_context::<ChartContext>()
}
