//! Action-name to concise history labels so Edit > Undo / Redo name the
//! concrete edit even when a handler commits through the generic
//! `mark_project_changed()` path.
//!
//! Labels are authored in Japanese and translated through the shared gloss
//! chain. Explicit entries win; a few prefix/suffix families (effect adds,
//! keyframe toggles, emitter/material/camera/light parameter edits) are
//! matched afterwards so new actions inherit a sensible name.

pub(crate) const UNDO_ACTION_LABEL_TABLE: &[(&str, &str, &str)] = &[
    // Layer creation and import.
    ("add_solid_layer", "平面レイヤーを追加", "Add Solid Layer"),
    ("add_text_layer", "テキストレイヤーを追加", "Add Text Layer"),
    ("add_shape_layer", "長方形レイヤーを追加", "Add Rectangle Layer"),
    ("add_ellipse_layer", "楕円レイヤーを追加", "Add Ellipse Layer"),
    ("add_star_layer", "星形レイヤーを追加", "Add Star Layer"),
    ("add_polygon_layer", "多角形レイヤーを追加", "Add Polygon Layer"),
    ("add_particle_layer", "パーティクルレイヤーを追加", "Add Particle Layer"),
    ("add_adjustment_layer", "調整レイヤーを追加", "Add Adjustment Layer"),
    ("add_null_layer", "ヌルレイヤーを追加", "Add Null Layer"),
    ("add_scene_camera", "カメラを追加", "Add Camera"),
    ("add_scene_light", "ライトを追加", "Add Light"),
    ("add_timeline_marker", "マーカーを追加", "Add Marker"),
    ("add_layer_marker", "レイヤーマーカーを追加", "Add Layer Marker"),
    ("add_keyframe", "キーフレームを追加", "Add Keyframe"),
    ("add_rect_mask", "矩形マスクを追加", "Add Rectangle Mask"),
    ("add_ellipse_mask", "楕円マスクを追加", "Add Ellipse Mask"),
    ("add_motion_tracker", "モーショントラッカーを追加", "Add Motion Tracker"),
    ("add_tracked_3d_camera", "3Dカメラを追加", "Add 3D Camera"),
    ("add_3d_studio_rig", "3Dスタジオリグを追加", "Add 3D Studio Rig"),
    ("add_3d_extruded_shape", "3D押し出しシェイプを追加", "Add 3D Extruded Shape"),
    ("add_saber_beam_layer", "セイバービームを追加", "Add Saber Beam"),
    ("add_corner_pin", "コーナーピンを追加", "Add Corner Pin"),
    ("import_image_layer", "画像を読み込み", "Import Image"),
    ("import_image_sequence_layer", "連番画像を読み込み", "Import Image Sequence"),
    ("import_video_layer", "動画を読み込み", "Import Video"),
    ("import_audio_layer", "音声を読み込み", "Import Audio"),
    ("import_model_layer", "3Dモデルを読み込み", "Import 3D Model"),
    ("import_subtitles", "字幕を読み込み", "Import Subtitles"),
    // Layer structure and switches.
    ("move_layer_up", "レイヤーを上へ移動", "Move Layer Up"),
    ("move_layer_down", "レイヤーを下へ移動", "Move Layer Down"),
    ("move_layer_to_start", "レイヤーを最前面へ移動", "Move Layer to Top"),
    ("move_layer_to_end", "レイヤーを最背面へ移動", "Move Layer to Bottom"),
    ("move_timeline_layer_up", "レイヤー順を変更", "Reordered Layers"),
    ("move_timeline_layer_down", "レイヤー順を変更", "Reordered Layers"),
    ("toggle_layer_visibility", "レイヤーの表示を切り替え", "Toggle Layer Visibility"),
    ("toggle_layer_lock", "レイヤーのロックを切り替え", "Toggle Layer Lock"),
    ("toggle_layer_solo", "ソロを切り替え", "Toggle Layer Solo"),
    ("toggle_layer_motion_blur", "モーションブラーを切り替え", "Toggle Layer Motion Blur"),
    ("toggle_layer_effects", "レイヤーFXを切り替え", "Toggle Layer Effects"),
    ("toggle_layer_proxy", "プロキシを切り替え", "Toggle Layer Proxy"),
    ("toggle_layer_style", "レイヤースタイルを切り替え", "Toggle Layer Style"),
    ("toggle_shy_layer", "シュイレイヤーを切り替え", "Toggle Shy Layer"),
    ("toggle_shy_visibility", "シュイ表示を切り替え", "Toggle Shy Visibility"),
    ("toggle_guide_layer", "ガイドレイヤーを切り替え", "Toggle Guide Layer"),
    ("toggle_motion_path_visible", "モーションパス表示を切り替え", "Toggle Motion Path Visibility"),
    ("toggle_preserve_transparency", "透明部分の保持を切り替え", "Toggle Preserve Transparency"),
    ("cycle_layer_blend_mode", "描画モードを変更", "Change Blend Mode"),
    ("select_layer_blend_mode", "描画モードを変更", "Change Blend Mode"),
    ("cycle_layer_label_color", "ラベル色を変更", "Change Label Color"),
    ("select_layer_label_color", "ラベル色を変更", "Change Label Color"),
    ("cycle_layer_proxy_resolution", "プロキシ解像度を変更", "Change Proxy Resolution"),
    ("select_layer_proxy_resolution", "プロキシ解像度を変更", "Change Proxy Resolution"),
    ("cycle_layer_track_matte", "トラックマットを変更", "Change Track Matte"),
    ("select_layer_track_matte", "トラックマットを変更", "Change Track Matte"),
    ("select_track_matte_source", "トラックマットを設定", "Set Track Matte"),
    ("clear_track_matte_source", "トラックマットを解除", "Clear Track Matte"),
    ("parent_selected_layer", "親レイヤーを設定", "Set Layer Parent"),
    ("set_layer_parent", "親レイヤーを設定", "Set Layer Parent"),
    ("unparent_selected_layer", "親レイヤーを解除", "Unparent Layer"),
    ("split_selected_layer_at_playhead", "レイヤーを分割", "Split Layer"),
    ("precompose_selected_layers", "プリコンポーズ", "Pre-comp"),
    ("mograph_clone_selected_layer", "クローンを作成", "Create Cloner"),
    ("align_scene_left", "左揃え", "Align Left"),
    ("align_scene_right", "右揃え", "Align Right"),
    ("align_scene_top", "上揃え", "Align Top"),
    ("align_scene_bottom", "下揃え", "Align Bottom"),
    ("align_scene_horizontal_center", "左右中央揃え", "Align Horizontal Center"),
    ("align_scene_vertical_center", "上下中央揃え", "Align Vertical Center"),
    ("distribute_scene_horizontal", "左右に等間隔配置", "Distribute Horizontally"),
    ("distribute_scene_vertical", "上下に等間隔配置", "Distribute Vertically"),
    ("apply_animation_preset", "アニメーションプリセットを適用", "Apply Animation Preset"),
    ("apply_wiggle_keyframes", "ウィグルキーを追加", "Apply Wiggle Keyframes"),
    ("variation_cycle", "変奏", "Variation"),
    ("variation_reset", "変奏をリセット", "Reset Variation"),
    ("look_cycle", "ルック", "Look"),
    ("look_reset", "ルックをリセット", "Reset Look"),
    ("auto_levels_current_frame", "自動露光", "Auto Levels"),
    ("shot_preset_neon", "ショットプリセット · ネオン東京", "Shot Preset · Neon Tokyo"),
    ("shot_preset_embers", "ショットプリセット · 黄金の火の粉", "Shot Preset · Golden Embers"),
    ("shot_preset_noir", "ショットプリセット · 鋼のノワール", "Shot Preset · Steel Noir"),
    ("fill_selected_image_to_composition", "画像をコンポに合わせる", "Fit Image to Composition"),
    ("fit_selected_image_to_composition", "画像をコンポに合わせる", "Fit Image to Composition"),
    // Layer properties.
    ("position_x_changed", "位置を変更", "Change Position"),
    ("position_y_changed", "位置を変更", "Change Position"),
    ("position_3d_x_changed", "位置を変更", "Change Position"),
    ("position_3d_y_changed", "位置を変更", "Change Position"),
    ("position_3d_z_changed", "位置を変更", "Change Position"),
    ("anchor_x_changed", "アンカーポイントを変更", "Change Anchor Point"),
    ("anchor_y_changed", "アンカーポイントを変更", "Change Anchor Point"),
    ("scale_x_changed", "スケールを変更", "Change Scale"),
    ("scale_y_changed", "スケールを変更", "Change Scale"),
    ("scale_3d_x_changed", "スケールを変更", "Change Scale"),
    ("scale_3d_y_changed", "スケールを変更", "Change Scale"),
    ("scale_3d_z_changed", "スケールを変更", "Change Scale"),
    ("rotation_changed", "回転を変更", "Change Rotation"),
    ("rotation_3d_x_changed", "回転を変更", "Change Rotation"),
    ("rotation_3d_y_changed", "回転を変更", "Change Rotation"),
    ("rotation_3d_z_changed", "回転を変更", "Change Rotation"),
    ("opacity_changed", "不透明度を変更", "Change Opacity"),
    ("auto_orient_point_x_changed", "自動向きを変更", "Change Auto-Orientation"),
    ("auto_orient_point_y_changed", "自動向きを変更", "Change Auto-Orientation"),
    ("cycle_auto_orient", "自動向きを変更", "Change Auto-Orientation"),
    ("select_auto_orient", "自動向きを変更", "Change Auto-Orientation"),
    ("layer_in_frame_changed", "レイヤー範囲を変更", "Change Layer Range"),
    ("layer_out_frame_changed", "レイヤー範囲を変更", "Change Layer Range"),
    ("layer_in_to_playhead", "レイヤー開始点を設定", "Set Layer In Point"),
    ("layer_out_to_playhead", "レイヤー終了点を設定", "Set Layer Out Point"),
    ("set_selected_layer_in_to_playhead", "レイヤー開始点を設定", "Set Layer In Point"),
    ("set_selected_layer_out_to_playhead", "レイヤー終了点を設定", "Set Layer Out Point"),
    ("layer_style_parameter_changed", "レイヤースタイルを変更", "Change Layer Style"),
    ("layer_style_parameter_slider_changed", "レイヤースタイルを変更", "Change Layer Style"),
    ("cycle_constraint_horizontal", "制約を変更", "Change Constraint"),
    ("cycle_constraint_vertical", "制約を変更", "Change Constraint"),
    ("select_constraint_horizontal", "制約を変更", "Change Constraint"),
    ("select_constraint_vertical", "制約を変更", "Change Constraint"),
    ("toggle_align_to_composition", "整列設定を切り替え", "Toggle Align to Composition"),
    // Text.
    ("text_content_changed", "テキストを編集", "Edit Text"),
    ("text_font_family_changed", "フォントを変更", "Change Font"),
    ("text_font_family_select", "フォントを変更", "Change Font"),
    ("text_font_size_changed", "フォントサイズを変更", "Change Font Size"),
    ("text_color_changed", "テキストの色を変更", "Change Text Color"),
    ("text_stroke_color_changed", "テキストの縁取り色を変更", "Change Text Stroke Color"),
    ("text_stroke_width_changed", "テキストの縁取り幅を変更", "Change Text Stroke Width"),
    ("text_tracking_changed", "字間を変更", "Change Tracking"),
    ("text_leading_changed", "行間を変更", "Change Leading"),
    ("text_box_width_changed", "テキストボックス幅を変更", "Change Text Box Width"),
    ("text_box_height_changed", "テキストボックス高さを変更", "Change Text Box Height"),
    ("text_align_left", "テキストを左揃え", "Align Text Left"),
    ("text_align_center", "テキストを中央揃え", "Align Text Center"),
    ("text_align_right", "テキストを右揃え", "Align Text Right"),
    ("toggle_text_on_path", "パス上のテキストを切り替え", "Toggle Text on Path"),
    ("toggle_text_vertical", "縦書きを切り替え", "Toggle Vertical Text"),
    ("toggle_text_all_caps", "すべて大文字を切り替え", "Toggle All Caps"),
    ("toggle_text_small_caps", "スモールキャップを切り替え", "Toggle Small Caps"),
    ("toggle_text_faux_bold", "疑似ボールドを切り替え", "Toggle Faux Bold"),
    ("toggle_text_faux_italic", "疑似イタリックを切り替え", "Toggle Faux Italic"),
    ("toggle_text_animator", "テキストアニメーターを切り替え", "Toggle Text Animator"),
    ("toggle_text_animator_random_order", "アニメーターの順序を切り替え", "Toggle Text Animator Order"),
    ("cycle_text_animator_shape", "アニメーター形状を変更", "Change Text Animator Shape"),
    ("select_text_animator_shape", "アニメーター形状を変更", "Change Text Animator Shape"),
    ("text_animator_parameter_changed", "テキストアニメーターを変更", "Edit Text Animator Parameter"),
    ("text_animator_parameter_slider_changed", "テキストアニメーターを変更", "Edit Text Animator Parameter"),
    ("text_animator_expression_changed", "テキストアニメーターの式を変更", "Edit Text Animator Expression"),
    // Shapes and solids.
    ("shape_color_changed", "シェイプの色を変更", "Change Shape Color"),
    ("shape_stroke_color_changed", "シェイプの縁取り色を変更", "Change Shape Stroke Color"),
    ("shape_stroke_width_changed", "シェイプの縁取り幅を変更", "Change Shape Stroke Width"),
    ("shape_width_changed", "シェイプの幅を変更", "Change Shape Width"),
    ("shape_height_changed", "シェイプの高さを変更", "Change Shape Height"),
    ("shape_corner_radius_changed", "角丸を変更", "Change Corner Radius"),
    ("shape_points_changed", "頂点数を変更", "Change Point Count"),
    ("shape_sides_changed", "辺の数を変更", "Change Side Count"),
    ("shape_radius_changed", "半径を変更", "Change Radius"),
    ("shape_inner_radius_changed", "内側半径を変更", "Change Inner Radius"),
    ("shape_outer_radius_changed", "外側半径を変更", "Change Outer Radius"),
    ("shape_extrusion_depth_changed", "押し出しの深さを変更", "Change Extrusion Depth"),
    ("shape_bevel_depth_changed", "ベベルを変更", "Change Bevel Depth"),
    ("shape_trim_start_changed", "パスのトリム開始を変更", "Change Trim Path Start"),
    ("shape_trim_end_changed", "パスのトリム終了を変更", "Change Trim Path End"),
    ("shape_trim_offset_changed", "パスのトリムオフセットを変更", "Change Trim Path Offset"),
    ("shape_gradient_start_color_changed", "グラデーション色を変更", "Change Gradient Color"),
    ("shape_gradient_end_color_changed", "グラデーション色を変更", "Change Gradient Color"),
    ("shape_gradient_angle_changed", "グラデーション角度を変更", "Change Gradient Angle"),
    ("shape_gradient_radius_changed", "グラデーション半径を変更", "Change Gradient Radius"),
    ("shape_repeater_copies_changed", "リピーターのコピー数を変更", "Change Repeater Copies"),
    ("shape_repeater_rotation_changed", "リピーターの回転を変更", "Change Repeater Rotation"),
    ("shape_repeater_scale_x_changed", "リピーターのスケールを変更", "Change Repeater Scale"),
    ("shape_repeater_scale_y_changed", "リピーターのスケールを変更", "Change Repeater Scale"),
    ("shape_repeater_x_changed", "リピーターの位置を変更", "Change Repeater Position"),
    ("shape_repeater_y_changed", "リピーターの位置を変更", "Change Repeater Position"),
    ("shape_repeater_start_opacity_changed", "リピーターの不透明度を変更", "Change Repeater Opacity"),
    ("shape_repeater_end_opacity_changed", "リピーターの不透明度を変更", "Change Repeater Opacity"),
    ("cycle_shape_fill_type", "塗りを変更", "Change Shape Fill"),
    ("select_shape_fill_type", "塗りを変更", "Change Shape Fill"),
    ("toggle_shape_repeater", "リピーターを切り替え", "Toggle Repeater"),
    ("toggle_shape_repeater_composite", "リピーターの合成を切り替え", "Toggle Repeater Composite"),
    ("toggle_shape_trim_paths", "パスのトリムを切り替え", "Toggle Trim Paths"),
    ("solid_color_changed", "平面の色を変更", "Change Solid Color"),
    // Masks and roto.
    ("mask_name_changed", "マスク名を変更", "Rename Mask"),
    ("mask_feather_changed", "マスクのぼかしを変更", "Change Mask Feather"),
    ("mask_opacity_changed", "マスクの不透明度を変更", "Change Mask Opacity"),
    ("mask_expansion_changed", "マスクの拡張を変更", "Change Mask Expansion"),
    ("mask_auto_trace_threshold_changed", "マスク自動トレースのしきい値を変更", "Change Auto-Trace Threshold"),
    ("remove_mask", "マスクを削除", "Delete Mask"),
    ("toggle_mask_enabled", "マスクを切り替え", "Toggle Mask"),
    ("toggle_mask_inverted", "マスク反転を切り替え", "Invert Mask"),
    ("cycle_mask_mode", "マスクモードを変更", "Change Mask Mode"),
    ("select_mask_mode", "マスクモードを変更", "Change Mask Mode"),
    ("select_mask_caf_mode", "マスクの塗り方式を変更", "Change Mask Fill Mode"),
    ("auto_trace_mask", "マスクを自動トレース", "Auto-Trace Mask"),
    ("content_aware_fill_mask", "マスクを内容認識で塗りつぶし", "Content-Aware Fill Mask"),
    ("roto_clear", "ロトをクリア", "Clear Roto"),
    ("roto_cancel", "ロトをキャンセル", "Cancel Roto"),
    ("roto_propagate", "ロトを伝播", "Propagate Roto"),
    ("roto_mode_foreground", "ロトの前景モード", "Roto Foreground Mode"),
    ("roto_mode_background", "ロトの背景モード", "Roto Background Mode"),
    ("roto_brush_radius_changed", "ロトブラシのサイズを変更", "Change Roto Brush Size"),
    ("roto_feather_radius_changed", "ロトブラシのぼかしを変更", "Change Roto Feather"),
    // Effects.
    ("effect_parameter_changed", "FX パラメータ", "FX Parameter"),
    ("effect_parameter_slider_changed", "FX パラメータ", "FX Parameter"),
    ("effect_color_parameter_changed", "FX パラメータ", "FX Parameter"),
    ("effect_color_changed", "FX カラー", "FX Color"),
    ("effect_name_changed", "エフェクト名を変更", "Rename Effect"),
    ("effect_parameter_reset", "FX パラメータをリセット", "Reset Effect Parameter"),
    ("effect_reset_defaults", "FX を既定値にリセット", "Reset Effect"),
    ("remove_effect", "FX を削除", "Remove Effect"),
    ("duplicate_selected_effect", "FX を複製", "Duplicate Effect"),
    ("paste_effect_to_layer", "FX を貼り付け", "Paste Effect"),
    ("copy_selected_effect", "FX をコピー", "Copy Effect"),
    ("toggle_effect", "FX 切り替え", "FX Toggle"),
    ("move_effect_up", "エフェクト順を変更", "Reorder Effects"),
    ("move_effect_down", "エフェクト順を変更", "Reorder Effects"),
    ("effect_row_dropped", "エフェクト順を変更", "Reorder Effects"),
    // Keyframes, markers, time and graph.
    ("graph_add_keyframe", "キーフレームを追加", "Add Keyframe"),
    ("graph_remove_keyframe", "キーフレームを削除", "Delete Keyframes"),
    ("graph_smooth_keyframes", "キーフレームをスムーズ", "Smooth Keyframes"),
    ("graph_wiggle_keyframes", "ウィグルキーを追加", "Apply Wiggle Keyframes"),
    ("cycle_timeline_marker_color", "マーカー色を変更", "Change Marker Color"),
    ("cycle_layer_marker_color", "レイヤーマーカー色を変更", "Change Layer Marker Color"),
    ("timeline_marker_label_changed", "マーカーを編集", "Edit Marker"),
    ("timeline_marker_frame_changed", "マーカーを編集", "Edit Marker"),
    ("layer_marker_label_changed", "レイヤーマーカーを編集", "Edit Layer Marker"),
    ("layer_marker_frame_changed", "レイヤーマーカーを編集", "Edit Layer Marker"),
    ("remove_timeline_marker", "マーカーを削除", "Delete Marker"),
    ("remove_layer_marker", "レイヤーマーカーを削除", "Delete Layer Marker"),
    ("work_area_start_frame_changed", "作業領域を変更", "Change Work Area"),
    ("work_area_end_frame_changed", "作業領域を変更", "Change Work Area"),
    ("set_playback_range_start", "再生範囲を設定", "Set Playback Range"),
    ("set_playback_range_end", "再生範囲を設定", "Set Playback Range"),
    ("clear_playback_range", "再生範囲をクリア", "Clear Playback Range"),
    ("time_remap_value_changed", "タイムリマップを変更", "Edit Time Remap"),
    // Composition and project-level edits.
    ("composition_add", "コンポジションを追加", "Add Composition"),
    ("composition_duplicate", "コンポジションを複製", "Duplicate Composition"),
    ("composition_remove", "コンポジションを削除", "Delete Composition"),
    ("composition_name_changed", "コンポ名を変更", "Rename Composition"),
    ("video_speed_changed", "ビデオ速度を変更", "Change Video Speed"),
    ("video_posterize_fps_changed", "ポスタライズのフレームレートを変更", "Change Posterize Frame Rate"),
    ("cycle_video_export_codec", "書き出しコーデックを変更", "Change Export Codec"),
    ("select_video_export_codec", "書き出しコーデックを変更", "Change Export Codec"),
    ("remove_project_asset", "素材を削除", "Remove Project Asset"),
    ("rename_project_asset", "素材名を変更", "Rename Project Asset"),
    ("move_selected_project_asset_here", "素材を移動", "Move Project Asset"),
    ("create_project_asset_folder", "素材フォルダを作成", "Create Asset Folder"),
    ("relink_project_asset", "素材を再リンク", "Relink Project Asset"),
    ("place_project_asset", "素材を配置", "Place Project Asset"),
    ("place_project_asset_fill", "素材を配置", "Place Project Asset"),
    ("place_project_asset_fit", "素材を配置", "Place Project Asset"),
    ("bake_cleanplate_layer", "クリーンプレートをベイク", "Bake Clean Plate"),
    ("apply_matte_choker", "マットチョーカーを適用", "Apply Matte Choker"),
    ("apply_motion_track_stabilize", "手ぶれ補正を適用", "Apply Motion Track Stabilize"),
    ("apply_motion_track_to_target", "モーショントラックを適用", "Apply Motion Track to Target"),
    ("apply_planar_track_corner_pin", "平面トラックを適用", "Apply Planar Track"),
    ("analyze_motion_track_forward", "モーショントラックを解析", "Analyze Motion Track"),
    ("create_shapes_from_text", "テキストからシェイプを作成", "Create Shapes from Text"),
    ("audio_to_keyframes", "音声をキーフレーム化", "Convert Audio to Keyframes"),
    ("audio_track_volume_changed", "音声の音量を変更", "Change Audio Volume"),
    ("audio_track_volume_keyframe", "音声の音量をキーフレーム化", "Keyframe Audio Volume"),
    ("audio_volume_changed", "音声の音量を変更", "Change Audio Volume"),
    ("toggle_audio_mute", "音声ミュートを切り替え", "Toggle Audio Mute"),
    ("toggle_precomp_collapse_transforms", "プリコンポのトランスフォームを切り替え", "Toggle Precomp Transform Collapse"),
];

