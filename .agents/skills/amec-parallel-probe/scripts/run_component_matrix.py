#!/usr/bin/env python3
"""Per-component isolated `amec measure` probe for every zero-arg component in src/ui/ame."""
import concurrent.futures
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

AMEC = os.environ.get("AMEC_BIN", "/home/aislopbox/AmeUI/target/debug/amec")
ROOT = sys.argv[1] if len(sys.argv) > 1 else "/home/aislopbox/kagari-linux-check/src/ui/ame"


def size_for(name, rel):
    if rel.startswith("components/settings/"):
        return (560, 720, True)
    if name in (
        "AppBar", "ToolBar", "StatusBar", "WorkspaceTabs", "TimelinePanel", "TimelineRows",
        "TimelineRuler", "TimelineMarkers", "LayerMarkerTrackList", "FlowchartPanel",
        "GraphEditorPanel", "AudioMixerPanel", "TimeRemapPanel", "AnimationPanel",
        "CompositionViewerPanel", "CompositionHeader", "CompositionSelector",
        "CompositionPanel", "CompositionPreview", "CompositionSettingsPanel",
        "CompositionBasicSettings", "CompositionColorSettings", "CompositionPreviewSettings",
        "CompositionRenderSettings",
    ):
        return (720, 560, True)
    if name in (
        "HomePanel", "HomeMainColumn", "HomeHeader", "RecentCardsGrid", "QuickStartTemplates",
        "HomeShowcaseSection", "HomeFooter", "ProjectsPanel", "ActivityPanel", "DocumentsPanel",
        "DocsDetailPanel", "ProjectSetupPanel", "ExportPanel", "ExportCards", "SettingsPanel",
        "WorkArea", "AppScreen", "MainContent",
    ):
        return (960, 680, False)
    if "Modal" in name or name in ("SettingsHeader", "SettingsFooter", "SettingsPages", "SettingsCompactNav"):
        return (560, 480, False)
    if name == "HomeNavRail":
        return (260, 520, False)
    if name == "SettingsSidebar" or name.endswith("Nav"):
        return (230, 520, False)
    return (320, 720, True)


