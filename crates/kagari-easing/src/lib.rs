//! Zero-dependency easing curves, linear interpolation, and cubic-bezier timing functions.

#[inline]
pub fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[inline]
pub fn ease_in_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

#[inline]
pub fn ease_out_back(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    const C1: f64 = 1.70158;
    const C3: f64 = C1 + 1.0;
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

/// Evaluates a 1D cubic Bezier easing curve with control points `(x1, y1)` and `(x2, y2)` at progress `x in [0, 1]`.
pub fn cubic_bezier_ease(x: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample_x = |t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t
    };
    let sample_y = |t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t
    };
    let mut lo = 0.0;
    let mut hi = 1.0;
    let mut t = x;
    for _ in 0..14 {
        t = 0.5 * (lo + hi);
        if sample_x(t) < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    sample_y(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_endpoints_and_midpoint_behave() {
        assert_eq!(cubic_bezier_ease(0.0, 0.42, 0.0, 0.58, 1.0), 0.0);
        assert_eq!(cubic_bezier_ease(1.0, 0.42, 0.0, 0.58, 1.0), 1.0);
        let mid = cubic_bezier_ease(0.5, 0.42, 0.0, 0.58, 1.0);
        assert!((mid - 0.5).abs() < 0.02);
    }

    #[test]
    fn ease_out_back_overshoots_before_settling() {
        assert!(ease_out_back(0.7) > 1.0);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
    }
}
