//! Shared coordinate transform converting element-local pointer pixels into logical SVG
//! `viewBox` user units under `preserveAspectRatio="xMidYMid meet"`, plus deterministic
//! hydration-safe DOM instance ID derivation from Dioxus `ScopeId`.

use std::hash::{Hash, Hasher};

struct FnvHasher(u64);

impl Hasher for FnvHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x1000_0000_01b3);
        }
    }
}

/// Derives a deterministic, process-independent instance ID from the current Dioxus `ScopeId`
/// (identical across SSR and WASM hydration without global atomic counters).
pub(crate) fn deterministic_scope_id(prefix: char) -> String {
    let mut h = FnvHasher(0xcbf2_9ce4_8422_2325);
    dioxus::dioxus_vdom::current_scope_id().hash(&mut h);
    format!("{prefix}{:x}", h.finish())
}

/// Precomputed letterbox scale and offset between an element's CSS client rect and an SVG
/// `viewBox` coordinate space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ViewBoxTransform {
    pub origin_x: f64,
    pub origin_y: f64,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub valid: bool,
}

impl ViewBoxTransform {
    /// Builds a transform from an optional `(origin_x, origin_y, width, height)` client rect
    /// and the logical scene `(scene_w, scene_h)`.
    #[inline]
    pub fn from_rect(rect: Option<(f64, f64, f64, f64)>, scene_w: f64, scene_h: f64) -> Self {
        if let Some((ox_r, oy_r, rw, rh)) = rect
            && rw > 1.0
            && rh > 1.0
            && scene_w > 0.0
            && scene_h > 0.0
            && rw.is_finite()
            && rh.is_finite()
        {
            let scale = (rw / scene_w).min(rh / scene_h).max(1e-6);
            let offset_x = (rw - scene_w * scale) * 0.5;
            let offset_y = (rh - scene_h * scale) * 0.5;
            Self {
                origin_x: ox_r,
                origin_y: oy_r,
                scale,
                offset_x,
                offset_y,
                valid: true,
            }
        } else {
            Self {
                origin_x: 0.0,
                origin_y: 0.0,
                scale: 1.0,
                offset_x: 0.0,
                offset_y: 0.0,
                valid: false,
            }
        }
    }

    /// Maps element-local `(ex, ey)` CSS pixels into logical viewBox coordinates.
    #[inline]
    pub fn element_to_viewbox(self, ex: f64, ey: f64) -> (f64, f64) {
        if self.valid {
            (
                (ex - self.offset_x) / self.scale,
                (ey - self.offset_y) / self.scale,
            )
        } else {
            (ex, ey)
        }
    }

    /// Maps viewport `(client_x, client_y)` pixels into logical viewBox coordinates.
    #[cfg(any(feature = "world-map", test))]
    #[inline]
    pub fn client_to_viewbox(self, client_x: f64, client_y: f64) -> (f64, f64) {
        if self.valid {
            self.element_to_viewbox(client_x - self.origin_x, client_y - self.origin_y)
        } else {
            (client_x, client_y)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ViewBoxTransform;

    #[test]
    fn letterboxed_transform_inverts_element_and_client_coords() {
        let tf = ViewBoxTransform::from_rect(Some((100.0, 50.0, 800.0, 200.0)), 400.0, 200.0);
        assert!(tf.valid);
        // scale = min(2.0, 1.0) = 1.0, offset_x = (800 - 400) / 2 = 200
        assert_eq!(tf.element_to_viewbox(200.0, 100.0), (0.0, 100.0));
        assert_eq!(tf.client_to_viewbox(300.0, 150.0), (0.0, 100.0));
    }
}
