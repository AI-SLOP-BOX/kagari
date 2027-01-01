#!/usr/bin/env python3
import concurrent.futures
import json
import os
import subprocess
import sys
import time
import tempfile

AMEC = os.environ.get("AMEC_BIN", "/home/aislopbox/work/ameui/target/debug/amec")
STUDIO = sys.argv[1] if len(sys.argv) > 1 else "/home/aislopbox/kagari-linux-check/src/ui/ame/kagari_studio.ame"

_SCENE_LAYER_BASE = {
    "id": "l1", "name": "メインタイトル・ネオン発光テキスト (縦書き)",
    "label": "Red", "indent": "", "selected": True, "align_selected": True,
    "has_children": False, "collapsed": False, "visible": True, "locked": False,
    "solo": False, "motion_blur": True, "has_audio": False, "audio_muted": False,
    "blend_mode": "Screen", "track_matte": "AlphaMatte",
}
SCENE_LAYERS_SAMPLE = json.dumps([
    {**_SCENE_LAYER_BASE, "kind": "テキスト", "kind_label": "テキスト"},
], ensure_ascii=False)
SCENE_LAYERS_EN_SAMPLE = json.dumps([
    {**_SCENE_LAYER_BASE, "name": "Main Title · Neon Glow Text", "kind": "テキスト", "kind_label": "Text"},
], ensure_ascii=False)
SCENE_LAYERS_UNSELECTED_SAMPLE = json.dumps([
    {**_SCENE_LAYER_BASE, "selected": False, "align_selected": False, "kind": "テキスト", "kind_label": "テキスト"},
], ensure_ascii=False)
SCENE_LAYERS_EN_UNSELECTED_SAMPLE = json.dumps([
    {**_SCENE_LAYER_BASE, "name": "Main Title · Neon Glow Text", "selected": False, "align_selected": False, "kind": "テキスト", "kind_label": "Text"},
], ensure_ascii=False)
SCENE_SHAPE_SAMPLE = json.dumps([
    {**_SCENE_LAYER_BASE, "id": "shape1", "name": "Star Shape", "kind": "シェイプ", "kind_label": "シェイプ"},
], ensure_ascii=False)
SCENE_3D_SAMPLE = json.dumps([
    {**_SCENE_LAYER_BASE, "id": "model1", "name": "3D Model", "kind": "3Dモデル", "kind_label": "3Dモデル"},
], ensure_ascii=False)
EFFECT_ITEMS_SAMPLE = json.dumps([
    {"id": "e1", "name": "Glow Pro (光学グロー)", "kind": "glow", "enabled": True, "selected": True, "can_move_up": False, "can_move_down": True},
], ensure_ascii=False)
EFFECT_ITEMS_EN_SAMPLE = json.dumps([
    {"id": "e1", "name": "Glow Pro", "kind": "glow", "enabled": True, "selected": True, "can_move_up": False, "can_move_down": True},
], ensure_ascii=False)
EFFECT_STACK_LONG_SAMPLE = json.dumps([
    {"id": f"e{i}", "name": name, "kind": "glow", "enabled": True, "selected": i == 6, "can_move_up": i > 1, "can_move_down": i < 6}
    for i, name in enumerate(("Blur", "Glow", "Curves", "Sharpen", "Film Grain", "Glow Pro (光学グロー)"), start=1)
], ensure_ascii=False)
EFFECT_STACK_LONG_EN_SAMPLE = json.dumps([
    {"id": f"e{i}", "name": name, "kind": "glow", "enabled": True, "selected": i == 6, "can_move_up": i > 1, "can_move_down": i < 6}
    for i, name in enumerate(("Blur", "Glow", "Curves", "Sharpen", "Film Grain", "Glow Pro"), start=1)
], ensure_ascii=False)
RECENT_PROJECTS_SAMPLE = json.dumps([
    {"path": f"/projects/{name}.json", "name": name, "info": f"1 composition · {i} layers", "specs": "1920 × 1080 · 30 fps · 00:00:10", "location": f"/projects/{name}.json", "date": "Today", "selected": False, "preview_index": i - 1}
    for i, name in enumerate(("Zulu", "Alpha", "Charlie", "Delta", "Echo"), start=1)
], ensure_ascii=False)
EFFECT_PARAMS_SAMPLE = json.dumps([
    {"id": "p1", "choice_kind": "", "label": "しきい値 (Threshold)", "value": "0.65", "value_label": "0.65", "unit": "%", "normalized": 0.65, "is_numeric": True},
], ensure_ascii=False)
EFFECT_PARAMS_EN_SAMPLE = json.dumps([
    {"id": "p1", "choice_kind": "", "label": "Threshold", "value": "0.65", "value_label": "0.65", "unit": "%", "normalized": 0.65, "is_numeric": True},
], ensure_ascii=False)
EFFECT_CATALOG_SAMPLE = {
    locale: json.dumps([
        {
            "id": f"fx{i}", "label": label,
            "category": "ブラー・光学" if locale == "ja" else "Blur & Optics",
            "favorite": i == 1,
        }
        for i, label in enumerate(labels, start=1)
    ], ensure_ascii=False)
    for locale, labels in (
        ("ja", ("ぼかし", "方向ぼかし", "放射状ぼかし", "複合ぼかし", "高速放射状ぼかし", "モーションブラー", "シャープ", "光学グロー", "境界ぼかし", "ガウスぼかし", "レンズぼかし", "被写界深度ぼかし")),
        ("en", ("Blur", "Directional Blur", "Radial Blur", "Compound Blur", "Fast Radial Blur", "Motion Blur", "Sharpen", "Optical Glow", "Edge Blur", "Gaussian Blur", "Lens Blur", "Depth of Field Blur")),
    )
}
EFFECT_CATALOG_SAMPLE_LIMITED = {
    locale: json.dumps(json.loads(items)[:4], ensure_ascii=False)
    for locale, items in EFFECT_CATALOG_SAMPLE.items()
}
_EFFECT_CATALOG_STRESS_ROWS = json.loads(EFFECT_CATALOG_SAMPLE["ja"])
EFFECT_CATALOG_STRESS_SAMPLE = json.dumps([
    {**_EFFECT_CATALOG_STRESS_ROWS[(index - 1) % len(_EFFECT_CATALOG_STRESS_ROWS)],
     "id": f"fx-stress-{index}"}
    for index in range(1, 78)
], ensure_ascii=False)
FILM_EMULATION_SEARCH_SAMPLE = {
    "ja": json.dumps([{
        "id": "film_emulation", "label": "フィルムエミュレーション", "category": "色補正", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
    "en": json.dumps([{
        "id": "film_emulation", "label": "Film Emulation", "category": "Color Correction", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
}
MESH_WARP_SEARCH_SAMPLE = {
    "ja": json.dumps([{
        "id": "mesh_warp", "label": "メッシュワープ (4隅ワープ)", "category": "歪み", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
    "en": json.dumps([{
        "id": "mesh_warp", "label": "Mesh Warp (4-corner)", "category": "Distort", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
}
SOLARIZE_SEARCH_SAMPLE = {
    "ja": json.dumps([{
        "id": "solarize", "label": "ソラライズ", "category": "スタイライズ", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
    "en": json.dumps([{
        "id": "solarize", "label": "Solarize", "category": "Stylize", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
}
MATTE_EFFECT_SEARCH_SAMPLES = {
    "alpha_feather": {
        "ja": ("アルファフェザー", "Alpha Feather"),
        "en": ("Alpha Feather", "Alpha Feather"),
    },
    "simple_choker": {
        "ja": ("シンプルチョーカー", "Simple Choker"),
        "en": ("Simple Choker", "Simple Choker"),
    },
    "matte_choker": {
        "ja": ("マットチョーカー", "Matte Choker"),
        "en": ("Matte Choker", "Matte Choker"),
    },
    "alpha_from_luminance": {
        "ja": ("輝度からアルファ", "Alpha From Luminance"),
        "en": ("Alpha From Luminance", "Alpha From Luminance"),
    },
    "matte_choke_spread": {
        "ja": ("マット収縮・拡張", "Matte Choke / Spread"),
        "en": ("Matte Choke / Spread", "Matte Choke / Spread"),
    },
}
DISCRETE_EFFECT_PARAMS_SAMPLE = {
    "ja": json.dumps([
        {"id": "invert", "choice_kind": "boolean", "label": "反転", "value": "0", "value_label": "無効", "unit": "", "normalized": 0.0, "is_numeric": True},
        {"id": "expand", "choice_kind": "matte_choke_mode", "label": "モード", "value": "1", "value_label": "最大値（膨張）", "unit": "", "normalized": 1.0, "is_numeric": True},
    ], ensure_ascii=False, separators=(",", ":")),
    "en": json.dumps([
        {"id": "invert", "choice_kind": "boolean", "label": "Invert", "value": "0", "value_label": "Off", "unit": "", "normalized": 0.0, "is_numeric": True},
        {"id": "expand", "choice_kind": "matte_choke_mode", "label": "Mode", "value": "1", "value_label": "Maximum (Dilate)", "unit": "", "normalized": 1.0, "is_numeric": True},
    ], ensure_ascii=False, separators=(",", ":")),
}
BILATERAL_FILTER_SEARCH_SAMPLE = {
    "ja": json.dumps([{
        "id": "bilateral_filter", "label": "バイラテラルフィルター", "category": "ブラー・光学", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
    "en": json.dumps([{
        "id": "bilateral_filter", "label": "Bilateral Filter", "category": "Blur & Optics", "favorite": False,
    }], ensure_ascii=False, separators=(",", ":")),
}
CREATIVE_EFFECT_SEARCH = {
    "night_vision": ("ナイトビジョン", "Night Vision", "スタイライズ", "Stylize"),
    "halftone": ("ハーフトーン", "Halftone", "スタイライズ", "Stylize"),
    "pixel_sort": ("ピクセルソート", "Pixel Sort", "スタイライズ", "Stylize"),
    "cross_hatch": ("クロスハッチ", "Crosshatch", "スタイライズ", "Stylize"),
    "cmyk_halftone": ("CMYKハーフトーン", "CMYK Halftone", "スタイライズ", "Stylize"),
    "heat_distortion": ("熱気ゆらぎ", "Heat Distortion", "歪み", "Distort"),
    "rain_ripples": ("雨の波紋", "Rain Ripples", "歪み", "Distort"),
    "cc_kaleida": ("万華鏡", "Kaleidoscope", "歪み", "Distort"),
}
FILM_EMULATION_PARAMS_SAMPLE = json.dumps([
    {"id": "lift", "choice_kind": "", "label": "リフト", "value": "0.00", "value_label": "0.00", "unit": "", "normalized": 0.5, "is_numeric": True},
    {"id": "gamma", "choice_kind": "", "label": "ガンマ", "value": "1.00", "value_label": "1.00", "unit": "", "normalized": 0.4, "is_numeric": True},
    {"id": "gain", "choice_kind": "", "label": "ゲイン", "value": "1.00", "value_label": "1.00", "unit": "", "normalized": 0.4, "is_numeric": True},
    {"id": "hue_shift", "choice_kind": "", "label": "色相シフト", "value": "0", "value_label": "色相シフト", "unit": "°", "normalized": 0.5, "is_numeric": True},
], ensure_ascii=False, separators=(",", ":"))
COLORAMA_PARAMS_SAMPLE = json.dumps([
    {"id": "preset", "choice_kind": "colorama_preset", "label": "Preset", "value": "0", "value_label": "Rainbow", "unit": "", "normalized": 0.0, "is_numeric": True},
    {"id": "cycle_phase", "choice_kind": "", "label": "Cycle Phase", "value": "0.00", "value_label": "0.00", "unit": "°", "normalized": 0.5, "is_numeric": True},
], ensure_ascii=False, separators=(",", ":"))
EFFECT_COLOR_SAMPLE = json.dumps([
    {"id": "Shadow Color", "label": "シャドウ色", "value": "#0D0D1F"},
    {"id": "Mid Color", "label": "中間色", "value": "#80808C"},
    {"id": "Highlight Color", "label": "ハイライト色", "value": "#FFF2CC"},
], ensure_ascii=False, separators=(",", ":"))
AUDIO_TRACK_SAMPLE = {
    "id": "a1", "name": "BGM_Main", "selected": True, "locked": False,
    "solo": False, "muted": False, "has_volume": True, "volume": "-3.00",
    "keyframe_here": False,
}
PROJECT_ASSETS_STRESS_SAMPLE = json.dumps([
    {
        "id": f"asset-{index}", "name": name, "kind": "画像", "kind_label": "画像",
        "source": f"/projects/kagari/media/{name}.png", "usage_count": str(index - 1),
        "parent_path": "Media/タイトル", "missing": index == 3, "placeable": True,
        "is_folder": False, "is_composition": False, "removable": True,
        "selected": index == 1,
    }
    for index, name in enumerate(("タイトルロゴ", "背景グラデーション", "欠落したサムネイル", "商品写真", "エンドカード"), start=1)
], ensure_ascii=False, separators=(",", ":"))
SCENE_ASSETS_STRESS_SAMPLE = json.dumps([
    {
        "id": f"scene-asset-{index}", "name": name, "kind": "画像", "kind_label": "画像",
        "source": f"media/{name}.png", "source_path": f"/projects/kagari/media/{name}.png",
        "selected": index == 1, "locked": False, "missing": index == 4,
    }
    for index, name in enumerate(("ロゴ素材", "背景プレート", "製品カット", "不足ファイル", "終了カード"), start=1)
], ensure_ascii=False, separators=(",", ":"))

CASES = {
    "home_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--output", "summary"],
    "projects_populated_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "projects_page=true", "--bindings", "has_recents=true", "--bindings", "has_project_matches=true", "--bindings", "project_count_label=5件のプロジェクト", "--bindings", "project_sort=name", "--bindings", "project_sort_desc=false", "--bindings", f"project_items={RECENT_PROJECTS_SAMPLE}", "--output", "summary"],
    "projects_populated_en_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "projects_page=true", "--bindings", "has_recents=true", "--bindings", "has_project_matches=true", "--bindings", "project_count_label=5 projects", "--bindings", "project_sort=name", "--bindings", "project_sort_desc=false", "--bindings", f"project_items={RECENT_PROJECTS_SAMPLE}", "--output", "summary"],
    "activity_populated_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "activity_page=true", "--bindings", "has_recents=true", "--bindings", f"recent_project_items={RECENT_PROJECTS_SAMPLE}", "--output", "summary"],
    "activity_populated_en_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "activity_page=true", "--bindings", "has_recents=true", "--bindings", f"recent_project_items={RECENT_PROJECTS_SAMPLE}", "--output", "summary"],
    "home_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--output", "summary"],
    "home_900x600": ["measure", STUDIO, "--width", "900", "--height", "600", "--bindings", "narrow=true", "--bindings", "compact=true", "--bindings", "home_scroll_tier=short", "--output", "summary"],
    "home_min_640x480": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "narrow=true", "--bindings", "compact=true", "--bindings", "home_scroll_tier=tiny", "--assert-text", "最近使ったプロジェクトはありません", "--assert-no-missing-glyphs", "--output", "summary"],
    "setup_new_project_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "project_setup_page=true", "--bindings", "home_page=false", "--assert-text", "新規プロジェクト", "--assert-text", "プロジェクト名", "--assert-text", "保存先", "--assert-text", "プロジェクトを作成", "--output", "summary"],
    "setup_new_project_en_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=en", "--bindings", "project_setup_page=true", "--bindings", "home_page=false", "--assert-text", "New Project", "--assert-text", "Project Name", "--assert-text", "Destination", "--assert-text", "Create Project", "--output", "summary"],
    "editor_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "project_name=新作プロジェクト・タイトル", "--assert-text", "保存", "--assert-text", "書き出し", "--assert-text", "新作プロジェクト・タイトル", "--assert-no-missing-glyphs", "--output", "summary"],
    "editor_project_name_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "narrow=true", "--bindings", "compact=true", "--bindings", "tiny_height=true", "--bindings", "home_scroll_tier=tiny", "--bindings", "project_name=短編モーション", "--assert-text", "短編モーション", "--assert-text", "書き出し", "--assert-no-missing-glyphs", "--output", "summary"],
    "editor_project_name_en_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "narrow=true", "--bindings", "compact=true", "--bindings", "tiny_height=true", "--bindings", "home_scroll_tier=tiny", "--bindings", "project_name=Neon Reel", "--assert-text", "Neon Reel", "--assert-text", "Export", "--assert-no-missing-glyphs", "--output", "summary"],
    "editor_project_name_1024": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "narrow=false", "--bindings", "wide=false", "--bindings", "medium=false", "--bindings", "project_name=Neon Scene Project", "--assert-text", "Neon Scene Project", "--assert-no-missing-glyphs", "--output", "summary"],
    "dock_workspace_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_dock_workspace=true", "--output", "summary"],
    "dock_workspace_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_dock_workspace=true", "--output", "summary"],
    "editor_perf_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bench-frames", "15", "--assert-no-jitter", "--output", "summary"],
    "editor_interaction_perf_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--click", "タイムライン", "--max-click-dispatch-ms", "120", "--assert-no-jitter", "--output", "summary"],
    "editor_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "project_name=Neon Motion Reel", "--assert-text", "Save", "--assert-text", "Export", "--assert-text", "Neon Motion Reel", "--assert-no-missing-glyphs", "--output", "summary"],
    "editor_1024x768": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--output", "summary"],
    "editor_900x600": ["measure", STUDIO, "--width", "900", "--height", "600", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--output", "summary"],
    "editor_1024_text": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_content=true", "--bindings", "selected_is_text=true", "--output", "summary"],
    "editor_1024_color": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_color_workspace=true", "--output", "summary"],
    "editor_1024_scene": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_scene_workspace=true", "--bindings", "has_scene_layers=true", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    **{
        f"scene_workspace_{state}_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
            "--bindings", "is_scene_workspace=true",
            "--bindings", "selected_layer=" + ("true" if state == "populated" else "false"),
            "--bindings", "has_scene_layers=" + ("true" if state == "populated" else "false"),
            "--bindings", "has_scene_layer_matches=" + ("true" if state == "populated" else "false"),
            "--bindings", f"scene_layers={(SCENE_LAYERS_EN_SAMPLE if locale == 'en' else SCENE_LAYERS_SAMPLE) if state == 'populated' else '[]'}",
            "--assert-text", "Scene Hierarchy" if locale == "en" else "シーン階層",
            "--assert-text", "Add Layer" if locale == "en" else "レイヤーを追加",
            *( ["--assert-text", "コンポジションにレイヤーがありません。素材やシェイプを追加できます。"] if locale == "ja" and state == "empty" else [] ),
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ]
        for locale in ("ja", "en")
        for state in ("empty", "populated")
    },
    **{
        f"{workspace}_empty_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
            "--bindings", f"{workspace_flag}=true", "--bindings", "selected_layer=false",
            "--bindings", "selected_is_video_layer=false", "--bindings", "has_scene_layers=false",
            "--bindings", "has_timeline_layers=false", "--assert-text",
            "Open Scene Workspace" if locale == "en" else "シーンを開く",
            "--assert-no-clip", "Open Scene Workspace" if locale == "en" else "シーンを開く",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ]
        for workspace, workspace_flag in (
            ("mask", "is_mask_workspace"),
            ("layer_style", "is_layer_style_workspace"),
            ("time_remap", "is_time_remap_workspace"),
        )
        for locale in ("ja", "en")
    },
    "pop_editor_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    "timeline_search_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true", "--bindings", "timeline_search_active=true", "--bindings", "timeline_search=テキスト", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    "timeline_workspace_ja_640": [
        "measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja",
        "--bindings", "home_page=false", "--bindings", "editor_page=true",
        "--bindings", "is_default_workspace=false", "--bindings", "is_timeline_workspace=true",
        "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "wide=false",
        "--bindings", "selected_layer=true", "--bindings", "has_scene_layers=true",
        "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true",
        "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}",
        "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
    ],
    "timeline_workspace_en_1600": [
        "measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en",
        "--bindings", "home_page=false", "--bindings", "editor_page=true",
        "--bindings", "is_default_workspace=false", "--bindings", "is_timeline_workspace=true",
        "--bindings", "wide=true", "--bindings", "medium=true", "--bindings", "compact=false", "--bindings", "narrow=false",
        "--bindings", "selected_layer=true", "--bindings", "has_scene_layers=true",
        "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true",
        "--bindings", f"scene_layers={SCENE_LAYERS_EN_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_EN_SAMPLE}",
        "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
    ],
    "tiny_editor_timeline_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "home_scroll_tier=tiny", "--bindings", "tiny_height=true", "--bindings", "is_default_workspace=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true", "--bindings", "selected_layer=true", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    "tiny_editor_timeline_en_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "home_scroll_tier=tiny", "--bindings", "tiny_height=true", "--bindings", "is_default_workspace=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true", "--bindings", "selected_layer=true", "--bindings", f"scene_layers={SCENE_LAYERS_EN_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_EN_SAMPLE}", "--output", "summary"],
    "timeline_search_empty_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=false", "--bindings", "timeline_search_active=true", "--bindings", "timeline_search=該当なし", "--output", "summary"],
    "timeline_search_empty_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--bindings", "has_timeline_layers=false", "--bindings", "timeline_search_active=true", "--bindings", "timeline_search=該当なし", "--output", "summary"],
    "populated_scene_filtered_timeline_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_graph_workspace=true", "--bindings", "timeline_view_graph=true", "--bindings", "selected_layer=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=false", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    "pop_effects_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "has_effect_items=true", "--bindings", "effect_item_count=1", "--bindings", "single_effect_item=true", "--bindings", "has_selected_effect=true", "--bindings", "selected_effect_name=Glow Pro (光学グロー)", "--bindings", "selected_effect_enabled=true", "--bindings", "selected_effect_position=1 / 1", "--bindings", "selected_effect_can_move_up=false", "--bindings", "selected_effect_can_move_down=false", "--bindings", "has_effect_parameters=true", "--bindings", f"effect_items={EFFECT_ITEMS_SAMPLE}", "--bindings", f"effect_parameters={EFFECT_PARAMS_SAMPLE}", "--output", "summary"],
    "effect_edit_ready_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=true", "--bindings", "medium=true", "--bindings", "compact=false", "--bindings", "narrow=false", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false", "--bindings", "has_layer_effect_clipboard=false", "--bindings", "effect_browser_expanded=true", "--bindings", "has_effect_browser_items=true", "--bindings", "has_effect_items=true", "--bindings", "effect_item_count=6", "--bindings", "single_effect_item=false", "--bindings", "has_selected_effect=true", "--bindings", "selected_effect_name=Glow Pro (光学グロー)", "--bindings", "selected_effect_enabled=true", "--bindings", "selected_effect_position=6 / 6", "--bindings", "selected_effect_can_move_up=true", "--bindings", "selected_effect_can_move_down=false", "--bindings", "has_effect_parameters=true", "--bindings", f"effect_items={EFFECT_STACK_LONG_SAMPLE}", "--bindings", f"effect_browser_items={EFFECT_CATALOG_SAMPLE['ja']}", "--bindings", f"effect_parameters={EFFECT_PARAMS_SAMPLE}", "--assert-text", "全効果コピー", "--assert-text", "全効果貼付", "--assert-text", "コピー", "--assert-text", "貼付", "--assert-state", "has_layer_effect_clipboard=false", "--assert-no-missing-glyphs", "--output", "summary"],
    "effect_stack_actions_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=true", "--bindings", "medium=true", "--bindings", "compact=false", "--bindings", "narrow=false", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false", "--bindings", "has_layer_effect_clipboard=false", "--bindings", "effect_browser_expanded=false", "--bindings", "has_effect_items=true", "--bindings", "effect_item_count=1", "--bindings", "single_effect_item=true", "--bindings", "has_selected_effect=true", "--bindings", "selected_effect_name=Glow Pro", "--bindings", "selected_effect_enabled=true", "--bindings", "selected_effect_position=1 / 1", "--bindings", "selected_effect_can_move_up=false", "--bindings", "selected_effect_can_move_down=false", "--bindings", "has_effect_parameters=true", "--bindings", f"effect_items={EFFECT_ITEMS_EN_SAMPLE}", "--bindings", f"effect_parameters={EFFECT_PARAMS_EN_SAMPLE}", "--assert-text", "Copy All", "--assert-text", "Paste All", "--assert-text", "Copy", "--assert-text", "Paste", "--assert-state", "has_layer_effect_clipboard=false", "--assert-no-missing-glyphs", "--output", "summary"],
    "effect_edit_ready_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false", "--bindings", "effect_browser_expanded=true", "--bindings", "has_effect_browser_items=true", "--bindings", "has_effect_items=true", "--bindings", "effect_item_count=6", "--bindings", "single_effect_item=false", "--bindings", "has_selected_effect=true", "--bindings", "selected_effect_name=Glow Pro (光学グロー)", "--bindings", "selected_effect_enabled=true", "--bindings", "selected_effect_position=6 / 6", "--bindings", "selected_effect_can_move_up=true", "--bindings", "selected_effect_can_move_down=false", "--bindings", "has_effect_parameters=true", "--bindings", f"effect_items={EFFECT_STACK_LONG_SAMPLE}", "--bindings", f"effect_browser_items={EFFECT_CATALOG_SAMPLE['ja']}", "--bindings", f"effect_parameters={EFFECT_PARAMS_SAMPLE}", "--output", "summary"],
    "effect_color_controls_ja_640": [
        "measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja",
        "--bindings", "home_page=false", "--bindings", "editor_page=true",
        "--bindings", "wide=false", "--bindings", "medium=false", "--bindings", "compact=true",
        "--bindings", "narrow=true", "--bindings", "home_scroll_tier=tiny",
        "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
        "--bindings", "selected_layer=true", "--bindings", "has_selected_effect_color=true",
        "--bindings", f"selected_effect_colors={EFFECT_COLOR_SAMPLE}", "--scroll-y", "235",
        "--assert-no-overflow", "シャドウ色", "--assert-no-overflow", "中間色",
        "--assert-no-overflow", "ハイライト色", "--assert-no-clip", "シャドウ色",
        "--assert-no-clip", "中間色", "--assert-no-clip", "ハイライト色", "--output", "summary",
    ],
    "effect_color_picker_open_ja_1600": [
        "measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=ja",
        "--bindings", "home_page=false", "--bindings", "editor_page=true",
        "--bindings", "wide=true", "--bindings", "medium=true", "--bindings", "compact=false",
        "--bindings", "narrow=false", "--bindings", "home_scroll_tier=full",
        "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
        "--bindings", "selected_layer=true", "--bindings", "has_selected_effect_color=true",
        "--bindings", f"selected_effect_colors={EFFECT_COLOR_SAMPLE}",
        "--bindings", "active_effect_color_picker=Shadow Color",
        "--assert-text-contains", "ピッカーを閉じる", "--assert-no-overflow", "シャドウ色",
        "--assert-no-overflow", "中間色", "--assert-no-overflow", "ハイライト色",
        "--assert-no-clip", "シャドウ色", "--output", "summary",
    ],
    "effect_search_collapsed_wide_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "compact=false", "--bindings", "wide=true", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "effect_search=blur", "--bindings", "effect_search_has_query=true", "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=true", "--bindings", "effect_catalog_expanded=false", "--bindings", "effect_catalog_match_count=12", "--bindings", f"effect_catalog_items={EFFECT_CATALOG_SAMPLE_LIMITED['ja']}", "--output", "summary"],
    **{
        f"effect_search_{state}_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "effect_search=blur", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true",
            "--bindings", "effect_catalog_more_matches=true",
            "--bindings", f"effect_catalog_expanded={str(expanded).lower()}",
            "--bindings", "effect_catalog_match_count=12", "--bindings",
            f"effect_catalog_items={sample}", "--output", "summary",
        ]
        for locale in ("ja", "en")
        for state, expanded, sample in (
            ("collapsed", False, EFFECT_CATALOG_SAMPLE_LIMITED[locale]),
            ("expanded", True, EFFECT_CATALOG_SAMPLE[locale]),
        )
    },
    "effect_browser_open_ja_640": [
        "measure", STUDIO, "--viewport", "640x480",
        "--bindings", "home_page=false", "--bindings", "editor_page=true",
        "--bindings", "wide=false", "--bindings", "compact=true",
        "--bindings", "narrow=true", "--bindings", "is_default_workspace=false",
        "--bindings", "is_effects_workspace=true", "--bindings", "selected_layer=true",
        "--bindings", "effect_browser_expanded=true",
        "--bindings", "has_effect_browser_items=true",
        "--bindings", f"effect_browser_items={EFFECT_CATALOG_SAMPLE['ja']}",
        "--assert-text", "ぼかし (ブラー・光学)",
        "--assert-text", "ブラー・光学",
        "--assert-text", "スタイライズ",
        "--assert-text", "質感・ノイズ",
        "--assert-text", "合成・ユーティリティ", "--output", "summary",
    ],
    "effect_browser_open_en_640": [
        "measure", STUDIO, "--viewport", "640x480",
        "--bindings", "ui_locale=en", "--bindings", "home_page=false",
        "--bindings", "editor_page=true", "--bindings", "wide=false",
        "--bindings", "compact=true", "--bindings", "narrow=true",
        "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
        "--bindings", "selected_layer=true", "--bindings", "effect_browser_expanded=true",
        "--bindings", "has_effect_browser_items=true",
        "--bindings", f"effect_browser_items={EFFECT_CATALOG_SAMPLE['en']}",
        "--assert-text", "Blur (Blur & Optics)",
        "--assert-text", "Blur & Optics",
        "--assert-text", "Stylize",
        "--assert-text", "Texture & Noise",
        "--assert-text", "Composite & Utility", "--output", "summary",
    ],
    **{
        f"effect_film_emulation_search_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", "effect_search=film", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=false",
            "--bindings", "effect_catalog_match_count=1", "--bindings",
            f"effect_catalog_items={FILM_EMULATION_SEARCH_SAMPLE[locale]}",
            "--assert-text",
            f"{'Film Emulation' if locale == 'en' else 'フィルムエミュレーション'} ({'Color Correction' if locale == 'en' else '色補正'})",
            "--output", "summary",
        ] for locale in ("ja", "en")
    },
    "effect_film_emulation_parameters_ja_640": [
        "measure", STUDIO, "--viewport", "640x480",
        "--bindings", "home_page=false", "--bindings", "editor_page=true",
        "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true",
        "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
        "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
        "--bindings", "has_effect_parameters=true", "--bindings",
        f"effect_parameters={FILM_EMULATION_PARAMS_SAMPLE}", "--output", "summary",
    ],
    "effect_colorama_parameters_en_640": [
        "measure", STUDIO, "--viewport", "640x480",
        "--bindings", "ui_locale=en", "--bindings", "home_page=false",
        "--bindings", "editor_page=true", "--bindings", "wide=false",
        "--bindings", "compact=true", "--bindings", "narrow=true",
        "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
        "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
        "--bindings", "has_effect_parameters=true", "--bindings",
        f"effect_parameters={COLORAMA_PARAMS_SAMPLE}", "--assert-text", "Preset",
        "--output", "summary",
    ],
    **{
        f"effect_search_mesh_warp_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", "effect_search=mesh", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=false",
            "--bindings", "effect_catalog_match_count=1", "--bindings",
            f"effect_catalog_items={MESH_WARP_SEARCH_SAMPLE[locale]}",
            "--assert-text",
            "メッシュワープ (4隅ワープ) (歪み)" if locale == "ja" else "Mesh Warp (4-corner) (Distort)",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for locale in ("ja", "en")
    },
    **{
        f"effect_search_solarize_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", "effect_search=solarize", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=false",
            "--bindings", "effect_catalog_match_count=1", "--bindings",
            f"effect_catalog_items={SOLARIZE_SEARCH_SAMPLE[locale]}",
            "--assert-text",
            "ソラライズ (スタイライズ)" if locale == "ja" else "Solarize (Stylize)",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for locale in ("ja", "en")
    },
    **{
        f"effect_search_{effect_id}_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", f"effect_search={effect_id.replace('_', ' ')}", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=false",
            "--bindings", "effect_catalog_match_count=1", "--bindings",
            f"effect_catalog_items={json.dumps([{'id': effect_id, 'label': MATTE_EFFECT_SEARCH_SAMPLES[effect_id][locale][0], 'category': 'キーイング' if locale == 'ja' else 'Keying', 'favorite': False}], ensure_ascii=False, separators=(',', ':'))}",
            "--assert-text",
            f"{MATTE_EFFECT_SEARCH_SAMPLES[effect_id][locale][0]} ({'キーイング' if locale == 'ja' else 'Keying'})",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for effect_id in MATTE_EFFECT_SEARCH_SAMPLES for locale in ("ja", "en")
    },
    **{
        f"effect_discrete_parameters_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", "has_effect_items=true", "--bindings", "has_selected_effect=true",
            "--bindings", "effect_item_count=1", "--bindings", "single_effect_item=true", "--bindings", f"effect_items={EFFECT_ITEMS_SAMPLE}",
            "--bindings", "has_effect_parameters=true", "--bindings",
            f"effect_parameters={DISCRETE_EFFECT_PARAMS_SAMPLE[locale]}",
            "--assert-text", "反転" if locale == "ja" else "Invert",
            "--assert-text", "モード" if locale == "ja" else "Mode",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for locale in ("ja", "en")
    },
    **{
        f"effect_search_bilateral_filter_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", "effect_search=bilateral", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=false",
            "--bindings", "effect_catalog_match_count=1", "--bindings",
            f"effect_catalog_items={BILATERAL_FILTER_SEARCH_SAMPLE[locale]}",
            "--assert-text", "バイラテラルフィルター (ブラー・光学)" if locale == "ja" else "Bilateral Filter (Blur & Optics)",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for locale in ("ja", "en")
    },
    **{
        f"effect_search_{effect_id}_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "wide=false",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
            "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=false",
            "--bindings", f"effect_search={effect_id.replace('_', ' ')}", "--bindings", "effect_search_has_query=true",
            "--bindings", "has_effect_catalog_items=true", "--bindings", "effect_catalog_more_matches=false",
            "--bindings", "effect_catalog_match_count=1", "--bindings",
            f"effect_catalog_items={json.dumps([{'id': effect_id, 'label': CREATIVE_EFFECT_SEARCH[effect_id][0 if locale == 'ja' else 1], 'category': CREATIVE_EFFECT_SEARCH[effect_id][2 if locale == 'ja' else 3], 'favorite': False}], ensure_ascii=False, separators=(',', ':'))}",
            "--assert-text",
            f"{CREATIVE_EFFECT_SEARCH[effect_id][0 if locale == 'ja' else 1]} ({CREATIVE_EFFECT_SEARCH[effect_id][2 if locale == 'ja' else 3]})",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for effect_id in CREATIVE_EFFECT_SEARCH for locale in ("ja", "en")
    },
    "command_palette_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "modal_open=true", "--bindings", "command_palette_open=true", "--output", "summary"],
    "settings_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "modal_open=true", "--bindings", "settings_page=true", "--output", "summary"],
    "settings_1024x768": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "modal_open=true", "--bindings", "settings_page=true", "--output", "summary"],
    "settings_900x600": ["measure", STUDIO, "--width", "900", "--height", "600", "--bindings", "modal_open=true", "--bindings", "settings_page=true", "--output", "summary"],
    "export_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "export_page=true", "--output", "summary"],
    "scale_200_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--scale", "2.0", "--output", "summary"],
    "scale_125_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--scale", "1.25", "--output", "summary"],
    "theme_light_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--system-theme", "light", "--output", "summary"],
    "min_size_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "narrow=true", "--output", "summary"],
    "editor_narrow_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--output", "summary"],
    "ws_text_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_text_workspace=true", "--bindings", "selected_is_text=true", "--output", "summary"],
    "ws_color_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_color_workspace=true", "--assert-text", "シーンを開く", "--assert-text", "プレビューできるフレームがあるとスコープが表示されます。", "--assert-state", "has_preview_image=false", "--output", "summary"],
    "ws_color_empty_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_color_workspace=true", "--assert-text", "シーンを開く", "--assert-text", "プレビューできるフレームがあるとスコープが表示されます。", "--assert-state", "has_preview_image=false", "--assert-state", "selected_layer=false", "--output", "summary"],
    **{
        f"color_empty_route_{locale}_{size}": [
            "measure", STUDIO, "--width", str(width), "--height", str(height),
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
            "--bindings", "is_color_workspace=true", "--bindings", "selected_layer=false",
            "--bindings", "has_scene_layers=false", "--assert-text",
            "Open Scene Workspace" if locale == "en" else "シーンを開く",
            "--assert-no-clip", "Open Scene Workspace" if locale == "en" else "シーンを開く",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ]
        for locale in ("ja", "en")
        for size, width, height in (("640", 640, 480), ("1320", 1320, 800), ("1600", 1600, 1000))
    },
    "ws_effects_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--output", "summary"],
    "ws_scene_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_scene_workspace=true", "--output", "summary"],
    "asset_lists_ja_640": [
        "measure", STUDIO, "--viewport", "640x480",
        "--bindings", "ui_locale=ja", "--bindings", "home_page=false",
        "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
        "--bindings", "is_assets_workspace=true",
        "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "wide=false",
        "--bindings", "has_project_assets=true", "--bindings", "project_asset_grid_mode=false",
        "--bindings", "project_asset_search_all_folders=true",
        "--bindings", f"project_assets={PROJECT_ASSETS_STRESS_SAMPLE}",
        "--bindings", "has_scene_assets=true", "--bindings", f"scene_assets={SCENE_ASSETS_STRESS_SAMPLE}",
        "--assert-text", "タイトルロゴ", "--assert-text", "エンドカード",
        "--assert-text", "ロゴ素材", "--assert-text", "終了カード",
        "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
    ],
    **{
        f"ws_audio_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
            "--bindings", "is_audio_workspace=true",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "wide=false", "--bindings", "has_audio_tracks=true",
            "--bindings", "selected_layer=true", "--bindings", "has_scene_layers=true",
            "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true",
            "--bindings", f"scene_layers={SCENE_LAYERS_EN_SAMPLE if locale == 'en' else SCENE_LAYERS_SAMPLE}", "--bindings",
            "timeline_layers=" + (SCENE_LAYERS_EN_SAMPLE if locale == "en" else SCENE_LAYERS_SAMPLE), "--bindings",
            "audio_tracks=" + json.dumps([{
                **AUDIO_TRACK_SAMPLE,
                "id": f"audio-{index}",
                "name": f"{'BGM' if locale == 'en' else '音声'}_{index}",
                "source_kind": "Audio Asset" if locale == "en" else "音声素材",
            } for index in range(1, 6)], ensure_ascii=False, separators=(",", ":")),
            "--assert-text", "BGM_5" if locale == "en" else "音声_5",
            "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
        ] for locale in ("ja", "en")
    },
    **{
        f"ws_audio_empty_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
            "--bindings", "is_audio_workspace=true",
            "--bindings", "compact=true", "--bindings", "narrow=true",
            "--bindings", "wide=false", "--bindings", "has_audio_tracks=false",
            "--bindings", "selected_layer=true", "--bindings", "has_scene_layers=true",
            "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=false",
            "--bindings", f"scene_layers={SCENE_LAYERS_EN_SAMPLE if locale == 'en' else SCENE_LAYERS_SAMPLE}", "--output", "summary",
        ] for locale in ("ja", "en")
    },
    "docs_detail_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "documents_page=true", "--bindings", "docs_detail_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "export_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "export_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--bindings", "render_running=true", "--output", "summary"],
    "export_ready_ja_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=ja", "--bindings", "home_page=false", "--bindings", "export_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--assert-text", "書き出しを開始", "--assert-no-clip", "書き出しを開始", "--assert-text", "編集に戻る", "--assert-no-clip", "編集に戻る", "--output", "summary"],
    "export_ready_en_640": ["measure", STUDIO, "--viewport", "640x480", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "export_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--assert-text", "Start Export", "--assert-no-clip", "Start Export", "--assert-text", "Back to Editor", "--assert-no-clip", "Back to Editor", "--output", "summary"],
    "cmd_palette_480": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "modal_open=true", "--bindings", "command_palette_open=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "cmd_palette_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "modal_open=true", "--bindings", "command_palette_open=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "settings_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "modal_open=true", "--bindings", "settings_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "confirm_exit_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "modal_open=true", "--bindings", "exit_confirm_open=true", "--bindings", "project_is_dirty=true", "--output", "summary"],
    "confirm_layer_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "modal_open=true", "--bindings", "layer_remove_confirm_open=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "prop_text_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_content=true", "--bindings", "selected_is_text=true", "--bindings", "text_animator_present=true", "--output", "summary"],
    "prop_shape_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_content=true", "--bindings", "selected_is_shape=true", "--bindings", "selected_is_sized_shape=true", "--bindings", "selected_is_star=true", "--bindings", "shape_trim_enabled=true", "--bindings", "shape_repeater_enabled=true", "--output", "summary"],
    "prop_composite_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_composite=true", "--bindings", "selected_is_3d=true", "--bindings", "has_layer_masks=true", "--output", "summary"],
    "tl_flowchart_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "timeline_view_flowchart=true", "--bindings", "in_sub_composition=true", "--bindings", "composition_breadcrumb=Main Comp / SubComp 1", "--output", "summary"],
    "tl_graph_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "timeline_view_all=false", "--bindings", "timeline_view_graph=true", "--output", "summary"],
    "small_480_home": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "small_480_editor_layers": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "has_timeline_layers=true", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", "has_scene_layers=true", "--output", "summary"],
    "small_480_effects": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "has_effect_items=true", "--bindings", "effect_item_count=1", "--bindings", "single_effect_item=true", "--bindings", f"effect_items={EFFECT_ITEMS_SAMPLE}", "--output", "summary"],
    **{
        f"amekit_overwrite_{locale}_480": [
            "measure", STUDIO, "--viewport", "480x760",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "export_page=true", "--bindings", "narrow=true",
            "--bindings", "wide=false", "--bindings", "status_resolution=1920x1080",
            "--bindings", "fps_label=29.97 fps", "--bindings", "current_time=00:01:03:14",
            "--bindings", "video_overwrite_pending=true", "--bindings", "still_overwrite_pending=true",
            "--output", "summary",
        ] for locale in ("ja", "en")
    },
    "small_480_export": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "home_page=false", "--bindings", "export_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    **{
        f"status_notice_{locale}_640": [
            "measure", STUDIO, "--viewport", "640x480",
            "--bindings", f"ui_locale={locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "compact=true",
            "--bindings", "narrow=true", "--bindings", "wide=false",
            "--bindings", "asset_status_notice=true",
            "--bindings", f"asset_status_display={notice}", "--output", "summary",
        ]
        for locale, notice in (
            ("ja", "連番画像を追加しました: サンプル映像_2026-12-13.png"),
            ("en", "Imported image sequence: sample_footage_2026-12-13.png"),
        )
    },
}

