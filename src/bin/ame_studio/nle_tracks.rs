use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NleTrackKind {
    Video,
    Audio,
    Overlay,
    Scene3D,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NleTrackLane {
    pub id: String,
    pub label: String,
    pub kind: NleTrackKind,
    pub clips: Vec<usize>,
}

pub(crate) fn classify_layer_nle_kind(layer: &kagari_vfx::core::timeline::Layer) -> NleTrackKind {
    use kagari_vfx::core::timeline::LayerType;
    if layer.is_adjustment_layer {
        return NleTrackKind::Overlay;
    }
    if layer.scene_object.is_some() {
        return NleTrackKind::Scene3D;
    }
    match &layer.layer_type {
        LayerType::Audio { .. } => NleTrackKind::Audio,
        LayerType::Text { .. } | LayerType::Shape { .. } => NleTrackKind::Overlay,
        LayerType::Model3D { .. } | LayerType::Null => NleTrackKind::Scene3D,
        LayerType::Video { .. }
        | LayerType::Image { .. }
        | LayerType::Solid { .. }
        | LayerType::PreComp { .. } => NleTrackKind::Video,
        _ => NleTrackKind::Overlay,
    }
}

/// Packs timeline layers into non-overlapping horizontal NLE tracks (`V1`, `V2`, `A1`, ...).
pub(crate) fn pack_layers_into_nle_tracks(
    layers: &[kagari_vfx::core::timeline::Layer],
) -> Vec<NleTrackLane> {
    let mut lanes: Vec<NleTrackLane> = Vec::new();
    let mut lane_last_out: Vec<u32> = Vec::new();
    let mut video_count = 0usize;
    let mut audio_count = 0usize;
    let mut overlay_count = 0usize;
    let mut scene3d_count = 0usize;

    for (idx, layer) in layers.iter().enumerate() {
        let kind = classify_layer_nle_kind(layer);
        let in_f = layer.in_frame;
        let out_f = layer.out_frame.max(in_f);

        let mut placed = false;
        for (lane_idx, lane) in lanes.iter_mut().enumerate() {
            if lane.kind == kind && lane_last_out[lane_idx] < in_f {
                lane.clips.push(idx);
                lane_last_out[lane_idx] = out_f;
                placed = true;
                break;
            }
        }
        if !placed {
            let label = match kind {
                NleTrackKind::Video => {
                    video_count += 1;
                    format!("V{}", video_count)
                }
                NleTrackKind::Audio => {
                    audio_count += 1;
                    format!("A{}", audio_count)
                }
                NleTrackKind::Overlay => {
                    overlay_count += 1;
                    format!("G{}", overlay_count)
                }
                NleTrackKind::Scene3D => {
                    scene3d_count += 1;
                    format!("3D{}", scene3d_count)
                }
            };
            lanes.push(NleTrackLane {
                id: format!("nle_{}", label.to_lowercase()),
                label,
                kind,
                clips: vec![idx],
            });
            lane_last_out.push(out_f);
        }
    }

    lanes
}

pub(crate) fn nle_track_row_height() -> f64 {
    28.0
}

pub(crate) fn hit_test_nle_track_clip(
    layers: &[kagari_vfx::core::timeline::Layer],
    lanes: &[NleTrackLane],
    content_y: f64,
    frame_at_x: f64,
) -> Option<usize> {
    if content_y < 0.0 {
        return None;
    }
    let lane_idx = (content_y / nle_track_row_height()).floor() as usize;
    let lane = lanes.get(lane_idx)?;
    let frame_round = frame_at_x.round().max(0.0) as u32;
    for &layer_idx in lane.clips.iter().rev() {
        if let Some(layer) = layers.get(layer_idx) {
            if frame_round >= layer.in_frame && frame_round <= layer.out_frame.max(layer.in_frame) {
                return Some(layer_idx);
            }
        }
    }
    lane.clips.first().copied()
}

pub(crate) fn draw_nle_tracks_canvas(
    scene: &mut Scene,
    context: &mut CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    frame: u32,
    duration_frames: u32,
    timeline_start: f64,
    visible_frames: f64,
    vertical_scroll: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    selected_layer_id: Option<&str>,
) {
    let canvas_rect = Rect::new(x, y, x + width, y + height);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(11, 12, 14),
        None,
        &canvas_rect,
    );
    let tracks_top = y + 22.0;
    let ruler_rect = Rect::new(x, y, x + width, tracks_top);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(19, 21, 25),
        None,
        &ruler_rect,
    );

    let visible_frames = visible_frames.max(1.0);
    let grid = Stroke::new(1.0);
    for tick in 0..=20 {
        let tick_x = x + width * tick as f64 / 20.0;
        let is_major = tick % 4 == 0;
        if is_major {
            scene.stroke(
                &grid,
                Affine::IDENTITY,
                Color::from_rgb8(34, 38, 46),
                None,
                &Line::new((tick_x, y), (tick_x, y + height)),
            );
        }
        let tick_top = if is_major { y + 10.0 } else { y + 15.0 };
        scene.stroke(
            &grid,
            Affine::IDENTITY,
            Color::from_rgb8(72, 80, 96),
            None,
            &Line::new((tick_x, tick_top), (tick_x, tracks_top)),
        );
    }

    let lanes = pack_layers_into_nle_tracks(layers);
    let row_h = nle_track_row_height();
    let visible_bottom = y + height;

    for (lane_idx, lane) in lanes.iter().enumerate() {
        let row_y = tracks_top + (lane_idx as f64) * row_h - vertical_scroll;
        if row_y + row_h < tracks_top || row_y > visible_bottom {
            continue;
        }
        let row_bg = if lane_idx % 2 == 0 {
            Color::from_rgb8(15, 17, 21)
        } else {
            Color::from_rgb8(18, 20, 25)
        };
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            row_bg,
            None,
            &Rect::new(x, row_y, x + width, row_y + row_h),
        );
        scene.stroke(
            &Stroke::new(0.8),
            Affine::IDENTITY,
            Color::from_rgb8(30, 34, 42),
            None,
            &Line::new((x, row_y + row_h), (x + width, row_y + row_h)),
        );

        let badge_color = match lane.kind {
            NleTrackKind::Video => Color::from_rgb8(42, 74, 128),
            NleTrackKind::Audio => Color::from_rgb8(36, 98, 76),
            NleTrackKind::Overlay => Color::from_rgb8(102, 68, 128),
            NleTrackKind::Scene3D => Color::from_rgb8(122, 82, 38),
        };
        let badge_rect = RoundedRect::new(x + 4.0, row_y + 4.0, x + 36.0, row_y + row_h - 4.0, 4.0);
        scene.fill(Fill::NonZero, Affine::IDENTITY, badge_color, None, &badge_rect);
        context.draw_text(
            scene,
            bounds,
            &lane.label,
            x + 9.0,
            row_y + 6.0,
            10.5,
            Color::from_rgb8(236, 242, 250),
            None,
        );

        for &layer_idx in &lane.clips {
            let Some(layer) = layers.get(layer_idx) else {
                continue;
            };
            let start_f = f64::from(layer.in_frame);
            let end_f = f64::from(layer.out_frame.max(layer.in_frame).saturating_add(1));
            let clip_x0 = (x + width * (start_f - timeline_start) / visible_frames).max(x + 40.0);
            let clip_x1 = (x + width * (end_f - timeline_start) / visible_frames).min(x + width);
            if clip_x1 <= clip_x0 {
                continue;
            }
            let is_selected = selected_layer_id == Some(layer.id.as_str());
            let fill = match lane.kind {
                NleTrackKind::Video => Color::from_rgb8(54, 102, 182),
                NleTrackKind::Audio => Color::from_rgb8(44, 134, 96),
                NleTrackKind::Overlay => Color::from_rgb8(126, 82, 168),
                NleTrackKind::Scene3D => Color::from_rgb8(168, 108, 48),
            };
            let clip_rect = RoundedRect::new(
                clip_x0 + 1.0,
                row_y + 3.0,
                (clip_x1 - 1.0).max(clip_x0 + 5.0),
                row_y + row_h - 3.0,
                4.0,
            );
            scene.fill(Fill::NonZero, Affine::IDENTITY, fill, None, &clip_rect);
            if is_selected {
                scene.stroke(
                    &Stroke::new(1.8),
                    Affine::IDENTITY,
                    Color::from_rgb8(130, 212, 255),
                    None,
                    &clip_rect,
                );
            }
            let clip_w = clip_x1 - clip_x0;
            if clip_w > 34.0 {
                let max_chars = ((clip_w - 10.0) / 7.0).floor().max(1.0) as usize;
                let title: String = layer.name.chars().take(max_chars).collect();
                context.draw_text(
                    scene,
                    bounds,
                    &title,
                    clip_x0 + 5.0,
                    row_y + 6.0,
                    10.5,
                    Color::from_rgb8(245, 247, 250),
                    None,
                );
            }
        }
    }

    let clamped_frame = frame.min(duration_frames.saturating_sub(1));
    let playhead_x = x + width * (f64::from(clamped_frame) - timeline_start) / visible_frames;
    if playhead_x >= x && playhead_x <= x + width {
        scene.stroke(
            &Stroke::new(2.0),
            Affine::IDENTITY,
            Color::from_rgb8(255, 86, 86),
            None,
            &Line::new((playhead_x, y), (playhead_x, y + height)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kagari_vfx::core::timeline::{Layer, LayerType};

    #[test]
    fn non_overlapping_videos_pack_into_single_nle_track() {
        let mut l1 = Layer::new(
            "v1".into(),
            "Cut 1".into(),
            LayerType::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            },
            100,
        );
        l1.in_frame = 0;
        l1.out_frame = 29;
        let mut l2 = Layer::new(
            "v2".into(),
            "Cut 2".into(),
            LayerType::Solid {
                color: [0.0, 1.0, 0.0, 1.0],
            },
            100,
        );
        l2.in_frame = 30;
        l2.out_frame = 59;
        let mut l3 = Layer::new(
            "v3".into(),
            "Overlay".into(),
            LayerType::Solid {
                color: [0.0, 0.0, 1.0, 1.0],
            },
            100,
        );
        l3.in_frame = 20;
        l3.out_frame = 45;

        let layers = vec![l1, l2, l3];
        let lanes = pack_layers_into_nle_tracks(&layers);
        assert_eq!(lanes.len(), 2);
        assert_eq!(lanes[0].label, "V1");
        assert_eq!(lanes[0].clips, vec![0, 1]);
        assert_eq!(lanes[1].label, "V2");
        assert_eq!(lanes[1].clips, vec![2]);
        assert_eq!(hit_test_nle_track_clip(&layers, &lanes, 10.0, 35.0), Some(1));
    }
}
