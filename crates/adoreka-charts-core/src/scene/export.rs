//! Standalone pure-Rust SVG and RFC-4180 CSV export for any compiled [`SceneIr`].
//! Works identically on Web, Desktop, CLI, and SSR with zero DOM dependency.

use std::fmt::Write as _;

use super::{SceneIr, SceneOp, TextKind};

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

/// Serializes a compiled [`SceneIr`] into a standalone XML SVG string suitable for file
/// downloads, server-side rendering, PDF embedding, or visual snapshot testing.
pub fn to_svg_string(scene: &SceneIr) -> String {
    let mut out = String::with_capacity(scene.ops.len() * 96 + 256);
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">",
        scene.width, scene.height, scene.width, scene.height
    );

    if !scene.gradients.is_empty() || scene.clip_marks {
        out.push_str("<defs>");
        if scene.clip_marks {
            let _ = write!(
                out,
                "<clipPath id=\"dx-plot-clip\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>",
                scene.plot_box.x, scene.plot_box.y, scene.plot_box.w, scene.plot_box.h
            );
        }
        for g in &scene.gradients {
            let _ = write!(
                out,
                "<linearGradient id=\"{}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0%\" stop-color=\"{}\" stop-opacity=\"{}\"/><stop offset=\"100%\" stop-color=\"{}\" stop-opacity=\"{}\"/></linearGradient>",
                escape_xml(&g.id),
                escape_xml(&g.color),
                g.top_opacity,
                escape_xml(&g.color),
                g.bot_opacity
            );
        }
        out.push_str("</defs>");
    }

    for op in &scene.ops {
        let clip_attr = if scene.clip_marks && op.is_clipped_mark() {
            " clip-path=\"url(#dx-plot-clip)\""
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
                let dash = if *dashed {
                    " stroke-dasharray=\"3 3\""
                } else {
                    ""
                };
                let _ = write!(
                    out,
                    "<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"{stroke_width}\"{dash}{clip_attr}/>",
                    escape_xml(&stroke.as_svg()),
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
                let _ = write!(
                    out,
                    "<path d=\"{}\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{}\" stroke-width=\"{stroke_width}\"{clip_attr}/>",
                    escape_xml(d),
                    escape_xml(&fill.as_svg()),
                    escape_xml(&stroke.as_svg())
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
                let _ = write!(
                    out,
                    "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{}\" stroke-width=\"{stroke_width}\"{clip_attr}/>",
                    escape_xml(&fill.as_svg()),
                    escape_xml(&stroke.as_svg())
                );
            }
            SceneOp::Text {
                x,
                y,
                text,
                align,
                kind,
            } => {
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
    for r in &first.rows {
        out.push(',');
        out.push_str(&escape_csv_field(&r.name));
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
    use std::collections::BTreeSet;

    use crate::data::{ChartSeries, DataPoint};
    use crate::scene::{ScaleDomain, SceneConfig, build_chart_scene};

    use super::*;

    #[test]
    fn svg_and_csv_export_produce_valid_output() {
        let series = vec![
            ChartSeries::new(
                "Revenue, USD",
                vec![
                    DataPoint::new("Q1", 120.0),
                    DataPoint::new("Q2 & Q3", 240.0),
                ],
            ),
            ChartSeries::new(
                "Costs",
                vec![DataPoint::new("Q1", 80.0), DataPoint::new("Q2 & Q3", 110.0)],
            ),
        ];
        let cfg = SceneConfig {
            y_domain: ScaleDomain::fixed(50.0, 200.0),
            ..SceneConfig::default()
        };
        let scene = build_chart_scene(&series, &[], &BTreeSet::new(), &cfg);

        let svg = to_svg_string(&scene);
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains("<clipPath id=\"dx-plot-clip\">"));
        assert!(svg.contains("clip-path=\"url(#dx-plot-clip)\""));
        assert!(svg.contains("Q2 &amp; Q3"));
        assert!(!svg.contains("NaN"));

        let csv = to_csv_string(&scene);
        assert!(csv.starts_with("Category,\"Revenue, USD\",Costs\n"));
        assert!(csv.contains("Q1,120,80\n"));
        assert!(csv.contains("Q2 & Q3,240,110\n"));
    }
}
