//! DaVinci-grade secondary color grading tools:
//! - HSL Qualifier (hue/saturation/luminance key with soft falloff)
//! - Power Window (ellipse / rectangle spatial matte with feather & rotation)
//! - 3D `.cube` LUT exporters for ColorWheelGradeParams and Film Emulation

use crate::core::color_wheel_gpu::{apply_color_wheel_grade_cpu, ColorWheelGradeParams};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HslQualifier {
    pub enabled: bool,
    /// Center hue in degrees `[0, 360)`.
    pub hue_center: f32,
    /// Half-width of hue selection in degrees `(0, 180]`.
    pub hue_width: f32,
    /// Hue falloff softness in degrees.
    pub hue_softness: f32,
    /// Minimum & maximum saturation `[0, 1]`.
    pub sat_min: f32,
    pub sat_max: f32,
    pub sat_softness: f32,
    /// Minimum & maximum luminance `[0, 1]`.
    pub luma_min: f32,
    pub luma_max: f32,
    pub luma_softness: f32,
    pub invert: bool,
}

impl Default for HslQualifier {
    fn default() -> Self {
        Self {
            enabled: false,
            hue_center: 30.0,
            hue_width: 30.0,
            hue_softness: 12.0,
            sat_min: 0.15,
            sat_max: 1.0,
            sat_softness: 0.08,
            luma_min: 0.05,
            luma_max: 0.95,
            luma_softness: 0.08,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerWindowShape {
    Ellipse,
    Rectangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PowerWindow {
    pub enabled: bool,
    pub shape: PowerWindowShape,
    /// Normalized center `[0, 1]` in frame coordinates.
    pub center: [f32; 2],
    /// Normalized half-extents `(rx, ry)` in frame coordinates.
    pub radius: [f32; 2],
    pub rotation_deg: f32,
    pub feather: f32,
    pub invert: bool,
}

impl Default for PowerWindow {
    fn default() -> Self {
        Self {
            enabled: false,
            shape: PowerWindowShape::Ellipse,
            center: [0.5, 0.5],
            radius: [0.35, 0.35],
            rotation_deg: 0.0,
            feather: 0.1,
            invert: false,
        }
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = 0.5 * (max + min);
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-6)
    } else {
        d / (max + min).max(1e-6)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

fn range_matte(val: f32, min_v: f32, max_v: f32, soft: f32) -> f32 {
    let s = soft.max(0.0);
    let lo = smoothstep(min_v - s, min_v, val);
    let hi = 1.0 - smoothstep(max_v, max_v + s, val);
    (lo * hi).clamp(0.0, 1.0)
}

impl HslQualifier {
    pub fn eval_matte(&self, r: f32, g: f32, b: f32) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        let (h, s, l) = rgb_to_hsl(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
        let mut dh = (h - self.hue_center.rem_euclid(360.0)).abs();
        if dh > 180.0 {
            dh = 360.0 - dh;
        }
        let hw = self.hue_width.max(0.0);
        let hs = self.hue_softness.max(0.0);
        let hue_m = 1.0 - smoothstep(hw, hw + hs, dh);
        let sat_m = range_matte(s, self.sat_min, self.sat_max, self.sat_softness);
        let lum_m = range_matte(l, self.luma_min, self.luma_max, self.luma_softness);
        let m = (hue_m * sat_m * lum_m).clamp(0.0, 1.0);
        if self.invert {
            1.0 - m
        } else {
            m
        }
    }
}

impl PowerWindow {
    pub fn eval_matte(&self, u: f32, v: f32) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        let rad = self.rotation_deg.to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        let dx = u - self.center[0];
        let dy = v - self.center[1];
        let lx = dx * cos_r + dy * sin_r;
        let ly = -dx * sin_r + dy * cos_r;
        let rx = self.radius[0].abs().max(1e-4);
        let ry = self.radius[1].abs().max(1e-4);
        let dist = match self.shape {
            PowerWindowShape::Ellipse => ((lx / rx).powi(2) + (ly / ry).powi(2)).sqrt(),
            PowerWindowShape::Rectangle => (lx.abs() / rx).max(ly.abs() / ry),
        };
        let f = self.feather.max(0.0);
        let m = 1.0 - smoothstep(1.0 - f * 0.5, 1.0 + f * 0.5, dist);
        if self.invert {
            1.0 - m
        } else {
            m
        }
    }
}

/// Applies `grade` selectively using the combined HSL qualifier and Power Window matte.
pub fn apply_qualified_grade_rgba8(
    width: u32,
    height: u32,
    rgba8: &mut [u8],
    grade: &ColorWheelGradeParams,
    qualifier: &HslQualifier,
    window: &PowerWindow,
) {
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if expected == 0 || rgba8.len() != expected {
        return;
    }
    let mut graded_f32: Vec<f32> = rgba8.iter().map(|&b| f32::from(b) / 255.0).collect();
    apply_color_wheel_grade_cpu(&mut graded_f32, grade);

    let wf = width.max(1) as f32;
    let hf = height.max(1) as f32;
    for y in 0..height {
        let v = (y as f32 + 0.5) / hf;
        for x in 0..width {
            let u = (x as f32 + 0.5) / wf;
            let idx = ((y * width + x) as usize) * 4;
            let sr = f32::from(rgba8[idx]) / 255.0;
            let sg = f32::from(rgba8[idx + 1]) / 255.0;
            let sb = f32::from(rgba8[idx + 2]) / 255.0;
            let sa = f32::from(rgba8[idx + 3]) / 255.0;
            let m = (qualifier.eval_matte(sr, sg, sb) * window.eval_matte(u, v)).clamp(0.0, 1.0);
            for (c, orig) in [sr, sg, sb, sa].into_iter().enumerate() {
                let blended = orig + (graded_f32[idx + c] - orig) * m;
                rgba8[idx + c] = (blended.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
}

/// Generates an Adobe/DaVinci `.cube` 3D LUT string from `ColorWheelGradeParams`.
pub fn export_color_wheel_to_cube_lut(
    params: &ColorWheelGradeParams,
    lut_size: usize,
    title: &str,
) -> String {
    let size = lut_size.clamp(2, 65);
    let mut out = String::with_capacity(size * size * size * 24 + 128);
    let _ = writeln!(out, "TITLE \"{}\"", title.replace('"', "'"));
    let _ = writeln!(out, "LUT_3D_SIZE {size}");
    let _ = writeln!(out, "DOMAIN_MIN 0.0 0.0 0.0");
    let _ = writeln!(out, "DOMAIN_MAX 1.0 1.0 1.0");
    let denom = (size - 1) as f32;
    let mut pixel = [0.0_f32; 4];
    for b in 0..size {
        let fb = b as f32 / denom;
        for g in 0..size {
            let fg = g as f32 / denom;
            for r in 0..size {
                pixel[0] = r as f32 / denom;
                pixel[1] = fg;
                pixel[2] = fb;
                pixel[3] = 1.0;
                apply_color_wheel_grade_cpu(&mut pixel, params);
                let _ = writeln!(
                    out,
                    "{:.6} {:.6} {:.6}",
                    pixel[0].clamp(0.0, 1.0),
                    pixel[1].clamp(0.0, 1.0),
                    pixel[2].clamp(0.0, 1.0)
                );
            }
        }
    }
    out
}

/// Generates a 3D LUT that matches the Film Emulation grade used by the
/// Color workspace's Lift / Gamma / Gain wheels.
pub fn export_film_emulation_to_cube_lut(
    lift: f32,
    gamma: f32,
    gain: f32,
    hue_shift_deg: f32,
    lut_size: usize,
    title: &str,
) -> String {
    let size = lut_size.clamp(2, 65);
    let mut out = String::with_capacity(size * size * size * 24 + 128);
    let _ = writeln!(out, "TITLE \"{}\"", title.replace('"', "'"));
    let _ = writeln!(out, "LUT_3D_SIZE {size}");
    let _ = writeln!(out, "DOMAIN_MIN 0.0 0.0 0.0");
    let _ = writeln!(out, "DOMAIN_MAX 1.0 1.0 1.0");
    let denom = (size - 1) as f32;
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let mut pixel = [
                    (r as f32 / denom * 255.0).round() as u8,
                    (g as f32 / denom * 255.0).round() as u8,
                    (b as f32 / denom * 255.0).round() as u8,
                    255,
                ];
                crate::core::ae_effects_pack_v20::apply_film_emulation(
                    &mut pixel,
                    lift,
                    gamma.max(0.01),
                    gain.max(0.0),
                    hue_shift_deg,
                );
                let _ = writeln!(
                    out,
                    "{:.6} {:.6} {:.6}",
                    f32::from(pixel[0]) / 255.0,
                    f32::from(pixel[1]) / 255.0,
                    f32::from(pixel[2]) / 255.0,
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_qualifier_and_power_window_isolate_target_pixels() {
        let mut img = vec![
            255, 20, 20, 255, // red inside center-ish left
            20, 20, 255, 255, // blue inside right
        ];
        let grade = ColorWheelGradeParams {
            saturation: 0.0,
            ..Default::default()
        };
        let qualifier = HslQualifier {
            enabled: true,
            hue_center: 0.0,
            hue_width: 25.0,
            hue_softness: 10.0,
            sat_min: 0.2,
            sat_max: 1.0,
            sat_softness: 0.05,
            luma_min: 0.1,
            luma_max: 0.9,
            luma_softness: 0.05,
            invert: false,
        };
        let window = PowerWindow {
            enabled: true,
            shape: PowerWindowShape::Ellipse,
            center: [0.25, 0.5],
            radius: [0.3, 0.5],
            rotation_deg: 0.0,
            feather: 0.05,
            invert: false,
        };
        apply_qualified_grade_rgba8(2, 1, &mut img, &grade, &qualifier, &window);
        // Red pixel selected & desaturated -> R≈G≈B
        assert!((img[0] as i32 - img[1] as i32).abs() <= 4);
        // Blue pixel untouched
        assert_eq!(&img[4..8], &[20, 20, 255, 255]);
    }

    #[test]
    fn cube_lut_export_writes_valid_3d_header_and_entries() {
        let params = ColorWheelGradeParams {
            contrast: 1.15,
            saturation: 1.1,
            ..Default::default()
        };
        let cube = export_color_wheel_to_cube_lut(&params, 4, "Kagari Pro Look");
        assert!(cube.contains("TITLE \"Kagari Pro Look\""));
        assert!(cube.contains("LUT_3D_SIZE 4"));
        let data_lines = cube
            .lines()
            .filter(|l| {
                !l.is_empty()
                    && !l.starts_with("TITLE")
                    && !l.starts_with("LUT_")
                    && !l.starts_with("DOMAIN_")
            })
            .count();
        assert_eq!(data_lines, 4 * 4 * 4);
    }

    #[test]
    fn film_emulation_cube_matches_the_selected_layer_grade() {
        let (lift, gamma, gain, hue_shift) = (0.08, 1.2, 1.1, 12.0);
        let cube = export_film_emulation_to_cube_lut(lift, gamma, gain, hue_shift, 3, "Main Title");
        assert!(cube.contains("TITLE \"Main Title\""));
        assert!(cube.contains("LUT_3D_SIZE 3"));

        // .cube data is ordered blue, then green, then red. Compare the
        // middle sample against the same Film Emulation kernel used by render.
        let middle = cube.lines().nth(4 + 13).expect("middle LUT sample");
        let values = middle
            .split_whitespace()
            .map(|value| value.parse::<f32>().expect("numeric LUT value"))
            .collect::<Vec<_>>();
        let mut expected = [128, 128, 128, 255];
        crate::core::ae_effects_pack_v20::apply_film_emulation(
            &mut expected,
            lift,
            gamma,
            gain,
            hue_shift,
        );
        for (actual, expected) in values.iter().zip(expected) {
            assert!((actual - f32::from(expected) / 255.0).abs() < 1e-6);
        }
    }
}
