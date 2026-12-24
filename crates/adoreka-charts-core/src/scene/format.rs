//! Unified compact number formatting and value formatter callbacks (`ValueFormatter`).

use std::fmt;
use std::sync::Arc;

/// Compact human-readable number formatter with `k` (starting at `|v| >= 10,000` so 4-digit years
/// and counts remain exact), `M`, `B`, `T` suffixes, rounding-boundary promotion
/// (`999_999 -> "1.0M"`), `-0.0` normalization, small-decimal precision
/// (`0.001 -> "0.001"`, `0.0001 -> "0.0001"`), and scientific notation below `1e-4`.
pub fn format_compact_number(val: f64) -> String {
    if !val.is_finite() {
        return "0".to_string();
    }
    let val = if val.abs() < 1e-12 { 0.0 } else { val };
    let abs = val.abs();
    if abs >= 1e15 {
        format!("{val:.2e}")
    } else if abs >= 999_950_000_000.0 {
        format!("{:.1}T", val / 1e12)
    } else if abs >= 999_950_000.0 {
        format!("{:.1}B", val / 1e9)
    } else if abs >= 999_950.0 {
        format!("{:.1}M", val / 1e6)
    } else if abs >= 9_999.95 {
        format!("{:.1}k", val / 1e3)
    } else if (val - val.round()).abs() < 1e-6 {
        let rounded = val.round() as i64;
        format!("{rounded}")
    } else if abs > 0.0 && abs < 1e-4 {
        format!("{val:.2e}")
    } else if abs < 1e-3 {
        let s = format!("{val:.4}");
        if s == "-0.0000" {
            "0.0000".to_string()
        } else {
            s
        }
    } else if abs < 0.1 {
        let s = format!("{val:.3}");
        if s == "-0.000" {
            "0.000".to_string()
        } else {
            s
        }
    } else {
        let s = format!("{val:.1}");
        if s == "-0.0" { "0.0".to_string() } else { s }
    }
}

#[derive(Clone)]
enum FormatterKind {
    Compact,
    Fixed(u8),
    Affixed {
        prefix: Option<Arc<str>>,
        base: Box<FormatterKind>,
        suffix: Option<Arc<str>>,
    },
    Custom(Arc<dyn Fn(f64) -> String + Send + Sync>),
}

impl FormatterKind {
    fn format_value(&self, value: f64) -> String {
        match self {
            Self::Compact => format_compact_number(value),
            Self::Fixed(d) => {
                if !value.is_finite() {
                    return "0".to_string();
                }
                let v = if value.abs() < 1e-12 { 0.0 } else { value };
                let s = format!("{v:.*}", (*d).min(12) as usize);
                if let Some(rest) = s.strip_prefix('-')
                    && rest.bytes().all(|b| b == b'0' || b == b'.')
                {
                    return rest.to_string();
                }
                s
            }
            Self::Affixed {
                prefix,
                base,
                suffix,
            } => {
                let inner = base.format_value(value);
                let p = prefix.as_deref().unwrap_or("");
                let s = suffix.as_deref().unwrap_or("");
                let mut out = String::with_capacity(p.len() + inner.len() + s.len());
                out.push_str(p);
                out.push_str(&inner);
                out.push_str(s);
                out
            }
            Self::Custom(f) => f(value),
        }
    }

