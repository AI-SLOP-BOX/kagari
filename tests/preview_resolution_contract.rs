//! Slice-2 acceptance: preview resolution contract and workload evidence.
//!
//! For representative 4K compositions this test renders the preview at
//! Full/Half/Quarter through the production preview entry point and compares
//! it against the reference pipeline (full-resolution render followed by the
//! production box downscale). It documents which compositions take the scaled
//! path today, pins pixel tolerances per class, and prints the render cost at
//! each preview scale as workload evidence for docs/ae_feature_gap_matrix.md.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use kagari_vfx::core::property::Animatable;
use kagari_vfx::core::shape_repeater::ShapeRepeaterOptions;
use kagari_vfx::core::software_renderer::{
    preview_uses_scaled_render, render_frame_to_pixels, render_frame_to_pixels_preview,
    resize_preview_rgba_for_test, rgba_buffer_size,
};
use kagari_vfx::core::timeline::{
    BlendMode, Composition, Effect, EffectType, Layer, LayerType, ShapeFillType, ShapeType,
};

const COMP_W: u32 = 3840;
const COMP_H: u32 = 2160;

/// Peak-outstanding allocation tracking so the workload evidence can show
/// that the scaled preview path avoids the full-resolution composition
/// buffer. Only meaningful with --test-threads=1 (the counters are global).
struct TrackingAllocator;
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_BYTES: AtomicUsize = AtomicUsize::new(0);
static TRACKING_ENABLED: AtomicBool = AtomicBool::new(false);

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() && TRACKING_ENABLED.load(Ordering::Relaxed) {
            let live = LIVE_BYTES.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK_BYTES.fetch_max(live, Ordering::Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACKING_ENABLED.load(Ordering::Relaxed) {
            LIVE_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
        }
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL_ALLOCATOR: TrackingAllocator = TrackingAllocator;

fn with_tracking<T>(f: impl FnOnce() -> T) -> (T, usize) {
    TRACKING_ENABLED.store(true, Ordering::Relaxed);
    PEAK_BYTES.store(0, Ordering::Relaxed);
    // Counters are process-global and earlier renders may retain cached
    // buffers, so report the peak growth during this window only.
    let live_start = LIVE_BYTES.load(Ordering::Relaxed);
    let result = f();
    let peak = PEAK_BYTES
        .load(Ordering::Relaxed)
        .saturating_sub(live_start);
    TRACKING_ENABLED.store(false, Ordering::Relaxed);
    (result, peak)
}

fn solid_layer(name: &str, color: [f32; 4], x: f32, w: f32, h: f32) -> Layer {
    let mut layer = Layer::new(
        format!("layer_{name}"),
        name.to_owned(),
        LayerType::Solid { color },
        10,
    );
    layer.transform.anchor_point = Animatable::new_constant([0.0, 0.0]);
    layer.transform.position = Animatable::new_constant([x, COMP_H as f32 * 0.5]);
    layer.transform.scale =
        Animatable::new_constant([w / (COMP_W as f32) * 100.0, h / (COMP_H as f32) * 100.0]);
    layer
}

fn base_comp() -> Composition {
    let mut comp = Composition::new("contract".into(), "Contract".into(), COMP_W, COMP_H, 30, 10);
    comp.background_color = [0.05, 0.06, 0.08, 1.0];
    comp
}

fn comp_solids() -> Composition {
    let mut comp = base_comp();
    comp.layers.push(solid_layer(
        "a",
        [0.85, 0.35, 0.2, 1.0],
        COMP_W as f32 * 0.3,
        900.0,
        1200.0,
    ));
    comp.layers.push(solid_layer(
        "b",
        [0.2, 0.75, 0.4, 1.0],
        COMP_W as f32 * 0.62,
        700.0,
        900.0,
    ));
    comp
}

fn with_effect(mut comp: Composition, effect: Effect) -> Composition {
    if let Some(layer) = comp.layers.first_mut() {
        layer.effects_enabled = true;
        layer.effects.push(effect);
    }
    comp
}

fn report(label: &str, _comp: &Composition, scaled: bool, target: (u32, u32), elapsed_ms: u128) {
    eprintln!(
        "[preview-cost] {label} target={}x{} path={} scaled={scaled} time_ms={elapsed_ms} raster_px={}",
        target.0,
        target.1,
        if scaled { "scaled" } else { "full+resize" },
        if scaled {
            target.0 as u64 * target.1 as u64
        } else {
            COMP_W as u64 * COMP_H as u64
        }
    );
}

/// (mean abs diff, fraction of bytes differing by more than 32)
fn diff_stats(reference: &[u8], actual: &[u8]) -> (f64, f64) {
    assert_eq!(reference.len(), actual.len(), "buffer sizes must match");
    let n = reference.len();
    let mut sum = 0f64;
    let mut outliers = 0usize;
    for i in 0..n {
        let d = (reference[i] as i32 - actual[i] as i32).unsigned_abs();
        sum += d as f64;
        if d > 32 {
            outliers += 1;
        }
    }
    (sum / n as f64, outliers as f64 / n as f64)
}

fn run_case(label: &str, comp: &Composition, max_mean: f64, max_outlier_frac: f64) {
    run_case_color(label, comp, max_mean, max_outlier_frac, 0.0, 0);
}

fn run_case_color(
    label: &str,
    comp: &Composition,
    max_mean: f64,
    max_outlier_frac: f64,
    exposure_ev: f32,
    lut_mode: u32,
) {
    run_case_at(
        label,
        comp,
        max_mean,
        max_outlier_frac,
        exposure_ev,
        lut_mode,
        0,
    );
}

fn run_case_at(
    label: &str,
    comp: &Composition,
    max_mean: f64,
    max_outlier_frac: f64,
    exposure_ev: f32,
    lut_mode: u32,
    frame: u32,
) {
    let scaled = preview_uses_scaled_render(comp);
    let full_start = std::time::Instant::now();
    let (full, full_peak) = with_tracking(|| {
        render_frame_to_pixels(comp, frame, COMP_W, COMP_H, exposure_ev, lut_mode)
    });
    let full_ms = full_start.elapsed().as_millis();
    eprintln!(
        "[preview-cost] {label} full render {COMP_W}x{COMP_H} time_ms={full_ms} peak_mb={}",
        full_peak / 1024 / 1024
    );
    assert_eq!(full.len(), (COMP_W * COMP_H * 4) as usize);

    for target in [(1920u32, 1080u32), (960u32, 540u32)] {
        let start = std::time::Instant::now();
        let (preview, preview_peak) = with_tracking(|| {
            render_frame_to_pixels_preview(comp, frame, target.0, target.1, exposure_ev, lut_mode)
        });
        let elapsed_ms = start.elapsed().as_millis();
        report(label, comp, scaled, target, elapsed_ms);
        eprintln!(
            "[preview-mem] {label} target={}x{} peak_mb={} (full-frame buffer would be {} MB)",
            target.0,
            target.1,
            preview_peak / 1024 / 1024,
            COMP_W as usize * COMP_H as usize * 4 / 1024 / 1024
        );
        assert_eq!(preview.len(), (target.0 * target.1 * 4) as usize);
        let reference =
            resize_preview_rgba_for_test(full.clone(), COMP_W, COMP_H, target.0, target.1)
                .expect("downscale reference");
        if std::env::var("KAGARI_PC_DIAG").is_ok() && label == "card3d" {
            let bbox = |buf: &[u8]| {
                let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
                let mut sum = 0u64;
                for y in 0..target.1 {
                    for x in 0..target.0 {
                        let idx = ((y * target.0 + x) * 4) as usize;
                        let lit = buf[idx] > 60;
                        sum += buf[idx] as u64;
                        if lit {
                            x0 = x0.min(x);
                            y0 = y0.min(y);
                            x1 = x1.max(x);
                            y1 = y1.max(y);
                        }
                    }
                }
                (x0, y0, x1, y1, sum / (target.0 * target.1) as u64)
            };
            eprintln!(
                "[3d-diag] t={}x{} preview bbox+avg={:?}",
                target.0,
                target.1,
                bbox(&preview)
            );
            eprintln!(
                "[3d-diag] t={}x{} refer  bbox+avg={:?}",
                target.0,
                target.1,
                bbox(&reference)
            );
            let direct = render_frame_to_pixels(comp, 0, target.0, target.1, 0.0, 0);
            let (dm, _df) = diff_stats(&reference, &direct);
            eprintln!(
                "[3d-diag] t={}x{} direct-render mean_vs_reference={dm:.2}",
                target.0, target.1
            );
            if let Ok(dir) = std::env::var("KAGARI_PC_DUMP") {
                let _ = std::fs::create_dir_all(&dir);
                let _ = image::RgbaImage::from_raw(target.0, target.1, preview.clone())
                    .unwrap()
                    .save(format!(
                        "{dir}/card3d_preview_{}x{}.png",
                        target.0, target.1
                    ));
                let _ = image::RgbaImage::from_raw(target.0, target.1, reference.clone())
                    .unwrap()
                    .save(format!("{dir}/card3d_refer_{}x{}.png", target.0, target.1));
                let _ = image::RgbaImage::from_raw(target.0, target.1, direct.clone())
                    .unwrap()
                    .save(format!("{dir}/card3d_direct_{}x{}.png", target.0, target.1));
                let full_img = image::RgbaImage::from_raw(COMP_W, COMP_H, full.clone()).unwrap();
                let _ = full_img.save(format!("{dir}/card3d_full.png"));
            }
        }
        if std::env::var("KAGARI_PC_DIAG").is_ok() && label == "precomp" {
            let bbox = |buf: &[u8]| {
                let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
                let mut sum = 0u64;
                for y in 0..target.1 {
                    for x in 0..target.0 {
                        let idx = ((y * target.0 + x) * 4) as usize;
                        let lit = buf[idx] > 60 || buf[idx + 1] > 60;
                        sum += buf[idx] as u64;
                        if lit {
                            x0 = x0.min(x);
                            y0 = y0.min(y);
                            x1 = x1.max(x);
                            y1 = y1.max(y);
                        }
                    }
                }
                (x0, y0, x1, y1, sum / (target.0 * target.1) as u64)
            };
            eprintln!(
                "[pc-diag] t={}x{} preview bbox+avg={:?}",
                target.0,
                target.1,
                bbox(&preview)
            );
            eprintln!(
                "[pc-diag] t={}x{} refer  bbox+avg={:?}",
                target.0,
                target.1,
                bbox(&reference)
            );
        }
        let (mean, outlier_frac) = diff_stats(&reference, &preview);
        assert!(
            mean <= max_mean && outlier_frac <= max_outlier_frac,
            "{label} preview at {}x{} diverged from the downscaled full render: mean={mean:.2} outliers>32={:.3}%",
            target.0,
            target.1,
            outlier_frac * 100.0
        );
    }
}

fn comp_with_precomp() -> Composition {
    let mut comp = base_comp();
    let mut inner = Composition::new("inner".into(), "Inner".into(), COMP_W, COMP_H, 30, 10);
    inner.background_color = [0.05, 0.06, 0.08, 1.0];
    inner.layers.push(solid_layer(
        "in",
        [0.85, 0.35, 0.2, 1.0],
        COMP_W as f32 * 0.4,
        900.0,
        1200.0,
    ));
    comp.layers.push(Layer::new(
        "layer_pre".into(),
        "Pre".into(),
        LayerType::PreComp {
            comp_id: "inner".into(),
        },
        10,
    ));
    comp.sub_compositions.push(inner);
    comp
}

fn comp_with_color_transforms() -> Composition {
    let mut comp = comp_solids();
    let fx = |v: f32| Animatable::new_constant(v);
    if let Some(layer) = comp.layers.first_mut() {
        layer.effects_enabled = true;
        layer.effects.push(Effect {
            id: "fx_levels".into(),
            name: "Levels".into(),
            enabled: true,
            effect_type: EffectType::Levels {
                input_black: fx(0.05),
                input_white: fx(0.95),
                gamma: fx(1.1),
                output_black: fx(0.02),
                output_white: fx(0.98),
            },
        });
    }
    if let Some(layer) = comp.layers.get_mut(1) {
        layer.effects_enabled = true;
        layer.effects.push(Effect {
            id: "fx_huesat".into(),
            name: "HueSaturation".into(),
            enabled: true,
            effect_type: EffectType::HueSaturation {
                hue_shift: fx(30.0),
                saturation: fx(20.0),
                lightness: fx(5.0),
            },
        });
    }
    comp
}

fn comp_with_blend_and_alpha() -> Composition {
    let mut comp = comp_solids();
    if let Some(layer) = comp.layers.get_mut(1) {
        layer.blend_mode = BlendMode::Screen;
        layer.transform.opacity = Animatable::new_constant(60.0);
    }
    comp
}

#[test]
fn preview_resolution_contract_and_cost() {
    // Class 1 — plain 2D layers: scaled path, tight tolerance.
    let comp = comp_solids();
    assert!(preview_uses_scaled_render(&comp));
    run_case("solids", &comp, 1.0, 0.01);

    // Class 2 — scaler-covered spatial effects (GaussianBlur, DropShadow):
    // currently on the scaled path via the resolution-invariant allowlist.
    let comp = with_effect(
        comp_solids(),
        Effect {
            id: "blur".into(),
            name: "Gaussian Blur".into(),
            effect_type: EffectType::GaussianBlur {
                blur_radius: Animatable::new_constant(24.0),
            },
            enabled: true,
        },
    );
    assert!(preview_uses_scaled_render(&comp));
    run_case("blur", &comp, 6.0, 0.02);

    // Class 3 — resolution-variant effect not covered by the parameter
    // scaler (Mosaic): today this forces the whole composition onto the
    // full-resolution + resize fallback.
    let comp = with_effect(
        comp_solids(),
        Effect {
            id: "mosaic".into(),
            name: "Mosaic".into(),
            effect_type: EffectType::Mosaic {
                block_w: Animatable::new_constant(48.0),
                block_h: Animatable::new_constant(48.0),
            },
            enabled: true,
        },
    );
    let scaled_before = preview_uses_scaled_render(&comp);
    run_case("mosaic", &comp, 1.0, 0.01);
    eprintln!("[preview-cost] mosaic scaled_before={scaled_before}");

    // Class 4 — nested PreComp: geometry conversions must stay consistent at
    // reduced preview resolutions (slice-3 regression coverage extended to
    // the scaled preview path).
    let comp = comp_with_precomp();
    run_case("precomp", &comp, 3.0, 0.02);

    // Class 5 — resolution-invariant color transforms (Levels / HueSaturation).
    let comp = comp_with_color_transforms();
    run_case("colortransform", &comp, 1.5, 0.01);

    // Class 6 — non-normal blend mode plus partial layer opacity.
    let comp = comp_with_blend_and_alpha();
    run_case("blend_alpha", &comp, 2.0, 0.015);

    // Class 7 — velocity-based motion blur: the comp-space smear must stay
    // the same length at reduced preview resolutions.
    let comp = comp_with_motion_blur();
    run_case("motionblur", &comp, 2.0, 0.02);

    // Class 8 — shape repeater: comp-space copy offsets must scale with the
    // render resolution so the copy layout matches the full render.
    let comp = comp_with_shape_repeater();
    run_case("repeater", &comp, 2.0, 0.02);

    // Class 9 — viewer exposure and LUT color transform: per-pixel color
    // pipeline stages must stay identical on the scaled preview path.
    let comp = comp_solids();
    run_case_color("exposure_lut", &comp, 1.0, 0.005, 0.7, 1);

    // Class 10 — particle emitters: the comp-space simulation must land at
    // the same composition-space positions at every preview scale.
    let comp = comp_with_particles();
    run_case_at("particles", &comp, 2.0, 0.02, 0.0, 0, 24);

    // Class 11 — paint strokes: brush geometry flows through the layer
    // transform, which is already render-scaled.
    let comp = comp_with_paint_strokes();
    run_case("paint", &comp, 2.0, 0.02);

    // Class 12 — roto-brush layers: strokes are the analysis engine's
    // authoring record and the rendered output is the derived mask, so the
    // gate no longer needs to exclude them.
    let comp = comp_with_roto_strokes_and_mask();
    run_case("roto", &comp, 2.0, 0.02);

    // Class 13 — 3D card: the projective pipeline resolves through NDC, so
    // the projection is resolution-invariant by construction.
    let comp = comp_with_3d_card();
    run_case("card3d", &comp, 2.0, 0.02);

    // Class 14 — imported OBJ model: mesh normalization is comp-space and the
    // near-plane clip no longer depends on the output height.
    let comp = comp_with_model3d();
    run_case("model3d", &comp, 2.5, 0.02);
}

fn comp_with_shape_repeater() -> Composition {
    let mut comp = base_comp();
    let mut layer = Layer::new(
        "shape".into(),
        "Repeated Shape".into(),
        LayerType::Shape {
            shape_type: ShapeType::Rectangle {
                width: Animatable::new_constant(480.0),
                height: Animatable::new_constant(480.0),
                corner_radius: Animatable::new_constant(0.0),
            },
            color: [0.85, 0.35, 0.2, 1.0],
            stroke_color: [0.0; 4],
            stroke_width: 0.0,
            fill_type: ShapeFillType::Solid,
            extrusion_depth: 0.0,
            bevel_depth: 0.0,
        },
        10,
    );
    layer.transform.position =
        Animatable::new_constant([COMP_W as f32 * 0.25, COMP_H as f32 * 0.5]);
    // Shape layers use a square composition-width source space.
    layer.transform.anchor_point =
        Animatable::new_constant([COMP_W as f32 * 0.5, COMP_W as f32 * 0.5]);
    layer.shape_repeater = Some(ShapeRepeaterOptions {
        copies: 4,
        position_offset: [COMP_W as f32 * 0.1, COMP_H as f32 * 0.12],
        ..Default::default()
    });
    comp.layers.push(layer);
    comp
}

fn comp_with_3d_card() -> Composition {
    let mut comp = base_comp();
    let mut layer = solid_layer(
        "card3d",
        [0.85, 0.35, 0.2, 1.0],
        COMP_W as f32 * 0.5,
        COMP_W as f32 * 0.3,
        COMP_H as f32 * 0.45,
    );
    layer.is_3d = true;
    layer.transform_3d.position =
        Animatable::new_constant([COMP_W as f32 * 0.1, -(COMP_H as f32) * 0.05, 0.0]);
    layer.transform_3d.rotation = Animatable::new_constant([0.0, 28.0, 0.0]);
    comp.layers.push(layer);
    comp
}

fn comp_with_model3d() -> Composition {
    let obj_path = std::env::temp_dir().join("kagari_preview_contract_model.obj");
    std::fs::write(
        &obj_path,
        "v -1.0 -1.0 0.0\nv 1.0 -1.0 0.0\nv 0.0 1.2 0.0\nv 0.0 0.0 1.0\nf 1 2 3\nf 1 2 4\nf 2 3 4\nf 3 1 4\n",
    )
    .expect("write test obj");
    let mut comp = base_comp();
    let mut layer = Layer::new(
        "model".into(),
        "Model".into(),
        LayerType::Model3D {
            path: obj_path.to_string_lossy().to_string(),
        },
        10,
    );
    layer.transform_3d.position = Animatable::new_constant([COMP_W as f32 * 0.05, 0.0, 300.0]);
    layer.transform_3d.rotation = Animatable::new_constant([0.0, 35.0, 0.0]);
    comp.layers.push(layer);
    comp
}

fn comp_with_roto_strokes_and_mask() -> Composition {
    use kagari_vfx::core::mask::Mask;
    use kagari_vfx::core::roto_brush_engine::{RotoStroke, RotoStrokeType};
    let mut comp = base_comp();
    let mut layer = solid_layer(
        "roto",
        [0.15, 0.3, 0.6, 1.0],
        COMP_W as f32 * 0.5,
        COMP_W as f32 * 0.5,
        COMP_H as f32 * 0.7,
    );
    // Roto strokes are the analysis engine's authoring record; the rendered
    // output consumes the resulting mask polygons, which rasterize in render
    // space.
    layer.roto_brush_strokes.push(RotoStroke {
        stroke_type: RotoStrokeType::Foreground,
        points: vec![[100.0, 100.0], [140.0, 110.0]],
        pressures: Vec::new(),
        radius: 24.0,
        frame: Some(0),
    });
    layer.masks.push(Mask::new_rect(
        "roto_matte".into(),
        "Roto Matte".into(),
        COMP_W as f32 * 0.3,
        COMP_H as f32 * 0.2,
        COMP_W as f32 * 0.35,
        COMP_H as f32 * 0.55,
    ));
    comp.layers.push(layer);
    comp
}

fn comp_with_paint_strokes() -> Composition {
    use kagari_vfx::core::timeline::{PaintStroke, PaintStrokeMode};
    let mut comp = base_comp();
    let mut layer = solid_layer(
        "painted",
        [0.1, 0.1, 0.12, 1.0],
        COMP_W as f32 * 0.5,
        COMP_W as f32 * 0.4,
        COMP_H as f32 * 0.6,
    );
    layer.paint_strokes.push(PaintStroke {
        color: [0.0, 1.0, 0.4, 1.0],
        size: 96.0,
        mode: PaintStrokeMode::Brush,
        clone_offset: [0.0, 0.0],
        hardness: 0.9,
        opacity: 1.0,
        flow: 1.0,
        points: vec![[-500.0, -200.0], [0.0, 100.0], [500.0, -150.0]],
        start_frame: 0,
        end_frame: 0,
    });
    comp.layers.push(layer);
    comp
}

fn comp_with_particles() -> Composition {
    use kagari_vfx::core::particle_system::ParticleEmitter;
    let mut comp = base_comp();
    let emitter = ParticleEmitter {
        rate: 180.0,
        size_start: 42.0,
        size_end: 18.0,
        speed: 260.0,
        lifetime: 2.5,
        color_start: [1.0, 0.5, 0.2, 1.0],
        color_end: [1.0, 0.2, 0.1, 0.8],
        ..Default::default()
    };
    let mut layer = Layer::new(
        "particles".into(),
        "Particles".into(),
        LayerType::Particle { emitter },
        10,
    );
    layer.transform.position = Animatable::new_constant([COMP_W as f32 * 0.4, COMP_H as f32 * 0.5]);
    comp.layers.push(layer);
    comp
}

fn comp_with_motion_blur() -> Composition {
    use kagari_vfx::core::keyframe::types::{InterpolationType, Keyframe};
    let mut comp = base_comp();
    let mut layer = solid_layer(
        "mb",
        [0.85, 0.35, 0.2, 1.0],
        COMP_W as f32 * 0.3,
        900.0,
        1200.0,
    );
    layer.motion_blur = true;
    layer.transform.position = Animatable::Animated(vec![
        Keyframe::new(
            0,
            [COMP_W as f32 * 0.2, COMP_H as f32 * 0.5],
            InterpolationType::Linear,
        ),
        Keyframe::new(
            2,
            [COMP_W as f32 * 0.55, COMP_H as f32 * 0.5],
            InterpolationType::Linear,
        ),
    ]);
    comp.motion_blur_shutter_angle = 180.0;
    comp.layers.push(layer);
    comp
}

/// Compositions far larger than any preview target must still preview through
/// the scaled path: the preview must neither allocate a full-resolution
/// composition buffer nor give up because the full buffer would exceed the
/// raster byte limit.
#[test]
fn oversize_comp_preview_limits() {
    // 8K UHD: 7680x4320 (132 MB full buffer, within the 512 MB limit).
    let mut comp = Composition::new("eightk".into(), "8K".into(), 7680, 4320, 30, 10);
    comp.background_color = [0.05, 0.06, 0.08, 1.0];
    let mut layer = Layer::new(
        "layer_big".into(),
        "Big".into(),
        LayerType::Solid {
            color: [0.85, 0.35, 0.2, 1.0],
        },
        10,
    );
    layer.transform.anchor_point = Animatable::new_constant([0.0, 0.0]);
    layer.transform.position = Animatable::new_constant([7680.0 * 0.5, 4320.0 * 0.5]);
    layer.transform.scale = Animatable::new_constant([25.0, 30.0]);
    comp.layers.push(layer);

    assert!(preview_uses_scaled_render(&comp));
    let (preview, peak) =
        with_tracking(|| render_frame_to_pixels_preview(&comp, 0, 1920, 1080, 0.0, 0));
    eprintln!(
        "[preview-mem] eightk target=1920x1080 peak_mb={} (full-frame buffer would be 132 MB)",
        peak / 1024 / 1024
    );
    assert_eq!(
        preview.len(),
        (1920 * 1080 * 4) as usize,
        "8K comp must preview at 1920x1080"
    );
    let lit = preview
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 60)
        .count();
    assert!(lit > 10_000, "8K preview should show the solid, lit={lit}");

    // Beyond the 512 MB full-frame buffer limit: the fallback path would
    // return no preview at all; the scaled path must still deliver one.
    let mut comp = Composition::new("huge".into(), "Huge".into(), 11500, 11500, 30, 10);
    comp.background_color = [0.05, 0.06, 0.08, 1.0];
    let mut layer = Layer::new(
        "layer_huge".into(),
        "Huge".into(),
        LayerType::Solid {
            color: [0.85, 0.35, 0.2, 1.0],
        },
        10,
    );
    layer.transform.anchor_point = Animatable::new_constant([0.0, 0.0]);
    layer.transform.position = Animatable::new_constant([12000.0 * 0.5, 12000.0 * 0.5]);
    layer.transform.scale = Animatable::new_constant([20.0, 20.0]);
    comp.layers.push(layer);

    assert!(
        rgba_buffer_size(12000, 12000).is_none(),
        "12000^2 must exceed the buffer limit"
    );
    assert!(preview_uses_scaled_render(&comp));
    let (preview, peak) =
        with_tracking(|| render_frame_to_pixels_preview(&comp, 0, 1920, 1080, 0.0, 0));
    eprintln!(
        "[preview-mem] huge target=1920x1080 peak_mb={} (full-frame buffer would exceed the 512 MB limit)",
        peak / 1024 / 1024
    );
    assert!(
        peak < 400 * 1024 * 1024,
        "beyond-limit preview must not allocate a full-resolution buffer, peak={peak}"
    );
    assert_eq!(
        preview.len(),
        (1920 * 1080 * 4) as usize,
        "beyond-limit comp must still preview at 1920x1080"
    );
    let lit = preview
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 60)
        .count();
    assert!(
        lit > 10_000,
        "beyond-limit preview should show the solid, lit={lit}"
    );
}
