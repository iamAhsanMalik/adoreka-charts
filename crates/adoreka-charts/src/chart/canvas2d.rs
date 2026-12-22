//! Pure-Rust `web-sys` HiDPI HTML5 Canvas2D renderer, CSS `var(--*)` / `oklch()` /
//! `color-mix()` color utilities, light/dark-safe contrast surface resolution, and
//! offscreen PNG export (`export_scene_to_png_data_url`).

/// Applies an opacity factor `[0.0, 1.0]` to any resolved CSS color string for Canvas2D gradients.
#[cfg(any(all(target_arch = "wasm32", feature = "canvas"), test))]
pub(crate) fn mix_color_with_alpha(color: &str, alpha: f64) -> String {
    let trimmed = color.trim();
    if trimmed.is_empty() {
        return "transparent".to_string();
    }
    let a = alpha.clamp(0.0, 1.0);
    if (a - 1.0).abs() < 1e-6 {
        return trimmed.to_string();
    }

    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() == 6
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            )
        {
            return format!("rgba({r}, {g}, {b}, {a:.3})");
        }
        if hex.len() == 3
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..1], 16),
                u8::from_str_radix(&hex[1..2], 16),
                u8::from_str_radix(&hex[2..3], 16),
            )
        {
            return format!("rgba({}, {}, {}, {a:.3})", r * 17, g * 17, b * 17);
        }
    }

    if let Some(inner) = trimmed
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
        && inner.contains(',')
    {
        return format!("rgba({inner}, {a:.3})");
    }

    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
        && inner.contains(',')
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let base_a = parts[3].parse::<f64>().unwrap_or(1.0);
            return format!(
                "rgba({}, {}, {}, {:.3})",
                parts[0],
                parts[1],
                parts[2],
                (base_a * a).clamp(0.0, 1.0)
            );
        }
    }

    format!(
        "color-mix(in srgb, {trimmed} {:.1}%, transparent)",
        a * 100.0
    )
}

#[cfg(any(all(target_arch = "wasm32", feature = "canvas"), test))]
fn parse_rgb_channels(color: &str) -> Option<(f64, f64, f64)> {
    let trimmed = color.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()? as f64;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()? as f64;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()? as f64;
            return Some((r, g, b));
        }
        if hex.len() == 3 {
            let r = (u8::from_str_radix(&hex[0..1], 16).ok()? * 17) as f64;
            let g = (u8::from_str_radix(&hex[1..2], 16).ok()? * 17) as f64;
            let b = (u8::from_str_radix(&hex[2..3], 16).ok()? * 17) as f64;
            return Some((r, g, b));
        }
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .or_else(|| trimmed.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let nums: Vec<f64> = inner
            .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() >= 3 {
            return Some((nums[0], nums[1], nums[2]));
        }
    }
    None
}

#[cfg(any(all(target_arch = "wasm32", feature = "canvas"), test))]
fn is_opaque_css_bg(bg: &str) -> bool {
    let trimmed = bg.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("transparent") {
        return false;
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4
            && let Ok(alpha) = parts[3].parse::<f64>()
        {
            return alpha > 0.1;
        }
    }
    if let Some((_, alpha_part)) = trimmed.split_once('/')
        && let Ok(alpha) = alpha_part.trim().trim_end_matches(')').parse::<f64>()
    {
        return alpha > 0.1;
    }
    true
}

