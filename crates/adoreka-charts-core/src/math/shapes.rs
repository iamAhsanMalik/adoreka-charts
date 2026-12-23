//! SVG path builders for rectangular bands, rounded vertical/horizontal bars, and annular arcs.

use super::fmt::{push_f64_2, push_xy_2};

/// Generates a closed rectangular SVG path spanning `(x, y_top)` to `(x + w, y_bot)`.
/// Returns an empty string for non-finite inputs or sub-half-pixel dimensions.
pub fn rect_path(x: f64, y_top: f64, w: f64, y_bot: f64) -> String {
    if !x.is_finite() || !y_top.is_finite() || !w.is_finite() || !y_bot.is_finite() {
        return String::new();
    }
    if w.abs() < 0.5 || (y_bot - y_top).abs() < 0.5 {
        return String::new();
    }
    let mut d = String::with_capacity(64);
    let x2 = x + w;
    push_xy_2(&mut d, "M", x, y_top);
    push_xy_2(&mut d, " L", x2, y_top);
    push_xy_2(&mut d, " L", x2, y_bot);
    push_xy_2(&mut d, " L", x, y_bot);
    d.push_str(" Z");
    d
}

/// Generates a rounded-top vertical bar SVG path.
/// Returns an empty string for non-finite inputs or sub-half-pixel dimensions.
pub fn rounded_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || !radius.is_finite() {
        return String::new();
    }
    let ah = h.abs();
    let r = radius.min(w * 0.5).min(ah * 0.5).max(0.0);
    if ah < 0.5 || w < 0.5 {
        return String::new();
    }
    let mut d = String::with_capacity(112);
    let x2 = x + w;
    let xr = x + r;
    let x2r = x2 - r;
    let yb = y + ah;
    if h >= 0.0 {
        let yt = y + r;
        push_xy_2(&mut d, "M", x, yb);
        push_xy_2(&mut d, " L", x, yt);
        push_xy_2(&mut d, " Q", x, y);
        push_xy_2(&mut d, " ", xr, y);
        push_xy_2(&mut d, " L", x2r, y);
        push_xy_2(&mut d, " Q", x2, y);
        push_xy_2(&mut d, " ", x2, yt);
        push_xy_2(&mut d, " L", x2, yb);
        d.push_str(" Z");
    } else {
        let ybr = yb - r;
        push_xy_2(&mut d, "M", x, y);
        push_xy_2(&mut d, " L", x2, y);
        push_xy_2(&mut d, " L", x2, ybr);
        push_xy_2(&mut d, " Q", x2, yb);
        push_xy_2(&mut d, " ", x2r, yb);
        push_xy_2(&mut d, " L", xr, yb);
        push_xy_2(&mut d, " Q", x, yb);
        push_xy_2(&mut d, " ", x, ybr);
        d.push_str(" Z");
    }
    d
}

/// Generates a rounded-right horizontal bar SVG path.
/// Returns an empty string for non-finite inputs or sub-half-pixel dimensions.
pub fn rounded_right_bar_path(x: f64, y: f64, w: f64, h: f64, radius: f64) -> String {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || !radius.is_finite() {
        return String::new();
    }
    if w < 0.5 || h < 0.5 {
        return String::new();
    }
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let mut d = String::with_capacity(112);
    let x2 = x + w;
    let x2r = x2 - r;
    let yr = y + r;
    let y2 = y + h;
    let y2r = y2 - r;
    push_xy_2(&mut d, "M", x, y);
    push_xy_2(&mut d, " L", x2r, y);
    push_xy_2(&mut d, " Q", x2, y);
    push_xy_2(&mut d, " ", x2, yr);
    push_xy_2(&mut d, " L", x2, y2r);
    push_xy_2(&mut d, " Q", x2, y2);
    push_xy_2(&mut d, " ", x2r, y2);
    push_xy_2(&mut d, " L", x, y2);
    d.push_str(" Z");
    d
}