    fn eq_kind(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Compact, Self::Compact) => true,
            (Self::Fixed(a), Self::Fixed(b)) => a == b,
            (
                Self::Affixed {
                    prefix: p1,
                    base: b1,
                    suffix: s1,
                },
                Self::Affixed {
                    prefix: p2,
                    base: b2,
                    suffix: s2,
                },
            ) => p1 == p2 && b1.eq_kind(b2) && s1 == s2,
            (Self::Custom(a), Self::Custom(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Configurable numeric value formatter supporting built-in compact/fixed/affix presets
/// (composable via [`Self::with_prefix`] and [`Self::with_suffix`] with value equality) and
/// custom callbacks (`Fn(f64) -> String`, compared by `Arc` pointer identity) so `SceneConfig`
/// and Dioxus `ReadSignal` remain `Clone + PartialEq`.
#[derive(Clone)]
pub struct ValueFormatter(FormatterKind);

impl ValueFormatter {
    /// Creates a new custom numeric formatter callback.
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(f64) -> String + Send + Sync + 'static,
    {
        Self(FormatterKind::Custom(Arc::new(f)))
    }

    /// Compact formatter matching [`format_compact_number`].
    pub const fn compact() -> Self {
        Self(FormatterKind::Compact)
    }

    /// Fixed decimal-place formatter (clamped to `0..=12` decimal places).
    pub const fn fixed(decimals: u8) -> Self {
        Self(FormatterKind::Fixed(decimals))
    }

    /// Prepends `prefix` to compact-formatted numbers (e.g. `"$"` -> `"$12.5k"`).
    pub fn prefix(prefix: impl Into<Arc<str>>) -> Self {
        Self::compact().with_prefix(prefix)
    }

    /// Appends `suffix` to compact-formatted numbers (e.g. `"%"` -> `"42.5%"`).
    pub fn suffix(suffix: impl Into<Arc<str>>) -> Self {
        Self::compact().with_suffix(suffix)
    }

    /// Returns a new formatter that prepends `prefix` to this formatter's output while
    /// preserving value-based `PartialEq`.
    #[must_use]
    pub fn with_prefix(self, prefix: impl Into<Arc<str>>) -> Self {
        let p = prefix.into();
        match self.0 {
            FormatterKind::Affixed {
                prefix: existing,
                base,
                suffix,
            } => {
                let merged = match existing {
                    Some(prev) => Arc::from(format!("{p}{prev}")),
                    None => p,
                };
                Self(FormatterKind::Affixed {
                    prefix: Some(merged),
                    base,
                    suffix,
                })
            }
            base => Self(FormatterKind::Affixed {
                prefix: Some(p),
                base: Box::new(base),
                suffix: None,
            }),
        }
    }

    /// Returns a new formatter that appends `suffix` to this formatter's output while
    /// preserving value-based `PartialEq`.
    #[must_use]
    pub fn with_suffix(self, suffix: impl Into<Arc<str>>) -> Self {
        let s = suffix.into();
        match self.0 {
            FormatterKind::Affixed {
                prefix,
                base,
                suffix: existing,
            } => {
                let merged = match existing {
                    Some(prev) => Arc::from(format!("{prev}{s}")),
                    None => s,
                };
                Self(FormatterKind::Affixed {
                    prefix,
                    base,
                    suffix: Some(merged),
                })
            }
            base => Self(FormatterKind::Affixed {
                prefix: None,
                base: Box::new(base),
                suffix: Some(s),
            }),
        }
    }

    /// Formats a numeric value using this formatter.
    #[inline]
    pub fn format(&self, value: f64) -> String {
        self.0.format_value(value)
    }
}

impl fmt::Debug for ValueFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            FormatterKind::Compact => f.write_str("ValueFormatter(Compact)"),
            FormatterKind::Fixed(d) => f.debug_tuple("ValueFormatter::Fixed").field(d).finish(),
            FormatterKind::Affixed {
                prefix,
                base,
                suffix,
            } => f
                .debug_struct("ValueFormatter::Affixed")
                .field("prefix", prefix)
                .field("base", &ValueFormatter(base.as_ref().clone()))
                .field("suffix", suffix)
                .finish(),
            FormatterKind::Custom(_) => f.write_str("ValueFormatter(<fn>)"),
        }
    }
}

impl PartialEq for ValueFormatter {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_kind(&other.0)
    }
}

/// Formats `v` using `formatter` if present, otherwise [`format_compact_number`].
#[inline]
pub(crate) fn format_opt(formatter: Option<&ValueFormatter>, v: f64) -> String {
    match formatter {
        Some(f) => f.format(v),
        None => format_compact_number(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_number_handles_boundaries_small_decimals_sci_b_and_t() {
        assert_eq!(format_compact_number(0.0), "0");
        assert_eq!(format_compact_number(-0.0), "0");
        assert_eq!(format_compact_number(-0.0000001), "0");
        assert_eq!(format_compact_number(0.00005), "5.00e-5");
        assert_eq!(format_compact_number(0.0001), "0.0001");
        assert_eq!(format_compact_number(0.001), "0.001");
        assert_eq!(format_compact_number(-0.01), "-0.010");
        assert_eq!(format_compact_number(1_500.0), "1500");
        assert_eq!(format_compact_number(9_999.99), "10.0k");
        assert_eq!(format_compact_number(15_000.0), "15.0k");
        assert_eq!(format_compact_number(999_999.0), "1.0M");
        assert_eq!(format_compact_number(2_500_000.0), "2.5M");
        assert_eq!(format_compact_number(999_950_000.0), "1.0B");
        assert_eq!(format_compact_number(1_000_000_000.0), "1.0B");
        assert_eq!(format_compact_number(3_400_000_000_000.0), "3.4T");
        assert_eq!(format_compact_number(f64::NAN), "0");
        assert_eq!(format_compact_number(f64::INFINITY), "0");
    }

    #[test]
    fn value_formatter_presets_and_equality() {
        assert_eq!(ValueFormatter::compact(), ValueFormatter::compact());
        assert_eq!(ValueFormatter::fixed(2), ValueFormatter::fixed(2));
        assert_ne!(ValueFormatter::fixed(1), ValueFormatter::fixed(2));
        assert_eq!(ValueFormatter::prefix("$"), ValueFormatter::prefix("$"));
        assert_eq!(ValueFormatter::suffix("%"), ValueFormatter::suffix("%"));

        assert_eq!(ValueFormatter::fixed(2).format(3.5), "3.50");
        assert_eq!(ValueFormatter::fixed(2).format(-0.0001), "0.00");
        assert_eq!(ValueFormatter::prefix("$").format(12_500.0), "$12.5k");
        assert_eq!(ValueFormatter::suffix("%").format(42.5), "42.5%");

        let a = ValueFormatter::new(|v| format!("x={v}"));
        let b = a.clone();
        let c = ValueFormatter::new(|v| format!("x={v}"));
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.format(2.0), "x=2");
    }
}
