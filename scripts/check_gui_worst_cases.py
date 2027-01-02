#!/usr/bin/env python3
"""Static + optional dynamic detector for 'tests pass, GUI is awful' traps in Kagari."""
from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC_DIR = ROOT / "src"
AME_DIR = SRC_DIR / "ui" / "ame"
STUDIO_DIR = SRC_DIR / "bin" / "ame_studio"

JP_RE = re.compile(r"[\u3040-\u30ff\u4e00-\u9fff]")
OPTION_RE = re.compile(r'Option\(\s*"([^"]+)"\s*,')
SELECT_RE = re.compile(r'Select\(\s*([A-Za-z0-9_]+)\s*,')
IF_EQ_STR_RE = re.compile(r'If\(\s*([A-Za-z0-9_]+)\s*==\s*"([^"]+)"')
VISIBLE_TEXT_RE = re.compile(r'\b(?:Caption|Text|Button|Badge)\(\s*"([^"]*)"')
LAYERS_MIN_BY_RE = re.compile(r'\blayers\s*\.iter\(\)[^;]*?\.min_by\(', re.DOTALL)


def scan_ame_select_and_if_consistency() -> list[str]:
    findings: list[str] = []
    rust_blob = "\n".join(
        p.read_text(encoding="utf-8", errors="ignore")
        for p in SRC_DIR.rglob("*.rs")
    )
    select_options: dict[str, set[str]] = {}
    localized_selects: set[str] = set()
    for ame_file in sorted(AME_DIR.rglob("*.ame")):
        lines = ame_file.read_text(encoding="utf-8", errors="ignore").splitlines()
        cur_select: str | None = None
        brace_depth = 0
        for idx, line in enumerate(lines, 1):
            if cur_select is None:
                m = SELECT_RE.search(line)
                if m and "{" in line:
                    cur_select = m.group(1)
                    brace_depth = line.count("{") - line.count("}")
                    select_options.setdefault(cur_select, set())
            else:
                for opt in OPTION_RE.findall(line):
                    select_options[cur_select].add(opt)
                    if "{t." in line:
                        localized_selects.add(cur_select)
                    if not opt.isdigit() and f'"{opt}"' not in rust_blob:
                        findings.append(
                            f"[select-orphan-option] {ame_file.relative_to(ROOT)}:{idx}: "
                            f'Select({cur_select}) Option("{opt}") not found in Rust sources'
                        )
                brace_depth += line.count("{") - line.count("}")
                if brace_depth <= 0:
                    cur_select = None

    for ame_file in sorted(AME_DIR.rglob("*.ame")):
        lines = ame_file.read_text(encoding="utf-8", errors="ignore").splitlines()
        for idx, line in enumerate(lines, 1):
            for binding, literal in IF_EQ_STR_RE.findall(line):
                opts = select_options.get(binding)
                if opts and literal not in opts:
                    findings.append(
                        f"[if-select-mismatch] {ame_file.relative_to(ROOT)}:{idx}: "
                        f'If({binding} == "{literal}") does not match any Option in Select({binding}): {sorted(opts)}'
                    )
            for binding in localized_selects:
                if f'Caption("{{{binding}}}")' in line or f'Caption("{{t.' in line and f'{{{binding}}}' in line:
                    # Flag raw select key rendered inside a locked-layer fallback
                    context = "\n".join(lines[max(0, idx - 3) : idx + 1])
                    if "locked" in context:
                        findings.append(
                            f"[locked-select-raw-binding] {ame_file.relative_to(ROOT)}:{idx}: "
                            f'raw Select binding "{{{binding}}}" displayed in locked fallback instead of {{t.*}}'
                        )
    return findings


def scan_ame_unlocalized_visible_text() -> list[str]:
    findings: list[str] = []
    for ame_file in sorted(AME_DIR.rglob("*.ame")):
        for idx, line in enumerate(ame_file.read_text(encoding="utf-8", errors="ignore").splitlines(), 1):
            if line.strip().startswith("//"):
                continue
            for text in VISIBLE_TEXT_RE.findall(line):
                if JP_RE.search(text):
                    findings.append(
                        f"[hardcoded-jp-ui] {ame_file.relative_to(ROOT)}:{idx}: "
                        f'visible Japanese literal "{text}" bypasses i18n ({{t.*}})'
                    )
    return findings