for _locale, _label in (("ja", "音声を読み込む"), ("en", "Import Audio")):
    _audio_empty = CASES[f"ws_audio_empty_{_locale}_640"]
    _output_index = _audio_empty.index("--output")
    _audio_empty[_output_index:_output_index] = [
        "--assert-text", _label,
        "--assert-no-clip", _label,
        "--assert-no-missing-glyphs", "--assert-a11y-complete",
    ]

# Mirror the native resize handler for every explicit viewport. AmeC does not
# derive these application bindings itself; leaving them at defaults rendered
# the wrong toolbar, canvas height, and home hero in several matrix cases.
def set_case_binding(args, name, value):
    filtered = []
    index = 0
    while index < len(args):
        if args[index] == "--bindings" and index + 1 < len(args):
            binding = args[index + 1]
            if binding.split("=", 1)[0] == name:
                index += 2
                continue
            filtered.extend(args[index:index + 2])
            index += 2
            continue
        filtered.append(args[index])
        index += 1
    filtered.extend(["--bindings", f"{name}={value}"])
    args[:] = filtered


_effect_edit_tiny_ja = list(CASES["effect_edit_ready_ja_640"])
set_case_binding(_effect_edit_tiny_ja, "tiny_height", "true")
set_case_binding(_effect_edit_tiny_ja, "home_scroll_tier", "tiny")
_effect_edit_tiny_ja.extend(["--assert-text", "しきい値 (Threshold) (%)"])
CASES["effect_edit_ready_ja_640"] = _effect_edit_tiny_ja