/// Concise labels introduced by the action table that are not already covered
/// by the other gloss tables. Duplicate keys are rejected by
/// `rust_i18n::tests::gloss_tables_have_no_duplicate_keys`.
pub(crate) const UNDO_ACTION_GLOSS_TABLE: &[(&str, &str)] = &[
    ("ペンの線を追加", "Add Pen Line"),
    ("ベジェシェイプを追加", "Add Bezier Shape"),
    ("3Dカメラを追加", "Add 3D Camera"),
    ("3Dスタジオリグを追加", "Add 3D Studio Rig"),
    ("3Dモデルを読み込み", "Import 3D Model"),
    ("3D押し出しシェイプを追加", "Add 3D Extruded Shape"),
    ("すべて大文字を切り替え", "Toggle All Caps"),
    ("アニメーションプリセットを適用", "Apply Animation Preset"),
    ("アニメーターの順序を切り替え", "Toggle Text Animator Order"),
    ("アニメーター形状を変更", "Change Text Animator Shape"),
    ("アンカーポイントを変更", "Change Anchor Point"),
    ("ウィグルキーを追加", "Apply Wiggle Keyframes"),
    ("カメラを変更", "Change Camera"),
    ("カメラを追加", "Add Camera"),
    ("ガイドレイヤーを切り替え", "Toggle Guide Layer"),
    ("キーフレームをスムーズ", "Smooth Keyframes"),
    ("キーフレームを追加", "Add Keyframe"),
    ("クリーンプレートをベイク", "Bake Clean Plate"),
    ("クローンを作成", "Create Cloner"),
    ("グラデーション半径を変更", "Change Gradient Radius"),
    ("グラデーション色を変更", "Change Gradient Color"),
    ("グラデーション角度を変更", "Change Gradient Angle"),
    ("コンポジションを削除", "Delete Composition"),
    ("コンポジションを複製", "Duplicate Composition"),
    ("コンポジションを追加", "Add Composition"),
    ("コンポ名を変更", "Rename Composition"),
    ("コンポ設定を切り替え", "Toggle Composition Setting"),
    ("コンポ設定を変更", "Change Composition Settings"),
    ("コーナーピンを追加", "Add Corner Pin"),
    ("シェイプにキーフレーム", "Keyframe Shape"),
    ("シェイプの幅を変更", "Change Shape Width"),
    ("シェイプの縁取り幅を変更", "Change Shape Stroke Width"),
    ("シェイプの縁取り色を変更", "Change Shape Stroke Color"),
    ("シェイプの色を変更", "Change Shape Color"),
    ("シェイプの高さを変更", "Change Shape Height"),
    ("シュイレイヤーを切り替え", "Toggle Shy Layer"),
    ("シュイ表示を切り替え", "Toggle Shy Visibility"),
    ("スケールを変更", "Change Scale"),
    ("スモールキャップを切り替え", "Toggle Small Caps"),
    ("セイバービームを追加", "Add Saber Beam"),
    ("ソロを切り替え", "Toggle Layer Solo"),
    ("テキストからシェイプを作成", "Create Shapes from Text"),
    ("テキストの縁取り幅を変更", "Change Text Stroke Width"),
    ("テキストの縁取り色を変更", "Change Text Stroke Color"),
    ("テキストの色を変更", "Change Text Color"),
    ("テキストを中央揃え", "Align Text Center"),
    ("テキストを右揃え", "Align Text Right"),
    ("テキストを左揃え", "Align Text Left"),
    ("テキストアニメーターの式を変更", "Edit Text Animator Expression"),
    ("テキストアニメーターを変更", "Edit Text Animator Parameter"),
    ("自動キーフレームを有効にしました", "Auto-Keyframe enabled"),
    ("自動キーフレームを無効にしました", "Auto-Keyframe disabled"),
    ("テキストアニメーターを切り替え", "Toggle Text Animator"),
    ("テキストボックス幅を変更", "Change Text Box Width"),
    ("テキストボックス高さを変更", "Change Text Box Height"),
    ("テキストレイヤーを追加", "Add Text Layer"),
    ("トラックマットを変更", "Change Track Matte"),
    ("トラックマットを解除", "Clear Track Matte"),
    ("トラックマットを設定", "Set Track Matte"),
    ("ヌルレイヤーを追加", "Add Null Layer"),
    ("ノードグラフを編集", "Edit Node Graph"),
    ("パスのトリムを切り替え", "Toggle Trim Paths"),
    ("パスのトリムオフセットを変更", "Change Trim Path Offset"),
    ("パスのトリム終了を変更", "Change Trim Path End"),
    ("パスのトリム開始を変更", "Change Trim Path Start"),
    ("パス上のテキストを切り替え", "Toggle Text on Path"),
    ("パーティクルを変更", "Change Particle Settings"),
    ("パーティクルレイヤーを追加", "Add Particle Layer"),
    ("ビデオ設定を切り替え", "Toggle Video Setting"),
    ("ビデオ速度を変更", "Change Video Speed"),
    ("フォントを変更", "Change Font"),
    ("フォントサイズを変更", "Change Font Size"),
    ("プリコンポのトランスフォームを切り替え", "Toggle Precomp Transform Collapse"),
    ("プロキシを切り替え", "Toggle Layer Proxy"),
    ("プロキシ解像度を変更", "Change Proxy Resolution"),
    ("ベベルを変更", "Change Bevel Depth"),
    ("ポスタライズのフレームレートを変更", "Change Posterize Frame Rate"),
    ("マスクにキーフレーム", "Keyframe Mask"),
    ("マスクのぼかしを変更", "Change Mask Feather"),
    ("マスクの不透明度を変更", "Change Mask Opacity"),
    ("マスクの塗り方式を変更", "Change Mask Fill Mode"),
    ("マスクの拡張を変更", "Change Mask Expansion"),
    ("マスクを内容認識で塗りつぶし", "Content-Aware Fill Mask"),
    ("マスクを切り替え", "Toggle Mask"),
    ("マスクを削除", "Delete Mask"),
    ("マスクを自動トレース", "Auto-Trace Mask"),
    ("マスクモードを変更", "Change Mask Mode"),
    ("マスク反転を切り替え", "Invert Mask"),
    ("マスク自動トレースのしきい値を変更", "Change Auto-Trace Threshold"),
    ("マットチョーカーを適用", "Apply Matte Choker"),
    ("マテリアルを切り替え", "Toggle Material Option"),
    ("マテリアルを変更", "Change Material"),
    ("マーカーを削除", "Delete Marker"),
    ("マーカーを編集", "Edit Marker"),
    ("マーカーを追加", "Add Marker"),
    ("モーショントラッカーを追加", "Add Motion Tracker"),
    ("モーショントラックを解析", "Analyze Motion Track"),
    ("モーショントラックを適用", "Apply Motion Track to Target"),
    ("モーションパス表示を切り替え", "Toggle Motion Path Visibility"),
    ("モーションブラーを切り替え", "Toggle Layer Motion Blur"),
    ("ライトを変更", "Change Light"),
    ("ライトを追加", "Add Light"),
    ("ラベル色を変更", "Change Label Color"),
    ("リピーターのコピー数を変更", "Change Repeater Copies"),
    ("リピーターのスケールを変更", "Change Repeater Scale"),
    ("リピーターの不透明度を変更", "Change Repeater Opacity"),
    ("リピーターの位置を変更", "Change Repeater Position"),
    ("リピーターの合成を切り替え", "Toggle Repeater Composite"),
    ("リピーターの回転を変更", "Change Repeater Rotation"),
    ("リピーターを切り替え", "Toggle Repeater"),
    ("レイヤーFXを切り替え", "Toggle Layer Effects"),
    ("レイヤーのロックを切り替え", "Toggle Layer Lock"),
    ("レイヤーの表示を切り替え", "Toggle Layer Visibility"),
    ("レイヤーを上へ移動", "Move Layer Up"),
    ("レイヤーを下へ移動", "Move Layer Down"),
    ("レイヤーを分割", "Split Layer"),
    ("レイヤーを最前面へ移動", "Move Layer to Top"),
    ("レイヤーを最背面へ移動", "Move Layer to Bottom"),
    ("レイヤースタイルを切り替え", "Toggle Layer Style"),
    ("レイヤースタイルを変更", "Change Layer Style"),
    ("レイヤーマーカーを削除", "Delete Layer Marker"),
    ("レイヤーマーカーを編集", "Edit Layer Marker"),
    ("レイヤーマーカーを追加", "Add Layer Marker"),
    ("レイヤー範囲を変更", "Change Layer Range"),
    ("ロトの前景モード", "Roto Foreground Mode"),
    ("ロトの背景モード", "Roto Background Mode"),
    ("ロトをキャンセル", "Cancel Roto"),
    ("ロトをクリア", "Clear Roto"),
    ("ロトを伝播", "Propagate Roto"),
    ("ロトブラシのぼかしを変更", "Change Roto Feather"),
    ("ロトブラシのサイズを変更", "Change Roto Brush Size"),
    ("上下に等間隔配置", "Distribute Vertically"),
    ("上下中央揃え", "Align Vertical Center"),
    ("上揃え", "Align Top"),
    ("下揃え", "Align Bottom"),
    ("不透明度を変更", "Change Opacity"),
    ("位置を変更", "Change Position"),
    ("作業領域を変更", "Change Work Area"),
    ("内側半径を変更", "Change Inner Radius"),
    ("再生範囲をクリア", "Clear Playback Range"),
    ("再生範囲を設定", "Set Playback Range"),
    ("制約を変更", "Change Constraint"),
    ("動画を読み込み", "Import Video"),
    ("半径を変更", "Change Radius"),
    ("右揃え", "Align Right"),
    ("回転を変更", "Change Rotation"),
    ("塗りを変更", "Change Shape Fill"),
    ("外側半径を変更", "Change Outer Radius"),
    ("多角形レイヤーを追加", "Add Polygon Layer"),
    ("字幕を読み込み", "Import Subtitles"),
    ("字間を変更", "Change Tracking"),
    ("左右に等間隔配置", "Distribute Horizontally"),
    ("左右中央揃え", "Align Horizontal Center"),
    ("左揃え", "Align Left"),
    ("平面の色を変更", "Change Solid Color"),
    ("平面トラックを適用", "Apply Planar Track"),
    ("平面レイヤーを追加", "Add Solid Layer"),
    ("手ぶれ補正を適用", "Apply Motion Track Stabilize"),
    ("押し出しの深さを変更", "Change Extrusion Depth"),
    ("描画モードを変更", "Change Blend Mode"),
    ("整列設定を切り替え", "Toggle Align to Composition"),
    ("星形レイヤーを追加", "Add Star Layer"),
    ("書き出しコーデックを変更", "Change Export Codec"),
    ("楕円マスクを追加", "Add Ellipse Mask"),
    ("楕円レイヤーを追加", "Add Ellipse Layer"),
    ("画像をコンポに合わせる", "Fit Image to Composition"),
    ("画像を読み込み", "Import Image"),
    ("疑似イタリックを切り替え", "Toggle Faux Italic"),
    ("疑似ボールドを切り替え", "Toggle Faux Bold"),
    ("矩形マスクを追加", "Add Rectangle Mask"),
    ("素材を再リンク", "Relink Project Asset"),
    ("素材を削除", "Remove Project Asset"),
    ("素材を移動", "Move Project Asset"),
    ("素材を配置", "Place Project Asset"),
    ("素材フォルダを作成", "Create Asset Folder"),
    ("素材名を変更", "Rename Project Asset"),
    ("縦書きを切り替え", "Toggle Vertical Text"),
    ("自動向きを変更", "Change Auto-Orientation"),
    ("行間を変更", "Change Leading"),
    ("補間を変更", "Change Interpolation"),
    ("親レイヤーを解除", "Unparent Layer"),
    ("親レイヤーを設定", "Set Layer Parent"),
    ("角丸を変更", "Change Corner Radius"),
    ("設定を切り替え", "Toggle Option"),
    ("調整レイヤーを追加", "Add Adjustment Layer"),
    ("辺の数を変更", "Change Side Count"),
    ("透明部分の保持を切り替え", "Toggle Preserve Transparency"),
    ("連番画像を読み込み", "Import Image Sequence"),
    ("長方形レイヤーを追加", "Add Rectangle Layer"),
    ("音声の音量をキーフレーム化", "Keyframe Audio Volume"),
    ("音声の音量を変更", "Change Audio Volume"),
    ("音声をキーフレーム化", "Convert Audio to Keyframes"),
    ("音声を変更", "Change Audio"),
    ("音声を読み込み", "Import Audio"),
    ("音声ミュートを切り替え", "Toggle Audio Mute"),
    ("頂点数を変更", "Change Point Count"),
];

