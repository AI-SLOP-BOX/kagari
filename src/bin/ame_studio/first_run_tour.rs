//! はじめてのVFXツアー: 初めて映像を作る人でも、実際に手を動かしながら
//! 5 ステップで「変奏 → ルック → 直前比較 → 露光」の遊び方を体験できる
//! ガイド付きファーストラン。すべてのステップは実フレームが変わるので、
//! 説明を読むのではなく「魔法を自分で起こす」体験になる。

use super::*;

pub(crate) const TOUR_STEP_COUNT: u32 = 5;

/// (日本語, English) — ステップごとの案内文。
pub(crate) fn tour_step_text(step: u32) -> (&'static str, &'static str) {
    match step {
        0 => (
            "まず下の『変奏 V』を押して、絵を別の表情に変えてみて",
            "Press VAR below to give the shot a fresh look",
        ),
        1 => (
            "いいね！次は『ルック』を押して色を映画風に仕上げて",
            "Now press LOOK to grade it like a movie",
        ),
        2 => (
            "決まった！『直前 F』で変える前と後を行ったり来たり",
            "Press BEFORE to flip between the looks",
        ),
        3 => (
            "最後は『露光 E』を押して明るさを自動調整！",
            "Finish with EXPOSURE for automatic levels",
        ),
        _ => (
            "これがあなたの最初のVFXカット！Ctrl+S で保存 · Esc でツアーを閉じる",
            "That's your first VFX cut! Save with Ctrl+S · Esc closes the tour",
        ),
    }
}

impl KagariStudio {
    /// ツアー開始。コンポが空ならデモシーンを用意して「いきなり遊べる」状態にする。
    pub(crate) fn start_first_run_tour(&mut self) {
        if self.project_model.active_composition().layers.is_empty() {
            self.load_demo_vfx_scene();
        }
        self.tour_active = true;
        self.tour_step = 0;
        self.tour_seen = true;
        self.coach_text(tour_step_text(0).0);
        self.sync_bindings_logged();
    }

    /// 手順どおりのアクションが来たら次のステップへ。順序が違えば何もしない。
    pub(crate) fn advance_tour(&mut self, action_id: &str) {
        if !self.tour_active {
            return;
        }
        let expected = match self.tour_step {
            0 => "variation_cycle",
            1 => "look_cycle",
            2 => "flip_compare",
            3 => "auto_levels_current_frame",
            _ => return,
        };
        if action_id != expected {
            return;
        }
        self.tour_step += 1;
        if self.tour_step >= TOUR_STEP_COUNT - 1 {
            self.tour_seen = true;
        }
        self.coach_text(tour_step_text(self.tour_step).0);
        self.sync_bindings_logged();
    }

    /// Esc / メニューでツアーを閉じる。
    pub(crate) fn skip_tour(&mut self) -> bool {
        if !self.tour_active {
            return false;
        }
        self.tour_active = false;
        self.tour_seen = true;
        self.coach_text("ツアーを終了しました（メニューの VFX ツアーで再開できます）");
        self.sync_bindings_logged();
        true
    }

    /// ビューポート上端中央のツアーカード。手順文 + 進捗ドット。
    pub(crate) fn draw_tour_banner(
        &mut self,
        scene: &mut Scene,
        context: &CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        if !self.tour_active || width < 520.0 || height < 200.0 {
            return;
        }
        let (ja, en) = tour_step_text(self.tour_step);
        let text = if crate::ame_studio_rust_i18n::active_locale_is_en() { en } else { ja };
        let text_w = crate::ame_studio_nle_tracks::pill_width_for_label(text, 120.0, 460.0);
        let card_w = text_w + 36.0;
        let card_h = 50.0;
        let cx = x + (width - card_w) * 0.5;
        let cy = y + 12.0;

        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        #[derive(Clone, PartialEq, Eq, Hash)]
        struct Key {
            scale: u32,
            text: String,
        }
        static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
        let key = Key { scale: bounds.scale_factor.to_bits(), text: text.to_string() };
        let mut cache = CACHE
            .get_or_init(|| Mutex::new(HashMap::with_capacity(8)))
            .lock()
            .unwrap();
        if !cache.contains_key(&key) {
            if cache.len() > 16 {
                cache.clear();
            }
            let mut scratch = Scene::new();
            context.draw_text(
                &mut scratch, bounds, text, 0.0, 0.0, 11.5,
                Color::from_rgb8(235, 250, 245), None,
            );
            cache.insert(key.clone(), scratch);
        }

        let card = RoundedRect::new(cx, cy, cx + card_w, cy + card_h, 10.0);
        scene.fill(
            Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(16, 44, 40, 242), None, &card,
        );
        scene.stroke(
            &Stroke::new(1.4), Affine::IDENTITY, Color::from_rgb8(80, 226, 190), None, &card,
        );
        if let Some(glyph) = cache.get(&key) {
            scene.append(glyph, Some(Affine::translate((cx + 18.0, cy + 9.0))));
        }
        for dot in 0..TOUR_STEP_COUNT {
            let dx = cx + card_w * 0.5 - (TOUR_STEP_COUNT as f64 * 9.0) / 2.0 + dot as f64 * 9.0;
            let done = (dot as u32) < self.tour_step;
            let current = dot as u32 == self.tour_step;
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if current {
                    Color::from_rgb8(80, 226, 190)
                } else if done {
                    Color::from_rgb8(60, 130, 112)
                } else {
                    Color::from_rgb8(52, 66, 64)
                },
                None,
                &vello::kurbo::Circle::new((dx, cy + card_h - 8.0), if current { 3.4 } else { 2.6 }),
            );
        }
    }
}
