#!/usr/bin/env python3
"""Full-spectrum `amec` feel audit for Kagari Studio.

Complements run_studio_matrix.py (which gates layout/glyph/a11y across the
whole product) with the "hand feel" measurements amec exposes:

  * responsiveness: click dispatch latency, action dispatch + rebuild latency
  * frame pacing: --bench-frames p50/p95/max and --assert-no-jitter
  * interaction stability: drags (--drag), scroll sweep (--sweep-scroll)
  * robustness: scale 1.25/1.5/2.0, light system theme, unfocused window
  * rendering: CPU/GPU render parity
  * accessibility polish: contrast audit, touch-target coverage (informational)

Hard gates: layout overflows, missing glyphs, a11y completeness, jitter,
scroll sweep, scale/theme/unfocused rendering, render parity, and the latency
budgets below. Contrast and touch-target coverage are reported as metrics
because disabled controls and the desktop-density layout legitimately sit
below the 4.5:1 / 44dp touch thresholds.

Usage:
  python3 run_feel_audit.py [--json PATH] [--workers N]
Environment:
  AMEC_BIN  override the amec binary (default: work/ameui baseline build)
  STUDIO    override the .ame entry point
"""

import argparse
import concurrent.futures
import json
import os
import subprocess
import sys
import time

AMEC = os.environ.get("AMEC_BIN", "/home/aislopbox/work/ameui/target/debug/amec")
STUDIO = os.environ.get("STUDIO", "src/ui/ame/kagari_studio.ame")

# Realistic populated layer list (12 layers) so frame budgets model editing projects
# rather than the empty default timeline.
_POP_LAYER_BASE = {
    "label": "Blue", "indent": "", "selected": False, "align_selected": False,
    "has_children": False, "collapsed": False, "visible": True, "locked": False,
    "solo": False, "motion_blur": False, "has_audio": False, "audio_muted": False,
    "blend_mode": "Normal", "track_matte": "None", "kind": "テキスト", "kind_label": "テキスト",
}
_POP_LAYERS = json.dumps(
    [dict(_POP_LAYER_BASE, id=f"pop_l{i}", name=f"Layer {i} レイヤー", selected=(i == 0), label="Red" if i == 0 else "Blue")
     for i in range(12)],
    ensure_ascii=False,
)
_POP_BINDINGS = [
    "home_page=false", "editor_page=true",
    "has_scene_layers=true", "has_timeline_layers=true", "has_scene_layer_matches=true",
    f"timeline_layers={_POP_LAYERS}", f"scene_layers={_POP_LAYERS}",
]

# name -> (viewport, bindings, click label, frame p95 budget ms, click budget ms)
SCREENS = {
    "home_ja_1600": ("1600x1000", [], "作成", 230, 60),
    "home_en_640": (
        "640x480",
        [
            "narrow=true",
            "compact=true",
            "wide=false",
            "medium=false",
            "tiny_height=true",
            "home_scroll_tier=tiny",
            "home_hero_large=false",
            "home_hero_xlarge=false",
            "ui_locale=en",
        ],
        "Create",
        200,
        60,
    ),
    "editor_ja_1600": (
        "1600x1000",
        ["home_page=false", "editor_page=true"],
        "タイムライン",
        320,
        90,
    ),
    # Workspace-tab switch rebuilds the full ~1353-node populated tree
    # (measured ~110 ms on orenopc after frequency-ordered kind chains and
    # overscan 0), unlike small in-panel state toggles. Frame p95 budget 420 ms
    # leaves headroom for shared-machine CPU load over the ~368 ms single-run.
    "editor_populated_ja_1600": (
        "1600x1000",
        _POP_BINDINGS,
        "タイムライン",
        420,
        135,
    ),
    "editor_en_640": (
        "640x480",
        [
            "home_page=false",
            "editor_page=true",
            "narrow=true",
            "compact=true",
            "wide=false",
            "medium=false",
            "tiny_height=true",
            "home_scroll_tier=tiny",
            "home_hero_large=false",
            "home_hero_xlarge=false",
            "ui_locale=en",
        ],
        "Timeline",
        270,
        90,
    ),
    "graph_ja_1600": (
        "1600x1000",
        ["home_page=false", "editor_page=true", "timeline_view_graph=true"],
        "タイムライン",
        330,
        90,
    ),
    # Entering the Effects workspace opens the searchable effect browser by
    # default (Rust workspace_effects handler), so model that populated state.
    "effects_ja_1600": (
        "1600x1000",
        ["home_page=false", "editor_page=true", "is_default_workspace=false", "is_effects_workspace=true", "effect_browser_expanded=true"],
        "タイムライン",
        320,
        90,
    ),
    "settings_ja_1600": (
        "1600x1000",
        ["settings_page=true", "modal_open=true"],
        None,
        300,
        120,
    ),
    "export_ja_1600": (
        "1600x1000",
        ["home_page=false", "export_page=true"],
        None,
        220,
        120,
    ),
}

