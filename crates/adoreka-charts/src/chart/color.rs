//! Pure-Rust CSS color parsing, alpha mixing (`rgba()` / `color-mix()`), and light/dark-safe
//! contrasting surface resolution shared by Canvas2D rendering, PNG export, and unit tests.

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
            && hex.is_ascii()
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            )
        {
            return format!("rgba({r}, {g}, {b}, {a:.3})");
        }
        if hex.len() == 3
            && hex.is_ascii()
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
        if hex.len() == 6 && hex.is_ascii() {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()? as f64;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()? as f64;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()? as f64;
            return Some((r, g, b));
        }
        if hex.len() == 3 && hex.is_ascii() {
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
        let channels = inner.split('/').next().unwrap_or(inner).trim();
        let mut it = if channels.contains(',') {
            channels.split(',').map(str::trim).collect::<Vec<_>>()
        } else {
            channels.split_whitespace().collect::<Vec<_>>()
        }
        .into_iter();
        let r = it.next()?.parse::<f64>().ok()?;
        let g = it.next()?.parse::<f64>().ok()?;
        let b = it.next()?.parse::<f64>().ok()?;
        return Some((r, g, b));
    }
    None
}

#[cfg(any(all(target_arch = "wasm32", feature = "canvas"), test))]
fn is_opaque_css_bg(color: &str) -> bool {
    let trimmed = color.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("transparent") {
        return false;
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut parts = inner.split(',').map(str::trim);
        if let Some(a_str) = parts.nth(3)
            && let Ok(a) = a_str.parse::<f64>()
        {
            return a > 0.05;
        }
    }
    true
}

/// Picks a readable surface fill color for PNG export when `--dx-chart-surface` is unset or
/// transparent, using foreground luminance to distinguish light vs dark themes.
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
        assert_eq!(
            pick_contrasting_surface_color(Some("#111114"), Some("rgb(255, 255, 255)"), "#000"),
            "#111114"
        );
        assert_eq!(
            pick_contrasting_surface_color(None, Some("rgb(248, 250, 252)"), "rgb(15, 23, 42)"),
            "rgb(248, 250, 252)"
        );
        assert_eq!(
            pick_contrasting_surface_color(None, Some("rgba(0, 0, 0, 0)"), "rgb(15, 23, 42)"),
            "#ffffff"
        );
        assert_eq!(
            pick_contrasting_surface_color(None, Some("transparent"), "rgb(250, 250, 250)"),
            "#09090b"
        );
        // CSS Color 4 space-separated rgb() and non-ASCII hex safety (no UTF-8 slice panic).
        assert_eq!(
            pick_contrasting_surface_color(None, Some("transparent"), "rgb(15 23 42)"),
            "#ffffff"
        );
        assert_eq!(
            mix_color_with_alpha("#aébcd", 0.5),
            "color-mix(in srgb, #aébcd 50.0%, transparent)"
        );
        assert_eq!(
            pick_contrasting_surface_color(None, Some("transparent"), "#aébcd"),
            "#09090b"
        );
    }
}
