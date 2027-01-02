//! AE-style solo visualization on timeline and NLE clip bars. Solo already
//! affects rendering, but without a bar-level cue it is invisible unless the
//! user scans the layer header buttons.

use super::*;

pub(crate) fn any_layer_soloed(layers: &[kagari_vfx::core::timeline::Layer]) -> bool {
    layers.iter().any(|l| l.solo)
}

/// Mute a clip bar toward the dark stage slate so non-solo layers recede.
pub(crate) fn solo_dim_rgb(rgb: (u8, u8, u8)) -> (u8, u8, u8) {
    (
        (f64::from(rgb.0) * 0.34 + 18.0) as u8,
        (f64::from(rgb.1) * 0.34 + 20.0) as u8,
        (f64::from(rgb.2) * 0.34 + 26.0) as u8,
    )
}

/// Amber outline around a soloed clip bar.
pub(crate) fn stroke_solo_clip(scene: &mut Scene, clip: &RoundedRect) {
    scene.stroke(
        &Stroke::new(1.4),
        Affine::IDENTITY,
        Color::from_rgba8(255, 178, 92, 225),
        None,
        clip,
    );
}

/// Compact amber "S" chip at the left inside edge of a soloed clip bar.
/// The glyph is cached per device scale so hover/scrub never re-rasterizes text.
pub(crate) fn draw_solo_clip_badge(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    clip_x0: f64,
    clip_x1: f64,
    row_y: f64,
    track_height: f64,
) {
    let w = 15.0;
    let h = 13.0;
    if clip_x1 - clip_x0 < w + 10.0 || track_height < 16.0 {
        return;
    }
    let bx = clip_x0 + 3.0;
    let by = row_y + (track_height - h) * 0.5;
    let rect = RoundedRect::new(bx, by, bx + w, by + h, 3.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(248, 148, 62),
        None,
        &rect,
    );
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<u32, Scene>>> = OnceLock::new();
    let scale_key = bounds.scale_factor.to_bits();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(4)))
        .lock()
        .unwrap();
    if !cache.contains_key(&scale_key) {
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            "S",
            0.0,
            0.0,
            9.5,
            Color::from_rgb8(34, 18, 8),
            None,
        );
        cache.insert(scale_key, scratch);
    }
    if let Some(glyph) = cache.get(&scale_key) {
        scene.append(glyph, Some(Affine::translate((bx + 4.6, by + 1.0))));
    }
}

/// Persistent amber SOLO banner in the viewport corner. Solo changes the
/// rendered output, so forgetting to unsolo is a costly VFX mistake; this
/// keeps the active state unmistakable without touching project data.
pub(crate) fn draw_viewport_solo_banner(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    en: bool,
) {
    if width < 220.0 || !any_layer_soloed(layers) {
        return;
    }
    let names: Vec<&str> = layers
        .iter()
        .filter(|l| l.solo)
        .map(|l| l.name.as_str())
        .take(2)
        .collect();
    let label = if en {
        format!("SOLO · {}", names.join(", "))
    } else {
        format!("SOLO 中 · {}", names.join("、"))
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct BannerKey {
        label: String,
        scale: u32,
    }
    static CACHE: OnceLock<Mutex<HashMap<BannerKey, Scene>>> = OnceLock::new();
    let key = BannerKey {
        label: label.clone(),
        scale: bounds.scale_factor.to_bits(),
    };
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(32)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 64 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            10.0,
            Color::from_rgb8(255, 216, 150),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 90.0, 320.0) + 10.0;
    let px = x + 10.0;
    let py = y + 10.0;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(52, 28, 12, 238),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.3),
        Affine::IDENTITY,
        Color::from_rgb8(248, 148, 62),
        None,
        &rect,
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(248, 148, 62),
        None,
        &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2),
    );
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}

