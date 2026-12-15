use super::*;
use crate::core::property::Animatable;
use crate::core::timeline::{
    BlendMode, Composition, Effect, EffectType, Layer, LayerType, ShapeType, TrackMatteMode,
};

fn write_gray_png(path: &std::path::Path, gray: u8) {
    let img = image::GrayImage::from_pixel(4, 4, image::Luma([gray]));
    image::DynamicImage::ImageLuma8(img)
        .save_with_format(path, image::ImageFormat::Png)
        .expect("save png");
}

fn write_gray_webp(path: &std::path::Path, gray: u8) {
    let img = image::GrayImage::from_pixel(4, 4, image::Luma([gray]));
    image::DynamicImage::ImageLuma8(img)
        .save_with_format(path, image::ImageFormat::WebP)
        .expect("save webp");
}

fn write_rgba_webp(path: &std::path::Path, color: [u8; 4]) {
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba(color));
    image::DynamicImage::ImageRgba8(image)
        .save_with_format(path, image::ImageFormat::WebP)
        .expect("save RGBA WebP");
}

include!("tests/cases_01.rs");
include!("tests/cases_02.rs");
include!("tests/cases_03.rs");

#[cfg(test)]
mod render_size_guard_tests {
    use super::*;
    use crate::core::timeline::{Composition, Layer, LayerType};

    fn tiny_comp() -> Composition {
        let mut comp = Composition::new("c".into(), "Guard".into(), 32, 32, 30, 30);
        let l = Layer::new(
            "l".into(),
            "S".into(),
            LayerType::Solid { color: [1.0; 4] },
            30,
        );
        comp.layers.push(l);
        comp
    }

    #[test]
    fn test_zero_and_huge_dimensions_return_empty() {
        let comp = tiny_comp();
        // Zero dimensions
        assert!(render_frame_to_pixels(&comp, 0, 0, 32, 0.0, 0).is_empty());
        assert!(render_frame_to_pixels(&comp, 0, 32, 0, 0.0, 0).is_empty());
        // Huge dimensions (would be ~40 GB) must be rejected without allocating
        assert!(render_frame_to_pixels(&comp, 0, 100_000, 100_000, 0.0, 0).is_empty());
        assert!(render_frame_to_pixels(&comp, 0, u32::MAX, u32::MAX, 0.0, 0).is_empty());
    }

    #[test]
    fn test_max_dimension_still_renders_small() {
        let comp = tiny_comp();
        let pixels = render_frame_to_pixels(&comp, 0, 16, 16, 0.0, 0);
        assert_eq!(pixels.len(), 16 * 16 * 4);
    }

    #[test]
    fn test_rgba_buffer_size_overflow_safe() {
        assert!(rgba_buffer_size(u32::MAX, u32::MAX).is_none());
        assert!(rgba_buffer_size(0, 0).is_none());
        assert_eq!(rgba_buffer_size(2, 2), Some(16));
        assert!(rgba_buffer_size(16384, 16384).is_none());
        assert_eq!(rgba_buffer_size(8192, 8192), Some(8192 * 8192 * 4));
    }
}

#[cfg(test)]
mod cancel_tests {
    use super::*;
    use crate::core::timeline::{Composition, Layer, LayerType};
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    fn busy_comp(layers: usize) -> Composition {
        let mut comp = Composition::new("c".into(), "Cancel".into(), 64, 64, 30, 30);
        for i in 0..layers {
            let mut l = Layer::new(
                format!("l{}", i),
                format!("L{}", i),
                LayerType::Solid { color: [0.5; 4] },
                30,
            );
            l.transform.position = crate::core::property::Animatable::new_constant([32.0, 32.0]);
            comp.layers.push(l);
        }
        comp
    }

    #[test]
    fn test_cancel_flag_stops_layer_processing() {
        let comp = busy_comp(200);
        let flag = Arc::new(AtomicBool::new(true)); // cancelled from the start
        set_render_cancel_flag(Some(flag.clone()));

        let pixels = render_frame_to_pixels(&comp, 0, 64, 64, 0.0, 0);
        // Buffer is still valid; but no layer work should have happened
        assert_eq!(pixels.len(), 64 * 64 * 4);
        // Background-only buffer: no bright solid pixels
        let bright = (0..pixels.len())
            .step_by(4)
            .filter(|&i| pixels[i] > 100)
            .count();
        assert_eq!(bright, 0, "cancelled render must not composite layers");

        set_render_cancel_flag(None);

        // Without the flag the same comp renders layers normally
        let pixels2 = render_frame_to_pixels(&comp, 0, 64, 64, 0.0, 0);
        let bright2 = (0..pixels2.len())
            .step_by(4)
            .filter(|&i| pixels2[i] > 100)
            .count();
        assert!(bright2 > 0, "un-cancelled render must composite layers");
    }

