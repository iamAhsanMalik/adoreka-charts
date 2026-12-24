//! Interactive Performance Laboratory for `adoreka-charts-core` + `adoreka-charts`.
//! Measures real client-side dataset generation, LTTB downsampling, Scene IR compilation,
//! SVG vs HTML5 Canvas2D rendering, throughput (M pts/sec), DOM element count, multi-chart
//! dashboard rendering, live streaming, and JSON/CSV export up to 5,000,000 data points.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use adoreka_charts::core::{NumericSeriesRef, SceneConfig, build_chart_scene_numeric};
use adoreka_charts::prelude::*;
use dioxus::prelude::*;
use dx_docs_kit::prelude::TocEntry;

pub const PERF_LAB_TOC: &[TocEntry] = &[
    TocEntry {
        id: "perf-overview",
        label: "Performance Laboratory",
    },
    TocEntry {
        id: "perf-controls",
        label: "Heavy Stress Controls",
    },
    TocEntry {
        id: "perf-stage",
        label: "Live Render Stage",
    },
    TocEntry {
        id: "perf-history",
        label: "Recorded Runs & Export",
    },
];

#[derive(Clone, PartialEq)]
struct PerfRunRecord {
    run_id: usize,
    chart_kind: &'static str,
    renderer: &'static str,
    input_points: usize,
    series_count: usize,
    chart_count: usize,
    max_points: Option<usize>,
    gen_ms: f64,
    compile_ms: f64,
    paint_ms: Option<f64>,
    rendered_buckets: usize,
    scene_ops: usize,
    svg_dom_nodes: Option<u32>,
}

fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.performance())
            .map(|p| p.now())
            .unwrap_or(0.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }
}

fn query_stage_node_count() -> Option<u32> {
    #[cfg(target_arch = "wasm32")]
    {
        const SEL: &str =
            "[data-perf-stage] [data-chart-canvas], [data-perf-stage] [data-chart-canvas] *";
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector_all(SEL).ok())
            .map(|list| list.length())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

#[cfg(target_arch = "wasm32")]
fn schedule_post_paint(mut runs: Signal<Vec<PerfRunRecord>>, run_id: usize, start_ms: f64) {
    use web_sys::wasm_bindgen::{JsCast, closure::Closure};

    let Some(win) = web_sys::window() else {
        return;
    };
    let win_inner = win.clone();
    let cb1 = Closure::once_into_js(move || {
        let cb2 = Closure::once_into_js(move || {
            let paint_ms = (now_ms() - start_ms).max(0.0);
            let dom_nodes = query_stage_node_count();
            if let Ok(mut guard) = runs.try_write()
                && let Some(rec) = guard.iter_mut().find(|r| r.run_id == run_id)
            {
                rec.paint_ms = Some(paint_ms);
                rec.svg_dom_nodes = dom_nodes;
            }
        });
        let _ = win_inner.request_animation_frame(cb2.unchecked_ref());
    });
    let _ = win.request_animation_frame(cb1.unchecked_ref());
}

#[cfg(not(target_arch = "wasm32"))]
fn schedule_post_paint(_runs: Signal<Vec<PerfRunRecord>>, _run_id: usize, _start_ms: f64) {}

fn browser_user_agent() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.navigator().user_agent().ok())
            .unwrap_or_else(|| "unknown".to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "native-target".to_string()
    }
}

fn generate_numeric_series(points: usize, series_count: usize, phase: f64) -> Vec<NumericSeries> {
    let palette = ["#818cf8", "#38bdf8", "#22c55e", "#f59e0b"];
    (0..series_count)
        .map(|s| {
            let offset = (s as f64) * 1.15 + phase;
            let mut y = Vec::with_capacity(points);
            for i in 0..points {
                let x = i as f64;
                let v = 420.0
                    + (x * 0.017 + offset).sin() * 190.0
                    + (x * 0.004 + offset * 0.5).cos() * 85.0
                    + (s as f64) * 35.0;
                y.push(v);
            }
            NumericSeries::new(format!("Series {}", s + 1), y)
                .with_color(palette[s % palette.len()])
        })
        .collect()
}

