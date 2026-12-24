//! Pure-Rust `web-sys` HiDPI HTML5 Canvas2D renderer with theme caching, sparse `Path2dCache`,
//! dirty context-state tracking, CSS client-size backing-store resolution, and zero-clone
//! offscreen PNG export (`export_scene_to_png_data_url` / `export_scene_rc_to_png_data_url`).

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
use crate::chart::color::{mix_color_with_alpha, pick_contrasting_surface_color};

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
fn color_with_alpha(color: &str, alpha: f64, theme: &ResolvedTheme) -> String {
    let trimmed = color.trim();
    let resolved = if trimmed.starts_with("var(") {
        theme
            .var_cache
            .get(trimmed)
            .map(String::as_str)
            .unwrap_or(trimmed)
    } else {
        trimmed
    };
    mix_color_with_alpha(resolved, alpha)
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
struct ResolvedTheme {
    tick: u32,
    fg_color: String,
    surface_color: String,
    candle_up: String,
    candle_down: String,
    kpi_font: String,
    val_font: String,
    axis_font: String,
    var_cache: std::collections::HashMap<String, String>,
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
impl ResolvedTheme {
    fn from_style(style: Option<&web_sys::CssStyleDeclaration>, tick: u32) -> Self {
        let read_opt = |name: &str| -> Option<String> {
            style
                .and_then(|st| st.get_property_value(name).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let read_or = |name: &str, def: &str| read_opt(name).unwrap_or_else(|| def.to_string());
        let fg_color = read_or("color", "#e4e4e7");
        let font_family = read_or("font-family", "system-ui, sans-serif");
        let explicit_surface = read_opt("--dx-chart-surface");
        let bg_color = read_opt("background-color");
        let surface_color = pick_contrasting_surface_color(
            explicit_surface.as_deref(),
            bg_color.as_deref(),
            &fg_color,
        );
        Self {
            tick,
            fg_color,
            surface_color,
            candle_up: read_or("--dx-chart-candle-up", "#22c55e"),
            candle_down: read_or("--dx-chart-candle-down", "#f43f5e"),
            kpi_font: format!("700 24px {font_family}"),
            val_font: format!("600 11px {font_family}"),
            axis_font: format!("500 10.5px {font_family}"),
            var_cache: std::collections::HashMap::new(),
        }
    }

    fn populate_var_cache(
        &mut self,
        scene: &adoreka_charts_core::SceneIr,
        existing_style: Option<&web_sys::CssStyleDeclaration>,
        window: &web_sys::Window,
        style_el: &web_sys::Element,
    ) {
        use adoreka_charts_core::{Paint, SceneOp};
        let mut missing: Vec<String> = Vec::new();
        let mut check = |raw: &str| {
            let t = raw.trim();
            if t.starts_with("var(")
                && !self.var_cache.contains_key(t)
                && !missing.iter().any(|m| m == t)
            {
                missing.push(t.to_string());
            }
        };
        for g in &scene.gradients {
            check(&g.color);
        }
        for op in &scene.ops {
            match op {
                SceneOp::Line {
                    stroke: Paint::Color(c),
                    ..
                } => check(c),
                SceneOp::Path { fill, stroke, .. } | SceneOp::Circle { fill, stroke, .. } => {
                    if let Paint::Color(c) = fill {
                        check(c);
                    }
                    if let Paint::Color(c) = stroke {
                        check(c);
                    }
                }
                _ => {}
            }
        }
        if missing.is_empty() {
            return;
        }
        let owned_style;
        let st_ref = if let Some(st) = existing_style {
            Some(st)
        } else {
            owned_style = window.get_computed_style(style_el).ok().flatten();
            owned_style.as_ref()
        };
        for raw in missing {
            let resolved = resolve_css_color(&raw, st_ref);
            self.var_cache.insert(raw, resolved);
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
fn resolve_canvas_paint<'a>(
    paint: &'a adoreka_charts_core::Paint,
    theme: &'a ResolvedTheme,
) -> Option<(std::borrow::Cow<'a, str>, f64)> {
    use adoreka_charts_core::Paint;
    use std::borrow::Cow;
    match paint {
        Paint::None | Paint::Gradient(_) => None,
        Paint::Grid => Some((Cow::Borrowed(&theme.fg_color), 0.14)),
        Paint::GridStrong => Some((Cow::Borrowed(&theme.fg_color), 0.26)),
        Paint::Surface => Some((Cow::Borrowed(&theme.surface_color), 1.0)),
        Paint::CandleUp => Some((Cow::Borrowed(&theme.candle_up), 1.0)),
        Paint::CandleDown => Some((Cow::Borrowed(&theme.candle_down), 1.0)),
        Paint::Color(c) => {
            let trimmed = c.trim();
            if trimmed.starts_with("var(") {
                let resolved = theme
                    .var_cache
                    .get(trimmed)
                    .map(String::as_str)
                    .unwrap_or(trimmed);
                Some((Cow::Borrowed(resolved), 1.0))
            } else {
                Some((Cow::Borrowed(c.as_ref()), 1.0))
            }
        }
        _ => None,
    }
}

/// Per-`chart::Canvas` sparse cache of parsed `web_sys::Path2d` objects and resolved CSS theme,
/// keyed by a `Weak<SceneIr>` pointer (preventing ABA heap-address reuse) so theme toggles,
/// selection dimming, and scatter plots avoid unnecessary allocations and path re-parsing.
#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
#[derive(Default)]
pub(crate) struct Path2dCache {
    scene_ref: Option<std::rc::Weak<adoreka_charts_core::SceneIr>>,
    draw_hits: u32,
    paths: std::collections::HashMap<usize, web_sys::Path2d>,
    theme: Option<ResolvedTheme>,
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
impl Path2dCache {
    /// Lazily populates `Path2d` objects only on the 2nd draw of the same `Rc<SceneIr>`.
    /// Live-streaming ticks replace `SceneIr` every frame (`draw_hits == 0`), so skipping
    /// eager HashMap construction eliminates 0%-hit-rate allocation churn during streaming.
    fn sync_for_scene(&mut self, scene: &std::rc::Rc<adoreka_charts_core::SceneIr>) {
        let weak = std::rc::Rc::downgrade(scene);
        if self
            .scene_ref
            .as_ref()
            .is_some_and(|prev| std::rc::Weak::ptr_eq(prev, &weak))
        {
            self.draw_hits = self.draw_hits.saturating_add(1);
            if self.draw_hits == 1 && self.paths.is_empty() {
                for (idx, op) in scene.ops.iter().enumerate() {
                    if let adoreka_charts_core::SceneOp::Path { d, .. } = op
                        && !d.is_empty()
                        && let Ok(p2d) = web_sys::Path2d::new_with_path_string(d)
                    {
                        self.paths.insert(idx, p2d);
                    }
                }
            }
            return;
        }
        self.scene_ref = Some(weak);
        self.draw_hits = 0;
        self.paths.clear();
    }
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
thread_local! {
    static DASH_ARRAYS: (js_sys::Array, js_sys::Array) = {
        let dash_val = wasm_bindgen::JsValue::from_f64(3.0);
        (js_sys::Array::of2(&dash_val, &dash_val), js_sys::Array::new())
    };
}

/// Shared pure-Rust `web-sys` Canvas2D renderer used by both live `chart::Canvas` and
/// offscreen HiDPI PNG export. Tracks dirty context state to skip redundant JS setters.
#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
#[allow(clippy::too_many_arguments)]
fn draw_scene_to_canvas_el(
    window: &web_sys::Window,
    canvas: &web_sys::HtmlCanvasElement,
    style_el: &web_sys::Element,
    scene: &std::rc::Rc<adoreka_charts_core::SceneIr>,
    dpr: f64,
    theme_tick: u32,
    fill_background: bool,
    dim_marks: bool,
    client_size: Option<(i32, i32)>,
    path_cache: Option<&mut Path2dCache>,
) {
    use adoreka_charts_core::{Paint, SceneOp, TextAlign, TextKind};
    use std::collections::HashMap;
    use wasm_bindgen::JsCast;

    let dpr = if dpr.is_finite() {
        dpr.clamp(1.0, 4.0)
    } else {
        1.0
    };
    let (css_w, css_h) = match client_size {
        Some((w, h)) if w > 0 && h > 0 => (w as f64, h as f64),
        _ => (0.0, 0.0),
    };
    let (backing_w, backing_h, sx, sy) =
        if css_w > 1.0 && css_h > 1.0 && scene.width > 0.0 && scene.height > 0.0 {
            let bw = (css_w * dpr).round().max(1.0) as u32;
            let bh = (css_h * dpr).round().max(1.0) as u32;
            (
                bw,
                bh,
                (css_w / scene.width) * dpr,
                (css_h / scene.height) * dpr,
            )
        } else {
            let bw = (scene.width * dpr).round().max(1.0) as u32;
            let bh = (scene.height * dpr).round().max(1.0) as u32;
            (bw, bh, dpr, dpr)
        };
    if canvas.width() != backing_w {
        canvas.set_width(backing_w);
    }
    if canvas.height() != backing_h {
        canvas.set_height(backing_h);
    }

    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };

    let _ = ctx.set_transform(sx, 0.0, 0.0, sy, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, scene.width, scene.height);

    let mut owned_theme: ResolvedTheme;
    let (theme, cached_paths): (
        &ResolvedTheme,
        Option<&std::collections::HashMap<usize, web_sys::Path2d>>,
    ) = if let Some(cache) = path_cache {
        cache.sync_for_scene(scene);
        let theme_stale = cache.theme.as_ref().is_none_or(|t| t.tick != theme_tick);
        let computed = if theme_stale {
            window.get_computed_style(style_el).ok().flatten()
        } else {
            None
        };
        if theme_stale {
            cache.theme = Some(ResolvedTheme::from_style(computed.as_ref(), theme_tick));
        }
        let resolved = cache
            .theme
            .get_or_insert_with(|| ResolvedTheme::from_style(computed.as_ref(), theme_tick));
        resolved.populate_var_cache(scene, computed.as_ref(), window, style_el);
        let paths_opt = if cache.paths.is_empty() {
            None
        } else {
            Some(&cache.paths)
        };
        (&*resolved, paths_opt)
    } else {
        let computed = window.get_computed_style(style_el).ok().flatten();
        owned_theme = ResolvedTheme::from_style(computed.as_ref(), theme_tick);
        owned_theme.populate_var_cache(scene, computed.as_ref(), window, style_el);
        (&owned_theme, None)
    };

    if fill_background {
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str(&theme.surface_color);
        ctx.fill_rect(0.0, 0.0, scene.width, scene.height);
    }

    let mark_dim = if dim_marks { 0.52 } else { 1.0 };

    let mut gradients: HashMap<&str, web_sys::CanvasGradient> =
        HashMap::with_capacity(scene.gradients.len());
    let grad_top = scene.plot_box.y;
    let grad_bot = (scene.plot_box.y + scene.plot_box.h).max(grad_top + 1.0);
    for g in &scene.gradients {
        let cg = ctx.create_linear_gradient(0.0, grad_top, 0.0, grad_bot);
        let top_col = color_with_alpha(&g.color, g.top_opacity, theme);
        let bot_col = color_with_alpha(&g.color, g.bot_opacity, theme);
        let _ = cg.add_color_stop(0.0, &top_col);
        let _ = cg.add_color_stop(1.0, &bot_col);
        gradients.insert(g.id.as_str(), cg);
    }

    let mut clip_active = false;
    let mut cur_alpha = 1.0_f64;
    let mut cur_dashed: Option<bool> = None;
    let mut cur_line_w = -1.0_f64;
    let mut cur_font: u8 = 0; // 1=kpi, 2=val, 3=axis
    let mut cur_fill = String::new();
    let mut cur_stroke = String::new();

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
            // Save before clipping; restore() below resets the clip and invalidates tracked paint state.
        } else if !need_clip && clip_active {
            ctx.restore();
            clip_active = false;
            cur_alpha = -1.0;
            cur_dashed = None;
            cur_line_w = -1.0;
            cur_font = 0;
            cur_fill.clear();
            cur_stroke.clear();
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
                if !x1.is_finite()
                    || !y1.is_finite()
                    || !x2.is_finite()
                    || !y2.is_finite()
                    || !stroke_width.is_finite()
                {
                    continue;
                }
                if let Some((col, base_a)) = resolve_canvas_paint(stroke, theme) {
                    let target_a = (base_a * op_dim).clamp(0.0, 1.0);
                    if (cur_alpha - target_a).abs() > 1e-4 {
                        ctx.set_global_alpha(target_a);
                        cur_alpha = target_a;
                    }
                    if cur_stroke != col.as_ref() {
                        ctx.set_stroke_style_str(col.as_ref());
                        cur_stroke.clear();
                        cur_stroke.push_str(col.as_ref());
                    }
                    if (cur_line_w - *stroke_width).abs() > 1e-4 {
                        ctx.set_line_width(*stroke_width);
                        cur_line_w = *stroke_width;
                    }
                    if cur_dashed != Some(*dashed) {
                        DASH_ARRAYS.with(|(on, off)| {
                            let _ = ctx.set_line_dash(if *dashed { on } else { off });
                        });
                        cur_dashed = Some(*dashed);
                    }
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
                if d.is_empty() || !fill_opacity.is_finite() || !stroke_width.is_finite() {
                    continue;
                }
                let cached_p2d = cached_paths.and_then(|p| p.get(&op_idx).cloned());
                let Some(p2d) =
                    cached_p2d.or_else(|| web_sys::Path2d::new_with_path_string(d).ok())
                else {
                    continue;
                };
                if cur_dashed != Some(false) {
                    DASH_ARRAYS.with(|(_, off)| {
                        let _ = ctx.set_line_dash(off);
                    });
                    cur_dashed = Some(false);
                }

                match fill {
                    Paint::Gradient(id) => {
                        if let Some(cg) = gradients.get(id.as_ref()) {
                            let target_a = (*fill_opacity * op_dim).clamp(0.0, 1.0);
                            if (cur_alpha - target_a).abs() > 1e-4 {
                                ctx.set_global_alpha(target_a);
                                cur_alpha = target_a;
                            }
                            ctx.set_fill_style_canvas_gradient(cg);
                            cur_fill.clear();
                            ctx.fill_with_path_2d(&p2d);
                        }
                    }
                    other => {
                        if let Some((col, base_a)) = resolve_canvas_paint(other, theme) {
                            let eff_base = if other.is_grid() && *fill_opacity < 0.999 {
                                1.0
                            } else {
                                base_a
                            };
                            let target_a = (eff_base * *fill_opacity * op_dim).clamp(0.0, 1.0);
                            if (cur_alpha - target_a).abs() > 1e-4 {
                                ctx.set_global_alpha(target_a);
                                cur_alpha = target_a;
                            }
                            if cur_fill != col.as_ref() {
                                ctx.set_fill_style_str(col.as_ref());
                                cur_fill.clear();
                                cur_fill.push_str(col.as_ref());
                            }
                            ctx.fill_with_path_2d(&p2d);
                        }
                    }
                }
                if *stroke_width > 0.0
                    && let Some((col, base_a)) = resolve_canvas_paint(stroke, theme)
                {
                    let target_a = (base_a * op_dim).clamp(0.0, 1.0);
                    if (cur_alpha - target_a).abs() > 1e-4 {
                        ctx.set_global_alpha(target_a);
                        cur_alpha = target_a;
                    }
                    if cur_stroke != col.as_ref() {
                        ctx.set_stroke_style_str(col.as_ref());
                        cur_stroke.clear();
                        cur_stroke.push_str(col.as_ref());
                    }
                    if (cur_line_w - *stroke_width).abs() > 1e-4 {
                        ctx.set_line_width(*stroke_width);
                        cur_line_w = *stroke_width;
                    }
                    ctx.stroke_with_path(&p2d);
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
                if !cx.is_finite()
                    || !cy.is_finite()
                    || !r.is_finite()
                    || !fill_opacity.is_finite()
                    || !stroke_width.is_finite()
                    || *r <= 0.0
                {
                    continue;
                }
                if cur_dashed != Some(false) {
                    DASH_ARRAYS.with(|(_, off)| {
                        let _ = ctx.set_line_dash(off);
                    });
                    cur_dashed = Some(false);
                }
                ctx.begin_path();
                let _ = ctx.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
                if let Some((col, base_a)) = resolve_canvas_paint(fill, theme) {
                    let target_a = (base_a * *fill_opacity * op_dim).clamp(0.0, 1.0);
                    if (cur_alpha - target_a).abs() > 1e-4 {
                        ctx.set_global_alpha(target_a);
                        cur_alpha = target_a;
                    }
                    if cur_fill != col.as_ref() {
                        ctx.set_fill_style_str(col.as_ref());
                        cur_fill.clear();
                        cur_fill.push_str(col.as_ref());
                    }
                    ctx.fill();
                }
                if *stroke_width > 0.0
                    && let Some((col, base_a)) = resolve_canvas_paint(stroke, theme)
                {
                    let target_a = (base_a * op_dim).clamp(0.0, 1.0);
                    if (cur_alpha - target_a).abs() > 1e-4 {
                        ctx.set_global_alpha(target_a);
                        cur_alpha = target_a;
                    }
                    if cur_stroke != col.as_ref() {
                        ctx.set_stroke_style_str(col.as_ref());
                        cur_stroke.clear();
                        cur_stroke.push_str(col.as_ref());
                    }
                    if (cur_line_w - *stroke_width).abs() > 1e-4 {
                        ctx.set_line_width(*stroke_width);
                        cur_line_w = *stroke_width;
                    }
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
                if !x.is_finite() || !y.is_finite() {
                    continue;
                }
                let (alpha, font_id, font_str) = match kind {
                    TextKind::Axis => (0.68, 3u8, theme.axis_font.as_str()),
                    TextKind::Value => (0.92, 2u8, theme.val_font.as_str()),
                    TextKind::Kpi => (1.0, 1u8, theme.kpi_font.as_str()),
                    _ => (0.92, 2u8, theme.val_font.as_str()),
                };
                if (cur_alpha - alpha).abs() > 1e-4 {
                    ctx.set_global_alpha(alpha);
                    cur_alpha = alpha;
                }
                if cur_fill != theme.fg_color {
                    ctx.set_fill_style_str(&theme.fg_color);
                    cur_fill.clear();
                    cur_fill.push_str(&theme.fg_color);
                }
                if cur_font != font_id {
                    ctx.set_font(font_str);
                    cur_font = font_id;
                }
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
pub(crate) fn canvas_client_size(canvas_id: &str) -> Option<(i32, i32)> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let el = document.get_element_by_id(canvas_id)?;
    Some((el.client_width(), el.client_height()))
}

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
pub(crate) fn draw_scene_to_canvas2d(
    canvas_id: &str,
    scene: &std::rc::Rc<adoreka_charts_core::SceneIr>,
    dim_marks: bool,
    theme_tick: u32,
    client_size: Option<(i32, i32)>,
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
    let dpr = window.device_pixel_ratio().clamp(1.0, 4.0);
    let resolved_size = client_size.or_else(|| Some((el.client_width(), el.client_height())));
    draw_scene_to_canvas_el(
        &window,
        &canvas,
        &el,
        scene,
        dpr,
        theme_tick,
        false,
        dim_marks,
        resolved_size,
        Some(path_cache),
    );
    true
}

/// Zero-clone internal PNG export helper allowing callers to pass a specific DOM element ID
/// for theme style resolution.
pub(crate) fn export_scene_rc_to_png_data_url(
    scene_rc: &std::rc::Rc<adoreka_charts_core::SceneIr>,
    scale: f64,
    style_el_id: Option<&str>,
) -> Option<String> {
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    {
        use wasm_bindgen::JsCast;
        let window = web_sys::window()?;
        let document = window.document()?;
        let el = document.create_element("canvas").ok()?;
        let canvas = el.dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
        let style_el = style_el_id
            .and_then(|id| document.get_element_by_id(id))
            .or_else(|| document.query_selector("[data-chart]").ok().flatten())
            .or_else(|| document.query_selector("[data-theme]").ok().flatten())
            .or_else(|| document.query_selector("body").ok().flatten())
            .or_else(|| document.document_element())?;
        draw_scene_to_canvas_el(
            &window, &canvas, &style_el, scene_rc, scale, 0, true, false, None, None,
        );
        canvas.to_data_url_with_type("image/png").ok()
    }
    #[cfg(not(all(target_arch = "wasm32", feature = "canvas")))]
    {
        let _ = (scene_rc, scale, style_el_id);
        None
    }
}

/// Renders any compiled [`adoreka_charts_core::SceneIr`] onto an offscreen HiDPI HTML5 `<canvas>`
/// on `wasm32` (with the `canvas` feature enabled) and returns a `data:image/png;base64,...` data
/// URL suitable for `<img>` preview or `<a download="chart.png">` downloads. Automatically
/// resolves readable light/dark surfaces even when `--dx-chart-surface` is not defined on the
/// root element. Returns `None` on non-wasm targets or when the `canvas` feature is disabled.
#[must_use]
pub fn export_scene_to_png_data_url(
    scene: &adoreka_charts_core::SceneIr,
    scale: f64,
) -> Option<String> {
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    {
        let scene_rc = std::rc::Rc::new(scene.clone());
        export_scene_rc_to_png_data_url(&scene_rc, scale, None)
    }
    #[cfg(not(all(target_arch = "wasm32", feature = "canvas")))]
    {
        let _ = (scene, scale);
        None
    }
}