EDITOR_BINDINGS = ["home_page=false", "editor_page=true"]


def run_measure(viewport, bindings, extra, timeout=240, output="summary"):
    args = [AMEC, "measure", STUDIO, "--viewport", viewport]
    for binding in bindings:
        args += ["--bindings", binding]
    args += extra + ["--output", output]
    started = time.time()
    try:
        proc = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, "timeout"
    if not proc.stdout.strip().startswith("{"):
        return None, (proc.stderr or proc.stdout).strip()[:240]
    try:
        data, _ = json.JSONDecoder().raw_decode(proc.stdout)
    except json.JSONDecodeError as error:
        return None, f"invalid JSON: {error}"
    return data, None


def vp(data):
    return data["viewports"][0]


def quality(vp_data, kind):
    for assertion in vp_data.get("quality_assertions", []):
        if assertion.get("kind") == kind:
            return assertion
    return None


def screen_static_probe(item):
    """Parallel-safe probes: layout, a11y, contrast, touch coverage, scroll."""
    name, spec = item
    viewport, bindings, _click_label, _p95_budget, _click_budget = spec
    out = {"name": name, "gates": {}}

    data, err = run_measure(viewport, bindings, ["--assert-a11y-complete"])
    if err:
        return {"name": name, "error": err, "gates": {"measure": False}}
    viewport_data = vp(data)
    a11y = quality(viewport_data, "a11y_complete") or {}
    out["layout"] = {
        "passed": data.get("passed") is True,
        "overflows": viewport_data.get("layout_overflows", 0),
        "clipped": viewport_data.get("clipped_text_pixels", 0),
        "glyphs": viewport_data.get("missing_glyphs", 0),
        "nodes": viewport_data.get("node_count", 0),
        "unlabeled": a11y.get("unlabeled_interactive_count", 0),
        "interactive": a11y.get("interactive_nodes", 0),
    }
    out["gates"]["layout"] = (
        out["layout"]["passed"]
        and out["layout"]["overflows"] == 0
        and out["layout"]["glyphs"] == 0
        and out["layout"]["unlabeled"] == 0
    )

    data, err = run_measure(viewport, bindings, ["--max-low-contrast-texts", "0"])
    if data:
        audit = vp(data).get("contrast_audit") or {}
        out["contrast"] = {
            "low": audit.get("low_contrast_count", 0),
            "min_ratio": audit.get("min_contrast_ratio"),
            "checked": audit.get("checked_texts", 0),
        }

    data, err = run_measure(viewport, bindings, ["--assert-a11y-complete", "--assert-touch-targets"])
    if data:
        touch = quality(vp(data), "touch_targets")
        details = (touch or {}).get("details", [])
        out["touch"] = {
            "below_44": len(details),
            "interactive": out["layout"]["interactive"],
        }

    data, err = run_measure(viewport, bindings, ["--sweep-scroll"])
    if data:
        sweep = quality(vp(data), "scroll_sweep") or {}
        out["scroll"] = {
            "steps": sweep.get("steps_swept", 0),
            "max_overflows": sweep.get("max_overflows"),
            "glyphs": sweep.get("missing_glyphs"),
        }
        out["gates"]["scroll_sweep"] = bool(sweep.get("passed", False))
    else:
        out["gates"]["scroll_sweep"] = False
        out["scroll"] = {"error": err}
    return out


