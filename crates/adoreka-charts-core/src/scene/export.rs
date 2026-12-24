//! Standalone pure-Rust SVG and RFC-4180 CSV export for any compiled [`SceneIr`].
//! Works identically on Web, Desktop, CLI, and SSR with zero DOM dependency.

use std::fmt::Write as _;

use crate::math::push_f64_2;

use super::ir::{Paint, SceneIr, SceneOp, TextKind};

#[inline]
fn push_xml_escaped(out: &mut String, input: &str) {
    let bytes = input.as_bytes();
    let mut last = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let esc = match b {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            b'\'' => "&apos;",
            // Strip illegal XML 1.0 C0 control characters (keep tab, LF, CR).
            0x00..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f => "",
            _ => continue,
        };
        if last < i {
            out.push_str(&input[last..i]);
        }
        out.push_str(esc);
        last = i + 1;
    }
    if last < bytes.len() {
        out.push_str(&input[last..]);
    }
}

/// Escapes a CSV cell per RFC-4180 and neutralizes spreadsheet formula injection (OWASP)
/// by prefixing a leading `'` on string cells beginning with `=`, `@`, `\t`, `\r`, `\n`, or
/// non-finite-numeric `+`/`-` (including after leading whitespace). Pure finite numeric labels
/// such as `"-42.5"` or `"+10"` are preserved unmodified.
#[inline]
fn push_csv_escaped(out: &mut String, input: &str) {
    let trimmed = input.trim_start();
    let first_raw = input.as_bytes().first().copied();
    let first_trim = trimmed.as_bytes().first().copied();
    let needs_formula_guard = matches!(first_raw, Some(b'=' | b'@' | b'\t' | b'\r' | b'\n'))
        || matches!(first_trim, Some(b'=' | b'@'))
        || (matches!(first_raw, Some(b'+' | b'-'))
            && !input.trim().parse::<f64>().ok().is_some_and(f64::is_finite))
        || (matches!(first_trim, Some(b'+' | b'-'))
            && !trimmed.parse::<f64>().ok().is_some_and(f64::is_finite));

    let needs_quote = needs_formula_guard || input.contains([',', '"', '\n', '\r']);
    if needs_quote {
        out.push('"');
        if needs_formula_guard {
            out.push('\'');
        }
        let mut last = 0;
        for (i, b) in input.bytes().enumerate() {
            if b == b'"' {
                out.push_str(&input[last..i]);
                out.push_str("\"\"");
                last = i + 1;
            }
        }
        out.push_str(&input[last..]);
        out.push('"');
    } else {
        out.push_str(input);
    }
}

#[inline]
fn push_prefixed_paint(out: &mut String, paint: &Paint, id_prefix: &str) {
    match paint {
        Paint::Gradient(id) => {
            out.push_str("url(#");
            push_xml_escaped(out, id_prefix);
            out.push('-');
            push_xml_escaped(out, id);
            out.push(')');
        }
        Paint::Color(c) => push_xml_escaped(out, c),
        other => push_xml_escaped(out, other.as_svg().as_ref()),
    }
}

/// Serializes a compiled [`SceneIr`] into a standalone XML SVG string using `"dx"` as the ID
/// prefix for clip-paths and gradients.
#[must_use]
pub fn to_svg_string(scene: &SceneIr) -> String {
    to_svg_string_with_prefix(scene, "dx")
}

