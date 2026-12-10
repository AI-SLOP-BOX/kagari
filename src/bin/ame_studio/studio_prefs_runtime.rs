use super::*;
use ame_ui::event::KeyModifiers;
use kagari_vfx::core::aegp_sdk_bridge::{
    AePluginHostContext, PF_Cmd, PF_EffectWorld, PF_InData, PF_OutData,
};
use std::collections::HashMap;

pub(crate) struct ShortcutDef {
    pub id: &'static str,
    pub category: &'static str,
    pub category_label: &'static str,
    pub label: &'static str,
    pub default_keys: &'static str,
    pub ae_keys: &'static str,
    pub action: &'static str,
    pub editor_only: bool,
}

pub(crate) const SHORTCUT_DEFS: &[ShortcutDef] = &[
    ShortcutDef {
        id: "new_project",
        category: "file",
        category_label: "ファイル",
        label: "新規プロジェクト",
        default_keys: "Ctrl+N",
        ae_keys: "Ctrl+Alt+N",
        action: "new_project",
        editor_only: false,
    },
    ShortcutDef {
        id: "save_project",
        category: "file",
        category_label: "ファイル",
        label: "プロジェクトを保存（編集画面）",
        default_keys: "Ctrl+S",
        ae_keys: "Ctrl+S",
        action: "save_project",
        editor_only: true,
    },
    ShortcutDef {
        id: "go_export",
        category: "file",
        category_label: "ファイル",
        label: "書き出し画面を開く（編集画面）",
        default_keys: "Ctrl+M",
        ae_keys: "Ctrl+M",
        action: "go_export",
        editor_only: true,
    },
    ShortcutDef {
        id: "go_settings",
        category: "file",
        category_label: "ファイル",
        label: "環境設定を開く / 閉じる",
        default_keys: "Ctrl+,",
        ae_keys: "Ctrl+Alt+;",
        action: "go_settings",
        editor_only: false,
    },
    ShortcutDef {
        id: "exit_app",
        category: "file",
        category_label: "ファイル",
        label: "Kagari を終了",
        default_keys: "Ctrl+Q",
        ae_keys: "Ctrl+Q",
        action: "exit_app",
        editor_only: false,
    },
    ShortcutDef {
        id: "undo_project",
        category: "edit",
        category_label: "編集",
        label: "元に戻す",
        default_keys: "Ctrl+Z",
        ae_keys: "Ctrl+Z",
        action: "undo_project",
        editor_only: false,
    },
    ShortcutDef {
        id: "redo_project",
        category: "edit",
        category_label: "編集",
        label: "やり直す",
        default_keys: "Ctrl+Shift+Z",
        ae_keys: "Ctrl+Shift+Z",
        action: "redo_project",
        editor_only: false,
    },
    ShortcutDef {
        id: "redo_project_alt",
        category: "edit",
        category_label: "編集",
        label: "やり直す（代替）",
        default_keys: "Ctrl+Y",
        ae_keys: "Ctrl+Y",
        action: "redo_project",
        editor_only: false,
    },
    ShortcutDef {
        id: "duplicate_selected_layer",
        category: "edit",
        category_label: "編集",
        label: "選択レイヤーを複製",
        default_keys: "Ctrl+D",
        ae_keys: "Ctrl+D",
        action: "duplicate_selected_layer",
        editor_only: true,
    },
    ShortcutDef {
        id: "split_selected_layer_at_playhead",
        category: "edit",
        category_label: "編集",
        label: "再生位置でレイヤーを分割",
        default_keys: "Ctrl+Shift+D",
        ae_keys: "Ctrl+Shift+D",
        action: "split_selected_layer_at_playhead",
        editor_only: true,
    },
    ShortcutDef {
        id: "play_toggle",
        category: "playback",
        category_label: "再生",
        label: "再生 / 停止（編集画面）",
        default_keys: "Space",
        ae_keys: "Space",
        action: "play_toggle",
        editor_only: true,
    },
    ShortcutDef {
        id: "previous_keyframe",
        category: "timeline",
        category_label: "タイムライン",
        label: "前のキーフレームへ移動",
        default_keys: "J",
        ae_keys: "J",
        action: "previous_keyframe",
        editor_only: true,
    },
    ShortcutDef {
        id: "next_keyframe",
        category: "timeline",
        category_label: "タイムライン",
        label: "次のキーフレームへ移動",
        default_keys: "K",
        ae_keys: "K",
        action: "next_keyframe",
        editor_only: true,
    },
    ShortcutDef {
        id: "set_playback_range_start",
        category: "timeline",
        category_label: "タイムライン",
        label: "作業領域の開始を設定",
        default_keys: "B",
        ae_keys: "B",
        action: "set_playback_range_start",
        editor_only: true,
    },
    ShortcutDef {
        id: "set_playback_range_end",
        category: "timeline",
        category_label: "タイムライン",
        label: "作業領域の終了を設定",
        default_keys: "N",
        ae_keys: "N",
        action: "set_playback_range_end",
        editor_only: true,
    },
    ShortcutDef {
        id: "layer_in_to_playhead",
        category: "timeline",
        category_label: "タイムライン",
        label: "レイヤーの先頭を再生位置へ",
        default_keys: "[",
        ae_keys: "[",
        action: "layer_in_to_playhead",
        editor_only: true,
    },
    ShortcutDef {
        id: "layer_out_to_playhead",
        category: "timeline",
        category_label: "タイムライン",
        label: "レイヤーの末尾を再生位置へ",
        default_keys: "]",
        ae_keys: "]",
        action: "layer_out_to_playhead",
        editor_only: true,
    },
    ShortcutDef {
        id: "reload_ame_ui",
        category: "view",
        category_label: "表示",
        label: "UI / プレビューを再読み込み",
        default_keys: "F5",
        ae_keys: "F5",
        action: "reload_ame_ui",
        editor_only: true,
    },
    ShortcutDef {
        id: "ease_selected_layer",
        category: "tools",
        category_label: "ツール",
        label: "イージングを適用",
        default_keys: "F9",
        ae_keys: "F9",
        action: "ease_selected_layer",
        editor_only: true,
    },
];

