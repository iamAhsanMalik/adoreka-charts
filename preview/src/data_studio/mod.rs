//! Client-side **Data Studio** for `adoreka-charts`.
//! Upload or paste CSV, TSV, pipe-CSV, or JSON data in the browser, auto-infer
//! column types, map axes, OHLC, or WorldMap (Choropleth / Lat-Lon Markers),
//! render live SVG/Canvas2D charts or 177-country Flat/3D Globe maps, export
//! SVG / CSV / HiDPI PNG, and copy ready-to-compile Rust `rsx!` code — 100% in WASM
//! with zero backend and zero `document::eval`.

pub mod codegen;
pub mod infer;
pub mod parser;
pub mod samples;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use adoreka_charts::core::build_chart_scene;
use adoreka_charts::prelude::*;
use dioxus::prelude::*;
use dx_docs_kit::prelude::TocEntry;

use self::codegen::{SnippetOptions, generate_rsx_snippet};
use self::infer::{
    BuiltChartData, ColumnKind, StudioMapping, StudioVisualMode, build_chart_data, profile_columns,
    suggest_mapping,
};
use self::parser::{MAX_STUDIO_ROWS, parse_table, parse_table_with_options};
use self::samples::SAMPLES;

/// Right-rail table of contents for the Data Studio page.
pub const DATA_STUDIO_TOC: &[TocEntry] = &[
    TocEntry {
        id: "studio-overview",
        label: "Data Studio",
    },
    TocEntry {
        id: "studio-input",
        label: "1. Upload or Paste Data",
    },
    TocEntry {
        id: "studio-mapper",
        label: "2. Map Columns & Style",
    },
    TocEntry {
        id: "studio-chart",
        label: "3. Live Visual & Export",
    },
    TocEntry {
        id: "studio-preview",
        label: "4. Table & Rust rsx!",
    },
];

/// Supported chart presets in Data Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KindOption {
    label: &'static str,
    kind: ChartKind,
    candle_style: CandleStyle,
}

const KIND_OPTIONS: &[KindOption] = &[
    KindOption {
        label: "Area",
        kind: ChartKind::Area,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Line",
        kind: ChartKind::Line,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Bar",
        kind: ChartKind::Bar,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Stacked Bar",
        kind: ChartKind::StackedBar,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Stacked Area",
        kind: ChartKind::StackedArea,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Horizontal Bar",
        kind: ChartKind::HorizontalBar,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Diverging Bar",
        kind: ChartKind::DivergingBar,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Pie",
        kind: ChartKind::Pie,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Donut",
        kind: ChartKind::Donut,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Radar",
        kind: ChartKind::Radar,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Scatter",
        kind: ChartKind::Scatter,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Waterfall",
        kind: ChartKind::Waterfall,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "Candlestick",
        kind: ChartKind::Candlestick,
        candle_style: CandleStyle::Candlestick,
    },
    KindOption {
        label: "OHLC Bar",
        kind: ChartKind::Candlestick,
        candle_style: CandleStyle::OhlcBar,
    },
];

fn percent_encode_utf8(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + input.len() / 4);
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn make_data_url(mime: &str, payload: &str) -> String {
    format!("data:{mime};charset=utf-8,{}", percent_encode_utf8(payload))
}

fn default_mapping() -> StudioMapping {
    if let Ok(table) = parse_table(SAMPLES[0].content) {
        let profiles = profile_columns(&table);
        suggest_mapping(&table, &profiles)
    } else {
        StudioMapping {
            mode: StudioVisualMode::Chart,
            kind: ChartKind::Area,
            candle_style: CandleStyle::Candlestick,
            x_col: 0,
            y_cols: vec![1],
            open_col: 1,
            high_col: 2,
            low_col: 3,
            close_col: 4,
            total_col: None,
            country_col: 0,
            value_col: 1,
            lat_col: 1,
            lon_col: 2,
            label_col: 0,
            status_col: None,
        }
    }
}