    #[test]
    fn pre_cancelled_render_returns_the_composition_background() {
        let mut comp = busy_comp(10);
        comp.background_color = [0.2, 0.4, 0.6, 0.8];
        let flag = Arc::new(AtomicBool::new(true));

        let pixels =
            with_render_cancel_flag(flag, || render_frame_to_pixels(&comp, 0, 64, 64, 0.0, 0));

        assert_eq!(pixels.len(), 64 * 64 * 4);
        assert_eq!(&pixels[..4], &[51, 102, 153, 204]);
    }

    #[test]
    fn test_clearing_flag_restores_full_render() {
        let comp = busy_comp(10);
        let flag = Arc::new(AtomicBool::new(false));
        set_render_cancel_flag(Some(flag.clone()));
        set_render_cancel_flag(None); // cleared — must behave as default

        let pixels = render_frame_to_pixels(&comp, 0, 64, 64, 0.0, 0);
        let bright = (0..pixels.len())
            .step_by(4)
            .filter(|&i| pixels[i] > 100)
            .count();
        assert!(bright > 0);
    }
}

#[cfg(test)]
mod watchdog_tests {
    use super::*;
    use crate::core::timeline::{Composition, Layer, LayerType};

    fn comp(layers: usize) -> Composition {
        let mut c = Composition::new("c".into(), "Watchdog".into(), 64, 64, 30, 30);
        for i in 0..layers {
            let mut l = Layer::new(
                format!("l{}", i),
                format!("L{}", i),
                LayerType::Solid { color: [0.6; 4] },
                30,
            );
            l.transform.position = crate::core::property::Animatable::new_constant([32.0, 32.0]);
            c.layers.push(l);
        }
        c
    }

    #[test]
    fn test_fast_render_completes_without_timeout() {
        let (pixels, timed_out) = render_frame_with_deadline(
            &comp(5),
            0,
            64,
            64,
            0.0,
            0,
            std::time::Duration::from_secs(5),
        );
        assert!(!timed_out);
        assert_eq!(pixels.len(), 64 * 64 * 4);
        // Layers must actually be composited
        let bright = (0..pixels.len())
            .step_by(4)
            .filter(|&i| pixels[i] > 100)
            .count();
        assert!(bright > 0);
    }

    #[test]
    fn test_deadline_aborts_render_early() {
        // Generous layer count; deadline so short the render cannot finish
        let start = std::time::Instant::now();
        let (pixels, timed_out) = render_frame_with_deadline(
            &comp(2000),
            0,
            256,
            256,
            0.0,
            0,
            std::time::Duration::from_millis(5),
        );
        let elapsed = start.elapsed();
        assert!(timed_out, "render must report timeout");
        assert!(
            elapsed < std::time::Duration::from_millis(2000),
            "watchdog must return promptly, took {:?}",
            elapsed
        );
        // Partial buffer is still a valid allocation
        assert_eq!(pixels.len(), 256 * 256 * 4);
    }

    #[test]
    fn test_watchdog_does_not_leak_cancel_state() {
        // After a timed-out render, normal renders must work again
        let _ = render_frame_with_deadline(
            &comp(500),
            0,
            128,
            128,
            0.0,
            0,
            std::time::Duration::from_millis(1),
        );
        let pixels = render_frame_to_pixels(&comp(3), 0, 64, 64, 0.0, 0);
        let bright = (0..pixels.len())
            .step_by(4)
            .filter(|&i| pixels[i] > 100)
            .count();
        assert!(
            bright > 0,
            "cancel state must not leak into subsequent renders"
        );
    }

