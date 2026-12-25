//! `chart::Root` and `chart::SyncGroup` — owns reactive `use_memo` `Rc<SceneIr>`,
//! direct columnar series inputs (`numeric_series`, `categorical_series`), controlled or
//! uncontrolled selection/brush/hidden state, optional `ResizeObserver` responsive sizing,
//! deterministic hydration-safe instance IDs, and bucket-isolated hover state.

use std::collections::BTreeSet;
use std::rc::Rc;

use adoreka_charts_core::{
    Candle, CandleStyle, CategoricalSeries, ChartData, ChartKind, ChartSeries, CurveKind,
    DEFAULT_PALETTE, DownsampleMode, HitBucket, JoinDuplicatePolicy, NumericSeries, ReferenceBand,
    ReferenceLine, RendererMode, ScaleDomain, SceneConfig, SceneWarning, TooltipIndicator,
    TooltipMode, ValueFormatter, XScaleKind, YScaleKind, build_chart_scene, build_chart_scene_data,
    capture_brush_anchor, resolve_brush_anchor,
};
use dioxus::prelude::*;

use crate::chart::context::{
    BrushAnchorState, ChartBrushEvent, ChartContext, ChartHoverEvent, ChartSelectEvent,
    ChartSyncContext, HoverBucketState,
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
type RafClosureSlot = Rc<std::cell::RefCell<Option<wasm_bindgen::closure::Closure<dyn FnMut()>>>>;

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
struct ResizeObserverGuard {
    observer: Option<web_sys::ResizeObserver>,
    _cb: Option<wasm_bindgen::closure::Closure<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>>,
    raf_id: Rc<std::cell::Cell<Option<i32>>>,
    _raf_cb: RafClosureSlot,
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
impl Drop for ResizeObserverGuard {
    fn drop(&mut self) {
        if let Some(obs) = self.observer.take() {
            obs.disconnect();
        }
        if let Some(id) = self.raf_id.take()
            && let Some(win) = web_sys::window()
        {
            let _ = win.cancel_animation_frame(id);
        }
        *self._raf_cb.borrow_mut() = None;
        self._cb = None;
    }
}

/// Pure decision helper distinguishing external controlled writes to `selected_bucket` from
/// live-data updates so caller-driven selections never snap back to old labels.
#[derive(Debug, PartialEq, Eq)]
enum SelectionAction {
    NoOp,
    Update {
        next_sel: Option<Option<usize>>,
        next_last: Option<usize>,
        next_label: Option<String>,
        emit_clear: bool,
    },
}

fn reconcile_selection_state(
    buckets: &[HitBucket],
    cur_sel: Option<usize>,
    last_applied: Option<usize>,
    cur_label: Option<&str>,
) -> SelectionAction {
    if cur_sel != last_applied {
        return match cur_sel {
            Some(sel) => {
                if let Some(b) = buckets.get(sel) {
                    SelectionAction::Update {
                        next_sel: None,
                        next_last: Some(sel),
                        next_label: Some(b.label.clone()),
                        emit_clear: false,
                    }
                } else {
                    SelectionAction::Update {
                        next_sel: Some(None),
                        next_last: None,
                        next_label: None,
                        emit_clear: true,
                    }
                }
            }
            None => SelectionAction::Update {
                next_sel: None,
                next_last: None,
                next_label: None,
                emit_clear: false,
            },
        };
    }

    let Some(sel) = cur_sel else {
        return SelectionAction::NoOp;
    };
    if let Some(lbl) = cur_label {
        if buckets.get(sel).map(|b| b.label.as_str()) == Some(lbl) {
            SelectionAction::NoOp
        } else if let Some(new_idx) = buckets.iter().position(|b| b.label == lbl) {
            SelectionAction::Update {
                next_sel: Some(Some(new_idx)),
                next_last: Some(new_idx),
                next_label: Some(lbl.to_string()),
                emit_clear: false,
            }
        } else {
            SelectionAction::Update {
                next_sel: Some(None),
                next_last: None,
                next_label: None,
                emit_clear: true,
            }
        }
    } else if sel >= buckets.len() {
        SelectionAction::Update {
            next_sel: Some(None),
            next_last: None,
            next_label: None,
            emit_clear: true,
        }
    } else {
        SelectionAction::Update {
            next_sel: None,
            next_last: Some(sel),
            next_label: Some(buckets[sel].label.clone()),
            emit_clear: false,
        }
    }
}

/// Pure decision helper classifying a brush update as external (capture new anchor),
/// freshly dragged (`brush_anchor` is `None`), or live-data shift (re-resolve existing anchor).
#[derive(Debug, PartialEq)]
enum BrushAction {
    NoOp,
    Capture,
    ClearAnchor,
}

fn decide_brush_action(
    cur_brush: Option<(usize, usize)>,
    last_applied: Option<(usize, usize)>,
    anchor_state: &BrushAnchorState,
) -> BrushAction {
    if cur_brush != last_applied {
        return if cur_brush.is_some() {
            BrushAction::Capture
        } else {
            BrushAction::ClearAnchor
        };
    }
    if cur_brush.is_some() && !matches!(anchor_state, BrushAnchorState::Captured(_)) {
        BrushAction::Capture
    } else {
        BrushAction::NoOp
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
    #[props(default)] candle_style: ReadSignal<CandleStyle>,
    #[props(default)] candle_volumes: ReadSignal<Vec<f64>>,
    #[props(default)] waterfall_totals: ReadSignal<Vec<usize>>,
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
    /// Optional callback emitted whenever `SceneIr::warnings` changes (e.g., `XScaleFallback`
    /// or `DuplicateJoinedLabel`).
    #[props(default)]
    on_warnings: Option<EventHandler<Vec<SceneWarning>>>,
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
    let mut hover_bucket = use_signal(|| None::<HoverBucketState>);
    let mut hover_pointer = use_signal(|| None::<(f64, f64)>);
    let local_selected = use_signal(|| None::<usize>);
    let mut selected_sig = selected_bucket.unwrap_or(local_selected);
    let mut selected_label = use_signal(|| None::<String>);
    let mut last_applied_selected = use_signal(|| *selected_sig.peek());
    let local_brush = use_signal(|| None::<(usize, usize)>);
    let mut brush_sig = brush_range.unwrap_or(local_brush);
    let mut brush_anchor = use_signal(|| BrushAnchorState::Unset);
    let mut last_applied_brush = use_signal(|| *brush_sig.peek());
    let mut prev_warnings = use_signal(Vec::<SceneWarning>::new);
    let mut brush_preview = use_signal(|| None::<(f64, f64)>);
    let has_title = use_signal(|| false);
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
            let pending_w = Rc::new(std::cell::Cell::new(None::<f64>));
            let raf_id = Rc::new(std::cell::Cell::new(None::<i32>));
            let raf_cb_slot: RafClosureSlot = Rc::new(std::cell::RefCell::new(None));

            let pending_flush = Rc::clone(&pending_w);
            let raf_id_flush = Rc::clone(&raf_id);
            let raf_closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                raf_id_flush.set(None);
                if let Some(w) = pending_flush.take() {
                    let changed = mw.peek().is_none_or(|prev| (prev - w).abs() > 1.0);
                    if changed {
                        mw.set(Some(w));
                    }
                }
            });
            *raf_cb_slot.borrow_mut() = Some(raf_closure);

            let pending_obs = Rc::clone(&pending_w);
            let raf_id_obs = Rc::clone(&raf_id);
            let raf_cb_obs = Rc::clone(&raf_cb_slot);
            let cb = wasm_bindgen::closure::Closure::<
                dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
            >::new(
                move |entries: js_sys::Array, _obs: web_sys::ResizeObserver| {
                    if let Ok(first) = entries.get(0).dyn_into::<web_sys::ResizeObserverEntry>() {
                        let w = first.content_rect().width();
                        if w.is_finite() && w > 60.0 {
                            // Apply the initial mount measurement immediately so all charts
                            // settle before the first paint instead of rebuilding together in rAF.
                            let prev = *mw.peek();
                            match prev {
                                None => {
                                    mw.set(Some(w));
                                }
                                Some(prev)
                                    if (prev - w).abs() <= 1.0 && pending_obs.get().is_none() => {}
                                Some(_) => {
                                    pending_obs.set(Some(w));
                                    if raf_id_obs.get().is_none()
                                        && let Some(win) = web_sys::window()
                                        && let Some(cb_ref) = raf_cb_obs.borrow().as_ref()
                                        && let Ok(id) = win.request_animation_frame(
                                            cb_ref.as_ref().unchecked_ref(),
                                        )
                                    {
                                        raf_id_obs.set(Some(id));
                                    }
                                }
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
                    raf_id,
                    _raf_cb: raf_cb_slot,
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
            .with_join_duplicate_policy(*join_duplicate_policy.read())
            .with_candle_style(*candle_style.read())
            .with_candle_volumes(candle_volumes.read().clone())
            .with_waterfall_totals(waterfall_totals.read().iter().copied());

        let hidden = hidden_sig.read();
        if chart_kind == ChartKind::Candlestick {
            return Rc::new(build_chart_scene(
                &series.read(),
                &candles.read(),
                &hidden,
                &cfg,
            ));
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

    // Clear or re-anchor stale brush/selection state when switching chart kind, receiving
    // external controlled updates, or streaming live data.
    use_effect(move || {
        let cur_kind = *kind.read();
        let cur_brush = *brush_sig.read();
        let cur_sel = *selected_sig.read();
        let sc = Rc::clone(&scene.read());

        if let Some(cb) = on_warnings
            && *prev_warnings.peek() != sc.warnings
        {
            prev_warnings.set(sc.warnings.clone());
            cb.call(sc.warnings.clone());
        }

        if *prev_kind.peek() != cur_kind {
            prev_kind.set(cur_kind);
            hover_bucket.set(None);
            hover_pointer.set(None);
            brush_preview.set(None);
            if cur_brush.is_some() {
                last_applied_brush.set(None);
                brush_anchor.set(BrushAnchorState::Unset);
                brush_sig.set(None);
                if let Some(cb) = on_brush {
                    cb.call(ChartBrushEvent {
                        range: None,
                        start_label: None,
                        end_label: None,
                    });
                }
            }
            if cur_sel.is_some() {
                last_applied_selected.set(None);
                selected_label.set(None);
                selected_sig.set(None);
                if let Some(cb) = on_select {
                    cb.call(ChartSelectEvent {
                        bucket_idx: None,
                        label: None,
                    });
                }
            }
            return;
        }

        // Clear OOB hover state after shrink/zoom so keyboard navigation never panics.
        let cur_hb = *hover_bucket.peek();
        if let Some(hb) = cur_hb
            && hb.bucket_idx >= sc.hit_buckets.len()
        {
            hover_bucket.set(None);
            hover_pointer.set(None);
        }

        let build_anchor_cfg = |range: Option<(usize, usize)>| {
            SceneConfig::new(cur_kind)
                .with_x_scale(*x_scale.peek())
                .with_join_by_label(*join_by_label.peek())
                .with_join_duplicate_policy(*join_duplicate_policy.peek())
                .with_brush_range(range)
        };
        let with_chart_data = |f: &mut dyn FnMut(ChartData<'_>)| {
            if cur_kind == ChartKind::Candlestick {
                let c = candles.peek();
                f(ChartData::Candles(&c));
                return;
            }
            let num = numeric_series.peek();
            if !num.is_empty() {
                f(ChartData::NumericOwned(&num));
                return;
            }
            let cat = categorical_series.peek();
            if !cat.is_empty() {
                f(ChartData::CategoricalOwned(&cat));
                return;
            }
            let s = series.peek();
            f(ChartData::Series(&s));
        };

        let last_brush = *last_applied_brush.peek();
        let anchor_state = brush_anchor.peek().clone();
        match decide_brush_action(cur_brush, last_brush, &anchor_state) {
            BrushAction::ClearAnchor => {
                last_applied_brush.set(None);
                brush_anchor.set(BrushAnchorState::Unset);
            }
            BrushAction::Capture => {
                let cfg = build_anchor_cfg(cur_brush);
                let (valid_range, captured) = {
                    let hidden = hidden_sig.peek();
                    let mut valid = None;
                    let mut cap = None;
                    with_chart_data(&mut |data| {
                        valid = resolve_brush_anchor(data, &hidden, &cfg, None);
                        if valid.is_some() {
                            cap = capture_brush_anchor(data, &hidden, &cfg);
                        }
                    });
                    (valid, cap)
                };
                if valid_range.is_none() {
                    // Reject invalid/OOB/degenerate controlled brush_range immediately.
                    last_applied_brush.set(None);
                    brush_anchor.set(BrushAnchorState::Unset);
                    brush_sig.set(None);
                    if let Some(cb) = on_brush {
                        cb.call(ChartBrushEvent {
                            range: None,
                            start_label: None,
                            end_label: None,
                        });
                    }
                } else {
                    last_applied_brush.set(cur_brush);
                    brush_anchor.set(BrushAnchorState::Captured(captured));
                }
            }
            BrushAction::NoOp if cur_brush.is_some() => {
                let cfg = build_anchor_cfg(cur_brush);
                let anchor_opt = match &anchor_state {
                    BrushAnchorState::Captured(a) => a.as_ref(),
                    _ => None,
                };
                let resolved = {
                    let hidden = hidden_sig.peek();
                    let mut r = None;
                    with_chart_data(&mut |data| {
                        r = resolve_brush_anchor(data, &hidden, &cfg, anchor_opt);
                    });
                    r
                };
                if resolved != cur_brush {
                    last_applied_brush.set(resolved);
                    brush_sig.set(resolved);
                    if resolved.is_none() {
                        brush_anchor.set(BrushAnchorState::Unset);
                        if let Some(cb) = on_brush {
                            cb.call(ChartBrushEvent {
                                range: None,
                                start_label: None,
                                end_label: None,
                            });
                        }
                    }
                }
            }
            BrushAction::NoOp => {}
        }

        let last_sel = *last_applied_selected.peek();
        let cur_sel_lbl = selected_label.peek().clone();
        if let SelectionAction::Update {
            next_sel,
            next_last,
            next_label,
            emit_clear,
        } = reconcile_selection_state(&sc.hit_buckets, cur_sel, last_sel, cur_sel_lbl.as_deref())
        {
            last_applied_selected.set(next_last);
            selected_label.set(next_label);
            if let Some(ns) = next_sel {
                selected_sig.set(ns);
            }
            if emit_clear && let Some(cb) = on_select {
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
        candles,
        x_scale,
        join_by_label,
        join_duplicate_policy,
        has_title,
        hidden_series: hidden_sig,
        hover_bucket,
        hover_pointer,
        selected_bucket: selected_sig,
        selected_label,
        last_applied_selected,
        on_hover,
        on_select,
        brush_enabled,
        brush_range: brush_sig,
        brush_anchor,
        last_applied_brush,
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
            style: "position:relative;",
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
    use adoreka_charts_core::HitBucket;

    use super::{BrushAction, SelectionAction, decide_brush_action, reconcile_selection_state};

    fn make_buckets(labels: &[&str]) -> Vec<HitBucket> {
        labels
            .iter()
            .enumerate()
            .map(|(index, lbl)| HitBucket {
                index,
                label: (*lbl).to_string(),
                x: None,
                y: None,
                in_r: None,
                out_r: None,
                start_deg: None,
                end_deg: None,
                primary_value: None,
                rows: Vec::new(),
            })
            .collect()
    }

    #[test]
    fn external_brush_and_selection_writes_override_old_anchors() {
        use crate::chart::context::BrushAnchorState;
        // User previously brushed (1, 3), then caller sets brush_range = Some((4, 8)).
        assert_eq!(
            decide_brush_action(
                Some((4, 8)),
                Some((1, 3)),
                &BrushAnchorState::Captured(None)
            ),
            BrushAction::Capture
        );
        // Caller clears brush_range -> clears anchor.
        assert_eq!(
            decide_brush_action(None, Some((1, 3)), &BrushAnchorState::Captured(None)),
            BrushAction::ClearAnchor
        );
        // Fresh internal drag set PendingCapture -> captures from sorted/joined space.
        assert_eq!(
            decide_brush_action(
                Some((2, 5)),
                Some((2, 5)),
                &BrushAnchorState::PendingCapture
            ),
            BrushAction::Capture
        );
        // Evenly-indexed NumericSeries has Captured(None); subsequent ticks resolve as NoOp.
        assert_eq!(
            decide_brush_action(
                Some((2, 5)),
                Some((2, 5)),
                &BrushAnchorState::Captured(None)
            ),
            BrushAction::NoOp
        );

        let buckets = make_buckets(&["B", "C", "D"]);
        // External write moves selection from old "D" (idx 2) to idx 0 ("B").
        assert_eq!(
            reconcile_selection_state(&buckets, Some(0), Some(2), Some("D")),
            SelectionAction::Update {
                next_sel: None,
                next_last: Some(0),
                next_label: Some("B".to_string()),
                emit_clear: false,
            }
        );
    }

    #[test]
    fn reconcile_selection_reanchors_by_label_and_clears_when_evicted() {
        let buckets = make_buckets(&["B", "C", "D"]);
        // Selected "C" was at idx 2, now at idx 1 after "A" drained.
        assert_eq!(
            reconcile_selection_state(&buckets, Some(2), Some(2), Some("C")),
            SelectionAction::Update {
                next_sel: Some(Some(1)),
                next_last: Some(1),
                next_label: Some("C".to_string()),
                emit_clear: false,
            }
        );
        // Selected "A" was drained -> clears selection and emits clear.
        assert_eq!(
            reconcile_selection_state(&buckets, Some(0), Some(0), Some("A")),
            SelectionAction::Update {
                next_sel: Some(None),
                next_last: None,
                next_label: None,
                emit_clear: true,
            }
        );
        // No-op when label still matches index.
        assert_eq!(
            reconcile_selection_state(&buckets, Some(1), Some(1), Some("C")),
            SelectionAction::NoOp
        );
    }
}