POP_BINDS = {
    "selected_layer": "true",
    "selected_is_3d": "true",
    "selected_is_camera": "true",
    "selected_camera_dof_enabled": "true",
    "selected_is_light": "true",
    "selected_light_is_spot": "true",
    "selected_is_text": "true",
    "selected_is_shape": "true",
    "selected_is_sized_shape": "true",
    "selected_is_rectangle": "true",
    "selected_is_star": "true",
    "selected_is_polygon": "true",
    "selected_shape_solid": "true",
    "selected_shape_gradient": "true",
    "shape_trim_enabled": "true",
    "shape_repeater_enabled": "true",
    "selected_is_particle": "true",
    "emitter_shape_circle": "true",
    "selected_is_video": "true",
    "selected_is_image": "true",
    "selected_is_audio": "true",
    "selected_is_precomp": "true",
    "selected_time_remap": "true",
    "video_posterize_present": "true",
    "video_posterize_enabled": "true",
    "text_animator_present": "true",
    "text_animator_enabled": "true",
    "has_text_animator_parameters": "true",
    "has_text_font_families": "true",
    "selected_has_track_matte": "true",
    "has_layer_masks": "true",
    "has_tracker_items": "true",
    "has_layer_style_parameters": "true",
    "has_ofx_params": "true",
    "has_effect_items": "true",
    "has_selected_effect": "true",
    "has_effect_parameters": "true",
    "has_effect_catalog_items": "true",
    "effect_search": "glow",
    "has_selected_effect_color": "true",
    "has_animation_preset_items": "true",
    "has_scene_layers": "true",
    "has_scene_layer_matches": "true",
    "has_timeline_layers": "true",
    "has_parent_candidates": "true",
    "selected_layer_has_parent": "true",
    "has_audio_tracks": "true",
    "has_timeline_markers": "true",
    "has_selected_timeline_marker": "true",
    "has_layer_markers": "true",
    "has_selected_layer_marker": "true",
    "has_scene_assets": "true",
    "has_project_assets": "true",
    "has_selected_project_asset": "true",
    "has_graph_channels": "true",
    "graph_has_keyframes": "true",
    "has_multiple_compositions": "true",
    "in_sub_composition": "true",
    "composition_breadcrumb": "Main Comp / SubComp 1",
    "engine_hub_expanded": "true",
    "git_initialized": "true",
    "git_branch": "main",
    "git_dirty": "true",
    "has_git_commits": "true",
    "has_openfx_plugins": "true",
    "openfx_status": "1 件の OpenFX バンドルを検出しました。",
    "has_frei0r_plugins": "true",
    "frei0r_status": "1 件の Frei0r プラグインを検出しました。",
    "aegp_status": "AEGP C-ABI セルフテスト成功 (PF_Cmd_RENDER 4x4 ARGB32 OK)",
    "has_shortcut_items": "true",
    "has_recent_1": "true",
    "recent_1_name": "Cyberpunk Intro 2026",
    "recent_1_res": "3840x2160",
    "recent_1_layers": "24件",
    "recent_1_date": "2時間前",
    "has_project_matches": "true",
    "project_has_selection": "true",
    "project_selection_label": "Cyberpunk Intro 2026",
    "layer_proxy_has_file": "true",
    "layer_proxy_path_set": "true",
    "layer_proxy_can_generate": "true",
    "proxy_generation_active": "true",
    "proxy_status": "プロキシ生成中 42%",
    "scene_layers": json.dumps([{"id": "l1", "name": "メインタイトル・ネオン発光テキスト", "kind": "テキスト", "label": "赤", "indent": "", "selected": True, "align_selected": True, "has_children": True, "collapsed": False, "visible": True, "locked": False, "solo": False, "motion_blur": True, "has_audio": True, "audio_muted": False, "blend_mode": "Screen", "track_matte": "AlphaMatte"}], ensure_ascii=False),
    "timeline_layers": json.dumps([{"id": "l1", "name": "メインタイトル・ネオン発光テキスト", "kind": "テキスト", "label": "赤", "indent": "", "selected": True, "align_selected": True, "has_children": True, "collapsed": False, "visible": True, "locked": False, "solo": False, "motion_blur": True, "has_audio": True, "audio_muted": False, "blend_mode": "Screen", "track_matte": "AlphaMatte"}], ensure_ascii=False),
    "parent_candidates": json.dumps([{"id": "p1", "name": "Null Controller 01", "selected": True}], ensure_ascii=False),
    "effect_items": json.dumps([{"id": "e1", "name": "Glow Pro (光学グロー)", "kind": "glow", "enabled": True, "selected": True, "can_move_up": True, "can_move_down": True}], ensure_ascii=False),
    "effect_catalog_items": json.dumps([{"id": "c1", "label": "Glow Pro (光学グロー)"}], ensure_ascii=False),
    "effect_parameters": json.dumps([{"id": "ep1", "label": "拡散半径", "value": "24.0", "unit": "px", "normalized": 0.5, "is_numeric": True}], ensure_ascii=False),
    "text_animator_parameters": json.dumps([{"id": "tp1", "label": "開始位置", "value": "15", "unit": "%", "normalized": 0.15, "is_numeric": True}], ensure_ascii=False),
    "text_font_families": json.dumps([{"id": "f1", "name": "Hiragino Sans", "selected": True}], ensure_ascii=False),
    "layer_style_items": json.dumps([{"id": "ls1", "label": "ドロップシャドウ", "enabled": True}], ensure_ascii=False),
    "layer_style_parameters": json.dumps([{"id": "lsp1", "label": "距離", "value": "12", "unit": "px", "normalized": 0.4, "is_numeric": True}], ensure_ascii=False),
    "ofx_param_items": json.dumps([{"id": "ox1", "name": "GlowIntensity", "param_type": "Double"}], ensure_ascii=False),
    "animation_preset_items": json.dumps([{"id": "ap1", "label": "フェードイン・スライド", "category": "Text"}], ensure_ascii=False),
    "audio_tracks": json.dumps([{"id": "a1", "name": "BGM_Master_48kHz.wav", "source_kind": "Audio", "selected": True, "locked": False, "solo": False, "muted": False, "has_volume": True, "volume": "-3.5", "keyframe_here": True}], ensure_ascii=False),
    "timeline_markers": json.dumps([{"id": "m1", "label": "サビ開始", "time": "00:00:04:00", "selected": True}], ensure_ascii=False),
    "layer_markers": json.dumps([{"id": "lm1", "label": "ビート1", "time": "00:00:01:12", "selected": True}], ensure_ascii=False),
    "matte_source_layers": json.dumps([{"id": "ms1", "name": "Luma Matte Shape", "selected": True}], ensure_ascii=False),
    "layer_masks": json.dumps([{"id": "mk1", "name": "Mask 1", "selected": True, "enabled": True, "mode": "加算", "inverted": False}], ensure_ascii=False),
    "tracker_items": json.dumps([{"id": "tr1", "name": "Tracker 1", "points_count": "4", "selected": True}], ensure_ascii=False),
    "tracker_target_layers": json.dumps([{"id": "tt1", "name": "Null Target 1", "selected": True}], ensure_ascii=False),
    "scene_assets": json.dumps([{"id": "sa1", "name": "bg_cyberpunk_4k.mov", "kind": "動画", "source": "1920x1080 30fps", "source_path": "/tmp/bg.mov", "selected": True, "locked": False, "missing": True}], ensure_ascii=False),
    "project_assets": json.dumps([{"id": "pa1", "name": "bg_cyberpunk_4k.mov", "kind": "動画", "source": "1920x1080", "usage_count": "2回使用", "parent_path": "/", "missing": False, "placeable": True, "is_folder": False, "is_composition": False, "removable": True, "selected": True}], ensure_ascii=False),
    "composition_items": json.dumps([{"id": "cp1", "name": "Main Comp", "selected": True}, {"id": "cp2", "name": "SubComp 1", "selected": False}], ensure_ascii=False),
    "graph_channels": json.dumps([{"id": "gc1", "label": "位置 X", "selected": True}], ensure_ascii=False),
    "graph_parameter_items": json.dumps([{"id": "gp1", "label": "不透明度", "selected": False}], ensure_ascii=False),
    "recent_project_items": json.dumps([{"path": "/p1", "name": "Cyberpunk Intro 2026", "info": "3コンポ · 24レイヤー", "specs": "4K · 60fps", "location": "~/Projects/Cyberpunk", "date": "2026-11-26", "selected": True}], ensure_ascii=False),
    "project_items": json.dumps([{"path": "/p1", "name": "Cyberpunk Intro 2026", "info": "3コンポ · 24レイヤー", "specs": "4K · 60fps", "location": "~/Projects/Cyberpunk", "date": "2026-11-26", "selected": True}], ensure_ascii=False),
    "openfx_plugins": json.dumps([{"name": "Sapphire Glow", "path": "/Library/OFX/Plugins/Sapphire.ofx.bundle", "status": "検出済み (読込可能)"}], ensure_ascii=False),
    "frei0r_plugins": json.dumps([{"name": "glow", "path": "/usr/lib/frei0r-1/glow.so", "status": "検出済み (f0r_* 読込可能)"}], ensure_ascii=False),
    "shortcut_items": json.dumps([{"id": "save_project", "category": "ファイル", "label": "プロジェクトを保存（編集画面）", "keys": "Ctrl+S"}], ensure_ascii=False),
    "git_commits": json.dumps([{"hash": "abc123456789", "short_hash": "abc1234", "subject": "feat: vertical text & 10-bit export", "date": "2026-11-26"}], ensure_ascii=False),
}


