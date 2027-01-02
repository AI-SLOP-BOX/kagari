//! Reference frame compare: pin the real rendered frame at the playhead, then
//! scrub or tweak Look / Variation / Auto Levels and wipe-compare against it.
//! The live mean-RGB delta gives numeric feedback while the draggable split
//! gives visual feedback — both computed from real frames, not UI state.

use super::*;

pub(crate) const REFERENCE_PREVIEW_WIDTH: u32 = 320;

#[derive(Clone)]
pub(crate) struct ReferenceFrame {
    pub(crate) image: vello::peniko::ImageData,
    pub(crate) pixels: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) frame: u32,
    pub(crate) mean_luma: f64,
}

pub(crate) fn reference_preview_size(comp_width: u32, comp_height: u32) -> (u32, u32) {
    let w = REFERENCE_PREVIEW_WIDTH;
    let h = ((f64::from(w) * f64::from(comp_height.max(1)) / f64::from(comp_width.max(1))).round()
        as u32)
        .clamp(1, 320);
    (w, h)
}

pub(crate) fn frame_mean_luma(pixels: &[u8]) -> f64 {
    let npx = (pixels.len() / 4).max(1) as f64;
    pixels
        .chunks_exact(4)
        .map(|p| 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
        .sum::<f64>()
        / npx
}

pub(crate) fn channel_means(pixels: &[u8]) -> [f64; 3] {
    let n = (pixels.len() / 4).max(1) as f64;
    let mut sums = [0.0_f64; 3];
    for px in pixels.chunks_exact(4) {
        sums[0] += f64::from(px[0]);
        sums[1] += f64::from(px[1]);
        sums[2] += f64::from(px[2]);
    }
    [sums[0] / n, sums[1] / n, sums[2] / n]
}

pub(crate) fn frame_mean_delta(a: &[u8], b: &[u8]) -> f64 {
    let npx = (a.len() / 4).min(b.len() / 4).max(1) as f64;
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .map(|(x, y)| {
            (f64::from(x[0]) - f64::from(y[0])).abs()
                + (f64::from(x[1]) - f64::from(y[1])).abs()
                + (f64::from(x[2]) - f64::from(y[2])).abs()
        })
        .sum::<f64>()
        / (npx * 3.0)
}

impl KagariStudio {
    pub(crate) fn render_current_reference_pixels(&self) -> Option<(Vec<u8>, u32, u32)> {
        let comp = self.project_model.active_composition().clone();
        let (w, h) = reference_preview_size(comp.width, comp.height);
        Some((
            kagari_vfx::core::software_renderer::render_frame_to_pixels(
                &comp,
                self.current_frame,
                w,
                h,
                0.0,
                0,
            ),
            w,
            h,
        ))
    }

    pub(crate) fn pin_reference_frame(&mut self) -> bool {
        let Some((pixels, width, height)) = self.render_current_reference_pixels() else {
            return false;
        };
        let image = vello::peniko::ImageData {
            data: vello::peniko::Blob::from(pixels.clone()),
            format: vello::peniko::ImageFormat::Rgba8,
            alpha_type: vello::peniko::ImageAlphaType::Alpha,
            width,
            height,
        };
        let mean_luma = frame_mean_luma(&pixels);
        let frame = self.current_frame;
        self.reference_frame = Some(ReferenceFrame {
            image,
            pixels,
            width,
            height,
            frame,
            mean_luma,
        });
        self.reference_compare_enabled = true;
        self.reference_delta = 0.0;
        let frame_str = frame.to_string();
        let luma_str = format!("{mean_luma:.1}");
        self.coach_action(
            "リファレンス {}f をピン留め（輝度 {} · ワイプで比較）",
            &[&frame_str, &luma_str],
        );
        true
    }

    pub(crate) fn toggle_reference_compare(&mut self) -> bool {
        if self.reference_frame.is_none() {
            return self.pin_reference_frame();
        }
        if self.reference_compare_enabled {
            self.reference_compare_enabled = false;
            self.coach_text("リファレンス比較を一時停止しました（Shift+C で再開）");
        } else {
            self.reference_compare_enabled = true;
            self.refresh_reference_delta();
            let frame = self.reference_frame.as_ref().map(|r| r.frame).unwrap_or(0);
            let frame_str = frame.to_string();
            let delta_str = format!("{:.1}", self.reference_delta);
            self.coach_action(
                "リファレンス {}f と比較中（平均差分 {}）",
                &[&frame_str, &delta_str],
            );
        }
        true
    }

    pub(crate) fn clear_reference_frame(&mut self) -> bool {
        if self.reference_frame.is_none() && !self.reference_compare_enabled {
            self.coach_text("ピン留めされたリファレンスフレームはありません");
            return false;
        }
        self.reference_frame = None;
        self.reference_compare_enabled = false;
        self.reference_delta = 0.0;
        self.coach_text("リファレンス比較を解除しました");
        true
    }

    /// Recompute the live mean-RGB delta against the pinned frame from real pixels.
    /// Cheap at 320px wide, so call it after any frame-changing creative action.
    pub(crate) fn refresh_reference_delta(&mut self) {
        let Some(pin) = self.reference_frame.as_ref() else {
            return;
        };
        let (width, height) = (pin.width, pin.height);
        let pinned = pin.pixels.clone();
        let comp = self.project_model.active_composition().clone();
        let current = kagari_vfx::core::software_renderer::render_frame_to_pixels(
            &comp,
            self.current_frame,
            width,
            height,
            0.0,
            0,
        );
        self.reference_delta = frame_mean_delta(&pinned, &current);
    }

    /// ピン留めしたリファレンスの RGB バランスへ、現在の絵を 1 クリックで寄せる。
    /// 各チャンネルの平均値からゲインを求め、ChannelMixer を専用調整レイヤーに載せる。
    /// 1 Undo で戻せ、目玉アイコンで前後を瞬時に比較できる。
    pub(crate) fn match_reference_grade(&mut self) -> bool {
        let ref_means = {
            let Some(pin) = self.reference_frame.as_ref() else {
                self.coach_text("先に Shift+C でリファレンスフレームをピン留めしてください");
                return false;
            };
            channel_means(&pin.pixels)
        };
        self.capture_flip_before("リファレンスに合わせる");
        let (width, height) = {
            let pin = self.reference_frame.as_ref().expect("pin checked above");
            (pin.width, pin.height)
        };
        let before = self.reference_delta;
        let level_id = crate::ame_studio_auto_levels::AUTO_LEVELS_LAYER_ID;
        // 既存の合わせ込みを一時的に外し、元の絵から毎回同じ解を計算する。
        let previous_visible = {
            let comp = self.project_model.active_composition_mut();
            comp.layers
                .iter_mut()
                .find(|l| l.id == level_id)
                .map(|l| {
                    let was = l.visible;
                    l.visible = false;
                    was
                })
        };
        let comp = self.project_model.active_composition().clone();
        let current = kagari_vfx::core::software_renderer::render_frame_to_pixels(
            &comp,
            self.current_frame,
            width,
            height,
            0.0,
            0,
        );
        if let Some(was) = previous_visible {
            if let Some(layer) = self
                .project_model
                .active_composition_mut()
                .layers
                .iter_mut()
                .find(|l| l.id == level_id)
            {
                layer.visible = was;
            }
        }
        let cur_means = channel_means(&current);
        let gains = [
            (ref_means[0] / cur_means[0].max(8.0)).clamp(0.55, 1.85) as f32,
            (ref_means[1] / cur_means[1].max(8.0)).clamp(0.55, 1.85) as f32,
            (ref_means[2] / cur_means[2].max(8.0)).clamp(0.55, 1.85) as f32,
        ];
        let matrix = [
            [gains[0] * 100.0, 0.0, 0.0],
            [0.0, gains[1] * 100.0, 0.0],
            [0.0, 0.0, gains[2] * 100.0],
        ];
        let effects = vec![kagari_vfx::core::timeline::Effect {
            id: "kagari_match_reference_kernel".to_string(),
            name: "Match Reference RGB".to_string(),
            effect_type: kagari_vfx::core::timeline::EffectType::ChannelMixer {
                matrix,
                monochrome: false,
            },
            enabled: true,
        }];
        self.apply_adjustment_effects("リファレンスに合わせる (Match Grade)", effects, "リファレンスに合わせる");
        let after = self.reference_delta;
        let before_str = format!("{before:.1}");
        let after_str = format!("{after:.1}");
        self.coach_action(
            "リファレンスに露光を合わせました（差分 {before} → {after}）",
            &[&before_str, &after_str],
        );
        true
    }
}
