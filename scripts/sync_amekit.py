#!/usr/bin/env python3
"""Refresh Kagari's selected .ame components from the sibling AmeKit checkout."""
import argparse
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT.parent / "AmeKit" / "components"
DEST = ROOT / "src/ui/ame/components/amekit.ame"
SELECTED = {
    "feedback.ame": ("ConfirmBar",),
    "inputs.ame": ("PathPickerRowWithHint",),
    "media.ame": ("TimecodeBadge",),
}


def localized_variants(name, source):
    # Resolve t.* directly in widget templates. Passing a translation template
    # through a String parameter would display the unresolved key.
    variants = {
        "ConfirmBar": [
            ("VideoConfirmBar", "export_video_title", "export_overwrite_btn"),
            ("StillConfirmBar", "export_still_title", "export_still_overwrite_btn"),
        ],
        "PathPickerRowWithHint": [
            ("VideoPathPicker", "export_video_output_ph", "browse_btn"),
            ("StillPathPicker", "export_image_output_ph", "browse_btn"),
        ],
    }
    if name not in variants:
        yield source
        return
    header, body = source.split("\n", 1)
    if name == "ConfirmBar":
        parameters = "prompt: String, confirm_label: String, cancel_label: String, "
        slots = ('Text(prompt,', '{confirm_label}', '{cancel_label}')
    else:
        parameters = "hint: String, btn_label: String, "
        slots = ('{hint}', '{btn_label}')
    if parameters not in header or any(body.count(slot) != 1 for slot in slots):
        raise ValueError(f"AmeKit {name} signature or label slots changed")
    for variant, primary, button in variants[name]:
        signature = header.replace(name + "(", variant + "(").replace(parameters, "")
        localized = body
        for slot, key in zip(slots, (primary, button, "export_back_btn")):
            template = "{t." + key + "}"
            replacement = f'Text("{template}",' if slot.startswith("Text(") else template
            localized = localized.replace(slot, replacement)
        yield signature + "\n" + localized


def render():
    sections = ["// Generated from AmeKit/components by scripts/sync_amekit.py. Edit upstream."]
    for filename, names in SELECTED.items():
        source = (SOURCE / filename).read_text(encoding="utf-8")
        for name in names:
            # AmeKit declarations and their closing braces start in column zero.
            matches = re.findall(rf"^component {re.escape(name)}\(.*?^}}[ \t]*$", source, re.M | re.S)
            if len(matches) != 1:
                raise ValueError(f"Expected one {name} declaration in {filename}")
            for component in localized_variants(name, matches[0]):
                sections.append(f"// {filename} / {name}\n{component}")
    return "\n\n".join(sections) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare without writing")
    args = parser.parse_args()
    content = render()
    if args.check:
        if not DEST.exists() or DEST.read_text(encoding="utf-8") != content:
            raise SystemExit("AmeKit components changed. Run python3 scripts/sync_amekit.py")
    else:
        DEST.write_text(content, encoding="utf-8")
