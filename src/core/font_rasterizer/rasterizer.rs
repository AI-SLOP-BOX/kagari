use super::animator::{rasterize_text_animated, rasterize_text_animated_stack};
use super::discovery::{discover_system_fonts, system_font_paths};
use super::glyph::{rasterize_glyph_uncached, GLYPH_CACHE_BUDGET_BYTES};
use super::types::{
    apply_faux_bitmap_style, checked_text_dimensions, parse_font, styled_text_input,
    zeroed_text_bitmap, FauxTextStyle, GlyphCache, RasterizedGlyph,
};
use super::MAX_FONT_FAMILY_NAME_BYTES;
use ab_glyph::{Font, PxScale, ScaleFont};
use std::collections::HashMap;

const MAX_FONT_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_LOADED_FONT_BYTES: usize = 256 * 1024 * 1024;
const MAX_LOADED_FONT_COUNT: usize = 1_024;
const MAX_OUTLINE_CURVES_PER_RUN: usize = 1_000_000;

#[derive(Debug, Clone)]
pub(crate) struct TextGlyphOutline {
    pub curves: Vec<ab_glyph::OutlineCurve>,
    pub advance: f32,
    pub kerning_after: f32,
}

fn scale_outline_curve(
    curve: ab_glyph::OutlineCurve,
    horizontal: f32,
    vertical: f32,
) -> ab_glyph::OutlineCurve {
    let scale = |point: ab_glyph::Point| ab_glyph::point(point.x * horizontal, point.y * vertical);
    match curve {
        ab_glyph::OutlineCurve::Line(p0, p1) => ab_glyph::OutlineCurve::Line(scale(p0), scale(p1)),
        ab_glyph::OutlineCurve::Quad(p0, p1, p2) => {
            ab_glyph::OutlineCurve::Quad(scale(p0), scale(p1), scale(p2))
        }
        ab_glyph::OutlineCurve::Cubic(p0, p1, p2, p3) => {
            ab_glyph::OutlineCurve::Cubic(scale(p0), scale(p1), scale(p2), scale(p3))
        }
    }
}

fn read_font_file(path: &std::path::Path, byte_limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;

    let file = std::fs::File::open(path).ok()?;
    let file_size = file.metadata().ok()?.len();
    if file_size == 0 || file_size > byte_limit {
        return None;
    }
    let mut data = Vec::new();
    data.try_reserve_exact(usize::try_from(file_size).ok()?)
        .ok()?;
    file.take(byte_limit.saturating_add(1))
        .read_to_end(&mut data)
        .ok()?;
    (data.len() as u64 <= byte_limit).then_some(data)
}

/// Font rasterizer that caches loaded fonts and rasterized glyphs.
pub struct FontRasterizer {
    /// Loaded fonts keyed by family name
    fonts: HashMap<String, Vec<u8>>,
    /// Glyph coverage bitmaps keyed by (family, char, font-size bits).
    glyph_cache: std::cell::RefCell<GlyphCache>,
}

impl Default for FontRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl FontRasterizer {
    pub fn new() -> Self {
        Self {
            fonts: HashMap::new(),
            glyph_cache: std::cell::RefCell::new(GlyphCache::new()),
        }
    }

    /// Load a font from bytes. Returns true if successful.
    pub fn load_font(&mut self, family_name: &str, font_data: Vec<u8>) -> bool {
        if family_name.is_empty()
            || family_name.len() > MAX_FONT_FAMILY_NAME_BYTES
            || font_data.is_empty()
            || font_data.len() as u64 > MAX_FONT_FILE_BYTES
            || self.loaded_font_count_after_replace(family_name) > MAX_LOADED_FONT_COUNT
            || self.loaded_font_bytes_after_replace(family_name, font_data.capacity())
                > MAX_LOADED_FONT_BYTES
            || parse_font(&font_data).is_none()
        {
            return false;
        }
        self.fonts.insert(family_name.to_string(), font_data);
        let mut cache = self.glyph_cache.borrow_mut();
        cache.entries.clear();
        cache.bytes = 0;
        true
    }

