use super::*;

pub(super) fn draw_timeline_vu_meter_hud(
    scene: &mut Scene,
    x: f64,
    y: f64,
    width: f64,
    live_audio_peaks: (f32, f32),
) {
    if width < 260.0 {
        return;
    }
    let hud_w = 78.0;
    let hud_h = 14.0;
    let hud_x = x + width - hud_w - 8.0;
    let hud_y = y + 4.0;
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(14, 16, 20, 225),
        None,
        &RoundedRect::new(hud_x, hud_y, hud_x + hud_w, hud_y + hud_h, 3.0),
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        Color::from_rgba8(64, 72, 86, 180),
        None,
        &RoundedRect::new(hud_x, hud_y, hud_x + hud_w, hud_y + hud_h, 3.0),
    );
    let inner_x = hud_x + 4.0;
    let inner_w = hud_w - 8.0;
    for (idx, peak) in [live_audio_peaks.0, live_audio_peaks.1]
        .into_iter()
        .enumerate()
    {
        let bar_y = hud_y + 3.0 + idx as f64 * 5.0;
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(28, 32, 39),
            None,
            &Rect::new(inner_x, bar_y, inner_x + inner_w, bar_y + 3.0),
        );
        let db = if peak > 1e-5 {
            20.0 * peak.log10()
        } else {
            -60.0
        };
        let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0) as f64;
        if norm > 0.01 {
            let color = if db >= -1.0 {
                Color::from_rgb8(239, 68, 68)
            } else if db >= -6.0 {
                Color::from_rgb8(245, 158, 11)
            } else {
                Color::from_rgb8(34, 197, 94)
            };
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                color,
                None,
                &Rect::new(inner_x, bar_y, inner_x + inner_w * norm, bar_y + 3.0),
            );
        }
    }
}

pub(super) fn build_keyframe_glyph(
    x: f64,
    y: f64,
    r: f64,
    shape: TimelineKeyframeShape,
) -> BezPath {
    let mut glyph = BezPath::new();
    match shape {
        TimelineKeyframeShape::Linear => {
            glyph.move_to((x, y - r));
            glyph.line_to((x + r, y));
            glyph.line_to((x, y + r));
            glyph.line_to((x - r, y));
            glyph.close_path();
        }
        TimelineKeyframeShape::Bezier => {
            glyph.move_to((x - r * 0.85, y - r));
            glyph.line_to((x + r * 0.85, y - r));
            glyph.line_to((x + r * 0.3, y));
            glyph.line_to((x + r * 0.85, y + r));
            glyph.line_to((x - r * 0.85, y + r));
            glyph.line_to((x - r * 0.3, y));
            glyph.close_path();
        }
        TimelineKeyframeShape::Hold => {
            glyph.move_to((x - r * 0.8, y - r * 0.8));
            glyph.line_to((x + r * 0.8, y - r * 0.8));
            glyph.line_to((x + r * 0.8, y + r * 0.8));
            glyph.line_to((x - r * 0.8, y + r * 0.8));
            glyph.close_path();
        }
    }
    glyph
}