/// Resolves a readable high-contrast surface background for PNG export and point cutouts:
/// 1. Uses explicit `--dx-chart-surface` if set.
/// 2. Otherwise uses computed opaque `background-color` if non-transparent.
/// 3. Otherwise inspects `fg_color` luminance so dark text (light theme) gets `#ffffff`
///    and light text (dark theme) gets `#09090b`.
#[cfg(any(all(target_arch = "wasm32", feature = "canvas"), test))]
pub(crate) fn pick_contrasting_surface_color(
    explicit_surface: Option<&str>,
    bg_color: Option<&str>,
    fg_color: &str,
) -> String {
    if let Some(surf) = explicit_surface.map(str::trim).filter(|s| !s.is_empty()) {
        return surf.to_string();
    }
    if let Some(bg) = bg_color.map(str::trim).filter(|s| is_opaque_css_bg(s)) {
        return bg.to_string();
    }
    if let Some((r, g, b)) = parse_rgb_channels(fg_color) {
        let luminance = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
        if luminance < 0.5 {
            return "#ffffff".to_string();
        }
    }
    "#09090b".to_string()
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
fn resolve_css_color(raw: &str, style: Option<&web_sys::CssStyleDeclaration>) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("var(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut parts = inner.splitn(2, ',');
        let var_name = parts.next().unwrap_or("").trim();
        let fallback = parts.next().map(str::trim).unwrap_or("");
        if let Some(st) = style
            && let Ok(val) = st.get_property_value(var_name)
        {
            let v = val.trim();
            if !v.is_empty() {
                return v.to_string();
            }
        }
        if !fallback.is_empty() {
            return resolve_css_color(fallback, style);
        }
    }
    trimmed.to_string()
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
fn color_with_alpha(
    color: &str,
    alpha: f64,
    style: Option<&web_sys::CssStyleDeclaration>,
) -> String {
    let resolved = resolve_css_color(color, style);
    mix_color_with_alpha(&resolved, alpha)
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
fn resolve_canvas_paint(
    paint: &adoreka_charts_core::Paint,
    fg_color: &str,
    surface_color: &str,
    candle_up: &str,
    candle_down: &str,
    style: Option<&web_sys::CssStyleDeclaration>,
) -> Option<(String, f64)> {
    use adoreka_charts_core::Paint;
    match paint {
        Paint::None | Paint::Gradient(_) => None,
        Paint::Grid => Some((fg_color.to_string(), 0.14)),
        Paint::GridStrong => Some((fg_color.to_string(), 0.26)),
        Paint::Surface => Some((surface_color.to_string(), 1.0)),
        Paint::CandleUp => Some((candle_up.to_string(), 1.0)),
        Paint::CandleDown => Some((candle_down.to_string(), 1.0)),
        Paint::Color(c) => Some((resolve_css_color(c, style), 1.0)),
        _ => None,
    }
}

/// Per-`chart::Canvas` cache of parsed `web_sys::Path2d` objects keyed by a `Weak<SceneIr>`
/// pointer (preventing ABA heap-address reuse) so theme toggles and click-selection dimming never
/// re-parse SVG path strings.
#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
#[derive(Default)]
pub(crate) struct Path2dCache {
    scene_ref: Option<std::rc::Weak<adoreka_charts_core::SceneIr>>,
    paths: Vec<Option<web_sys::Path2d>>,
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
impl Path2dCache {
    fn sync_for_scene(&mut self, scene: &std::rc::Rc<adoreka_charts_core::SceneIr>) {
        let weak = std::rc::Rc::downgrade(scene);
        let matches = self
            .scene_ref
            .as_ref()
            .is_some_and(|prev| std::rc::Weak::ptr_eq(prev, &weak))
            && self.paths.len() == scene.ops.len();
        if matches {
            return;
        }
        self.scene_ref = Some(weak);
        self.paths.clear();
        self.paths.reserve(scene.ops.len());
        for op in &scene.ops {
            let compiled = match op {
                adoreka_charts_core::SceneOp::Path { d, .. } if !d.is_empty() => {
                    web_sys::Path2d::new_with_path_string(d).ok()
                }
                _ => None,
            };
            self.paths.push(compiled);
        }
    }
}

/// Shared pure-Rust `web-sys` Canvas2D renderer used by both live `chart::Canvas` and
/// offscreen HiDPI PNG export (`export_scene_to_png_data_url`). Batches consecutive clipped
/// marks under a single `save`/`clip`/`restore` region, reuses cached `Path2d` objects when
/// provided, and dims only data marks when `dim_marks` is `true`.
#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
fn draw_scene_to_canvas_el(
    window: &web_sys::Window,
    canvas: &web_sys::HtmlCanvasElement,
    style_el: &web_sys::Element,
    scene: &std::rc::Rc<adoreka_charts_core::SceneIr>,
    dpr: f64,
    fill_background: bool,
    dim_marks: bool,
    mut path_cache: Option<&mut Path2dCache>,
) {
    use adoreka_charts_core::{Paint, SceneOp, TextAlign, TextKind};
    use std::collections::HashMap;
    use wasm_bindgen::{JsCast, JsValue};

    let dpr = dpr.clamp(1.0, 4.0);
    let target_w = (scene.width * dpr).round().max(1.0) as u32;
    let target_h = (scene.height * dpr).round().max(1.0) as u32;
    if canvas.width() != target_w {
        canvas.set_width(target_w);
    }
    if canvas.height() != target_h {
        canvas.set_height(target_h);
    }

    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };

    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, scene.width, scene.height);

    let computed = window.get_computed_style(style_el).ok().flatten();
    let st_ref = computed.as_ref();

    let read_prop_opt = |name: &str| -> Option<String> {
        st_ref
            .and_then(|st| st.get_property_value(name).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let read_prop = |name: &str, default: &str| -> String {
        read_prop_opt(name).unwrap_or_else(|| default.to_string())
    };

    let fg_color = read_prop("color", "#e4e4e7");
    let font_family = read_prop("font-family", "system-ui, sans-serif");
    let explicit_surface = read_prop_opt("--dx-chart-surface");
    let bg_color = read_prop_opt("background-color");
    let surface_color =
        pick_contrasting_surface_color(explicit_surface.as_deref(), bg_color.as_deref(), &fg_color);
    let candle_up = read_prop("--dx-chart-candle-up", "#22c55e");
    let candle_down = read_prop("--dx-chart-candle-down", "#f43f5e");

    if fill_background {
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str(&surface_color);
        ctx.fill_rect(0.0, 0.0, scene.width, scene.height);
    }

    let kpi_font = format!("700 24px {font_family}");
    let val_font = format!("600 11px {font_family}");
    let axis_font = format!("500 10.5px {font_family}");
    let mark_dim = if dim_marks { 0.52 } else { 1.0 };

    let mut gradients: HashMap<&str, web_sys::CanvasGradient> =
        HashMap::with_capacity(scene.gradients.len());
    let grad_top = scene.plot_box.y;
    let grad_bot = (scene.plot_box.y + scene.plot_box.h).max(grad_top + 1.0);
    for g in &scene.gradients {
        let cg = ctx.create_linear_gradient(0.0, grad_top, 0.0, grad_bot);
        let top_col = color_with_alpha(&g.color, g.top_opacity, st_ref);
        let bot_col = color_with_alpha(&g.color, g.bot_opacity, st_ref);
        let _ = cg.add_color_stop(0.0, &top_col);
        let _ = cg.add_color_stop(1.0, &bot_col);
        gradients.insert(g.id.as_str(), cg);
    }

    if let Some(cache) = path_cache.as_deref_mut() {
        cache.sync_for_scene(scene);
    }

    let dash_val = JsValue::from_f64(3.0);
    let dash_on = js_sys::Array::of2(&dash_val, &dash_val);
    let dash_off = js_sys::Array::new();

    let mut clip_active = false;
    for (op_idx, op) in scene.ops.iter().enumerate() {
        let is_mark = op.is_clipped_mark();
        let need_clip = scene.clip_marks && is_mark;
        let op_dim = if is_mark { mark_dim } else { 1.0 };
        if need_clip && !clip_active {
            ctx.save();
            ctx.begin_path();
            ctx.rect(
                scene.plot_box.x,
                scene.plot_box.y,
                scene.plot_box.w,
                scene.plot_box.h,
            );
            ctx.clip();
            clip_active = true;
        } else if !need_clip && clip_active {
            ctx.restore();
            clip_active = false;
        }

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
                if let Some((col, alpha)) = resolve_canvas_paint(
                    stroke,
                    &fg_color,
                    &surface_color,
                    &candle_up,
                    &candle_down,
                    st_ref,
                ) {
                    ctx.set_global_alpha(alpha * op_dim);
                    ctx.set_stroke_style_str(&col);
                    ctx.set_line_width(*stroke_width);
                    let _ = ctx.set_line_dash(if *dashed { &dash_on } else { &dash_off });
                    ctx.begin_path();
                    ctx.move_to(*x1, *y1);
                    ctx.line_to(*x2, *y2);
                    ctx.stroke();
                }
            }
            SceneOp::Path {
                d,
                fill,
                fill_opacity,
                stroke,
                stroke_width,
            } => {
                if d.is_empty() {
                    continue;
                }
                let cached = path_cache
                    .as_deref()
                    .and_then(|c| c.paths.get(op_idx))
                    .and_then(Option::as_ref);
                let owned_fallback;
                let path = if let Some(p) = cached {
                    p
                } else {
                    let Ok(p) = web_sys::Path2d::new_with_path_string(d) else {
                        continue;
                    };
                    owned_fallback = p;
                    &owned_fallback
                };
                match fill {
                    Paint::None => {}
                    Paint::Gradient(id) => {
                        if let Some(grad) = gradients.get(id.as_str()) {
                            ctx.set_global_alpha(*fill_opacity * op_dim);
                            ctx.set_fill_style_canvas_gradient(grad);
                            ctx.fill_with_path_2d(path);
                        }
                    }
                    other => {
                        if let Some((col, alpha)) = resolve_canvas_paint(
                            other,
                            &fg_color,
                            &surface_color,
                            &candle_up,
                            &candle_down,
                            st_ref,
                        ) {
                            ctx.set_global_alpha(alpha * *fill_opacity * op_dim);
                            ctx.set_fill_style_str(&col);
                            ctx.fill_with_path_2d(path);
                        }
                    }
                }
                if *stroke_width > 0.0
                    && let Some((col, alpha)) = resolve_canvas_paint(
                        stroke,
                        &fg_color,
                        &surface_color,
                        &candle_up,
                        &candle_down,
                        st_ref,
                    )
                {
                    ctx.set_global_alpha(alpha * op_dim);
                    ctx.set_stroke_style_str(&col);
                    ctx.set_line_width(*stroke_width);
                    let _ = ctx.set_line_dash(&dash_off);
                    ctx.stroke_with_path(path);
                }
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
                ctx.begin_path();
                let _ = ctx.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
                if let Some((col, alpha)) = resolve_canvas_paint(
                    fill,
                    &fg_color,
                    &surface_color,
                    &candle_up,
                    &candle_down,
                    st_ref,
                ) {
                    ctx.set_global_alpha(alpha * *fill_opacity * op_dim);
                    ctx.set_fill_style_str(&col);
                    ctx.fill();
                }
                if *stroke_width > 0.0
                    && let Some((col, alpha)) = resolve_canvas_paint(
                        stroke,
                        &fg_color,
                        &surface_color,
                        &candle_up,
                        &candle_down,
                        st_ref,
                    )
                {
                    ctx.set_global_alpha(alpha * op_dim);
                    ctx.set_stroke_style_str(&col);
                    ctx.set_line_width(*stroke_width);
                    let _ = ctx.set_line_dash(&dash_off);
                    ctx.stroke();
                }
            }
            SceneOp::Text {
                x,
                y,
                text,
                align,
                kind,
            } => {
                let (alpha, font) = match kind {
                    TextKind::Kpi => (1.0, kpi_font.as_str()),
                    TextKind::Value => (0.92, val_font.as_str()),
                    TextKind::Axis => (0.68, axis_font.as_str()),
                    _ => (0.92, val_font.as_str()),
                };
                ctx.set_global_alpha(alpha);
                ctx.set_fill_style_str(&fg_color);
                ctx.set_font(font);
                ctx.set_text_align(match align {
                    TextAlign::Start => "left",
                    TextAlign::Middle => "center",
                    TextAlign::End => "right",
                    _ => "left",
                });
                let _ = ctx.fill_text(text, *x, *y);
            }
            _ => {}
        }
    }
    if clip_active {
        ctx.restore();
    }
    ctx.set_global_alpha(1.0);
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
pub(crate) fn draw_scene_to_canvas2d(
    canvas_id: &str,
    scene: &std::rc::Rc<adoreka_charts_core::SceneIr>,
    dim_marks: bool,
    path_cache: &mut Path2dCache,
) -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(document) = window.document() else {
        return false;
    };
    let Some(el) = document.get_element_by_id(canvas_id) else {
        return false;
    };
    let Ok(canvas) = el.clone().dyn_into::<web_sys::HtmlCanvasElement>() else {
        return false;
    };
    let dpr = window.device_pixel_ratio().clamp(1.0, 3.0);
    draw_scene_to_canvas_el(
        &window,
        &canvas,
        &el,
        scene,
        dpr,
        false,
        dim_marks,
        Some(path_cache),
    );
    true
}

/// Renders any compiled [`adoreka_charts_core::SceneIr`] onto an offscreen HiDPI HTML5 `<canvas>`
/// on `wasm32` (with the `canvas` feature enabled) and returns a `data:image/png;base64,...` data
/// URL suitable for `<img>` preview or `<a download="chart.png">` downloads. Automatically
/// resolves readable light/dark surfaces even when `--dx-chart-surface` is not defined on the
/// root element. Returns `None` on non-wasm targets or when the `canvas` feature is disabled.
pub fn export_scene_to_png_data_url(
    scene: &adoreka_charts_core::SceneIr,
    scale: f64,
) -> Option<String> {
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    {
        use wasm_bindgen::JsCast;
        let window = web_sys::window()?;
        let document = window.document()?;
        let el = document.create_element("canvas").ok()?;
        let canvas = el.dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
        let style_el = document
            .query_selector("[data-chart]")
            .ok()
            .flatten()
            .or_else(|| document.query_selector("[data-theme]").ok().flatten())
            .or_else(|| document.query_selector("body").ok().flatten())
            .or_else(|| document.document_element())?;
        let scene_rc = std::rc::Rc::new(scene.clone());
        draw_scene_to_canvas_el(
            &window, &canvas, &style_el, &scene_rc, scale, true, false, None,
        );
        canvas.to_data_url_with_type("image/png").ok()
    }
    #[cfg(not(all(target_arch = "wasm32", feature = "canvas")))]
    {
        let _ = (scene, scale);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{mix_color_with_alpha, pick_contrasting_surface_color};

    #[test]
    fn color_alpha_mixing_handles_hex_rgb_oklch_lab_and_named() {
        assert_eq!(
            mix_color_with_alpha("#6366f1", 0.36),
            "rgba(99, 102, 241, 0.360)"
        );
        assert_eq!(
            mix_color_with_alpha("#f0a", 0.5),
            "rgba(255, 0, 170, 0.500)"
        );
        assert_eq!(
            mix_color_with_alpha("rgb(10, 20, 30)", 0.25),
            "rgba(10, 20, 30, 0.250)"
        );
        assert_eq!(
            mix_color_with_alpha("rgba(10, 20, 30, 0.5)", 0.5),
            "rgba(10, 20, 30, 0.250)"
        );
        assert_eq!(
            mix_color_with_alpha("rgb(99 102 241)", 0.3),
            "color-mix(in srgb, rgb(99 102 241) 30.0%, transparent)"
        );
        assert_eq!(
            mix_color_with_alpha("oklch(0.65 0.2 260)", 0.36),
            "color-mix(in srgb, oklch(0.65 0.2 260) 36.0%, transparent)"
        );
        assert_eq!(
            mix_color_with_alpha("red", 0.4),
            "color-mix(in srgb, red 40.0%, transparent)"
        );
        assert_eq!(
            mix_color_with_alpha("oklch(0.65 0.2 260)", 1.0),
            "oklch(0.65 0.2 260)"
        );
    }

    #[test]
    fn contrasting_surface_color_is_readable_on_light_and_dark_themes() {
        // Explicit token wins
        assert_eq!(
            pick_contrasting_surface_color(Some("#111114"), Some("rgb(255, 255, 255)"), "#000"),
            "#111114"
        );
        // Opaque computed background wins when token is unset
        assert_eq!(
            pick_contrasting_surface_color(None, Some("rgb(248, 250, 252)"), "rgb(15, 23, 42)"),
            "rgb(248, 250, 252)"
        );
        // Transparent background + dark foreground (light theme) falls back to #ffffff
        assert_eq!(
            pick_contrasting_surface_color(None, Some("rgba(0, 0, 0, 0)"), "rgb(15, 23, 42)"),
            "#ffffff"
        );
        // Transparent background + light foreground (dark theme) falls back to #09090b
        assert_eq!(
            pick_contrasting_surface_color(None, Some("transparent"), "rgb(250, 250, 250)"),
            "#09090b"
        );
    }
}