def scan_rust_zorder_traps() -> list[str]:
    findings: list[str] = []
    for rs_file in sorted(STUDIO_DIR.rglob("*.rs")):
        if "tests" in rs_file.parts:
            continue
        text = rs_file.read_text(encoding="utf-8", errors="ignore")
        for m in LAYERS_MIN_BY_RE.finditer(text):
            snippet = m.group(0)
            if ".rev()" not in snippet:
                line_no = text[: m.start()].count("\n") + 1
                findings.append(
                    f"[zorder-distance-trap] {rs_file.relative_to(ROOT)}:{line_no}: "
                    "`layers.iter()...min_by(...)` may pick background layer over topmost foreground layer"
                )
    return findings


def scan_rust_drag_and_scrub_traps() -> list[str]:
    findings: list[str] = []
    for rs_file in sorted(STUDIO_DIR.rglob("*.rs")):
        if "tests" in rs_file.parts:
            continue
        text = rs_file.read_text(encoding="utf-8", errors="ignore")
        # 1. Scrubbing flag set to true must also have a reset to false in the same file
        if "timeline_scrubbing = true" in text and "timeline_scrubbing = false" not in text:
            line_no = text.find("timeline_scrubbing = true")
            line_num = text[:line_no].count("\n") + 1
            findings.append(
                f"[scrubbing-stuck-dirty] {rs_file.relative_to(ROOT)}:{line_num}: "
                "`timeline_scrubbing = true` without a matching `timeline_scrubbing = false` reset"
            )
        # 2. Pointer drag files clearing *_drag = None on Up/Cancelled should coalesce history
        if (
            "CanvasPointerPhase::Up" in text
            and "_drag = None" in text
            and "finish_history_interaction" not in text
            and "commit_history" not in text
            and "mark_project_changed" in text
        ):
            findings.append(
                f"[drag-missing-history-finish] {rs_file.relative_to(ROOT)}: "
                "clears `*_drag = None` and mutates project without `finish_history_interaction`"
            )
    # 3. Every project-mutating *_drag field must be registered in layer_controls.rs interaction_active
    layer_controls = (STUDIO_DIR / "layer_controls.rs").read_text(encoding="utf-8", errors="ignore")
    m_active = re.search(r"let interaction_active = (.*?);", layer_controls, re.DOTALL)
    if m_active:
        active_block = m_active.group(1)
        for drag_field in (
            "timeline_clip_drag",
            "timeline_work_area_drag",
            "timeline_prop_drag",
            "graph_key_drag",
            "graph_bezier_drag",
            "viewport_drag",
            "viewport_scale_drag",
            "viewport_rotation_drag",
            "mask_vertex_drag",
            "bezier_shape_vertex_drag",
            "corner_pin_drag",
            "light_gizmo_drag",
            "camera_nav_drag",
            "color_wheel_drag",
            "puppet_pin_drag",
        ):
            if f"self.{drag_field}.is_some()" not in active_block:
                findings.append(
                    f"[drag-missing-interaction-active] src/bin/ame_studio/layer_controls.rs: "
                    f"`self.{drag_field}.is_some()` missing from `interaction_active` (breaks undo coalescing)"
                )
    return findings


def main() -> int:
    all_findings = []
    all_findings.extend(scan_ame_select_and_if_consistency())
    all_findings.extend(scan_ame_unlocalized_visible_text())
    all_findings.extend(scan_rust_zorder_traps())
    all_findings.extend(scan_rust_drag_and_scrub_traps())

    if not all_findings:
        print("check_gui_worst_cases: 0 static traps detected.")
        return 0

    print(f"check_gui_worst_cases: {len(all_findings)} potential 'tests pass, GUI is awful' traps:")
    for item in all_findings:
        print(" ", item)
    return 1


if __name__ == "__main__":
    sys.exit(main())