_graph_empty_layer_ja = list(CASES["populated_scene_filtered_timeline_ja_640"])
set_case_binding(_graph_empty_layer_ja, "ui_locale", "ja")
set_case_binding(_graph_empty_layer_ja, "selected_layer", "false")
set_case_binding(_graph_empty_layer_ja, "scene_layers", SCENE_LAYERS_UNSELECTED_SAMPLE)
_graph_empty_layer_ja.extend([
    "--assert-text", "シーンを開く",
    "--assert-no-clip", "シーンを開く",
    "--assert-no-missing-glyphs", "--assert-a11y-complete",
])
CASES["graph_empty_layer_nav_ja_640"] = _graph_empty_layer_ja

_graph_empty_layer_en = list(_graph_empty_layer_ja)
set_case_binding(_graph_empty_layer_en, "ui_locale", "en")
set_case_binding(_graph_empty_layer_en, "scene_layers", SCENE_LAYERS_EN_UNSELECTED_SAMPLE)
_ja_graph_nav_assertion = ["--assert-text", "シーンを開く"]
_ja_graph_nav_index = _graph_empty_layer_en.index(_ja_graph_nav_assertion[0])
del _graph_empty_layer_en[_ja_graph_nav_index:_ja_graph_nav_index + 2]
_ja_graph_nav_clip_assertion = ["--assert-no-clip", "シーンを開く"]
_ja_graph_nav_index = _graph_empty_layer_en.index(_ja_graph_nav_clip_assertion[0])
del _graph_empty_layer_en[_ja_graph_nav_index:_ja_graph_nav_index + 2]
_graph_empty_layer_en.extend([
    "--assert-text", "Open Scene Workspace",
    "--assert-no-clip", "Open Scene Workspace",
])
CASES["graph_empty_layer_nav_en_640"] = _graph_empty_layer_en

