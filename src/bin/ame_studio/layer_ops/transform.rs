use super::*;


fn preset_coaching_label(preset: &str) -> &'static str {
    match preset {
        "easy_ease" => "イージーイーズ",
        "ease_in" => "イージーイーズイン",
        "ease_out" => "イージーイーズアウト",
        "auto_bezier" => "自動ベジェ",
        "linear" => "リニア",
        "hold" => "停止",
        "overshoot" => "オーバースイング",
        "bounce" => "バウンス",
        "sine" => "サイン波",
        _ => "イージング",
    }
}

impl KagariStudio {
    pub(crate) fn apply_selected_transform_controls(&mut self) {
        self.apply_selected_transform_controls_for(None);
    }

    pub(crate) fn apply_selected_transform_controls_for(&mut self, key_property: Option<&str>) {
        let auto_key = if self.auto_keyframe_enabled { key_property } else { None };
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        let frame = self.current_frame;
        if let Some(layer) = self
            .project_model
            .active_composition_mut()
            .layers
            .iter_mut()
            .find(|layer| layer.id == id && !layer.locked)
        {
            use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};
            let position = [self.position_x as f32, self.position_y as f32];
            if auto_key == Some("position_2d") || layer.transform.position.keyframes().is_some() {
                layer.transform.position.set_keyframe(Keyframe::new(
                    frame,
                    position,
                    InterpolationType::Linear,
                ));
            } else {
                layer.transform.position =
                    kagari_vfx::core::timeline::Animatable::new_constant(position);
            }
            let anchor = [self.anchor_x as f32, self.anchor_y as f32];
            if auto_key == Some("anchor_point") || layer.transform.anchor_point.keyframes().is_some() {
                layer.transform.anchor_point.set_keyframe(Keyframe::new(
                    frame,
                    anchor,
                    InterpolationType::Linear,
                ));
            } else {
                layer.transform.anchor_point =
                    kagari_vfx::core::timeline::Animatable::new_constant(anchor);
            }
            let scale = [self.scale_x as f32, self.scale_y as f32];
            if auto_key == Some("scale_2d") || layer.transform.scale.keyframes().is_some() {
                layer.transform.scale.set_keyframe(Keyframe::new(
                    frame,
                    scale,
                    InterpolationType::Linear,
                ));
            } else {
                layer.transform.scale = kagari_vfx::core::timeline::Animatable::new_constant(scale);
            }
            let rotation = self.rotation_degrees as f32;
            if auto_key == Some("rotation_2d") || layer.transform.rotation.keyframes().is_some() {
                layer.transform.rotation.set_keyframe(Keyframe::new(
                    frame,
                    rotation,
                    InterpolationType::Linear,
                ));
            } else {
                layer.transform.rotation =
                    kagari_vfx::core::timeline::Animatable::new_constant(rotation);
            }
            if auto_key == Some("opacity") || layer.transform.opacity.keyframes().is_some() {
                layer.transform.opacity.set_keyframe(Keyframe::new(
                    frame,
                    self.opacity as f32,
                    InterpolationType::Linear,
                ));
            } else {
                layer.transform.opacity =
                    kagari_vfx::core::timeline::Animatable::new_constant(self.opacity as f32);
            }
            self.mark_project_changed();
            if let Some(property) = auto_key {
                self.coach_auto_key_recorded(
                    Self::auto_key_property_ja(property),
                    frame,
                );
            }
        }
    }

    /// Finish a pointer-driven numeric field scrub: coalesce the whole drag
    /// into one undo entry and push the final values to .ame bindings.
    /// Start (or keep alive) a pointer-driven scrub of a numeric transform
    /// field so the whole gesture becomes a single undo entry. Bindings still
    /// update every tick: the DragValue itself is the live readout.
    pub(crate) fn mark_transform_field_scrub(&mut self) {
        if self.primary_pointer_down {
            self.transform_scrub_last_at = Some(std::time::Instant::now());
        }
    }

    pub(crate) fn settle_transform_scrub(&mut self) {
        if self.transform_scrub_last_at.take().is_none() {
            return;
        }
        self.finish_history_interaction("プロパティで編集");
        self.request_ui_redraw();
    }

    pub(crate) fn add_transform_keyframes_at_current_frame(&mut self) {
        let Some(id) = self.selected_layer_id.clone() else {
            return;
        };
        let selected_mask_id = self.selected_mask_id.clone();
        let frame = self.current_frame;
        let composition = self.project_model.active_composition_mut();
        let camera_id = composition
            .layers
            .iter()
            .find(|layer| layer.id == id && !layer.locked)
            .and_then(|layer| match layer.scene_object.as_ref() {
                Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { id }) => Some(id.clone()),
                _ => None,
            });
        let (layers, cameras) = (&mut composition.layers, &mut composition.cameras);
        let Some(layer) = layers
            .iter_mut()
            .find(|layer| layer.id == id && !layer.locked)
        else {
            return;
        };
        use kagari_vfx::core::keyframe::{InterpolationType, Keyframe};

        let anchor_point = layer.transform.anchor_point.evaluate(frame);
        let position = layer.transform.position.evaluate(frame);
        let scale = layer.transform.scale.evaluate(frame);
        let rotation = layer.transform.rotation.evaluate(frame);
        let opacity = layer.transform.opacity.evaluate(frame);
        layer.transform.anchor_point.set_keyframe(Keyframe::new(
            frame,
            anchor_point,
            InterpolationType::Linear,
        ));
        layer.transform.position.set_keyframe(Keyframe::new(
            frame,
            position,
            InterpolationType::Linear,
        ));
        layer
            .transform
            .scale
            .set_keyframe(Keyframe::new(frame, scale, InterpolationType::Linear));
        layer.transform.rotation.set_keyframe(Keyframe::new(
            frame,
            rotation,
            InterpolationType::Linear,
        ));
        layer.transform.opacity.set_keyframe(Keyframe::new(
            frame,
            opacity,
            InterpolationType::Linear,
        ));
        if layer.is_3d {
            let position = layer.transform_3d.position.evaluate(frame);
            let rotation = layer.transform_3d.rotation.evaluate(frame);
            let scale = layer.transform_3d.scale.evaluate(frame);
            layer.transform_3d.position.set_keyframe(Keyframe::new(
                frame,
                position,
                InterpolationType::Linear,
            ));
            layer.transform_3d.rotation.set_keyframe(Keyframe::new(
                frame,
                rotation,
                InterpolationType::Linear,
            ));
            layer.transform_3d.scale.set_keyframe(Keyframe::new(
                frame,
                scale,
                InterpolationType::Linear,
            ));
        }
        match &mut layer.layer_type {
            kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
                add_current_keyframe(volume, frame);
            }
            kagari_vfx::core::timeline::LayerType::Shape { shape_type, .. } => match shape_type {
                kagari_vfx::core::timeline::ShapeType::Rectangle {
                    width,
                    height,
                    corner_radius,
                } => {
                    add_current_keyframe(width, frame);
                    add_current_keyframe(height, frame);
                    add_current_keyframe(corner_radius, frame);
                }
                kagari_vfx::core::timeline::ShapeType::Ellipse { width, height } => {
                    add_current_keyframe(width, frame);
                    add_current_keyframe(height, frame);
                }
                _ => {}
            },
            _ => {}
        }
        if let Some(effect_id) = self.selected_effect_id.as_deref() {
            if let Some(effect) = layer
                .effects
                .iter_mut()
                .find(|effect| effect.id == effect_id)
            {
                use kagari_vfx::core::effect_params::ParamRef;
                for (_, parameter) in effect.effect_type.animatable_params() {
                    match parameter {
                        ParamRef::Scalar(track) => add_current_keyframe(track, frame),
                        ParamRef::Vec2(track) => add_current_keyframe(track, frame),
                        ParamRef::Vec3(track) => add_current_keyframe(track, frame),
                        ParamRef::Vec4Color(track) => add_current_keyframe(track, frame),
                    }
                }
            }
        }
        if let Some(mask_id) = selected_mask_id.as_deref() {
            if let Some(mask) = layer.masks.iter_mut().find(|mask| mask.id == mask_id) {
                add_current_keyframe(&mut mask.path.vertices, frame);
                add_current_keyframe(&mut mask.feather, frame);
                add_current_keyframe(&mut mask.opacity, frame);
                add_current_keyframe(&mut mask.expansion, frame);
            }
        }
        if let Some(camera_id) = camera_id {
            if let Some(camera) = cameras.iter_mut().find(|camera| camera.id == camera_id) {
                let fov = camera.fov_at(frame);
                let focus = camera.focus_distance_at(frame);
                let aperture = camera.aperture_at(frame);
                let dof_max_blur = camera.dof_max_blur_at(frame);
                let dof_enabled = camera.dof_enabled_at(frame);
                camera.set_fov_at(frame, fov);
                camera.set_focus_distance_at(frame, focus);
                camera.set_aperture_at(frame, aperture);
                camera.set_dof_max_blur_at(frame, dof_max_blur);
                camera.set_dof_enabled_at(frame, dof_enabled);
            }
        }
        self.mark_project_changed();
        self.sync_selected_layer_controls();
        self.sync_bindings_logged();
    }

    /// Apply an interpolation preset (`easy_ease`, `ease_in`, `linear`, …)
    /// to every selected keyframe across the layer's own tracks and its linked
    /// scene camera/light tracks. This shared path keeps F9 and the
    /// graph-editor preset buttons on identical semantics.
    pub(crate) fn apply_selected_keyframe_preset(&mut self, preset: &str) -> bool {
        if self.selected_keyframe_frames.is_empty() {
            return false;
        }
        let targets: Vec<(String, u32)> = self.selected_keyframe_frames.iter().cloned().collect();
        let fps = self.project_fps.max(1);
        let composition = self.project_model.active_composition_mut();
        let mut changed_tracks = 0usize;
        let mut affected_keys = std::collections::BTreeSet::new();
        for (layer_id, frame) in targets {
            let before = changed_tracks;
            let Some((layer, camera, light)) = graph_targets_mut(composition, &layer_id) else {
                continue;
            };
            changed_tracks += usize::from(set_track_interpolation_preset(
                &mut layer.transform.position,
                frame,
                preset,
                fps,
            ));
            changed_tracks += usize::from(set_track_interpolation_preset(
                &mut layer.transform.anchor_point,
                frame,
                preset,
                fps,
            ));
            changed_tracks += usize::from(set_track_interpolation_preset(
                &mut layer.transform.scale,
                frame,
                preset,
                fps,
            ));
            changed_tracks += usize::from(set_track_interpolation_preset(
                &mut layer.transform.rotation,
                frame,
                preset,
                fps,
            ));
            changed_tracks += usize::from(set_track_interpolation_preset(
                &mut layer.transform.opacity,
                frame,
                preset,
                fps,
            ));
            if layer.is_3d {
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut layer.transform_3d.position,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut layer.transform_3d.rotation,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut layer.transform_3d.scale,
                    frame,
                    preset,
                    fps,
                ));
            }
            if let Some(track) = &mut layer.time_remap {
                changed_tracks +=
                    usize::from(set_track_interpolation_preset(track, frame, preset, fps));
            }
            for effect in &mut layer.effects {
                for (_, parameter) in effect.effect_type.animatable_params() {
                    use kagari_vfx::core::effect_params::ParamRef;
                    match parameter {
                        ParamRef::Scalar(t) => {
                            changed_tracks +=
                                usize::from(set_track_interpolation_preset(t, frame, preset, fps));
                        }
                        ParamRef::Vec2(t) => {
                            changed_tracks +=
                                usize::from(set_track_interpolation_preset(t, frame, preset, fps));
                        }
                        ParamRef::Vec3(t) => {
                            changed_tracks +=
                                usize::from(set_track_interpolation_preset(t, frame, preset, fps));
                        }
                        ParamRef::Vec4Color(t) => {
                            changed_tracks +=
                                usize::from(set_track_interpolation_preset(t, frame, preset, fps));
                        }
                    }
                }
            }
            for mask in &mut layer.masks {
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut mask.path.vertices,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut mask.feather,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut mask.opacity,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut mask.expansion,
                    frame,
                    preset,
                    fps,
                ));
            }
            if let Some(trim) = &mut layer.trim_paths {
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut trim.start,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut trim.end,
                    frame,
                    preset,
                    fps,
                ));
                changed_tracks += usize::from(set_track_interpolation_preset(
                    &mut trim.offset,
                    frame,
                    preset,
                    fps,
                ));
            }
            match &mut layer.layer_type {
                kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => {
                    changed_tracks +=
                        usize::from(set_track_interpolation_preset(volume, frame, preset, fps));
                }
                kagari_vfx::core::timeline::LayerType::Video {
                    audio_wav: Some(_),
                    audio_volume,
                    ..
                } => {
                    changed_tracks += usize::from(set_track_interpolation_preset(
                        audio_volume,
                        frame,
                        preset,
                        fps,
                    ));
                }
                kagari_vfx::core::timeline::LayerType::Shape { shape_type, .. } => match shape_type
                {
                    kagari_vfx::core::timeline::ShapeType::Rectangle {
                        width,
                        height,
                        corner_radius,
                    } => {
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(width, frame, preset, fps));
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(height, frame, preset, fps));
                        changed_tracks += usize::from(set_track_interpolation_preset(
                            corner_radius,
                            frame,
                            preset,
                            fps,
                        ));
                    }
                    kagari_vfx::core::timeline::ShapeType::Ellipse { width, height } => {
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(width, frame, preset, fps));
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(height, frame, preset, fps));
                    }
                    kagari_vfx::core::timeline::ShapeType::Star {
                        points,
                        inner_radius,
                        outer_radius,
                    } => {
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(points, frame, preset, fps));
                        changed_tracks += usize::from(set_track_interpolation_preset(
                            inner_radius,
                            frame,
                            preset,
                            fps,
                        ));
                        changed_tracks += usize::from(set_track_interpolation_preset(
                            outer_radius,
                            frame,
                            preset,
                            fps,
                        ));
                    }
                    kagari_vfx::core::timeline::ShapeType::Polygon { sides, radius } => {
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(sides, frame, preset, fps));
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(radius, frame, preset, fps));
                    }
                    kagari_vfx::core::timeline::ShapeType::FreeformBezier { .. } => {}
                },
                _ => {}
            }
            if let Some(animator) = &mut layer.text_animator {
                if let Some(track) = animator.selector.offset_anim.as_mut() {
                    changed_tracks +=
                        usize::from(set_track_interpolation_preset(track, frame, preset, fps));
                }
            }
            if let Some(stack) = &mut layer.text_animator_stack {
                for animator in &mut stack.animators {
                    if let Some(track) = animator.selector.offset_anim.as_mut() {
                        changed_tracks +=
                            usize::from(set_track_interpolation_preset(track, frame, preset, fps));
                    }
                }
            }
            if let Some(camera) = camera {
                for track in [
                    camera.fov_animation.as_mut(),
                    camera.focus_distance_animation.as_mut(),
                    camera.aperture_animation.as_mut(),
                    camera.dof_max_blur_animation.as_mut(),
                    camera.dof_enabled_animation.as_mut(),
                ]
                .into_iter()
                .flatten()
                {
                    changed_tracks +=
                        usize::from(set_track_interpolation_preset(track, frame, preset, fps));
                }
            }
            if let Some(light) = light {
                if let Some(track) = light.intensity_animation.as_mut() {
                    changed_tracks +=
                        usize::from(set_track_interpolation_preset(track, frame, preset, fps));
                }
            }
            if changed_tracks > before {
                affected_keys.insert((layer_id, frame));
            }
        }
        if affected_keys.is_empty() {
            self.asset_status =
                crate::ame_studio_rust_i18n::tr("選択キーに適用できるアニメーションがありません");
            self.sync_bindings_logged();
        } else {
            self.sync_selected_layer_controls();
            self.mark_project_changed();
            self.name_last_history_action("イージングを適用");
            let label = crate::ame_studio_rust_i18n::tr(preset_coaching_label(preset));
            let count = affected_keys.len().to_string();
            self.asset_status = crate::ame_studio_rust_i18n::trf(
                "{label}: {count} 件のキーフレームに適用しました",
                &[&label, &count],
            );
            self.sync_bindings_logged();
        }
        !affected_keys.is_empty()
    }

    pub(crate) fn ease_selected_layer_keyframes(&mut self) {
        if !self.selected_keyframe_frames.is_empty() {
            self.apply_selected_keyframe_preset("easy_ease");
            return;
        }
        let Some(id) = self.selected_layer_id.clone() else {
            self.asset_status = crate::ame_studio_rust_i18n::tr(
                "キーフレームまたはレイヤーを選択してください (F9)",
            );
            self.sync_bindings_logged();
            return;
        };
        let composition = self.project_model.active_composition_mut();
        let camera_id = composition
            .layers
            .iter()
            .find(|layer| layer.id == id && !layer.locked)
            .and_then(|layer| match layer.scene_object.as_ref() {
                Some(kagari_vfx::core::timeline::SceneObjectRef::Camera { id }) => Some(id.clone()),
                _ => None,
            });
        let light_id = composition
            .layers
            .iter()
            .find(|layer| layer.id == id && !layer.locked)
            .and_then(light_id_for_layer);
        let (layers, cameras, lights) = (
            &mut composition.layers,
            &mut composition.cameras,
            &mut composition.lights,
        );
        let Some(layer) = layers
            .iter_mut()
            .find(|layer| layer.id == id && !layer.locked)
        else {
            return;
        };
        layer.easy_ease_transform();
        if let Some(track) = &mut layer.time_remap {
            track.easy_ease();
        }
        if layer.is_3d {
            layer.transform_3d.position.easy_ease();
            layer.transform_3d.rotation.easy_ease();
            layer.transform_3d.scale.easy_ease();
        }
        for effect in &mut layer.effects {
            for (_, parameter) in effect.effect_type.animatable_params() {
                use kagari_vfx::core::effect_params::ParamRef;
                match parameter {
                    ParamRef::Scalar(track) => track.easy_ease(),
                    ParamRef::Vec2(track) => track.easy_ease(),
                    ParamRef::Vec3(track) => track.easy_ease(),
                    ParamRef::Vec4Color(track) => track.easy_ease(),
                }
            }
        }
        for mask in &mut layer.masks {
            mask.path.vertices.easy_ease();
            mask.feather.easy_ease();
            mask.opacity.easy_ease();
            mask.expansion.easy_ease();
        }
        if let Some(trim) = &mut layer.trim_paths {
            trim.start.easy_ease();
            trim.end.easy_ease();
            trim.offset.easy_ease();
        }
        if let Some(animator) = &mut layer.text_animator {
            if let Some(track) = animator.selector.offset_anim.as_mut() {
                track.easy_ease();
            }
        }
        if let Some(stack) = &mut layer.text_animator_stack {
            for animator in &mut stack.animators {
                if let Some(track) = animator.selector.offset_anim.as_mut() {
                    track.easy_ease();
                }
            }
        }
        match &mut layer.layer_type {
            kagari_vfx::core::timeline::LayerType::Audio { volume, .. } => volume.easy_ease(),
            kagari_vfx::core::timeline::LayerType::Video {
                audio_wav: Some(_),
                audio_volume,
                ..
            } => audio_volume.easy_ease(),
            kagari_vfx::core::timeline::LayerType::Shape { shape_type, .. } => match shape_type {
                kagari_vfx::core::timeline::ShapeType::Rectangle {
                    width,
                    height,
                    corner_radius,
                } => {
                    width.easy_ease();
                    height.easy_ease();
                    corner_radius.easy_ease();
                }
                kagari_vfx::core::timeline::ShapeType::Ellipse { width, height } => {
                    width.easy_ease();
                    height.easy_ease();
                }
                kagari_vfx::core::timeline::ShapeType::Star {
                    points,
                    inner_radius,
                    outer_radius,
                } => {
                    points.easy_ease();
                    inner_radius.easy_ease();
                    outer_radius.easy_ease();
                }
                kagari_vfx::core::timeline::ShapeType::Polygon { sides, radius } => {
                    sides.easy_ease();
                    radius.easy_ease();
                }
                kagari_vfx::core::timeline::ShapeType::FreeformBezier { .. } => {}
            },
            _ => {}
        }
        if let Some(camera_id) = camera_id {
            if let Some(camera) = cameras.iter_mut().find(|camera| camera.id == camera_id) {
                for track in [
                    camera.fov_animation.as_mut(),
                    camera.focus_distance_animation.as_mut(),
                    camera.aperture_animation.as_mut(),
                    camera.dof_max_blur_animation.as_mut(),
                    camera.dof_enabled_animation.as_mut(),
                ]
                .into_iter()
                .flatten()
                {
                    track.easy_ease();
                }
            }
        }
        if let Some(light_id) = light_id {
            if let Some(light) = lights.iter_mut().find(|light| light.id == light_id) {
                if let Some(track) = light.intensity_animation.as_mut() {
                    track.easy_ease();
                }
            }
        }
        let name = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .find(|layer| layer.id == id)
            .map(|layer| layer.name.clone())
            .unwrap_or_default();
        self.asset_status =
            crate::ame_studio_rust_i18n::trf("全キーをイージーイーズ: {layer_name}", &[&name]);
        self.mark_project_changed();
        self.name_last_history_action("全キーにイージーイーズ");
        self.sync_bindings_logged();
    }

    pub(crate) fn jump_to_selected_keyframe(&mut self, forward: bool) {
        use crate::ame_studio_timeline_key_hover::KeyNavFeedback;
        let en = crate::ame_studio_rust_i18n::active_locale_is_en();
        let cur = self.current_frame;
        let comp = self.project_model.active_composition();
        let Some(layer) = self
            .selected_layer_id
            .as_deref()
            .and_then(|id| comp.layers.iter().find(|layer| layer.id == id))
        else {
            self.key_nav_feedback = Some(KeyNavFeedback {
                frame: cur,
                label: if en { "No layer selected" } else { "レイヤー未選択" }.to_owned(),
                boundary: true,
                started_at: std::time::Instant::now(),
            });
            self.asset_status = if en {
                "Keyframe jump: select a layer first".to_owned()
            } else {
                "キーフレーム移動: 先にレイヤーを選択してください".to_owned()
            };
            self.request_ui_redraw();
            return;
        };
        let mut frames = layer_keyframe_frames_for_composition(comp, layer);
        frames.sort_unstable();
        frames.dedup();
        let found = if forward {
            frames.iter().copied().find(|frame| *frame > cur)
        } else {
            frames.iter().copied().rev().find(|frame| *frame < cur)
        };
        match found {
            Some(target) => {
                self.current_frame = target;
                self.current_time = format_timecode(target, self.project_fps);
                self.reveal_frame_in_timeline(target);
                let idx = frames.iter().position(|&f| f == target).map(|i| i + 1).unwrap_or(1);
                let label = if en {
                    format!("◆ Key {idx}/{} · F{target}", frames.len())
                } else {
                    format!("◆ キー {idx}/{} · F{target}", frames.len())
                };
                self.key_nav_feedback = Some(KeyNavFeedback {
                    frame: target,
                    label,
                    boundary: false,
                    started_at: std::time::Instant::now(),
                });
            }
            None => {
                let label = if frames.is_empty() {
                    if en { "No keyframes".into() } else { "キーフレームなし".into() }
                } else if forward {
                    if en { format!("Last key · F{cur}") } else { format!("最後のキー · F{cur}") }
                } else if en {
                    format!("First key · F{cur}")
                } else {
                    format!("先頭のキー · F{cur}")
                };
                self.asset_status = label.clone();
                self.key_nav_feedback = Some(KeyNavFeedback {
                    frame: cur,
                    label,
                    boundary: true,
                    started_at: std::time::Instant::now(),
                });
            }
        }
        self.request_ui_redraw();
    }
}