    #[test]
    fn test_resolution_invariant_color_effects_preview_parity() {
        use crate::core::property::Animatable;
        use crate::core::timeline::{Effect, EffectType};
        let mut c = comp(1);
        c.width = 1920;
        c.height = 1080;
        c.layers[0].transform.position = Animatable::Constant([0.0, 0.0]);
        c.layers[0].transform.scale = Animatable::Constant([4000.0, 4000.0]);
        c.layers[0].effects.push(Effect {
            id: "e1".into(),
            name: "Tint".into(),
            effect_type: EffectType::ColorTint {
                color: Animatable::Constant([0.2, 0.8, 0.4, 1.0]),
                intensity: Animatable::Constant(50.0),
            },
            enabled: true,
        });
        c.layers[0].effects.push(Effect {
            id: "e2".into(),
            name: "Invert".into(),
            effect_type: EffectType::Invert {
                invert_alpha: false,
            },
            enabled: true,
        });
        assert!(
            preview_can_render_at_target_resolution(&c),
            "point-wise color effects should render directly at target preview resolution"
        );

        let direct = render_frame_to_pixels_preview(&c, 0, 480, 270, 0.0, 0);
        let full = render_frame_to_pixels(&c, 0, 1920, 1080, 0.0, 0);
        let resized = resize_preview_rgba(full, 1920, 1080, 480, 270).expect("resize");
        assert_eq!(direct.len(), 480 * 270 * 4);
        let max_diff = direct
            .iter()
            .zip(resized.iter())
            .map(|(&a, &b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        assert!(
            max_diff <= 2,
            "direct target-resolution preview must match full-res resize (max_diff={max_diff})"
        );

        // Unscaled spatial effects (like TurbulentDisplace) must still fall back to full-res + resize
        c.layers[0].effects.push(Effect {
            id: "e3".into(),
            name: "Displace".into(),
            effect_type: EffectType::TurbulentDisplace {
                amount: Animatable::Constant(24.0),
                size: Animatable::Constant(64.0),
                complexity: Animatable::Constant(3.0),
                evolution: Animatable::Constant(0.0),
            },
            enabled: true,
        });
        assert!(
            !preview_can_render_at_target_resolution(&c),
            "unscaled spatial effect must keep full-res + resize path"
        );
    }

    #[test]
    fn test_gaussian_blur_preview_target_resolution_parity() {
        use crate::core::property::Animatable;
        use crate::core::timeline::{Effect, EffectType};
        let mut c = comp(1);
        c.width = 1920;
        c.height = 1080;
        c.layers[0].transform.position = Animatable::Constant([0.0, 0.0]);
        c.layers[0].transform.scale = Animatable::Constant([4000.0, 4000.0]);
        c.layers[0].effects.push(Effect {
            id: "blur1".into(),
            name: "GaussianBlur".into(),
            effect_type: EffectType::GaussianBlur {
                blur_radius: Animatable::Constant(16.0),
            },
            enabled: true,
        });
        assert!(
            preview_can_render_at_target_resolution(&c),
            "GaussianBlur should render directly at target preview resolution"
        );
        let direct = render_frame_to_pixels_preview(&c, 0, 480, 270, 0.0, 0);
        let full = render_frame_to_pixels(&c, 0, 1920, 1080, 0.0, 0);
        let resized = resize_preview_rgba(full, 1920, 1080, 480, 270).expect("resize");
        let mid = ((135 * 480 + 240) * 4) as usize;
        for ch in 0..4 {
            assert!(
                direct[mid + ch].abs_diff(resized[mid + ch]) <= 2,
                "center blurred pixel channel {ch} mismatch: {} vs {}",
                direct[mid + ch],
                resized[mid + ch]
            );
        }
    }

    #[test]
    fn test_adjustment_layer_preview_target_resolution_parity() {
        use crate::core::property::Animatable;
        use crate::core::timeline::{Effect, EffectType};
        let mut c = comp(1);
        c.width = 1920;
        c.height = 1080;
        c.layers[0].transform.position = Animatable::Constant([0.0, 0.0]);
        c.layers[0].transform.scale = Animatable::Constant([4000.0, 4000.0]);
        let mut adj = Layer::new(
            "adj1".into(),
            "Adj 1".into(),
            LayerType::AdjustmentLayer,
            30,
        );
        adj.effects.push(Effect {
            id: "adj_tint".into(),
            name: "Tint".into(),
            effect_type: EffectType::ColorTint {
                color: Animatable::Constant([0.9, 0.3, 0.2, 1.0]),
                intensity: Animatable::Constant(60.0),
            },
            enabled: true,
        });
        c.layers.push(adj);
        assert!(
            preview_can_render_at_target_resolution(&c),
            "adjustment layer with scalable effects should render directly at target preview resolution"
        );
        let direct = render_frame_to_pixels_preview(&c, 0, 480, 270, 0.0, 0);
        let full = render_frame_to_pixels(&c, 0, 1920, 1080, 0.0, 0);
        let resized = resize_preview_rgba(full, 1920, 1080, 480, 270).expect("resize");
        let max_diff = direct
            .iter()
            .zip(resized.iter())
            .map(|(&a, &b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        assert!(
            max_diff <= 2,
            "adjustment layer target-res parity max_diff={max_diff}"
        );
    }

    #[test]
    fn test_track_matte_preview_target_resolution_parity() {
        use crate::core::property::Animatable;
        let mut c = comp(2);
        c.width = 1920;
        c.height = 1080;
        for l in &mut c.layers {
            l.transform.position = Animatable::Constant([0.0, 0.0]);
            l.transform.scale = Animatable::Constant([4000.0, 4000.0]);
        }
        c.layers[1].track_matte = TrackMatteMode::LumaMatte;
        assert!(
            preview_can_render_at_target_resolution(&c),
            "solid/image/video/text track matte should render at target preview resolution"
        );
        let direct = render_frame_to_pixels_preview(&c, 0, 480, 270, 0.0, 0);
        let full = render_frame_to_pixels(&c, 0, 1920, 1080, 0.0, 0);
        let resized = resize_preview_rgba(full, 1920, 1080, 480, 270).expect("resize");
        let max_diff = direct
            .iter()
            .zip(resized.iter())
            .map(|(&a, &b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        assert!(
            max_diff <= 2,
            "track matte target-res parity max_diff={max_diff}"
        );
    }

    #[test]
    fn test_stroked_shape_preview_target_resolution_parity() {
        use crate::core::property::Animatable;
        let mut c = Composition::new("s".into(), "Shape".into(), 1920, 1080, 30, 30);
        let mut l = Layer::new(
            "shape1".into(),
            "Shape 1".into(),
            LayerType::Shape {
                shape_type: ShapeType::Rectangle {
                    width: Animatable::Constant(800.0),
                    height: Animatable::Constant(400.0),
                    corner_radius: Animatable::Constant(24.0),
                },
                color: [0.2, 0.5, 0.9, 1.0],
                stroke_color: [1.0, 1.0, 1.0, 1.0],
                stroke_width: 16.0,
                fill_type: crate::core::timeline::ShapeFillType::Solid,
                extrusion_depth: 0.0,
                bevel_depth: 0.0,
            },
            30,
        );
        l.transform.position = Animatable::Constant([960.0, 540.0]);
        c.layers.push(l);
        assert!(
            preview_can_render_at_target_resolution(&c),
            "stroked 2D shape should render directly at target preview resolution"
        );
        let direct = render_frame_to_pixels_preview(&c, 0, 480, 270, 0.0, 0);
        let full = render_frame_to_pixels(&c, 0, 1920, 1080, 0.0, 0);
        let resized = resize_preview_rgba(full, 1920, 1080, 480, 270).expect("resize");
        assert_eq!(direct.len(), resized.len());
        // Interior center pixel (960, 540 -> 240, 135) must match within 2/255
        let mid = ((135 * 480 + 240) * 4) as usize;
        for ch in 0..4 {
            assert!(
                direct[mid + ch].abs_diff(resized[mid + ch]) <= 2,
                "center pixel channel {ch} mismatch: {} vs {}",
                direct[mid + ch],
                resized[mid + ch]
            );
        }
    }

    #[test]
    fn test_layer_style_preview_target_resolution_parity() {
        use crate::core::property::Animatable;
        let mut c = comp(1);
        c.width = 1920;
        c.height = 1080;
        c.layers[0].transform.position = Animatable::Constant([0.0, 0.0]);
        c.layers[0].transform.scale = Animatable::Constant([4000.0, 4000.0]);
        c.layers[0].style.color_overlay.enabled = true;
        c.layers[0].style.color_overlay.color = [0.8, 0.2, 0.3, 1.0];
        c.layers[0].style.color_overlay.opacity = 100.0;
        assert!(
            preview_can_render_at_target_resolution(&c),
            "layer styles should render directly at target preview resolution"
        );
        let direct = render_frame_to_pixels_preview(&c, 0, 480, 270, 0.0, 0);
        let full = render_frame_to_pixels(&c, 0, 1920, 1080, 0.0, 0);
        let resized = resize_preview_rgba(full, 1920, 1080, 480, 270).expect("resize");
        let max_diff = direct
            .iter()
            .zip(resized.iter())
            .map(|(&a, &b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        assert!(
            max_diff <= 2,
            "layer style target-res parity max_diff={max_diff}"
        );
    }

    #[test]
    fn render_frame_to_pixels_evaluates_composition_node_graph() {
        use crate::core::compositor_node_graph::{CompositorNodeGraph, NodeKind};
        use crate::core::node_graph_doc::CompositionNodeGraphDoc;

        let mut c = comp(1);
        c.width = 32;
        c.height = 32;
        c.layers[0].transform.position = Animatable::Constant([16.0, 16.0]);
        c.layers[0].transform.scale = Animatable::Constant([50.0, 50.0]);

        let without_graph = render_frame_to_pixels(&c, 0, 32, 32, 0.0, 0);

        let mut graph = CompositorNodeGraph::default();
        graph.add_node(1, "MediaIn", NodeKind::MediaIn);
        graph.add_node(2, "Blur", NodeKind::GaussianBlur { radius: 4.0 });
        graph.add_node(999, "MediaOut", NodeKind::MediaOut);
        let _ = graph.connect(1, 2, 0);
        let _ = graph.connect(2, 999, 0);
        c.node_graph = Some(CompositionNodeGraphDoc::from_runtime(
            &graph,
            &[],
            &[],
            None,
            None,
            false,
        ));

        let with_graph = render_frame_to_pixels(&c, 0, 32, 32, 0.0, 0);
        assert_ne!(
            with_graph, without_graph,
            "CLI/export software render must apply Composition.node_graph"
        );

        let preview_without_double_apply = render_frame_to_pixels_preview(&c, 0, 32, 32, 0.0, 0);
        assert_eq!(
            preview_without_double_apply, without_graph,
            "preview path leaves node_graph evaluation to viewport live preview"
        );
    }
}

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod shadow_tests;

#[test]
fn solid_rows_keep_fractional_edges_and_crop_offsets() {
    let comp = Composition::new("c".into(), "grid".into(), 48, 30, 30, 1);
    let color = [0.3, 0.75, 0.6, 0.8];
    let layer = Layer::new("tile".into(), "tile".into(), LayerType::Solid { color }, 1);
    for (cx, cy, bx, by) in [
        (21.0, 10.0, 8.0, 4.0),
        (13.25, 7.5, 4.75, 0.5),
        (39.999, 17.001, 12.0, 3.0),
        (-10.0, 9.0, 0.0, 2.0),
        (19.0, 12.0, 0.0, 0.0),
    ] {
        let mut pixels = vec![0; 25 * 13 * 4];
        raster::rasterize_layer_content(raster::RasterCtx {
            comp: &comp,
            layer: &layer,
            frame: 0,
            effective_frame: 0,
            source_frame: 0.0,
            masks: &[],
            min_x: 11,
            min_y: 5,
            max_x: 36,
            max_y: 18,
            bw: 25,
            bh: 13,
            width: 48,
            height: 30,
            cx,
            cy,
            three_d_matrix: None,
            scale: [100.0; 2],
            cos_r: 1.0,
            sin_r: 0.0,
            flip_x: false,
            flip_y: false,
            bounds_x: bx,
            bounds_y: by,
            base_color: color,
            layer_buf: &mut pixels,
        });
        for (i, actual) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let x = (11 + i % 25) as f32 - cx;
            let y = (5 + i / 25) as f32 - cy;
            let expected = if x >= -bx && x <= bx && y >= -by && y <= by {
                color.map(|v| (v * 255.0) as u8)
            } else {
                [0; 4]
            };
            assert_eq!(*actual, expected, "center {cx},{cy} pixel {i}");
        }
    }
}

#[test]
fn normal_blend_keeps_partial_alpha_and_overwrites_opaque_pixels() {
    let layer = Layer::new(
        "tile".into(),
        "tile".into(),
        LayerType::Solid { color: [1.0; 4] },
        1,
    );
    let mut dst = [15, 25, 35, 0, 20, 40, 60, 255, 5, 6, 7, 8];
    let src = [1, 2, 3, 255, 120, 140, 160, 128, 250, 240, 230, 0];
    composite::composite_layer_buffer(
        &mut dst,
        &src,
        &composite::CompositeCtx {
            layer: &layer,
            matte: None,
            min_x: 0,
            min_y: 0,
            bw: 3,
            bh: 1,
            width: 3,
            height: 1,
            blend_linear: false,
            l_opacity: 1.0,
        },
    );
    assert_eq!(dst, [1, 2, 3, 255, 70, 90, 110, 255, 5, 6, 7, 8]);
}