/// Return the Japanese history label for `action_name`, if the action is a
/// known project edit.
pub(crate) fn undo_action_label(action_name: &str) -> Option<&'static str> {
    if let Some((_, ja, _)) = UNDO_ACTION_LABEL_TABLE
        .iter()
        .find(|(action, _, _)| *action == action_name)
    {
        return Some(ja);
    }
    if action_name.starts_with("add_") {
        return Some("FX を追加");
    }
    if action_name.starts_with("keyframe_") {
        return Some("キーフレームを追加");
    }
    if action_name.starts_with("emitter_") {
        return Some("パーティクルを変更");
    }
    if action_name.starts_with("material_") {
        return Some("マテリアルを変更");
    }
    if action_name.starts_with("selected_camera_") {
        return Some("カメラを変更");
    }
    if action_name.starts_with("selected_light_") {
        return Some("ライトを変更");
    }
    if action_name.starts_with("audio_") {
        return Some("音声を変更");
    }
    if action_name.starts_with("node_graph_") {
        return Some("ノードグラフを編集");
    }
    if action_name.starts_with("shape_") && action_name.ends_with("_keyframe") {
        return Some("シェイプにキーフレーム");
    }
    if action_name.starts_with("mask_") && action_name.ends_with("_keyframe") {
        return Some("マスクにキーフレーム");
    }
    if action_name.starts_with("composition_") && action_name.ends_with("_changed") {
        return Some("コンポ設定を変更");
    }
    if action_name.starts_with("toggle_composition_") {
        return Some("コンポ設定を切り替え");
    }
    if action_name.starts_with("toggle_material_") {
        return Some("マテリアルを切り替え");
    }
    if action_name.starts_with("toggle_selected_") {
        return Some("設定を切り替え");
    }
    if action_name.starts_with("toggle_video_") {
        return Some("ビデオ設定を切り替え");
    }
    if action_name.starts_with("time_remap_") {
        return Some("タイムリマップを変更");
    }
    if action_name.starts_with("graph_set_") || action_name == "graph_cycle_interpolation" {
        return Some("補間を変更");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mapped_action_is_declared_and_unique() {
        let declared = include_str!("../../ui/ame/state/actions.ame");
        let mut seen = std::collections::HashSet::new();
        for (action, ja, _) in UNDO_ACTION_LABEL_TABLE {
            assert!(seen.insert(*action), "duplicate action mapping: {action}");
            assert!(
                declared.contains(&format!("action {action};")),
                "mapped action is not declared in actions.ame: {action}"
            );
            assert!(!ja.is_empty(), "empty label for {action}");
        }
    }

    #[test]
    fn every_label_translates_to_english() {
        let _guard = crate::ame_studio_rust_i18n::locale_lock();
        crate::ame_studio_rust_i18n::set_active_locale("en");
        for (action, ja, en) in UNDO_ACTION_LABEL_TABLE {
            assert_eq!(
                crate::ame_studio_rust_i18n::tr(ja),
                *en,
                "label for {action} does not match gloss: {ja}"
            );
        }
        crate::ame_studio_rust_i18n::set_active_locale("");
    }
}
