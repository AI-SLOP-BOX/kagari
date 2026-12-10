use super::*;
use kagari_vfx::core::motion_sketch::{build_position_keyframes, record_motion_sketch_sample};
use kagari_vfx::core::property::Animatable;

impl KagariStudio {
    pub(crate) fn toggle_motion_sketch(&mut self) {
        if self.selected_layer_id.is_none() {
            self.motion_sketch_armed = false;
            self.motion_sketch_recording = false;
            self.motion_sketch_samples.clear();
            return;
        }
        self.motion_sketch_armed = !self.motion_sketch_armed;
        if !self.motion_sketch_armed {
            self.motion_sketch_recording = false;
            self.motion_sketch_samples.clear();
        }
    }

    pub(crate) fn handle_motion_sketch_pointer(
        &mut self,
        phase: CanvasPointerPhase,
        point: [f64; 2],
    ) -> bool {
        if !self.motion_sketch_armed {
            return false;
        }
        let Some(layer_id) = self.selected_layer_id.clone() else {
            self.motion_sketch_armed = false;
            self.motion_sketch_recording = false;
            return false;
        };
        let (duration, is_locked) = {
            let comp = self.project_model.active_composition();
            let locked = comp
                .layers
                .iter()
                .find(|l| l.id == layer_id)
                .is_none_or(|l| l.locked);
            (comp.duration_frames.max(1), locked)
        };
        if is_locked {
            self.motion_sketch_armed = false;
            self.motion_sketch_recording = false;
            return false;
        }
        let pos = [point[0] as f32, point[1] as f32];
        match phase {
            CanvasPointerPhase::Down => {
                self.current_frame = self.current_frame.min(duration.saturating_sub(1));
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                self.motion_sketch_recording = true;
                self.motion_sketch_samples.clear();
                record_motion_sketch_sample(
                    &mut self.motion_sketch_samples,
                    self.current_frame,
                    pos,
                );
                true
            }
            CanvasPointerPhase::Moved if self.motion_sketch_recording => {
                let next_frame = (self.current_frame + 1).min(duration.saturating_sub(1));
                self.current_frame = next_frame;
                self.current_time = format_timecode(self.current_frame, self.project_fps);
                record_motion_sketch_sample(
                    &mut self.motion_sketch_samples,
                    self.current_frame,
                    pos,
                );
                true
            }
            CanvasPointerPhase::Up | CanvasPointerPhase::Cancelled
                if self.motion_sketch_recording =>
            {
                record_motion_sketch_sample(
                    &mut self.motion_sketch_samples,
                    self.current_frame,
                    pos,
                );
                self.motion_sketch_recording = false;
                self.motion_sketch_armed = false;
                let samples = std::mem::take(&mut self.motion_sketch_samples);
                let keyframes = build_position_keyframes(&samples, 1.5);
                if !keyframes.is_empty() {
                    if let Some(layer) = self
                        .project_model
                        .active_composition_mut()
                        .layers
                        .iter_mut()
                        .find(|l| l.id == layer_id && !l.locked)
                    {
                        layer.transform.position = Animatable::new_animated(keyframes);
                        self.mark_project_changed();
                    }
                }
                true
            }
            _ => false,
        }
    }

    pub(crate) fn draw_motion_sketch_overlay(&self, scene: &mut Scene) {
        if !self.motion_sketch_recording || self.motion_sketch_samples.is_empty() {
            return;
        }
        let Some((map_left, map_top, scale_x, scale_y)) = self.viewport_mapping else {
            return;
        };
        let mut path = vello::kurbo::BezPath::new();
        for (idx, (_, pt)) in self.motion_sketch_samples.iter().enumerate() {
            let sx = map_left + f64::from(pt[0]) * scale_x;
            let sy = map_top + f64::from(pt[1]) * scale_y;
            if idx == 0 {
                path.move_to((sx, sy));
            } else {
                path.line_to((sx, sy));
            }
        }
        let stroke = vello::kurbo::Stroke::new(2.0);
        let color = vello::peniko::Color::from_rgba8(56, 189, 248, 230);
        scene.stroke(&stroke, vello::kurbo::Affine::IDENTITY, color, None, &path);
        if let Some((_, last)) = self.motion_sketch_samples.last() {
            let sx = map_left + f64::from(last[0]) * scale_x;
            let sy = map_top + f64::from(last[1]) * scale_y;
            let dot = vello::kurbo::Circle::new((sx, sy), 4.5);
            scene.fill(
                vello::peniko::Fill::NonZero,
                vello::kurbo::Affine::IDENTITY,
                vello::peniko::Color::from_rgba8(250, 204, 21, 255),
                None,
                &dot,
            );
        }
    }
}
