//! Reactive `ChartContext`, `ChartSyncContext`, zero-clone `HoverState`, and `use_chart()` hook.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts::{
    ChartKind, ChartSeries, CurveKind, RendererMode, SceneIr, TooltipAnalytics, TooltipIndicator,
    TooltipMode, compute_tooltip_analytics,
};
use dioxus::prelude::*;

/// Zero-clone active pointer or keyboard hover snapshot (`Copy`, 32 bytes on stack).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverState {
    /// Index into `SceneIr::hit_buckets`.
    pub bucket_idx: usize,
    /// Pointer or projected anchor X coordinate in viewport pixels.
    pub client_x: f64,
    /// Pointer or projected anchor Y coordinate in viewport pixels.
    pub client_y: f64,
    /// `true` when hover originated from a sibling chart inside `chart::SyncGroup`.
    pub is_synced: bool,
}

/// Shared context provided by `chart::SyncGroup` to synchronize hover state across sibling charts.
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
    /// Set of series names currently hidden via legend toggles.
    pub hidden_series: Signal<BTreeSet<String>>,
    /// Local pointer or keyboard hover state.
    pub hover_state: Signal<Option<HoverState>>,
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
    /// Resolves the active renderer (`"canvas"` on wasm32 when `RendererMode::Canvas` or when
    /// `RendererMode::Auto` exceeds `canvas_threshold`; `"svg"` everywhere else including SSR/Blitz).
    pub fn active_renderer(&self) -> &'static str {
        #[cfg(target_arch = "wasm32")]
        {
            match *self.renderer.read() {
                RendererMode::Canvas => "canvas",
                RendererMode::Svg => "svg",
                RendererMode::Auto => {
                    let threshold = *self.canvas_threshold.read();
                    if self.scene.read().hit_buckets.len() >= threshold {
                        "canvas"
                    } else {
                        "svg"
                    }
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&self.renderer, &self.canvas_threshold);
            "svg"
        }
    }

    /// Toggles series visibility while guaranteeing at least one series remains visible.
    pub fn toggle_series(&mut self, name: &str) {
        let current_names: BTreeSet<String> =
            self.series.read().iter().map(|s| s.name.clone()).collect();
        let mut hidden = self.hidden_series.write();
        hidden.retain(|n| current_names.contains(n));
        if hidden.contains(name) {
            hidden.remove(name);
        } else if current_names.len().saturating_sub(hidden.len()) > 1 {
            hidden.insert(name.to_string());
        }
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

    /// Returns local hover state if active, otherwise resolves matching bucket index from `SyncGroup`.
    pub fn effective_hover(&self) -> Option<HoverState> {
        if let Some(local) = *self.hover_state.read() {
            return Some(local);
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
        })
    }

    /// Computes rank, share, and period-over-period delta analytics for the active hover bucket.
    pub fn tooltip_analytics(&self) -> Option<TooltipAnalytics> {
        let hover = self.effective_hover()?;
        let scene = self.scene.read();
        let bucket = scene.hit_buckets.get(hover.bucket_idx)?;
        Some(compute_tooltip_analytics(scene.as_ref(), bucket))
    }
}

/// Escape-hatch hook for custom tooltips, legends, or external controls inside `chart::Root`.
pub fn use_chart() -> ChartContext {
    use_context::<ChartContext>()
}
