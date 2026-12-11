use super::types::{checked_text_dimensions, zeroed_text_bitmap};
use super::{apply_faux_bitmap_style, styled_text_input, FauxTextStyle, FontRasterizer};

impl FontRasterizer {
    /// Rasterizes text in vertical top-to-bottom, right-to-left columns.
    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_vertical(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        if !font_size.is_finite()
            || !(0.1..=8192.0).contains(&font_size)
            || !tracking.is_finite()
            || !leading.is_finite()
            || leading <= 0.0
            || leading > 100.0
            || !color.iter().all(|v| v.is_finite())
        {
            return None;
        }
        let layout =
            crate::core::text_layout::layout_vertical_text(text, font_size, tracking, leading);
        if layout.glyphs.is_empty() {
            return None;
        }
        let (buf_w, buf_h) = checked_text_dimensions(
            layout.total_width.max(font_size),
            layout.total_height.max(font_size),
            4,
        )?;
        let mut pixels = zeroed_text_bitmap(buf_w, buf_h)?;
        let r = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
        let g = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
        let b = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
        let color_alpha = color[3].clamp(0.0, 1.0);
        let max_top = (font_size * 0.8) as i32;

        for gp in &layout.glyphs {
            if gp.ch == ' ' || gp.ch == '\u{3000}' {
                continue;
            }
            let Some(rg) = self.rasterize_glyph(family_name, gp.ch, font_size) else {
                continue;
            };
            if gp.rotate_90_cw {
                let (rot_w, rot_h) = (rg.height, rg.width);
                let ox = gp.x.round() as i32 + ((font_size - rot_w as f32) * 0.5).round() as i32;
                let oy = gp.y.round() as i32 + ((font_size - rot_h as f32) * 0.5).round() as i32;
                for ry in 0..rot_h {
                    for rx in 0..rot_w {
                        let gx = ry;
                        let gy = rg.height - 1 - rx;
                        let sidx = ((gy * rg.width + gx) * 4) as usize;
                        let dx = ox + rx as i32;
                        let dy = oy + ry as i32;
                        if dx >= 0 && dy >= 0 && (dx as u32) < buf_w && (dy as u32) < buf_h {
                            let didx = ((dy as u32 * buf_w + dx as u32) * 4) as usize;
                            if sidx + 3 < rg.pixels.len() && didx + 3 < pixels.len() {
                                let a = (rg.pixels[sidx + 3] as f32 * color_alpha).round() as u8;
                                if a > pixels[didx + 3] {
                                    pixels[didx] = r;
                                    pixels[didx + 1] = g;
                                    pixels[didx + 2] = b;
                                    pixels[didx + 3] = a;
                                }
                            }
                        }
                    }
                }
            } else {
                let ox = gp.x.round() as i32 + ((font_size - rg.width as f32) * 0.5).round() as i32;
                let oy = gp.y.round() as i32 + max_top + rg.top;
                for gy in 0..rg.height {
                    for gx in 0..rg.width {
                        let sidx = ((gy * rg.width + gx) * 4) as usize;
                        let dx = ox + gx as i32;
                        let dy = oy + gy as i32;
                        if dx >= 0 && dy >= 0 && (dx as u32) < buf_w && (dy as u32) < buf_h {
                            let didx = ((dy as u32 * buf_w + dx as u32) * 4) as usize;
                            if sidx + 3 < rg.pixels.len() && didx + 3 < pixels.len() {
                                let a = (rg.pixels[sidx + 3] as f32 * color_alpha).round() as u8;
                                if a > pixels[didx + 3] {
                                    pixels[didx] = r;
                                    pixels[didx + 1] = g;
                                    pixels[didx + 2] = b;
                                    pixels[didx + 3] = a;
                                }
                            }
                        }
                    }
                }
            }
        }
        Some((buf_w, buf_h, pixels))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_vertical_styled(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        style: FauxTextStyle,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let styled_text = styled_text_input(text, style);
        let rasterized = self.rasterize_text_vertical(
            family_name,
            &styled_text,
            font_size,
            color,
            tracking,
            leading,
        )?;
        Some(apply_faux_bitmap_style(rasterized, style))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_text_rasterization_produces_tall_bitmap_and_rotates_dash() {
        let mut r = FontRasterizer::new();
        let valid = include_bytes!("../../../assets/fonts/Inter.ttf").to_vec();
        assert!(r.load_font("Inter", valid));
        let (w, h, pixels) = r
            .rasterize_text_vertical("Inter", "A\nB-C", 32.0, [1.0, 1.0, 1.0, 1.0], 0.0, 1.2)
            .expect("vertical rasterize should succeed");
        assert!(w > 32, "two columns should exceed single font_size width");
        assert!(h > 32, "vertical column height should exceed single glyph");
        assert!(pixels.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
    }
}