pub(crate) fn build_studio_theme(ui_theme: &str, ui_scale: &str, accent_hex: &str) -> Theme {
    let accent = parse_hex_color(accent_hex).unwrap_or_else(|| Color::from_rgb8(245, 140, 75));
    let (scale, density) = match ui_scale {
        "85" => (0.85f32, ame_ui::theme::UiDensity::Compact),
        "115" => (1.15f32, ame_ui::theme::UiDensity::Comfortable),
        "125" => (1.25f32, ame_ui::theme::UiDensity::Comfortable),
        _ => (1.0f32, ame_ui::theme::UiDensity::Standard),
    };
    let theme = if ui_theme == "light" {
        Theme {
            density,
            panel_radius: f64::from((6.0 * scale).round()),
            panel_padding_x: 0.0,
            panel_padding_y: 0.0,
            control_radius: f64::from((5.0 * scale).round()),
            input_radius: f64::from((5.0 * scale).round()),
            body_font_size: (14.0 * scale).round(),
            title_font_size: (24.0 * scale).round(),
            caption_font_size: (13.0 * scale).round(),
            background: Color::from_rgb8(239, 242, 246),
            surface: Color::from_rgb8(252, 253, 255),
            surface_border: Color::from_rgb8(204, 212, 224),
            text: Color::from_rgb8(22, 28, 38),
            secondary_text: Color::from_rgb8(82, 92, 110),
            placeholder_text: Color::from_rgb8(130, 140, 158),
            accent,
            accent_hover: Color::from_rgb8(255, 160, 99),
            accent_pressed: Color::from_rgb8(222, 113, 54),
            accent_text: Color::from_rgb8(255, 255, 255),
            secondary_button: Color::from_rgb8(224, 230, 238),
            secondary_button_hover: Color::from_rgb8(210, 218, 229),
            secondary_button_pressed: Color::from_rgb8(194, 204, 218),
            secondary_button_text: Color::from_rgb8(24, 30, 42),
            destructive_button: Color::from_rgb8(245, 214, 216),
            destructive_button_hover: Color::from_rgb8(236, 195, 198),
            destructive_button_pressed: Color::from_rgb8(224, 174, 178),
            destructive_text: Color::from_rgb8(158, 32, 42),
            disabled_button: Color::from_rgb8(228, 232, 238),
            disabled_text: Color::from_rgb8(148, 156, 170),
            input_background: Color::from_rgb8(255, 255, 255),
            input_border: Color::from_rgb8(196, 204, 216),
            selection: Color::from_rgba8(245, 126, 53, 72),
            focus_ring: Color::from_rgb8(245, 126, 53),
        }
    } else {
        Theme {
            density,
            panel_radius: f64::from((6.0 * scale).round()),
            panel_padding_x: 0.0,
            panel_padding_y: 0.0,
            control_radius: f64::from((5.0 * scale).round()),
            input_radius: f64::from((5.0 * scale).round()),
            body_font_size: (14.0 * scale).round(),
            title_font_size: (24.0 * scale).round(),
            caption_font_size: (13.0 * scale).round(),
            background: Color::from_rgb8(11, 12, 14),
            surface: Color::from_rgb8(23, 26, 32),
            surface_border: Color::from_rgb8(46, 52, 64),
            text: Color::from_rgb8(245, 247, 250),
            secondary_text: Color::from_rgb8(184, 192, 206),
            placeholder_text: Color::from_rgb8(124, 134, 150),
            accent,
            accent_hover: Color::from_rgb8(255, 160, 99),
            accent_pressed: Color::from_rgb8(222, 113, 54),
            accent_text: Color::from_rgb8(255, 255, 255),
            secondary_button: Color::from_rgb8(42, 48, 58),
            secondary_button_hover: Color::from_rgb8(54, 61, 74),
            secondary_button_pressed: Color::from_rgb8(66, 74, 88),
            secondary_button_text: Color::from_rgb8(236, 240, 246),
            destructive_button: Color::from_rgb8(69, 43, 45),
            destructive_button_hover: Color::from_rgb8(84, 49, 52),
            destructive_button_pressed: Color::from_rgb8(98, 52, 55),
            destructive_text: Color::from_rgb8(255, 166, 166),
            disabled_button: Color::from_rgb8(43, 47, 51),
            disabled_text: Color::from_rgb8(112, 114, 120),
            input_background: Color::from_rgb8(13, 15, 18),
            input_border: Color::from_rgb8(43, 48, 58),
            selection: Color::from_rgba8(245, 126, 53, 108),
            focus_ring: Color::from_rgb8(255, 151, 88),
        }
    };
    theme.with_accent(accent)
}

