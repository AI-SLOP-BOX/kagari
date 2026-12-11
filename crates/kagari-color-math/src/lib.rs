//! Zero-dependency color science primitives (BT.709 luma/chroma, sRGB, Lift/Gamma/Gain).

/// Computes BT.709 relative luminance from linear/normalized RGB in `[0.0, 1.0]`.
#[inline]
pub fn bt709_luma(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Computes BT.709 `(Cb, Cr)` chroma coordinates in `[-0.5, 0.5]` for vectorscope plotting.
#[inline]
pub fn bt709_cb_cr(r: f64, g: f64, b: f64) -> (f64, f64) {
    let cb = -0.1146 * r - 0.3854 * g + 0.5 * b;
    let cr = 0.5 * r - 0.4542 * g - 0.0458 * b;
    (cb, cr)
}

/// Converts an sRGB channel value in `[0.0, 1.0]` to linear light.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a linear light channel value in `[0.0, 1.0]` to sRGB.
#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    let clamped = c.max(0.0);
    if clamped <= 0.0031308 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    }
}

/// Applies standard Lift / Gamma / Gain grading to a single channel value.
#[inline]
pub fn apply_lift_gamma_gain(v: f32, lift: f32, gamma: f32, gain: f32) -> f32 {
    let lifted = (v + lift * (1.0 - v)).max(0.0);
    let safe_gamma = gamma.max(0.05);
    let gamma_applied = lifted.powf(1.0 / safe_gamma);
    (gamma_applied * gain).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bt709_white_has_zero_chroma_and_unit_luma() {
        let (cb, cr) = bt709_cb_cr(1.0, 1.0, 1.0);
        assert!(cb.abs() < 1e-4);
        assert!(cr.abs() < 1e-4);
        assert!((bt709_luma(1.0, 1.0, 1.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn srgb_roundtrip_is_accurate() {
        for v in [0.0_f32, 0.02, 0.25, 0.5, 0.85, 1.0] {
            let rt = linear_to_srgb(srgb_to_linear(v));
            assert!((rt - v).abs() < 1e-5);
        }
    }

    #[test]
    fn identity_lift_gamma_gain_preserves_signal() {
        for v in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            assert!((apply_lift_gamma_gain(v, 0.0, 1.0, 1.0) - v).abs() < 1e-6);
        }
    }
}