_graph_selected_ja = list(_graph_empty_layer_ja)
for _label, _target in (
    ("--assert-text", "シーンを開く"),
    ("--assert-no-clip", "シーンを開く"),
):
    _index = _graph_selected_ja.index(_label)
    del _graph_selected_ja[_index:_index + 2]
set_case_binding(_graph_selected_ja, "selected_layer", "true")
set_case_binding(_graph_selected_ja, "scene_layers", SCENE_LAYERS_SAMPLE)
set_case_binding(_graph_selected_ja, "has_timeline_layers", "true")
set_case_binding(_graph_selected_ja, "timeline_layers", SCENE_LAYERS_SAMPLE)
set_case_binding(_graph_selected_ja, "has_graph_channels", "true")
set_case_binding(_graph_selected_ja, "graph_has_keyframes", "true")
set_case_binding(_graph_selected_ja, "graph_channels", json.dumps([
    {"id": "position_x", "label": "位置 X", "selected": True},
    {"id": "position_y", "label": "位置 Y", "selected": False},
], ensure_ascii=False))
_graph_selected_ja.extend([
    "--assert-text", "値カーブ", "--assert-text", "キーフレームを追加",
    "--assert-no-clip", "値カーブ",
])
CASES["graph_selected_ja_640"] = _graph_selected_ja