#[inline]
fn srgb_u8_to_linear(v: u8) -> f32 {
    let x = f32::from(v) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_rec709(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v < 0.018 {
        4.5 * v
    } else {
        1.099 * v.powf(0.45) - 0.099
    }
}

#[inline]
fn aces_rrt_odt_filmic(x: f32) -> f32 {
    let v = x.max(0.0);
    ((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0)
}

/// Applies the studio display color transform (working space, gamma, HDR roll-off)
/// to an RGBA8 pixel buffer in place.
pub(crate) fn apply_display_color_management(
    pixels: &mut [u8],
    color_management: &str,
    gamma: &str,
    hdr_enabled: bool,
) {
    let target_gamma = match gamma {
        "1.0" => 1.0f32,
        "1.8" => 1.8f32,
        "2.4" => 2.4f32,
        _ => 2.2f32,
    };
    let is_identity_space = matches!(color_management, "project" | "srgb" | "");
    if is_identity_space && (target_gamma - 2.2).abs() < 1e-3 && !hdr_enabled {
        return;
    }

    let inv_gamma = 1.0 / target_gamma.max(0.1);
    for px in pixels.as_chunks_mut::<4>().0 {
        let mut lin = [
            srgb_u8_to_linear(px[0]),
            srgb_u8_to_linear(px[1]),
            srgb_u8_to_linear(px[2]),
        ];

        if color_management == "aces" {
            let ap1 = kagari_vfx::core::aces::lin_srgb_to_aces_cg(lin);
            let mapped = [
                aces_rrt_odt_filmic(ap1[0]),
                aces_rrt_odt_filmic(ap1[1]),
                aces_rrt_odt_filmic(ap1[2]),
            ];
            lin = kagari_vfx::core::aces::aces_cg_to_lin_srgb(mapped);
        }

        if hdr_enabled {
            for ch in &mut lin {
                let c = ch.max(0.0);
                *ch = (c * 1.15) / (1.0 + 0.15 * c);
            }
        }

        for (i, ch) in lin.iter().enumerate() {
            let encoded = if color_management == "rec709" {
                linear_to_rec709(*ch)
            } else {
                ch.clamp(0.0, 1.0).powf(inv_gamma)
            };
            px[i] = (encoded.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

pub(crate) fn resolve_shortcut_keys(
    def: &ShortcutDef,
    preset: &str,
    custom: &HashMap<String, String>,
) -> String {
    if let Some(val) = custom.get(def.id) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if preset == "after_effects" {
        def.ae_keys.to_owned()
    } else {
        def.default_keys.to_owned()
    }
}

pub(crate) fn action_has_custom_override(
    action: &str,
    preset: &str,
    custom: &HashMap<String, String>,
) -> bool {
    if preset == "default" && custom.is_empty() {
        return false;
    }
    SHORTCUT_DEFS
        .iter()
        .filter(|d| d.action == action)
        .any(|d| {
            custom.contains_key(d.id) || (preset == "after_effects" && d.ae_keys != d.default_keys)
        })
}

fn parse_shortcut_spec(spec: &str) -> Option<(bool, bool, bool, String)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut primary = false;
    let mut shift = false;
    let mut alt = false;
    let mut key_token = String::new();
    for raw_part in trimmed.split('+') {
        let part = raw_part.trim();
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" | "⌘" | "meta" | "super" => primary = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            "" => {
                // Trailing '+' itself if literal plus
                key_token = "+".to_owned();
            }
            other => key_token = other.to_owned(),
        }
    }
    if key_token.is_empty() {
        return None;
    }
    Some((primary, shift, alt, key_token))
}

fn normalize_event_key(key: &str) -> String {
    match key.trim().to_ascii_lowercase().as_str() {
        " " | "space" | "named(space)" => "space".to_owned(),
        "esc" | "escape" | "named(escape)" => "esc".to_owned(),
        "enter" | "return" | "named(enter)" => "enter".to_owned(),
        "f5" | "named(f5)" => "f5".to_owned(),
        "f9" | "named(f9)" => "f9".to_owned(),
        "arrowleft" | "named(arrowleft)" => "arrowleft".to_owned(),
        "arrowright" | "named(arrowright)" => "arrowright".to_owned(),
        other => other.to_owned(),
    }
}

pub(crate) fn match_custom_shortcut_action(
    key: &str,
    modifiers: KeyModifiers,
    preset: &str,
    custom: &HashMap<String, String>,
    in_editor: bool,
) -> Option<&'static str> {
    if preset == "default" && custom.is_empty() {
        return None;
    }
    let ev_key = normalize_event_key(key);
    for def in SHORTCUT_DEFS {
        if def.editor_only && !in_editor {
            continue;
        }
        let spec = resolve_shortcut_keys(def, preset, custom);
        let Some((need_primary, need_shift, need_alt, spec_key)) = parse_shortcut_spec(&spec)
        else {
            continue;
        };
        if modifiers.is_primary() == need_primary
            && modifiers.shift == need_shift
            && modifiers.alt == need_alt
            && normalize_event_key(&spec_key) == ev_key
        {
            return Some(def.action);
        }
    }
    None
}

unsafe extern "C" fn aegp_selftest_entry(
    cmd: PF_Cmd,
    in_data: *const PF_InData,
    out_data: *mut PF_OutData,
    _params: *mut *mut std::ffi::c_void,
    output: *mut PF_EffectWorld,
    _extra: *mut std::ffi::c_void,
) -> i32 {
    if cmd != PF_Cmd::PF_Cmd_RENDER || in_data.is_null() || out_data.is_null() || output.is_null() {
        return 1;
    }
    let out = unsafe { &mut *out_data };
    let world = unsafe { &mut *output };
    let ind = unsafe { &*in_data };
    out.width = ind.width;
    out.height = ind.height;
    let total = usize::try_from(world.rowbytes)
        .ok()
        .and_then(|r| {
            usize::try_from(world.height)
                .ok()
                .and_then(|h| r.checked_mul(h))
        })
        .unwrap_or(0);
    if world.data.is_null() || total < 4 {
        return 2;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(world.data, total) };
    for px in slice.as_chunks_mut::<4>().0 {
        px[1] = px[1].saturating_add(16);
    }
    0
}

/// Runs an in-process C-ABI roundtrip over `AePluginHostContext` / `PF_EffectWorld`
/// to verify AE / AEGP effect world invocation works end-to-end.
pub(crate) fn run_aegp_host_self_test() -> Result<String, String> {
    let ctx = AePluginHostContext::new("Kagari.AegpSelfTest", Some(aegp_selftest_entry));
    let mut pixels = vec![255u8; 4 * 4 * 4];
    for px in pixels.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[255, 100, 120, 140]);
    }
    ctx.render_frame(&mut pixels, 4, 4, 0, 24)?;
    if pixels[1] != 116 {
        return Err(format!(
            "AEGP self-test pixel mismatch: expected 116, got {}",
            pixels[1]
        ));
    }
    Ok(crate::ame_studio_rust_i18n::tr(
        "AEGP C-ABI セルフテスト成功 (PF_Cmd_RENDER 4x4 ARGB32 OK)",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_studio_theme_supports_light_dark_and_scale() {
        let dark = build_studio_theme("dark", "100", "#f39c29");
        let light = build_studio_theme("light", "125", "#2b82f6");
        assert!(dark.background != light.background);
        assert!(light.body_font_size > dark.body_font_size);
        assert_eq!(light.density, ame_ui::theme::UiDensity::Comfortable);
    }

    #[test]
    fn apply_display_color_management_transforms_aces_and_hdr() {
        let baseline = vec![200u8, 128, 64, 255];
        let mut srgb = baseline.clone();
        apply_display_color_management(&mut srgb, "project", "2.2", false);
        assert_eq!(srgb, baseline);

        let mut aces = baseline.clone();
        apply_display_color_management(&mut aces, "aces", "2.2", true);
        assert_ne!(aces, baseline);
        assert_eq!(aces[3], 255);
    }

    #[test]
    fn custom_shortcut_matcher_resolves_overrides_and_presets() {
        let mut custom = HashMap::new();
        custom.insert("play_toggle".to_owned(), "P".to_owned());
        let act =
            match_custom_shortcut_action("p", KeyModifiers::default(), "custom", &custom, true);
        assert_eq!(act, Some("play_toggle"));

        let ae_new = match_custom_shortcut_action(
            "n",
            KeyModifiers {
                control: true,
                alt: true,
                ..KeyModifiers::default()
            },
            "after_effects",
            &HashMap::new(),
            false,
        );
        assert_eq!(ae_new, Some("new_project"));
    }

    #[test]
    fn aegp_host_self_test_succeeds() {
        let res = run_aegp_host_self_test().unwrap();
        assert!(res.contains("セルフテスト成功"));
    }
}