/// Magenta viewport banner when a layer's AE `fx` switch is off. A raw render
/// looks like "effects disappeared"; this makes the bypass unmistakable.
pub(crate) fn draw_viewport_fx_bypass_banner(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    layers: &[kagari_vfx::core::timeline::Layer],
    selected_layer_id: Option<&str>,
    en: bool,
) {
    if width < 220.0 {
        return;
    }
    let mut bypassed: Vec<&str> = layers
        .iter()
        .filter(|l| !l.effects_enabled && !l.effects.is_empty())
        .map(|l| l.name.as_str())
        .collect();
    if bypassed.is_empty() {
        return;
    }
    let selected_bypassed = selected_layer_id.and_then(|id| {
        layers
            .iter()
            .find(|l| l.id == id && !l.effects_enabled && !l.effects.is_empty())
            .map(|l| l.name.as_str())
    });
    if let Some(name) = selected_bypassed {
        bypassed.retain(|n| *n != name);
        bypassed.insert(0, name);
    }
    let label = if en {
        format!("FX OFF · {}", bypassed.iter().take(2).copied().collect::<Vec<_>>().join(", "))
    } else {
        format!("FX オフ · {}", bypassed.iter().take(2).copied().collect::<Vec<_>>().join("、"))
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct FxKey { label: String, scale: u32 }
    static CACHE: OnceLock<Mutex<HashMap<FxKey, Scene>>> = OnceLock::new();
    let key = FxKey { label: label.clone(), scale: bounds.scale_factor.to_bits() };
    let mut cache = CACHE.get_or_init(|| Mutex::new(HashMap::with_capacity(32))).lock().unwrap();
    if !cache.contains_key(&key) {
        if cache.len() >= 64 { cache.clear(); }
        let mut scratch = Scene::new();
        context.draw_text(&mut scratch, bounds, &label, 0.0, 0.0, 10.0, Color::from_rgb8(255, 168, 198), None);
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 90.0, 320.0) + 10.0;
    let py = y + if any_layer_soloed(layers) { 36.0 } else { 10.0 };
    let px = x + 10.0;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(54, 18, 34, 238), None, &rect);
    scene.stroke(&Stroke::new(1.3), Affine::IDENTITY, Color::from_rgb8(248, 98, 148), None, &rect);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(248, 98, 148), None, &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2));
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}

/// Red "AUTO-KEY" record pill while auto-keyframing is armed. Makes the
/// recording state unmistakable before the user drags a layer or edits a field.
pub(crate) fn draw_viewport_auto_key_badge(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    en: bool,
) {
    if width < 180.0 || height < 80.0 {
        return;
    }
    let label = if en { "AUTO-KEY" } else { "自動キー" };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key { scale: u32 }
    static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
    let key = Key { scale: bounds.scale_factor.to_bits() };
    let mut cache = CACHE.get_or_init(|| Mutex::new(HashMap::with_capacity(4))).lock().unwrap();
    if !cache.contains_key(&key) {
        let mut scratch = Scene::new();
        context.draw_text(&mut scratch, bounds, label, 0.0, 0.0, 10.0, Color::from_rgb8(255, 210, 210), None);
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(label, 60.0, 160.0) + 10.0;
    let px = x + width - pill_w - 10.0;
    let py = y + height - 31.0;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(64, 18, 22, 238), None, &rect);
    scene.stroke(&Stroke::new(1.3), Affine::IDENTITY, Color::from_rgb8(248, 98, 108), None, &rect);
    scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(248, 98, 108), None, &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2));
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}

/// 変奏中であることをビューア右上に小さく示すバッジ（"変奏 2" / "VAR 2"）。
/// AUTO-KEY バッジ（右下）やソロバナー（左上）と衝突しない位置に置く。
pub(crate) fn draw_viewport_variation_badge(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    index: u32,
    en: bool,
) {
    if index == 0 || width < 180.0 || height < 80.0 {
        return;
    }
    let label = if en {
        format!("VAR {index}")
    } else {
        format!("変奏 {index}")
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key {
        scale: u32,
        label: String,
    }
    static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
    let key = Key {
        scale: bounds.scale_factor.to_bits(),
        label: label.clone(),
    };
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(8)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() > 32 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            10.0,
            Color::from_rgb8(232, 224, 255),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 56.0, 150.0) + 10.0;
    let px = x + width - pill_w - 10.0;
    let py = y + 34.0;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(38, 28, 72, 238),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.3),
        Affine::IDENTITY,
        Color::from_rgb8(180, 148, 255),
        None,
        &rect,
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(190, 160, 255),
        None,
        &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2),
    );
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}