/// Serializes a compiled [`SceneIr`] into a standalone XML SVG string, scoping `<clipPath>` and
/// `<linearGradient>` IDs with `id_prefix` so multiple inline SVGs never collide in one DOM.
/// Streams directly into a single output buffer with fixed-point `f64` formatting.
#[must_use]
pub fn to_svg_string_with_prefix(scene: &SceneIr, id_prefix: &str) -> String {
    let width = if scene.width.is_finite() {
        scene.width.max(0.0)
    } else {
        0.0
    };
    let height = if scene.height.is_finite() {
        scene.height.max(0.0)
    } else {
        0.0
    };

    let mut out = String::with_capacity(scene.ops.len() * 96 + 256);
    out.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 ");
    push_f64_2(&mut out, width);
    out.push(' ');
    push_f64_2(&mut out, height);
    out.push_str("\" width=\"");
    push_f64_2(&mut out, width);
    out.push_str("\" height=\"");
    push_f64_2(&mut out, height);
    out.push_str("\">");

    let plot_box_valid = scene.plot_box.x.is_finite()
        && scene.plot_box.y.is_finite()
        && scene.plot_box.w.is_finite()
        && scene.plot_box.h.is_finite();
    let emit_clip = scene.clip_marks && plot_box_valid;

    if !scene.gradients.is_empty() || emit_clip {
        out.push_str("<defs>");
        if emit_clip {
            out.push_str("<clipPath id=\"");
            push_xml_escaped(&mut out, id_prefix);
            out.push_str("-plot-clip\"><rect x=\"");
            push_f64_2(&mut out, scene.plot_box.x);
            out.push_str("\" y=\"");
            push_f64_2(&mut out, scene.plot_box.y);
            out.push_str("\" width=\"");
            push_f64_2(&mut out, scene.plot_box.w.max(0.0));
            out.push_str("\" height=\"");
            push_f64_2(&mut out, scene.plot_box.h.max(0.0));
            out.push_str("\"/></clipPath>");
        }
        for g in &scene.gradients {
            let top_op = if g.top_opacity.is_finite() {
                g.top_opacity
            } else {
                0.0
            };
            let bot_op = if g.bot_opacity.is_finite() {
                g.bot_opacity
            } else {
                0.0
            };
            out.push_str("<linearGradient id=\"");
            push_xml_escaped(&mut out, id_prefix);
            out.push('-');
            push_xml_escaped(&mut out, &g.id);
            out.push_str(
                "\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0%\" stop-color=\"",
            );
            push_xml_escaped(&mut out, &g.color);
            out.push_str("\" stop-opacity=\"");
            push_f64_2(&mut out, top_op);
            out.push_str("\"/><stop offset=\"100%\" stop-color=\"");
            push_xml_escaped(&mut out, &g.color);
            out.push_str("\" stop-opacity=\"");
            push_f64_2(&mut out, bot_op);
            out.push_str("\"/></linearGradient>");
        }
        out.push_str("</defs>");
    }

    let push_clip = |buf: &mut String, active: bool| {
        if active {
            buf.push_str(" clip-path=\"url(#");
            push_xml_escaped(buf, id_prefix);
            buf.push_str("-plot-clip)\"");
        }
    };

    for op in &scene.ops {
        let clipped = emit_clip && op.is_clipped_mark();
        match op {
            SceneOp::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
                dashed,
            } => {
                if !x1.is_finite()
                    || !y1.is_finite()
                    || !x2.is_finite()
                    || !y2.is_finite()
                    || !stroke_width.is_finite()
                {
                    continue;
                }
                out.push_str("<line x1=\"");
                push_f64_2(&mut out, *x1);
                out.push_str("\" y1=\"");
                push_f64_2(&mut out, *y1);
                out.push_str("\" x2=\"");
                push_f64_2(&mut out, *x2);
                out.push_str("\" y2=\"");
                push_f64_2(&mut out, *y2);
                out.push_str("\" stroke=\"");
                push_prefixed_paint(&mut out, stroke, id_prefix);
                out.push_str("\" stroke-opacity=\"");
                out.push_str(stroke.stroke_opacity());
                out.push_str("\" stroke-width=\"");
                push_f64_2(&mut out, *stroke_width);
                out.push('"');
                if *dashed {
                    out.push_str(" stroke-dasharray=\"3 3\"");
                }
                push_clip(&mut out, clipped);
                out.push_str("/>");
            }
            SceneOp::Path {
                d,
                fill,
                fill_opacity,
                stroke,
                stroke_width,
            } => {
                if d.is_empty() || !fill_opacity.is_finite() || !stroke_width.is_finite() {
                    continue;
                }
                out.push_str("<path d=\"");
                push_xml_escaped(&mut out, d);
                out.push_str("\" fill=\"");
                push_prefixed_paint(&mut out, fill, id_prefix);
                out.push_str("\" fill-opacity=\"");
                push_f64_2(&mut out, *fill_opacity);
                out.push_str("\" stroke=\"");
                push_prefixed_paint(&mut out, stroke, id_prefix);
                out.push('"');
                let op_s = stroke.stroke_opacity();
                if op_s != "1" {
                    out.push_str(" stroke-opacity=\"");
                    out.push_str(op_s);
                    out.push('"');
                }
                out.push_str(" stroke-width=\"");
                push_f64_2(&mut out, *stroke_width);
                out.push('"');
                push_clip(&mut out, clipped);
                out.push_str("/>");
            }
            SceneOp::Circle {
                cx,
                cy,
                r,
                fill,
                fill_opacity,
                stroke,
                stroke_width,
            } => {
                if !cx.is_finite()
                    || !cy.is_finite()
                    || !r.is_finite()
                    || !fill_opacity.is_finite()
                    || !stroke_width.is_finite()
                {
                    continue;
                }
                out.push_str("<circle cx=\"");
                push_f64_2(&mut out, *cx);
                out.push_str("\" cy=\"");
                push_f64_2(&mut out, *cy);
                out.push_str("\" r=\"");
                push_f64_2(&mut out, *r);
                out.push_str("\" fill=\"");
                push_prefixed_paint(&mut out, fill, id_prefix);
                out.push_str("\" fill-opacity=\"");
                push_f64_2(&mut out, *fill_opacity);
                out.push_str("\" stroke=\"");
                push_prefixed_paint(&mut out, stroke, id_prefix);
                out.push('"');
                let op_s = stroke.stroke_opacity();
                if op_s != "1" {
                    out.push_str(" stroke-opacity=\"");
                    out.push_str(op_s);
                    out.push('"');
                }
                out.push_str(" stroke-width=\"");
                push_f64_2(&mut out, *stroke_width);
                out.push('"');
                push_clip(&mut out, clipped);
                out.push_str("/>");
            }
            SceneOp::Text {
                x,
                y,
                text,
                align,
                kind,
            } => {
                if !x.is_finite() || !y.is_finite() {
                    continue;
                }
                let (opacity, size, weight) = match kind {
                    TextKind::Axis => ("0.68", "10.5", "500"),
                    TextKind::Value => ("0.92", "11", "600"),
                    TextKind::Kpi => ("1.0", "24", "700"),
                };
                out.push_str("<text x=\"");
                push_f64_2(&mut out, *x);
                out.push_str("\" y=\"");
                push_f64_2(&mut out, *y);
                out.push_str("\" text-anchor=\"");
                out.push_str(align.svg_anchor());
                out.push_str("\" fill=\"currentColor\" fill-opacity=\"");
                out.push_str(opacity);
                out.push_str("\" font-size=\"");
                out.push_str(size);
                out.push_str("\" font-weight=\"");
                out.push_str(weight);
                out.push_str("\">");
                push_xml_escaped(&mut out, text);
                out.push_str("</text>");
            }
        }
    }

    out.push_str("</svg>");
    out
}

