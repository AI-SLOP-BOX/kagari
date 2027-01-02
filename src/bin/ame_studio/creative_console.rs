//! 演出コンソール: ビューポート下端に並ぶ「押せる」ピル群。
//! 変奏 V · ルック G · 露光 E · 直前 F · 比較 C — キーを覚えなくても
//! 指でポンポン押して絵を遊べる。1 クリック = 1 アクション = 1 Undo。
//! 状態 (変奏回数 / 適用中ルック / 露光 / 差分) はピルの色で常に見える。

use super::*;

pub(crate) const CONSOLE_PILL_HEIGHT: f64 = 24.0;
pub(crate) const CONSOLE_GAP: f64 = 6.0;
pub(crate) const CONSOLE_BOTTOM_MARGIN: f64 = 12.0;

pub(crate) struct ConsolePill {
    pub(crate) id: &'static str,
    pub(crate) label: String,
    pub(crate) active: bool,
}

impl KagariStudio {
    /// 現在の状態からピルのラベルとON/OFFを組み立てる。描画とヒット判定で共有。
    pub(crate) fn creative_console_pills(&self) -> Vec<ConsolePill> {
        let en = crate::ame_studio_rust_i18n::active_locale_is_en();
        let mut pills = Vec::with_capacity(5);
        let vi = self.variation_state.index;
        pills.push(ConsolePill {
            id: "variation_cycle",
            label: if en {
                if vi > 0 { format!("VAR {vi}") } else { "VAR".to_string() }
            } else if vi > 0 {
                format!("変奏 {vi}")
            } else {
                "変奏".to_string()
            },
            active: vi > 0,
        });
        let (look_ja, look_en) = crate::ame_studio_look_feel::look_name(self.look_index);
        pills.push(ConsolePill {
            id: "look_cycle",
            label: if en {
                if self.look_index > 0 { look_en.to_string() } else { "LOOK".to_string() }
            } else if self.look_index > 0 {
                look_ja.to_string()
            } else {
                "ルック".to_string()
            },
            active: self.look_index > 0,
        });
        let auto_on = self
            .project_model
            .active_composition()
            .layers
            .iter()
            .any(|l| {
                l.id == crate::ame_studio_auto_levels::AUTO_LEVELS_LAYER_ID
                    && l.visible
                    && l.effects_enabled
            });
        pills.push(ConsolePill {
            id: "auto_levels_current_frame",
            label: if en { "Exposure E".to_string() } else { "露光 E".to_string() },
            active: auto_on,
        });
        pills.push(ConsolePill {
            id: "flip_compare",
            label: if en { "Before F".to_string() } else { "直前 F".to_string() },
            active: self.flip_show_before && self.flip_before.is_some(),
        });
        pills.push(ConsolePill {
            id: "reference_compare",
            label: if en { "REF C".to_string() } else { "比較 C".to_string() },
            active: self.reference_compare_enabled && self.reference_frame.is_some(),
        });
        pills
    }

    /// ピル行の矩形列を計算。描画とヒット判定で同じ式を使う。
    pub(crate) fn creative_console_rects(&self) -> Vec<(&'static str, [f64; 4])> {
        let Some(area) = self.creative_console_area else {
            return Vec::new();
        };
        let row_y = area[1] + area[3] - CONSOLE_BOTTOM_MARGIN - CONSOLE_PILL_HEIGHT;
        let mut cx = area[0] + 10.0;
        self.creative_console_pills()
            .into_iter()
            .map(|pill| {
                let w = crate::ame_studio_nle_tracks::pill_width_for_label(&pill.label, 44.0, 168.0);
                let rect = (pill.id, [cx, row_y, cx + w, row_y + CONSOLE_PILL_HEIGHT]);
                cx += w + CONSOLE_GAP;
                rect
            })
            .collect()
    }

    /// 演出コンソールをビューポート下端へ描く。幅が足りない場合は非表示。
    pub(crate) fn draw_creative_console(
        &mut self,
        scene: &mut Scene,
        context: &CanvasContext<'_>,
        bounds: &CanvasBounds,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) {
        if width < 360.0 || height < 160.0 {
            self.creative_console_area = None;
            return;
        }
        let pills = self.creative_console_pills();
        let row_y = y + height - CONSOLE_BOTTOM_MARGIN - CONSOLE_PILL_HEIGHT;
        let mut px = x + 10.0;
        for pill in &pills {
            px += crate::ame_studio_nle_tracks::pill_width_for_label(&pill.label, 44.0, 168.0)
                + CONSOLE_GAP;
        }
        if px > x + width - 6.0 {
            self.creative_console_area = None;
            return;
        }
        self.creative_console_area = Some([x, y, width, height]);

        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        #[derive(Clone, PartialEq, Eq, Hash)]
        struct Key {
            scale: u32,
            label: String,
            active: bool,
        }
        static CACHE: OnceLock<Mutex<HashMap<Key, Scene>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(|| Mutex::new(HashMap::with_capacity(16)))
            .lock()
            .unwrap();

        for pill in &pills {
            let w = crate::ame_studio_nle_tracks::pill_width_for_label(&pill.label, 44.0, 168.0);
            let key = Key {
                scale: bounds.scale_factor.to_bits(),
                label: pill.label.clone(),
                active: pill.active,
            };
            if !cache.contains_key(&key) {
                if cache.len() > 48 {
                    cache.clear();
                }
                let mut scratch = Scene::new();
                context.draw_text(
                    &mut scratch,
                    bounds,
                    &pill.label,
                    0.0,
                    0.0,
                    10.0,
                    if pill.active {
                        Color::from_rgb8(255, 244, 222)
                    } else {
                        Color::from_rgb8(196, 200, 210)
                    },
                    None,
                );
                cache.insert(key.clone(), scratch);
            }
            let rect = RoundedRect::new(px, row_y, px + w, row_y + CONSOLE_PILL_HEIGHT, 12.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if pill.active {
                    Color::from_rgba8(66, 48, 16, 240)
                } else {
                    Color::from_rgba8(22, 24, 30, 214)
                },
                None,
                &rect,
            );
            scene.stroke(
                &Stroke::new(1.2),
                Affine::IDENTITY,
                if pill.active {
                    Color::from_rgb8(255, 190, 92)
                } else {
                    Color::from_rgb8(96, 102, 114)
                },
                None,
                &rect,
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                if pill.active {
                    Color::from_rgb8(255, 190, 92)
                } else {
                    Color::from_rgb8(88, 94, 106)
                },
                None,
                &vello::kurbo::Circle::new((px + 11.0, row_y + 12.0), 3.0),
            );
            if let Some(glyph) = cache.get(&key) {
                scene.append(glyph, Some(Affine::translate((px + 18.0, row_y + 5.0))));
            }
            px += w + CONSOLE_GAP;
        }
    }

    /// ピルをクリック → 対応する演出アクションを 1 回発火。
    pub(crate) fn handle_creative_console_click(&mut self, px: f64, py: f64) -> bool {
        for (id, rect) in self.creative_console_rects() {
            if px >= rect[0] && px <= rect[2] && py >= rect[1] && py <= rect[3] {
                return self.handle_engine_hub_action(id);
            }
        }
        false
    }
}