/// 仕上げルック適用中を示すバッジ（"ルック 2 · シネマ" / "LOOK 2 · CINEMA"）。
pub(crate) fn draw_viewport_look_badge(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    index: u32,
    name_ja: &str,
    name_en: &str,
    py_offset: f64,
    en: bool,
) {
    if index == 0 || width < 200.0 || height < 80.0 {
        return;
    }
    let label = if en {
        format!("LOOK {index} · {}", name_en.to_uppercase())
    } else {
        format!("ルック {index} · {name_ja}")
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key {
        scale: u32,
        label: String,
    }
    static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
    let key = Key {
        scale: bounds.scale_factor.to_bits(),
        label: label.clone(),
    };
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(8)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() > 32 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            &label,
            0.0,
            0.0,
            10.0,
            Color::from_rgb8(224, 248, 238),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 86.0, 220.0) + 10.0;
    let px = x + width - pill_w - 10.0;
    let py = y + py_offset;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(18, 58, 52, 238),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.3),
        Affine::IDENTITY,
        Color::from_rgb8(108, 224, 190),
        None,
        &rect,
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(108, 224, 190),
        None,
        &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2),
    );
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}

/// リファレンス比較中のバッジ（"REF 60f · Δ 4.2" / "リファレンス 60f · Δ 4.2"）。
pub(crate) fn draw_viewport_reference_badge(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    ref_frame: u32,
    delta: f64,
    py_offset: f64,
    en: bool,
) {
    if width < 200.0 || height < 80.0 {
        return;
    }
    let label = if en {
        format!("REF {ref_frame}f · Δ {delta:.1}")
    } else {
        format!("リファレンス {ref_frame}f · Δ {delta:.1}")
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key { scale: u32, label: String }
    static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
    let key = Key { scale: bounds.scale_factor.to_bits(), label: label.clone() };
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(8)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() > 32 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch, bounds, &label, 0.0, 0.0, 10.0,
            Color::from_rgb8(232, 220, 255), None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&label, 110.0, 240.0) + 10.0;
    let px = x + width - pill_w - 10.0;
    let py = y + py_offset;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(
        Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(52, 34, 78, 238), None, &rect,
    );
    scene.stroke(
        &Stroke::new(1.3), Affine::IDENTITY, Color::from_rgb8(176, 140, 255), None, &rect,
    );
    scene.fill(
        Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(176, 140, 255), None,
        &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2),
    );
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}

/// 直前フレーム表示中のバッジ（"直前 · 変奏 · Δ 12.4" / "BEFORE · VAR · Δ 12.4"）。
pub(crate) fn draw_viewport_flip_badge(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    label: &str,
    delta: f64,
    py_offset: f64,
    en: bool,
) {
    if width < 200.0 || height < 80.0 {
        return;
    }
    let text = if en {
        format!("BEFORE · {label} · Δ {delta:.1}")
    } else {
        format!("直前 · {label} · Δ {delta:.1}")
    };
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key { scale: u32, label: String }
    static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
    let key = Key { scale: bounds.scale_factor.to_bits(), label: text.clone() };
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(8)))
        .lock()
        .unwrap();
    if !cache.contains_key(&key) {
        if cache.len() > 32 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch, bounds, &text, 0.0, 0.0, 10.0,
            Color::from_rgb8(255, 238, 205), None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(&text, 110.0, 240.0) + 10.0;
    let px = x + width - pill_w - 10.0;
    let py = y + py_offset;
    let rect = RoundedRect::new(px, py, px + pill_w, py + 21.0, 4.5);
    scene.fill(
        Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(74, 52, 14, 238), None, &rect,
    );
    scene.stroke(
        &Stroke::new(1.3), Affine::IDENTITY, Color::from_rgb8(255, 190, 92), None, &rect,
    );
    scene.fill(
        Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(255, 190, 92), None,
        &vello::kurbo::Circle::new((px + 9.0, py + 10.5), 3.2),
    );
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((px + 17.0, py + 4.0))));
    }
}