fn format_json(records: &[PerfRunRecord], ua: &str) -> String {
    let mut out = String::from("{\n");
    let _ = writeln!(out, "  \"source\": \"live_browser_measurement\",");
    let _ = writeln!(out, "  \"user_agent\": {ua:?},");
    out.push_str("  \"runs\": [\n");
    for (idx, r) in records.iter().enumerate() {
        let cap = match r.max_points {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let paint = match r.paint_ms {
            Some(v) => format!("{v:.3}"),
            None => "null".to_string(),
        };
        let nodes = match r.svg_dom_nodes {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let comma = if idx + 1 < records.len() { "," } else { "" };
        let _ = writeln!(
            out,
            "    {{\"run_id\": {}, \"chart_kind\": {:?}, \"renderer\": {:?}, \"input_points\": {}, \"series_count\": {}, \"chart_count\": {}, \"max_points\": {}, \"gen_ms\": {:.3}, \"compile_ms\": {:.3}, \"paint_ms\": {}, \"rendered_buckets\": {}, \"scene_ops\": {}, \"stage_dom_nodes\": {}}}{comma}",
            r.run_id,
            r.chart_kind,
            r.renderer,
            r.input_points,
            r.series_count,
            r.chart_count,
            cap,
            r.gen_ms,
            r.compile_ms,
            paint,
            r.rendered_buckets,
            r.scene_ops,
            nodes,
        );
    }
    out.push_str("  ]\n}");
    out
}

fn format_csv(records: &[PerfRunRecord]) -> String {
    let mut out = String::from(
        "run_id,chart_kind,renderer,input_points,series_count,chart_count,max_points,gen_ms,compile_ms,paint_ms,rendered_buckets,scene_ops,stage_dom_nodes\n",
    );
    for r in records {
        let cap = r
            .max_points
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string());
        let paint = r
            .paint_ms
            .map(|v| format!("{v:.3}"))
            .unwrap_or_else(|| "pending".to_string());
        let nodes = r
            .svg_dom_nodes
            .map(|v| v.to_string())
            .unwrap_or_else(|| "unavailable".to_string());
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{:.3},{:.3},{},{},{},{}",
            r.run_id,
            r.chart_kind,
            r.renderer,
            r.input_points,
            r.series_count,
            r.chart_count,
            cap,
            r.gen_ms,
            r.compile_ms,
            paint,
            r.rendered_buckets,
            r.scene_ops,
            nodes,
        );
    }
    out
}

/// Isolated live-stream toggle button so high-frequency `stream_ticks` increments never
/// invalidate or re-render the entire `PerfLabView` page (controls, summary cards, table, exports).
#[component]
fn StreamToggleButton(mut streaming: Signal<bool>, stream_ticks: Signal<u32>) -> Element {
    let is_streaming = *streaming.read();
    let ticks = *stream_ticks.read();
    rsx! {
        button {
            r#type: "button",
            class: "btn",
            "data-testid": "perf-stream",
            "aria-pressed": if is_streaming { "true" } else { "false" },
            onclick: move |_| {
                let next = !*streaming.peek();
                streaming.set(next);
            },
            if is_streaming { "Stop Live Stream ({ticks})" } else { "Start Live Stream" }
        }
    }
}

