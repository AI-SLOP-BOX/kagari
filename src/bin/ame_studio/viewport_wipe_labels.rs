//! A/B side labels for the two viewport comparison wipes. Both wipes draw a
//! split line and a draggable grip, but nothing says which side is the original
//! and which is the graded / alternate viewer.

use super::*;

#[derive(Clone, PartialEq, Eq, Hash)]
struct WipeChipKey {
    label: String,
    scale: u32,
    accent: (u8, u8, u8),
}

fn cached_wipe_chip(
    scene: &mut Scene,
    cache: &mut std::collections::HashMap<WipeChipKey, Scene>,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    label: &str,
    accent: (u8, u8, u8),
    x: f64,
    y: f64,
    clip_right: f64,
) {
    let key = WipeChipKey {
        label: label.to_owned(),
        scale: bounds.scale_factor.to_bits(),
        accent,
    };
    if !cache.contains_key(&key) {
        if cache.len() >= 64 {
            cache.clear();
        }
        let mut scratch = Scene::new();
        context.draw_text(
            &mut scratch,
            bounds,
            label,
            0.0,
            0.0,
            10.0,
            Color::from_rgb8(244, 248, 254),
            None,
        );
        cache.insert(key.clone(), scratch);
    }
    let pill_w = crate::ame_studio_nle_tracks::pill_width_for_label(label, 52.0, 200.0) + 8.0;
    let pill_h = 18.0;
    if x + pill_w > clip_right {
        return;
    }
    let rect = RoundedRect::new(x, y, x + pill_w, y + pill_h, 4.0);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(18, 22, 30, 226),
        None,
        &rect,
    );
    scene.stroke(
        &Stroke::new(1.1),
        Affine::IDENTITY,
        Color::from_rgb8(accent.0, accent.1, accent.2),
        None,
        &rect,
    );
    if let Some(glyph) = cache.get(&key) {
        scene.append(glyph, Some(Affine::translate((x + 5.0, y + 3.0))));
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_viewport_wipe_labels(
    scene: &mut Scene,
    context: &CanvasContext<'_>,
    bounds: &CanvasBounds,
    x: f64,
    y: f64,
    width: f64,
    viewport_mapping: Option<(f64, f64, f64, f64)>,
    comp_width: u32,
    comp_height: u32,
    wipe_enabled: bool,
    reference_compare: Option<(u32, u32, f64)>,
    wipe_split: f64,
    split_wipe_enabled: bool,
    split_wipe_pos: f64,
    viewer_1: Option<u64>,
    viewer_2: Option<u64>,
    en: bool,
) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<WipeChipKey, Scene>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::with_capacity(24)))
        .lock()
        .unwrap();

    if let Some((ref_frame, now_frame, delta)) = reference_compare {
        if let Some((left, top, sx, sy)) = viewport_mapping {
            let fl = x + left;
            let ft = y + top;
            let fw = f64::from(comp_width.max(1)) * sx;
            let fh = f64::from(comp_height.max(1)) * sy;
            let split = fl + fw * wipe_split.clamp(0.05, 0.95);
            let (la, lb) = if en {
                (format!("REF {ref_frame}f"), format!("NOW {now_frame}f · Δ {delta:.1}"))
            } else {
                (format!("基準 {ref_frame}f"), format!("現在 {now_frame}f · Δ {delta:.1}"))
            };
            cached_wipe_chip(
                scene, &mut cache, context, bounds, &la, (176, 140, 255),
                fl + 8.0, ft + 8.0, split - 4.0,
            );
            cached_wipe_chip(
                scene, &mut cache, context, bounds, &lb, (245, 156, 86),
                split + 8.0, ft + 8.0, fl + fw - 4.0,
            );
            let pct = format!("{}%", (wipe_split.clamp(0.05, 0.95) * 100.0).round() as u32);
            cached_wipe_chip(
                scene, &mut cache, context, bounds, &pct, (176, 140, 255),
                split - 24.0, ft + fh - 26.0, fl + fw - 2.0,
            );
        }
    } else if wipe_enabled {
        if let Some((left, top, sx, sy)) = viewport_mapping {
            let fl = x + left;
            let ft = y + top;
            let fw = f64::from(comp_width.max(1)) * sx;
            let fh = f64::from(comp_height.max(1)) * sy;
            let split = fl + fw * wipe_split.clamp(0.05, 0.95);
            let (la, lb) = if en {
                ("A · Original", "B · Graded")
            } else {
                ("A · オリジナル", "B · グレード後")
            };
            cached_wipe_chip(
                scene, &mut cache, context, bounds, la, (150, 200, 245),
                fl + 8.0, ft + 8.0, split - 4.0,
            );
            cached_wipe_chip(
                scene, &mut cache, context, bounds, lb, (245, 156, 86),
                split + 8.0, ft + 8.0, fl + fw - 4.0,
            );
            let pct = format!("{}%", (wipe_split.clamp(0.05, 0.95) * 100.0).round() as u32);
            cached_wipe_chip(
                scene, &mut cache, context, bounds, &pct, (245, 156, 86),
                split - 24.0, ft + fh - 26.0, fl + fw - 2.0,
            );
        }
    } else if split_wipe_enabled {
        let split = x + width * split_wipe_pos.clamp(0.05, 0.95);
        let tag = |node: Option<u64>| node.map_or_else(String::new, |id| format!(" · #{id}"));
        let (la, lb) = if en {
            (
                format!("A · Viewer 1{}", tag(viewer_1)),
                format!("B · Viewer 2{}", tag(viewer_2)),
            )
        } else {
            (
                format!("A · ビューア 1{}", tag(viewer_1)),
                format!("B · ビューア 2{}", tag(viewer_2)),
            )
        };
        cached_wipe_chip(
            scene, &mut cache, context, bounds, &la, (96, 224, 255),
            x + 8.0, y + 8.0, split - 4.0,
        );
        cached_wipe_chip(
            scene, &mut cache, context, bounds, &lb, (245, 156, 86),
            split + 8.0, y + 8.0, x + width - 4.0,
        );
    }
}
