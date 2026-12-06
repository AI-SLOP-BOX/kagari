use super::flow_bake::*;
use super::warp_helpers::{is_plausible_resegment_area, latest_foreground_seed};
use super::segmentation::*;
use crate::core::keyframe::{InterpolationType, Keyframe};
use crate::core::mask::Mask;
use crate::core::property::Animatable;
use crate::core::timeline::TrackerPoint;

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    use super::*;

    #[test]
    fn roto_resegmentation_rejects_catastrophic_area_jumps() {
        let previous = [[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]];
        let stable = [[11.0, 10.0], [31.0, 10.0], [31.0, 30.0], [11.0, 30.0]];
        let inflated = [[5.0, 5.0], [35.0, 5.0], [35.0, 35.0], [5.0, 35.0]];
        let runaway = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];

        assert!(is_plausible_resegment_area(&previous, &stable));
        assert!(!is_plausible_resegment_area(&previous, &inflated));
        assert!(!is_plausible_resegment_area(&previous, &runaway));
        assert!(!is_plausible_resegment_area(&previous, &[]));
    }

    #[test]
    fn roto_propagation_rejects_oversized_frames_before_requesting_pixels() {
        let mask = square_mask();
        let provider_called = std::cell::Cell::new(false);
        let result = bake_optical_flow_roto_matte(
            &mask,
            &[],
            &crate::core::roto_brush_engine::RotoBrushSettings::default(),
            0,
            0,
            0,
            crate::core::roto_brush_engine::MAX_ROTO_FRAME_PIXELS as u32 + 1,
            1,
            |_| {
                provider_called.set(true);
                Some(Vec::new())
            },
        );

        assert!(result.is_err());
        assert!(!provider_called.get());
    }

    #[test]
    fn roto_propagation_cancels_during_matte_resegmentation() {
        use crate::core::roto_brush_engine::{RotoStroke, RotoStrokeType};

        let mask = Mask::new_rect("roto".into(), "Roto".into(), 8.0, 8.0, 16.0, 16.0);
        let width = 32;
        let height = 32;
        let mut pixels = vec![96u8; width * height * 4];
        for alpha in pixels.iter_mut().skip(3).step_by(4) {
            *alpha = 255;
        }
        let strokes = [
            RotoStroke {
                stroke_type: RotoStrokeType::Foreground,
                points: vec![[16.0, 16.0]],
                pressures: Vec::new(),
                radius: 3.0,
                frame: Some(0),
            },
            RotoStroke {
                stroke_type: RotoStrokeType::Background,
                points: vec![[2.0, 2.0]],
                pressures: Vec::new(),
                radius: 3.0,
                frame: Some(0),
            },
        ];
        let provider_calls = std::cell::Cell::new(0);
        let cancellation_checks = std::cell::Cell::new(0);
        let result = bake_optical_flow_roto_matte_cancellable(
            &mask,
            &strokes,
            &crate::core::roto_brush_engine::RotoBrushSettings::default(),
            0,
            0,
            1,
            width as u32,
            height as u32,
            |_| {
                provider_calls.set(provider_calls.get() + 1);
                Some(pixels.clone())
            },
            || {
                let checks = cancellation_checks.get() + 1;
                cancellation_checks.set(checks);
                checks >= 20
            },
        );

        assert!(result.is_err_and(|error| error.contains("cancelled")));
        assert!(provider_calls.get() >= 1, "cancel inside re-segmentation");
        assert!(cancellation_checks.get() >= 20);
    }

    #[test]
    fn roto_resegmentation_is_limited_to_dilated_motion_prior() {
        let mut matte = vec![255; 20 * 20];
        let boundary = [[6.0, 6.0], [13.0, 6.0], [13.0, 13.0], [6.0, 13.0]];

        assert!(constrain_matte_to_dilated_boundary(
            &mut matte,
            20,
            20,
            &boundary,
            2,
            &[],
        ));
        assert_eq!(matte[0], 0);
        assert_eq!(matte[3 * 20 + 3], 0);
        assert_eq!(matte[8 * 20 + 8], 255);
        assert_eq!(matte[15 * 20 + 15], 0);
    }

    #[test]
    fn roto_motion_prior_margin_stays_local_at_hd_and_uhd() {
        assert_eq!(roto_motion_prior_margin(1280, 720), 7);
        assert_eq!(roto_motion_prior_margin(1920, 1080), 10);
        assert_eq!(roto_motion_prior_margin(3840, 2160), 20);
        assert_eq!(roto_motion_prior_margin(128, 96), 2);
    }

    #[test]
    fn roto_resegmentation_seeds_from_the_latest_foreground_correction() {
        use crate::core::roto_brush_engine::{RotoStroke, RotoStrokeType};

        let strokes = [
            RotoStroke {
                stroke_type: RotoStrokeType::Foreground,
                points: vec![[20.0, 20.0]],
                pressures: Vec::new(),
                radius: 4.0,
                frame: Some(0),
            },
            RotoStroke {
                stroke_type: RotoStrokeType::Foreground,
                points: vec![[70.0, 40.0]],
                pressures: Vec::new(),
                radius: 4.0,
                frame: Some(12),
            },
        ];

        assert_eq!(latest_foreground_seed(&strokes), Some([70.0, 40.0]));
    }

    fn square_mask() -> Mask {
        // 12x12 square at origin
        crate::core::mask::Mask::new_rect("m".into(), "M".into(), 0.0, 0.0, 12.0, 12.0)
    }

    #[test]
    fn contour_tracing_thresholds_soft_alpha_instead_of_only_full_coverage() {
        let mut alpha = vec![0u8; 64 * 64];
        for y in 20..40 {
            for x in 20..40 {
                alpha[y * 64 + x] = 192;
            }
        }
        alpha[30 * 64 + 19] = 127;

        let polygon = trace_contour_to_polygon(&alpha, 64, 64, 0.0);

        assert!(polygon.len() >= 3);
        assert!(crate::core::mask::point_in_polygon(30.0, 30.0, &polygon));
        assert!(!crate::core::mask::point_in_polygon(19.0, 30.0, &polygon));
    }

    #[test]
    fn contour_tracing_caps_vertices_for_cpu_mask_rendering() {
        let (width, height) = (256usize, 256usize);
        let mut alpha = vec![0u8; width * height];
        for y in 8..248 {
            for x in 8..248 {
                let dx = x as f32 - 128.0;
                let dy = y as f32 - 128.0;
                if dx * dx + dy * dy <= 120.0 * 120.0 {
                    alpha[y * width + x] = 255;
                }
            }
        }

        let polygon = trace_contour_to_polygon(&alpha, width as u32, height as u32, 0.0);

        assert!(polygon.len() >= 3);
        assert!(polygon.len() <= 512);
        assert!(crate::core::mask::point_in_polygon(128.0, 128.0, &polygon));
    }

    #[test]
    fn roto_contour_uses_the_component_under_the_foreground_stroke() {
        let mut alpha = vec![0u8; 64 * 64];
        for y in 5..15 {
            for x in 5..15 {
                alpha[y * 64 + x] = 255;
            }
        }
        for y in 30..50 {
            for x in 30..50 {
                alpha[y * 64 + x] = 192;
            }
        }
        let strokes = [crate::core::roto_brush_engine::RotoStroke {
            stroke_type: crate::core::roto_brush_engine::RotoStrokeType::Foreground,
            points: vec![[40.0, 40.0]],
            pressures: Vec::new(),
            radius: 4.0,
            frame: Some(0),
        }];

        let polygon = trace_roto_matte_contour(&alpha, 64, 64, &strokes, 0.0);

        assert!(polygon.len() >= 3);
        assert!(crate::core::mask::point_in_polygon(40.0, 40.0, &polygon));
        assert!(!crate::core::mask::point_in_polygon(10.0, 10.0, &polygon));
    }

    #[test]
    fn roto_source_composition_clears_only_input_mattes_and_background() {
        use crate::core::timeline::{Composition, Layer, LayerType, TrackMatteMode};

        let mut composition =
            Composition::new("roto-source".into(), "Roto source".into(), 32, 32, 30, 3);
        composition.background_color = [0.0, 1.0, 0.0, 1.0];
        let mut target = Layer::new(
            "target".into(),
            "Target".into(),
            LayerType::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            },
            3,
        );
        target.masks.push(Mask::new_rect(
            "existing".into(),
            "Existing mask".into(),
            0.0,
            0.0,
            2.0,
            2.0,
        ));
        target.track_matte = TrackMatteMode::AlphaMatte;
        composition.layers.push(target);

        let source = crate::core::roto_assist::prepare_roto_brush_source(&composition, 0)
            .expect("selected source layer should exist");
        assert_eq!(source.background_color, [0.0; 4]);
        assert!(source.layers[0].masks.is_empty());
        assert_eq!(source.layers[0].track_matte, TrackMatteMode::None);

        let pixels = crate::core::software_renderer::render_frame_to_pixels_filtered(
            &source,
            0,
            source.width,
            source.height,
            0.0,
            0,
            Some(0),
        );
        let center = ((16 * 32 + 16) * 4) as usize;
        assert_eq!(&pixels[center..center + 4], &[255, 0, 0, 255]);
    }

    fn moving_tracker() -> TrackerPoint {
        let mut t = TrackerPoint::new("t".into(), "T".into(), [100.0, 100.0]);
        t.position = Animatable::Animated(vec![
            Keyframe::new(0, [100.0, 100.0], InterpolationType::Linear),
            Keyframe::new(10, [140.0, 90.0], InterpolationType::Linear),
        ]);
        t
    }

    #[test]
    fn test_bake_translates_shape_with_tracker() {
        let m = square_mask();
        let t = moving_tracker();
        let baked = bake_tracked_mask(&m, &t, 0, 10).expect("bakes");
        match &baked {
            Animatable::Animated(kfs) => {
                assert!(kfs.len() >= 2);
                let first = kfs[0].value.clone();
                let last = kfs.last().unwrap().value.clone();
                // Shape translated by (40, -10)
                assert!((last[0][0] - first[0][0] - 40.0).abs() < 0.01);
                assert!((last[0][1] - first[0][1] + 10.0).abs() < 0.01);
            }
            _ => panic!("expected animated"),
        }
    }

    #[test]
    fn bake_tracked_mask_uses_the_selected_tracker_point() {
        let mask = square_mask();
        let stationary = TrackerPoint::new("stationary".into(), "Stationary".into(), [0.0, 0.0]);
        let selected = moving_tracker();
        let baked = bake_tracked_mask_from_trackers(&mask, &[stationary, selected], 1, 0, 10)
            .expect("selected tracker should bake");
        let Animatable::Animated(keyframes) = baked else {
            panic!("expected animated mask")
        };
        assert_eq!(keyframes.first().unwrap().value[0], [0.0, 0.0]);
        assert!((keyframes.last().unwrap().value[0][0] - 40.0).abs() < 0.01);
        assert!((keyframes.last().unwrap().value[0][1] + 10.0).abs() < 0.01);
    }

    #[test]
    fn bake_tracked_mask_rejects_missing_tracker_index() {
        let error = bake_tracked_mask_from_trackers(&square_mask(), &[], 0, 0, 10)
            .expect_err("missing tracker must be reported");
        assert!(error.contains("tracker point 1"));
    }

    #[test]
    fn bake_tracked_mask_rejects_non_finite_tracker_data() {
        let mask = square_mask();
        let mut invalid_mask = mask.clone();
        invalid_mask.path.vertices =
            Animatable::new_constant(vec![[f32::NAN, 10.0], [20.0, 10.0], [20.0, 20.0]]);
        assert!(bake_tracked_mask(&invalid_mask, &moving_tracker(), 0, 1)
            .expect_err("non-finite mask vertices must fail")
            .contains("base mask contains non-finite"));

        let non_finite = TrackerPoint::new("bad".into(), "Bad tracker".into(), [f32::NAN, 10.0]);
        assert!(bake_tracked_mask(&mask, &non_finite, 0, 1)
            .expect_err("non-finite anchor must fail")
            .contains("not finite"));

        let mut non_finite_later = TrackerPoint::new("later".into(), "Later".into(), [0.0, 0.0]);
        non_finite_later.position = Animatable::Animated(vec![
            Keyframe::new(0, [0.0, 0.0], InterpolationType::Linear),
            Keyframe::new(1, [f32::INFINITY, 0.0], InterpolationType::Linear),
        ]);
        assert!(bake_tracked_mask(&mask, &non_finite_later, 0, 1)
            .expect_err("non-finite later position must fail")
            .contains("frame 1"));

        let mut overflowing = TrackerPoint::new("overflow".into(), "Overflow".into(), [0.0, 0.0]);
        overflowing.position = Animatable::Animated(vec![
            Keyframe::new(0, [-f32::MAX, 0.0], InterpolationType::Linear),
            Keyframe::new(1, [f32::MAX, 0.0], InterpolationType::Linear),
        ]);
        assert!(bake_tracked_mask(&mask, &overflowing, 0, 1)
            .expect_err("overflowing displacement must fail")
            .contains("displacement is not finite"));
    }

    #[test]
    fn optical_flow_propagation_tracks_local_frame_motion() {
        fn textured_frame(width: u32, height: u32, shift_x: i32) -> Vec<u8> {
            let mut rgba = vec![0u8; width as usize * height as usize * 4];
            for y in 0..height {
                for x in 0..width {
                    let source_x = x as i32 - shift_x;
                    let index = ((y * width + x) * 4) as usize;
                    if source_x >= 0 && source_x < width as i32 {
                        let mut value = (source_x as u32)
                            .wrapping_mul(0x045d_9f3b)
                            .wrapping_add(y.wrapping_mul(0x119d_e1f3));
                        value ^= value >> 16;
                        value = value.wrapping_mul(0x045d_9f3b);
                        value ^= value >> 16;
                        rgba[index] = value as u8;
                        rgba[index + 1] = (value >> 8) as u8;
                        rgba[index + 2] = (value >> 16) as u8;
                        rgba[index + 3] = 255;
                    }
                }
            }
            rgba
        }

        let mask = Mask::new_rect("roto".into(), "Roto".into(), 40.0, 30.0, 16.0, 16.0);
        let left = textured_frame(128, 96, -6);
        let source = textured_frame(128, 96, 0);
        let right = textured_frame(128, 96, 6);
        let baked = bake_optical_flow_mask(&mask, 1, 0, 2, 128, 96, |frame| {
            Some(match frame {
                0 => left.clone(),
                1 => source.clone(),
                _ => right.clone(),
            })
        })
        .expect("bidirectional flow propagation should bake");

        let Animatable::Animated(keyframes) = baked else {
            panic!("expected animated mask path");
        };
        assert_eq!(keyframes.len(), 3);
        assert_eq!(keyframes[0].frame, 0);
        assert_eq!(keyframes[1].frame, 1);
        assert_eq!(keyframes[2].frame, 2);
        let left_point = keyframes[0].value[0];
        let anchor_point = keyframes[1].value[0];
        let right_point = keyframes[2].value[0];
        assert!(
            (left_point[0] - anchor_point[0] + 6.0).abs() <= 1.0,
            "left flow was {:?} from anchor {:?}",
            left_point,
            anchor_point
        );
        assert!(
            (right_point[0] - anchor_point[0] - 6.0).abs() <= 1.0,
            "right flow was {:?} from anchor {:?}",
            right_point,
            anchor_point
        );
        assert!((left_point[1] - anchor_point[1]).abs() <= 1.0);
        assert!((right_point[1] - anchor_point[1]).abs() <= 1.0);
    }

    #[test]
    fn optical_flow_propagation_resegments_user_corrections_on_occluded_frames() {
        fn frame(with_occluder: bool) -> Vec<u8> {
            let (width, height) = (128usize, 96usize);
            let mut pixels = vec![0u8; width * height * 4];
            for y in 0..height {
                for x in 0..width {
                    let index = (y * width + x) * 4;
                    let subject = (40..=84).contains(&x) && (28..=68).contains(&y);
                    let occluder =
                        with_occluder && (60..=68).contains(&x) && (20..=76).contains(&y);
                    let color = if occluder {
                        [20, 220, 20, 255]
                    } else if subject {
                        [220, 20, 20, 255]
                    } else {
                        [20, 40, 220, 255]
                    };
                    pixels[index..index + 4].copy_from_slice(&color);
                }
            }
            pixels
        }

        fn contains(polygon: &[[f32; 2]], point: [f32; 2]) -> bool {
            let mut inside = false;
            let mut previous = polygon.len() - 1;
            for current in 0..polygon.len() {
                let a = polygon[current];
                let b = polygon[previous];
                if (a[1] > point[1]) != (b[1] > point[1])
                    && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
                {
                    inside = !inside;
                }
                previous = current;
            }
            inside
        }

        let anchor = frame(false);
        let occluded = frame(true);
        let mask = Mask::new_rect("roto".into(), "Roto".into(), 36.0, 24.0, 52.0, 48.0);
        let strokes = vec![
            crate::core::roto_brush_engine::RotoStroke {
                stroke_type: crate::core::roto_brush_engine::RotoStrokeType::Foreground,
                points: vec![[48.0, 48.0], [52.0, 48.0]],
                pressures: Vec::new(),
                radius: 4.0,
                frame: Some(1),
            },
            crate::core::roto_brush_engine::RotoStroke {
                stroke_type: crate::core::roto_brush_engine::RotoStrokeType::Background,
                points: vec![[30.0, 48.0]],
                pressures: Vec::new(),
                radius: 4.0,
                frame: Some(1),
            },
            crate::core::roto_brush_engine::RotoStroke {
                stroke_type: crate::core::roto_brush_engine::RotoStrokeType::Background,
                points: vec![[92.0, 48.0]],
                pressures: Vec::new(),
                radius: 4.0,
                frame: Some(1),
            },
            crate::core::roto_brush_engine::RotoStroke {
                stroke_type: crate::core::roto_brush_engine::RotoStrokeType::Background,
                points: vec![[64.0, 48.0]],
                pressures: Vec::new(),
                radius: 6.0,
                frame: Some(2),
            },
        ];
        let baked = bake_optical_flow_roto_matte(
            &mask,
            &strokes,
            &crate::core::roto_brush_engine::RotoBrushSettings {
                feather_radius: 0.0,
                contrast: 1.0,
                ..Default::default()
            },
            1,
            1,
            2,
            128,
            96,
            |frame| {
                Some(if frame == 1 {
                    anchor.clone()
                } else {
                    occluded.clone()
                })
            },
        )
        .expect("corrected roto should propagate through the occlusion");
        let Animatable::Animated(keyframes) = baked else {
            panic!("expected per-frame roto keys");
        };
        let vertex_count = keyframes[0].value.len();
        assert!(keyframes
            .iter()
            .all(|keyframe| keyframe.value.len() == vertex_count));
        let corrected = &keyframes
            .iter()
            .find(|keyframe| keyframe.frame == 2)
            .expect("corrected frame must have a key")
            .value;
        assert!(
            contains(corrected, [50.0, 48.0]),
            "visible subject was lost"
        );
        assert!(
            !contains(corrected, [64.0, 48.0]),
            "occluder correction was ignored"
        );
    }

    #[test]
    fn test_empty_base_mask_errors() {
        let mut m = Mask::new_rect("e".into(), "E".into(), 0.0, 0.0, 8.0, 8.0);
        m.path.vertices = Animatable::Animated(vec![]); // no vertices at all
        let t = moving_tracker();
        assert!(bake_tracked_mask(&m, &t, 0, 10).is_err());
    }

    #[test]
    fn test_bake_rejects_reversed_frame_range() {
        let m = square_mask();
        let t = moving_tracker();
        let error = bake_tracked_mask(&m, &t, 10, 9).expect_err("reversed range is invalid");
        assert!(error.contains("end frame"));
    }

    #[test]
    fn test_bake_includes_end_frame_without_u32_overflow() {
        let m = square_mask();
        let t = TrackerPoint::new("t".into(), "T".into(), [5.0, 5.0]);
        let baked = bake_tracked_mask(&m, &t, u32::MAX - 1, u32::MAX).expect("bakes safely");
        let Animatable::Animated(kfs) = baked else {
            panic!("expected animated mask")
        };
        assert_eq!(
            kfs.iter().map(|kf| kf.frame).collect::<Vec<_>>(),
            [u32::MAX - 1, u32::MAX]
        );
    }

    #[test]
    fn test_static_tracker_yields_constant_motion() {
        let m = square_mask();
        let t = TrackerPoint::new("t".into(), "T".into(), [5.0, 5.0]);
        let baked = bake_tracked_mask(&m, &t, 0, 20).expect("bakes");
        if let Animatable::Animated(kfs) = &baked {
            let first = kfs[0].value.clone();
            let last = kfs.last().unwrap().value.clone();
            assert_eq!(first[0], last[0], "no motion → identical vertices");
        } else {
            panic!("expected animated");
        }
    }

    #[test]
    fn test_roto_brush_segmentation_and_refine_edge() {
        let width = 16u32;
        let height = 16u32;
        let mut img = vec![0u8; (width * height * 4) as usize];

        // Left half Red (Foreground subject), Right half Blue (Background)
        for y in 0..height {
            for x in 0..width {
                let idx = ((y * width + x) * 4) as usize;
                if x < 8 {
                    img[idx] = 250;
                    img[idx + 1] = 20;
                    img[idx + 2] = 20;
                    img[idx + 3] = 255;
                } else {
                    img[idx] = 20;
                    img[idx + 1] = 20;
                    img[idx + 2] = 250;
                    img[idx + 3] = 255;
                }
            }
        }

        let strokes = vec![
            RotoStroke {
                is_foreground: true,
                points: vec![[4.0, 8.0]],
                radius: 2.0,
            },
            RotoStroke {
                is_foreground: false,
                points: vec![[12.0, 8.0]],
                radius: 2.0,
            },
        ];

        let rough_mask = segment_roto_brush(&img, width, height, &strokes);
        assert_eq!(
            rough_mask[8 * 16 + 2],
            255,
            "Left half must be segmented as foreground"
        );
        assert_eq!(
            rough_mask[8 * 16 + 14],
            0,
            "Right half must be segmented as background"
        );

        let refined = refine_edge_guided_filter(&img, &rough_mask, width, height, 2, 0.01);
        assert_eq!(refined.len(), (width * height) as usize);
        assert!(refined[8 * 16 + 2] > 200);
    }

    #[test]
    fn roto_refinement_changes_geometry_and_mask_render_settings() {
        let mut mask = square_mask();
        let original = mask.path.vertices.evaluate(0);

        assert!(apply_roto_refinement(&mut mask, 0, 4.0, 6.0, -2.5));

        let refined = mask.path.vertices.evaluate(0);
        assert_eq!(refined.len(), original.len());
        assert_ne!(refined, original);
        assert_eq!(mask.feather.evaluate(0), 6.0);
        assert_eq!(mask.expansion.evaluate(0), -2.5);
    }

    #[test]
    fn roto_matte_corrections_are_frame_keyed_and_hold_variable_vertex_counts() {
        let mut mask = square_mask();
        let original = mask.path.vertices.evaluate(0);
        let first = vec![[1.0, 1.0], [5.0, 1.0], [3.0, 5.0]];
        let corrected = vec![[2.0, 1.0], [6.0, 1.0], [7.0, 3.0], [3.0, 6.0]];
        assert!(set_roto_matte_keyframe(&mut mask, 4, first.clone()));
        assert!(set_roto_matte_keyframe(&mut mask, 8, corrected.clone()));
        assert_eq!(mask.path.vertices.evaluate(3), original);
        assert_eq!(mask.path.vertices.evaluate(4), first);
        assert_eq!(mask.path.vertices.evaluate(7), first);
        assert_eq!(mask.path.vertices.evaluate(8), corrected);
        assert!(!set_roto_matte_keyframe(
            &mut mask,
            9,
            vec![[f32::NAN, 0.0], [1.0, 0.0], [0.0, 1.0]],
        ));
    }

    #[test]
    fn roto_refinement_preserves_animated_vertex_tracks_and_bounds_growth() {
        let mut mask = square_mask();
        let vertices = mask.path.vertices.evaluate(0);
        mask.path.vertices = Animatable::new_animated(vec![
            Keyframe::new(0, vertices.clone(), InterpolationType::Linear),
            Keyframe::new(10, vertices, InterpolationType::Linear),
        ]);
        mask.feather = Animatable::new_animated(vec![
            Keyframe::new(0, 2.0, InterpolationType::Linear),
            Keyframe::new(20, 4.0, InterpolationType::Linear),
        ]);
        mask.expansion = Animatable::new_animated(vec![
            Keyframe::new(0, -2.0, InterpolationType::Linear),
            Keyframe::new(20, 2.0, InterpolationType::Linear),
        ]);

        apply_roto_refinement(&mut mask, 10, 10.0, 3.0, 1.0);

        let Animatable::Animated(keyframes) = &mask.path.vertices else {
            panic!("refinement must preserve animation")
        };
        assert_eq!(keyframes.len(), 2);
        assert!(keyframes.iter().all(|keyframe| keyframe.value.len() == 4));
        assert_eq!(mask.feather.keyframes().unwrap().len(), 3);
        assert_eq!(mask.expansion.keyframes().unwrap().len(), 3);
        assert_eq!(mask.feather.evaluate(0), 2.0);
        assert_eq!(mask.feather.evaluate(10), 3.0);
        assert_eq!(mask.feather.evaluate(20), 4.0);
        assert_eq!(mask.expansion.evaluate(0), -2.0);
        assert_eq!(mask.expansion.evaluate(10), 1.0);
        assert_eq!(mask.expansion.evaluate(20), 2.0);
    }
}