def screen_timing_probe(item):
    """Timing probes run sequentially so frame pacing is not skewed by load."""
    name, spec = item
    viewport, bindings, click_label, p95_budget, click_budget = spec
    out = {"name": name, "gates": {}}

    data, err = run_measure(
        viewport,
        bindings,
        ["--bench-frames", "15", "--assert-no-jitter", "--max-p95-ms", str(p95_budget)],
    )
    if data:
        bench = quality(vp(data), "frame_benchmark") or {}
        jitter = quality(vp(data), "no_jitter") or {}
        out["bench"] = {
            "p50_ms": round(bench.get("p50_ms", 0.0), 1),
            "p95_ms": round(bench.get("p95_ms", 0.0), 1),
            "max_ms": round(bench.get("max_ms", 0.0), 1),
            "p95_budget_ms": p95_budget,
            "shifted_nodes": jitter.get("shifted_nodes"),
        }
        out["gates"]["frame_p95"] = bool(bench.get("passed")) and bool(jitter.get("passed", True))
    else:
        out["gates"]["frame_p95"] = False
        out["bench"] = {"error": err}

    if click_label:
        data, err = run_measure(
            viewport,
            bindings,
            ["--click", click_label, "--max-click-dispatch-ms", str(click_budget), "--assert-no-jitter"],
        )
        if data:
            timing = data.get("timing", {}).get("click_dispatch_ms", {})
            jitter = quality(vp(data), "no_jitter") or {}
            out["click"] = {
                "label": click_label,
                "ms": round(timing.get("max_ms") or 0.0, 1),
                "budget_ms": click_budget,
                "shifted_nodes": jitter.get("shifted_nodes"),
            }
            out["gates"]["click_dispatch"] = bool(jitter.get("passed", True)) and (
                (timing.get("max_ms") or 0.0) <= click_budget
            )
        else:
            out["click"] = {"label": click_label, "error": err}
            out["gates"]["click_dispatch"] = False
    return out


def editor_interaction_probe():
    out = {"gates": {}}

    data, err = run_measure(
        "1600x1000",
        EDITOR_BINDINGS,
        ["--action", "add_shape_layer", "--action", "undo_project", "--action", "redo_project"],
        output="json",
    )
    if data:
        actions = data.get("actions", [])
        rebuilds = [round(action.get("rebuild_ms", 0.0), 1) for action in actions]
        dispatches = [round(action.get("dispatch_ms", 0.0), 3) for action in actions]
        out["actions"] = {
            "names": [action.get("action") for action in actions],
            "dispatch_ms": dispatches,
            "rebuild_ms": rebuilds,
            "rebuild_budget_ms": 90,
        }
        out["gates"]["action_rebuild"] = bool(rebuilds) and max(rebuilds) <= 90
    else:
        out["actions"] = {"error": err}
        out["gates"]["action_rebuild"] = False

    data, err = run_measure(
        "1600x1000",
        EDITOR_BINDINGS,
        ["--drag", "760,652->1100,652", "--drag-steps", "40", "--assert-no-jitter"],
    )
    if data:
        jitter = quality(vp(data), "no_jitter") or {}
        out["drag"] = {"path": "timeline scrub 760,652->1100,652", "shifted_nodes": jitter.get("shifted_nodes")}
        out["gates"]["drag_jitter"] = bool(jitter.get("passed", False))
    else:
        out["drag"] = {"error": err}
        out["gates"]["drag_jitter"] = False

    # Realistic 12-layer editing workload: action rebuild ~105 ms on a quiet
    # machine; 145 ms budget tolerates shared-builder CPU contention.
    data, err = run_measure(
        "1600x1000",
        _POP_BINDINGS,
        ["--action", "add_shape_layer", "--action", "undo_project", "--action", "redo_project"],
        output="json",
    )
    if data:
        actions = data.get("actions", [])
        rebuilds = [round(action.get("rebuild_ms", 0.0), 1) for action in actions]
        out["populated_actions"] = {
            "names": [action.get("action") for action in actions],
            "rebuild_ms": rebuilds,
            "rebuild_budget_ms": 145,
        }
        out["gates"]["populated_action_rebuild"] = bool(rebuilds) and max(rebuilds) <= 145
    else:
        out["populated_actions"] = {"error": err}
        out["gates"]["populated_action_rebuild"] = False

    data, err = run_measure(
        "1600x1000",
        _POP_BINDINGS,
        ["--drag", "760,652->1100,652", "--drag-steps", "40", "--assert-no-jitter"],
    )
    if data:
        jitter = quality(vp(data), "no_jitter") or {}
        out["populated_drag"] = {
            "path": "timeline scrub 760,652->1100,652",
            "shifted_nodes": jitter.get("shifted_nodes"),
        }
        out["gates"]["populated_drag_jitter"] = bool(jitter.get("passed", False))
    else:
        out["populated_drag"] = {"error": err}
        out["gates"]["populated_drag_jitter"] = False

    variants = {
        "scale_125": ["--scale", "1.25"],
        "scale_150": ["--scale", "1.5"],
        "scale_200": ["--scale", "2.0"],
        "theme_light": ["--system-theme", "light"],
        "unfocused": ["--window-focused", "false"],
        "render_parity": ["--probe-render-parity"],
    }
    out["variants"] = {}
    for variant, extra in variants.items():
        data, err = run_measure("1600x1000", EDITOR_BINDINGS, extra)
        if not data:
            out["variants"][variant] = {"passed": False, "error": err}
            out["gates"][variant] = False
            continue
        viewport_data = vp(data)
        passed = data.get("passed") is True and viewport_data.get("layout_overflows", 0) == 0
        if variant == "render_parity":
            parity = quality(viewport_data, "render_parity") or {}
            passed = passed and bool(parity.get("passed", False))
            out["variants"][variant] = {
                "passed": passed,
                "changed_ratio": parity.get("cpu_vs_gpu_changed_ratio"),
                "nodes_checked": parity.get("nodes_checked"),
            }
        else:
            out["variants"][variant] = {
                "passed": passed,
                "overflows": viewport_data.get("layout_overflows", 0),
                "glyphs": viewport_data.get("missing_glyphs", 0),
                "clipped": viewport_data.get("clipped_text_pixels", 0),
            }
        out["gates"][variant] = passed
    return out