def main():
    studio_src = open(f"{ROOT}/kagari_studio.ame").read()
    imports = re.findall(r'^\s*import\s+"([^"]+)";', studio_src, re.M)
    import_lines = "\n".join(f'  import "{ROOT}/{imp}";' for imp in imports)

    components = []
    for path in sorted(glob.glob(f"{ROOT}/components/**/*.ame", recursive=True)):
        rel = os.path.relpath(path, ROOT)
        for m in re.finditer(r'^\s*component\s+([A-Za-z0-9_]+)\s*\(\s*\)\s*\{', open(path).read(), re.M):
            components.append((m.group(1), rel))

    bind_args = []
    for k, v in POP_BINDS.items():
        bind_args += ["--bindings", f"{k}={v}"]

    out_dir = tempfile.mkdtemp(prefix="kagari_comp_probe_")
    try:
        def probe_one(item):
            name, rel = item
            w, h, wrap_scroll = size_for(name, rel)
            ame_path = os.path.join(out_dir, f"probe_{name}.ame")
            body = f"ScrollView(2400) {{ {name}() }}" if wrap_scroll else f"{name}()"
            src = f"""app Probe_{name} {{
  window {{ title: "Probe {name}" size: {w}, {h} min_size: 160, 120 }}
  theme dark;
  material GlassCard {{ kind: liquid_glass specular_border: 24 elevation: 16 }}
  material HeroBloom {{ kind: bloom }}
  material AccentBorder {{ kind: gradient_border }}
  material HomeMeshBg {{ kind: mesh_gradient }}
  material FilmGrain {{ kind: grain }}
{import_lines}
  bind modal_scrim_opacity: Float = 0.78;
  view {{
    {body}
  }}
}}
"""
            open(ame_path, "w").write(src)
            case_binds = list(bind_args)
            if name in ("WorkArea", "ToolBar"):
                case_binds += ["--bindings", "wide=false", "--bindings", "compact=true"]
            proc = subprocess.run(
                [AMEC, "measure", ame_path, "--width", str(w), "--height", str(h), "--output", "summary"] + case_binds,
                capture_output=True, text=True, timeout=60,
            )
            if proc.returncode != 0:
                return (name, rel, w, h, {"rc": proc.returncode, "err": (proc.stderr or proc.stdout).strip()[:160]})
            vp = json.loads(proc.stdout)["viewports"][0]
            ov = vp.get("layout_overflows", 0)
            cl = vp.get("clipped_text_pixels", 0)
            res = {"ov": ov, "cl": cl}
            if ov or cl:
                res["details"] = [
                    f"{d.get('kind')}:{d.get('label')}(+{d.get('overflow_x', 0)}x,+{d.get('overflow_y', 0)}y)"
                    for d in vp.get("overflow_details", [])[:4]
                ]
            return (name, rel, w, h, res)

        t0 = time.time()
        workers = min(4, os.cpu_count() or 4)
        fails = []
        oks = 0
        with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
            for name, rel, w, h, res in ex.map(probe_one, components):
                if res.get("ov", 0) or res.get("cl", 0) or res.get("rc", 0):
                    fails.append((name, rel, w, h, res))
                    print(f"[FAIL] {name} ({rel}) @{w}x{h}: {json.dumps(res, ensure_ascii=False)}")
                else:
                    oks += 1
        print(f"Component probe finished in {time.time() - t0:.1f}s using {workers} workers: {oks} OK / {len(fails)} FAIL (total {len(components)})")
        if fails:
            sys.exit(1)
    finally:
        shutil.rmtree(out_dir, ignore_errors=True)


if __name__ == "__main__":
    main()
