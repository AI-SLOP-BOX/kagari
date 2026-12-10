#!/usr/bin/env python3
import concurrent.futures
import json
import os
import subprocess
import sys
import time

AMEC = os.environ.get("AMEC_BIN", "/home/aislopbox/AmeUI/target/debug/amec")
STUDIO = sys.argv[1] if len(sys.argv) > 1 else "/home/aislopbox/kagari-linux-check/src/ui/ame/kagari_studio.ame"

SCENE_LAYERS_SAMPLE = json.dumps([
    {"id": "l1", "name": "メインタイトル・ネオン発光テキスト (縦書き)", "kind": "Text", "kind_label": "Text", "label": "Red", "indent": "", "selected": True, "align_selected": True, "has_children": True, "collapsed": False, "visible": True, "locked": False, "solo": False, "motion_blur": True, "has_audio": True, "audio_muted": False, "blend_mode": "Screen", "track_matte": "AlphaMatte"},
], ensure_ascii=False)
EFFECT_ITEMS_SAMPLE = json.dumps([
    {"id": "e1", "name": "Glow Pro (光学グロー)", "kind": "glow", "enabled": True, "selected": True, "can_move_up": False, "can_move_down": True},
], ensure_ascii=False)
EFFECT_PARAMS_SAMPLE = json.dumps([
    {"id": "p1", "label": "しきい値 (Threshold)", "value": "0.65", "unit": "%", "normalized": 0.65, "is_numeric": True},
], ensure_ascii=False)

CASES = {
    "home_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--output", "summary"],
    "home_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--output", "summary"],
    "home_900x600": ["measure", STUDIO, "--width", "900", "--height", "600", "--output", "summary"],
    "editor_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--output", "summary"],
    "editor_perf_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bench-frames", "15", "--assert-no-jitter", "--output", "summary"],
    "editor_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--output", "summary"],
    "editor_1024x768": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--output", "summary"],
    "editor_900x600": ["measure", STUDIO, "--width", "900", "--height", "600", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--output", "summary"],
    "editor_1024_text": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_content=true", "--bindings", "selected_is_text=true", "--output", "summary"],
    "editor_1024_color": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_color_workspace=true", "--output", "summary"],
    "editor_1024_scene": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "medium=false", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_scene_workspace=true", "--bindings", "has_scene_layers=true", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    "pop_editor_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "has_scene_layers=true", "--bindings", "has_scene_layer_matches=true", "--bindings", "has_timeline_layers=true", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}", "--output", "summary"],
    "pop_effects_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "has_effect_items=true", "--bindings", "has_selected_effect=true", "--bindings", "has_effect_parameters=true", "--bindings", f"effect_items={EFFECT_ITEMS_SAMPLE}", "--bindings", f"effect_parameters={EFFECT_PARAMS_SAMPLE}", "--output", "summary"],
    "command_palette_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "command_palette_open=true", "--output", "summary"],
    "settings_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "settings_page=true", "--output", "summary"],
    "settings_1024x768": ["measure", STUDIO, "--width", "1024", "--height", "768", "--bindings", "settings_page=true", "--output", "summary"],
    "settings_900x600": ["measure", STUDIO, "--width", "900", "--height", "600", "--bindings", "settings_page=true", "--output", "summary"],
    "export_en_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "ui_locale=en", "--bindings", "home_page=false", "--bindings", "export_page=true", "--output", "summary"],
    "scale_200_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--scale", "2.0", "--output", "summary"],
    "scale_125_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--scale", "1.25", "--output", "summary"],
    "theme_light_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--system-theme", "light", "--output", "summary"],
    "min_size_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "narrow=true", "--output", "summary"],
    "editor_narrow_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--output", "summary"],
    "ws_text_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_text_workspace=true", "--bindings", "selected_is_text=true", "--output", "summary"],
    "ws_color_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_color_workspace=true", "--output", "summary"],
    "ws_effects_ja_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--output", "summary"],
    "ws_scene_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "is_default_workspace=false", "--bindings", "is_scene_workspace=true", "--output", "summary"],
    "docs_detail_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "documents_page=true", "--bindings", "docs_detail_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "export_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "export_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--bindings", "render_running=true", "--output", "summary"],
    "cmd_palette_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "command_palette_open=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "settings_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "settings_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "confirm_exit_1600": ["measure", STUDIO, "--width", "1600", "--height", "1000", "--bindings", "exit_confirm_open=true", "--bindings", "project_is_dirty=true", "--output", "summary"],
    "confirm_layer_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "layer_remove_confirm_open=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "prop_text_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_content=true", "--bindings", "selected_is_text=true", "--bindings", "text_animator_present=true", "--output", "summary"],
    "prop_shape_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_content=true", "--bindings", "selected_is_shape=true", "--bindings", "selected_is_sized_shape=true", "--bindings", "selected_is_star=true", "--bindings", "shape_trim_enabled=true", "--bindings", "shape_repeater_enabled=true", "--output", "summary"],
    "prop_composite_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "properties_section_transform=false", "--bindings", "properties_section_composite=true", "--bindings", "selected_is_3d=true", "--bindings", "has_layer_masks=true", "--output", "summary"],
    "tl_flowchart_640": ["measure", STUDIO, "--width", "640", "--height", "480", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "timeline_view_flowchart=true", "--bindings", "in_sub_composition=true", "--bindings", "composition_breadcrumb=Main Comp / SubComp 1", "--output", "summary"],
    "small_480_home": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "small_480_editor_layers": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "wide=false", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "has_timeline_layers=true", "--bindings", f"timeline_layers={SCENE_LAYERS_SAMPLE}", "--bindings", f"scene_layers={SCENE_LAYERS_SAMPLE}", "--bindings", "has_scene_layers=true", "--output", "summary"],
    "small_480_effects": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "home_page=false", "--bindings", "editor_page=true", "--bindings", "compact=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--bindings", "is_default_workspace=false", "--bindings", "is_effects_workspace=true", "--bindings", "has_effect_items=true", "--bindings", f"effect_items={EFFECT_ITEMS_SAMPLE}", "--output", "summary"],
    "small_480_export": ["measure", STUDIO, "--width", "480", "--height", "360", "--bindings", "home_page=false", "--bindings", "export_page=true", "--bindings", "narrow=true", "--bindings", "wide=false", "--output", "summary"],
    "aot_bytecode": ["build", STUDIO, "--target", "bytecode", "-o", "/tmp/kagari_probe_matrix.amec"],
}


def run_case(item):
    name, args = item
    t0 = time.time()
    run_args = args + (["--assert-no-missing-glyphs"] if args[0] == "measure" else [])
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
        for assertion in data.get("assertions", []):
            if assertion.get("kind") == "frame_benchmark":
                result["p50_ms"] = round(assertion.get("p50_ms", 0.0), 2)
                result["p95_ms"] = round(assertion.get("p95_ms", 0.0), 2)
        if vp.get("overflow_details"):
            result["top_overflows"] = [
                f"{d.get('label')}(+{d.get('overflow_x', 0)}x,{d.get('overflow_y', 0)}y)"
                for d in vp["overflow_details"][:3]
            ]
    else:
        result["msg"] = (proc.stderr or proc.stdout).strip()[:240]
    return name, result


def main():
    t_start = time.time()
    workers = min(4, os.cpu_count() or 4)
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
        results = list(ex.map(run_case, CASES.items()))
    print(f"Matrix finished in {time.time() - t_start:.2f}s using {workers} workers")
    for name, res in results:
        print(f"{name}: {json.dumps(res, ensure_ascii=False)}")


if __name__ == "__main__":
    main()
