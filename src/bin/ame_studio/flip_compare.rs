//! Before/After Flip: every creative action (変奏 / ルック / 自動露光 /
//! リファレンスに合わせる / ショットプリセット / Undo / Redo) automatically
//! remembers the real rendered frame from just before it. Shift+F flicks the
//! viewport between that "before" frame and the live frame — zero-setup A/B
//! that always shows true pixels, never stale UI state.

use super::*;

#[derive(Clone)]
pub(crate) struct FlipFrame {
    pub(crate) image: vello::peniko::ImageData,
    pub(crate) pixels: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) frame: u32,
    pub(crate) label: String,
    pub(crate) mean_luma: f64,
}

impl KagariStudio {
    /// 記憶: 創作的操作の直前の実フレームを 320px で取っておく。
    /// 安いレンダリングなので主要アクションの頭で毎回呼んでよい。
    pub(crate) fn capture_flip_before(&mut self, label: &str) {
        let Some((pixels, width, height)) = self.render_current_reference_pixels() else {
            return;
        };
        let image = vello::peniko::ImageData {
            data: vello::peniko::Blob::from(pixels.clone()),
            format: vello::peniko::ImageFormat::Rgba8,
            alpha_type: vello::peniko::ImageAlphaType::Alpha,
            width,
            height,
        };
        let frame = self.current_frame;
        let mean_luma = crate::ame_studio_reference_compare::frame_mean_luma(&pixels);
        self.flip_before = Some(FlipFrame {
            image,
            pixels,
            width,
            height,
            frame,
            label: label.to_string(),
            mean_luma,
        });
        self.flip_show_before = false;
        self.flip_delta = 0.0;
    }

    /// 現在の実フレームから差分を再計算。Undo / Redo 後も正確に追従する。
    pub(crate) fn refresh_flip_delta(&mut self) {
        let (pinned, width, height) = {
            let Some(flip) = self.flip_before.as_ref() else {
                return;
            };
            (flip.pixels.clone(), flip.width, flip.height)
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
        self.flip_delta =
            crate::ame_studio_reference_compare::frame_mean_delta(&pinned, &current);
    }

    /// Shift+F: 直前フレーム ⇔ 現在フレームを切り替える。
    /// 記憶が無いときはコーチングだけして無害に終わる。
    pub(crate) fn toggle_flip_compare(&mut self) -> bool {
        if self.flip_before.is_none() {
            self.coach_text(
                "直前フレームの記憶がありません。変奏・ルック・露光などを触ると自動で記録されます",
            );
            return false;
        }
        self.flip_show_before = !self.flip_show_before;
        self.refresh_flip_delta();
        if self.flip_show_before {
            self.advance_tour("flip_compare");
            let label = self
                .flip_before
                .as_ref()
                .map(|f| f.label.clone())
                .unwrap_or_default();
            let delta_str = format!("{:.1}", self.flip_delta);
            self.coach_action(
                "直前フレーム（{label}）を表示中 · 差分 {delta}",
                &[&label, &delta_str],
            );
        } else {
            self.coach_text("現在フレームに戻しました");
        }
        self.sync_bindings_logged();
        true
    }
}