_graph_selected_en = list(_graph_selected_ja)
set_case_binding(_graph_selected_en, "ui_locale", "en")
set_case_binding(_graph_selected_en, "scene_layers", SCENE_LAYERS_EN_SAMPLE)
set_case_binding(_graph_selected_en, "timeline_layers", SCENE_LAYERS_EN_SAMPLE)
set_case_binding(_graph_selected_en, "graph_channels", json.dumps([
    {"id": "position_x", "label": "Position X", "selected": True},
    {"id": "position_y", "label": "Position Y", "selected": False},
]))
for _label, _target in (("--assert-text", "値カーブ"), ("--assert-text", "キーフレームを追加"), ("--assert-no-clip", "値カーブ")):
    _index = _graph_selected_en.index(_label)
    del _graph_selected_en[_index:_index + 2]
_graph_selected_en.extend([
    "--assert-text", "Value Curve", "--assert-text", "Add Keyframe",
    "--assert-no-clip", "Value Curve",
])
CASES["graph_selected_en_640"] = _graph_selected_en

# Match the app's resize handler at 640x480; tiny_height controls the compact
# effect workspace order and the effect panel's reduced heading.
set_case_binding(CASES["effect_color_controls_ja_640"], "tiny_height", "true")

_effect_edit_tiny_en = list(_effect_edit_tiny_ja)
_ja_parameter_assertion = ["--assert-text", "しきい値 (Threshold) (%)"]
_ja_parameter_index = _effect_edit_tiny_en.index(_ja_parameter_assertion[0])
del _effect_edit_tiny_en[_ja_parameter_index:_ja_parameter_index + 2]
set_case_binding(_effect_edit_tiny_en, "ui_locale", "en")
set_case_binding(_effect_edit_tiny_en, "selected_effect_name", "Glow Pro")
set_case_binding(_effect_edit_tiny_en, "effect_items", EFFECT_STACK_LONG_EN_SAMPLE)
set_case_binding(_effect_edit_tiny_en, "effect_browser_items", EFFECT_CATALOG_SAMPLE["en"])
set_case_binding(_effect_edit_tiny_en, "effect_parameters", EFFECT_PARAMS_EN_SAMPLE)
_effect_edit_tiny_en.extend(["--assert-text", "Threshold (%)"])
CASES["effect_edit_ready_en_640"] = _effect_edit_tiny_en

_effect_edit_short_ja = list(_effect_edit_tiny_ja)
_effect_edit_short_ja[_effect_edit_short_ja.index("--viewport") + 1] = "640x540"
CASES["effect_edit_ready_short_ja_640x540"] = _effect_edit_short_ja
_effect_edit_short_en = list(_effect_edit_tiny_en)
_effect_edit_short_en[_effect_edit_short_en.index("--viewport") + 1] = "640x540"
CASES["effect_edit_ready_short_en_640x540"] = _effect_edit_short_en


_color_workspace_en = list(CASES["ws_color_ja_1600"])
set_case_binding(_color_workspace_en, "ui_locale", "en")
_ja_prompt_assertion = _color_workspace_en.index("--assert-text")
del _color_workspace_en[_ja_prompt_assertion:_ja_prompt_assertion + 2]
_ja_scope_assertion = _color_workspace_en.index("--assert-text")
_color_workspace_en[_ja_scope_assertion + 1] = (
    "Scopes appear when a preview frame is available."
)
_color_workspace_en.extend([
    "--assert-text", "Open Scene Workspace",
])
CASES["ws_color_en_1600"] = _color_workspace_en

_color_workspace_preview_ja = list(CASES["ws_color_ja_1600"])
for _expected in (
    "シーンを開く",
    "プレビューできるフレームがあるとスコープが表示されます。",
):
    _assertion = _color_workspace_preview_ja.index("--assert-text")
    del _color_workspace_preview_ja[_assertion:_assertion + 2]
set_case_binding(_color_workspace_preview_ja, "selected_layer", "true")
set_case_binding(_color_workspace_preview_ja, "selected_layer_locked", "false")
set_case_binding(_color_workspace_preview_ja, "has_scene_layers", "true")
set_case_binding(_color_workspace_preview_ja, "has_scene_layer_matches", "true")
set_case_binding(_color_workspace_preview_ja, "scene_layers", SCENE_LAYERS_SAMPLE)
set_case_binding(_color_workspace_preview_ja, "has_timeline_layers", "true")
set_case_binding(_color_workspace_preview_ja, "timeline_layers", SCENE_LAYERS_SAMPLE)
set_case_binding(_color_workspace_preview_ja, "has_preview_image", "true")
_empty_preview_assertion = _color_workspace_preview_ja.index("has_preview_image=false")
del _color_workspace_preview_ja[_empty_preview_assertion - 1:_empty_preview_assertion + 1]
_color_workspace_preview_ja.extend([
    "--assert-state", "selected_layer=true",
    "--assert-state", "has_preview_image=true",
])
CASES["ws_color_preview_ja_1600"] = _color_workspace_preview_ja

for _locale, _labels in {
    "ja": ["その他のワークスペース", "シーン", "マスク"],
    "en": ["More Workspaces", "Scene", "Mask"],
}.items():
    for _width, _height in [(640, 480), (1600, 1000)]:
        _picker = [
            "measure", STUDIO, "--viewport", f"{_width}x{_height}",
            "--bindings", "home_page=false", "--bindings", "editor_page=true",
            "--bindings", f"ui_locale={_locale}", "--bindings", "is_default_workspace=false",
            "--bindings", "is_mask_workspace=true", "--bindings", "workspace_picker_open=true",
            "--assert-state", "workspace_picker_open=true", "--assert-no-missing-glyphs",
            "--assert-a11y-complete", "--output", "summary",
        ]
        for _label in _labels:
            _picker.extend(["--assert-text", _label])
        CASES[f"workspace_picker_{_locale}_{_width}"] = _picker

for _locale in ("ja", "en"):
    CASES[f"command_palette_narrow_{_locale}"] = [
        "measure", STUDIO, "--viewport", "640x480", "--bindings", "home_page=false",
        "--bindings", "editor_page=true", "--bindings", "narrow=true",
        "--bindings", "compact=true", "--bindings", "wide=false",
        "--bindings", f"ui_locale={_locale}",
        "--bindings", "modal_open=true", "--bindings", "command_palette_open=true",
        # AmeUI #573: CommandPalette does not expose its text/a11y nodes to amec yet.
        "--assert-state", "command_palette_open=true",
        "--assert-no-missing-glyphs",
        "--assert-a11y-complete", "--output", "summary",
    ]

for _locale, _scene, _empty, _browse in (
    ("ja", "シーンを開く", "対応するエフェクトがありません。", "エフェクトを探す"),
    ("en", "Open Scene Workspace", "No matching effect.", "Browse Effects"),
):
    _base = [
        "measure", STUDIO, "--viewport", "640x480", "--bindings", "home_page=false",
        "--bindings", "editor_page=true", "--bindings", f"ui_locale={_locale}",
        "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true",
        "--assert-no-missing-glyphs", "--assert-a11y-complete", "--output", "summary",
    ]
    CASES[f"effect_no_layer_route_{_locale}"] = _base + ["--assert-text", _scene, "--assert-no-clip", _scene]
    CASES[f"effect_no_match_route_{_locale}"] = _base + [
        "--bindings", "effect_search_has_query=true", "--bindings", "has_effect_catalog_items=false",
        "--assert-text", _empty, "--assert-text", _browse,
    ]
    _locked = "ロック中" if _locale == "ja" else "Locked"
    _locked_layers = json.loads(SCENE_LAYERS_SAMPLE if _locale == "ja" else SCENE_LAYERS_EN_SAMPLE)
    _locked_layers[0]["locked"] = True
    _locked_layers = json.dumps(_locked_layers, ensure_ascii=False)
    CASES[f"effect_locked_route_{_locale}"] = _base + [
        "--bindings", "selected_layer=true", "--bindings", "selected_layer_locked=true",
        "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true",
        "--bindings", f"scene_layers={_locked_layers}", "--bindings", "has_timeline_layers=true",
        "--bindings", f"timeline_layers={_locked_layers}",
        "--assert-text", _locked, "--assert-text", _scene, "--assert-no-clip", _scene,
    ]


