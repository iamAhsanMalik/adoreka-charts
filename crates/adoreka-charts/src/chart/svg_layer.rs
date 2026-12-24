//! Isolated SVG `SceneIr` layer with instance-scoped `<defs>` IDs (preventing multi-chart
//! gradient/clipPath collisions) and zero inline motion transitions (respecting
//! `prefers-reduced-motion: reduce`).

use std::rc::Rc;

use adoreka_charts_core::{Paint, SceneIr, SceneOp, TextKind};
use dioxus::prelude::*;

#[inline]
fn scoped_paint(paint: &Paint, sid: &str) -> std::borrow::Cow<'static, str> {
    match paint {
        Paint::Gradient(id) => std::borrow::Cow::Owned(format!("url(#dx-{sid}-{id})")),
        other => std::borrow::Cow::Owned(other.as_svg().into_owned()),
    }
}

/// Pointer-equality wrapper around `Rc<SceneIr>` so Dioxus prop diffing runs in O(1)
/// instead of deep-comparing thousands of `SceneOp`s on unrelated re-renders.
#[derive(Clone)]
pub(crate) struct SceneProp(pub(crate) Rc<SceneIr>);

impl PartialEq for SceneProp {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::ops::Deref for SceneProp {
    type Target = SceneIr;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[component]
pub(crate) fn SvgSceneLayer(scene: SceneProp, sid: String, has_selection: bool) -> Element {
    let clip_id = format!("dx-{sid}-plot-clip");
    let clip_url = format!("url(#{clip_id})");
    let mark_opacity = if has_selection { "0.52" } else { "1" };

    rsx! {
        if !scene.gradients.is_empty() || scene.clip_marks {
            defs {
                if scene.clip_marks {
                    clipPath {
                        id: "{clip_id}",
                        rect {
                            x: "{scene.plot_box.x}",
                            y: "{scene.plot_box.y}",
                            width: "{scene.plot_box.w}",
                            height: "{scene.plot_box.h}",
                        }
                    }
                }
                for g in scene.gradients.iter() {
                    linearGradient {
                        key: "{g.id}",
                        id: "dx-{sid}-{g.id}",
                        x1: "0",
                        y1: "0",
                        x2: "0",
                        y2: "1",
                        stop { offset: "0%", stop_color: "{g.color}", stop_opacity: "{g.top_opacity}" }
                        stop { offset: "100%", stop_color: "{g.color}", stop_opacity: "{g.bot_opacity}" }
                    }
                }
            }
        }

        // Static Scene IR Layer — dims only marks on selection; axis labels keep full contrast
        g { "data-chart-scene": "",
            for (idx, op) in scene.ops.iter().enumerate() {
                match op {
                    SceneOp::Line { x1, y1, x2, y2, stroke, stroke_width, dashed } => rsx! {
                        line {
                            key: "l-{idx}",
                            "data-part": if stroke.is_grid() { "grid" } else { "mark" },
                            clip_path: if scene.clip_marks && !stroke.is_grid() { Some(clip_url.as_str()) } else { None },
                            opacity: if stroke.is_grid() { "1" } else { mark_opacity },
                            x1: "{x1}",
                            y1: "{y1}",
                            x2: "{x2}",
                            y2: "{y2}",
                            stroke: "{scoped_paint(stroke, &sid)}",
                            stroke_opacity: "{stroke.stroke_opacity()}",
                            stroke_width: "{stroke_width}",
                            stroke_dasharray: if *dashed { Some("3 3") } else { None },
                        }
                    },
                    SceneOp::Path { d, fill, fill_opacity, stroke, stroke_width } => {
                        let is_grid_path = fill.is_grid() || (matches!(fill, Paint::None) && stroke.is_grid());
                        rsx! {
                            path {
                                key: "p-{idx}",
                                "data-part": if is_grid_path { "grid" } else { "mark" },
                                clip_path: if scene.clip_marks && !is_grid_path { Some(clip_url.as_str()) } else { None },
                                opacity: if is_grid_path { "1" } else { mark_opacity },
                                d: "{d}",
                                fill: "{scoped_paint(fill, &sid)}",
                                fill_opacity: "{fill_opacity}",
                                stroke: "{scoped_paint(stroke, &sid)}",
                                stroke_opacity: "{stroke.stroke_opacity()}",
                                stroke_width: "{stroke_width}",
                            }
                        }
                    },
                    SceneOp::Circle { cx, cy, r, fill, fill_opacity, stroke, stroke_width } => rsx! {
                        circle {
                            key: "c-{idx}",
                            "data-part": "point",
                            clip_path: if scene.clip_marks { Some(clip_url.as_str()) } else { None },
                            opacity: "{mark_opacity}",
                            cx: "{cx}",
                            cy: "{cy}",
                            r: "{r}",
                            fill: "{scoped_paint(fill, &sid)}",
                            fill_opacity: "{fill_opacity}",
                            stroke: "{scoped_paint(stroke, &sid)}",
                            stroke_width: "{stroke_width}",
                        }
                    },
                    SceneOp::Text { x, y, text, align, kind } => rsx! {
                        text {
                            key: "t-{idx}",
                            "data-part": "label",
                            opacity: "1",
                            x: "{x}",
                            y: "{y}",
                            text_anchor: align.svg_anchor(),
                            fill: "currentColor",
                            fill_opacity: match kind { TextKind::Axis => "0.68", TextKind::Value => "0.92", TextKind::Kpi => "1.0", _ => "0.92" },
                            font_size: match kind { TextKind::Kpi => "24", TextKind::Value => "11", TextKind::Axis => "10.5", _ => "11" },
                            font_weight: match kind { TextKind::Kpi => "700", TextKind::Value => "600", TextKind::Axis => "500", _ => "500" },
                            "{text}"
                        }
                    },
                    _ => rsx! {},
                }
            }
        }
    }
}
