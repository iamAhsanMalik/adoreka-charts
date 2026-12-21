//! Reactive `ChartContext`, `ChartSyncContext`, and `use_chart()` escape-hatch hook.

use std::collections::BTreeSet;

use adoreka_charts::{
    ChartKind, ChartSeries, CurveKind, HitBucket, SceneIr, TooltipAnalytics, TooltipIndicator,
    TooltipMode, compute_tooltip_analytics,
};
use dioxus::prelude::*;

/// Active pointer or keyboard hover snapshot for a single chart.
#[derive(Debug, Clone, PartialEq)]
pub struct HoverState {
    pub bucket: HitBucket,
    pub client_x: f64,
    pub client_y: f64,
    pub is_synced: bool,
}

/// Shared context provided by `chart::SyncGroup` to synchronize hover state across sibling charts.
#[derive(Clone, Copy)]
pub struct ChartSyncContext {
    pub active_label: Signal<Option<String>>,
    pub enabled: Signal<bool>,
}

/// Reactive chart state and compiled `SceneIr` exposed by `chart::Root` via [`use_chart`].
#[derive(Clone, Copy)]
pub struct ChartContext {
    pub kind: Signal<ChartKind>,
    pub curve: Signal<CurveKind>,
    pub renderer_label: &'static str,
    pub scene: Memo<SceneIr>,
    pub series: ReadSignal<Vec<ChartSeries>>,
    pub hidden_series: Signal<BTreeSet<String>>,
    pub hover_state: Signal<Option<HoverState>>,
    pub tooltip_mode: Signal<TooltipMode>,
    pub tooltip_indicator: Signal<TooltipIndicator>,
    pub show_tooltip_total: Signal<bool>,
    pub hide_tooltip_label: Signal<bool>,
    pub show_callouts: Signal<bool>,
    pub sync: Option<ChartSyncContext>,
}

impl ChartContext {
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
    pub fn set_hover(&mut self, next: Option<HoverState>) {
        if let Some(mut sync) = self.sync
            && *sync.enabled.read()
        {
            match &next {
                Some(h) => sync.active_label.set(Some(h.bucket.label.clone())),
                None => {
                    let prev_lbl = self
                        .hover_state
                        .read()
                        .as_ref()
                        .map(|h| h.bucket.label.clone());
                    if prev_lbl.is_some() && *sync.active_label.read() == prev_lbl {
                        sync.active_label.set(None);
                    }
                }
            }
        }
        self.hover_state.set(next);
    }

    /// Returns local hover state if active, otherwise resolves matching bucket from `SyncGroup`.
    pub fn effective_hover(&self) -> Option<HoverState> {
        if let Some(local) = self.hover_state.read().clone() {
            return Some(local);
        }
        let sync = self.sync?;
        if !*sync.enabled.read() {
            return None;
        }
        let active_label = sync.active_label.read().clone()?;
        let scene = self.scene.read();
        let bucket = scene
            .hit_buckets
            .iter()
            .find(|b| b.label == active_label)?
            .clone();
        Some(HoverState {
            client_x: bucket.x.unwrap_or(scene.width * 0.5),
            client_y: bucket.y.unwrap_or(28.0),
            bucket,
            is_synced: true,
        })
    }

    /// Computes rank, share, and period-over-period delta analytics for the active hover bucket.
    pub fn tooltip_analytics(&self) -> Option<TooltipAnalytics> {
        let hover = self.effective_hover()?;
        let scene = self.scene.read();
        Some(compute_tooltip_analytics(&scene, &hover.bucket))
    }
}

/// Escape-hatch hook for custom tooltips, legends, or external controls inside `chart::Root`.
pub fn use_chart() -> ChartContext {
    use_context::<ChartContext>()
}