def density_and_alignment_probe():
    """Guard the populated layer-density and timeline/canvas row-pitch alignment."""
    out = {"gates": {}}
    data, err = run_measure("1600x1000", _POP_BINDINGS, ["--dump-a11y"], output="json")
    if not data:
        out["error"] = err
        out["gates"]["left_layer_density"] = False
        out["gates"]["timeline_row_pitch"] = False
        return out
    view_data = (data.get("viewports") or [data])[0]
    rep = view_data.get("report") or {}
    nodes = rep.get("nodes") or []
    clips = {c["node"]: c for c in rep.get("paint_clips") or []}

    def visible(node):
        clip = clips.get(node["id"])
        return not clip or clip.get("visible_bounds", [0, 0, 0, 1])[3] > 0

    # 1673 nodes before frequency-ordering the per-row kind chains; 1421 after
    # with 0 changed pixels. A hard node ceiling locks in the structural win
    # independently of shared-machine CPU load.
    out["populated_node_budget"] = {"nodes": len(nodes), "max_nodes": 1500}
    out["gates"]["populated_node_budget"] = len(nodes) <= 1500

    # Select by panel column range rather than one exact x: the layer list
    # inset shifts by a few pixels when dock padding changes, and the gate is
    # about row density, not the exact left edge.
    def in_column(node, low, high):
        bounds = (node.get("geometry") or {}).get("bounds") or [0, 0]
        return low <= bounds[0] <= high

    left_rows = sorted(
        [n for n in nodes if n.get("kind") == "button"
         and (n.get("label") or "").startswith("Layer ")
         and in_column(n, 200.0, 280.0)
         and (n.get("geometry") or {}).get("bounds", [0, 0])[1] < 700],
        key=lambda n: n["geometry"]["bounds"][1],
    )
    left_visible = sum(1 for n in left_rows if visible(n))
    out["left_layer_density"] = {
        "rows_instantiated": len(left_rows),
        "rows_visible": left_visible,
        "min_visible_rows": 7,
    }
    out["gates"]["left_layer_density"] = left_visible >= 7

    tl_rows = sorted(
        [n for n in nodes if n.get("kind") == "button"
         and (n.get("label") or "").startswith("Layer ")
         and in_column(n, 460.0, 540.0)],
        key=lambda n: n["geometry"]["bounds"][1],
    )
    ys = [round(n["geometry"]["bounds"][1], 1) for n in tl_rows]
    pitches = [round(b - a, 1) for a, b in zip(ys, ys[1:])]
    aligned = len(pitches) >= 3 and all(abs(p - 28.0) < 0.5 for p in pitches)
    out["timeline_row_pitch"] = {
        "canvas_track_height_px": 28.0,
        "header_ys": ys,
        "pitches": pitches,
    }
    out["gates"]["timeline_row_pitch"] = aligned

    # Effects workspace opens with the category browser expanded; verify the
    # category chips actually render rather than an empty right dock.
    effects_bindings = [
        "home_page=false", "editor_page=true",
        "is_default_workspace=false", "is_effects_workspace=true",
        "effect_browser_expanded=true",
    ]
    fx_data, fx_err = run_measure("1600x1000", effects_bindings, ["--dump-a11y"], output="json")
    if fx_data:
        fx_view = (fx_data.get("viewports") or [fx_data])[0]
        fx_rep = fx_view.get("report") or {}
        fx_nodes = fx_rep.get("nodes") or []
        fx_clips = {c["node"]: c for c in fx_rep.get("paint_clips") or []}
        categories = {"すべて", "色調", "ブラー・光学", "歪み", "キー・特殊", "スタイライズ", "質感・ノイズ", "合成・ユーティリティ", "お気に入り"}
        fx_visible = [
            n for n in fx_nodes
            if n.get("kind") == "button" and (n.get("label") or "") in categories
            and (fx_clips.get(n["id"]) is None or fx_clips[n["id"]].get("visible_bounds", [0, 0, 0, 1])[3] > 0)
        ]
        hide_button = any(
            n.get("kind") == "button" and (n.get("label") or "") == "一覧を閉じる"
            for n in fx_nodes
        )
        out["effects_browser_density"] = {
            "visible_category_chips": len(fx_visible),
            "min_category_chips": 6,
            "hide_toggle_present": hide_button,
        }
        out["gates"]["effects_browser_density"] = len(fx_visible) >= 6 and hide_button
    else:
        out["effects_browser_density"] = {"error": fx_err}
        out["gates"]["effects_browser_density"] = False
    return out