for _case_args in CASES.values():
    _width = _height = None
    if "--viewport" in _case_args:
        try:
            _width, _height = map(int, _case_args[_case_args.index("--viewport") + 1].split("x"))
        except (ValueError, IndexError):
            pass
    elif "--width" in _case_args and "--height" in _case_args:
        _width = int(_case_args[_case_args.index("--width") + 1])
        _height = int(_case_args[_case_args.index("--height") + 1])
    if _width is None or _height is None:
        continue

    _tier = (
        "tiny" if _height < 500 else "short" if _height < 700
        else "medium" if _height < 860 else "tall" if _height < 980 else "full"
    )
    _responsive = {
        "compact": _width < 1300 or _height < 760,
        "narrow": _width < 950,
        "tiny_height": _height < 560,
        "home_hero_large": _width >= 600 and _height >= 700,
        "home_hero_xlarge": _width >= 850 and _height >= 860,
        "wide": _width >= 1500 and _height >= 850,
        "medium": _width >= 1240,
        "home_scroll_tier": _tier,
    }
    for _binding, _value in _responsive.items():
        set_case_binding(_case_args, _binding, str(_value).lower() if isinstance(_value, bool) else _value)
    if (
        _width <= 640 and _height < 500 and "editor_page=true" in _case_args
        and "--assert-no-missing-glyphs" not in _case_args
    ):
        _case_args.append("--assert-no-missing-glyphs")


# The minimum-size Home view should keep its fast new/open actions while still
# exposing the most recent project, avoiding an otherwise mostly empty page.
_home_recent_empty_en = list(CASES["home_min_640x480"])
set_case_binding(_home_recent_empty_en, "ui_locale", "en")
_home_recent_empty_en[_home_recent_empty_en.index("--assert-text") + 1] = "No recent projects"
_home_recent_empty_en.extend([
    "--assert-text", "New Project",
    "--assert-text", "Open Project",
])
CASES["home_tiny_empty_en_640"] = _home_recent_empty_en

_home_recent_populated_en = list(_home_recent_empty_en)
for _name, _value in (
    ("has_recent_1", "true"),
    ("recent_1_name", "Alpha"),
    ("recent_1_res", "1920 × 1080"),
    ("recent_1_layers", "4 layers"),
    ("recent_1_date", "Today"),
):
    set_case_binding(_home_recent_populated_en, _name, _value)
_recent_empty_assertion = _home_recent_populated_en.index("--assert-text")
del _home_recent_populated_en[_recent_empty_assertion:_recent_empty_assertion + 2]
_home_recent_populated_en.extend([
    "--assert-text", "Alpha",
    "--assert-text", "Resume  →",
])
CASES["home_tiny_recent_en_640"] = _home_recent_populated_en


# Property inspector probes must represent a real selected layer in both the
# scene list and timeline; type flags alone create an impossible UI state.
for _case_name, _layer_sample in (
    ("editor_1024_text", SCENE_LAYERS_SAMPLE),
    ("ws_text_ja_1600", SCENE_LAYERS_SAMPLE),
    ("prop_text_640", SCENE_LAYERS_SAMPLE),
    ("prop_shape_640", SCENE_SHAPE_SAMPLE),
    ("prop_composite_640", SCENE_3D_SAMPLE),
):
    _case_args = CASES[_case_name]
    for _name, _value in (
        ("selected_layer", "true"),
        ("selected_layer_locked", "false"),
        ("has_scene_layers", "true"),
        ("has_scene_layer_matches", "true"),
        ("scene_layers", _layer_sample),
        ("has_timeline_layers", "true"),
        ("timeline_layers", _layer_sample),
    ):
        set_case_binding(_case_args, _name, _value)


for _locale, _filter, _empty in (
    ("ja", "プロジェクトの欠損素材", "欠損素材はありません。"),
    ("en", "Missing in project", "No missing assets in this project."),
):
    for _viewport in ("640x480", "1600x1000"):
        CASES[f"missing_assets_empty_{_locale}_{_viewport}"] = [
            "measure", STUDIO, "--viewport", _viewport,
            "--bindings", f"ui_locale={_locale}", "--bindings", "home_page=false",
            "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false",
            "--bindings", "is_assets_workspace=true",
            "--bindings", "project_assets_missing_only=true",
            "--bindings", "has_project_assets=false",
            "--assert-text", _filter, "--assert-text", _empty, "--output", "summary",
        ]

for _locale, _start, _progress in (
    ("ja", "バッチ書き出しを開始", "バッチ書き出し 1/3"),
    ("en", "Start batch export", "Batch export 1/3"),
):
    CASES[f"batch_preview_{_locale}_1600"] = [
        "measure", STUDIO, "--viewport", "1600x1000",
        "--bindings", f"ui_locale={_locale}", "--bindings", "home_page=false",
        "--bindings", "export_page=true",
        "--bindings", "batch_preview_text=1920 × 1080 · -14 LUFS · /Users/editor/Projects/Launch/Launch_16x9.mp4\n1920 × 1080 · -24 LUFS · /Users/editor/Projects/Launch/Launch_master.mov\n1080 × 1920 · -14 LUFS · /Users/editor/Projects/Launch/Launch_9x16.mp4",
        "--assert-text", _start,
        "--output", "summary",
    ]
    CASES[f"batch_progress_{_locale}_640"] = [
        "measure", STUDIO, "--viewport", "640x480",
        "--bindings", f"ui_locale={_locale}", "--bindings", "home_page=false",
        "--bindings", "export_page=true", "--bindings", "render_running=true",
        "--bindings", f"batch_progress_label={_progress}",
        "--assert-text", _progress, "--output", "summary",
    ]

for _locale, _qc, _cancel in (
    ("ja", "現在のフレームを検査", "キャンセル"),
    ("en", "Check current frame", "Cancel"),
):
    for _viewport in ("640x480", "1600x1000"):
        for _running in (False, True):
            _export_case = [
                "measure", STUDIO, "--viewport", _viewport,
                "--bindings", f"ui_locale={_locale}",
                "--bindings", "home_page=false", "--bindings", "export_page=true",
                "--bindings", f"render_running={str(_running).lower()}",
                "--assert-text", _cancel if _running else _qc,
                "--assert-no-missing-glyphs", "--output", "summary",
            ]
            CASES[f"export_controls_{_locale}_{_viewport}_{_running}"] = _export_case

for _locale, _hint in (
    ("ja", "音声トラックを選択すると、音声編集ツールを使用できます。"),
    ("en", "Select an audio track."),
):
    for _viewport in ("640x480", "1600x1000"):
        _audio_case = list(CASES[f"ws_audio_{_locale}_640"])
        _audio_case[_audio_case.index("--viewport") + 1] = _viewport
        set_case_binding(_audio_case, "selected_is_audio", "false")
        _output_index = _audio_case.index("--output")
        _audio_case[_output_index:_output_index] = ["--assert-text", _hint]
        CASES[f"audio_selection_hint_{_locale}_{_viewport}"] = _audio_case

for _locale, _no_matches, _show_all in (
    ("ja", "一致するレイヤーがありません", "すべて表示"),
    ("en", "No matching layers", "Show All"),
):
    for _viewport in ("640x480", "1600x1000"):
        CASES[f"timeline_filter_empty_{_locale}_{_viewport}"] = [
            "measure", STUDIO, "--viewport", _viewport,
            "--bindings", f"ui_locale={_locale}",
            "--bindings", "home_page=false", "--bindings", "editor_page=true",
            "--bindings", "is_default_workspace=false",
            "--bindings", "is_timeline_workspace=true",
            "--bindings", "has_scene_layers=true",
            "--bindings", "has_scene_layer_matches=true",
            "--bindings", "has_timeline_layers=false",
            "--bindings", "timeline_filter_mode=audio",
            "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}",
            "--assert-text", _no_matches, "--assert-text", _show_all,
            "--assert-no-missing-glyphs", "--output", "summary",
        ]

# Effect-browser and parameter probes also show a selected layer in their panel.
# Give those editor screenshots a matching scene/timeline selection so the
# preview, layer list, and effect inspector do not contradict each other.
for _case_name, _case_args in CASES.items():
    _bindings = [
        _case_args[index + 1]
        for index, value in enumerate(_case_args[:-1])
        if value == "--bindings"
    ]
    _case_is_effect_probe = (
        _case_name.startswith("effect_") or _case_name.startswith("effect_stack_")
    )
    if (
        _case_is_effect_probe
        and not _case_name.startswith("effect_locked_route_")
        and "editor_page=true" in _bindings
        and "selected_layer=true" in _bindings
    ):
        for _name, _value in (
            ("selected_layer_locked", "false"),
            ("has_scene_layers", "true"),
            ("has_scene_layer_matches", "true"),
            ("scene_layers", SCENE_LAYERS_SAMPLE),
            ("has_timeline_layers", "true"),
            ("timeline_layers", SCENE_LAYERS_SAMPLE),
        ):
            set_case_binding(_case_args, _name, _value)

_STATUS_TOOL_LABELS_EN = {
    "select": "Selection",
    "hand": "Hand",
    "zoom": "Zoom",
    "text": "Type",
    "shape": "Shape",
    "pen": "Pen",
    "roto": "Roto Brush",
}
for _selected_tool, _label in _STATUS_TOOL_LABELS_EN.items():
    _tool_args = [
        "measure", STUDIO, "--width", "1600", "--height", "1000",
        "--bindings", "ui_locale=en", "--bindings", "home_page=false",
        "--bindings", "editor_page=true", "--bindings", "wide=true",
        "--bindings", "medium=true", "--bindings", "compact=false",
        "--bindings", "narrow=false", "--bindings", "home_scroll_tier=full",
    ]
    for _tool in _STATUS_TOOL_LABELS_EN:
        _tool_args.extend([
            "--bindings",
            f"selected_tool_{_tool}={str(_tool == _selected_tool).lower()}",
        ])
    _tool_args.extend([
        "--assert-text", _label, "--assert-no-missing-glyphs",
        "--assert-a11y-complete", "--output", "summary",
    ])
    CASES[f"status_tool_{_selected_tool}_en_1600"] = _tool_args

# Verify the layer-stack paste control's empty and populated clipboard states.
_effect_stack_paste_ready = list(CASES["effect_stack_actions_en_1600"])
_clipboard_binding = _effect_stack_paste_ready.index("has_layer_effect_clipboard=false")
_effect_stack_paste_ready[_clipboard_binding] = "has_layer_effect_clipboard=true"
_clipboard_assertion = _effect_stack_paste_ready.index("has_layer_effect_clipboard=false")
_effect_stack_paste_ready[_clipboard_assertion] = "has_layer_effect_clipboard=true"
CASES["effect_stack_paste_ready_en_1600"] = _effect_stack_paste_ready