    /// Load a system font by name. Searches common system font paths.
    pub fn load_system_font(&mut self, family_name: &str) -> bool {
        if family_name.is_empty() || family_name.len() > MAX_FONT_FAMILY_NAME_BYTES {
            return false;
        }
        if self.fonts.contains_key(family_name) {
            return true;
        }

        let paths = system_font_paths(family_name);
        for path in &paths {
            if path.exists() {
                if self.fonts.len() >= MAX_LOADED_FONT_COUNT {
                    return false;
                }
                let remaining = MAX_LOADED_FONT_BYTES.saturating_sub(self.loaded_font_bytes());
                let limit = MAX_FONT_FILE_BYTES.min(remaining as u64);
                if let Some(data) = read_font_file(path, limit) {
                    if parse_font(&data).is_some()
                        && self.loaded_font_bytes_after_replace(family_name, data.capacity())
                            <= MAX_LOADED_FONT_BYTES
                    {
                        self.fonts.insert(family_name.to_string(), data);
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Check if a font is loaded.
    pub fn has_font(&self, family_name: &str) -> bool {
        self.fonts.contains_key(family_name)
    }

    /// Returns the requested family if available, otherwise a deterministic
    /// fallback (preferred list, then lexicographically smallest loaded family).
    pub fn resolve_family(&self, family_name: &str) -> String {
        if self.fonts.contains_key(family_name) {
            return family_name.to_string();
        }
        // Case-insensitive match among loaded fonts
        let lower = if family_name.len() <= MAX_FONT_FAMILY_NAME_BYTES {
            family_name.to_lowercase().replace([' ', '-', '_'], "")
        } else {
            String::new()
        };
        if let Some(loaded_name) = self.fonts.keys().find(|k| {
            let k_clean = k.to_lowercase().replace([' ', '-', '_'], "");
            k_clean == lower || (lower.contains("hiragino") && k.contains("ヒラギノ"))
        }) {
            return loaded_name.clone();
        }

        // If requesting Japanese or Hiragino, fallback to any available Japanese font
        if lower.contains("hiragino") || lower.contains("japan") || lower.contains("gothic") {
            if let Some(jp) = self
                .fonts
                .keys()
                .find(|k| k.contains("ヒラギノ") || k.contains("Hiragino"))
            {
                return jp.clone();
            }
        }
        const PREFERRED: &[&str] = &[
            "Helvetica",
            "Helvetica Neue",
            "Arial",
            "Inter",
            "Roboto",
            "DejaVu Sans",
            "Liberation Sans",
            "Verdana",
            "Tahoma",
            "Menlo",
        ];
        if let Some(name) = PREFERRED
            .iter()
            .find(|name| self.fonts.contains_key(**name))
        {
            return name.to_string();
        }
        if let Some(first) = self.fonts.keys().min() {
            return first.clone();
        }
        "Helvetica".to_string()
    }

    /// Select one face for a complete run so layout, cursor positions, outlines
    /// and animated glyphs all use the same advances and kerning.
    pub fn resolve_text_family(&self, family: &str, text: &str) -> String {
        let primary = self.resolve_family(family);
        if primary == "Noto Sans JP" || text.is_ascii() {
            return primary;
        }
        let Some(font) = self.fonts.get(&primary).and_then(|data| parse_font(data)) else {
            return primary;
        };
        let missing = |ch: char| !ch.is_control() && font.glyph_id(ch).0 == 0;
        if !text.chars().any(missing) {
            return primary;
        }
        if let Some(fallback) = self
            .fonts
            .get("Noto Sans JP")
            .and_then(|data| parse_font(data))
        {
            // Don't lose supported symbols when a third script is present.
            let mut improves = false;
            for ch in text.chars().filter(|ch| !ch.is_control()) {
                let supported = fallback.glyph_id(ch).0 != 0;
                if !supported && !missing(ch) {
                    return primary;
                }
                improves |= supported && missing(ch);
            }
            if improves {
                return "Noto Sans JP".to_owned();
            }
        }
        primary
    }

    pub(super) fn load_bundled_fallbacks(&mut self) {
        if !self.has_font("Noto Sans JP") {
            self.load_font(
                "Noto Sans JP",
                include_bytes!("../../../assets/fonts/NotoSansJP-Regular.otf").to_vec(),
            );
        }
    }

    /// Sorted list of successfully loaded font families.
    pub fn available_families(&self) -> Vec<String> {
        let mut names: Vec<String> = self.fonts.keys().cloned().collect();
        names.sort();
        names
    }

    /// Dynamically discover installed system fonts by scanning font directories.
    pub fn discover_system_fonts() -> Vec<(String, String)> {
        discover_system_fonts()
    }

    /// Try to load every plausible system font family (best effort).
    pub fn load_all_system_fonts(&mut self) {
        self.load_bundled_fallbacks();
        let discovered = Self::discover_system_fonts();
        for (name, path) in discovered {
            if self.fonts.len() >= MAX_LOADED_FONT_COUNT {
                break;
            }
            let path = std::path::Path::new(&path);
            let remaining = MAX_LOADED_FONT_BYTES.saturating_sub(self.loaded_font_bytes());
            let limit = MAX_FONT_FILE_BYTES.min(remaining as u64);
            if let Some(data) = read_font_file(path, limit) {
                if parse_font(&data).is_some()
                    && self.loaded_font_bytes_after_replace(&name, data.capacity())
                        <= MAX_LOADED_FONT_BYTES
                {
                    self.fonts.insert(name, data);
                }
            }
        }

        const CANDIDATES: &[&str] = &[
            "Helvetica",
            "Helvetica Neue",
            "Arial",
            "Inter",
            "Roboto",
            "DejaVu Sans",
            "Liberation Sans",
            "Times New Roman",
            "Georgia",
            "Courier New",
            "Menlo",
            "Monaco",
            "Verdana",
            "Tahoma",
            "Trebuchet MS",
            "Futura",
            "Gill Sans",
            "Avenir",
            "Optima",
            "Hiragino Sans",
            "Yu Gothic",
            "Noto Sans CJK JP",
            "Osaka",
        ];
        for name in CANDIDATES {
            if !self.fonts.contains_key(*name) {
                self.load_system_font(name);
            }
        }
    }

    fn loaded_font_count_after_replace(&self, family_name: &str) -> usize {
        self.fonts.len() + usize::from(!self.fonts.contains_key(family_name))
    }

    fn loaded_font_bytes(&self) -> usize {
        self.fonts
            .values()
            .fold(0usize, |total, data| total.saturating_add(data.capacity()))
    }

    fn loaded_font_bytes_after_replace(&self, family_name: &str, new_len: usize) -> usize {
        self.loaded_font_bytes()
            .saturating_sub(
                self.fonts
                    .get(family_name)
                    .map_or(0, |data| data.capacity()),
            )
            .saturating_add(new_len)
    }

    /// Get the default font (first available system font, or embed a fallback).
    pub fn get_default_font_data(&self) -> &[u8] {
        for name in &[
            "Helvetica",
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "sans-serif",
        ] {
            if let Some(data) = self.fonts.get(*name) {
                return data;
            }
        }
        &[]
    }

    /// Rasterize a single glyph at the given font size.
    pub fn rasterize_glyph(
        &self,
        family_name: &str,
        ch: char,
        font_size: f32,
    ) -> Option<RasterizedGlyph> {
        if !font_size.is_finite() || !(0.1..=8192.0).contains(&font_size) {
            return None;
        }
        let font_data = self.fonts.get(family_name)?;
        let key = (family_name.to_string(), ch, font_size.to_bits());
        if let Some(hit) = self.glyph_cache.borrow().entries.get(&key) {
            return Some(hit.clone());
        }
        let glyph = rasterize_glyph_uncached(font_data, ch, font_size)?;
        let bytes = glyph.pixels.len();
        if bytes <= GLYPH_CACHE_BUDGET_BYTES {
            let mut cache = self.glyph_cache.borrow_mut();
            if cache.bytes.saturating_add(bytes) > GLYPH_CACHE_BUDGET_BYTES {
                cache.entries.clear();
                cache.bytes = 0;
            }
            cache.bytes = cache.bytes.saturating_add(bytes);
            cache.entries.insert(key, glyph.clone());
        }
        Some(glyph)
    }

    /// Center-to-center distances from the first glyph, in composition pixels.
    /// Only measure advances here: constructing outlines for every glyph just
    /// to compute spacing would defeat the bitmap cache.
    pub(crate) fn path_glyph_offsets(
        &self,
        family: &str,
        text: &str,
        size: f32,
        tracking: f32,
    ) -> Option<Vec<f32>> {
        if !tracking.is_finite() || !(0.1..=8192.).contains(&size) || text.chars().count() > 100_000
        {
            return None;
        }
        let font = parse_font(self.fonts.get(family)?)?;
        let scaled = font.as_scaled(PxScale::from(size));
        let mut ids = text.chars().map(|ch| font.glyph_id(ch)).peekable();
        let mut offsets = Vec::new();
        let mut cursor = 0.;
        while let Some(id) = ids.next() {
            offsets.push(cursor);
            if let Some(&next) = ids.peek() {
                let distance = (scaled.h_advance(id) + scaled.h_advance(next)) * 0.5
                    + scaled.kern(id, next)
                    + tracking;
                cursor += distance.max(0.);
            }
        }
        Some(offsets)
    }

    /// Extract scaled vector outlines and horizontal metrics for a text run.
    pub(crate) fn text_glyph_outlines(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
    ) -> Option<(Vec<TextGlyphOutline>, f32)> {
        if text.chars().count() > 100_000
            || !font_size.is_finite()
            || !(0.1..=16_384.0).contains(&font_size)
        {
            return None;
        }
        let font_data = self.fonts.get(family_name)?;
        let font = parse_font(font_data)?;
        let scaled = font.as_scaled(PxScale::from(font_size));
        let scale = scaled.scale_factor();
        let mut chars = text.chars().peekable();
        let mut glyphs = Vec::new();
        glyphs.try_reserve_exact(text.chars().count()).ok()?;
        let mut curve_count = 0usize;
        while let Some(ch) = chars.next() {
            let glyph_id = font.glyph_id(ch);
            let next_id = chars.peek().copied().map(|next| font.glyph_id(next));
            let mut curves = font
                .outline(glyph_id)
                .map_or_else(Vec::new, |outline| outline.curves);
            curve_count = curve_count.checked_add(curves.len())?;
            if curve_count > MAX_OUTLINE_CURVES_PER_RUN {
                return None;
            }
            for curve in &mut curves {
                *curve = scale_outline_curve(curve.clone(), scale.horizontal, scale.vertical);
            }
            glyphs.push(TextGlyphOutline {
                curves,
                advance: scaled.h_advance(glyph_id),
                kerning_after: next_id.map_or(0.0, |next| scaled.kern(glyph_id, next)),
            });
        }
        Some((glyphs, scaled.ascent()))
    }

    /// Rasterize a full text string into a single RGBA buffer.
    pub fn rasterize_text(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        if !font_size.is_finite()
            || !(0.1..=8192.0).contains(&font_size)
            || !tracking.is_finite()
            || !color.iter().all(|value| value.is_finite())
        {
            return None;
        }
        self.rasterize_text_formatted(
            family_name,
            text,
            font_size,
            color,
            tracking,
            1.2,
            0.0,
            crate::core::text_layout::TextAlign::Left,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_formatted_styled(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        box_width: f32,
        alignment: crate::core::text_layout::TextAlign,
        style: FauxTextStyle,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let styled_text = styled_text_input(text, style);
        let rasterized = self.rasterize_text_formatted(
            family_name,
            &styled_text,
            font_size,
            color,
            tracking,
            leading,
            box_width,
            alignment,
        )?;
        Some(apply_faux_bitmap_style(rasterized, style))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_formatted(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        box_width: f32,
        alignment: crate::core::text_layout::TextAlign,
    ) -> Option<(u32, u32, Vec<u8>)> {
        if !font_size.is_finite()
            || !(0.1..=8192.0).contains(&font_size)
            || !tracking.is_finite()
            || !leading.is_finite()
            || leading <= 0.0
            || leading > 100.0
            || !box_width.is_finite()
            || box_width < 0.0
            || !color.iter().all(|value| value.is_finite())
        {
            return None;
        }
        let font_data = self.fonts.get(family_name)?;
        let font = parse_font(font_data)?;
        let scale = PxScale::from(font_size);
        let scaled_font = font.as_scaled(scale);

        let layout = crate::core::text_layout::layout_text(
            text, font_size, tracking, leading, box_width, alignment,
        );
        if layout.lines.is_empty() {
            return None;
        }

        let actual_width: f32 = layout
            .lines
            .iter()
            .map(|line| {
                let mut w = 0.0f32;
                let mut characters = line.text.chars().peekable();
                while let Some(ch) = characters.next() {
                    let glyph_id = font.glyph_id(ch);
                    w += scaled_font.h_advance(glyph_id);
                    if let Some(next) = characters.peek() {
                        w += scaled_font.kern(glyph_id, font.glyph_id(*next)) + tracking;
                    }
                }
                w.max(line.width)
            })
            .fold(0.0f32, f32::max);

        let output_width = actual_width.max(layout.total_width).max(box_width);
        let line_height = font_size * leading;
        let output_height = layout.total_height.max(line_height);
        let (buf_w, buf_h) = checked_text_dimensions(output_width, output_height, 0)?;
        let mut pixels = zeroed_text_bitmap(buf_w, buf_h)?;
        let r = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
        let g = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
        let b = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
        let color_alpha = color[3].clamp(0.0, 1.0);
        let max_top = font_size * 0.8;

        for line in &layout.lines {
            let mut actual_line_width = 0.0f32;
            let mut measure_characters = line.text.chars().peekable();
            while let Some(character) = measure_characters.next() {
                let glyph_id = font.glyph_id(character);
                actual_line_width += scaled_font.h_advance(glyph_id);
                if let Some(next) = measure_characters.peek() {
                    actual_line_width +=
                        scaled_font.kern(glyph_id, font.glyph_id(*next)) + tracking;
                }
            }
            let align_x = crate::core::text_layout::get_alignment_offset(
                actual_line_width,
                box_width,
                alignment,
            );
            let justify_space = crate::core::text_layout::justification_space_width(
                line,
                actual_line_width,
                box_width,
                alignment,
            );
            let mut cursor_x = align_x;
            let cursor_y = line.y_offset;

            let mut characters = line.text.chars().peekable();
            while let Some(ch) = characters.next() {
                let glyph_id = font.glyph_id(ch);
                let h_advance = scaled_font.h_advance(glyph_id);
                let kerning = characters
                    .peek()
                    .map(|next| scaled_font.kern(glyph_id, font.glyph_id(*next)))
                    .unwrap_or(0.0);

                if ch != ' ' {
                    if let Some(rg) = self.rasterize_glyph(family_name, ch, font_size) {
                        for gy in 0..rg.height {
                            for gx in 0..rg.width {
                                let dest_x = cursor_x as i32 + rg.left + gx as i32;
                                let dest_y = cursor_y as i32 + max_top as i32 + rg.top + gy as i32;
                                if dest_x >= 0
                                    && dest_y >= 0
                                    && (dest_x as u32) < buf_w
                                    && (dest_y as u32) < buf_h
                                {
                                    let sidx = ((gy * rg.width + gx) * 4) as usize;
                                    let didx =
                                        ((dest_y as u32 * buf_w + dest_x as u32) * 4) as usize;
                                    if sidx + 3 < rg.pixels.len() && didx + 3 < pixels.len() {
                                        pixels[didx] = r;
                                        pixels[didx + 1] = g;
                                        pixels[didx + 2] = b;
                                        pixels[didx + 3] =
                                            (rg.pixels[sidx + 3] as f32 * color_alpha).round()
                                                as u8;
                                    }
                                }
                            }
                        }
                    }
                }

                cursor_x +=
                    h_advance + kerning + tracking + if ch == ' ' { justify_space } else { 0.0 };
            }
        }

        Some((buf_w, buf_h, pixels))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_animated(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        box_width: f32,
        alignment: crate::core::text_layout::TextAlign,
        animator: &crate::core::text_animator::TextAnimatorSettings,
        time: f32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let font_data = self.fonts.get(family_name)?;
        rasterize_text_animated(
            font_data, text, font_size, color, tracking, leading, box_width, alignment, animator,
            time,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_animated_styled(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        box_width: f32,
        alignment: crate::core::text_layout::TextAlign,
        animator: &crate::core::text_animator::TextAnimatorSettings,
        time: f32,
        style: FauxTextStyle,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let styled_text = styled_text_input(text, style);
        let rasterized = self.rasterize_text_animated(
            family_name,
            &styled_text,
            font_size,
            color,
            tracking,
            leading,
            box_width,
            alignment,
            animator,
            time,
        )?;
        Some(apply_faux_bitmap_style(rasterized, style))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_animated_stack(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        box_width: f32,
        alignment: crate::core::text_layout::TextAlign,
        stack: &crate::core::text_animator_advanced::AnimatorStack,
        time: f32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let font_data = self.fonts.get(family_name)?;
        rasterize_text_animated_stack(
            font_data, text, font_size, color, tracking, leading, box_width, alignment, stack, time,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_text_animated_stack_styled(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        color: [f32; 4],
        tracking: f32,
        leading: f32,
        box_width: f32,
        alignment: crate::core::text_layout::TextAlign,
        stack: &crate::core::text_animator_advanced::AnimatorStack,
        time: f32,
        style: FauxTextStyle,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let styled_text = styled_text_input(text, style);
        let rasterized = self.rasterize_text_animated_stack(
            family_name,
            &styled_text,
            font_size,
            color,
            tracking,
            leading,
            box_width,
            alignment,
            stack,
            time,
        )?;
        Some(apply_faux_bitmap_style(rasterized, style))
    }

    /// Measure `(line_height_px, per_char_positions)` for `0..=chars.count()` using loaded glyph
    /// advance widths and kerning, falling back to proportional CJK/ASCII estimates if unloaded.
    pub fn measure_text_cursor_positions(
        &self,
        family_name: &str,
        text: &str,
        font_size: f32,
        tracking: f32,
        leading: f32,
    ) -> (f32, Vec<(usize, f32)>) {
        let size = font_size.clamp(1.0, 8192.0);
        let line_height = size * leading.clamp(0.4, 10.0);
        let resolved = self.resolve_text_family(family_name, text);
        let parsed = self
            .fonts
            .get(&resolved)
            .and_then(|bytes| parse_font(bytes));
        let mut positions = Vec::with_capacity(text.chars().count() + 1);
        let mut line = 0usize;
        let mut x = 0.0f32;
        positions.push((0, 0.0));
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\n' {
                line += 1;
                x = 0.0;
                positions.push((line, 0.0));
                continue;
            }
            if let Some(ref font) = parsed {
                let scaled = font.as_scaled(PxScale::from(size));
                let gid = font.glyph_id(ch);
                x += scaled.h_advance(gid);
                if let Some(&next) = chars.peek() {
                    if next != '\n' {
                        x += scaled.kern(gid, font.glyph_id(next)) + tracking;
                    }
                }
            } else {
                let width_factor = if ch.is_ascii() { 0.58 } else { 1.0 };
                x += size * width_factor + tracking;
            }
            positions.push((line, x));
        }
        (line_height, positions)
    }
}