def dynamic_scale_probe():
    """Guard live DPI/scale change latency and layout cleanliness on the 12-layer editor."""
    out = {"gates": {}}
    data, err = run_measure(
        "1600x1000",
        _POP_BINDINGS,
        ["--scale", "1.0", "--change-scale", "2.0"],
        output="json",
    )
    if not data:
        out["error"] = err
        out["gates"]["dynamic_scale_rebuild"] = False
        out["gates"]["dynamic_scale_layout"] = False
        return out
    changes = data.get("scale_changes") or []
    rebuilds = [round(c.get("dispatch_and_rebuild_ms", 0.0), 1) for c in changes]
    rep = data.get("report") or {}
    overflows = rep.get("overflows") or []
    glyphs = sum(1 for t in (rep.get("text_rasters") or []) if t.get("missing_glyphs"))
    out["dynamic_scale"] = {
        "changes": changes,
        "rebuild_ms": rebuilds,
        "rebuild_budget_ms": 150,
        "overflows": len(overflows),
        "glyphs": glyphs,
    }
    out["gates"]["dynamic_scale_rebuild"] = bool(rebuilds) and max(rebuilds) <= 150
    out["gates"]["dynamic_scale_layout"] = len(overflows) == 0 and glyphs == 0
    return out


def continuous_interaction_probe():
    """Guard per-step drag, hover and pinch-zoom rebuild latency on the 12-layer editor."""
    out = {"gates": {}, "budget_ms": 140}
    budget = 140
    data, err = run_measure(
        "1600x1000",
        _POP_BINDINGS,
        [
            "--pointer", "800,500",
            "--pinch-zoom", "1.5",
            "--drag", "760,652->1100,652",
            "--drag-steps", "40",
            "--assert-no-jitter",
        ],
        output="json",
    )
    if not data:
        out["error"] = err
        for gate in ("drag_step_p95", "pointer_move", "pinch_zoom"):
            out["gates"][gate] = False
        return out
    view_data = (data.get("viewports") or [data])[0]
    drags = data.get("drags") or []
    moves = view_data.get("pointer_moves") or []
    gestures = data.get("gestures") or []
    jitter = quality(view_data, "no_jitter") or {}
    drag_p95 = round(drags[0].get("p95_ms", 0.0), 1) if drags else None
    move_ms = round(moves[0].get("dispatch_and_rebuild_ms", 0.0), 1) if moves else None
    pinch_ms = round(gestures[0].get("dispatch_and_rebuild_ms", 0.0), 1) if gestures else None
    out["continuous"] = {
        "drag_step_p95_ms": drag_p95,
        "pointer_move_ms": move_ms,
        "pinch_zoom_ms": pinch_ms,
        "budget_ms": budget,
        "shifted_nodes": jitter.get("shifted_nodes"),
    }
    out["gates"]["drag_step_p95"] = bool(drags) and drag_p95 is not None and drag_p95 <= budget
    out["gates"]["pointer_move"] = bool(moves) and move_ms is not None and move_ms <= budget
    out["gates"]["pinch_zoom"] = bool(gestures) and pinch_ms is not None and pinch_ms <= budget
    return out