/// Exports the compiled [`SceneIr`]'s data buckets into an RFC-4180 CSV string.
///
/// String headers and category labels are guarded against spreadsheet formula injection
/// (OWASP CWE-1236) by prefixing `'` before leading `=`, `@`, `\t`, `\r`, or non-numeric
/// `+`/`-` (including after leading whitespace). Numeric value cells are emitted unquoted.
#[must_use]
pub fn to_csv_string(scene: &SceneIr) -> String {
    let Some(first) = scene.hit_buckets.first() else {
        return String::new();
    };
    let mut out = String::with_capacity(scene.hit_buckets.len() * 48);
    out.push_str("Category");
    let has_per_bucket_names =
        first.rows.len() == 1
            && scene.hit_buckets.iter().all(|b| b.rows.len() <= 1)
            && scene.hit_buckets.iter().skip(1).any(|b| {
                b.rows.first().map(|r| r.name.as_ref()) != Some(first.rows[0].name.as_ref())
            });
    if has_per_bucket_names {
        out.push_str(",Value\n");
        for b in &scene.hit_buckets {
            push_csv_escaped(&mut out, &b.label);
            out.push(',');
            if let Some(r) = b.rows.first()
                && r.raw.is_finite()
            {
                let _ = write!(out, "{}", r.raw);
            }
            out.push('\n');
        }
    } else {
        let mut columns: Vec<&str> = Vec::new();
        let mut col_index: std::collections::HashMap<&str, usize> =
            std::collections::HashMap::new();
        for b in &scene.hit_buckets {
            for r in &b.rows {
                let name = r.name.as_ref();
                col_index.entry(name).or_insert_with(|| {
                    let idx = columns.len();
                    columns.push(name);
                    idx
                });
            }
        }
        for col in &columns {
            out.push(',');
            push_csv_escaped(&mut out, col);
        }
        out.push('\n');
        let mut row_vals: Vec<Option<f64>> = vec![None; columns.len()];
        for b in &scene.hit_buckets {
            push_csv_escaped(&mut out, &b.label);
            row_vals.fill(None);
            for r in &b.rows {
                if let Some(&idx) = col_index.get(r.name.as_ref())
                    && row_vals[idx].is_none()
                    && r.raw.is_finite()
                {
                    row_vals[idx] = Some(r.raw);
                }
            }
            for val in &row_vals {
                out.push(',');
                if let Some(v) = val {
                    let _ = write!(out, "{v}");
                }
            }
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::data::YAxisSide;
    use crate::scene::ir::{
        HitBucket, HitMode, LinearGradientDef, PlotBox, SceneStats, TextAlign, TooltipRow,
    };

    use super::*;

    fn fixture_scene() -> SceneIr {
        SceneIr {
            width: 400.0,
            height: 200.0,
            plot_box: PlotBox {
                x: 40.0,
                y: 20.0,
                w: 320.0,
                h: 150.0,
            },
            gradients: vec![LinearGradientDef {
                id: "area-0".to_string(),
                color: "#6366f1".to_string(),
                top_opacity: 0.35,
                bot_opacity: 0.0,
            }],
            ops: vec![
                SceneOp::Path {
                    d: "M40 170 L360 20 L360 170 Z".to_string(),
                    fill: Paint::gradient("area-0"),
                    fill_opacity: 1.0,
                    stroke: Paint::Grid,
                    stroke_width: 1.0,
                },
                SceneOp::Path {
                    d: String::new(),
                    fill: Paint::None,
                    fill_opacity: 1.0,
                    stroke: Paint::color("#ff0000"),
                    stroke_width: 2.0,
                },
                SceneOp::Circle {
                    cx: 120.0,
                    cy: 80.0,
                    r: 4.0,
                    fill: Paint::color("#22c55e"),
                    fill_opacity: 0.9,
                    stroke: Paint::GridStrong,
                    stroke_width: 1.5,
                },
                SceneOp::Line {
                    x1: f64::NAN,
                    y1: 0.0,
                    x2: 100.0,
                    y2: 100.0,
                    stroke: Paint::Grid,
                    stroke_width: 1.0,
                    dashed: false,
                },
                SceneOp::Text {
                    x: 200.0,
                    y: 190.0,
                    text: "Q2 & Q3 <peak>".to_string(),
                    align: TextAlign::Middle,
                    kind: TextKind::Axis,
                },
            ],
            hit_buckets: vec![
                HitBucket {
                    index: 0,
                    label: "Q1".to_string(),
                    x: Some(40.0),
                    y: None,
                    in_r: None,
                    out_r: None,
                    start_deg: None,
                    end_deg: None,
                    primary_value: None,
                    rows: vec![
                        TooltipRow {
                            name: Arc::from("Revenue, USD"),
                            color: Arc::from("#6366f1"),
                            raw: 120.0,
                            value: None,
                            px: None,
                            py: None,
                            y_axis: YAxisSide::Left,
                        },
                        TooltipRow {
                            name: Arc::from("Costs"),
                            color: Arc::from("#38bdf8"),
                            raw: 80.0,
                            value: None,
                            px: None,
                            py: None,
                            y_axis: YAxisSide::Left,
                        },
                    ],
                },
                HitBucket {
                    index: 1,
                    label: "Q2 & Q3".to_string(),
                    x: Some(360.0),
                    y: None,
                    in_r: None,
                    out_r: None,
                    start_deg: None,
                    end_deg: None,
                    primary_value: None,
                    rows: vec![
                        TooltipRow {
                            name: Arc::from("Revenue, USD"),
                            color: Arc::from("#6366f1"),
                            raw: 240.0,
                            value: None,
                            px: None,
                            py: None,
                            y_axis: YAxisSide::Left,
                        },
                        TooltipRow {
                            name: Arc::from("Costs"),
                            color: Arc::from("#38bdf8"),
                            raw: f64::NAN,
                            value: None,
                            px: None,
                            py: None,
                            y_axis: YAxisSide::Left,
                        },
                    ],
                },
            ],
            hit_mode: HitMode::CartesianX,
            stats: SceneStats::default(),
            formatter: None,
            y2_formatter: None,
            x_scale: None,
            y_scale: None,
            y2_scale: None,
            clip_marks: true,
            warnings: Vec::new(),
        }
        .finalize_stats()
    }

    #[test]
    fn svg_export_prefixes_ids_emits_stroke_opacity_and_escapes_xml() {
        let scene = fixture_scene();

        let default_svg = to_svg_string(&scene);
        assert!(default_svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(default_svg.ends_with("</svg>"));
        assert!(default_svg.contains("<clipPath id=\"dx-plot-clip\">"));
        assert!(default_svg.contains("<linearGradient id=\"dx-area-0\""));
        assert!(default_svg.contains("fill=\"url(#dx-area-0)\""));
        assert!(default_svg.contains("clip-path=\"url(#dx-plot-clip)\""));
        assert!(default_svg.contains("stroke-opacity=\"0.14\""));
        assert!(default_svg.contains("stroke-opacity=\"0.26\""));
        assert!(default_svg.contains("Q2 &amp; Q3 &lt;peak&gt;"));
        assert!(!default_svg.contains("d=\"\""));
        assert!(!default_svg.contains("NaN"));

        let custom_svg = to_svg_string_with_prefix(&scene, "chartA");
        assert!(custom_svg.contains("<clipPath id=\"chartA-plot-clip\">"));
        assert!(custom_svg.contains("<linearGradient id=\"chartA-area-0\""));
        assert!(custom_svg.contains("fill=\"url(#chartA-area-0)\""));
        assert!(custom_svg.contains("clip-path=\"url(#chartA-plot-clip)\""));
        assert!(!custom_svg.contains("dx-plot-clip"));
    }

    #[test]
    fn csv_export_escapes_rfc4180_and_omits_non_finite() {
        let scene = fixture_scene();
        let csv = to_csv_string(&scene);
        assert_eq!(
            csv,
            "Category,\"Revenue, USD\",Costs\nQ1,120,80\nQ2 & Q3,240,\n"
        );
    }

    #[test]
    fn csv_export_neutralizes_formula_injection_while_keeping_negative_numbers() {
        let mut scene = fixture_scene();
        scene.hit_buckets[0].rows[0].name = Arc::from("=HYPERLINK(\"http://x\")");
        scene.hit_buckets.push(HitBucket {
            index: 2,
            label: "=SUM(A1:A2)".to_string(),
            x: None,
            y: None,
            in_r: None,
            out_r: None,
            start_deg: None,
            end_deg: None,
            primary_value: None,
            rows: scene.hit_buckets[0].rows.clone(),
        });
        for lbl in [
            "+cmd|'/C calc'!A0",
            "-2+3",
            "@SUM(1)",
            "\t=1",
            " =2",
            "-42.5",
            "+10",
        ] {
            let idx = scene.hit_buckets.len();
            scene.hit_buckets.push(HitBucket {
                index: idx,
                label: lbl.to_string(),
                x: None,
                y: None,
                in_r: None,
                out_r: None,
                start_deg: None,
                end_deg: None,
                primary_value: None,
                rows: vec![],
            });
        }
        let csv = to_csv_string(&scene);
        assert!(csv.contains("\"'=HYPERLINK(\"\"http://x\"\")\""));
        assert!(csv.contains("\"'=SUM(A1:A2)\""));
        assert!(csv.contains("\"'+cmd|'/C calc'!A0\""));
        assert!(csv.contains("\"'-2+3\""));
        assert!(csv.contains("\"'@SUM(1)\""));
        assert!(csv.contains("\"'\t=1\""));
        assert!(csv.contains("\"' =2\""));
        assert!(csv.contains("\n-42.5,,,\n"));
        assert!(csv.contains("\n+10,,,\n"));
    }
}