# Keep the effect browser's bounded window covered with a full-size data set.
_effect_browser_full_catalog = list(CASES["effect_edit_ready_ja_1600"])
_effect_catalog_binding = next(
    index for index, value in enumerate(_effect_browser_full_catalog)
    if value.startswith("effect_browser_items=")
)
_effect_browser_full_catalog[_effect_catalog_binding] = (
    f"effect_browser_items={EFFECT_CATALOG_STRESS_SAMPLE}"
)
_effect_browser_full_catalog.extend(["--assert-text", "ぼかし (ブラー・光学)"])
CASES["effect_browser_full_ja_1600"] = _effect_browser_full_catalog


# The completeness audit only checks that interactive controls have some name.
# Animation workspace exposes one-sided AE easing (Shift+F9 / Ctrl+Shift+F9)
# as direct buttons next to Easy Ease (F9), in both locales and viewport tiers.
for _ease_locale, _ease_in, _ease_out in (
    ("ja", "イーズイン", "イーズアウト"),
    ("en", "Ease In", "Ease Out"),
):
    for _ease_width, _ease_height in ((1600, 1000), (640, 480)):
        _ease_args = [
            "measure", STUDIO,
            "--viewport", f"{_ease_width}x{_ease_height}",
            "--bindings", f"ui_locale={_ease_locale}",
            "--bindings", "home_page=false",
            "--bindings", "editor_page=true",
            "--bindings", "is_default_workspace=false",
            "--bindings", "is_animation_workspace=true",
            "--bindings", "selected_layer=true",
            "--bindings", "selected_layer_locked=false",
            "--bindings", "has_scene_layers=true",
            "--bindings", "has_timeline_layers=true",
            "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE if _ease_locale == 'ja' else SCENE_LAYERS_EN_SAMPLE}",
            "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE if _ease_locale == 'ja' else SCENE_LAYERS_EN_SAMPLE}",
            "--assert-text", _ease_in,
            "--assert-no-clip", _ease_in,
            "--assert-text", _ease_out,
            "--assert-no-clip", _ease_out,
            "--output", "summary",
        ]
        CASES[f"animation_ease_buttons_{_ease_locale}_{_ease_width}"] = _ease_args

# Contextual action coaching: the status bar turns high-frequency actions
# (keyframe easing, work-area presets, attribute clipboard) into visible,
# localized, bounded feedback pills at both editor width tiers.
for _coach_locale, _coach_messages in (
    (
        "ja",
        (
            "イージーイーズイン: 3 件のキーフレームに適用しました",
            "作業領域をレイヤーに合わせました: 20f – 79f",
            "レイヤーの開始点を 24f に設定しました: Shape Layer",
        ),
    ),
    (
        "en",
        (
            "Easy Ease In: applied to 3 keyframes",
            "Copied layer attributes: Shape Layer",
            "Layer in point set to 24f: Shape Layer",
        ),
    ),
):
    for _coach_variant, _coach_msg in enumerate(_coach_messages):
        _case_suffix = ("", "_extended", "_long")[min(_coach_variant, 2)]
        for _coach_width, _coach_height in ((1600, 1000), (640, 480)):
            CASES[f"status_action_coaching{_case_suffix}_{_coach_locale}_{_coach_width}"] = [
                "measure", STUDIO,
                "--viewport", f"{_coach_width}x{_coach_height}",
                "--bindings", f"ui_locale={_coach_locale}",
                "--bindings", "home_page=false",
                "--bindings", "editor_page=true",
                "--bindings", "asset_status_notice=true",
                "--bindings", f"asset_status_display={_coach_msg}",
                "--assert-text", _coach_msg,
                "--assert-no-clip", _coach_msg,
                "--assert-no-missing-glyphs",
                "--output", "summary",
            ]

# Actionable status toast: the coaching pill carries inline Undo / Redo buttons
# so a destructive action can be reversed from the feedback itself (Figma/PS style).
for _toast_locale, _toast_msg, _toast_undo, _toast_redo in (
    ("ja", "レイヤーを削除しました: Shape Layer", "元に戻す", "やり直す"),
    ("en", "Deleted layer: Shape Layer", "Undo", "Redo"),
):
    for _toast_width, _toast_height in ((1600, 1000), (640, 480)):
        CASES[f"status_actionable_toast_{_toast_locale}_{_toast_width}"] = [
            "measure", STUDIO,
            "--viewport", f"{_toast_width}x{_toast_height}",
            "--bindings", f"ui_locale={_toast_locale}",
            "--bindings", "home_page=false",
            "--bindings", "editor_page=true",
            "--bindings", "asset_status_notice=true",
            "--bindings", "can_undo=true",
            "--bindings", "can_redo=true",
            "--bindings", f"asset_status_display={_toast_msg}",
            "--assert-text", _toast_msg,
            "--assert-text", _toast_undo,
            "--assert-text", _toast_redo,
            "--assert-no-clip", _toast_msg,
            "--assert-no-missing-glyphs",
            "--output", "summary",
        ]

# One-click Unlock offer: when a coached rejection names a locked layer, the
# status toast swaps Undo/Redo for an inline Unlock button at both wide and
# compact tiers, keeping the message unclipped in both locales.
for _unlock_locale, _unlock_msg, _unlock_label in (
    ("ja", "ロック中のレイヤーは削除できません。", "ロック解除"),
    ("en", "Cannot delete a locked layer", "Unlock"),
):
    for _unlock_width, _unlock_height in ((1600, 1000), (640, 480)):
        CASES[f"status_unlock_offer_{_unlock_locale}_{_unlock_width}"] = [
            "measure", STUDIO,
            "--viewport", f"{_unlock_width}x{_unlock_height}",
            "--bindings", f"ui_locale={_unlock_locale}",
            "--bindings", "home_page=false",
            "--bindings", "editor_page=true",
            "--bindings", "asset_status_notice=true",
            "--bindings", "can_undo=true",
            "--bindings", "can_redo=true",
            "--bindings", "status_unlock_offer=true",
            "--bindings", f"asset_status_display={_unlock_msg}",
            "--assert-text", _unlock_msg,
            "--assert-text", _unlock_label,
            "--assert-no-clip", _unlock_msg,
            "--assert-no-missing-glyphs",
            "--assert-a11y-complete",
            "--output", "summary",
        ]

# One-click Select Layer offer: when a coached action is rejected for having no
# selection, the status toast swaps Undo/Redo for a Select Layer button.
for _sel_locale, _sel_msg, _sel_label in (
    ("ja", "コピーするレイヤーを選択してください", "レイヤーを選択"),
    ("en", "Select a layer to copy", "Select Layer"),
):
    for _sel_width, _sel_height in ((1600, 1000), (640, 480)):
        CASES[f"status_select_offer_{_sel_locale}_{_sel_width}"] = [
            "measure", STUDIO,
            "--viewport", f"{_sel_width}x{_sel_height}",
            "--bindings", f"ui_locale={_sel_locale}",
            "--bindings", "home_page=false",
            "--bindings", "editor_page=true",
            "--bindings", "asset_status_notice=true",
            "--bindings", "can_undo=true",
            "--bindings", "can_redo=true",
            "--bindings", "status_select_offer=true",
            "--bindings", f"asset_status_display={_sel_msg}",
            "--assert-text", _sel_msg,
            "--assert-text", _sel_label,
            "--assert-no-clip", _sel_msg,
            "--assert-no-missing-glyphs",
            "--assert-a11y-complete",
            "--output", "summary",
        ]

# Named History panel: lists named edits with the current entry highlighted.
for _hist_locale, _hist_title, _hist_hint, _hist_items, _hist_labels in (
    (
        "ja",
        "履歴",
        "このセッションの名前付き編集へジャンプ",
        '[{"id": "0", "label": "初期状態", "current": false}, {"id": "1", "label": "レイヤーを追加", "current": false}, {"id": "2", "label": "レイヤーを複製", "current": true}]',
        ("初期状態", "レイヤーを追加", "レイヤーを複製"),
    ),
    (
        "en",
        "History",
        "Jump to any named edit in this session",
        '[{"id": "0", "label": "Initial State", "current": false}, {"id": "1", "label": "Add Layer", "current": false}, {"id": "2", "label": "Duplicate Layer", "current": true}]',
        ("Initial State", "Add Layer", "Duplicate Layer"),
    ),
):
    for _hist_width, _hist_height in ((1600, 1000), (640, 480)):
        _hist = [
            "measure", STUDIO,
            "--viewport", f"{_hist_width}x{_hist_height}",
            "--bindings", "home_page=false",
            "--bindings", "editor_page=true",
            "--bindings", f"ui_locale={_hist_locale}",
            "--bindings", "modal_open=true",
            "--bindings", "history_panel_open=true",
            "--bindings", "has_history_items=true",
            "--bindings", f"history_items={_hist_items}",
            "--assert-state", "history_panel_open=true",
            "--assert-text", _hist_title,
            "--assert-text", _hist_hint,
            "--assert-no-clip", _hist_hint,
            "--assert-no-missing-glyphs",
            "--assert-a11y-complete",
            "--output", "summary",
        ]
        if _hist_width == 640:
            _hist += [
                "--bindings", "narrow=true",
                "--bindings", "compact=true",
                "--bindings", "wide=false",
            ]
        for _label in _hist_labels:
            _hist.extend(["--assert-text", _label])
        CASES[f"history_panel_{_hist_locale}_{_hist_width}"] = _hist

