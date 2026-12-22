//! Standalone pure-Rust SVG and RFC-4180 CSV export for any compiled [`SceneIr`].
//! Works identically on Web, Desktop, CLI, and SSR with zero DOM dependency.

use std::fmt::Write as _;

use super::ir::{Paint, SceneIr, SceneOp, TextKind};

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_csv_field(input: &str) -> String {
    if input.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", input.replace('"', "\"\""))
    } else {
        input.to_string()
    }
}

#[inline]
fn resolve_prefixed_paint(paint: &Paint, id_prefix: &str) -> String {
    match paint {
        Paint::Gradient(id) => format!("url(#{id_prefix}-{id})"),
        other => other.as_svg().into_owned(),
    }
}

/// Serializes a compiled [`SceneIr`] into a standalone XML SVG string using `"dx"` as the ID
/// prefix for clip-paths and gradients.
pub fn to_svg_string(scene: &SceneIr) -> String {
    to_svg_string_with_prefix(scene, "dx")
}

/// Serializes a compiled [`SceneIr`] into a standalone XML SVG string, scoping `<clipPath>` and
/// `<linearGradient>` IDs with `id_prefix` so multiple inline SVGs never collide in one DOM.
pub fn to_svg_string_with_prefix(scene: &SceneIr, id_prefix: &str) -> String {
    let safe_prefix = escape_xml(id_prefix);
    let clip_id = format!("{safe_prefix}-plot-clip");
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
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\">"
    );

    let plot_box_valid = scene.plot_box.x.is_finite()
        && scene.plot_box.y.is_finite()
        && scene.plot_box.w.is_finite()
        && scene.plot_box.h.is_finite();
    let emit_clip = scene.clip_marks && plot_box_valid;

    if !scene.gradients.is_empty() || emit_clip {
        out.push_str("<defs>");
        if emit_clip {
            let _ = write!(
                out,
                "<clipPath id=\"{clip_id}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>",
                scene.plot_box.x,
                scene.plot_box.y,
                scene.plot_box.w.max(0.0),
                scene.plot_box.h.max(0.0)
            );
        }
        for g in &scene.gradients {
            let gid = format!("{safe_prefix}-{}", escape_xml(&g.id));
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
            let col = escape_xml(&g.color);
            let _ = write!(
                out,
                "<linearGradient id=\"{gid}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0%\" stop-color=\"{col}\" stop-opacity=\"{top_op}\"/><stop offset=\"100%\" stop-color=\"{col}\" stop-opacity=\"{bot_op}\"/></linearGradient>"
            );
        }
        out.push_str("</defs>");
    }

    let clip_attr_val = format!(" clip-path=\"url(#{clip_id})\"");

    for op in &scene.ops {
        let clip_attr = if emit_clip && op.is_clipped_mark() {
            clip_attr_val.as_str()
        } else {
            ""
        };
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
                let dash = if *dashed {
                    " stroke-dasharray=\"3 3\""
                } else {
                    ""
                };
                let stroke_val = escape_xml(&resolve_prefixed_paint(stroke, id_prefix));
                let _ = write!(
                    out,
                    "<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" stroke=\"{stroke_val}\" stroke-opacity=\"{}\" stroke-width=\"{stroke_width}\"{dash}{clip_attr}/>",
                    stroke.stroke_opacity()
                );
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
                let fill_val = escape_xml(&resolve_prefixed_paint(fill, id_prefix));
                let stroke_val = escape_xml(&resolve_prefixed_paint(stroke, id_prefix));
                let stroke_op_attr = match stroke.stroke_opacity() {
                    "1" => String::new(),
                    op_s => format!(" stroke-opacity=\"{op_s}\""),
                };
                let _ = write!(
                    out,
                    "<path d=\"{}\" fill=\"{fill_val}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke_val}\"{stroke_op_attr} stroke-width=\"{stroke_width}\"{clip_attr}/>",
                    escape_xml(d)
                );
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
                let fill_val = escape_xml(&resolve_prefixed_paint(fill, id_prefix));
                let stroke_val = escape_xml(&resolve_prefixed_paint(stroke, id_prefix));
                let stroke_op_attr = match stroke.stroke_opacity() {
                    "1" => String::new(),
                    op_s => format!(" stroke-opacity=\"{op_s}\""),
                };
                let _ = write!(
                    out,
                    "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{fill_val}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke_val}\"{stroke_op_attr} stroke-width=\"{stroke_width}\"{clip_attr}/>"
                );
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
                let _ = write!(
                    out,
                    "<text x=\"{x}\" y=\"{y}\" text-anchor=\"{}\" fill=\"currentColor\" fill-opacity=\"{opacity}\" font-size=\"{size}\" font-weight=\"{weight}\">{}</text>",
                    align.svg_anchor(),
                    escape_xml(text)
                );
            }
        }
    }

    out.push_str("</svg>");
    out
}

/// Exports the compiled [`SceneIr`]'s data buckets into an RFC-4180 CSV string.
pub fn to_csv_string(scene: &SceneIr) -> String {
    let Some(first) = scene.hit_buckets.first() else {
        return String::new();
    };
    let mut out = String::with_capacity(scene.hit_buckets.len() * 48);
    out.push_str("Category");
    let has_per_bucket_names =
        first.rows.len() == 1
            && scene.hit_buckets.iter().skip(1).any(|b| {
                b.rows.first().map(|r| r.name.as_ref()) != Some(first.rows[0].name.as_ref())
            });
    if has_per_bucket_names {
        out.push_str(",Value");
    } else {
        for r in &first.rows {
            out.push(',');
            out.push_str(&escape_csv_field(&r.name));
        }
    }
    out.push('\n');

    for b in &scene.hit_buckets {
        out.push_str(&escape_csv_field(&b.label));
        for r in &b.rows {
            out.push(',');
            if r.raw.is_finite() {
                let _ = write!(out, "{}", r.raw);
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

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
                    fill: Paint::Gradient("area-0".to_string()),
                    fill_opacity: 1.0,
                    stroke: Paint::Grid,
                    stroke_width: 1.0,
                },
                SceneOp::Path {
                    d: String::new(),
                    fill: Paint::None,
                    fill_opacity: 1.0,
                    stroke: Paint::Color("#ff0000".to_string()),
                    stroke_width: 2.0,
                },
                SceneOp::Circle {
                    cx: 120.0,
                    cy: 80.0,
                    r: 4.0,
                    fill: Paint::Color("#22c55e".to_string()),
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
                        },
                        TooltipRow {
                            name: Arc::from("Costs"),
                            color: Arc::from("#38bdf8"),
                            raw: 80.0,
                            value: None,
                            px: None,
                            py: None,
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
                        },
                        TooltipRow {
                            name: Arc::from("Costs"),
                            color: Arc::from("#38bdf8"),
                            raw: f64::NAN,
                            value: None,
                            px: None,
                            py: None,
                        },
                    ],
                },
            ],
            hit_mode: HitMode::CartesianX,
            stats: SceneStats::default(),
            formatter: None,
            clip_marks: true,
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
}
