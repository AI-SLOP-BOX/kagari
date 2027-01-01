use super::*;
use kagari_vfx::core::timeline::LayerType;

impl KagariStudio {
    /// Hit-test the audio mixer canvas in scene coordinates (`event.x + bounds.x`).
    /// Region: 0 = fader/knob, 1 = mute button, 2 = solo button.
    pub(crate) fn audio_console_hit(&self, px: f64, py: f64) -> Option<(usize, u8)> {
        let (x, y, width, height) = self.audio_console_bounds?;
        if width <= 0.0 || height <= 0.0 || px < x || px > x + width || py < y || py > y + height
        {
            return None;
        }
        let channels = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .filter(|l| {
                matches!(
                    l.layer_type,
                    LayerType::Audio { .. } | LayerType::Video { .. }
                )
            })
            .count();
        let total_strips = channels + 1;
        let strip_w = ((width - 12.0) / total_strips as f64).clamp(48.0, 74.0);
        let max_scroll = (total_strips as f64 * strip_w - (width - 12.0)).max(0.0);
        let scroll_x = self.audio_console_scroll.clamp(0.0, max_scroll);
        let idx = ((px + scroll_x - (x + 6.0)) / strip_w).floor();
        if !idx.is_finite() || idx < 0.0 {
            return None;
        }
        let idx = idx as usize;
        if idx >= channels {
            return None;
        }
        let sx = x + 6.0 + idx as f64 * strip_w - scroll_x;
        if px > sx + strip_w {
            return None;
        }
        let region = if py >= y + height - 24.0 && px >= sx + strip_w - 28.0 {
            if px >= sx + strip_w - 15.5 {
                2
            } else {
                1
            }
        } else {
            0
        };
        Some((idx, region))
    }

    /// Hover rings for mixer faders / M / S buttons and a precise dB pill while
    /// dragging a fader. Drawn on top of the strip pass inside the canvas clip.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_audio_console_feedback(
        &self,
        scene: &mut Scene,
        context: &mut CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        let comp = self.project_model.active_composition();
        let channels: Vec<&kagari_vfx::core::timeline::Layer> = comp
            .layers
            .iter()
            .filter(|l| {
                matches!(
                    l.layer_type,
                    LayerType::Audio { .. } | LayerType::Video { .. }
                )
            })
            .collect();
        let total_strips = channels.len() + 1;
        let strip_w = ((width - 12.0) / total_strips as f64).clamp(48.0, 74.0);
        let max_scroll = (total_strips as f64 * strip_w - (width - 12.0)).max(0.0);
        let scroll_x = self.audio_console_scroll.clamp(0.0, max_scroll);
        let meter_top = y + 20.0;
        let meter_bottom = (y + height - 26.0).max(meter_top + 16.0);
        let meter_h = meter_bottom - meter_top;
        let db_of = |layer: &kagari_vfx::core::timeline::Layer| -> f64 {
            let raw = match &layer.layer_type {
                LayerType::Audio { volume, .. }
                | LayerType::Video {
                    audio_volume: volume,
                    ..
                } => volume.evaluate(self.current_frame),
                _ => 0.0,
            };
            f64::from(raw).clamp(-48.0, 12.0)
        };
        if let Some((idx, region)) = self.audio_console_hover {
            if let Some(layer) = channels.get(idx) {
                let sx = x + 6.0 + idx as f64 * strip_w - scroll_x;
                let hover_col = Color::from_rgba8(140, 198, 255, 215);
                if region == 0 {
                    let strip = RoundedRect::new(
                        sx + 1.5,
                        y + 4.0,
                        sx + strip_w - 1.5,
                        y + height - 4.0,
                        4.0,
                    );
                    scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, hover_col, None, &strip);
                    let norm = ((db_of(layer) + 48.0) / 60.0).clamp(0.0, 1.0);
                    let knob_y = meter_bottom - norm * meter_h;
                    let track_x = sx + strip_w * 0.34;
                    let ring = RoundedRect::new(
                        track_x - 8.0,
                        knob_y - 5.5,
                        track_x + 8.0,
                        knob_y + 5.5,
                        2.5,
                    );
                    scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, hover_col, None, &ring);
                } else {
                    let (bx0, bx1, col) = if region == 1 {
                        (
                            sx + strip_w - 27.0,
                            sx + strip_w - 16.0,
                            Color::from_rgb8(255, 168, 168),
                        )
                    } else {
                        (
                            sx + strip_w - 15.0,
                            sx + strip_w - 4.0,
                            Color::from_rgb8(255, 220, 130),
                        )
                    };
                    let btn = RoundedRect::new(
                        bx0 - 1.0,
                        y + height - 23.0,
                        bx1 + 1.0,
                        y + height - 10.0,
                        2.5,
                    );
                    scene.stroke(&Stroke::new(1.2), Affine::IDENTITY, col, None, &btn);
                }
            }
        }
        let Some(drag_id) = self.audio_console_drag_layer_id.as_deref() else {
            return;
        };
        let Some(idx) = channels.iter().position(|l| l.id == drag_id) else {
            return;
        };
        let layer = channels[idx];
        let db = db_of(layer);
        let name: String = layer.name.chars().take(14).collect();
        let label = format!("{name}  {db:+.1} dB");
        let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 74.0, 176.0);
        let norm = ((db + 48.0) / 60.0).clamp(0.0, 1.0);
        let sx = x + 6.0 + idx as f64 * strip_w - scroll_x;
        let knob_x = sx + strip_w * 0.34;
        let knob_y = meter_bottom - norm * meter_h;
        let px = (knob_x + 13.0).clamp(x + 3.0, (x + width - pill_w - 3.0).max(x + 3.0));
        let py = (knob_y - 9.0).clamp(y + 3.0, (y + height - 18.0).max(y + 3.0));
        let pill = RoundedRect::new(px, py, px + pill_w, py + 15.0, 4.0);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(12, 15, 22, 238),
            None,
            &pill,
        );
        scene.stroke(
            &Stroke::new(1.0),
            Affine::IDENTITY,
            Color::from_rgb8(245, 170, 70),
            None,
            &pill,
        );
        context.draw_text(
            scene,
            bounds,
            &label,
            px + 5.0,
            py + 1.5,
            9.5,
            Color::from_rgb8(255, 232, 205),
            None,
        );
    }
}