/// Interactive client-side Data Studio page.
#[component]
pub fn DataStudioView() -> Element {
    let mut raw_input = use_signal(|| SAMPLES[0].content.to_string());
    let mut has_header = use_signal(|| true);
    let mut source_name = use_signal(|| SAMPLES[0].label.to_string());
    let mut active_sample = use_signal(|| Some(SAMPLES[0].id));
    let mut chart_title = use_signal(|| SAMPLES[0].label.to_string());
    let mut mapping = use_signal(default_mapping);
    let mut renderer = use_signal(|| RendererMode::Auto);
    let mut curve = use_signal(|| CurveKind::Monotone);
    let mut brush_enabled = use_signal(|| false);
    let mut show_values = use_signal(|| false);
    let mut map_projection = use_signal(|| MapProjection::Flat);
    let mut choropleth_scale = use_signal(|| ChoroplethScale::Log);
    let mut show_country_labels = use_signal(|| true);
    let mut png_data_url = use_signal(|| None::<String>);
    let mut upload_error = use_signal(|| None::<String>);

    let parsed = use_memo(move || parse_table_with_options(&raw_input.read(), *has_header.read()));
    let profiles = use_memo(move || match parsed.read().as_ref() {
        Ok(table) => profile_columns(table),
        Err(_) => Vec::new(),
    });

    // Helper to apply new text input and auto-suggest mapping for the new schema.
    let mut load_dataset = move |text: String, title: String, sample_id: Option<&'static str>| {
        upload_error.set(None);
        png_data_url.set(None);
        let header_flag = *has_header.read();
        if let Ok(table) = parse_table_with_options(&text, header_flag) {
            let prof = profile_columns(&table);
            mapping.set(suggest_mapping(&table, &prof));
        }
        source_name.set(title.clone());
        chart_title.set(title);
        active_sample.set(sample_id);
        raw_input.set(text);
    };

    let cur_mapping = mapping.read().clone();
    let cur_renderer = *renderer.read();
    let cur_curve = *curve.read();
    let cur_brush = *brush_enabled.read();
    let cur_show_values = *show_values.read();
    let cur_has_header = *has_header.read();
    let cur_projection = *map_projection.read();
    let cur_scale = *choropleth_scale.read();
    let cur_country_labels = *show_country_labels.read();
    let cur_title = chart_title.read().clone();
    let cur_png = png_data_url.read().clone();

    let built_data = use_memo(move || match parsed.read().as_ref() {
        Ok(table) => build_chart_data(table, &mapping.read()),
        Err(_) => BuiltChartData::default(),
    });

    let export_scene = use_memo(move || {
        let map = mapping.read();
        let data = built_data.read();
        let mut cfg = SceneConfig::new(map.kind)
            .with_curve(*curve.read())
            .with_candle_style(map.candle_style)
            .with_show_labels(*show_values.read());
        if map.kind == ChartKind::Waterfall && !data.waterfall_totals.is_empty() {
            cfg = cfg.with_waterfall_totals(data.waterfall_totals.clone());
        }
        build_chart_scene(&data.series, &data.candles, &BTreeSet::new(), &cfg)
    });

    let svg_download_url = use_memo(move || {
        let svg = export_scene.read().to_svg_string();
        make_data_url("image/svg+xml", &svg)
    });
    let csv_download_url = use_memo(move || {
        let map = mapping.read();
        let csv = if map.mode == StudioVisualMode::Chart {
            export_scene.read().to_csv_string()
        } else if let Ok(ref table) = *parsed.read() {
            table.to_csv_string()
        } else {
            String::new()
        };
        make_data_url("text/csv", &csv)
    });
    let rsx_snippet = use_memo(move || {
        let opts = SnippetOptions {
            renderer: *renderer.read(),
            curve: *curve.read(),
            brush_enabled: *brush_enabled.read(),
            show_values: *show_values.read(),
            map_projection: *map_projection.read(),
            choropleth_scale: *choropleth_scale.read(),
            show_country_labels: *show_country_labels.read(),
        };
        generate_rsx_snippet(
            &chart_title.read(),
            &mapping.read(),
            opts,
            &built_data.read(),
        )
    });

    let cur_built = built_data.read().clone();
    let cur_profiles = profiles.read().clone();
    let cur_parsed = parsed.read().clone();
    let is_world_map = cur_mapping.mode != StudioVisualMode::Chart;
    let is_choropleth = cur_mapping.mode == StudioVisualMode::WorldMapChoropleth;
    let is_markers = cur_mapping.mode == StudioVisualMode::WorldMapMarkers;
    let is_candlestick = !is_world_map && cur_mapping.kind == ChartKind::Candlestick;
    let is_line_like = !is_world_map
        && matches!(
            cur_mapping.kind,
            ChartKind::Area
                | ChartKind::StackedArea
                | ChartKind::StackedAreaExpanded
                | ChartKind::Line
        );

    rsx! {
        article { class: "dx-doc-article",
            section { id: "studio-overview", class: "dx-component-header",
                span { class: "dx-kicker", "CLIENT-SIDE WASM · ZERO BACKEND" }
                h1 { class: "dx-h1", "Data Studio — Instant Charts & WorldMap from CSV / JSON" }
                p { class: "dx-lead",
                    "Upload a local file or paste raw CSV, TSV, pipe-CSV, or JSON to auto-infer column types, map axes, OHLC, or WorldMap (177-country Choropleth & Lat/Lon Markers), export assets, and grab the matching Dioxus "
                    code { "rsx!" }
                    " snippet."
                }
            }

            // 1. Input & Presets
            section { id: "studio-input", class: "dx-doc-section",
                h2 { class: "dx-h2", "1. Upload or Paste Data" }
                div { class: "perf-controls-panel",
                    div { class: "perf-controls-grid",
                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Sample Datasets" }
                            div { class: "perf-control-options",
                                for sample in SAMPLES {
                                    {
                                        let is_active = *active_sample.read() == Some(sample.id);
                                        let sample_id = sample.id;
                                        let sample_label = sample.label;
                                        let sample_content = sample.content;
                                        rsx! {
                                            button {
                                                key: "{sample_id}",
                                                r#type: "button",
                                                class: "btn",
                                                "data-testid": "studio-sample-{sample_id}",
                                                "aria-pressed": if is_active { "true" } else { "false" },
                                                title: "{sample.hint}",
                                                onclick: move |_| {
                                                    has_header.set(true);
                                                    load_dataset(
                                                        sample_content.to_string(),
                                                        sample_label.to_string(),
                                                        Some(sample_id),
                                                    );
                                                },
                                                "{sample_label}"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "perf-control-group",
                            label {
                                r#for: "studio-file-upload",
                                class: "perf-control-label",
                                "Upload Local File (CSV, TSV, JSON)"
                            }
                            input {
                                id: "studio-file-upload",
                                r#type: "file",
                                accept: ".csv,.tsv,.json,.txt,text/csv,text/tab-separated-values,application/json",
                                class: "studio-file-input",
                                "data-testid": "studio-file-input",
                                onchange: move |evt: FormEvent| {
                                    let files = evt.files();
                                    let Some(file) = files.into_iter().next() else {
                                        return;
                                    };
                                    let fname = file.name();
                                    spawn(async move {
                                        match file.read_string().await {
                                            Ok(contents) => {
                                                let clean_title = fname
                                                    .rsplit_once('.')
                                                    .map_or(fname.as_str(), |(stem, _)| stem)
                                                    .to_string();
                                                load_dataset(contents, clean_title, None);
                                            }
                                            Err(err) => {
                                                upload_error.set(Some(format!(
                                                    "Could not read '{fname}' as UTF-8 text: {err}"
                                                )));
                                            }
                                        }
                                    });
                                },
                            }
                        }

                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "CSV Parsing" }
                            div { class: "perf-control-options",
                                button {
                                    r#type: "button",
                                    class: "btn",
                                    "data-testid": "studio-header-toggle",
                                    "aria-pressed": if cur_has_header { "true" } else { "false" },
                                    onclick: move |_| {
                                        let next_flag = !cur_has_header;
                                        has_header.set(next_flag);
                                        png_data_url.set(None);
                                        if let Ok(table) =
                                            parse_table_with_options(&raw_input.read(), next_flag)
                                        {
                                            let prof = profile_columns(&table);
                                            mapping.set(suggest_mapping(&table, &prof));
                                        }
                                    },
                                    if cur_has_header {
                                        "First row is header: On"
                                    } else {
                                        "First row is header: Off"
                                    }
                                }
                            }
                        }
                    }

                    div { class: "perf-control-group",
                        label {
                            r#for: "studio-raw-textarea",
                            class: "perf-control-label",
                            "Raw Data (editable — updates visualization live)"
                        }
                        textarea {
                            id: "studio-raw-textarea",
                            class: "studio-textarea",
                            rows: "7",
                            spellcheck: "false",
                            "data-testid": "studio-raw-input",
                            value: "{raw_input}",
                            oninput: move |evt: FormEvent| {
                                let next = evt.value();
                                png_data_url.set(None);
                                upload_error.set(None);
                                if active_sample.read().is_some() {
                                    active_sample.set(None);
                                    source_name.set("Custom Data".to_string());
                                    chart_title.set("Custom Data".to_string());
                                }
                                if let Ok(table) =
                                    parse_table_with_options(&next, *has_header.read())
                                {
                                    let col_count = table.col_count();
                                    let cur = mapping.read().clone();
                                    let out_of_bounds = cur.x_col >= col_count
                                        || cur.y_cols.iter().any(|&c| c >= col_count)
                                        || cur.open_col >= col_count
                                        || cur.high_col >= col_count
                                        || cur.low_col >= col_count
                                        || cur.close_col >= col_count
                                        || cur.country_col >= col_count
                                        || cur.value_col >= col_count
                                        || cur.lat_col >= col_count
                                        || cur.lon_col >= col_count
                                        || cur.label_col >= col_count;
                                    if out_of_bounds {
                                        let prof = profile_columns(&table);
                                        mapping.set(suggest_mapping(&table, &prof));
                                    }
                                }
                                raw_input.set(next);
                            },
                        }
                    }

                    // Status bar / parse errors
                    if let Some(ref err) = *upload_error.read() {
                        div { class: "studio-alert", role: "alert", "{err}" }
                    }
                    match &cur_parsed {
                        Ok(table) => rsx! {
                            div { class: "studio-status-row", "data-testid": "studio-status",
                                span { class: "studio-badge studio-badge--accent", "{table.format.label()}" }
                                span { class: "studio-badge", "{table.row_count()} rows" }
                                span { class: "studio-badge", "{table.col_count()} columns" }
                                if is_choropleth {
                                    span { class: "studio-badge studio-badge--accent",
                                        "{cur_built.matched_countries} countries matched"
                                    }
                                    if cur_built.unmatched_countries > 0 {
                                        span { class: "studio-badge studio-badge--warn",
                                            "{cur_built.unmatched_countries} unmatched"
                                        }
                                    }
                                }
                                if is_markers {
                                    span { class: "studio-badge studio-badge--accent",
                                        "{cur_built.markers.len()} markers plotted"
                                    }
                                }
                                span { class: "studio-status-source", "Source: {source_name}" }
                                if table.truncated {
                                    span { class: "studio-badge studio-badge--warn",
                                        "Capped at {MAX_STUDIO_ROWS} rows"
                                    }
                                }
                            }
                        },
                        Err(err) => rsx! {
                            div { class: "studio-alert", role: "alert", "data-testid": "studio-error",
                                "{err}"
                            }
                        },
                    }
                }
            }

            // 2. Schema & Column Mapper
            section { id: "studio-mapper", class: "dx-doc-section",
                h2 { class: "dx-h2", "2. Map Columns & Visualization Style" }
                div { class: "perf-controls-panel",
                    // Detected schema pills
                    if !cur_profiles.is_empty() {
                        div { class: "perf-control-group",
                            span { class: "perf-control-label", "Detected Schema" }
                            div { class: "studio-schema-pills",
                                for col in &cur_profiles {
                                    span {
                                        key: "{col.index}",
                                        class: "studio-schema-pill",
                                        span { class: "studio-schema-name", "{col.name}" }
                                        span { class: "studio-schema-type", "{col.kind.badge()}" }
                                    }
                                }
                            }
                        }
                    }

                    // Visualization kind picker (14 ChartKinds + 2 WorldMap modes)
                    div { class: "perf-control-group",
                        span { class: "perf-control-label", "Visualization Kind" }
                        div { class: "perf-control-options",
                            for opt in KIND_OPTIONS {
                                {
                                    let selected = !is_world_map
                                        && cur_mapping.kind == opt.kind
                                        && (opt.kind != ChartKind::Candlestick
                                            || cur_mapping.candle_style == opt.candle_style);
                                    let opt_kind = opt.kind;
                                    let opt_style = opt.candle_style;
                                    rsx! {
                                        button {
                                            key: "{opt.label}",
                                            r#type: "button",
                                            class: "btn",
                                            "data-testid": "studio-kind-{opt.label}",
                                            "aria-pressed": if selected { "true" } else { "false" },
                                            onclick: move |_| {
                                                png_data_url.set(None);
                                                let mut next = mapping.read().clone();
                                                next.mode = StudioVisualMode::Chart;
                                                next.kind = opt_kind;
                                                next.candle_style = opt_style;
                                                mapping.set(next);
                                            },
                                            "{opt.label}"
                                        }
                                    }
                                }
                            }
                            button {
                                key: "worldmap-choropleth",
                                r#type: "button",
                                class: "btn",
                                "data-testid": "studio-kind-WorldMap-Choropleth",
                                "aria-pressed": if is_choropleth { "true" } else { "false" },
                                onclick: move |_| {
                                    png_data_url.set(None);
                                    let mut next = mapping.read().clone();
                                    next.mode = StudioVisualMode::WorldMapChoropleth;
                                    mapping.set(next);
                                },
                                "WorldMap Choropleth"
                            }
                            button {
                                key: "worldmap-markers",
                                r#type: "button",
                                class: "btn",
                                "data-testid": "studio-kind-WorldMap-Markers",
                                "aria-pressed": if is_markers { "true" } else { "false" },
                                onclick: move |_| {
                                    png_data_url.set(None);
                                    let mut next = mapping.read().clone();
                                    next.mode = StudioVisualMode::WorldMapMarkers;
                                    mapping.set(next);
                                },
                                "WorldMap Markers"
                            }
                        }
                    }

                    // Column mapping selectors
                    if !cur_profiles.is_empty() {
                        div { class: "perf-controls-grid",
                            if is_choropleth {
                                div { class: "perf-control-group",
                                    label {
                                        r#for: "studio-country-col",
                                        class: "perf-control-label",
                                        "Country / ISO Column"
                                    }
                                    select {
                                        id: "studio-country-col",
                                        class: "studio-select",
                                        value: "{cur_mapping.country_col}",
                                        onchange: move |evt: FormEvent| {
                                            if let Ok(idx) = evt.value().parse::<usize>() {
                                                let mut next = mapping.read().clone();
                                                next.country_col = idx;
                                                mapping.set(next);
                                            }
                                        },
                                        for col in &cur_profiles {
                                            option {
                                                key: "{col.index}",
                                                value: "{col.index}",
                                                selected: col.index == cur_mapping.country_col,
                                                "{col.name} ({col.kind.badge()})"
                                            }
                                        }
                                    }
                                }
                                div { class: "perf-control-group",
                                    label {
                                        r#for: "studio-map-value-col",
                                        class: "perf-control-label",
                                        "Metric Value Column"
                                    }
                                    select {
                                        id: "studio-map-value-col",
                                        class: "studio-select",
                                        value: "{cur_mapping.value_col}",
                                        onchange: move |evt: FormEvent| {
                                            if let Ok(idx) = evt.value().parse::<usize>() {
                                                let mut next = mapping.read().clone();
                                                next.value_col = idx;
                                                mapping.set(next);
                                            }
                                        },
                                        for col in &cur_profiles {
                                            option {
                                                key: "{col.index}",
                                                value: "{col.index}",
                                                selected: col.index == cur_mapping.value_col,
                                                "{col.name} ({col.kind.badge()})"
                                            }
                                        }
                                    }
                                }
                            } else if is_markers {
                                {
                                    let marker_fields = [
                                        ("studio-mk-label", "Label", cur_mapping.label_col, 0u8),
                                        ("studio-mk-lat", "Latitude", cur_mapping.lat_col, 1u8),
                                        ("studio-mk-lon", "Longitude", cur_mapping.lon_col, 2u8),
                                        ("studio-mk-val", "Bubble Size Value", cur_mapping.value_col, 3u8),
                                    ];
                                    rsx! {
                                        for (field_id, field_label, selected_idx, slot) in marker_fields {
                                            div { key: "{field_id}", class: "perf-control-group",
                                                label {
                                                    r#for: "{field_id}",
                                                    class: "perf-control-label",
                                                    "{field_label}"
                                                }
                                                select {
                                                    id: "{field_id}",
                                                    class: "studio-select",
                                                    value: "{selected_idx}",
                                                    onchange: move |evt: FormEvent| {
                                                        if let Ok(idx) = evt.value().parse::<usize>() {
                                                            let mut next = mapping.read().clone();
                                                            match slot {
                                                                0 => next.label_col = idx,
                                                                1 => next.lat_col = idx,
                                                                2 => next.lon_col = idx,
                                                                _ => next.value_col = idx,
                                                            }
                                                            mapping.set(next);
                                                        }
                                                    },
                                                    for col in &cur_profiles {
                                                        option {
                                                            key: "{col.index}",
                                                            value: "{col.index}",
                                                            selected: col.index == selected_idx,
                                                            "{col.name}"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                div { class: "perf-control-group",
                                    label {
                                        r#for: "studio-mk-status",
                                        class: "perf-control-label",
                                        "Status Column (optional)"
                                    }
                                    select {
                                        id: "studio-mk-status",
                                        class: "studio-select",
                                        value: cur_mapping.status_col.map_or_else(|| "none".to_string(), |i| i.to_string()),
                                        onchange: move |evt: FormEvent| {
                                            let val = evt.value();
                                            let mut next = mapping.read().clone();
                                            next.status_col = if val == "none" {
                                                None
                                            } else {
                                                val.parse::<usize>().ok()
                                            };
                                            mapping.set(next);
                                        },
                                        option {
                                            value: "none",
                                            selected: cur_mapping.status_col.is_none(),
                                            "None"
                                        }
                                        for col in &cur_profiles {
                                            option {
                                                key: "{col.index}",
                                                value: "{col.index}",
                                                selected: cur_mapping.status_col == Some(col.index),
                                                "{col.name}"
                                            }
                                        }
                                    }
                                }
                            } else {
                                div { class: "perf-control-group",
                                    label {
                                        r#for: "studio-x-col",
                                        class: "perf-control-label",
                                        "X Axis / Label Column"
                                    }
                                    select {
                                        id: "studio-x-col",
                                        class: "studio-select",
                                        value: "{cur_mapping.x_col}",
                                        onchange: move |evt: FormEvent| {
                                            if let Ok(idx) = evt.value().parse::<usize>() {
                                                png_data_url.set(None);
                                                let mut next = mapping.read().clone();
                                                next.x_col = idx;
                                                mapping.set(next);
                                            }
                                        },
                                        for col in &cur_profiles {
                                            option {
                                                key: "{col.index}",
                                                value: "{col.index}",
                                                selected: col.index == cur_mapping.x_col,
                                                "{col.name} ({col.kind.badge()})"
                                            }
                                        }
                                    }
                                }

                                if is_candlestick {
                                    {
                                        let ohlc_fields = [
                                            ("studio-o-col", "Open", cur_mapping.open_col, 0u8),
                                            ("studio-h-col", "High", cur_mapping.high_col, 1u8),
                                            ("studio-l-col", "Low", cur_mapping.low_col, 2u8),
                                            ("studio-c-col", "Close", cur_mapping.close_col, 3u8),
                                        ];
                                        rsx! {
                                            for (field_id, field_label, selected_idx, slot) in ohlc_fields {
                                                div { key: "{field_id}", class: "perf-control-group",
                                                    label {
                                                        r#for: "{field_id}",
                                                        class: "perf-control-label",
                                                        "{field_label}"
                                                    }
                                                    select {
                                                        id: "{field_id}",
                                                        class: "studio-select",
                                                        value: "{selected_idx}",
                                                        onchange: move |evt: FormEvent| {
                                                            if let Ok(idx) = evt.value().parse::<usize>() {
                                                                png_data_url.set(None);
                                                                let mut next = mapping.read().clone();
                                                                match slot {
                                                                    0 => next.open_col = idx,
                                                                    1 => next.high_col = idx,
                                                                    2 => next.low_col = idx,
                                                                    _ => next.close_col = idx,
                                                                }
                                                                mapping.set(next);
                                                            }
                                                        },
                                                        for col in &cur_profiles {
                                                            option {
                                                                key: "{col.index}",
                                                                value: "{col.index}",
                                                                selected: col.index == selected_idx,
                                                                "{col.name}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    div { class: "perf-control-group",
                                        span { class: "perf-control-label", "Y Series Columns (toggle)" }
                                        div { class: "perf-control-options",
                                            {
                                                let has_numeric_y = cur_profiles.iter().any(|c| {
                                                    c.index != cur_mapping.x_col
                                                        && c.kind == ColumnKind::Numeric
                                                });
                                                rsx! {
                                                    for col in cur_profiles.iter().filter(|c| {
                                                        c.index != cur_mapping.x_col
                                                            && (!has_numeric_y
                                                                || c.kind == ColumnKind::Numeric)
                                                    }) {
                                                        {
                                                            let col_idx = col.index;
                                                            let active = cur_mapping.y_cols.contains(&col_idx);
                                                            rsx! {
                                                                button {
                                                                    key: "{col_idx}",
                                                                    r#type: "button",
                                                                    class: "btn",
                                                                    "aria-pressed": if active { "true" } else { "false" },
                                                                    onclick: move |_| {
                                                                        png_data_url.set(None);
                                                                        let mut next = mapping.read().clone();
                                                                        if let Some(pos) = next.y_cols.iter().position(|&i| i == col_idx) {
                                                                            if next.y_cols.len() > 1 {
                                                                                next.y_cols.remove(pos);
                                                                            }
                                                                        } else {
                                                                            next.y_cols.push(col_idx);
                                                                        }
                                                                        mapping.set(next);
                                                                    },
                                                                    "{col.name}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Mode-specific display toggles
                    div { class: "perf-actions-bar",
                        if is_world_map {
                            div { class: "perf-control-group",
                                span { class: "perf-control-label", "Projection" }
                                div { class: "perf-control-options",
                                    for (lbl, proj) in [
                                        ("Flat Map", MapProjection::Flat),
                                        ("3D Globe", MapProjection::Globe),
                                    ] {
                                        button {
                                            key: "{lbl}",
                                            r#type: "button",
                                            class: "btn",
                                            "aria-pressed": if cur_projection == proj { "true" } else { "false" },
                                            onclick: move |_| map_projection.set(proj),
                                            "{lbl}"
                                        }
                                    }
                                }
                            }

                            if is_choropleth {
                                div { class: "perf-control-group",
                                    span { class: "perf-control-label", "Choropleth Scale" }
                                    div { class: "perf-control-options",
                                        for scale_opt in [
                                            ChoroplethScale::Linear,
                                            ChoroplethScale::Log,
                                            ChoroplethScale::Quantile,
                                        ] {
                                            button {
                                                key: "{scale_opt.as_str()}",
                                                r#type: "button",
                                                class: "btn",
                                                "aria-pressed": if cur_scale == scale_opt { "true" } else { "false" },
                                                onclick: move |_| choropleth_scale.set(scale_opt),
                                                "{scale_opt.label()}"
                                            }
                                        }
                                    }
                                }
                            }

                            div { class: "perf-control-group",
                                span { class: "perf-control-label", "Options" }
                                div { class: "perf-control-options",
                                    button {
                                        r#type: "button",
                                        class: "btn",
                                        "aria-pressed": if cur_country_labels { "true" } else { "false" },
                                        onclick: move |_| show_country_labels.set(!cur_country_labels),
                                        "Country Labels"
                                    }
                                    button {
                                        r#type: "button",
                                        class: "btn",
                                        onclick: move |_| {
                                            if let Ok(ref table) = *parsed.read() {
                                                let prof = profile_columns(table);
                                                mapping.set(suggest_mapping(table, &prof));
                                            }
                                        },
                                        "Auto-Map"
                                    }
                                }
                            }
                        } else {
                            div { class: "perf-control-group",
                                span { class: "perf-control-label", "Renderer" }
                                div { class: "perf-control-options",
                                    for (lbl, mode) in [
                                        ("Auto", RendererMode::Auto),
                                        ("SVG", RendererMode::Svg),
                                        ("Canvas2D", RendererMode::Canvas),
                                    ] {
                                        button {
                                            key: "{lbl}",
                                            r#type: "button",
                                            class: "btn",
                                            "aria-pressed": if cur_renderer == mode { "true" } else { "false" },
                                            onclick: move |_| renderer.set(mode),
                                            "{lbl}"
                                        }
                                    }
                                }
                            }

                            if is_line_like {
                                div { class: "perf-control-group",
                                    span { class: "perf-control-label", "Curve" }
                                    div { class: "perf-control-options",
                                        for (lbl, c) in [
                                            ("Monotone", CurveKind::Monotone),
                                            ("Linear", CurveKind::Linear),
                                            ("Step", CurveKind::Step),
                                        ] {
                                            button {
                                                key: "{lbl}",
                                                r#type: "button",
                                                class: "btn",
                                                "aria-pressed": if cur_curve == c { "true" } else { "false" },
                                                onclick: move |_| {
                                                    png_data_url.set(None);
                                                    curve.set(c);
                                                },
                                                "{lbl}"
                                            }
                                        }
                                    }
                                }
                            }

                            div { class: "perf-control-group",
                                span { class: "perf-control-label", "Options" }
                                div { class: "perf-control-options",
                                    button {
                                        r#type: "button",
                                        class: "btn",
                                        "aria-pressed": if cur_brush { "true" } else { "false" },
                                        onclick: move |_| brush_enabled.set(!cur_brush),
                                        "Brush Zoom"
                                    }
                                    button {
                                        r#type: "button",
                                        class: "btn",
                                        "aria-pressed": if cur_show_values { "true" } else { "false" },
                                        onclick: move |_| {
                                            png_data_url.set(None);
                                            show_values.set(!cur_show_values);
                                        },
                                        "Value Labels"
                                    }
                                    button {
                                        r#type: "button",
                                        class: "btn",
                                        onclick: move |_| {
                                            if let Ok(ref table) = *parsed.read() {
                                                let prof = profile_columns(table);
                                                mapping.set(suggest_mapping(table, &prof));
                                                png_data_url.set(None);
                                            }
                                        },
                                        "Auto-Map"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 3. Live Visualization Stage + Export Toolbar
            section { id: "studio-chart", class: "dx-doc-section",
                h2 { class: "dx-h2", "3. Live Visual & Export" }
                div { class: "studio-stage", "data-testid": "studio-chart-stage",
                    if is_choropleth {
                        world_map::Root {
                            projection: Some(map_projection),
                            country_values: cur_built.country_values.clone(),
                            choropleth_scale: cur_scale,
                            show_country_labels: cur_country_labels,
                            world_map::Controls {}
                            div { class: "wm-canvas-stage",
                                world_map::Canvas {}
                                world_map::CountryCard {
                                    placement: InspectorPlacement::TopRight,
                                }
                                world_map::Tooltip { mode: TooltipMode::Cursor }
                            }
                            world_map::Legend {}
                        }
                    } else if is_markers {
                        world_map::Root {
                            projection: Some(map_projection),
                            markers: cur_built.markers.clone(),
                            show_country_labels: cur_country_labels,
                            world_map::Controls {}
                            div { class: "wm-canvas-stage",
                                world_map::Canvas {}
                                world_map::Tooltip { mode: TooltipMode::Cursor }
                            }
                        }
                    } else {
                        chart::Root {
                            kind: cur_mapping.kind,
                            renderer: cur_renderer,
                            curve: cur_curve,
                            candle_style: cur_mapping.candle_style,
                            series: cur_built.series.clone(),
                            candles: cur_built.candles.clone(),
                            waterfall_totals: cur_built.waterfall_totals.clone(),
                            brush_enabled: cur_brush,
                            show_values: cur_show_values,
                            chart::Header {
                                chart::Title {
                                    description: Some(format!(
                                        "{} · {} renderer",
                                        cur_mapping.kind.as_str(),
                                        match cur_renderer {
                                            RendererMode::Auto => "Auto",
                                            RendererMode::Svg => "SVG",
                                            RendererMode::Canvas => "Canvas2D",
                                            _ => "Auto",
                                        }
                                    )),
                                    "{cur_title}"
                                }
                                if !is_candlestick {
                                    chart::Legend {}
                                }
                            }
                            chart::Canvas {}
                            chart::Tooltip {}
                        }
                    }
                }

                div { class: "toolbar studio-export-bar",
                    if !is_world_map {
                        a {
                            class: "btn",
                            href: "{svg_download_url}",
                            download: "adoreka-studio-chart.svg",
                            "data-testid": "studio-download-svg",
                            "Download SVG"
                        }
                    }
                    a {
                        class: "btn",
                        href: "{csv_download_url}",
                        download: "adoreka-studio-data.csv",
                        "data-testid": "studio-download-csv",
                        "Download CSV"
                    }
                    if !is_world_map {
                        button {
                            r#type: "button",
                            class: "btn",
                            "data-testid": "studio-generate-png",
                            onclick: move |_| {
                                let sc = export_scene.read();
                                png_data_url.set(export_scene_to_png_data_url(&sc, 2.0));
                            },
                            "Generate 2x PNG"
                        }
                        if let Some(ref url) = cur_png {
                            a {
                                class: "btn btn--primary",
                                href: "{url}",
                                download: "adoreka-studio-chart.png",
                                "data-testid": "studio-download-png",
                                "Download PNG"
                            }
                        }
                    }
                }
            }

            // 4. Data Preview & Generated Rust rsx!
            section { id: "studio-preview", class: "dx-doc-section",
                h2 { class: "dx-h2", "4. Data Preview & Generated Rust rsx!" }
                if let Ok(ref table) = cur_parsed {
                    div { class: "studio-table-wrap",
                        table { class: "studio-table", "data-testid": "studio-preview-table",
                            caption { class: "studio-table-caption",
                                "Showing first {table.row_count().min(10)} of {table.row_count()} rows"
                            }
                            thead {
                                tr {
                                    for header in &table.headers {
                                        th { scope: "col", "{header}" }
                                    }
                                }
                            }
                            tbody {
                                for (r_idx, row) in table.rows.iter().take(10).enumerate() {
                                    tr { key: "{r_idx}",
                                        for (c_idx, cell) in row.iter().enumerate() {
                                            td { key: "{c_idx}", "{cell}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                h3 { class: "dx-h3", "Generated Dioxus 0.8 Component" }
                pre { class: "code-block", "data-testid": "studio-rsx-output",
                    code { "{rsx_snippet}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encodes_svg_data_url_safely() {
        let url = make_data_url("image/svg+xml", "<svg id=\"a\">#1</svg>");
        assert!(url.starts_with("data:image/svg+xml;charset=utf-8,"));
        assert!(!url.contains('#'));
        assert!(!url.contains('<'));
        assert!(!url.contains('"'));
    }
}
