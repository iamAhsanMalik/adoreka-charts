//! `chart::Root` and `chart::SyncGroup` — owns reactive `use_memo` `Rc<SceneIr>`,
//! direct columnar series inputs (`numeric_series`, `categorical_series`), controlled or
//! uncontrolled selection/brush/hidden state, optional `ResizeObserver` responsive sizing,
//! deterministic hydration-safe instance IDs, and bucket-isolated hover state.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts_core::{
    Candle, CategoricalSeries, ChartData, ChartKind, ChartSeries, CurveKind, DEFAULT_PALETTE,
    DownsampleMode, JoinDuplicatePolicy, NumericSeries, ReferenceBand, ReferenceLine, RendererMode,
    ScaleDomain, SceneConfig, TooltipIndicator, TooltipMode, ValueFormatter, XScaleKind,
    YScaleKind, build_chart_scene, build_chart_scene_data,
};
use dioxus::prelude::*;

use crate::chart::context::{
    ChartBrushEvent, ChartContext, ChartHoverEvent, ChartSelectEvent, ChartSyncContext,
    HoverBucketState,
};

/// Synchronizes hover highlights across multiple sibling `chart::Root` instances.
#[component]
pub fn SyncGroup(#[props(default = true)] enabled: ReadSignal<bool>, children: Element) -> Element {
    let mut active_label = use_signal(|| None::<String>);
    use_effect(move || {
        if !*enabled.read() && active_label.peek().is_some() {
            active_label.set(None);
        }
    });
    use_context_provider(|| ChartSyncContext {
        active_label,
        enabled,
    });
    rsx! {
        div {
            "data-chart-sync-group": "",
            "data-sync-enabled": if *enabled.read() { "true" } else { "false" },
            {children}
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
struct ResizeObserverGuard {
    observer: Option<web_sys::ResizeObserver>,
    _cb: Option<wasm_bindgen::closure::Closure<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>>,
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
impl Drop for ResizeObserverGuard {
    fn drop(&mut self) {
        if let Some(obs) = self.observer.take() {
            obs.disconnect();
        }
        self._cb = None;
    }
}

/// Pure reconciliation step for live-data brush/zoom windows. Returns `Some(next_range)`
/// only when the brush range must be updated or cleared (avoiding spurious reactive writes).
fn reconcile_brush_range(
    raw_len: usize,
    raw_labels: Option<&[String]>,
    cur_range: Option<(usize, usize)>,
    cur_labels: Option<&(String, String)>,
) -> Option<Option<(usize, usize)>> {
    let (raw_lo, raw_hi) = cur_range?;
    let lo = raw_lo.min(raw_hi);
    let hi = raw_lo.max(raw_hi);
    if raw_len < 2 {
        return Some(None);
    }
    if let (Some(labels), Some((s_lbl, e_lbl))) = (raw_labels, cur_labels) {
        let same_ends = labels.get(lo).map(String::as_str) == Some(s_lbl.as_str())
            && labels.get(hi).map(String::as_str) == Some(e_lbl.as_str());
        if same_ends && hi > lo {
            return None;
        }
        let new_lo = labels.iter().position(|l| l == s_lbl);
        let new_hi = labels.iter().rposition(|l| l == e_lbl);
        return match (new_lo, new_hi) {
            (Some(a), Some(b)) if b > a => Some(Some((a, b))),
            _ => Some(None),
        };
    }
    if lo >= raw_len - 1 || hi >= raw_len || hi <= lo {
        Some(None)
    } else {
        None
    }
}

/// Pure reconciliation step for live-data bucket selection. Re-anchors by label when items
/// are prepended/drained and clears when the label disappears or the dataset shrinks.
fn reconcile_selected_bucket(
    bucket_labels: &[String],
    cur_sel: Option<usize>,
    cur_label: Option<&str>,
) -> (Option<Option<usize>>, Option<Option<String>>) {
    match cur_sel {
        None => {
            if cur_label.is_some() {
                (None, Some(None))
            } else {
                (None, None)
            }
        }
        Some(sel) => {
            if let Some(lbl) = cur_label {
                if bucket_labels.get(sel).map(String::as_str) == Some(lbl) {
                    (None, None)
                } else if let Some(new_idx) = bucket_labels.iter().position(|l| l == lbl) {
                    (Some(Some(new_idx)), None)
                } else {
                    (Some(None), Some(None))
                }
            } else if sel >= bucket_labels.len() {
                (Some(None), Some(None))
            } else {
                (None, Some(Some(bucket_labels[sel].clone())))
            }
        }
    }
}

/// Headless root container for any chart. Compiles `Rc<SceneIr>` inside `use_memo` driven
/// directly by `ReadSignal` props so pointer hover and keyboard navigation never recompute or
/// deep-clone chart geometry.
#[component]
pub fn Root(
    /// Optional explicit instance ID used to scope `<defs>` IDs, `<canvas>` IDs, and ARIA links.
    /// Defaults to the deterministic Dioxus `ScopeId` for hydration-safe SSR/WASM parity.
    #[props(default)]
    id: Option<String>,
    #[props(default)] kind: ReadSignal<ChartKind>,
    #[props(default)] renderer: ReadSignal<RendererMode>,
    #[props(default = 1500usize)] canvas_threshold: ReadSignal<usize>,
    #[props(default)] curve: ReadSignal<CurveKind>,
    #[props(default)] series: ReadSignal<Vec<ChartSeries>>,
    #[props(default)] numeric_series: ReadSignal<Vec<NumericSeries>>,
    #[props(default)] categorical_series: ReadSignal<Vec<CategoricalSeries>>,
    #[props(default)] candles: ReadSignal<Vec<Candle>>,
    #[props(default)] palette: ReadSignal<Vec<String>>,
    #[props(default = 560.0)] width: ReadSignal<f64>,
    #[props(default = 240.0)] height: ReadSignal<f64>,
    /// When `true` on `wasm32` (with `canvas` feature), observes the container via
    /// `ResizeObserver` and adapts logical chart width automatically.
    #[props(default = false)]
    responsive: ReadSignal<bool>,
    #[props(default = true)] show_grid: ReadSignal<bool>,
    #[props(default = true)] show_axes: ReadSignal<bool>,
    #[props(default = true)] show_values: ReadSignal<bool>,
    #[props(default = false)] show_dots: ReadSignal<bool>,
    #[props(default = true)] show_callouts: ReadSignal<bool>,
    #[props(default = 0.62)] inner_radius: ReadSignal<f64>,
    #[props(default)] center_label: ReadSignal<String>,
    #[props(default)] center_sublabel: ReadSignal<String>,
    #[props(default = true)] radial_semi: ReadSignal<bool>,
    #[props(default)] max_points: ReadSignal<Option<usize>>,
    #[props(default)] downsample_mode: ReadSignal<DownsampleMode>,
    #[props(default)] x_scale: ReadSignal<XScaleKind>,
    #[props(default)] x_domain: ReadSignal<ScaleDomain>,
    #[props(default)] x_formatter: ReadSignal<Option<ValueFormatter>>,
    #[props(default)] y_scale: ReadSignal<YScaleKind>,
    #[props(default)] y_domain: ReadSignal<ScaleDomain>,
    #[props(default = 4usize)] y_tick_count: ReadSignal<usize>,
    #[props(default)] y_formatter: ReadSignal<Option<ValueFormatter>>,
    #[props(default)] y2_scale: ReadSignal<YScaleKind>,
    #[props(default)] y2_domain: ReadSignal<ScaleDomain>,
    #[props(default)] y2_formatter: ReadSignal<Option<ValueFormatter>>,
    #[props(default)] reference_lines: ReadSignal<Vec<ReferenceLine>>,
    #[props(default)] reference_bands: ReadSignal<Vec<ReferenceBand>>,
    #[props(default = false)] join_by_label: ReadSignal<bool>,
    #[props(default)] join_duplicate_policy: ReadSignal<JoinDuplicatePolicy>,
    #[props(default = false)] brush_enabled: ReadSignal<bool>,
    /// Optional controlled hidden-series signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    hidden_series: Option<Signal<BTreeSet<String>>>,
    /// Optional controlled selected-bucket signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    selected_bucket: Option<Signal<Option<usize>>>,
    /// Optional controlled brush-range signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    brush_range: Option<Signal<Option<(usize, usize)>>>,
    /// Callback emitted when hover moves to a different bucket (not on every pixel).
    #[props(default)]
    on_hover: Option<EventHandler<Option<ChartHoverEvent>>>,
    #[props(default)] on_select: Option<EventHandler<ChartSelectEvent>>,
    #[props(default)] on_brush: Option<EventHandler<ChartBrushEvent>>,
    #[props(default)] tooltip_mode: ReadSignal<TooltipMode>,
    #[props(default)] tooltip_indicator: ReadSignal<TooltipIndicator>,
    #[props(default = true)] show_tooltip_total: ReadSignal<bool>,
    #[props(default = false)] hide_tooltip_label: ReadSignal<bool>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let resolved_id =
        use_hook(|| id.unwrap_or_else(|| crate::viewbox::deterministic_scope_id('s')));
    let surface_id = use_signal(|| resolved_id.clone());
    let local_hidden = use_signal(BTreeSet::<String>::new);
    let hidden_sig = hidden_series.unwrap_or(local_hidden);
    let hover_bucket = use_signal(|| None::<HoverBucketState>);
    let hover_pointer = use_signal(|| None::<(f64, f64)>);
    let local_selected = use_signal(|| None::<usize>);
    let mut selected_sig = selected_bucket.unwrap_or(local_selected);
    let mut selected_label = use_signal(|| None::<String>);
    let local_brush = use_signal(|| None::<(usize, usize)>);
    let mut brush_sig = brush_range.unwrap_or(local_brush);
    let mut brush_labels = use_signal(|| None::<(String, String)>);
    let brush_preview = use_signal(|| None::<(f64, f64)>);
    let measured_width = use_signal(|| None::<f64>);
    let mut prev_kind = use_signal(|| *kind.peek());
    let sync = try_use_context::<ChartSyncContext>();

    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let _resize_guard = {
        let fig_id = format!("dx-chart-fig-{resolved_id}");
        let ro_holder = use_hook(|| Rc::new(std::cell::RefCell::new(None::<ResizeObserverGuard>)));
        let ro_effect = Rc::clone(&ro_holder);
        let mut mw = measured_width;
        use_effect(move || {
            let enabled = *responsive.read();
            if !enabled {
                *ro_effect.borrow_mut() = None;
                if mw.peek().is_some() {
                    mw.set(None);
                }
                return;
            }
            if ro_effect.borrow().is_some() {
                return;
            }
            use wasm_bindgen::JsCast;
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(doc) = window.document() else {
                return;
            };
            let Some(el) = doc.get_element_by_id(&fig_id) else {
                return;
            };
            let cb = wasm_bindgen::closure::Closure::<
                dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
            >::new(
                move |entries: js_sys::Array, _obs: web_sys::ResizeObserver| {
                    if let Some(first) = entries
                        .get(0)
                        .dyn_into::<web_sys::ResizeObserverEntry>()
                        .ok()
                    {
                        let w = first.content_rect().width();
                        if w.is_finite() && w > 60.0 {
                            let changed = mw.peek().is_none_or(|prev| (prev - w).abs() > 1.0);
                            if changed {
                                mw.set(Some(w));
                            }
                        }
                    }
                },
            );
            if let Ok(obs) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
                obs.observe(&el);
                *ro_effect.borrow_mut() = Some(ResizeObserverGuard {
                    observer: Some(obs),
                    _cb: Some(cb),
                });
            }
        });
        ro_holder
    };

    let scene = use_memo(move || {
        let pal = palette.read();
        let resolved_palette = if pal.is_empty() {
            DEFAULT_PALETTE
                .iter()
                .map(|s| (*s).to_string())
                .collect::<Vec<_>>()
        } else {
            pal.clone()
        };
        let chart_kind = *kind.read();
        let eff_w = if *responsive.read() {
            (*measured_width.read()).unwrap_or_else(|| *width.read())
        } else {
            *width.read()
        };
        let cfg = SceneConfig::new(chart_kind)
            .with_curve(*curve.read())
            .with_size(eff_w, *height.read())
            .with_show_grid(*show_grid.read())
            .with_show_axes(*show_axes.read())
            .with_show_labels(*show_values.read())
            .with_show_dots(*show_dots.read())
            .with_inner_radius(*inner_radius.read())
            .with_center_label(center_label.read().clone())
            .with_center_sublabel(center_sublabel.read().clone())
            .with_radial_semi(*radial_semi.read())
            .with_max_points(*max_points.read())
            .with_downsample_mode(*downsample_mode.read())
            .with_palette(resolved_palette)
            .with_x_scale(*x_scale.read())
            .with_x_domain(*x_domain.read())
            .with_x_formatter(x_formatter.read().clone())
            .with_brush_range(*brush_sig.read())
            .with_y_scale(*y_scale.read())
            .with_y_domain(*y_domain.read())
            .with_y_tick_count(*y_tick_count.read())
            .with_y_formatter(y_formatter.read().clone())
            .with_y2_scale(*y2_scale.read())
            .with_y2_domain(*y2_domain.read())
            .with_y2_formatter(y2_formatter.read().clone())
            .with_reference_lines(reference_lines.read().clone())
            .with_reference_bands(reference_bands.read().clone())
            .with_join_by_label(*join_by_label.read())
            .with_join_duplicate_policy(*join_duplicate_policy.read());

        let hidden = hidden_sig.read();
        if chart_kind == ChartKind::Candlestick {
            return Rc::new(build_chart_scene(&[], &candles.read(), &hidden, &cfg));
        }
        let num = numeric_series.read();
        if !num.is_empty() {
            return Rc::new(build_chart_scene_data(
                ChartData::NumericOwned(&num),
                &hidden,
                &cfg,
            ));
        }
        let cat = categorical_series.read();
        if !cat.is_empty() {
            return Rc::new(build_chart_scene_data(
                ChartData::CategoricalOwned(&cat),
                &hidden,
                &cfg,
            ));
        }
        Rc::new(build_chart_scene(&series.read(), &[], &hidden, &cfg))
    });

    // Clear or re-anchor stale brush/selection state when switching chart kind or streaming data.
    use_effect(move || {
        let cur_kind = *kind.read();
        let sc = scene.read();
        let bucket_labels: Vec<String> = sc.hit_buckets.iter().map(|b| b.label.clone()).collect();
        drop(sc);

        let (raw_len, raw_labels): (usize, Option<Vec<String>>) =
            if cur_kind == ChartKind::Candlestick {
                let c = candles.read();
                let lbls = (brush_labels.peek().is_some())
                    .then(|| c.iter().map(|item| item.label.clone()).collect());
                (c.len(), lbls)
            } else {
                let num = numeric_series.read();
                if !num.is_empty() {
                    let first = &num[0];
                    let lbls = first
                        .x()
                        .filter(|_| brush_labels.peek().is_some())
                        .map(|xs| xs.iter().map(|x| x.to_string()).collect());
                    (first.len(), lbls)
                } else {
                    let cat = categorical_series.read();
                    if !cat.is_empty() {
                        let first = &cat[0];
                        let lbls = (brush_labels.peek().is_some())
                            .then(|| first.labels().iter().map(|l| l.to_string()).collect());
                        (first.len(), lbls)
                    } else {
                        let s = series.read();
                        let len = s.first().map_or(0, |it| it.points.len());
                        let lbls = s
                            .first()
                            .filter(|_| brush_labels.peek().is_some())
                            .map(|it| it.points.iter().map(|p| p.label.clone()).collect());
                        (len, lbls)
                    }
                }
            };

        if *prev_kind.peek() != cur_kind {
            prev_kind.set(cur_kind);
            if brush_sig.peek().is_some() {
                brush_sig.set(None);
                brush_labels.set(None);
                if let Some(cb) = on_brush {
                    cb.call(ChartBrushEvent {
                        range: None,
                        start_label: None,
                        end_label: None,
                    });
                }
            }
            if selected_sig.peek().is_some() {
                selected_sig.set(None);
                selected_label.set(None);
                if let Some(cb) = on_select {
                    cb.call(ChartSelectEvent {
                        bucket_idx: None,
                        label: None,
                    });
                }
            }
            return;
        }

        let cur_brush = *brush_sig.peek();
        let cur_brush_lbls = brush_labels.peek().clone();
        if let Some(next_brush) = reconcile_brush_range(
            raw_len,
            raw_labels.as_deref(),
            cur_brush,
            cur_brush_lbls.as_ref(),
        ) {
            brush_sig.set(next_brush);
            if next_brush.is_none() {
                brush_labels.set(None);
                if let Some(cb) = on_brush {
                    cb.call(ChartBrushEvent {
                        range: None,
                        start_label: None,
                        end_label: None,
                    });
                }
            }
        }

        let cur_sel = *selected_sig.peek();
        let cur_sel_lbl = selected_label.peek().clone();
        let (next_sel, next_sel_lbl) =
            reconcile_selected_bucket(&bucket_labels, cur_sel, cur_sel_lbl.as_deref());
        if let Some(nl) = next_sel_lbl {
            selected_label.set(nl);
        }
        if let Some(ns) = next_sel {
            selected_sig.set(ns);
            if ns.is_none()
                && let Some(cb) = on_select
            {
                cb.call(ChartSelectEvent {
                    bucket_idx: None,
                    label: None,
                });
            }
        }
    });

    let ctx = use_context_provider(|| ChartContext {
        surface_id: surface_id.into(),
        kind,
        curve,
        renderer,
        canvas_threshold,
        palette,
        scene,
        series,
        numeric_series,
        categorical_series,
        hidden_series: hidden_sig,
        hover_bucket,
        hover_pointer,
        selected_bucket: selected_sig,
        selected_label,
        on_hover,
        on_select,
        brush_enabled,
        brush_range: brush_sig,
        brush_labels,
        brush_preview,
        on_brush,
        tooltip_mode,
        tooltip_indicator,
        show_tooltip_total,
        hide_tooltip_label,
        show_callouts,
        sync,
    });

    let renderer_label = ctx.active_renderer();
    let has_selection = ctx.has_valid_selection();
    let is_zoomed = brush_sig.read().is_some();
    let fig_id = format!("dx-chart-fig-{}", surface_id.read());

    rsx! {
        figure {
            id: "{fig_id}",
            class: "{class}",
            "data-chart": "",
            "data-kind": kind.read().as_str(),
            "data-renderer": renderer_label,
            "data-curve": curve.read().as_str(),
            "data-tooltip-mode": tooltip_mode.read().as_str(),
            "data-has-selection": if has_selection { "true" } else { "false" },
            "data-zoomed": if is_zoomed { "true" } else { "false" },
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{reconcile_brush_range, reconcile_selected_bucket};

    #[test]
    fn reconcile_brush_reanchors_on_drain_oldest_and_clears_when_gone() {
        let labels = vec!["C", "D", "E", "F"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        let anchor = ("C".to_string(), "E".to_string());
        // Previously spanned (2, 4) before A and B were drained -> re-anchors to (0, 2).
        assert_eq!(
            reconcile_brush_range(labels.len(), Some(&labels), Some((2, 4)), Some(&anchor)),
            Some(Some((0, 2)))
        );
        // Once C is drained, brush clears cleanly.
        let drained = vec!["D", "E", "F"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        assert_eq!(
            reconcile_brush_range(drained.len(), Some(&drained), Some((0, 2)), Some(&anchor)),
            Some(None)
        );
        // Positional-only brush clears when raw data shrinks past end.
        assert_eq!(
            reconcile_brush_range(3, None, Some((1, 4)), None),
            Some(None)
        );
    }

    #[test]
    fn reconcile_selection_reanchors_by_label_and_clears_when_evicted() {
        let buckets = vec!["B", "C", "D"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        // Selected "C" was at idx 2, now at idx 1 after "A" drained.
        assert_eq!(
            reconcile_selected_bucket(&buckets, Some(2), Some("C")),
            (Some(Some(1)), None)
        );
        // Selected "A" was drained -> clears selection and label.
        assert_eq!(
            reconcile_selected_bucket(&buckets, Some(0), Some("A")),
            (Some(None), Some(None))
        );
        // No-op when label still matches index.
        assert_eq!(
            reconcile_selected_bucket(&buckets, Some(1), Some("C")),
            (None, None)
        );
    }
}
