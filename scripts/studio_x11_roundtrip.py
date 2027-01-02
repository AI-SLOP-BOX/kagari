"""Exercise Studio's Japanese UI on an isolated 1600x1000 X11 window.

Usage: python3 scripts/studio_x11_roundtrip.py /path/to/kagari-studio
Requires the X11 soak dependencies plus FFmpeg and ffprobe. The temporary
directory printed at startup holds screenshots, test documents and exports.
No pre-existing project, user preferences or real display are used.
"""
import argparse
from contextlib import contextmanager
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from studio_x11_soak import capture, control, window_for


def wait_for(predicate, detail, timeout=25):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.25)
    raise TimeoutError(detail)


def orange(window, region):
    pixels = capture(window).crop(region).convert("RGB")
    return sum(n for n, (r, g, b) in pixels.getcolors(pixels.width * pixels.height)
               if r > 180 and 90 < g < 210 and b < 110) > 12


def click(x, y, delay=0.6):
    control("mousemove", x, y)
    time.sleep(0.15)
    control("click", "1")
    time.sleep(delay)


def field(x, y, value):
    click(x, y, 0.2)
    control("key", "ctrl+a")
    control("type", "--delay", "75", value)
    time.sleep(0.3)


@contextmanager
def studio(binary, root, stage):
    with (root / f"{stage}.log").open("w") as log:
        process = subprocess.Popen([str(binary)], stdout=log, stderr=log)
        try:
            window = window_for(process)
            control("windowfocus", window)
            control("mousemove", 320, 190)
            wait_for(lambda: orange(window, (525, 65, 615, 95)), "Home never appeared")
            time.sleep(1)
            yield window
        finally:
            if process.poll() is None:
                try:
                    capture(window).save(root / f"{stage}.png")
                finally:
                    process.terminate()
                    try:
                        process.wait(timeout=8)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
            else:
                raise RuntimeError(f"Studio exited during {stage}: {process.returncode}")


def verify_saved_layer(project):
    if not project.is_file():
        return False
    data = json.loads(project.read_text())
    comp = data["project_data"]["compositions"][0]
    if not comp["layers"]:
        return False
    actual = tuple(comp[key] for key in ("name", "width", "height", "fps", "duration_frames"))
    if actual != ("Opening", 320, 180, 24, 48):
        raise AssertionError(f"Incorrect setup settings: {actual}")
    return comp["layers"][0]["layer_type"]["Text"]["text"] == "新しいテキスト"


def add_audio_fixture(project, root):
    # Preserve the saved UI project and derive a second fixture with a known tone.
    tone = root / "tone.wav"
    subprocess.run([
        "ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i",
        "sine=frequency=440:duration=2:sample_rate=48000", str(tone),
    ], check=True, timeout=15)
    data = json.loads(project.read_text())
    layers = data["project_data"]["compositions"][0]["layers"]
    audio = copy.deepcopy(layers[0])
    audio.update(id="qa_audio", name="QA tone", layer_type={"Audio": {
        "path": str(tone), "volume": {"type": "Constant", "value": 0.0},
    }})
    layers.append(audio)
    fixture = project.with_name("Tone.json")
    fixture.write_text(json.dumps(data))
    prefs = root / "config/kagari/prefs.json"
    settings = json.loads(prefs.read_text())
    settings["recent_projects"] = [str(fixture), str(project)]
    prefs.write_text(json.dumps(settings))