#[component]
pub fn PerfLabView() -> Element {
    let mut point_count = use_signal(|| 1_000usize);
    let mut lttb_cap = use_signal(|| Some(200usize));
    let mut chart_kind = use_signal(|| ChartKind::Area);
    let mut renderer_mode = use_signal(|| RendererMode::Auto);
    let mut series_count = use_signal(|| 2usize);
    let mut chart_count = use_signal(|| 1usize);
    let mut remount_tick = use_signal(|| 0u32);
    let mut streaming = use_signal(|| false);
    let mut stream_ticks = use_signal(|| 0u32);
    let mut export_tab = use_signal(|| "json");
    let mut runs = use_signal(Vec::<PerfRunRecord>::new);
    let mut active_series = use_signal(|| generate_numeric_series(1_000, 2, 0.0));

    let ua = use_memo(browser_user_agent);

    #[cfg(target_arch = "wasm32")]
    {
        let mut s_sig = active_series;
        let mut ticks_sig = stream_ticks;
        let _stream_task = use_resource(move || async move {
            if !*streaming.read() {
                return;
            }
            let mut backpressure_ms: u32 = 0;
            loop {
                let cc = *chart_count.peek();
                let rmode = *renderer_mode.peek();
                // Adaptive pacing + frame-budget backpressure ensures main-thread input
                // events (like Stop Live Stream) always interleave cleanly even with
                // multiple charts mounted.
                let base_interval = if cc >= 4 {
                    320
                } else if cc > 1 || rmode == RendererMode::Svg {
                    220
                } else {
                    160
                };
                let interval_ms = base_interval.max(backpressure_ms);
                gloo_timers::future::TimeoutFuture::new(interval_ms).await;
                if !*streaming.peek() {
                    break;
                }
                if web_sys::window()
                    .and_then(|w| w.document())
                    .is_some_and(|d| d.hidden())
                {
                    gloo_timers::future::TimeoutFuture::new(500).await;
                    continue;
                }
                let tick_t0 = now_ms();
                let next_tick = *ticks_sig.peek() + 1;
                ticks_sig.set(next_tick);
                let pts = (*point_count.peek()).min(2_000);
                let sc = *series_count.peek();
                let phase = (next_tick as f64) * 0.25;
                // O(S) sliding-window update in place when shape matches, avoiding full trig rebuilds.
                let shape_matches = {
                    let cur = s_sig.peek();
                    cur.len() == sc && cur.iter().all(|s| s.len() == pts && pts > 0)
                };
                if shape_matches {
                    let mut guard = s_sig.write();
                    for (s_idx, ser) in guard.iter_mut().enumerate() {
                        let x = (pts + next_tick as usize) as f64;
                        let offset = (s_idx as f64) * 1.15 + phase;
                        let v = 420.0
                            + (x * 0.017 + offset).sin() * 190.0
                            + (x * 0.004 + offset * 0.5).cos() * 85.0
                            + (s_idx as f64) * 35.0;
                        let _ = ser.push_y(v);
                        ser.retain_latest(pts);
                    }
                } else {
                    s_sig.set(generate_numeric_series(pts, sc, phase));
                }
                // Yield one frame so browser paint + click/scroll events finish before measuring.
                gloo_timers::future::TimeoutFuture::new(16).await;
                let elapsed = (now_ms() - tick_t0 - 16.0).max(0.0);
                backpressure_ms = (elapsed * 2.5).clamp(0.0, 2_000.0) as u32;
            }
        });
    }

    let mut run_benchmark = move || {
        let pts = *point_count.peek();
        let sc = *series_count.peek();
        let cc = *chart_count.peek();
        let kind = *chart_kind.peek();
        let rmode = *renderer_mode.peek();
        let effective_cap = match *lttb_cap.peek() {
            None if pts > 10_000 && rmode == RendererMode::Svg => Some(500),
            None if pts > 50_000 => Some(500),
            other => other,
        };

        let t0 = now_ms();
        let generated = generate_numeric_series(pts, sc, 0.0);
        let t1 = now_ms();

        let cfg = SceneConfig::new(kind)
            .with_max_points(effective_cap)
            .with_show_labels(false);
        let hidden = BTreeSet::new();
        let refs: Vec<NumericSeriesRef<'_>> = generated.iter().map(|s| s.as_ref()).collect();
        let c0 = now_ms();
        let compiled = build_chart_scene_numeric(&refs, &hidden, &cfg);
        let c1 = now_ms();

        let buckets = compiled.hit_buckets.len();
        let ops_len = compiled.ops.len();
        let paint_start = now_ms();
        active_series.set(generated);
        let dom_nodes = query_stage_node_count();

        let r_label = match rmode {
            RendererMode::Auto => "auto",
            RendererMode::Svg => "svg",
            RendererMode::Canvas => "canvas",
            _ => "auto",
        };
        let next_id = runs.peek().len() + 1;
        runs.write().push(PerfRunRecord {
            run_id: next_id,
            chart_kind: kind.as_str(),
            renderer: r_label,
            input_points: pts,
            series_count: sc,
            chart_count: cc,
            max_points: effective_cap,
            gen_ms: (t1 - t0).max(0.0),
            compile_ms: (c1 - c0).max(0.0),
            paint_ms: None,
            rendered_buckets: buckets,
            scene_ops: ops_len,
            svg_dom_nodes: dom_nodes,
        });
        schedule_post_paint(runs, next_id, paint_start);
    };

    let pts_val = *point_count.read();
    let cap_val = *lttb_cap.read();
    let kind_val = *chart_kind.read();
    let rmode_val = *renderer_mode.read();
    let sc_val = *series_count.read();
    let cc_val = *chart_count.read();
    let tick_key = *remount_tick.read();
    let recorded = runs.read().clone();
    let latest = recorded.last().cloned();
    let active_export = *export_tab.read();
    let ua_str = ua.read().clone();
    let export_text = use_memo(move || {
        let recs = runs.read();
        if *export_tab.read() == "json" {
            format_json(&recs, &ua.read())
        } else {
            format_csv(&recs)
        }
    });

    let effective_render_cap = match cap_val {
        None if pts_val > 10_000 && rmode_val == RendererMode::Svg => Some(500),
        None if pts_val > 50_000 => Some(500),
        other => other,
    };

    rsx! {
        article { class: "dx-doc-article",
            section { id: "perf-overview", class: "dx-component-header",
                span { class: "dx-kicker", "LIVE BROWSER PERFORMANCE LABORATORY" }
                h1 { class: "dx-h1", "Dioxus Charts Performance Lab" }
                p { class: "dx-lead",
                    "Real-time, client-side benchmark laboratory running pure-Rust adoreka-charts-core + SVG and HTML5 Canvas2D renderers in your browser — up to 5,000,000 points live. Zero simulated numbers."
                }
            }

            section { id: "perf-controls", class: "dx-doc-section",
                h2 { class: "dx-h2", "Heavy Stress Test Controls" }
                div { class: "perf-controls-panel",
                    div { class: "perf-controls-grid",
                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Dataset" }
                            div { class: "perf-control-options",
                                for &n in &[1_000usize, 10_000, 100_000, 1_000_000, 2_000_000, 5_000_000] {
                                    button {
                                        key: "pts-{n}",
                                        r#type: "button",
                                        class: "btn",
                                        "data-testid": "perf-size-{n}",
                                        "aria-pressed": if pts_val == n { "true" } else { "false" },
                                        onclick: move |_| point_count.set(n),
                                        if n >= 1_000_000 { "{n / 1_000_000}M" } else { "{n / 1_000}K" }
                                    }
                                }
                            }
                        }

                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Renderer" }
                            div { class: "perf-control-options",
                                for &(label, test_id, mode) in &[
                                    ("Auto (≥1.5K)", "perf-renderer-auto", RendererMode::Auto),
                                    ("SVG", "perf-renderer-svg", RendererMode::Svg),
                                    ("Canvas2D", "perf-renderer-canvas", RendererMode::Canvas),
                                ] {
                                    button {
                                        key: "rnd-{test_id}",
                                        r#type: "button",
                                        class: "btn",
                                        "data-testid": "{test_id}",
                                        "aria-pressed": if rmode_val == mode { "true" } else { "false" },
                                        onclick: move |_| renderer_mode.set(mode),
                                        "{label}"
                                    }
                                }
                            }
                        }

                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "LTTB Cap" }
                            div { class: "perf-control-options",
                                for &(label, cap) in &[("200", Some(200usize)), ("500", Some(500)), ("1K", Some(1_000)), ("Off", None)] {
                                    button {
                                        key: "cap-{label}",
                                        r#type: "button",
                                        class: "btn",
                                        "aria-pressed": if cap_val == cap { "true" } else { "false" },
                                        onclick: move |_| lttb_cap.set(cap),
                                        "{label}"
                                    }
                                }
                            }
                        }

                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Chart" }
                            div { class: "perf-control-options",
                                for &(label, k) in &[
                                    ("Area", ChartKind::Area),
                                    ("Line", ChartKind::Line),
                                    ("StackedArea", ChartKind::StackedArea),
                                    ("Bar", ChartKind::Bar),
                                    ("Scatter", ChartKind::Scatter),
                                    ("Sparkline", ChartKind::Sparkline),
                                ] {
                                    button {
                                        key: "kind-{label}",
                                        r#type: "button",
                                        class: "btn",
                                        "aria-pressed": if kind_val == k { "true" } else { "false" },
                                        onclick: move |_| chart_kind.set(k),
                                        "{label}"
                                    }
                                }
                            }
                        }

                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Series" }
                            div { class: "perf-control-options",
                                for &sc in &[1usize, 2, 4] {
                                    button {
                                        key: "sc-{sc}",
                                        r#type: "button",
                                        class: "btn",
                                        "aria-pressed": if sc_val == sc { "true" } else { "false" },
                                        onclick: move |_| series_count.set(sc),
                                        "{sc}"
                                    }
                                }
                            }
                        }

                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Charts" }
                            div { class: "perf-control-options",
                                for &cc in &[1usize, 4, 10] {
                                    button {
                                        key: "cc-{cc}",
                                        r#type: "button",
                                        class: "btn",
                                        "data-testid": "perf-charts-{cc}",
                                        "aria-pressed": if cc_val == cc { "true" } else { "false" },
                                        onclick: move |_| chart_count.set(cc),
                                        "{cc}"
                                    }
                                }
                            }
                        }
                    }

                    div { class: "perf-actions-bar",
                        button {
                            r#type: "button",
                            class: "btn btn--primary",
                            "data-testid": "perf-run",
                            onclick: move |_| run_benchmark(),
                            "Run Benchmark"
                        }
                        StreamToggleButton { streaming, stream_ticks }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "perf-remount",
                            onclick: move |_| {
                                let next = *remount_tick.read() + 1;
                                remount_tick.set(next);
                            },
                            "Remount Charts ({tick_key})"
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "perf-reset",
                            onclick: move |_| {
                                streaming.set(false);
                                stream_ticks.set(0);
                                runs.write().clear();
                                point_count.set(1_000);
                                lttb_cap.set(Some(200));
                                chart_kind.set(ChartKind::Area);
                                renderer_mode.set(RendererMode::Auto);
                                series_count.set(2);
                                chart_count.set(1);
                                active_series.set(generate_numeric_series(1_000, 2, 0.0));
                            },
                            "Reset"
                        }
                    }
                }

                if let Some(ref r) = latest {
                    {
                        let total_pts = (r.input_points * r.series_count) as f64;
                        let mpts_sec = if r.compile_ms > 0.001 {
                            (total_pts / 1_000_000.0) / (r.compile_ms / 1000.0)
                        } else {
                            0.0
                        };
                        rsx! {
                            div { class: "dx-perf-grid", "data-testid": "perf-summary",
                                div { class: "dx-perf-card",
                                    strong { "Dataset Generation ({r.input_points} pts × {r.series_count})" }
                                    p { "{r.gen_ms:.2} ms (measured live on your device)" }
                                }
                                div { class: "dx-perf-card",
                                    strong { "LTTB + Scene IR Compile (Core)" }
                                    p { "{r.compile_ms:.2} ms ({mpts_sec:.1} M pts/s) · {r.rendered_buckets} buckets · {r.scene_ops} ops" }
                                }
                                div { class: "dx-perf-card",
                                    strong { "Renderer Commit + Paint ({r.renderer})" }
                                    p {
                                        if let Some(pm) = r.paint_ms {
                                            "{pm:.2} ms (post-rAF browser paint)"
                                        } else {
                                            "measuring next frame…"
                                        }
                                    }
                                }
                                div { class: "dx-perf-card",
                                    strong { "Canvas/SVG DOM Nodes (Stage)" }
                                    p {
                                        if let Some(n) = r.svg_dom_nodes {
                                            "{n} nodes across {r.chart_count} chart(s)"
                                        } else {
                                            "unavailable"
                                        }
                                    }
                                }
                                div { class: "dx-perf-card",
                                    strong { "Runtime Environment" }
                                    p { "{ua_str}" }
                                }
                            }
                        }
                    }
                }
            }

            section { id: "perf-stage", class: "dx-doc-section",
                h2 { class: "dx-h2", "Live Render Stage ({cc_val} chart(s))" }
                div {
                    key: "stage-{tick_key}",
                    "data-perf-stage": "",
                    class: if cc_val > 1 { "grid-2" } else { "" },
                    for idx in 0..cc_val {
                        chart::Root {
                            key: "perf-chart-{idx}",
                            kind: kind_val,
                            renderer: rmode_val,
                            numeric_series: active_series,
                            max_points: effective_render_cap,
                            show_values: false,
                            show_callouts: false,
                            tooltip_mode: TooltipMode::Pinned,
                            chart::Header {
                                chart::Title {
                                    description: Some(format!(
                                        "{} input pts · LTTB cap: {effective_render_cap:?} · {sc_val} series",
                                        if *streaming.read() {
                                            pts_val.min(2_000)
                                        } else {
                                            pts_val
                                        }
                                    )),
                                    "Benchmark Chart #{idx + 1}"
                                }
                                chart::Legend {}
                            }
                            chart::Canvas { aria_label: Some(format!("Performance benchmark chart {}", idx + 1)) }
                            chart::Tooltip {}
                        }
                    }
                }
            }

            section { id: "perf-history", class: "dx-doc-section",
                h2 { class: "dx-h2", "Recorded Live Measurements & Raw Export" }
                if recorded.is_empty() {
                    p { class: "dx-p",
                        "No runs recorded yet. Click \"Run Benchmark\" above to capture live measurements on your device."
                    }
                } else {
                    div { class: "kit-table-scroll",
                        table { class: "kit-api-table", "data-testid": "perf-results-table",
                            thead {
                                tr {
                                    th { "RUN" }
                                    th { "KIND" }
                                    th { "RENDERER" }
                                    th { "POINTS" }
                                    th { "CAP" }
                                    th { "GEN (MS)" }
                                    th { "COMPILE (MS)" }
                                    th { "PAINT (MS)" }
                                    th { "OPS" }
                                }
                            }
                            tbody {
                                for r in recorded.iter() {
                                    tr { key: "run-{r.run_id}",
                                        td { "#{r.run_id}" }
                                        td { code { class: "kit-inline-code", "{r.chart_kind}" } }
                                        td { code { class: "kit-inline-code", "{r.renderer}" } }
                                        td { "{r.input_points}" }
                                        td {
                                            if let Some(c) = r.max_points { "{c}" } else { "none" }
                                        }
                                        td { "{r.gen_ms:.2}" }
                                        td { "{r.compile_ms:.2}" }
                                        td {
                                            if let Some(pm) = r.paint_ms { "{pm:.2}" } else { "—" }
                                        }
                                        td { "{r.scene_ops}" }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "toolbar",
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "export-json-tab",
                            "aria-pressed": if active_export == "json" { "true" } else { "false" },
                            onclick: move |_| export_tab.set("json"),
                            "JSON Export"
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "export-csv-tab",
                            "aria-pressed": if active_export == "csv" { "true" } else { "false" },
                            onclick: move |_| export_tab.set("csv"),
                            "CSV Export"
                        }
                    }
                    pre { class: "code-block", "data-testid": "perf-export-output",
                        code { "{export_text}" }
                    }
                }
            }
        }
    }
}
