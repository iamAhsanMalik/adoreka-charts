//! Safe zero-allocation fixed-point coordinate formatters for SVG paths (zero `unsafe`).

use std::fmt::Write as _;

/// Formats `val` with `PLACES` decimal digits into `out` without heap allocation or `unsafe`.
/// Falls back to `core::fmt` for non-finite values or magnitudes exceeding safe `i64` scaling.
#[inline]
pub(crate) fn push_fixed<const PLACES: u8>(out: &mut String, val: f64) {
    let (scale, int_scale, max_abs): (f64, u64, f64) = match PLACES {
        0 => (1.0, 1, 1e15),
        1 => (10.0, 10, 1e14),
        2 => (100.0, 100, 1e13),
        _ => {
            let _ = write!(out, "{val:.*}", PLACES as usize);
            return;
        }
    };
    if !val.is_finite() || val.abs() > max_abs {
        let _ = write!(out, "{val:.*}", PLACES as usize);
        return;
    }
    let scaled = (val * scale).round() as i64;
    if scaled < 0 {
        out.push('-');
    }
    let abs = scaled.unsigned_abs();
    let int_part = abs / int_scale;
    let mut frac = abs % int_scale;

    let mut buf = [0u8; 24];
    let mut pos = buf.len();
    if PLACES > 0 {
        for _ in 0..PLACES {
            pos -= 1;
            buf[pos] = b'0' + (frac % 10) as u8;
            frac /= 10;
        }
        pos -= 1;
        buf[pos] = b'.';
    }

    let mut n = int_part;
    if n == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            buf[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    if let Ok(s) = std::str::from_utf8(&buf[pos..]) {
        out.push_str(s);
    }
}

/// Fast safe fixed-point formatter (`2` decimal places, e.g. `123.45`) for SVG paths.
#[inline]
pub(crate) fn push_f64_2(out: &mut String, val: f64) {
    push_fixed::<2>(out, val);
}

/// Fast safe fixed-point formatter (`1` decimal place, e.g. `123.4`) for WorldMap paths.
#[cfg(feature = "world-map")]
#[inline]
pub(crate) fn push_f64_1(out: &mut String, val: f64) {
    push_fixed::<1>(out, val);
}

#[inline]
pub(crate) fn push_xy_2(out: &mut String, prefix: &str, x: f64, y: f64) {
    out.push_str(prefix);
    push_f64_2(out, x);
    out.push(' ');
    push_f64_2(out, y);
}