# Hand-feel gates: frame pacing, click dispatch latency, drag stability,
# scroll sweep and scale/theme/unfocused robustness. Budgets match the
# run_feel_audit.py scorecard so both harnesses agree on regressions.
CASES["editor_feel_bench_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--bench-frames", "15", "--max-p95-ms", "320", "--assert-no-jitter",
    "--output", "summary",
]
CASES["editor_feel_bench_640"] = [
    "measure", STUDIO, "--viewport", "640x480",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--bench-frames", "15", "--max-p95-ms", "270", "--assert-no-jitter",
    "--output", "summary",
]
CASES["editor_feel_click_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--click", "タイムライン", "--max-click-dispatch-ms", "90", "--assert-no-jitter",
    "--output", "summary",
]
CASES["editor_feel_drag_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--drag", "760,652->1100,652", "--drag-steps", "40", "--assert-no-jitter",
    "--output", "summary",
]
CASES["editor_feel_scroll_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--sweep-scroll", "--output", "summary",
]
CASES["editor_feel_scale200_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--scale", "2.0", "--output", "summary",
]
CASES["editor_feel_theme_light_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--system-theme", "light", "--output", "summary",
]
CASES["editor_feel_unfocused_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--window-focused", "false", "--output", "summary",
]
CASES["home_feel_bench_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--bench-frames", "15", "--max-p95-ms", "230", "--assert-no-jitter",
    "--output", "summary",
]
CASES["home_feel_click_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    "--click", "作成", "--max-click-dispatch-ms", "60", "--assert-no-jitter",
    "--output", "summary",
]
_POP_LAYER_BASE = {
    "label": "Blue", "indent": "", "selected": False, "align_selected": False,
    "has_children": False, "collapsed": False, "visible": True, "locked": False,
    "solo": False, "motion_blur": False, "has_audio": False, "audio_muted": False,
    "blend_mode": "Normal", "track_matte": "None", "kind": "テキスト", "kind_label": "テキスト",
}
_POP_LAYERS_JSON = json.dumps(
    [dict(_POP_LAYER_BASE, id=f"pop_l{i}", name=f"Layer {i} レイヤー", selected=(i == 0)) for i in range(12)],
    ensure_ascii=False,
)
_POP_CASE_BINDINGS = [
    "--bindings", "home_page=false", "--bindings", "editor_page=true",
    "--bindings", "has_scene_layers=true", "--bindings", "has_timeline_layers=true",
    "--bindings", "has_scene_layer_matches=true",
    "--bindings", f"timeline_layers={_POP_LAYERS_JSON}",
    "--bindings", f"scene_layers={_POP_LAYERS_JSON}",
]
CASES["editor_populated_bench_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    *_POP_CASE_BINDINGS,
    # 460 ms on the shared multi-worker matrix; the single-run feel audit keeps
    # the tighter 420 ms budget (isolated p95 ~370 ms).
    "--bench-frames", "15", "--max-p95-ms", "460", "--assert-no-jitter",
    "--output", "summary",
]
CASES["editor_populated_click_1600"] = [
    "measure", STUDIO, "--viewport", "1600x1000",
    *_POP_CASE_BINDINGS,
    "--click", "タイムライン", "--max-click-dispatch-ms", "135", "--assert-no-jitter",
    "--output", "summary",
]

# Also pin the localized accessible names on the effect search result buttons.
A11Y_CONTRACTS = (
    ("effect_result_a11y_ja_640", "effect_search_expanded_ja_640", "ぼかし (ブラー・光学)"),
    ("effect_result_a11y_en_640", "effect_search_expanded_en_640", "Blur (Blur & Optics)"),
)

HIDDEN_ACTION_CONTRACTS = (
    ("home_export_hidden_ja_640", "home_min_640x480", "書き出し"),
    ("home_export_hidden_en_640", "home_tiny_empty_en_640", "Export"),
    ("setup_export_hidden_ja_640", "setup_new_project_ja_640", "書き出し"),
    ("setup_export_hidden_en_640", "setup_new_project_en_640", "Export"),
)


def run_case(item):
    name, args = item
    t0 = time.time()
    run_args = args.copy()
    if args[0] == "measure":
        width = height = None
        for index, value in enumerate(args):
            if value == "--width" and index + 1 < len(args):
                width = int(args[index + 1])
            elif value == "--height" and index + 1 < len(args):
                height = int(args[index + 1])
            elif value == "--viewport" and index + 1 < len(args):
                width, height = (int(part) for part in args[index + 1].split("x", 1))
        if width is not None and height is not None:
            responsive = {
                "compact": width < 1300 or height < 760,
                "narrow": width < 950,
                "tiny_height": height < 560,
                "home_hero_large": width >= 600 and height >= 700,
                "home_hero_xlarge": width >= 850 and height >= 860,
                "medium": width >= 1240,
                "wide": width >= 1500 and height >= 850,
                "home_scroll_tier": (
                    "tiny" if height < 500 else
                    "short" if height < 700 else
                    "medium" if height < 860 else
                    "tall" if height < 980 else "full"
                ),
            }
            explicit = set()
            for index, value in enumerate(args[:-1]):
                if value == "--bindings" and "=" in args[index + 1]:
                    explicit.add(args[index + 1].split("=", 1)[0])
            for key, value in responsive.items():
                if key not in explicit:
                    run_args.extend(["--bindings", f"{key}={str(value).lower() if isinstance(value, bool) else value}"])
        run_args.extend(["--assert-no-missing-glyphs", "--assert-a11y-complete"])
    proc = subprocess.run([AMEC] + run_args, capture_output=True, text=True, timeout=120)
    elapsed = round(time.time() - t0, 2)
    result = {"rc": proc.returncode, "sec": elapsed}
    if args[0] == "measure" and proc.returncode == 0:
        data = json.loads(proc.stdout)
        vp = data["viewports"][0]
        result["passed"] = data.get("passed")
        result["clipped_text_pixels"] = vp.get("clipped_text_pixels")
        result["layout_overflows"] = vp.get("layout_overflows")
        result["missing_glyphs"] = vp.get("missing_glyphs")
        result["node_count"] = vp.get("node_count")
        result["within_minimum_window_size"] = vp.get("within_minimum_window_size", True)
        for assertion in vp.get("quality_assertions", []) or data.get("assertions", []):
            if assertion.get("kind") == "frame_benchmark":
                result["p50_ms"] = round(assertion.get("p50_ms", 0.0), 2)
                result["p95_ms"] = round(assertion.get("p95_ms", 0.0), 2)
        result["passed"] = (
            result["passed"] is True
            and result["missing_glyphs"] == 0
            # AmeUI #255: this audit currently flags visible Button/IconButton
            # labels as clipped. Keep the pixel count in results, but do not
            # use it as a gate until the upstream false positive is fixed.
            # Below-minimum widths remain useful for clipping/glyph stress.
            # The command palette has a dedicated 480px case and must still fit.
            and (
                result["layout_overflows"] == 0
                or (
                    not result["within_minimum_window_size"]
                    and name != "cmd_palette_480"
                )
            )
            and ("--bench-frames" not in args or result.get("p95_ms", 0) > 0)
        )
        if vp.get("overflow_details"):
            result["top_overflows"] = [
                f"{d.get('label')}(+{d.get('overflow_x', 0)}x,{d.get('overflow_y', 0)}y)"
                for d in vp["overflow_details"][:3]
            ]
    else:
        result["msg"] = (proc.stderr or proc.stdout).strip()[:240]
    return name, result


def run_a11y_contract(item):
    name, source_case, expected_label = item
    args = list(CASES[source_case])
    if "--output" in args:
        args[args.index("--output") + 1] = "json"
    args.extend(["--dump-a11y", "--assert-a11y-complete", "--assert-no-missing-glyphs"])
    t0 = time.time()
    try:
        proc = subprocess.run([AMEC] + args, capture_output=True, text=True, timeout=120)
    except subprocess.TimeoutExpired:
        return name, {"rc": 124, "sec": round(time.time() - t0, 2), "passed": False, "msg": "AmeC timed out"}
    elapsed = round(time.time() - t0, 2)
    result = {"rc": proc.returncode, "sec": elapsed, "passed": False}
    if proc.returncode != 0:
        result["msg"] = (proc.stderr or proc.stdout).strip()[:240]
        return name, result
    try:
        data = json.loads(proc.stdout)
    except json.JSONDecodeError as error:
        result["msg"] = f"invalid AmeC JSON: {error}"
        return name, result
    audit = data.get("a11y_audit", {})
    matches = [
        node for node in audit.get("nodes", [])
        if node.get("interactive") is True
        and node.get("role") == "Button"
        and node.get("label") == expected_label
    ]
    result["interactive_nodes"] = audit.get("interactive_nodes")
    result["expected_label"] = expected_label
    result["matching_buttons"] = len(matches)
    # The JSON format does not expose the same aggregate `passed` flag as the
    # summary format. Requested CLI assertions are authoritative here; the
    # normal matrix case supplies the layout/overflow gates for this screen.
    result["passed"] = len(matches) == 1
    if not result["passed"]:
        result["msg"] = "expected exactly one localized effect-result button in the accessibility tree"
    return name, result


def run_hidden_action_contract(item):
    name, source_case, hidden_label = item
    args = list(CASES[source_case])
    if "--output" in args:
        args[args.index("--output") + 1] = "json"
    args.extend(["--dump-a11y", "--assert-a11y-complete", "--assert-no-missing-glyphs"])
    t0 = time.time()
    try:
        proc = subprocess.run([AMEC] + args, capture_output=True, text=True, timeout=120)
    except subprocess.TimeoutExpired:
        return name, {"rc": 124, "sec": round(time.time() - t0, 2), "passed": False, "msg": "AmeC timed out"}
    elapsed = round(time.time() - t0, 2)
    result = {"rc": proc.returncode, "sec": elapsed, "passed": False}
    if proc.returncode != 0:
        result["msg"] = (proc.stderr or proc.stdout).strip()[:240]
        return name, result
    try:
        data = json.loads(proc.stdout)
    except json.JSONDecodeError as error:
        result["msg"] = f"invalid AmeC JSON: {error}"
        return name, result
    matches = [
        node for node in data.get("a11y_audit", {}).get("nodes", [])
        if node.get("interactive") is True
        and node.get("role") == "Button"
        and node.get("label") == hidden_label
    ]
    result["hidden_label"] = hidden_label
    result["matching_buttons"] = len(matches)
    result["passed"] = not matches
    if matches:
        result["msg"] = "action expected to be absent is still an interactive button"
    return name, result


def main():
    t_start = time.time()
    # 4 workers on the shared QEMU builder inflate software layout/record frame
    # p95 by ~15% (two bench cases false-fail despite ~12-16% isolated headroom).
    # 3 workers keeps the tight budgets honest; override via AMEC_MATRIX_WORKERS.
    workers = int(os.environ.get("AMEC_MATRIX_WORKERS", min(3, os.cpu_count() or 3)))
    with tempfile.TemporaryDirectory() as scratch, concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
        cases = dict(CASES)
        cases["aot_bytecode"] = ["build", STUDIO, "--target", "bytecode", "-o", os.path.join(scratch, "studio.amec")]
        jobs = [ex.submit(run_case, item) for item in cases.items()]
        jobs.extend(ex.submit(run_a11y_contract, item) for item in A11Y_CONTRACTS)
        jobs.extend(ex.submit(run_hidden_action_contract, item) for item in HIDDEN_ACTION_CONTRACTS)
        results = [job.result() for job in jobs]
    result_by_name = dict(results)
    moderate_catalog = result_by_name.get("effect_edit_ready_ja_1600", {})
    full_catalog = result_by_name.get("effect_browser_full_ja_1600", {})
    moderate_nodes = moderate_catalog.get("node_count")
    full_nodes = full_catalog.get("node_count")
    if moderate_nodes is not None and full_nodes is not None:
        node_delta = full_nodes - moderate_nodes
        full_catalog["effect_catalog_node_delta"] = node_delta
        full_catalog["effect_catalog_virtualization_passed"] = node_delta <= 32
        full_catalog["passed"] = (
            full_catalog.get("passed") is True
            and full_catalog["effect_catalog_virtualization_passed"]
        )
    else:
        full_catalog["effect_catalog_virtualization_passed"] = False
        full_catalog["passed"] = False
    print(f"Matrix finished in {time.time() - t_start:.2f}s using {workers} workers")
    for name, res in results:
        print(f"{name}: {json.dumps(res, ensure_ascii=False)}")
    if any(res["rc"] != 0 or not res.get("passed", True) for _, res in results):
        sys.exit(1)


if __name__ == "__main__":
    main()