def input_latency_probe():
    """Guard Japanese typing, shortcut key dispatch and focus retention in Settings search."""
    out = {"gates": {}, "budget_ms": 90}
    budget = 90
    bindings = ["settings_page=true", "modal_open=true"]
    data, err = run_measure(
        "1600x1000",
        bindings,
        ["--type", "設定を検索...=日本語入力テスト", "--assert-focused", "設定を検索..."],
        output="json",
    )
    if data:
        typing = data.get("typing") or []
        ms = round(typing[0].get("dispatch_and_rebuild_ms", 0.0), 1) if typing else None
        focus = (data.get("viewports") or [data])[0].get("focus_assertions") or []
        out["typing"] = {
            "chars": typing[0].get("inserted_characters") if typing else 0,
            "ms": ms,
            "budget_ms": budget,
            "focus_ok": bool(focus) and all(bool(f.get("passed")) for f in focus),
        }
        out["gates"]["typing_dispatch"] = bool(typing) and ms is not None and ms <= budget
        out["gates"]["typing_focus"] = out["typing"]["focus_ok"]
    else:
        out["typing"] = {"error": err}
        out["gates"]["typing_dispatch"] = False

    data, err = run_measure(
        "1600x1000",
        bindings,
        ["--type", "設定を検索...=abc", "--key-press", "設定を検索...=Primary+A", "--assert-focused", "設定を検索..."],
        output="json",
    )
    if data:
        keys = data.get("key_presses") or []
        ms = round(keys[0].get("dispatch_and_rebuild_ms", 0.0), 1) if keys else None
        out["key_press"] = {"ms": ms, "budget_ms": budget}
        out["gates"]["key_press_dispatch"] = bool(keys) and ms is not None and ms <= budget
    else:
        out["key_press"] = {"error": err}
        out["gates"]["key_press_dispatch"] = False
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--json", help="write the full scorecard JSON here")
    parser.add_argument("--workers", type=int, default=min(4, os.cpu_count() or 4))
    args = parser.parse_args()

    started = time.time()
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        static_futures = {
            name: pool.submit(screen_static_probe, (name, item)) for name, item in SCREENS.items()
        }
        screens = {name: future.result() for name, future in static_futures.items()}
    # Timing probes run one at a time so CPU contention does not inflate them.
    for name, item in SCREENS.items():
        timing = screen_timing_probe((name, item))
        merged_gates = dict(screens[name].get("gates", {}))
        merged_gates.update(timing.get("gates", {}))
        timing.pop("gates", None)
        screens[name].update(timing)
        screens[name]["gates"] = merged_gates
    interaction = editor_interaction_probe()
    density = density_and_alignment_probe()
    scale = dynamic_scale_probe()
    continuous = continuous_interaction_probe()
    input_latency = input_latency_probe()

    gates = {}
    for name, result in screens.items():
        for gate, passed in result.get("gates", {}).items():
            gates[f"{name}.{gate}"] = bool(passed)
    for probe in (interaction, density, scale, continuous, input_latency):
        for gate, passed in probe.get("gates", {}).items():
            gates[f"editor.{gate}"] = bool(passed)

    print(f"Feel audit finished in {time.time() - started:.1f}s")
    print()
    print("== screens ==")
    for name, result in screens.items():
        if "error" in result:
            print(f"{name}: ERROR {result['error']}")
            continue
        layout = result["layout"]
        bench = result.get("bench", {})
        click = result.get("click")
        contrast = result.get("contrast", {})
        touch = result.get("touch", {})
        scroll = result.get("scroll", {})
        line = (
            f"{name}: layout={'ok' if result['gates'].get('layout') else 'FAIL'} "
            f"nodes={layout['nodes']} overflow={layout['overflows']} glyphs={layout['glyphs']} "
            f"unlabeled={layout['unlabeled']} | "
            f"p50={bench.get('p50_ms')}ms p95={bench.get('p95_ms')}ms/{bench.get('p95_budget_ms')}ms "
            f"shifted={bench.get('shifted_nodes')} | "
            f"scroll={scroll.get('steps')}steps/{scroll.get('max_overflows')}ovf | "
            f"contrast={contrast.get('low')}low/{contrast.get('min_ratio')} | "
            f"touch<44={touch.get('below_44')}/{touch.get('interactive')}"
        )
        if click:
            line += f" | click={click.get('ms')}ms/{click.get('budget_ms')}ms"
        print(line)

    print()
    print("== editor interactions ==")
    actions = interaction.get("actions", {})
    print(
        f"actions: dispatch={actions.get('dispatch_ms')}ms rebuild={actions.get('rebuild_ms')}ms "
        f"(budget {actions.get('rebuild_budget_ms')}ms)"
    )
    drag = interaction.get("drag", {})
    print(f"drag: {drag.get('path')} shifted={drag.get('shifted_nodes')}")
    p_actions = interaction.get("populated_actions", {})
    p_drag = interaction.get("populated_drag", {})
    print(
        f"populated: rebuild={p_actions.get('rebuild_ms')}ms/"
        f"{p_actions.get('rebuild_budget_ms')}ms drag_shifted={p_drag.get('shifted_nodes')}"
    )
    for variant, result in interaction.get("variants", {}).items():
        print(f"{variant}: {json.dumps(result, ensure_ascii=False)}")
    print(
        f"density: left_visible_rows={density.get('left_layer_density', {}).get('rows_visible')}"
        f"/{density.get('left_layer_density', {}).get('min_visible_rows')} "
        f"timeline_pitches={density.get('timeline_row_pitch', {}).get('pitches')} "
        f"populated_nodes={density.get('populated_node_budget', {}).get('nodes')}"
        f"/{density.get('populated_node_budget', {}).get('max_nodes')}"
    )
    fx = density.get("effects_browser_density", {})
    print(
        f"effects_browser: visible_category_chips={fx.get('visible_category_chips')}"
        f"/{fx.get('min_category_chips')} hide_toggle={fx.get('hide_toggle_present')}"
    )
    dyn = scale.get("dynamic_scale", {})
    print(
        f"dynamic_scale: rebuild={dyn.get('rebuild_ms')}ms/{dyn.get('rebuild_budget_ms')}ms "
        f"overflows={dyn.get('overflows')} glyphs={dyn.get('glyphs')}"
    )
    cont = continuous.get("continuous", {})
    print(
        f"continuous: drag_p95={cont.get('drag_step_p95_ms')}ms "
        f"pointer={cont.get('pointer_move_ms')}ms pinch={cont.get('pinch_zoom_ms')}ms "
        f"/{continuous.get('budget_ms')}ms shifted={cont.get('shifted_nodes')}"
    )
    typing = input_latency.get("typing", {})
    key_press = input_latency.get("key_press", {})
    print(
        f"input: typing={typing.get('ms')}ms/{typing.get('budget_ms')}ms "
        f"key_press={key_press.get('ms')}ms/{key_press.get('budget_ms')}ms"
    )

    failed = [name for name, passed in gates.items() if not passed]
    print()
    print(f"gates: {len(gates) - len(failed)}/{len(gates)} passed")
    if failed:
        print("FAILED GATES: " + ", ".join(failed))
    if args.json:
        with open(args.json, "w", encoding="utf-8") as handle:
            json.dump({"screens": screens, "interaction": interaction, "density": density, "scale": scale, "continuous": continuous, "input_latency": input_latency, "gates": gates}, handle, ensure_ascii=False, indent=2)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