def exercise(binary, root):
    project = root / "Documents/Kagari/Projects/Studio QA.json"
    with studio(binary, root, "create") as window:
        # The home showreel sits above the create/open cards at 1600x1000.
        click(370, 420, 1)
        wait_for(lambda: orange(window, (180, 155, 205, 175)), "Setup never appeared")
        field(590, 246, "Studio QA")
        field(606, 524, "Opening")
        click(510, 637, 1)
        for x, y, value in [(554, 628, "320"), (702, 628, "180"),
                            (628, 676, "24"), (1040, 676, "2")]:
            field(x, y, value)
        capture(window).save(root / "setup.png")
        click(1040, 743, 2)
        wait_for(project.is_file, "New project not saved")
        wait_for(lambda: orange(window, (600, 0, 640, 25)), "Editor never appeared")
        click(1284, 270, 2)
        control("key", "Escape", "ctrl+s")
        wait_for(lambda: verify_saved_layer(project), "Text edit not saved")
    print("Created and saved a 48-frame project with Japanese text", flush=True)
    add_audio_fixture(project, root)
    movie, still = root / "Movies/Tone.mp4", root / "Movies/Tone.png"
    with studio(binary, root, "export") as window:
        click(624, 550, 2)
        wait_for(lambda: orange(window, (600, 0, 640, 25)), "Reopen failed")
        control("key", "space")
        time.sleep(1)
        control("key", "space")
        time.sleep(1)
        capture(window).save(root / "reopened.png")
        control("key", "ctrl+m")
        time.sleep(3)
        # The export action now sits inside the centered video card.
        click(1110, 395)
        wait_for(movie.is_file, "Movie not exported", 60)
        # Do not send any input between publication and UI completion.
        # A stale Cancel button here used to block the subsequent PNG save.
        # The primary action returns to its orange idle button at this
        # thumbnail-space rectangle after the temporary output is published.
        wait_for(lambda: orange(window, (415, 145, 475, 170)),
                 "Movie exists but Studio did not return to idle")

        def png_row():
            image = capture(window)
            # Only the save button spans both sides of this strip. Avoid
            # mistaking Browse or a path label for a button after reflow.
            for bottom in range(385, 280, -1):
                if all(image.getpixel((x, y))[0] >= 38
                       for x in (430, 460) for y in range(bottom - 10, bottom + 1)):
                    return round((bottom - 6) * 2.5)
            return None

        wait_for(png_row, "Save button not visible at 1600x1000")
        capture(window).save(root / "before-png.png")
        click(1115, png_row())
        wait_for(still.is_file, "PNG not exported")
    subprocess.run([sys.executable, str(Path(__file__).with_name("check_studio_roundtrip.py")),
                    str(still), str(movie)], check=True)

    # Model a lost primary in this isolated fixture. The backup alone must
    # keep its recent entry, and saving must restore the correct file.
    fixture = project.with_name("Tone.json")
    backup = fixture.with_suffix(".json.bak")
    fixture.rename(backup)
    original = backup.read_bytes()
    with studio(binary, root, "recover") as window:
        click(624, 550, 2)
        wait_for(lambda: orange(window, (600, 0, 640, 25)), "Recovery failed")
        control("key", "ctrl+s")
        wait_for(fixture.is_file, "Saving did not restore the missing document")
        if backup.read_bytes() != original or not verify_saved_layer(fixture):
            raise AssertionError("Recovery changed backup or lost the text layer")
    print("Recovered missing primary; backup remains intact", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if os.environ.pop("KAGARI_ROUNDTRIP_CHILD", None) != "1":
        env = dict(os.environ, KAGARI_ROUNDTRIP_CHILD="1")
        subprocess.run(["xvfb-run", "-a", "-s", "-screen 0 1640x1040x24",
                        sys.executable, __file__, str(binary)], env=env, check=True)
        return
    root = Path(tempfile.mkdtemp(prefix="kagari-roundtrip-")).resolve()
    print(root, flush=True)
    for folder in ("Movies", "Documents", "config"):
        (root / folder).mkdir()
    os.environ.update(HOME=str(root), XDG_CONFIG_HOME=str(root / "config"),
                      WINIT_UNIX_BACKEND="x11")
    for key in ("WAYLAND_DISPLAY", "KAGARI_OPEN_DEMO"):
        os.environ.pop(key, None)
    exercise(binary, root)


if __name__ == "__main__":
    main()