/// Generates a Pie or Donut annular sector SVG path (degrees clockwise from 12 o'clock).
/// Returns an empty string for non-finite inputs or non-positive outer radius.
pub fn donut_arc_path(
    cx: f64,
    cy: f64,
    inner_r: f64,
    outer_r: f64,
    start_deg: f64,
    end_deg: f64,
) -> String {
    if !cx.is_finite()
        || !cy.is_finite()
        || !inner_r.is_finite()
        || !outer_r.is_finite()
        || !start_deg.is_finite()
        || !end_deg.is_finite()
        || end_deg <= start_deg
        || outer_r <= 0.0
        || inner_r >= outer_r
    {
        return String::new();
    }
    let sweep = (end_deg - start_deg).clamp(0.01, 360.0);
    let mut d = String::with_capacity(128);
    if sweep >= 359.9 {
        // Two 180° semicircular arcs prevent SVG F.6.2 omission when endpoints round equal
        // at small radii (e.g. r <= 28.6).
        let (s_sin, s_cos) = (start_deg - 90.0).to_radians().sin_cos();
        let x1 = cx + outer_r * s_cos;
        let y1 = cy + outer_r * s_sin;
        let xm = cx - outer_r * s_cos;
        let ym = cy - outer_r * s_sin;
        push_xy_2(&mut d, "M", x1, y1);
        push_xy_2(&mut d, " A", outer_r, outer_r);
        d.push_str(" 0 1 1 ");
        push_f64_2(&mut d, xm);
        d.push(' ');
        push_f64_2(&mut d, ym);
        push_xy_2(&mut d, " A", outer_r, outer_r);
        d.push_str(" 0 1 1 ");
        push_f64_2(&mut d, x1);
        d.push(' ');
        push_f64_2(&mut d, y1);
        d.push_str(" Z");
        if inner_r > 0.5 {
            let ix1 = cx + inner_r * s_cos;
            let iy1 = cy + inner_r * s_sin;
            let ixm = cx - inner_r * s_cos;
            let iym = cy - inner_r * s_sin;
            push_xy_2(&mut d, " M", ix1, iy1);
            push_xy_2(&mut d, " A", inner_r, inner_r);
            d.push_str(" 0 1 0 ");
            push_f64_2(&mut d, ixm);
            d.push(' ');
            push_f64_2(&mut d, iym);
            push_xy_2(&mut d, " A", inner_r, inner_r);
            d.push_str(" 0 1 0 ");
            push_f64_2(&mut d, ix1);
            d.push(' ');
            push_f64_2(&mut d, iy1);
            d.push_str(" Z");
        }
        return d;
    }

    let (s_sin, s_cos) = (start_deg - 90.0).to_radians().sin_cos();
    let (e_sin, e_cos) = (start_deg + sweep - 90.0).to_radians().sin_cos();
    let large = if sweep > 180.0 { 1 } else { 0 };

    let x1 = cx + outer_r * s_cos;
    let y1 = cy + outer_r * s_sin;
    let x2 = cx + outer_r * e_cos;
    let y2 = cy + outer_r * e_sin;

    if inner_r <= 0.5 {
        push_xy_2(&mut d, "M", cx, cy);
        push_xy_2(&mut d, " L", x1, y1);
        push_xy_2(&mut d, " A", outer_r, outer_r);
        d.push_str(if large == 1 { " 0 1 1 " } else { " 0 0 1 " });
        push_f64_2(&mut d, x2);
        d.push(' ');
        push_f64_2(&mut d, y2);
        d.push_str(" Z");
    } else {
        let ix1 = cx + inner_r * e_cos;
        let iy1 = cy + inner_r * e_sin;
        let ix2 = cx + inner_r * s_cos;
        let iy2 = cy + inner_r * s_sin;
        push_xy_2(&mut d, "M", x1, y1);
        push_xy_2(&mut d, " A", outer_r, outer_r);
        d.push_str(if large == 1 { " 0 1 1 " } else { " 0 0 1 " });
        push_f64_2(&mut d, x2);
        d.push(' ');
        push_f64_2(&mut d, y2);
        push_xy_2(&mut d, " L", ix1, iy1);
        push_xy_2(&mut d, " A", inner_r, inner_r);
        d.push_str(if large == 1 { " 0 1 0 " } else { " 0 0 0 " });
        push_f64_2(&mut d, ix2);
        d.push(' ');
        push_f64_2(&mut d, iy2);
        d.push_str(" Z");
    }
    d
}
