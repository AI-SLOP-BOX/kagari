"""Exercise an existing Linux Studio binary in a private Xvfb display.

Requires xvfb-run, xdotool, ImageMagick import and Pillow. No Cargo invocation.
Usage: python3 scripts/studio_x11_soak.py /path/to/kagari-studio --cycles 24
"""
import argparse
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from PIL import Image


def control(*args):
    subprocess.run(["xdotool", *map(str, args)], check=True, timeout=8)


def window_for(process):
    for _ in range(100):
        if process.poll() is not None:
            raise RuntimeError(f"Studio exited during startup ({process.returncode})")
        result = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--pid", str(process.pid)],
            capture_output=True, text=True, timeout=5,
        )
        if result.stdout.strip():
            return result.stdout.splitlines()[0]
        time.sleep(0.25)
    raise TimeoutError("Studio window never appeared")


def capture(window):
    data = subprocess.check_output(["import", "-window", window, "png:-"], timeout=10)
    image = Image.open(io.BytesIO(data)).convert("RGB")
    image.thumbnail((640, 440))
    return image


def inspect_panes(image):
    # Region checks complement the layout matrix: a correctly sized pane can
    # still be blank. Coordinates refer to the wide demo effects workspace.
    regions = {
        "effects": (0.74, 0.16, 0.98, 0.68),
        "timeline": (0.25, 0.70, 0.69, 0.98),
    }
    for name, (x, y, right, bottom) in regions.items():
        w, h = image.size
        crop = image.crop((int(x*w), int(y*h), int(right*w), int(bottom*h)))
        colors = crop.getcolors(crop.width * crop.height)
        count = sum(n for n, rgb in colors if max(rgb) > 60)
        minimum = 400
        if count < minimum:
            raise AssertionError(f"{name} appears blank ({count} visible pixels)")


def glow_slope(image):
    # Fit the luminous core only. The selection handles are much sparser
    # and still visible when a broken renderer draws no shape at all.
    w, h = image.size
    pixels = image.load()
    points = []
    for y in range(int(0.24*h), int(0.42*h)):
        for x in range(int(0.34*w), int(0.58*w)):
            r, g, b = pixels[x, y]
            if r > 150 and g > 165 and b > 175:
                points.append((x, y))
    if len(points) < 65:
        raise AssertionError(f"Missing viewer glow ({len(points)} bright pixels)")
    mx, my = (sum(axis) / len(points) for axis in zip(*points))
    variance = sum((x - mx)**2 for x, _ in points)
    return sum((x - mx)*(y - my) for x, y in points) / max(1, variance)


def exercise(process, directory, cycles):
    window = window_for(process)
    control("windowfocus", window)
    time.sleep(5)
    slopes = []
    start = time.monotonic()
    with (directory / "rss.tsv").open("w") as stats:
        print("cycle\telapsed_s\twidth\trss_mib\tglow_slope", file=stats)
        for i in range(cycles):
            w, h = [(1600, 1000), (1440, 900), (1580, 960), (1600, 1000)][i % 4]
            control("windowsize", window, w, h)
            time.sleep(0.7)
            control("key", "space")
            time.sleep(3)
            control("key", "space")
            time.sleep(0.7)
            control("key", "Right", "Right", "Left")
            if i % 3 == 0:
                control("key", "ctrl+k")
                time.sleep(0.4)
                control("type", "Navigation")
                time.sleep(0.5)
                control("key", "Escape")
            time.sleep(2)
            if process.poll() is not None:
                raise RuntimeError(f"Studio exited in cycle {i} ({process.returncode})")
            image = capture(window)
            image.save(directory / f"cycle-{i:03}.png")
            inspect_panes(image)
            slopes.append(glow_slope(image))
            status = Path(f"/proc/{process.pid}/status").read_text()
            rss = int(status.split("VmRSS:")[1].split()[0]) // 1024
            print(i, round(time.monotonic() - start), w, rss, round(slopes[-1], 3), sep="\t", file=stats, flush=True)
    if cycles >= 4 and max(slopes) - min(slopes) < 0.08:
        raise AssertionError(f"Playback did not visibly move the glow: {slopes}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--cycles", type=int, default=24)
    if args_directory := os.environ.pop("KAGARI_SOAK_CHILD_DIR", None):
        args = parser.parse_args()
        directory = Path(args_directory)
    else:
        args = parser.parse_args()
        if args.cycles < 1:
            parser.error("cycles must be positive")
        directory = Path(tempfile.mkdtemp(prefix="kagari-soak-"))
        print(directory, flush=True)
        env = dict(os.environ, KAGARI_SOAK_CHILD_DIR=str(directory),
                   KAGARI_OPEN_DEMO="1", WINIT_UNIX_BACKEND="x11",
                   XDG_CONFIG_HOME=str(directory / "config"))
        env.pop("WAYLAND_DISPLAY", None)
        command = ["xvfb-run", "-a", "-s", "-screen 0 1640x1040x24", sys.executable, *sys.argv]
        return subprocess.call(command, env=env)
    log = directory / "studio.log"
    with log.open("w") as stream:
        proc = subprocess.Popen([str(args.binary.resolve())], stdout=stream, stderr=stream)
        try:
            exercise(proc, directory, args.cycles)
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=6)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
    if any(token in log.read_text(errors="replace") for token in ("panicked at", "presence subtree paint failed")):
        raise RuntimeError(f"Rendering error in {log}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
